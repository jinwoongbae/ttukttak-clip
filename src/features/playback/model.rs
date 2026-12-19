//! Playing the timeline: pictures drawn on their own thread at the preview's
//! size, sound mixed in the sound card's callback. The sound sets the clock.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Instant;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use crate::entities::media::Decoders;
use crate::entities::project::model::Project;
use crate::entities::render::compose::render;
use crate::entities::render::mix::{AudioMap, mix};

pub struct Rendered {
    pub w: u32,
    pub h: u32,
    /// Premultiplied RGBA; opaque, since the background fills the frame.
    pub rgba: Vec<u8>,
}

struct Request {
    project: Arc<Project>,
    t: f64,
    w: u32,
    h: u32,
}

/// Shared with the sound card's callback.
struct Sound {
    project: Mutex<Arc<Project>>,
    audio: Arc<RwLock<AudioMap>>,
    playing: AtomicBool,
    /// Where playing started (seconds, as f64 bits) and frames sent since.
    start: AtomicU64,
    sent: AtomicU64,
    rate: AtomicU64,
}

pub struct Player {
    tx: Sender<Request>,
    pub latest: Arc<Mutex<Option<Rendered>>>,
    sound: Arc<Sound>,
    /// Kept alive while the program runs; None when there is no sound card.
    stream: Option<cpal::Stream>,
    playing: bool,
    /// The clock without a sound card.
    started: Option<(Instant, f64)>,
    last_sent: Option<(Arc<Project>, f64, u32, u32)>,
    pub audio_error: Option<String>,
}

impl Player {
    pub fn new(audio: Arc<RwLock<AudioMap>>, repaint: impl Fn() + Send + 'static) -> Self {
        let (tx, rx) = channel::<Request>();
        let latest = Arc::new(Mutex::new(None));
        let l2 = latest.clone();
        std::thread::Builder::new().name("preview".into()).spawn(move || draw_loop(rx, l2, repaint)).ok();
        let sound = Arc::new(Sound {
            project: Mutex::new(Arc::new(Project::new())),
            audio,
            playing: AtomicBool::new(false),
            start: AtomicU64::new(0f64.to_bits()),
            sent: AtomicU64::new(0),
            rate: AtomicU64::new(48_000),
        });
        let (stream, audio_error) = match open_output(sound.clone()) {
            Ok(s) => (Some(s), None),
            Err(e) => (None, Some(e)),
        };
        Player { tx, latest, sound, stream, playing: false, started: None, last_sent: None, audio_error }
    }

    pub fn playing(&self) -> bool {
        self.playing
    }

    pub fn play(&mut self, from: f64, project: &Arc<Project>) {
        *self.sound.project.lock().unwrap() = project.clone();
        self.sound.start.store(from.to_bits(), Ordering::SeqCst);
        self.sound.sent.store(0, Ordering::SeqCst);
        self.sound.playing.store(true, Ordering::SeqCst);
        self.started = Some((Instant::now(), from));
        self.playing = true;
    }

    pub fn pause(&mut self) {
        self.sound.playing.store(false, Ordering::SeqCst);
        self.playing = false;
    }

    /// Changes made while playing are heard at once.
    pub fn update_project(&mut self, project: &Arc<Project>) {
        if self.playing
            && let Ok(mut p) = self.sound.project.lock()
            && !Arc::ptr_eq(&p, project)
        {
            *p = project.clone();
        }
    }

    /// The time now playing.
    pub fn clock(&self) -> f64 {
        if self.stream.is_some() {
            let start = f64::from_bits(self.sound.start.load(Ordering::SeqCst));
            start + self.sound.sent.load(Ordering::SeqCst) as f64 / self.sound.rate.load(Ordering::SeqCst) as f64
        } else {
            self.started.map_or(0.0, |(at, from)| from + at.elapsed().as_secs_f64())
        }
    }

    /// Asks for the picture at `t` (skipped when it is the one last asked for).
    pub fn request(&mut self, project: &Arc<Project>, t: f64, w: u32, h: u32) {
        if let Some((p, lt, lw, lh)) = &self.last_sent
            && Arc::ptr_eq(p, project)
            && *lt == t
            && (*lw, *lh) == (w, h)
        {
            return;
        }
        self.last_sent = Some((project.clone(), t, w, h));
        let _ = self.tx.send(Request { project: project.clone(), t, w, h });
    }
}

fn draw_loop(rx: Receiver<Request>, latest: Arc<Mutex<Option<Rendered>>>, repaint: impl Fn()) {
    let mut dec = Decoders::default();
    let mut n = 0u32;
    while let Ok(mut req) = rx.recv() {
        // Only the newest request matters.
        while let Ok(r) = rx.try_recv() {
            req = r;
        }
        let img = render(&req.project, &mut dec, req.t, req.w, req.h);
        *latest.lock().unwrap() = Some(Rendered { w: req.w, h: req.h, rgba: img.take() });
        repaint();
        n += 1;
        if n.is_multiple_of(30) {
            dec.prune();
        }
    }
}

fn open_output(sound: Arc<Sound>) -> Result<cpal::Stream, String> {
    let host = cpal::default_host();
    let device = host.default_output_device().ok_or("소리 장치가 없습니다")?;
    let config = device.default_output_config().map_err(|e| e.to_string())?;
    let format = config.sample_format();
    let config: cpal::StreamConfig = config.into();
    sound.rate.store(config.sample_rate as u64, Ordering::SeqCst);
    let stream = match format {
        cpal::SampleFormat::F32 => build::<f32>(&device, config, sound),
        cpal::SampleFormat::I16 => build::<i16>(&device, config, sound),
        cpal::SampleFormat::U16 => build::<u16>(&device, config, sound),
        cpal::SampleFormat::I32 => build::<i32>(&device, config, sound),
        f => return Err(format!("이 소리 형식은 아직 못 씁니다: {f}")),
    }?;
    stream.play().map_err(|e| e.to_string())?;
    Ok(stream)
}

fn build<T>(device: &cpal::Device, config: cpal::StreamConfig, sound: Arc<Sound>) -> Result<cpal::Stream, String>
where
    T: cpal::SizedSample + cpal::FromSample<f32>,
{
    let channels = config.channels as usize;
    let rate = config.sample_rate;
    let mut buf: Vec<f32> = Vec::new();
    device
        .build_output_stream(
            config,
            move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
                let frames = data.len() / channels.max(1);
                buf.clear();
                buf.resize(frames * 2, 0.0);
                if sound.playing.load(Ordering::SeqCst) {
                    let sent = sound.sent.load(Ordering::SeqCst);
                    let t0 = f64::from_bits(sound.start.load(Ordering::SeqCst)) + sent as f64 / rate as f64;
                    if let (Ok(p), Ok(a)) = (sound.project.try_lock(), sound.audio.try_read()) {
                        mix(&p, &a, t0, rate, &mut buf);
                    }
                    sound.sent.fetch_add(frames as u64, Ordering::SeqCst);
                }
                for (f, out) in data.chunks_mut(channels.max(1)).enumerate() {
                    let (l, r) = (buf[2 * f], buf[2 * f + 1]);
                    for (c, s) in out.iter_mut().enumerate() {
                        let v = match (channels, c) {
                            (1, _) => (l + r) * 0.5,
                            (_, 0) => l,
                            (_, 1) => r,
                            _ => 0.0,
                        };
                        *s = T::from_sample(v);
                    }
                }
            },
            |e| eprintln!("소리 장치 오류: {e}"),
            None,
        )
        .map_err(|e| e.to_string())
}

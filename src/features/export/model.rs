//! Writing the finished video: every frame drawn here and handed to FFmpeg's
//! encoder, the sound mixed first into a scratch file beside it.

use std::io::{BufWriter, Read, Write};
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::entities::media::Decoders;
use crate::entities::media::api::audio::RATE;
use crate::entities::project::model::Project;
use crate::entities::render::compose::render;
use crate::entities::render::mix::{AudioMap, mix};
use crate::shared::lib::ffmpeg;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Encoder {
    /// libx264 on the processor: works everywhere.
    Cpu,
    Nvidia,
    Amd,
    Intel,
}

impl Encoder {
    pub const ALL: [Encoder; 4] = [Encoder::Cpu, Encoder::Nvidia, Encoder::Amd, Encoder::Intel];

    pub fn label(self) -> &'static str {
        match self {
            Encoder::Cpu => "CPU (어디서나)",
            Encoder::Nvidia => "NVIDIA 그래픽카드",
            Encoder::Amd => "AMD 그래픽카드",
            Encoder::Intel => "인텔 내장 그래픽",
        }
    }

    /// Encoder arguments for a quality from 0 (best) to 51.
    fn args(self, q: u8) -> Vec<String> {
        let q = q.to_string();
        let v: Vec<&str> = match self {
            Encoder::Cpu => vec!["-c:v", "libx264", "-preset", "medium", "-crf", &q],
            Encoder::Nvidia => vec!["-c:v", "h264_nvenc", "-preset", "p5", "-rc", "vbr", "-cq", &q, "-b:v", "0"],
            Encoder::Amd => vec!["-c:v", "h264_amf", "-quality", "quality", "-rc", "cqp", "-qp_i", &q, "-qp_p", &q],
            Encoder::Intel => vec!["-c:v", "h264_qsv", "-global_quality", &q],
        };
        v.into_iter().map(String::from).collect()
    }
}

#[derive(Clone, Debug)]
pub struct Settings {
    pub out: PathBuf,
    pub width: u32,
    pub height: u32,
    /// 18 is close to the original, 23 the usual, 28 small.
    pub quality: u8,
    pub encoder: Encoder,
}

pub struct Job {
    pub done: Arc<AtomicU64>,
    pub total: u64,
    pub cancel: Arc<AtomicBool>,
    pub result: Arc<Mutex<Option<Result<(), String>>>>,
    pub out: PathBuf,
    pub started: std::time::Instant,
}

impl Job {
    pub fn fraction(&self) -> f32 {
        self.done.load(Ordering::Relaxed) as f32 / self.total.max(1) as f32
    }

    pub fn finished(&self) -> Option<Result<(), String>> {
        self.result.lock().unwrap().clone()
    }
}

pub fn start(p: Project, audio: AudioMap, s: Settings) -> Job {
    let total = (p.duration() * p.fps).ceil().max(1.0) as u64;
    let job = Job {
        done: Arc::new(AtomicU64::new(0)),
        total,
        cancel: Arc::new(AtomicBool::new(false)),
        result: Arc::new(Mutex::new(None)),
        out: s.out.clone(),
        started: std::time::Instant::now(),
    };
    let (done, cancel, result) = (job.done.clone(), job.cancel.clone(), job.result.clone());
    std::thread::spawn(move || {
        let r = run(&p, &audio, &s, &done, &cancel);
        if r.is_err() {
            let _ = std::fs::remove_file(&s.out);
        }
        *result.lock().unwrap() = Some(r);
    });
    job
}

/// Exports and waits (the command line's --export).
pub fn run_blocking(p: &Project, audio: &AudioMap, s: &Settings, on_progress: impl Fn(u64, u64)) -> Result<(), String> {
    let done = Arc::new(AtomicU64::new(0));
    let cancel = Arc::new(AtomicBool::new(false));
    let total = (p.duration() * p.fps).ceil().max(1.0) as u64;
    std::thread::scope(|sc| {
        let h = sc.spawn(|| run(p, audio, s, &done, &cancel));
        while !h.is_finished() {
            on_progress(done.load(Ordering::Relaxed), total);
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
        h.join().unwrap()
    })
}

fn run(p: &Project, audio: &AudioMap, s: &Settings, done: &AtomicU64, cancel: &AtomicBool) -> Result<(), String> {
    let dur = p.duration();
    if dur <= 0.0 {
        return Err("타임라인이 비어 있습니다".into());
    }
    let (w, h) = (s.width & !1, s.height & !1);
    let frames = (dur * p.fps).ceil() as u64;

    // The sound, whole, into a scratch file.
    let tmp = std::env::temp_dir().join(format!("ttukttak-clip-{}-{}.f32", std::process::id(), done as *const _ as usize));
    {
        let f = std::fs::File::create(&tmp).map_err(|e| format!("임시 파일을 만들지 못했습니다: {e}"))?;
        let mut wtr = BufWriter::new(f);
        let total = (dur * RATE as f64).ceil() as usize;
        let mut buf = vec![0f32; RATE as usize * 2];
        let mut at = 0usize;
        while at < total {
            let n = (total - at).min(RATE as usize);
            let chunk = &mut buf[..n * 2];
            chunk.fill(0.0);
            mix(p, audio, at as f64 / RATE as f64, RATE, chunk);
            for v in chunk.iter() {
                wtr.write_all(&v.to_le_bytes()).map_err(|e| e.to_string())?;
            }
            at += n;
        }
        wtr.flush().map_err(|e| e.to_string())?;
    }
    let _cleanup = Cleanup(tmp.clone());

    let mut c = ffmpeg::ffmpeg();
    c.args(["-y", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &format!("{w}x{h}"), "-framerate", &format!("{:.6}", p.fps), "-i", "pipe:0"]);
    c.args(["-f", "f32le", "-ar", &RATE.to_string(), "-ac", "2", "-i"]).arg(&tmp);
    c.args(["-map", "0:v", "-map", "1:a"]);
    c.args(s.encoder.args(s.quality));
    c.args(["-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "192k", "-movflags", "+faststart", "-t", &ffmpeg::secs(frames as f64 / p.fps)]);
    c.arg(&s.out);
    c.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped());
    let mut child = c.spawn().map_err(|e| format!("FFmpeg를 실행하지 못했습니다: {e}"))?;
    let mut err_pipe = child.stderr.take().unwrap();
    let errs = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = err_pipe.read_to_string(&mut s);
        s
    });
    let mut stdin = child.stdin.take().unwrap();
    // Several drawers, frame i on drawer i % k, each with its own decoders;
    // the frames are written in order.
    let k = std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, 6) as u64;
    let mut write_err = None;
    std::thread::scope(|sc| {
        let mut rxs = Vec::new();
        for wk in 0..k {
            let (tx, rx) = std::sync::mpsc::sync_channel::<Vec<u8>>(3);
            rxs.push(rx);
            sc.spawn(move || {
                let mut dec = Decoders::default();
                let mut i = wk;
                while i < frames && !cancel.load(Ordering::Relaxed) {
                    let frame = render(p, &mut dec, i as f64 / p.fps, w, h);
                    if tx.send(frame.take()).is_err() {
                        break;
                    }
                    if (i / k).is_multiple_of(60) {
                        dec.prune();
                    }
                    i += k;
                }
            });
        }
        for i in 0..frames {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            let Ok(data) = rxs[(i % k) as usize].recv() else { break };
            if let Err(e) = stdin.write_all(&data) {
                write_err = Some(e);
                break;
            }
            done.store(i + 1, Ordering::Relaxed);
        }
        // Drawers still waiting to hand over a frame stop.
        drop(rxs);
    });
    drop(stdin);
    if cancel.load(Ordering::Relaxed) {
        let _ = child.kill();
        let _ = child.wait();
        return Err("내보내기를 취소했습니다".into());
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    let log = errs.join().unwrap_or_default();
    if !status.success() || write_err.is_some() {
        let last = log.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("").to_string();
        return Err(if s.encoder != Encoder::Cpu {
            format!("{}로 만들지 못했습니다. 'CPU'로 다시 해 보세요. ({last})", s.encoder.label())
        } else {
            format!("영상을 만들지 못했습니다: {last}")
        });
    }
    Ok(())
}

struct Cleanup(PathBuf);

impl Drop for Cleanup {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

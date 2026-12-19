//! Pictures out of video files: FFmpeg decodes, scales and hands over raw
//! RGBA frames through a pipe.

use std::collections::VecDeque;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Child;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, sync_channel};

use crate::shared::lib::ffmpeg;

/// RGBA, premultiplied alpha (video is opaque, so it is the same as plain).
#[derive(Clone)]
pub struct Frame {
    pub w: u32,
    pub h: u32,
    pub data: Vec<u8>,
}

/// The size that fits (w, h) inside (max_w, max_h), never larger than (w, h),
/// in even numbers (as video encoders want).
pub fn fit(w: u32, h: u32, max_w: u32, max_h: u32) -> (u32, u32) {
    if w == 0 || h == 0 {
        return (max_w.max(2) & !1, max_h.max(2) & !1);
    }
    let s = (max_w as f64 / w as f64).min(max_h as f64 / h as f64).min(1.0);
    let ew = ((w as f64 * s).round() as u32).max(2) & !1;
    let eh = ((h as f64 * s).round() as u32).max(2) & !1;
    (ew, eh)
}

/// The frames kept per stream to step back through, in bytes.
const KEEP_BYTES: usize = 96 << 20;
/// A step back past what is kept starts this far before the frame asked
/// for, so the next steps back are kept already.
const BACK: f64 = 1.0;

/// Frames read in order from one place in a file, at a fixed rate. Reading
/// on a little ahead is quick; going back or far ahead starts FFmpeg again.
/// The frames last read are kept, so stepping back through them is quick.
pub struct VideoStream {
    path: PathBuf,
    pub w: u32,
    pub h: u32,
    rate: f64,
    start: f64,
    /// Index of the next frame to come out of the pipe.
    next: u64,
    cur: Option<(f64, Arc<Frame>)>,
    rx: Receiver<Frame>,
    child: Option<Child>,
    ended: bool,
    /// Recent frames and their times, oldest first.
    kept: VecDeque<(f64, Arc<Frame>)>,
    /// Times FFmpeg was started again (for the tests).
    pub restarts: u32,
}

impl VideoStream {
    pub fn open(path: &Path, t: f64, w: u32, h: u32, rate: f64) -> Result<Self, String> {
        let (child, rx) = spawn(path, t, w, h, rate)?;
        Ok(VideoStream { path: path.to_path_buf(), w, h, rate, start: t, next: 0, cur: None, rx, child: Some(child), ended: false, kept: VecDeque::new(), restarts: 0 })
    }

    fn restart(&mut self, t: f64) {
        self.kill();
        self.restarts += 1;
        self.start = t;
        self.next = 0;
        self.cur = None;
        self.ended = false;
        match spawn(&self.path, t, self.w, self.h, self.rate) {
            Ok((c, rx)) => {
                self.child = Some(c);
                self.rx = rx;
            }
            Err(_) => self.ended = true,
        }
    }

    fn kill(&mut self) {
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }

    fn next_time(&self) -> f64 {
        self.start + self.next as f64 / self.rate
    }

    /// How many frames are kept: a few seconds at most.
    fn keep(&self) -> usize {
        (KEEP_BYTES / (self.w as usize * self.h as usize * 4).max(1)).clamp(8, (self.rate * 4.0) as usize)
    }

    /// A kept frame showing at `t`.
    fn kept_at(&self, t: f64) -> Option<Arc<Frame>> {
        let half = 0.5 / self.rate;
        self.kept.iter().filter(|(ft, _)| (ft - t).abs() <= half).min_by(|a, b| (a.0 - t).abs().total_cmp(&(b.0 - t).abs())).map(|(_, f)| f.clone())
    }

    /// The frame showing at source time `t`.
    pub fn get(&mut self, t: f64) -> Option<Arc<Frame>> {
        let half = 0.5 / self.rate;
        let at = self.cur.as_ref().map(|(ct, _)| *ct);
        let behind = at.map_or(t < self.start - half, |ct| t < ct - half);
        if behind {
            if let Some(f) = self.kept_at(t) {
                return Some(f);
            }
            // A step or two back: start a little earlier, keeping the frames
            // on the way, so the steps after this one are quick. Far back
            // (a jump on the timeline) goes straight there.
            let near = at.is_some_and(|ct| ct - t < 3.0);
            let from = if near { (t - BACK.min(self.keep() as f64 / self.rate * 0.8)).max(0.0) } else { t };
            self.restart(from);
        } else if t > self.next_time() + 2.0 {
            self.restart(t);
        }
        while !self.ended && (self.cur.is_none() || self.next_time() <= t + half) {
            match self.rx.recv() {
                Ok(f) => {
                    let f = Arc::new(f);
                    let ft = self.next_time();
                    self.kept.retain(|(kt, _)| (kt - ft).abs() > half);
                    self.kept.push_back((ft, f.clone()));
                    while self.kept.len() > self.keep() {
                        self.kept.pop_front();
                    }
                    self.cur = Some((ft, f));
                    self.next += 1;
                }
                Err(_) => self.ended = true,
            }
        }
        self.cur.as_ref().map(|(_, f)| f.clone())
    }
}

impl Drop for VideoStream {
    fn drop(&mut self) {
        self.kill();
    }
}

fn spawn(path: &Path, t: f64, w: u32, h: u32, rate: f64) -> Result<(Child, Receiver<Frame>), String> {
    let mut c = ffmpeg::ffmpeg();
    c.args(["-ss", &ffmpeg::secs(t)]).arg("-i").arg(path);
    c.args(["-an", "-sn", "-dn", "-vf", &format!("fps={rate:.6},scale={w}:{h}:flags=bilinear,format=rgba"), "-f", "rawvideo", "pipe:1"]);
    let mut child = c.spawn().map_err(|e| format!("FFmpeg를 실행하지 못했습니다: {e}"))?;
    let mut out = child.stdout.take().ok_or("FFmpeg 출력이 없습니다")?;
    let (tx, rx) = sync_channel::<Frame>(6);
    let size = (w * h * 4) as usize;
    std::thread::spawn(move || {
        loop {
            let mut data = vec![0u8; size];
            if out.read_exact(&mut data).is_err() || tx.send(Frame { w, h, data }).is_err() {
                break;
            }
        }
    });
    Ok((child, rx))
}

/// A picture file as a frame, no larger than (max_w, max_h).
pub fn load_picture(path: &Path, max_w: u32, max_h: u32) -> Result<Frame, String> {
    let img = image::open(path).map_err(|e| format!("그림을 읽지 못했습니다: {e}"))?;
    let (w, h) = fit(img.width(), img.height(), max_w, max_h);
    let img = if (w, h) != (img.width() & !1, img.height() & !1) { img.resize_exact(w, h, image::imageops::FilterType::Triangle) } else { img };
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let mut data = rgba.into_raw();
    for px in data.as_chunks_mut::<4>().0 {
        let a = px[3] as u16;
        if a < 255 {
            for c in &mut px[..3] {
                *c = ((*c as u16 * a + 127) / 255) as u8;
            }
        }
    }
    Ok(Frame { w, h, data })
}

/// `n` small pictures spread over the file, each `h` tall: for the library
/// and the clips on the timeline.
pub fn strip(path: &Path, duration: f64, src_w: u32, src_h: u32, n: u32, h: u32) -> Vec<Frame> {
    let w = (((h as f64 * src_w.max(1) as f64 / src_h.max(1) as f64).round() as u32).max(2)) & !1;
    // A long file: one quick seek per picture rather than decoding all of it.
    if duration > 60.0 {
        return (0..n)
            .filter_map(|i| {
                let t = (i as f64 + 0.5) * duration / n as f64;
                let mut c = ffmpeg::ffmpeg();
                c.args(["-ss", &ffmpeg::secs(t)]).arg("-i").arg(path);
                c.args(["-an", "-sn", "-vf", &format!("scale={w}:{h}:flags=bilinear,format=rgba"), "-frames:v", "1", "-f", "rawvideo", "pipe:1"]);
                let out = c.output().ok()?;
                (out.stdout.len() >= (w * h * 4) as usize).then(|| Frame { w, h, data: out.stdout[..(w * h * 4) as usize].to_vec() })
            })
            .collect();
    }
    let mut c = ffmpeg::ffmpeg();
    let rate = n as f64 / duration.max(0.1);
    c.arg("-i").arg(path);
    c.args(["-an", "-sn", "-vf", &format!("fps={rate:.6},scale={w}:{h}:flags=bilinear,format=rgba"), "-frames:v", &n.to_string(), "-f", "rawvideo", "pipe:1"]);
    let Ok(out) = c.output() else { return Vec::new() };
    out.stdout.chunks_exact((w * h * 4) as usize).map(|d| Frame { w, h, data: d.to_vec() }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_keeps_aspect_and_even_sizes() {
        assert_eq!(fit(1920, 1080, 960, 960), (960, 540));
        assert_eq!(fit(1080, 1920, 640, 360), (202, 360));
        assert_eq!(fit(100, 50, 960, 540), (100, 50));
    }
}

#[cfg(test)]
mod stepping {
    use super::*;

    #[test]
    fn stepping_back_uses_the_frames_kept() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("samples").join("testsrc.mp4");
        let fd = 1.0 / 30.0;
        let mut s = VideoStream::open(&path, 2.0, 160, 90, 30.0).unwrap();
        s.get(3.0).unwrap();
        let r = s.restarts;
        // Back a frame at a time through what was just played: no new FFmpeg.
        for i in 1..=20 {
            assert!(s.get(3.0 - i as f64 * fd).is_some());
        }
        assert_eq!(s.restarts, r);
        // Past what is kept: one start, a second before, then quick again.
        s.get(1.0).unwrap();
        let r = s.restarts;
        for i in 1..=15 {
            s.get(1.0 - i as f64 * fd).unwrap();
        }
        assert_eq!(s.restarts, r);
        // The frame kept for a time is the one decoding there gives.
        let mut fresh = VideoStream::open(&path, 0.5, 160, 90, 30.0).unwrap();
        assert!(s.get(0.5).unwrap().data == fresh.get(0.5).unwrap().data);
    }
}

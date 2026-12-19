//! Sound: each file decoded once, whole, to 48 kHz stereo, plus a coarse
//! level curve for drawing waveforms.

use std::path::Path;

use crate::shared::lib::ffmpeg;

pub const RATE: u32 = 48_000;
/// Samples (per channel) behind one waveform level.
pub const PEAK_STEP: usize = 480;

pub struct AudioData {
    /// Interleaved left, right.
    pub samples: Vec<i16>,
    /// The loudest sample in each PEAK_STEP, 0–255.
    pub peaks: Vec<u8>,
}

impl AudioData {
    pub fn frames(&self) -> usize {
        self.samples.len() / 2
    }

    /// Left and right at `t` seconds, between samples drawn straight.
    #[inline]
    pub fn at(&self, t: f64) -> (f32, f32) {
        let x = t * RATE as f64;
        if x < 0.0 {
            return (0.0, 0.0);
        }
        let i = x as usize;
        let n = self.frames();
        if i + 1 >= n {
            return (0.0, 0.0);
        }
        let f = (x - i as f64) as f32;
        let s = &self.samples;
        let l = s[2 * i] as f32 * (1.0 - f) + s[2 * i + 2] as f32 * f;
        let r = s[2 * i + 1] as f32 * (1.0 - f) + s[2 * i + 3] as f32 * f;
        (l / 32768.0, r / 32768.0)
    }
}

pub fn decode(path: &Path) -> Result<AudioData, String> {
    let mut c = ffmpeg::ffmpeg();
    c.arg("-i").arg(path).args(["-vn", "-sn", "-ac", "2", "-ar", &RATE.to_string(), "-f", "s16le", "pipe:1"]);
    let out = c.output().map_err(|e| format!("FFmpeg를 실행하지 못했습니다: {e}"))?;
    let samples: Vec<i16> = out.stdout.as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
    if samples.is_empty() {
        return Err("소리를 읽지 못했습니다".into());
    }
    let peaks = samples
        .chunks(PEAK_STEP * 2)
        .map(|c| {
            let m = c.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0) as f32 / 32768.0;
            // A square root shows quiet parts better than a straight scale.
            (m.sqrt() * 255.0).round() as u8
        })
        .collect();
    Ok(AudioData { samples, peaks })
}

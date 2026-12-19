//! The sound of a stretch of the timeline: every audible clip mixed down to stereo.

use std::collections::HashMap;
use std::sync::Arc;

use super::{TOUCH, window};
use crate::entities::media::api::audio::AudioData;
use crate::entities::project::model::*;

pub type AudioMap = HashMap<Id, Arc<AudioData>>;

/// Whether the clip on this track is heard.
fn audible(p: &Project, track: &Track, c: &Clip) -> bool {
    p.clip_media(c).is_some_and(|m| m.has_audio) && (track.kind == TrackKind::Audio || !c.audio_detached)
}

/// The clip's share at `t` through transitions in and out of it; None when
/// it is not playing then.
fn presence(track: &Track, i: usize, t: f64) -> Option<f32> {
    let c = &track.clips[i];
    if let Some((a, b, _)) = window(track, i)
        && t >= a
        && t < b
    {
        return Some(((t - a) / (b - a)) as f32);
    }
    if let Some(n) = track.clips.get(i + 1)
        && (n.start - c.end()).abs() < TOUCH
        && let Some((a, b, true)) = window(track, i + 1)
        && t >= a
        && t < b
    {
        return Some(1.0 - ((t - a) / (b - a)) as f32);
    }
    (t >= c.start && t < c.end()).then_some(1.0)
}

/// Adds the sound from `t0` on into `out` (stereo, interleaved) at `rate`.
pub fn mix(p: &Project, audio: &AudioMap, t0: f64, rate: u32, out: &mut [f32]) {
    let frames = out.len() / 2;
    let t1 = t0 + frames as f64 / rate as f64;
    const BLOCK: usize = 64;
    for track in &p.tracks {
        if track.muted {
            continue;
        }
        for (i, c) in track.clips.iter().enumerate() {
            // Transitions reach up to half their length past each edge.
            let reach = c.transition.map_or(0.0, |x| x.dur) + track.clips.get(i + 1).and_then(|n| n.transition).map_or(0.0, |x| x.dur);
            if c.end() + reach < t0 || c.start - reach > t1 || !audible(p, track, c) {
                continue;
            }
            let Some(id) = c.media_id() else { continue };
            let Some(data) = audio.get(&id) else { continue };
            for b0 in (0..frames).step_by(BLOCK) {
                let tb = t0 + b0 as f64 / rate as f64;
                let Some(share) = presence(track, i, tb) else { continue };
                let local = tb - c.start;
                let g = track.volume * c.volume.at(local) * c.fade_gain(local.clamp(0.0, c.len)) * share;
                if g <= 0.0 {
                    continue;
                }
                for f in b0..(b0 + BLOCK).min(frames) {
                    let t = t0 + f as f64 / rate as f64;
                    let (l, r) = data.at(c.source_time(t));
                    out[2 * f] += l * g;
                    out[2 * f + 1] += r * g;
                }
            }
        }
    }
    for s in out.iter_mut() {
        // A soft ceiling instead of hard clipping when tracks add up past full.
        if s.abs() > 0.9 {
            *s = s.signum() * (0.9 + 0.1 * ((s.abs() - 0.9) * 10.0).tanh());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::media::api::audio::RATE;

    #[test]
    fn mutes_fades_and_volume() {
        let mut p = Project::new();
        let m = p.add_media(Media { id: 0, path: "a.wav".into(), kind: MediaKind::Audio, duration: 2.0, width: 0, height: 0, fps: 0.0, has_audio: true });
        let c = p.place_media(m, 0.0, None).unwrap();
        let mut audio = AudioMap::new();
        audio.insert(m, Arc::new(AudioData { samples: vec![16384; RATE as usize * 4], peaks: vec![] }));
        let mut out = vec![0.0f32; 200];
        mix(&p, &audio, 0.5, RATE, &mut out);
        assert!((out[0] - 0.5).abs() < 1e-3);
        p.clip_mut(c).unwrap().volume.value = 0.5;
        p.clip_mut(c).unwrap().fade_in = 1.0;
        let mut out = vec![0.0f32; 200];
        mix(&p, &audio, 0.5, RATE, &mut out);
        assert!((out[0] - 0.125).abs() < 1e-2, "{}", out[0]);
        let ti = p.find(c).unwrap().0;
        p.tracks[ti].muted = true;
        let mut out = vec![0.0f32; 200];
        mix(&p, &audio, 0.5, RATE, &mut out);
        assert_eq!(out[0], 0.0);
    }
}

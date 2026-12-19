//! Turning the project at one moment into a picture, and a stretch of it into sound.

pub mod color;
pub mod compose;
pub mod mix;
pub mod text;

use crate::entities::project::model::Track;

/// Clips this close count as touching.
pub const TOUCH: f64 = 1e-3;

/// The time span of the transition into clip `i`, and whether it comes from
/// the clip before (touching) or in over nothing.
pub fn window(track: &Track, i: usize) -> Option<(f64, f64, bool)> {
    let c = &track.clips[i];
    let tr = c.transition?;
    let adjacent = i > 0 && (track.clips[i - 1].end() - c.start).abs() < TOUCH;
    if adjacent {
        let prev = &track.clips[i - 1];
        let d = tr.dur.min(c.len).min(prev.len).max(1e-3);
        Some((c.start - d / 2.0, c.start + d / 2.0, true))
    } else {
        let d = tr.dur.min(c.len).max(1e-3);
        Some((c.start, c.start + d, false))
    }
}

/// At `t`: the transition going on, as (from clip, to clip, progress 0–1).
pub fn transition_at(track: &Track, t: f64) -> Option<(Option<usize>, usize, f32)> {
    (0..track.clips.len()).find_map(|i| {
        let (a, b, adjacent) = window(track, i)?;
        (t >= a && t < b).then(|| (adjacent.then(|| i - 1), i, ((t - a) / (b - a)) as f32))
    })
}

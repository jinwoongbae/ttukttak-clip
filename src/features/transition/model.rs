//! Giving clips a transition in.

use crate::entities::project::model::{Id, Project, TrackKind, Transition, TransitionKind};

/// Length given to a transition put on fresh.
pub const DEFAULT_DUR: f64 = 0.8;

/// Gives each video clip among `ids` this transition (keeping a length it
/// already had). Returns how many got it.
pub fn apply(p: &mut Project, ids: &[Id], kind: TransitionKind) -> usize {
    let mut n = 0;
    for &id in ids {
        let video = p.find(id).is_some_and(|(t, _)| p.tracks[t].kind == TrackKind::Video);
        if video && let Some(c) = p.clip_mut(id) {
            let dur = c.transition.map_or(DEFAULT_DUR, |t| t.dur);
            c.transition = Some(Transition { kind, dur });
            n += 1;
        }
    }
    n
}

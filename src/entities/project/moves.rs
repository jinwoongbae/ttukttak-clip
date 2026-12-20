//! 움직임: a stretch of a clip over which its picture (and sound) changes
//! from one look to another. Kept as keyframes, every value keyed at the
//! start and at the end; a key that runs on to the next (not `Hold`) starts
//! a movement, so two movements may meet at a point or have still time
//! between them.

use super::anim::{Anim, Ease, KEY_TOL, Key};
use super::model::Clip;

/// One movement: from `start` to `end`, seconds into the clip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Move {
    pub start: f64,
    pub end: f64,
    pub ease: Ease,
}

/// The shortest movement, seconds.
pub const SHORTEST: f64 = 1.0 / 30.0;

impl Anim {
    /// Sets the key at `t`, making one there if there is none.
    pub fn set_key(&mut self, t: f64, v: f32) {
        match self.key_at(t) {
            Some(i) => self.keys[i].v = v,
            None => {
                let ease = self.keys.iter().rev().find(|k| k.t <= t).map_or(Ease::Hold, |k| k.ease);
                let i = self.keys.partition_point(|k| k.t < t);
                self.keys.insert(i, Key { t, v, ease });
            }
        }
    }
}

impl Clip {
    /// Every keyed time, in order.
    pub fn key_times(&self) -> Vec<f64> {
        let mut t: Vec<f64> = self.anims().iter().flat_map(|a| a.keys.iter().map(|k| k.t)).collect();
        t.sort_by(f64::total_cmp);
        t.dedup_by(|a, b| (*a - *b).abs() < KEY_TOL);
        t
    }

    /// How the motion runs on from the keys at `t`.
    fn ease_of(&self, t: f64) -> Ease {
        self.anims().iter().find_map(|a| a.key_at(t).map(|i| a.keys[i].ease)).unwrap_or(Ease::Hold)
    }

    pub fn moves(&self) -> Vec<Move> {
        let t = self.key_times();
        t.windows(2).filter_map(|w| Some(self.ease_of(w[0])).filter(|e| *e != Ease::Hold).map(|ease| Move { start: w[0], end: w[1], ease })).collect()
    }

    /// The movement that starts or ends at `t`, or runs through it.
    pub fn move_at(&self, t: f64) -> Option<Move> {
        let ms = self.moves();
        let near = |a: f64| (a - t).abs() < KEY_TOL;
        ms.iter().find(|m| near(m.start)).or_else(|| ms.iter().find(|m| near(m.end))).or_else(|| ms.iter().find(|m| m.start < t && t < m.end)).copied()
    }

    /// Makes a movement from `a` to `b` (seconds into the clip), starting
    /// and ending as the clip looks there now. It may not overlap another.
    pub fn add_move(&mut self, a: f64, b: f64) -> Result<Move, &'static str> {
        let (a, b) = (a.min(b).clamp(0.0, self.len), a.max(b).clamp(0.0, self.len));
        if b - a < SHORTEST {
            return Err("구간이 너무 짧습니다");
        }
        let times = self.key_times();
        if self.moves().iter().any(|m| a < m.end - KEY_TOL && b > m.start + KEY_TOL) || times.iter().any(|&t| t > a + KEY_TOL && t < b - KEY_TOL) {
            return Err("다른 움직임과 겹칩니다");
        }
        let was_key = |x: f64| times.iter().any(|&t| (t - x).abs() < KEY_TOL);
        let b_was_key = was_key(b);
        // What came before stays still until `a` (the last key, not a
        // movement's end that `a` carries on from).
        if !was_key(a)
            && let Some(&prev) = times.iter().rev().find(|&&t| t < a - KEY_TOL)
        {
            self.set_ease(prev, Ease::Hold);
        }
        for an in self.anims_mut() {
            let (va, vb) = (an.at(a), an.at(b));
            an.set_key(a, va);
            an.set_key(b, vb);
        }
        self.set_ease(a, Ease::Smooth);
        if !b_was_key {
            self.set_ease(b, Ease::Hold);
        }
        Ok(self.move_at(a).expect("just made"))
    }

    pub fn set_ease(&mut self, t: f64, e: Ease) {
        for an in self.anims_mut() {
            if let Some(i) = an.key_at(t) {
                an.keys[i].ease = e;
            }
        }
    }

    /// Takes away the movement starting at `start`; the clip keeps the
    /// look it had at its end.
    pub fn remove_move(&mut self, start: f64) {
        self.set_ease(start, Ease::Hold);
        let used: Vec<f64> = self.moves().iter().flat_map(|m| [m.start, m.end]).collect();
        for t in self.key_times() {
            if used.iter().any(|u| (u - t).abs() < KEY_TOL) {
                continue;
            }
            for an in self.anims_mut() {
                if an.key_at(t).is_some() {
                    an.toggle_key(t);
                }
            }
        }
    }

    /// Moves the keys at `from` to `to`, kept between the keys either side
    /// and within the clip. Returns where they went.
    pub fn move_key(&mut self, from: f64, to: f64) -> f64 {
        let times = self.key_times();
        let lo = times.iter().rev().find(|&&t| t < from - KEY_TOL).map_or(0.0, |t| t + SHORTEST);
        let hi = times.iter().find(|&&t| t > from + KEY_TOL).map_or(self.len, |t| t - SHORTEST);
        let to = to.clamp(lo, hi.max(lo));
        for an in self.anims_mut() {
            if let Some(i) = an.key_at(from) {
                an.keys[i].t = to;
            }
        }
        to
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::project::model::Source;

    fn clip() -> Clip {
        Clip::new(1, "글".into(), Source::Solid([0, 0, 0, 255]), 0.0, 10.0)
    }

    #[test]
    fn a_movement_from_one_look_to_another() {
        let mut c = clip();
        c.transform.x.value = -500.0;
        let m = c.add_move(1.0, 3.0).unwrap();
        assert_eq!((m.start, m.end, m.ease), (1.0, 3.0, Ease::Smooth));
        // The end's look is set; before and after it holds still.
        c.transform.x.set_key(3.0, 0.0);
        assert_eq!(c.transform.x.at(0.0), -500.0);
        assert_eq!(c.transform.x.at(2.0), -250.0);
        assert_eq!(c.transform.x.at(9.0), 0.0);
        assert_eq!(c.moves().len(), 1);
    }

    #[test]
    fn movements_side_by_side_but_not_over_each_other() {
        let mut c = clip();
        c.add_move(1.0, 3.0).unwrap();
        assert!(c.add_move(2.0, 5.0).is_err());
        c.add_move(5.0, 6.0).unwrap();
        // Still between them, then on from where the first ended.
        assert_eq!(c.moves().iter().map(|m| (m.start, m.end)).collect::<Vec<_>>(), [(1.0, 3.0), (5.0, 6.0)]);
        c.add_move(3.0, 5.0).unwrap();
        assert_eq!(c.moves().len(), 3);
        assert_eq!(c.move_at(5.5).unwrap().start, 5.0);
    }

    #[test]
    fn taking_one_away_keeps_the_look_it_ended_with() {
        let mut c = clip();
        c.add_move(1.0, 3.0).unwrap();
        c.transform.scale.set_key(3.0, 2.0);
        c.remove_move(1.0);
        assert!(c.moves().is_empty());
        assert!(!c.transform.scale.animated());
        assert_eq!(c.transform.scale.value, 2.0);
    }

    #[test]
    fn ends_drag_only_as_far_as_the_neighbours() {
        let mut c = clip();
        c.add_move(1.0, 3.0).unwrap();
        c.add_move(5.0, 6.0).unwrap();
        assert_eq!(c.move_key(3.0, 9.0), 5.0 - SHORTEST);
        assert_eq!(c.move_key(1.0, -2.0), 0.0);
    }
}

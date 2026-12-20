//! A value that can change over a clip's time: one number, or keyframes.

use serde::{Deserialize, Serialize};

/// How a keyframe moves on to the next one.
#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq, Eq, Default)]
pub enum Ease {
    #[default]
    Linear,
    /// Slow out of this key and slow into the next.
    Smooth,
    /// Stays at this key's value until the next key.
    Hold,
}

impl Ease {
    pub const ALL: [Ease; 3] = [Ease::Linear, Ease::Smooth, Ease::Hold];

    pub fn label(self) -> &'static str {
        match self {
            Ease::Linear => "일정하게",
            Ease::Smooth => "부드럽게",
            Ease::Hold => "멈춤",
        }
    }
}

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Key {
    /// Seconds from the clip's start.
    pub t: f64,
    pub v: f32,
    #[serde(default)]
    pub ease: Ease,
}

/// Keys within this many seconds of each other are the same key.
pub const KEY_TOL: f64 = 1.0 / 240.0;

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Anim {
    /// The value when there are no keys.
    pub value: f32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<Key>,
}

impl Anim {
    pub const fn new(value: f32) -> Self {
        Anim { value, keys: Vec::new() }
    }

    pub fn animated(&self) -> bool {
        !self.keys.is_empty()
    }

    /// The value at `t` seconds into the clip.
    pub fn at(&self, t: f64) -> f32 {
        let k = &self.keys;
        match k.len() {
            0 => self.value,
            _ if t <= k[0].t => k[0].v,
            n if t >= k[n - 1].t => k[n - 1].v,
            _ => {
                let i = k.partition_point(|x| x.t <= t) - 1;
                let (a, b) = (&k[i], &k[i + 1]);
                let u = ((t - a.t) / (b.t - a.t).max(1e-9)).clamp(0.0, 1.0) as f32;
                let u = match a.ease {
                    Ease::Linear => u,
                    Ease::Smooth => u * u * (3.0 - 2.0 * u),
                    Ease::Hold => 0.0,
                };
                a.v + (b.v - a.v) * u
            }
        }
    }

    pub fn key_at(&self, t: f64) -> Option<usize> {
        self.keys.iter().position(|k| (k.t - t).abs() < KEY_TOL)
    }

    /// Sets the value at `t`: the key there (made if the value is animated),
    /// or the one value.
    pub fn set(&mut self, t: f64, v: f32) {
        if self.keys.is_empty() {
            self.value = v;
        } else if let Some(i) = self.key_at(t) {
            self.keys[i].v = v;
        } else {
            self.insert(Key { t, v, ease: self.ease_at(t) });
        }
    }

    /// The way the motion runs at `t`: the key before's, or smooth (what
    /// a new key starts with).
    fn ease_at(&self, t: f64) -> Ease {
        self.keys.iter().rev().find(|k| k.t <= t).map_or(Ease::Smooth, |k| k.ease)
    }

    /// Adds a key at `t` with the value there, or takes the key there away.
    pub fn toggle_key(&mut self, t: f64) {
        if let Some(i) = self.key_at(t) {
            let v = self.keys[i].v;
            self.keys.remove(i);
            if self.keys.is_empty() {
                self.value = v;
            }
        } else {
            let v = self.at(t);
            let ease = self.ease_at(t);
            self.insert(Key { t, v, ease });
        }
    }

    fn insert(&mut self, key: Key) {
        let i = self.keys.partition_point(|k| k.t < key.t);
        self.keys.insert(i, key);
    }

    /// Moves every key by `dt` seconds (the clip's start moved the other way).
    pub fn shift(&mut self, dt: f64) {
        for k in &mut self.keys {
            k.t += dt;
        }
    }

    /// Scales key times (the clip's speed changed).
    pub fn scale_time(&mut self, f: f64) {
        for k in &mut self.keys {
            k.t *= f;
        }
    }

    /// The part from `t` on, with `t` as its new zero: the value at `t` is kept.
    pub fn split_off(&mut self, t: f64) -> Anim {
        let mut right = self.clone();
        if !self.keys.is_empty() {
            let v = self.at(t);
            if self.key_at(t).is_none() {
                let ease = self.ease_at(t);
                self.insert(Key { t, v, ease });
                right.insert(Key { t, v, ease });
            }
            right.shift(-t);
        }
        right
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_interpolate_and_hold_at_the_ends() {
        let mut a = Anim::new(1.0);
        assert_eq!(a.at(5.0), 1.0);
        a.toggle_key(0.0);
        a.set(2.0, 3.0);
        assert_eq!(a.keys.len(), 2);
        assert_eq!(a.at(-1.0), 1.0);
        assert_eq!(a.at(1.0), 2.0);
        assert_eq!(a.at(9.0), 3.0);
        a.keys[0].ease = Ease::Hold;
        assert_eq!(a.at(1.9), 1.0);
    }

    #[test]
    fn new_keys_run_smoothly_and_follow_the_one_before() {
        let mut a = Anim::new(0.0);
        a.toggle_key(0.0);
        assert_eq!(a.keys[0].ease, Ease::Smooth);
        a.keys[0].ease = Ease::Hold;
        a.set(2.0, 1.0);
        // A key put between takes the way the motion ran there.
        a.toggle_key(1.0);
        assert_eq!(a.keys[1].ease, Ease::Hold);
    }

    #[test]
    fn removing_the_last_key_keeps_its_value() {
        let mut a = Anim::new(1.0);
        a.toggle_key(1.0);
        a.set(1.0, 0.25);
        a.toggle_key(1.0);
        assert!(!a.animated());
        assert_eq!(a.value, 0.25);
    }

    #[test]
    fn split_keeps_the_motion_on_both_sides() {
        let mut a = Anim::new(0.0);
        a.toggle_key(0.0);
        a.keys[0].ease = Ease::Linear;
        a.set(4.0, 4.0);
        let b = a.split_off(1.0);
        assert_eq!(a.at(1.0), 1.0);
        assert_eq!(b.at(0.0), 1.0);
        assert_eq!(b.at(3.0), 4.0);
    }
}

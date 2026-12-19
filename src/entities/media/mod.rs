pub mod api;
pub mod library;

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::entities::project::model::{Id, Media, MediaKind};
use api::video::{self, Frame, VideoStream, fit};

/// Open decoders, one per clip on screen (the same file used twice reads
/// from two places), and pictures already read.
#[derive(Default)]
pub struct Decoders {
    streams: HashMap<Id, (VideoStream, Instant)>,
    pictures: HashMap<(Id, u32, u32), (Arc<Frame>, Instant)>,
}

impl Decoders {
    /// The clip's picture at source time `t`, no larger than (max_w, max_h).
    pub fn frame(&mut self, clip: Id, m: &Media, t: f64, max_w: u32, max_h: u32) -> Option<Arc<Frame>> {
        let now = Instant::now();
        match m.kind {
            MediaKind::Audio => None,
            MediaKind::Image => {
                let (w, h) = fit(m.width, m.height, max_w, max_h);
                if let Some((f, used)) = self.pictures.get_mut(&(m.id, w, h)) {
                    *used = now;
                    return Some(f.clone());
                }
                let f = Arc::new(video::load_picture(&m.path, w, h).ok()?);
                self.pictures.insert((m.id, w, h), (f.clone(), now));
                Some(f)
            }
            MediaKind::Video => {
                let (w, h) = fit(m.width, m.height, max_w, max_h);
                let t = t.clamp(0.0, (m.duration - 1.0 / m.fps.max(1.0)).max(0.0));
                let stale = self.streams.get(&clip).is_some_and(|(s, _)| (s.w, s.h) != (w, h));
                if stale || !self.streams.contains_key(&clip) {
                    let s = VideoStream::open(&m.path, t, w, h, m.fps.clamp(1.0, 120.0)).ok()?;
                    self.streams.insert(clip, (s, now));
                }
                let (s, used) = self.streams.get_mut(&clip)?;
                *used = now;
                s.get(t)
            }
        }
    }

    /// Closes what has not been asked for lately.
    pub fn prune(&mut self) {
        let now = Instant::now();
        self.streams.retain(|_, (_, used)| now - *used < Duration::from_secs(3));
        self.pictures.retain(|_, (_, used)| now - *used < Duration::from_secs(30));
    }
}

/// Decodes the sound of every file in the project that has some.
pub fn load_audio(p: &crate::entities::project::model::Project) -> crate::entities::render::mix::AudioMap {
    p.media
        .iter()
        .filter(|m| m.has_audio)
        .filter_map(|m| api::audio::decode(&m.path).ok().map(|a| (m.id, std::sync::Arc::new(a))))
        .collect()
}

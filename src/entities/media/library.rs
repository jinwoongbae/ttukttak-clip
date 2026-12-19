//! What is read from each file in the background once it is added: small
//! pictures along it and its sound.

use std::collections::HashSet;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, RwLock};

use super::api::audio;
use super::api::video::{self, Frame};
use crate::entities::project::model::{Id, Media, MediaKind};
use crate::entities::render::mix::AudioMap;

/// Height of the small pictures.
pub const THUMB_H: u32 = 54;

pub enum Loaded {
    /// Pictures spread evenly over the file.
    Strip(Id, Vec<Frame>),
    Sound(Id),
    Failed(Id, String),
}

pub struct Library {
    pub audio: Arc<RwLock<AudioMap>>,
    tx: Sender<Loaded>,
    rx: Receiver<Loaded>,
    started: HashSet<Id>,
    /// Files still being read.
    pub busy: HashSet<Id>,
}

impl Default for Library {
    fn default() -> Self {
        let (tx, rx) = channel();
        Library { audio: Default::default(), tx, rx, started: HashSet::new(), busy: HashSet::new() }
    }
}

impl Library {
    /// Starts reading the file, once.
    pub fn ensure(&mut self, m: &Media) {
        if !self.started.insert(m.id) {
            return;
        }
        self.busy.insert(m.id);
        let (m, tx, store) = (m.clone(), self.tx.clone(), self.audio.clone());
        std::thread::spawn(move || {
            if m.has_video() {
                let strip = if m.kind == MediaKind::Image {
                    video::load_picture(&m.path, THUMB_H * 4, THUMB_H).map(|f| vec![f]).unwrap_or_default()
                } else {
                    let n = (m.duration / 1.5).clamp(4.0, 80.0) as u32;
                    video::strip(&m.path, m.duration, m.width, m.height, n, THUMB_H)
                };
                let _ = tx.send(Loaded::Strip(m.id, strip));
            }
            if m.has_audio {
                match audio::decode(&m.path) {
                    Ok(a) => {
                        store.write().unwrap().insert(m.id, Arc::new(a));
                        let _ = tx.send(Loaded::Sound(m.id));
                    }
                    Err(e) => {
                        let _ = tx.send(Loaded::Failed(m.id, e));
                    }
                }
            } else {
                let _ = tx.send(Loaded::Sound(m.id));
            }
        });
    }

    /// What has arrived since the last call.
    pub fn poll(&mut self) -> Vec<Loaded> {
        let got: Vec<Loaded> = self.rx.try_iter().collect();
        for g in &got {
            if let Loaded::Sound(id) | Loaded::Failed(id, _) = g {
                self.busy.remove(id);
            }
        }
        got
    }

    pub fn sound(&self, id: Id) -> Option<Arc<audio::AudioData>> {
        self.audio.read().ok()?.get(&id).cloned()
    }
}

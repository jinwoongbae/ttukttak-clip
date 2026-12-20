//! Reading what new files hold, off the window's thread.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};

use crate::entities::media::api::probe::probe;
use crate::entities::project::model::Media;

/// Where a file goes once read: the library only, or onto the timeline.
#[derive(Clone, Copy, Debug)]
pub enum Place {
    Library,
    /// At this time; on this track when it suits.
    Timeline(f64, Option<usize>),
}

pub struct Importer {
    tx: Sender<(Result<Media, String>, Place)>,
    rx: Receiver<(Result<Media, String>, Place)>,
    pub pending: usize,
}

impl Default for Importer {
    fn default() -> Self {
        let (tx, rx) = channel();
        Importer { tx, rx, pending: 0 }
    }
}

impl Importer {
    /// Files dropped one after another on the timeline follow each other there.
    pub fn add(&mut self, files: Vec<PathBuf>, place: Place) {
        self.pending += files.len();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            for f in files {
                let _ = tx.send((probe(&f), place));
            }
        });
    }

    pub fn poll(&mut self) -> Vec<(Result<Media, String>, Place)> {
        let got: Vec<_> = self.rx.try_iter().collect();
        self.pending -= got.len().min(self.pending);
        got
    }
}

/// Files a file dialog offers.
pub const EXTENSIONS: &[&str] = &[
    // video
    "mp4", "mov", "mkv", "avi", "webm", "m4v", "wmv", "mts", "m2ts", "ts", "flv", "mpg", "mpeg", "3gp", "mxf", "vob",
    // sound
    "mp3", "wav", "m4a", "aac", "flac", "ogg", "opus", "wma",
    // pictures
    "png", "jpg", "jpeg", "bmp", "gif", "webp", "tif", "tiff",
];

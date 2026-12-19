//! New, open, save, import; files dropped on the window; closing.

use std::path::PathBuf;

use eframe::egui;

use super::{App, Then};
use crate::entities::project::api;
use crate::features::history::model::History;
use crate::features::import::model::{EXTENSIONS, Place};

impl App {
    /// Opens a project file in its own tab (the empty one on screen is
    /// used; a file already open is shown), or brings a media file into
    /// the project on screen.
    pub(super) fn open_path(&mut self, path: PathBuf) {
        if path.extension().is_some_and(|e| e.eq_ignore_ascii_case(api::EXT)) {
            if let Some(i) = self.tab_of(&path) {
                self.switch_to(i);
                self.status = format!("이미 열려 있습니다: {}", path.display());
                return;
            }
            let loaded = api::load(&path);
            if loaded.is_ok() && !self.untouched() {
                self.new_tab();
            }
            match loaded {
                Ok(p) => {
                    self.player.pause();
                    self.project = p;
                    self.saved = self.project.clone();
                    self.history = History::new(&self.project);
                    self.path = Some(path.clone());
                    self.playhead = 0.0;
                    self.selected.clear();
                    self.strips.clear();
                    for m in self.project.media.clone() {
                        self.library.ensure(&m);
                    }
                    let missing: Vec<String> = self.project.media.iter().filter(|m| !m.path.exists()).map(|m| m.name()).collect();
                    self.status = if missing.is_empty() { format!("열었습니다: {}", path.display()) } else { format!("찾을 수 없는 파일 {}개: {}", missing.len(), missing.join(", ")) };
                    self.timeline.scroll = 0.0;
                    self.timeline.fit_later = true;
                }
                Err(e) => self.status = e,
            }
        } else {
            self.importer.add(vec![path], Place::Library);
        }
    }

    pub(super) fn open_dialog_or(&mut self, path: Option<PathBuf>) {
        let paths = match path {
            Some(p) => vec![p],
            None => rfd::FileDialog::new().add_filter("뚝딱클립 프로젝트", &[api::EXT]).pick_files().unwrap_or_default(),
        };
        for p in paths {
            self.open_path(p);
        }
    }

    /// Saves (asking where when there is no file yet, or `as_new`).
    pub(super) fn save(&mut self, as_new: bool) -> bool {
        let path = match (&self.path, as_new) {
            (Some(p), false) => Some(p.clone()),
            _ => rfd::FileDialog::new().add_filter("뚝딱클립 프로젝트", &[api::EXT]).set_file_name("새 프로젝트.ttv").save_file().map(|p| p.with_extension(api::EXT)),
        };
        let Some(path) = path else { return false };
        match api::save(&self.project, &path) {
            Ok(()) => {
                self.saved = self.project.clone();
                self.status = format!("저장했습니다: {}", path.display());
                self.path = Some(path);
                true
            }
            Err(e) => {
                self.status = e;
                false
            }
        }
    }

    pub(super) fn import_dialog(&mut self) {
        if let Some(files) = rfd::FileDialog::new().add_filter("영상·소리·그림", &EXTENSIONS).add_filter("모든 파일", &["*"]).pick_files() {
            self.importer.add(files, Place::Library);
        }
    }

    /// Files dropped on the window, the close button.
    pub(super) fn outside_events(&mut self, ctx: &egui::Context) {
        let (dropped, pos): (Vec<PathBuf>, Option<egui::Pos2>) = ctx.input(|i| (i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect(), i.pointer.hover_pos()));
        if !dropped.is_empty() {
            let (projects, media): (Vec<PathBuf>, Vec<PathBuf>) = dropped.into_iter().partition(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case(api::EXT)));
            for p in projects {
                self.open_path(p);
            }
            if !media.is_empty() {
                let place = pos.and_then(|p| self.timeline.place_at(p)).map_or(Place::Library, |(t, track)| Place::Timeline(t, track));
                let n = media.len();
                self.importer.add(media, place);
                self.status = format!("파일 {n}개를 읽는 중…");
            }
        }
        // Closing the window: each project with changes is shown and asked about in turn.
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_close && self.capture.is_none()
            && let Some(i) = self.first_dirty()
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.switch_to(i);
            self.ask_save = Some(Then::Close);
        }
    }
}

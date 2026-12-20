//! Project tabs: each open project keeps its own timeline, history, files
//! read, player and view; switching swaps them in and out of the window.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use super::*;

/// A project not on screen, with everything that belongs to it.
pub(super) struct Session {
    project: Project,
    path: Option<PathBuf>,
    saved: Project,
    history: History,
    playhead: f64,
    selected: Vec<Id>,
    clipboard: Option<(Vec<(usize, Clip)>, f64)>,
    library: Library,
    importer: Importer,
    strips: HashMap<Id, Strip>,
    player: Player,
    shared: Arc<Project>,
    viewer: Viewer,
    timeline: Timeline,
    status: String,
    export: Option<ExportDialog>,
    windows: Vec<side::ClipWindow>,
}

impl Session {
    /// An empty project, with its own player (and so its own sound and pictures).
    pub(super) fn fresh(ctx: &egui::Context) -> Session {
        let library = Library::default();
        let c = ctx.clone();
        let player = Player::new(library.audio.clone(), move || c.request_repaint());
        let project = Project::new();
        Session {
            saved: project.clone(),
            history: History::new(&project),
            shared: Arc::new(project.clone()),
            project,
            path: None,
            playhead: 0.0,
            selected: Vec::new(),
            clipboard: None,
            library,
            importer: Importer::default(),
            strips: HashMap::new(),
            player,
            viewer: Viewer::default(),
            timeline: Timeline::default(),
            status: String::new(),
            export: None,
            windows: Vec::new(),
        }
    }

    fn name(&self) -> String {
        tab_name(&self.path)
    }
}

fn tab_name(path: &Option<PathBuf>) -> String {
    path.as_ref().and_then(|p| p.file_stem()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "새 프로젝트".into())
}

impl App {
    /// Trades the project on screen for `s`.
    fn swap(&mut self, s: &mut Session) {
        self.player.pause();
        std::mem::swap(&mut self.project, &mut s.project);
        std::mem::swap(&mut self.path, &mut s.path);
        std::mem::swap(&mut self.saved, &mut s.saved);
        std::mem::swap(&mut self.history, &mut s.history);
        std::mem::swap(&mut self.playhead, &mut s.playhead);
        std::mem::swap(&mut self.selected, &mut s.selected);
        std::mem::swap(&mut self.clipboard, &mut s.clipboard);
        std::mem::swap(&mut self.library, &mut s.library);
        std::mem::swap(&mut self.importer, &mut s.importer);
        std::mem::swap(&mut self.strips, &mut s.strips);
        std::mem::swap(&mut self.player, &mut s.player);
        std::mem::swap(&mut self.shared, &mut s.shared);
        std::mem::swap(&mut self.viewer, &mut s.viewer);
        std::mem::swap(&mut self.timeline, &mut s.timeline);
        std::mem::swap(&mut self.status, &mut s.status);
        std::mem::swap(&mut self.export, &mut s.export);
        std::mem::swap(&mut self.windows, &mut s.windows);
        self.busy = false;
    }

    pub(super) fn switch_to(&mut self, i: usize) {
        if i == self.cur || i >= self.tabs.len() {
            return;
        }
        let Some(mut next) = self.tabs[i].take() else { return };
        self.swap(&mut next);
        self.tabs[self.cur] = Some(next);
        self.cur = i;
    }

    /// A new empty project in a tab right of the one on screen.
    pub(super) fn new_tab(&mut self) {
        let mut s = Session::fresh(&self.ctx);
        self.swap(&mut s);
        self.tabs[self.cur] = Some(s);
        self.tabs.insert(self.cur + 1, None);
        self.cur += 1;
        self.status = "새 프로젝트".into();
    }

    /// The tab on screen is a new project nobody has touched.
    pub(super) fn untouched(&self) -> bool {
        self.path.is_none() && !self.dirty() && self.project.media.is_empty() && self.project.tracks.iter().all(|t| t.clips.is_empty())
    }

    /// The tab showing this file, if one does.
    pub(super) fn tab_of(&self, path: &std::path::Path) -> Option<usize> {
        let same = |p: &Option<PathBuf>| p.as_deref().is_some_and(|q| q == path || (q.canonicalize().ok().is_some() && q.canonicalize().ok() == path.canonicalize().ok()));
        (0..self.tabs.len()).find(|&i| match &self.tabs[i] {
            Some(s) => same(&s.path),
            None => same(&self.path),
        })
    }

    /// Closes a tab, asking first when it has unsaved changes.
    pub(super) fn close_tab(&mut self, i: usize) {
        self.switch_to(i);
        if self.dirty() {
            self.ask_save = Some(Then::CloseTab);
        } else {
            self.close_now();
        }
    }

    /// Closes the tab on screen; the last one becomes an empty project.
    pub(super) fn close_now(&mut self) {
        if self.tabs.len() == 1 {
            self.swap(&mut Session::fresh(&self.ctx));
            return;
        }
        self.tabs.remove(self.cur);
        self.cur = self.cur.min(self.tabs.len() - 1);
        if let Some(mut s) = self.tabs[self.cur].take() {
            self.swap(&mut s);
        }
    }

    /// A tab with unsaved changes (the one on screen first).
    pub(super) fn first_dirty(&self) -> Option<usize> {
        if self.dirty() {
            return Some(self.cur);
        }
        self.tabs.iter().position(|t| t.as_ref().is_some_and(|s| s.project != s.saved))
    }

    pub(super) fn tab_bar(&mut self, ui: &mut egui::Ui) {
        use crate::widgets::tab_bar::{self, Action, Tab};
        let tabs: Vec<Tab> = self
            .tabs
            .iter()
            .map(|t| match t {
                Some(s) => Tab { name: s.name(), dirty: s.project != s.saved, path: s.path.clone() },
                None => Tab { name: tab_name(&self.path), dirty: self.dirty(), path: self.path.clone() },
            })
            .collect();
        match tab_bar::show(ui, &tabs, self.cur) {
            Some(Action::Close(i)) => self.close_tab(i),
            Some(Action::Switch(i)) => self.switch_to(i),
            Some(Action::New) => self.new_tab(),
            None => {}
        }
    }
}

//! Keyboard shortcuts (when no text box has the keyboard).

use eframe::egui::{self, Key, KeyboardShortcut, Modifiers};

use super::App;

const fn cmd(k: Key) -> KeyboardShortcut {
    KeyboardShortcut::new(Modifiers::COMMAND, k)
}

const fn cmd_shift(k: Key) -> KeyboardShortcut {
    KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), k)
}

impl App {
    pub(super) fn keys(&mut self, ctx: &egui::Context) {
        // File commands work even in a text box.
        let pressed = |s: KeyboardShortcut| ctx.input_mut(|i| i.consume_shortcut(&s));
        if pressed(cmd_shift(Key::S)) {
            self.save(true);
        } else if pressed(cmd(Key::S)) {
            self.save(false);
        }
        if pressed(cmd(Key::O)) {
            self.open_dialog_or(None);
        }
        if pressed(cmd(Key::N)) {
            self.new_tab();
        }
        if pressed(cmd(Key::W)) {
            self.close_tab(self.cur);
        }
        // Ctrl+Tab / Ctrl+Shift+Tab: the next or previous tab.
        if pressed(KeyboardShortcut::new(Modifiers::CTRL.plus(Modifiers::SHIFT), Key::Tab)) && self.tabs.len() > 1 {
            self.switch_to((self.cur + self.tabs.len() - 1) % self.tabs.len());
        } else if pressed(KeyboardShortcut::new(Modifiers::CTRL, Key::Tab)) && self.tabs.len() > 1 {
            self.switch_to((self.cur + 1) % self.tabs.len());
        }
        if pressed(cmd(Key::I)) {
            self.import_dialog();
        }
        if pressed(cmd(Key::E)) {
            self.open_export();
        }
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        if pressed(cmd_shift(Key::Z)) || pressed(cmd(Key::Y)) {
            if self.history.redo(&mut self.project) {
                self.status = "다시 했습니다".into();
            }
        } else if pressed(cmd(Key::Z)) && self.history.undo(&mut self.project) {
            self.status = "되돌렸습니다".into();
        }
        if pressed(cmd(Key::C)) {
            self.copy();
        }
        if pressed(cmd(Key::X)) {
            self.copy();
            self.project.delete(&self.selected);
            self.selected.clear();
        }
        if pressed(cmd(Key::V)) {
            self.paste();
        }
        if pressed(cmd(Key::A)) {
            self.selected = self.project.tracks.iter().filter(|t| !t.locked).flat_map(|t| t.clips.iter().map(|c| c.id)).collect();
        }
        if pressed(cmd(Key::K)) {
            self.split();
        }
        let fd = self.project.frame_dur();
        // Taken here, so a button that has the focus does not also act on them.
        let (space, left, right) = ctx.input_mut(|i| {
            let any = |i: &mut egui::InputState, k: Key| i.consume_key(Modifiers::NONE, k) || i.consume_key(Modifiers::SHIFT, k);
            (any(i, Key::Space), any(i, Key::ArrowLeft), any(i, Key::ArrowRight))
        });
        let (s, del, back, home, end, plus, minus, shift, esc) = ctx.input(|i| {
            (
                i.key_pressed(Key::S) && i.modifiers.is_none(),
                i.key_pressed(Key::Delete),
                i.key_pressed(Key::Backspace),
                i.key_pressed(Key::Home),
                i.key_pressed(Key::End),
                i.key_pressed(Key::Plus) || i.key_pressed(Key::Equals),
                i.key_pressed(Key::Minus),
                i.modifiers.shift,
                i.key_pressed(Key::Escape),
            )
        });
        if space {
            self.toggle_play();
        }
        if s {
            self.split();
        }
        if (del || back) && !self.selected.is_empty() {
            if shift {
                self.project.ripple_delete(&self.selected);
            } else {
                self.project.delete(&self.selected);
            }
            self.selected.clear();
        }
        let step = if shift { 1.0 } else { fd };
        if left {
            self.seek(self.playhead - step);
        }
        if right {
            self.seek(self.playhead + step);
        }
        if home {
            self.seek(0.0);
        }
        if end {
            self.seek(self.project.duration());
        }
        if plus {
            self.timeline.zoom_by(1.4, self.playhead);
        }
        if minus {
            self.timeline.zoom_by(1.0 / 1.4, self.playhead);
        }
        if esc {
            // First Esc stops waiting for a movement's stretch.
            if self.timeline.making.take().is_none() {
                self.selected.clear();
            }
        }
    }

    fn copy(&mut self) {
        let mut items = Vec::new();
        for &id in &self.selected {
            if let Some((ti, ci)) = self.project.find(id) {
                items.push((ti, self.project.tracks[ti].clips[ci].clone()));
            }
        }
        if let Some(first) = items.iter().map(|(_, c)| c.start).reduce(f64::min) {
            self.status = format!("클립 {}개를 복사했습니다", items.len());
            self.clipboard = Some((items, first));
        }
    }

    /// Puts copied clips at the playhead, on their own tracks (over what is there).
    fn paste(&mut self) {
        let Some((items, first)) = self.clipboard.clone() else { return };
        let mut new = Vec::new();
        for (ti, mut c) in items {
            if ti >= self.project.tracks.len() || self.project.tracks[ti].locked {
                continue;
            }
            c.id = self.project.alloc();
            c.start = self.project.snap_frame(self.playhead + (c.start - first));
            let (id, s, e) = (c.id, c.start, c.end());
            self.project.tracks[ti].clips.push(c);
            self.project.clear_range(ti, s, e, id);
            self.project.tracks[ti].sort();
            new.push(id);
        }
        if !new.is_empty() {
            self.status = format!("클립 {}개를 붙여 넣었습니다", new.len());
            self.selected = new;
        }
    }
}

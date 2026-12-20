//! `--capture <out.png>`: a screenshot of the window once the files are read,
//! then quit. TTV_SELECT=n selects the n-th clip (counted over all tracks),
//! TTV_AT=seconds moves the playhead, TTV_SHOW=export|settings opens that window, TTV_PLAY starts playing,
//! TTV_TAB=text|transitions opens that tab of the left panel, TTV_GRID shows the grid,
//! TTV_ALSO=project opens another project in a tab, TTV_PAGE=move|sound|effects
//! opens that page of the clip's settings, TTV_DETACH=n,m puts those clips' settings in windows of their own.

use eframe::egui;

use super::App;

impl App {
    pub(super) fn checks(&mut self, ctx: &egui::Context) {
        let Some(out) = self.capture.clone() else { return };
        self.allow_close = true;
        if self.frames == 3 {
            if let Ok(t) = std::env::var("TTV_AT").map(|v| v.parse::<f64>().unwrap_or(0.0)) {
                self.seek(t);
            }
            if let Ok(n) = std::env::var("TTV_SELECT").map(|v| v.parse::<usize>().unwrap_or(0)) {
                let ids: Vec<_> = self.project.tracks.iter().flat_map(|t| t.clips.iter().map(|c| c.id)).collect();
                if let Some(&id) = ids.get(n) {
                    self.selected = vec![id];
                }
            }
            if std::env::var("TTV_PLAY").is_ok() {
                self.toggle_play();
            }
            if let Ok(p) = std::env::var("TTV_ALSO") {
                self.open_path(p.into());
            }
            if std::env::var("TTV_GRID").is_ok() {
                self.grid.show = true;
            }
            match std::env::var("TTV_TAB").as_deref() {
                Ok("text") => self.tab = crate::widgets::library::Tab::Text,
                Ok("transitions") => self.tab = crate::widgets::library::Tab::Transitions,
                _ => {}
            }
            match std::env::var("TTV_PAGE").as_deref() {
                Ok("move") => self.insp_page = crate::widgets::inspector::Page::Move,
                Ok("sound") => self.insp_page = crate::widgets::inspector::Page::Sound,
                Ok("effects") => self.insp_page = crate::widgets::inspector::Page::Effects,
                _ => {}
            }
            if let Ok(list) = std::env::var("TTV_DETACH") {
                let ids: Vec<_> = self.project.tracks.iter().flat_map(|t| t.clips.iter().map(|c| c.id)).collect();
                for n in list.split(',').filter_map(|n| n.trim().parse::<usize>().ok()) {
                    if let Some(&id) = ids.get(n) {
                        self.windows.push(super::side::ClipWindow { id, page: self.insp_page });
                    }
                }
            }
            match std::env::var("TTV_SHOW").as_deref() {
                Ok("export") => self.open_export(),
                Ok("settings") => self.selected.clear(),
                _ => {}
            }
        }
        // Once everything has arrived (or after a while), and a few frames on.
        let settled = self.library.busy.is_empty() && self.importer.pending == 0;
        if self.shot_at.is_none() && self.frames > 10 && (settled || self.frames > 900) {
            self.shot_at = Some(self.frames + 20);
        }
        if self.shot_at == Some(self.frames) {
            let c2 = ctx.clone();
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |img| {
                let [w, h] = img.resolution();
                let bytes: Vec<u8> = img.pixels().iter().flat_map(|c| c.to_array()).collect();
                if let Some(buf) = image::RgbaImage::from_raw(w as u32, h as u32, bytes) {
                    let _ = buf.save(&out);
                }
                c2.send_viewport_cmd(egui::ViewportCommand::Close);
                c2.request_repaint();
            })));
        }
        ctx.request_repaint();
    }
}

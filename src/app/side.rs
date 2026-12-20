//! The settings (속성 / 프로젝트) in the right panel. A clip's settings (속성)
//! can be put in a window of their own, anywhere, even on another screen:
//! one window a clip, each kept to its clip whatever is chosen. Choosing a
//! clip that has one brings it to the front; the panel keeps the project's.

use eframe::egui::{self, RichText};

use super::App;
use crate::entities::project::model::Id;
use crate::features::project_settings;
use crate::shared::ui::controls::icon_label_button;
use crate::shared::ui::icons::Icon;
use crate::shared::ui::theme;
use crate::widgets::inspector::{self, Page};

/// A clip's settings in a window of their own.
pub(super) struct ClipWindow {
    pub id: Id,
    pub page: Page,
}

fn viewport_id(id: Id) -> egui::ViewportId {
    egui::ViewportId::from_hash_of(("clip_settings", id))
}

impl App {
    /// Draws the panel and every clip window; what each clip's settings asked for.
    pub(super) fn settings(&mut self, ui: &mut egui::Ui) -> Vec<(Id, inspector::Out)> {
        let mut outs = Vec::new();
        // A window whose clip is gone goes with it.
        self.windows.retain(|w| self.project.find(w.id).is_some());
        let windowed = self.windowed_choice();
        if windowed != self.raised {
            // Not in the middle of a press, so a drag on the timeline goes on.
            if !ui.input(|i| i.pointer.any_down()) {
                if let Some(id) = windowed {
                    ui.ctx().send_viewport_cmd_to(viewport_id(id), egui::ViewportCommand::Focus);
                }
                self.raised = windowed;
            }
        }
        if let Some(o) = egui::Panel::right("inspector")
            .resizable(true)
            .default_size(320.0)
            .size_range(240.0..=560.0)
            .frame(egui::Frame::new().fill(theme::PANEL).inner_margin(egui::Margin::same(10)))
            .show(ui, |ui| self.panel_body(ui))
            .inner
        {
            outs.push(o);
        }
        let mut close = Vec::new();
        for i in 0..self.windows.len() {
            let id = self.windows[i].id;
            let name = self.project.clip(id).map(|c| c.name.clone()).unwrap_or_default();
            let builder = egui::ViewportBuilder::default()
                .with_title(format!("속성: {name} - 뚝딱클립"))
                .with_inner_size([380.0, 680.0])
                .with_min_inner_size([300.0, 360.0])
                .with_icon(eframe::icon_data::from_png_bytes(include_bytes!("../../assets/icon.png")).unwrap_or_default());
            let (o, back) = ui.ctx().show_viewport_immediate(viewport_id(id), builder, |ui, _| {
                let mut back = ui.input(|i| i.viewport().close_requested());
                let o = egui::CentralPanel::default()
                    .frame(egui::Frame::new().fill(theme::PANEL).inner_margin(egui::Margin::same(10)))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("속성").strong().size(14.5));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                back |= icon_label_button(ui, Icon::DockIn, "붙이기", "이 창을 닫고 메인 화면 오른쪽에서 이 클립을 고릅니다").clicked();
                            });
                        });
                        ui.separator();
                        let making = self.timeline.making == Some(id);
                        inspector::show(ui, &mut self.project, id, self.playhead, making, &mut self.windows[i].page)
                    })
                    .inner;
                (o, back)
            });
            outs.push((id, o));
            if back {
                close.push(id);
            }
        }
        for id in close {
            self.windows.retain(|w| w.id != id);
            // 붙이기 or closing: the clip's settings come back to the panel.
            self.selected = vec![id];
        }
        outs
    }

    /// The one clip chosen, if its settings are in a window.
    fn windowed_choice(&self) -> Option<Id> {
        match self.selected.as_slice() {
            [id] if self.windows.iter().any(|w| w.id == *id) => Some(*id),
            _ => None,
        }
    }

    /// The panel: the chosen clip's settings, or the project's when none is
    /// chosen or the chosen one's are in a window.
    fn panel_body(&mut self, ui: &mut egui::Ui) -> Option<(Id, inspector::Out)> {
        let clip = match self.selected.as_slice() {
            [id] if self.windowed_choice().is_none() => Some(*id),
            _ => None,
        };
        let project = self.selected.is_empty() || self.windowed_choice().is_some();
        ui.horizontal(|ui| {
            ui.label(RichText::new(if project { "프로젝트" } else { "속성" }).strong().size(14.5));
            if project {
                return;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some(id) = clip
                    && icon_label_button(ui, Icon::PopOut, "떼어내기", "이 클립의 속성을 따로 창으로 띄웁니다.\n클립마다 창을 하나씩 띄워 두고 각각 고칠 수 있고, 옮기거나 다른 모니터에 둘 수 있습니다.\n그 클립을 고르면 창이 앞으로 나옵니다").clicked()
                {
                    let page = self.insp_page;
                    self.windows.push(ClipWindow { id, page });
                }
                if ui.small_button("✕ 선택 해제").on_hover_text("클립 고르기를 풉니다 (Esc, 또는 타임라인·미리보기의 빈 곳 클릭)\n풀면 여기에 프로젝트 설정이 나옵니다").clicked() {
                    self.selected.clear();
                }
            });
        });
        ui.separator();
        if project {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| project_settings::ui::show(ui, &mut self.project));
            return None;
        }
        match clip {
            Some(id) => Some((id, inspector::show(ui, &mut self.project, id, self.playhead, self.timeline.making == Some(id), &mut self.insp_page))),
            None => {
                ui.label(format!("클립 {}개를 골랐습니다", self.selected.len()));
                None
            }
        }
    }
}

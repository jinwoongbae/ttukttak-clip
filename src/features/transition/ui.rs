//! The 전환 list and the clip's transition settings.

use eframe::egui::{self, RichText, vec2};

use crate::entities::project::model::{Clip, Transition, TransitionKind};
use crate::shared::ui::controls::section;
use crate::shared::ui::theme;

/// The kinds to choose from; disabled until a clip is selected.
pub fn list(ui: &mut egui::Ui, enabled: bool) -> Option<TransitionKind> {
    let mut pick = None;
    ui.label(RichText::new(if enabled { "눌러서 고른 클립의 앞에 넣습니다" } else { "먼저 타임라인에서 클립을 고르세요" }).small().color(if enabled { theme::TEXT_DIM } else { theme::WARN }));
    ui.add_space(4.0);
    ui.columns(2, |cols| {
        for (i, k) in TransitionKind::ALL.iter().enumerate() {
            let ui = &mut cols[i % 2];
            if ui.add_enabled(enabled, egui::Button::new(k.label()).min_size(vec2(ui.available_width(), 34.0))).clicked() {
                pick = Some(*k);
            }
        }
    });
    pick
}

/// The section in the clip's settings.
pub fn section_ui(ui: &mut egui::Ui, c: &mut Clip) {
    section(ui, "전환 (이 클립으로 들어올 때)", false, |ui| {
        let mut on = c.transition.is_some();
        if ui.checkbox(&mut on, "전환 쓰기").changed() {
            c.transition = on.then_some(Transition { kind: TransitionKind::Dissolve, dur: super::model::DEFAULT_DUR });
        }
        if let Some(tr) = &mut c.transition {
            egui::Grid::new("tr").num_columns(2).spacing([8.0, 5.0]).show(ui, |ui| {
                ui.label("종류");
                egui::ComboBox::from_id_salt("trkind").selected_text(tr.kind.label()).show_ui(ui, |ui| {
                    for k in TransitionKind::ALL {
                        ui.selectable_value(&mut tr.kind, k, k.label());
                    }
                });
                ui.end_row();
                ui.label("길이");
                ui.add(egui::DragValue::new(&mut tr.dur).range(0.1..=5.0).speed(0.02).suffix(" 초").max_decimals(2));
                ui.end_row();
            });
        }
    });
}

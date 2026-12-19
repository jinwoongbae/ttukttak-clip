//! 속도: how fast the clip plays.

use eframe::egui::{self, RichText};

use crate::shared::ui::controls::section;
use crate::shared::ui::theme;

/// Returns the speed asked for (the project applies it: the clip's length follows).
pub fn section_ui(ui: &mut egui::Ui, speed: f64) -> Option<f64> {
    let mut new = None;
    section(ui, "속도", false, |ui| {
        ui.horizontal(|ui| {
            let mut s = speed;
            if ui.add(egui::DragValue::new(&mut s).range(0.1..=16.0).speed(0.01).prefix("×").max_decimals(2)).changed() {
                new = Some(s);
            }
            for v in [0.5, 1.0, 1.5, 2.0, 4.0] {
                if ui.selectable_label((speed - v).abs() < 1e-6, format!("×{v}")).clicked() {
                    new = Some(v);
                }
            }
        });
        ui.label(RichText::new("속도를 바꾸면 소리 높이도 함께 바뀝니다").small().color(theme::TEXT_DIM));
    });
    new
}

//! 색 보정: brightness, contrast, saturation, warmth, and a few looks.

use eframe::egui;

use crate::entities::project::model::{Clip, ColorAdjust};
use crate::entities::project::ui::anim_row;
use crate::shared::ui::controls::section;

/// Returns a clip time to move the playhead to (a keyframe jump).
pub fn section_ui(ui: &mut egui::Ui, c: &mut Clip, local: f64) -> Option<f64> {
    let mut jump = None;
    let col = &mut c.color;
    section(ui, "색 보정", false, |ui| {
        egui::Grid::new("color").num_columns(3).spacing([6.0, 5.0]).show(ui, |ui| {
            jump = jump.or(anim_row(ui, "밝기", &mut col.brightness, local, 100.0, -100.0..=100.0, "", 0.0, 0.5));
            jump = jump.or(anim_row(ui, "대비", &mut col.contrast, local, 100.0, -100.0..=100.0, "", 0.0, 0.5));
            jump = jump.or(anim_row(ui, "채도", &mut col.saturation, local, 100.0, -100.0..=100.0, "", 0.0, 0.5));
            jump = jump.or(anim_row(ui, "색온도", &mut col.temperature, local, 100.0, -100.0..=100.0, "", 0.0, 0.5));
        });
        ui.horizontal(|ui| {
            if ui.small_button("흑백").clicked() {
                col.saturation.set(local, -1.0);
            }
            if ui.small_button("따뜻하게").clicked() {
                col.temperature.set(local, 0.35);
                col.saturation.set(local, 0.1);
            }
            if ui.small_button("시원하게").clicked() {
                col.temperature.set(local, -0.35);
            }
            if ui.small_button("처음대로").clicked() {
                *col = ColorAdjust::default();
            }
        });
    });
    jump
}

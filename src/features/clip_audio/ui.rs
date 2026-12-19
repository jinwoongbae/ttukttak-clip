//! 소리: the clip's volume, and fading in and out (pictures too).

use eframe::egui::{self, RichText};

use crate::entities::project::model::Clip;
use crate::entities::project::ui::anim_row;
use crate::shared::ui::controls::section;
use crate::shared::ui::theme;

/// `heard`: the clip's sound plays (it has some, and it was not moved off).
/// Returns a clip time to move the playhead to (a keyframe jump).
pub fn section_ui(ui: &mut egui::Ui, c: &mut Clip, local: f64, heard: bool) -> Option<f64> {
    let mut jump = None;
    if heard {
        section(ui, "소리", true, |ui| {
            egui::Grid::new("sound").num_columns(3).spacing([6.0, 5.0]).show(ui, |ui| {
                jump = anim_row(ui, "음량", &mut c.volume, local, 100.0, 0.0..=400.0, " %", 1.0, 0.5);
            });
        });
    } else if c.audio_detached {
        ui.label(RichText::new("이 클립의 소리는 오디오 트랙으로 분리되어 있습니다").small().color(theme::TEXT_DIM));
    }
    section(ui, "나타나기·사라지기", false, |ui| {
        egui::Grid::new("fades").num_columns(2).spacing([8.0, 5.0]).show(ui, |ui| {
            let max = c.len;
            ui.label("페이드 인");
            ui.add(egui::DragValue::new(&mut c.fade_in).range(0.0..=max).speed(0.02).suffix(" 초").max_decimals(2));
            ui.end_row();
            ui.label("페이드 아웃");
            ui.add(egui::DragValue::new(&mut c.fade_out).range(0.0..=max).speed(0.02).suffix(" 초").max_decimals(2));
            ui.end_row();
        });
    });
    jump
}

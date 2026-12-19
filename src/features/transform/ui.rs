//! 화면: where the clip sits, how large, turned, how see-through.

use eframe::egui;

use crate::entities::project::model::{Clip, Media, Transform};
use crate::entities::project::ui::anim_row;
use crate::shared::ui::controls::section;

/// Returns a clip time to move the playhead to (a keyframe jump).
pub fn section_ui(ui: &mut egui::Ui, c: &mut Clip, local: f64, media: Option<&Media>, pw: f32, ph: f32) -> Option<f64> {
    let mut jump = None;
    section(ui, "화면", true, |ui| {
        let tr = &mut c.transform;
        egui::Grid::new("transform").num_columns(3).spacing([6.0, 5.0]).show(ui, |ui| {
            jump = jump.or(anim_row(ui, "가로 위치", &mut tr.x, local, 1.0, -pw * 2.0..=pw * 2.0, " px", 0.0, 1.0));
            jump = jump.or(anim_row(ui, "세로 위치", &mut tr.y, local, 1.0, -ph * 2.0..=ph * 2.0, " px", 0.0, 1.0));
            jump = jump.or(anim_row(ui, "크기", &mut tr.scale, local, 100.0, 1.0..=2000.0, " %", 1.0, 0.5));
            jump = jump.or(anim_row(ui, "회전", &mut tr.rotation, local, 1.0, -3600.0..=3600.0, "°", 0.0, 0.5));
            jump = jump.or(anim_row(ui, "불투명도", &mut tr.opacity, local, 100.0, 0.0..=100.0, " %", 1.0, 0.5));
        });
        ui.horizontal(|ui| {
            if media.is_some_and(|m| m.has_video() && !same_shape(m, pw, ph)) {
                ui.label("화면에");
                if ui.add(egui::Button::selectable(!c.fill, "맞추기")).on_hover_text("그림 전체가 보이게 (남는 곳은 배경색 띠)").clicked() {
                    c.fill = false;
                }
                if ui.add(egui::Button::selectable(c.fill, "채우기")).on_hover_text("띠 없이 화면을 꽉 채우게 (넘치는 가장자리는 잘림)").clicked() {
                    c.fill = true;
                }
                ui.add_space(6.0);
            }
            if ui.small_button("처음대로").clicked() {
                c.transform = Transform::default();
                c.fill = false;
            }
        });
    });
    jump
}

/// Whether the picture has the frame's proportions (fitting and filling
/// then look the same).
pub fn same_shape(m: &Media, pw: f32, ph: f32) -> bool {
    let (mw, mh) = (m.width.max(1) as f32, m.height.max(1) as f32);
    ((mw / mh) / (pw / ph) - 1.0).abs() < 0.01
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::project::model::MediaKind;

    #[test]
    fn the_choice_shows_only_when_shapes_differ() {
        let m = |w, h| Media { id: 1, path: "a".into(), kind: MediaKind::Video, duration: 1.0, width: w, height: h, fps: 30.0, has_audio: false };
        assert!(same_shape(&m(1280, 720), 1920.0, 1080.0));
        assert!(!same_shape(&m(1080, 1920), 1920.0, 1080.0));
    }
}

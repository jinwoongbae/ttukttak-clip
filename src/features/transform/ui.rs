//! 화면: where the clip sits, how large, turned, how see-through.

use eframe::egui;

use crate::entities::project::model::{Clip, Media, Transform};
use crate::entities::project::ui::anim_row;
use crate::shared::ui::controls::section;

/// Returns a clip time to move the playhead to (a keyframe jump).
pub fn section_ui(ui: &mut egui::Ui, c: &mut Clip, local: f64, media: Option<&Media>, pw: f32, ph: f32) -> Option<f64> {
    let mut jump = None;
    let tr = &mut c.transform;
    section(ui, "화면", true, |ui| {
        egui::Grid::new("transform").num_columns(3).spacing([6.0, 5.0]).show(ui, |ui| {
            jump = jump.or(anim_row(ui, "가로 위치", &mut tr.x, local, 1.0, -pw * 2.0..=pw * 2.0, " px", 0.0, 1.0));
            jump = jump.or(anim_row(ui, "세로 위치", &mut tr.y, local, 1.0, -ph * 2.0..=ph * 2.0, " px", 0.0, 1.0));
            jump = jump.or(anim_row(ui, "크기", &mut tr.scale, local, 100.0, 1.0..=2000.0, " %", 1.0, 0.5));
            jump = jump.or(anim_row(ui, "회전", &mut tr.rotation, local, 1.0, -3600.0..=3600.0, "°", 0.0, 0.5));
            jump = jump.or(anim_row(ui, "불투명도", &mut tr.opacity, local, 100.0, 0.0..=100.0, " %", 1.0, 0.5));
        });
        ui.horizontal(|ui| {
            if let Some(m) = media
                && m.has_video()
                && ui.small_button("화면에 꽉 채우기").on_hover_text("검은 띠 없이 화면을 채우도록 키웁니다").clicked()
            {
                tr.scale.set(local, fill_scale(m, pw, ph));
            }
            if ui.small_button("처음대로").clicked() {
                *tr = Transform::default();
            }
        });
    });
    jump
}

/// The scale at which the picture covers the whole frame.
pub fn fill_scale(m: &Media, pw: f32, ph: f32) -> f32 {
    let (mw, mh) = (m.width.max(1) as f32, m.height.max(1) as f32);
    (pw / mw).max(ph / mh) / (pw / mw).min(ph / mh)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::project::model::MediaKind;

    #[test]
    fn a_tall_video_fills_a_wide_frame() {
        let m = Media { id: 1, path: "a".into(), kind: MediaKind::Video, duration: 1.0, width: 1080, height: 1920, fps: 30.0, has_audio: false };
        let s = fill_scale(&m, 1920.0, 1080.0);
        assert!((s - (1920.0 / 1080.0) * (1920.0 / 1080.0)).abs() < 1e-3, "{s}");
    }
}

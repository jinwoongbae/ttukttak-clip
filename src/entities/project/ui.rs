//! The project's own controls: a value with its keyframe buttons.

use eframe::egui::{self, Color32, RichText};

use super::anim::Anim;
use crate::shared::ui::theme;

/// One row of a two-column grid (name, value with ◆ ◀ ▶). Edits set the
/// value at `local` seconds into the clip (a key there when animated).
/// Returns a clip time to move the playhead to (◀ ▶).
#[allow(clippy::too_many_arguments)]
pub fn anim_row(ui: &mut egui::Ui, label: &str, a: &mut Anim, local: f64, factor: f32, range: std::ops::RangeInclusive<f32>, suffix: &str, default: f32, speed: f64) -> Option<f64> {
    let mut jump = None;
    ui.label(label);
    let mut v = a.at(local) * factor;
    let r = ui.add(egui::DragValue::new(&mut v).range(range).speed(speed).suffix(suffix).max_decimals(1)).on_hover_text("끌어서 바꾸기 · 두 번 눌러 처음 값으로");
    if r.changed() {
        a.set(local, v / factor);
    }
    if r.double_clicked() {
        a.set(local, default);
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let on = a.key_at(local).is_some();
        let col = if on { Color32::from_rgb(255, 210, 90) } else if a.animated() { theme::TEXT } else { theme::TEXT_DIM };
        if ui.add(egui::Button::new(RichText::new(if on { "◆" } else { "◇" }).color(col)).frame(false)).on_hover_text(if on { "키프레임 지우기" } else { "키프레임 넣기: 재생 위치의 시점에 지금 값을 기록합니다\n(재생 위치가 클립 밖이면 클립의 가까운 쪽 끝에 기록)" }).clicked() {
            a.toggle_key(local);
        }
        if a.animated() {
            if ui.add_enabled(a.prev_key(local).is_some(), egui::Button::new("◀").frame(false)).on_hover_text("이전 키프레임").clicked() {
                jump = a.prev_key(local);
            }
            if ui.add_enabled(a.next_key(local).is_some(), egui::Button::new("▶").frame(false)).on_hover_text("다음 키프레임").clicked() {
                jump = a.next_key(local);
            }
        }
    });
    ui.end_row();
    jump
}

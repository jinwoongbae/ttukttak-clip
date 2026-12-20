//! The project's own controls: a value row, and the ways a movement runs.

use eframe::egui::{self, Color32, Sense, Stroke, pos2, vec2};

use super::anim::{Anim, Ease};
use crate::shared::ui::theme;

/// One row of a two-column grid (name, value). A value that moves (has
/// keyframes) is shown at `local` seconds into the clip but changed in the
/// 움직임 section, where its start and end looks are.
#[allow(clippy::too_many_arguments)]
pub fn anim_row(ui: &mut egui::Ui, label: &str, a: &mut Anim, local: f64, factor: f32, range: std::ops::RangeInclusive<f32>, suffix: &str, default: f32, speed: f64) {
    ui.label(label);
    if a.animated() {
        let mut v = a.at(local) * factor;
        ui.add_enabled(false, egui::DragValue::new(&mut v).suffix(suffix).max_decimals(1)).on_disabled_hover_text("움직임으로 바뀌는 값입니다. 위 '움직임' 칸에서 시작·끝 모습을 고칩니다");
    } else {
        let mut v = a.value * factor;
        let r = ui.add(egui::DragValue::new(&mut v).range(range).speed(speed).suffix(suffix).max_decimals(1)).on_hover_text("끌어서 바꾸기 · 두 번 눌러 처음 값으로");
        if r.changed() {
            a.value = v / factor;
        }
        if r.double_clicked() {
            a.value = default;
        }
    }
    ui.end_row();
}

/// A value row editing the key at `t` (a movement's start or end).
#[allow(clippy::too_many_arguments)]
pub fn key_row(ui: &mut egui::Ui, label: &str, a: &mut Anim, t: f64, factor: f32, range: std::ops::RangeInclusive<f32>, suffix: &str, speed: f64) {
    ui.label(label);
    let mut v = a.at(t) * factor;
    if ui.add(egui::DragValue::new(&mut v).range(range).speed(speed).suffix(suffix).max_decimals(1)).changed() {
        a.set_key(t, v / factor);
    }
    ui.end_row();
}

/// The three ways a movement runs, each a button with a small picture of it.
pub fn ease_picker(ui: &mut egui::Ui, e: &mut Ease) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
        for x in Ease::ALL {
            let (rect, r) = ui.allocate_exact_size(vec2(84.0, 26.0), Sense::click());
            let on = *e == x;
            ui.painter().rect_filled(rect, 4.0, if on { theme::ACCENT_DIM } else if r.hovered() { theme::HOVER } else { Color32::from_rgb(38, 42, 48) });
            let icon = egui::Rect::from_min_size(rect.min + vec2(7.0, 6.0), vec2(18.0, 14.0));
            let pts: Vec<_> = (0..=16)
                .map(|i| {
                    let u = i as f32 / 16.0;
                    let v = match x {
                        Ease::Linear => u,
                        Ease::Smooth => u * u * (3.0 - 2.0 * u),
                        Ease::Hold => {
                            if u < 1.0 {
                                0.0
                            } else {
                                1.0
                            }
                        }
                    };
                    pos2(icon.left() + u * icon.width(), icon.bottom() - v * icon.height())
                })
                .collect();
            let col = if on { Color32::WHITE } else { theme::TEXT };
            ui.painter().add(egui::Shape::line(pts, Stroke::new(1.5, col)));
            ui.painter().text(pos2(icon.right() + 7.0, rect.center().y), egui::Align2::LEFT_CENTER, x.label(), egui::FontId::proportional(12.5), col);
            let tip = match x {
                Ease::Linear => "같은 빠르기로 움직입니다",
                Ease::Smooth => "천천히 출발해 천천히 멈춥니다",
                Ease::Hold => "시작 모습 그대로 있다가 끝에서 뚝 바뀝니다",
            };
            if r.on_hover_text(tip).clicked() {
                *e = x;
            }
        }
    });
}

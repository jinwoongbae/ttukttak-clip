//! The clip's 들어오기·나가기 section.

use eframe::egui::{self, RichText};

use crate::entities::project::model::{Clip, Motion, MotionKind};
use crate::shared::ui::controls::section;
use crate::shared::ui::theme;

/// How long a motion lasts when first chosen.
pub const DEFAULT_DUR: f64 = 0.5;

pub fn section_ui(ui: &mut egui::Ui, c: &mut Clip) {
    let open = c.enter.is_some() || c.exit.is_some() || c.text().is_some();
    section(ui, "들어오기·나가기", open, |ui| {
        ui.label(RichText::new("고르기만 하면 움직임이 들어갑니다 (키프레임과 함께 써도 됩니다)").small().color(theme::TEXT_DIM));
        let len = c.len;
        part(ui, "들어올 때", &mut c.enter, false, len);
        ui.add_space(4.0);
        part(ui, "나갈 때", &mut c.exit, true, len);
    });
}

fn part(ui: &mut egui::Ui, title: &str, m: &mut Option<Motion>, out: bool, len: f64) {
    ui.label(RichText::new(title).strong());
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
        if ui.add(egui::Button::selectable(m.is_none(), "없음")).clicked() {
            *m = None;
        }
        for k in MotionKind::ALL {
            if ui.add(egui::Button::selectable(m.is_some_and(|x| x.kind == k), k.label(out))).clicked() {
                let dur = m.map_or(DEFAULT_DUR, |x| x.dur);
                *m = Some(Motion { kind: k, dur });
            }
        }
    });
    if let Some(x) = m {
        ui.horizontal(|ui| {
            ui.label("길이");
            ui.add(egui::DragValue::new(&mut x.dur).range(0.1..=len.max(0.1)).speed(0.02).suffix(" 초").max_decimals(2));
        });
    }
}

#[cfg(test)]
mod tests {
    use crate::entities::project::model::{Clip, Motion, MotionKind, Source};

    #[test]
    fn comes_in_from_the_left_and_goes_out_fading() {
        let mut c = Clip::new(1, "글".into(), Source::Solid([0, 0, 0, 255]), 0.0, 4.0);
        c.enter = Some(Motion { kind: MotionKind::Left, dur: 1.0 });
        c.exit = Some(Motion { kind: MotionKind::Fade, dur: 1.0 });
        // Off the frame at the start, in place once in, gone at the end.
        assert_eq!(c.motion_fx(0.0, 1920.0, 1080.0).dx, -1920.0);
        let mid = c.motion_fx(0.5, 1920.0, 1080.0).dx;
        assert!(mid > -1920.0 * 0.5 && mid < 0.0, "slows as it arrives: {mid}");
        assert_eq!(c.motion_fx(2.0, 1920.0, 1080.0), crate::entities::project::model::MotionFx { dx: 0.0, dy: 0.0, scale: 1.0, alpha: 1.0 });
        assert_eq!(c.motion_fx(4.0, 1920.0, 1080.0).alpha, 0.0);
    }
}

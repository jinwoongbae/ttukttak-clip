//! How the motion runs from the keyframes at the playhead to the next ones.

use eframe::egui;

use crate::entities::project::anim::Ease;
use crate::entities::project::model::Clip;
use crate::shared::ui::controls::section;

pub fn ease_ui(ui: &mut egui::Ui, c: &mut Clip, local: f64) {
    let mut keyed: Vec<_> = c.anims_mut().into_iter().filter(|a| a.key_at(local).is_some()).collect();
    let Some(first) = keyed.first() else { return };
    let mut e = first.keys[first.key_at(local).unwrap()].ease;
    let before = e;
    section(ui, "이 키프레임에서 다음까지", true, |ui| {
        ui.horizontal(|ui| {
            for x in Ease::ALL {
                if ui.selectable_label(e == x, x.label()).clicked() {
                    e = x;
                }
            }
        });
    });
    if e != before {
        for a in keyed.iter_mut() {
            if let Some(i) = a.key_at(local) {
                a.keys[i].ease = e;
            }
        }
    }
}

//! The grid's switch and settings beside the preview, and its lines.

use eframe::egui::{self, Color32, Rect, Stroke};

use super::model::{DIVISIONS, Grid};
use crate::shared::ui::controls::small_icon;
use crate::shared::ui::icons::Icon;

/// The 격자 button (snap on/off) and its ▾ menu (show lines, cells); drawn
/// in a right-to-left row, so the menu comes first.
pub fn controls(ui: &mut egui::Ui, g: &mut Grid) {
    ui.menu_button("▾", |ui| {
        ui.checkbox(&mut g.snap, "격자에 맞추기");
        ui.checkbox(&mut g.show, "격자선 보이기");
        ui.separator();
        for (n, label) in DIVISIONS {
            if ui.radio(g.div == n, label).clicked() {
                g.div = n;
            }
        }
    })
    .response
    .on_hover_text("격자 설정");
    if small_icon(ui, Icon::Grid, g.snap, if g.snap { "격자에 맞추기: 켜짐\n미리보기에서 끌면 격자선·가운데에 붙습니다 (Alt를 누르고 끌면 잠깐 끔)" } else { "격자에 맞추기: 꺼짐" }).clicked() {
        g.snap = !g.snap;
    }
}

/// The grid's lines over the frame at `rect`, and the lines snapped to.
pub fn paint(p: &egui::Painter, rect: Rect, g: &Grid, guides: &[(bool, f32)], frame: (f32, f32)) {
    let k = rect.width() / frame.0.max(1.0);
    if g.show {
        // A dark line under a light one: seen over any picture.
        for (st, o) in [(Stroke::new(1.0, Color32::from_black_alpha(110)), 1.0), (Stroke::new(1.0, Color32::from_white_alpha(150)), 0.0)] {
            for x in g.lines(frame.0) {
                p.vline(rect.left() + x * k + o, rect.y_range(), st);
            }
            for y in g.lines(frame.1) {
                p.hline(rect.x_range(), rect.top() + y * k + o, st);
            }
        }
    }
    let st = Stroke::new(1.0, Color32::from_rgb(80, 220, 255));
    for &(vertical, v) in guides {
        if vertical {
            p.vline(rect.left() + v * k, rect.y_range(), st);
        } else {
            p.hline(rect.x_range(), rect.top() + v * k, st);
        }
    }
}

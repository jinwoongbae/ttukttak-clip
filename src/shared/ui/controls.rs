//! Small pieces the screens are built from: toolbar groups and buttons,
//! section titles (the same as 뚝딱문서's).

use eframe::egui::{self, Color32, Rect, Sense, Stroke};

use super::icons::{self, Icon};
use super::theme;

/// A ribbon group: its tools, a caption underneath, a divider after.
pub fn group(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    // A group that will not fit goes whole to the next row (its width as last drawn).
    let id = egui::Id::unique(("toolbar-group", title));
    let room = ui.max_rect().right() - ui.cursor().left();
    if let Some(w) = ui.data(|d| d.get_temp::<f32>(id))
        && w > room
        && ui.cursor().left() > ui.max_rect().left() + 10.0
    {
        ui.end_row();
    }
    let known = ui.data(|d| d.get_temp::<f32>(id)).is_some();
    let w = group_body(ui, title, add);
    ui.data_mut(|d| d.insert_temp(id, w));
    if !known {
        // Width not known yet: this frame's rows may be wrong, so draw it again
        // before anything shows.
        ui.ctx().request_discard("toolbar group measured");
    }
}

/// Draws a group; how wide it came out, with its divider.
pub fn group_body(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui)) -> f32 {
    let body = ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let row = ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 1.0;
            ui.set_min_height(56.0);
            add(ui);
        });
        let (r, _) = ui.allocate_exact_size(egui::vec2(row.response.rect.width(), 16.0), Sense::hover());
        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, title, egui::FontId::proportional(11.0), theme::TEXT_DIM);
    });
    ui.add_space(5.0);
    let (r, _) = ui.allocate_exact_size(egui::vec2(1.0, 66.0), Sense::hover());
    ui.painter().vline(r.center().x, r.y_range(), Stroke::new(1.0, theme::BORDER));
    ui.add_space(5.0);
    // The group and its divider (measured apart: the divider may have wrapped).
    body.response.rect.width() + 11.0
}

pub fn tool_button(ui: &mut egui::Ui, icon: Icon, label: &str, tip: &str) -> egui::Response {
    // As wide as its name needs, never narrower than 46, so short names sit closer.
    let text_w = ui.fonts_mut(|f| f.layout_no_wrap(label.to_string(), egui::FontId::proportional(11.5), Color32::WHITE).size().x);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2((text_w + 10.0).max(42.0).round(), 56.0), Sense::click());
    let p = ui.painter();
    if resp.is_pointer_button_down_on() {
        p.rect_filled(rect, 6.0, theme::ACCENT_DIM);
    } else if resp.hovered() {
        p.rect_filled(rect, 6.0, theme::HOVER);
    }
    let col = if resp.hovered() { Color32::from_rgb(240, 244, 250) } else { theme::TEXT };
    let ir = Rect::from_center_size(egui::pos2(rect.center().x, rect.top() + 19.0), egui::vec2(24.0, 24.0));
    icons::paint(p, ir, icon, col, theme::ACCENT);
    p.text(egui::pos2(rect.center().x, rect.bottom() - 10.0), egui::Align2::CENTER_CENTER, label, egui::FontId::proportional(11.5), if resp.hovered() { theme::TEXT } else { theme::TEXT_DIM });
    resp.on_hover_text(tip)
}

pub fn small_frame(ui: &egui::Ui, rect: Rect, resp: &egui::Response, on: bool) {
    let p = ui.painter();
    if on {
        p.rect_filled(rect, 4.0, theme::ACCENT_DIM);
        p.rect_stroke(rect, 4.0, Stroke::new(1.0, theme::ACCENT), egui::StrokeKind::Inside);
    } else if resp.hovered() {
        p.rect_filled(rect, 4.0, theme::HOVER);
    }
}

/// The size of the ribbon's small buttons; every row of them shares it.
pub const BTN: egui::Vec2 = egui::vec2(26.0, 26.0);

pub fn small_icon(ui: &mut egui::Ui, icon: Icon, on: bool, tip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(BTN, Sense::click());
    small_frame(ui, rect, &resp, on);
    let col = if on || resp.hovered() { Color32::WHITE } else { theme::TEXT };
    icons::paint(ui.painter(), rect.shrink2(egui::vec2(5.0, 3.5)), icon, col, theme::ACCENT);
    resp.on_hover_text(tip)
}

/// A small button with an icon before its words.
pub fn icon_label_button(ui: &mut egui::Ui, icon: Icon, label: &str, tip: &str) -> egui::Response {
    let font = egui::FontId::proportional(12.5);
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, theme::TEXT);
    let size = egui::vec2(6.0 + 16.0 + 4.0 + galley.size().x + 8.0, 22.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let p = ui.painter();
    p.rect_filled(rect, 4.0, if resp.hovered() { theme::HOVER } else { Color32::from_rgb(38, 42, 48) });
    let col = if resp.hovered() { Color32::WHITE } else { theme::TEXT };
    let ir = Rect::from_center_size(egui::pos2(rect.left() + 6.0 + 8.0, rect.center().y), egui::vec2(16.0, 16.0));
    icons::paint(p, ir, icon, col, theme::ACCENT);
    p.galley(egui::pos2(ir.right() + 4.0, rect.center().y - galley.size().y / 2.0), galley, col);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip)
}

/// A fold-away part of a side panel; on a page of its own (see `set_flat`)
/// a plain heading over its body, always open.
pub fn section(ui: &mut egui::Ui, title: &str, open: bool, body: impl FnOnce(&mut egui::Ui)) {
    if ui.data(|d| d.get_temp::<bool>(flat_id())).unwrap_or(false) {
        ui.label(egui::RichText::new(title).strong().color(theme::TEXT));
        ui.add_space(2.0);
        body(ui);
        ui.add_space(6.0);
    } else {
        egui::CollapsingHeader::new(egui::RichText::new(title).strong()).default_open(open).show(ui, body);
    }
}

fn flat_id() -> egui::Id {
    egui::Id::unique("controls::flat_sections")
}

/// Sections drawn from now on are plain headings (`true`) or fold away.
pub fn set_flat(ui: &egui::Ui, flat: bool) {
    ui.data_mut(|d| d.insert_temp(flat_id(), flat));
}

/// A colour well for an RGBA colour (not premultiplied).
pub fn color_button(ui: &mut egui::Ui, c: &mut [u8; 4]) -> egui::Response {
    let mut col = Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]);
    let r = ui.color_edit_button_srgba(&mut col);
    if r.changed() {
        *c = col.to_srgba_unmultiplied();
    }
    r
}

/// A panel's tabs: one row across the panel, the open one in bright text over
/// an accent line. The words never move, whatever the state.
pub fn tabs<T: PartialEq + Copy>(ui: &mut egui::Ui, cur: &mut T, items: &[(T, &str)]) {
    let h = 30.0;
    let (row, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), h), Sense::hover());
    let w = row.width() / items.len().max(1) as f32;
    let p = ui.painter();
    p.hline(row.x_range(), row.bottom() - 0.5, Stroke::new(1.0, theme::BORDER));
    for (i, (v, label)) in items.iter().enumerate() {
        let r = Rect::from_min_size(egui::pos2(row.left() + i as f32 * w, row.top()), egui::vec2(w, h));
        let resp = ui.interact(r, ui.scope_id().with(("tab", i)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        let on = *cur == *v;
        if resp.hovered() && !on {
            p.rect_filled(r.shrink2(egui::vec2(2.0, 3.0)), 4.0, theme::HOVER);
        }
        if on {
            p.rect_filled(Rect::from_min_max(egui::pos2(r.left() + 6.0, r.bottom() - 2.0), egui::pos2(r.right() - 6.0, r.bottom())), 0.0, theme::ACCENT);
        }
        let col = if on { Color32::WHITE } else if resp.hovered() { theme::TEXT } else { theme::TEXT_DIM };
        p.text(r.center() - egui::vec2(0.0, 1.0), egui::Align2::CENTER_CENTER, *label, egui::FontId::proportional(13.5), col);
        if resp.clicked() {
            *cur = *v;
        }
    }
    ui.add_space(6.0);
}

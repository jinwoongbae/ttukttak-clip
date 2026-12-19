//! The 글자 list (styles to put down) and the editor for a title's words and look.

use eframe::egui::{self, Color32, RichText, Sense, vec2};

use super::model::{SOLIDS, presets};
use crate::entities::project::model::{Align, Source, TextFont, TextStyle};
use crate::shared::lib::fonts;
use crate::shared::ui::controls::{color_button, section};
use crate::shared::ui::theme;

pub enum Pick {
    Title(TextStyle),
    Solid([u8; 4]),
}

/// The styles to choose from, for a `w`×`h` frame.
pub fn list(ui: &mut egui::Ui, w: f32, h: f32) -> Option<Pick> {
    let mut pick = None;
    ui.label(RichText::new("눌러서 재생 위치에 넣습니다").small().color(theme::TEXT_DIM));
    ui.add_space(4.0);
    for (name, st) in presets(w, h) {
        let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::click());
        let bg = if r.hovered() { theme::HOVER } else { Color32::from_rgb(38, 42, 48) };
        ui.painter().rect_filled(rect, 6.0, bg);
        let col = Color32::from_rgba_unmultiplied(st.color[0], st.color[1], st.color[2], 255);
        let font = match st.font {
            TextFont::Plain => egui::FontId::proportional(17.0),
            _ => theme::title_font(19.0),
        };
        if let Some(b) = st.background {
            let br = egui::Rect::from_center_size(rect.center(), vec2(rect.width() * 0.7, 26.0));
            ui.painter().rect_filled(br, 4.0, Color32::from_rgba_unmultiplied(b[0], b[1], b[2], b[3]));
        }
        ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, name, font, col);
        if r.clicked() {
            pick = Some(Pick::Title(st));
        }
        ui.add_space(2.0);
    }
    ui.add_space(8.0);
    ui.label(RichText::new("색 화면").strong());
    ui.horizontal_wrapped(|ui| {
        for c in SOLIDS {
            let (rect, r) = ui.allocate_exact_size(vec2(34.0, 24.0), Sense::click());
            ui.painter().rect_filled(rect, 4.0, Color32::from_rgb(c[0], c[1], c[2]));
            if r.hovered() {
                // Inside the swatch, so pointing at it never makes it look bigger.
                ui.painter().rect_stroke(rect, 4.0, egui::Stroke::new(2.0, Color32::WHITE), egui::StrokeKind::Inside);
            }
            if r.on_hover_text("색 화면 넣기").clicked() {
                pick = Some(Pick::Solid(c));
            }
        }
    });
    pick
}

/// The 글자 (or 색) section for a generated clip.
pub fn editor(ui: &mut egui::Ui, source: &mut Source) {
    match source {
        Source::Text(st) => section(ui, "글자", true, |ui| text_style(ui, st)),
        Source::Solid(col) => section(ui, "색", true, |ui| {
            ui.horizontal(|ui| {
                ui.label("채우는 색");
                color_button(ui, col);
            });
        }),
        Source::Media(_) => {}
    }
}

fn text_style(ui: &mut egui::Ui, st: &mut TextStyle) {
    ui.add(egui::TextEdit::multiline(&mut st.text).desired_rows(3).desired_width(f32::INFINITY));
    egui::Grid::new("text").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
        ui.label("글꼴");
        ui.vertical(|ui| font_picker(ui, &mut st.font));
        ui.end_row();
        ui.label("크기");
        ui.add(egui::DragValue::new(&mut st.size).range(8.0..=600.0).speed(0.5).suffix(" px"));
        ui.end_row();
        ui.label("색");
        color_button(ui, &mut st.color);
        ui.end_row();
        ui.label("정렬");
        ui.horizontal(|ui| {
            ui.selectable_value(&mut st.align, Align::Left, "왼쪽");
            ui.selectable_value(&mut st.align, Align::Center, "가운데");
            ui.selectable_value(&mut st.align, Align::Right, "오른쪽");
        });
        ui.end_row();
        ui.label("테두리");
        ui.horizontal(|ui| {
            ui.add(egui::DragValue::new(&mut st.outline).range(0.0..=40.0).speed(0.2).suffix(" px"));
            color_button(ui, &mut st.outline_color);
        });
        ui.end_row();
        ui.label("그림자");
        ui.checkbox(&mut st.shadow, "");
        ui.end_row();
        ui.label("배경 상자");
        ui.horizontal(|ui| {
            let mut on = st.background.is_some();
            if ui.checkbox(&mut on, "").changed() {
                st.background = on.then_some([0, 0, 0, 160]);
            }
            if let Some(bg) = &mut st.background {
                color_button(ui, bg);
            }
        });
        ui.end_row();
    });
}

/// The font button: the program's own fonts, then every installed one,
/// with a search box.
fn font_picker(ui: &mut egui::Ui, font: &mut TextFont) {
    let label = format!("{}  ▾", font.label());
    let resp = ui.add(egui::Button::new(label).truncate().min_size(vec2(170.0, 0.0))).on_hover_text("이 글자 클립의 글꼴 (컴퓨터에 설치된 글꼴도 고를 수 있습니다)");
    let search_id = ui.make_persistent_id("font-search");
    egui::Popup::from_toggle_button_response(&resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_width(280.0);
        let mut q: String = ui.data(|d| d.get_temp(search_id)).unwrap_or_default();
        let r = ui.add(egui::TextEdit::singleline(&mut q).hint_text("글꼴 찾기").desired_width(f32::INFINITY));
        if q.is_empty() && !r.has_focus() {
            r.request_focus();
        }
        ui.data_mut(|d| d.insert_temp(search_id, q.clone()));
        let q = q.to_lowercase();
        ui.separator();
        egui::ScrollArea::vertical().max_height(340.0).show(ui, |ui| {
            for f in TextFont::BUILT_IN {
                if (q.is_empty() || f.label().to_lowercase().contains(&q)) && ui.selectable_label(*font == f, f.label()).clicked() {
                    *font = f;
                    ui.close();
                }
            }
            ui.add_space(4.0);
            ui.label(RichText::new("설치된 글꼴").small().color(theme::TEXT_DIM));
            match fonts::list() {
                None => {
                    ui.label(RichText::new("글꼴을 찾는 중…").color(theme::TEXT_DIM));
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
                }
                Some(list) => {
                    for fi in list.iter().filter(|f| q.is_empty() || f.name.to_lowercase().contains(&q)) {
                        let on = matches!(font, TextFont::Installed { path, index, .. } if *path == fi.path && *index == fi.index);
                        let r = ui.selectable_label(on, if fi.hangul { RichText::new(&fi.name) } else { RichText::new(&fi.name).color(theme::TEXT_DIM) });
                        let r = if fi.hangul { r } else { r.on_hover_text("한글이 없는 글꼴: 한글은 맑은 고딕으로 보입니다") };
                        if r.clicked() {
                            *font = TextFont::Installed { name: fi.name.clone(), path: fi.path.clone(), index: fi.index };
                            ui.close();
                        }
                    }
                }
            }
        });
    });
    if let TextFont::Installed { path, .. } = font
        && !path.exists()
    {
        ui.label(RichText::new("이 컴퓨터에 없는 글꼴이라 맑은 고딕으로 보입니다").small().color(theme::WARN));
    }
}

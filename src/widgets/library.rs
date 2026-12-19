//! The left panel: files brought in, and the 글자 and 전환 lists (from their features).

use std::collections::{HashMap, HashSet};

use eframe::egui::{self, Color32, RichText, Sense, vec2};

use crate::entities::project::model::*;
use crate::features::{titles, transition};
use crate::shared::ui::strip::{MediaDrag, Strip};
use crate::shared::ui::controls::tabs;
use crate::shared::ui::theme;
use crate::shared::lib::timecode;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Media,
    Text,
    Transitions,
}

pub enum Action {
    Import,
    /// Put the file on the timeline at the playhead.
    Place(Id),
    Remove(Id),
    AddText(TextStyle),
    AddSolid([u8; 4]),
    /// Give the selected clip this transition.
    Transition(TransitionKind),
}

pub fn show(ui: &mut egui::Ui, tab: &mut Tab, p: &Project, strips: &HashMap<Id, Strip>, busy: &HashSet<Id>, has_selection: bool) -> Option<Action> {
    let mut act = None;
    tabs(ui, tab, &[(Tab::Media, "미디어"), (Tab::Text, "글자"), (Tab::Transitions, "전환")]);
    match tab {
        Tab::Media => {
            if ui.add_sized([ui.available_width(), 30.0], egui::Button::new("＋ 파일 가져오기")).clicked() {
                act = Some(Action::Import);
            }
            ui.add_space(4.0);
            if p.media.is_empty() {
                ui.add_space(20.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("영상, 소리, 그림 파일을\n여기나 타임라인에 끌어다 놓으세요").color(theme::TEXT_DIM));
                });
            }
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                for m in &p.media {
                    let id = egui::Id::unique(("media", m.id));
                    let r = ui.dnd_drag_source(id, MediaDrag(m.id), |ui| media_row(ui, m, strips.get(&m.id), busy.contains(&m.id))).response;
                    let r = ui.interact(r.rect, id.with("click"), Sense::click()).on_hover_text("끌어서 타임라인에 놓거나, 두 번 눌러 재생 위치에 넣습니다");
                    if r.double_clicked() {
                        act = Some(Action::Place(m.id));
                    }
                    r.context_menu(|ui| {
                        if ui.button("재생 위치에 넣기").clicked() {
                            act = Some(Action::Place(m.id));
                            ui.close();
                        }
                        if ui.button("프로젝트에서 빼기 (쓰인 클립도 지움)").clicked() {
                            act = Some(Action::Remove(m.id));
                            ui.close();
                        }
                    });
                }
            });
        }
        Tab::Text => match titles::ui::list(ui, p.width as f32, p.height as f32) {
            Some(titles::ui::Pick::Title(st)) => act = Some(Action::AddText(st)),
            Some(titles::ui::Pick::Solid(c)) => act = Some(Action::AddSolid(c)),
            None => {}
        },
        Tab::Transitions => {
            if let Some(k) = transition::ui::list(ui, has_selection) {
                act = Some(Action::Transition(k));
            }
        }
    }
    act
}

fn media_row(ui: &mut egui::Ui, m: &Media, strip: Option<&Strip>, busy: bool) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::hover());
    let hovered = ui.rect_contains_pointer(rect);
    ui.painter().rect_filled(rect, 6.0, if hovered { theme::HOVER } else { Color32::from_rgb(36, 40, 46) });
    let thumb = egui::Rect::from_min_size(rect.min + vec2(4.0, 4.0), vec2(78.0, 44.0));
    ui.painter().rect_filled(thumb, 3.0, Color32::BLACK);
    match (strip, m.kind) {
        (Some(s), _) => {
            let i = if s.n > 2 { s.n / 3 } else { 0 };
            let a = s.aspect();
            let r = if a > thumb.width() / thumb.height() {
                egui::Rect::from_center_size(thumb.center(), vec2(thumb.width(), thumb.width() / a))
            } else {
                egui::Rect::from_center_size(thumb.center(), vec2(thumb.height() * a, thumb.height()))
            };
            ui.painter().image(s.tex.id(), r, s.uv(i), Color32::WHITE);
        }
        (None, MediaKind::Audio) => {
            ui.painter().text(thumb.center(), egui::Align2::CENTER_CENTER, "♪", egui::FontId::proportional(24.0), Color32::from_rgb(100, 200, 150));
        }
        _ => {}
    }
    let x = thumb.right() + 8.0;
    let name = ui.painter().layout(m.name(), egui::FontId::proportional(13.0), theme::TEXT, rect.right() - x - 6.0);
    let name_h = name.size().y.min(18.0);
    ui.painter().with_clip_rect(egui::Rect::from_min_max(egui::pos2(x, rect.top()), egui::pos2(rect.right() - 4.0, rect.top() + 24.0))).galley(egui::pos2(x, rect.top() + 6.0), name, theme::TEXT);
    let info = match m.kind {
        MediaKind::Video => format!("{} · {}×{} · {:.0}fps{}", timecode::short(m.duration), m.width, m.height, m.fps, if m.has_audio { "" } else { " · 소리 없음" }),
        MediaKind::Audio => format!("{} · 소리", timecode::short(m.duration)),
        MediaKind::Image => format!("그림 · {}×{}", m.width, m.height),
    };
    let info = if busy { format!("{info} · 읽는 중…") } else { info };
    ui.painter().text(egui::pos2(x, rect.top() + 10.0 + name_h), egui::Align2::LEFT_TOP, info, egui::FontId::proportional(11.0), theme::TEXT_DIM);
    if !m.path.exists() {
        ui.painter().text(egui::pos2(x, rect.bottom() - 4.0), egui::Align2::LEFT_BOTTOM, "파일 없음", egui::FontId::proportional(11.0), theme::WARN);
    }
}

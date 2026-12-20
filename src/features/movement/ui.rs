//! The clip's 움직임 section.

use eframe::egui::{self, RichText};

use crate::entities::project::anim::KEY_TOL;
use crate::entities::project::model::Clip;
use crate::entities::project::ui::{ease_picker, key_row};
use crate::shared::lib::timecode;
use crate::shared::ui::controls::section;
use crate::shared::ui::theme;

/// Which of the clip's values a movement can change.
pub struct Parts {
    pub picture: bool,
    pub color: bool,
    pub sound: bool,
}

#[derive(Default)]
pub struct Out {
    /// Move the playhead here (seconds into the clip).
    pub seek: Option<f64>,
    /// Start (true) or stop waiting for a stretch dragged on the timeline.
    pub making: Option<bool>,
}

/// `start`: the clip's start on the timeline (for the times shown);
/// `making`: a stretch is being waited for on the timeline.
#[allow(clippy::too_many_arguments)]
pub fn section_ui(ui: &mut egui::Ui, c: &mut Clip, local: f64, start: f64, fps: f64, parts: &Parts, (pw, ph): (f32, f32), making: bool) -> Out {
    let mut out = Out::default();
    let tc = |t: f64| timecode::timecode(start + t, fps);
    let open = making || !c.moves().is_empty();
    section(ui, "움직임", open, |ui| {
        if making {
            egui::Frame::new().fill(theme::ACCENT_DIM).corner_radius(6.0).inner_margin(8.0).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("타임라인의 이 클립 위에서, 움직임을 시작할 곳부터 끝낼 곳까지 끌어 주세요").color(egui::Color32::WHITE));
                if ui.button("취소 (Esc)").clicked() {
                    out.making = Some(false);
                }
            });
        } else if ui.add(egui::Button::new("＋ 움직임 만들기").min_size(egui::vec2(ui.available_width(), 30.0))).on_hover_text("타임라인에서 구간을 끌어 정한 뒤, 시작과 끝 모습을 정합니다").clicked() {
            out.making = Some(true);
        }
        let moves = c.moves();
        let cur = c.move_at(local);
        if moves.is_empty() {
            ui.label(RichText::new("예: 1초~3초 동안 왼쪽에서 가운데로 오게 하기.\n만들기를 누르고 타임라인에서 구간을 끈 뒤, 시작과 끝 모습을 정합니다.").small().color(theme::TEXT_DIM));
            return;
        }
        ui.add_space(4.0);
        for (i, m) in moves.iter().enumerate() {
            let on = cur.is_some_and(|x| x.start == m.start);
            if ui.add(egui::Button::selectable(on, format!("움직임 {}    {} ~ {}", i + 1, tc(m.start), tc(m.end))).min_size(egui::vec2(ui.available_width(), 0.0))).clicked() {
                out.seek = Some(m.start);
            }
        }
        let Some(m) = cur else {
            ui.label(RichText::new("목록에서 움직임을 고르면 시작과 끝 모습을 고칠 수 있습니다").small().color(theme::TEXT_DIM));
            return;
        };
        let n = moves.iter().position(|x| x.start == m.start).unwrap_or(0) + 1;
        ui.add_space(6.0);
        egui::Frame::new().fill(egui::Color32::from_rgb(38, 42, 48)).corner_radius(6.0).inner_margin(8.0).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("움직임 {n}")).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("지우기").on_hover_text("이 움직임을 없앱니다 (끝 모습은 남습니다)").clicked() {
                        c.remove_move(m.start);
                    }
                });
            });
            let at_start = (local - m.start).abs() < KEY_TOL;
            let at_end = (local - m.end).abs() < KEY_TOL;
            ui.horizontal(|ui| {
                if ui.add(egui::Button::selectable(at_start, format!("시작  {}", tc(m.start)))).on_hover_text("움직이기 전 모습 (재생 위치가 이리로 갑니다)").clicked() {
                    out.seek = Some(m.start);
                }
                if ui.add(egui::Button::selectable(at_end, format!("끝  {}", tc(m.end)))).on_hover_text("다 움직인 뒤 모습 (재생 위치가 이리로 갑니다)").clicked() {
                    out.seek = Some(m.end);
                }
            });
            if at_start || at_end {
                let t = if at_start { m.start } else { m.end };
                ui.label(RichText::new(format!("{} 모습입니다. 미리보기에서 끌어 옮기거나 모서리로 크기를 바꿔도 됩니다", if at_start { "시작" } else { "끝" })).small().color(theme::TEXT_DIM));
                egui::Grid::new("move_vals").num_columns(2).spacing([8.0, 5.0]).show(ui, |ui| {
                    if parts.picture {
                        let tr = &mut c.transform;
                        key_row(ui, "가로 위치", &mut tr.x, t, 1.0, -pw * 2.0..=pw * 2.0, " px", 1.0);
                        key_row(ui, "세로 위치", &mut tr.y, t, 1.0, -ph * 2.0..=ph * 2.0, " px", 1.0);
                        key_row(ui, "크기", &mut tr.scale, t, 100.0, 1.0..=2000.0, " %", 0.5);
                        key_row(ui, "회전", &mut tr.rotation, t, 1.0, -3600.0..=3600.0, "°", 0.5);
                        key_row(ui, "불투명도", &mut tr.opacity, t, 100.0, 0.0..=100.0, " %", 0.5);
                    }
                    if parts.sound {
                        key_row(ui, "음량", &mut c.volume, t, 100.0, 0.0..=400.0, " %", 0.5);
                    }
                });
                if parts.color {
                    egui::CollapsingHeader::new("색 보정").id_salt("move_color").show(ui, |ui| {
                        egui::Grid::new("move_color_vals").num_columns(2).spacing([8.0, 5.0]).show(ui, |ui| {
                            let col = &mut c.color;
                            key_row(ui, "밝기", &mut col.brightness, t, 100.0, -100.0..=100.0, "", 0.5);
                            key_row(ui, "대비", &mut col.contrast, t, 100.0, -100.0..=100.0, "", 0.5);
                            key_row(ui, "채도", &mut col.saturation, t, 100.0, -100.0..=100.0, "", 0.5);
                            key_row(ui, "색온도", &mut col.temperature, t, 100.0, -100.0..=100.0, "", 0.5);
                        });
                    });
                }
            } else {
                ui.label(RichText::new("재생 위치가 움직이는 중간입니다. [시작]이나 [끝]을 누르면 그 모습을 고칩니다").small().color(theme::TEXT_DIM));
            }
            ui.add_space(4.0);
            ui.label("움직이는 방식");
            let mut e = m.ease;
            ease_picker(ui, &mut e);
            if e != m.ease {
                c.set_ease(m.start, e);
            }
            ui.label(RichText::new("타임라인의 노란 막대 끝을 끌면 시간이 바뀝니다").small().color(theme::TEXT_DIM));
        });
    });
    out
}

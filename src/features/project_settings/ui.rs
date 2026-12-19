//! The project's frame, shown in the 속성 panel when no clip is chosen.

use eframe::egui::{self, Color32, Rect, RichText, Sense, Stroke, vec2};

use super::model::{self, FPS, SHARPNESS, Shape};
use crate::entities::project::model::Project;
use crate::shared::lib::timecode;
use crate::shared::ui::controls::section;
use crate::shared::ui::theme;

pub fn show(ui: &mut egui::Ui, p: &mut Project) {
    let before = (p.width, p.height, p.fps);
    let mut matched = false;
    section(ui, "화면 모양", true, |ui| {
        shape_cards(ui, p);
        matched = frame_source(ui, p);
    });
    section(ui, "화질과 프레임", true, |ui| {
        egui::Grid::new("frame").num_columns(2).spacing([10.0, 8.0]).show(ui, |ui| {
            ui.label("화질");
            let shape = Shape::of(p.width, p.height);
            let short = p.width.min(p.height);
            ui.horizontal(|ui| {
                for (q, name) in SHARPNESS {
                    let tip = match q {
                        720 => "HD: 가볍고 빠르게",
                        1080 => "FHD: 보통 쓰는 화질",
                        _ => "4K UHD: 가장 선명 (만들기가 느립니다)",
                    };
                    let r = ui.add_enabled(shape.is_some(), egui::Button::selectable(short == q, name)).on_hover_text(tip).on_disabled_hover_text("화면 모양이 정해진 비율이 아니라 크기를 직접 정합니다");
                    if r.clicked()
                        && let Some(s) = shape
                    {
                        (p.width, p.height) = s.size(q);
                    }
                }
            });
            ui.end_row();
            ui.label("크기");
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut p.width).range(16..=7680).speed(2).suffix(" px"));
                ui.label("×");
                ui.add(egui::DragValue::new(&mut p.height).range(16..=7680).speed(2).suffix(" px"));
                if ui.small_button("⇄").on_hover_text("가로·세로 바꾸기").clicked() {
                    std::mem::swap(&mut p.width, &mut p.height);
                }
            });
            p.width &= !1;
            p.height &= !1;
            ui.end_row();
            ui.label("초당 프레임");
            ui.horizontal(|ui| {
                for f in FPS {
                    if ui.add(egui::Button::selectable((p.fps - f).abs() < 1e-3, format!("{f}"))).clicked() {
                        p.fps = f;
                    }
                }
            });
            ui.end_row();
            ui.label("배경색");
            ui.horizontal(|ui| {
                let mut c = Color32::from_rgb(p.background[0], p.background[1], p.background[2]);
                if ui.color_edit_button_srgba(&mut c).changed() {
                    p.background = [c.r(), c.g(), c.b()];
                }
                ui.label(RichText::new("클립이 없는 곳에 보이는 색").small().color(theme::TEXT_DIM));
            });
            ui.end_row();
        });
    });
    if (p.width, p.height, p.fps) != before {
        // Chosen here on purpose: the first video put in no longer changes
        // it (unless it was just matched to the video).
        p.frame_set |= !matched;
        p.follow_frame(before.0, before.1);
    }
    section(ui, "프로젝트 정보", true, |ui| {
        let clips: usize = p.tracks.iter().map(|t| t.clips.len()).sum();
        egui::Grid::new("info").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
            for (k, v) in [
                ("길이", timecode::timecode(p.duration(), p.fps)),
                ("클립", format!("{clips}개")),
                ("트랙", format!("{}개", p.tracks.len())),
                ("가져온 파일", format!("{}개", p.media.len())),
            ] {
                ui.label(RichText::new(k).color(theme::TEXT_DIM));
                ui.label(v);
                ui.end_row();
            }
        });
    });
    ui.add_space(8.0);
    ui.label(RichText::new("타임라인에서 클립을 고르면 여기서 그 클립의 위치·크기·색·소리·전환을 바꿉니다.").small().color(theme::TEXT_DIM));
}

/// Where the frame's size comes from, and a way back to the video's own
/// (true when that was pressed).
fn frame_source(ui: &mut egui::Ui, p: &mut Project) -> bool {
    let mut matched = false;
    let video = model::first_video(p).cloned();
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        let note = if p.frame_set {
            "직접 정한 크기입니다. 영상을 넣어도 바뀌지 않습니다."
        } else if p.duration() == 0.0 {
            "처음 넣는 영상의 크기와 프레임에 맞춥니다."
        } else {
            "넣은 영상에 맞춘 크기입니다."
        };
        ui.label(RichText::new(note).small().color(theme::TEXT_DIM));
        if let Some(m) = video
            && ((m.width & !1, m.height & !1) != (p.width, p.height) || p.frame_set)
            && ui.small_button("넣은 영상 크기에 맞추기").on_hover_text(format!("{} ({}×{}, {}fps)", m.name(), m.width, m.height, m.fps)).clicked()
        {
            model::match_video(p, &m);
            matched = true;
        }
    });
    matched
}

/// The four shapes as cards, each with a small frame of its proportions.
fn shape_cards(ui: &mut egui::Ui, p: &mut Project) {
    let cur = Shape::of(p.width, p.height);
    let short = p.width.min(p.height).clamp(720, 2160);
    let short = SHARPNESS.iter().map(|s| s.0).min_by_key(|q| q.abs_diff(short)).unwrap_or(1080);
    let gap = 6.0;
    let w = ((ui.available_width() - gap) / 2.0).floor();
    egui::Grid::new("shapes").num_columns(2).spacing([gap, gap]).show(ui, |ui| {
        for (i, s) in Shape::ALL.into_iter().enumerate() {
            let (rect, r) = ui.allocate_exact_size(vec2(w, 62.0), Sense::click());
            let on = cur == Some(s);
            let pt = ui.painter();
            let fill = if on { theme::ACCENT_DIM } else if r.hovered() { theme::HOVER } else { Color32::from_rgb(38, 42, 48) };
            pt.rect_filled(rect, 6.0, fill);
            if on {
                pt.rect_stroke(rect, 6.0, Stroke::new(1.0, theme::ACCENT), egui::StrokeKind::Inside);
            }
            let (a, b) = s.ratio();
            let k = 34.0 / a.max(b) as f32;
            let icon = Rect::from_center_size(egui::pos2(rect.left() + 26.0, rect.center().y), vec2(a as f32 * k, b as f32 * k));
            pt.rect_stroke(icon, 2.0, Stroke::new(1.5, if on { Color32::WHITE } else { theme::TEXT }), egui::StrokeKind::Middle);
            let tx = rect.left() + 50.0;
            pt.text(egui::pos2(tx, rect.center().y - 9.0), egui::Align2::LEFT_CENTER, s.label(), egui::FontId::proportional(13.0), if on { Color32::WHITE } else { theme::TEXT });
            pt.text(egui::pos2(tx, rect.center().y + 10.0), egui::Align2::LEFT_CENTER, s.hint(), egui::FontId::proportional(10.5), theme::TEXT_DIM);
            let (sw, sh) = s.size(short);
            if r.on_hover_text(format!("{sw}×{sh}")).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                (p.width, p.height) = (sw, sh);
            }
            if i % 2 == 1 {
                ui.end_row();
            }
        }
    });
}

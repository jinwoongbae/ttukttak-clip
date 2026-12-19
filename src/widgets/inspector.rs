//! The selected clip's settings: what it is, then each feature's section
//! (words, place, colour, sound, transition, speed, keyframe motion).

use eframe::egui::{self, RichText};

use crate::entities::project::model::*;
use crate::features::{clip_audio, color_grade, keyframes, speed, titles, transform, transition};
use crate::shared::lib::timecode;
use crate::shared::ui::theme;

#[derive(Default)]
pub struct Out {
    /// Move the playhead here (a keyframe jump).
    pub seek: Option<f64>,
}

pub fn show(ui: &mut egui::Ui, p: &mut Project, id: Id, playhead: f64) -> Out {
    let mut out = Out::default();
    let Some((ti, _)) = p.find(id) else { return out };
    let kind = p.tracks[ti].kind;
    let fps = p.fps;
    let (pw, ph) = (p.width as f32, p.height as f32);
    let media = p.clip(id).and_then(|c| p.clip_media(c)).cloned();
    let c = p.clip_mut(id).unwrap();
    let local = (playhead - c.start).clamp(0.0, c.len);
    let start = c.start;

    ui.horizontal(|ui| {
        let what = match (&c.source, kind) {
            (Source::Text(_), _) => "글자",
            (Source::Solid(_), _) => "색",
            (_, TrackKind::Audio) => "소리",
            _ if media.as_ref().is_some_and(|m| m.kind == MediaKind::Image) => "그림",
            _ => "영상",
        };
        ui.label(RichText::new(what).color(theme::ACCENT).strong());
        ui.add(egui::TextEdit::singleline(&mut c.name).desired_width(f32::INFINITY));
    });
    ui.label(RichText::new(format!("{} ~ {}  (길이 {})", timecode::timecode(c.start, fps), timecode::timecode(c.end(), fps), timecode::timecode(c.len, fps))).small().color(theme::TEXT_DIM));
    let mut to_clip = false;
    if playhead < c.start || playhead >= c.end() {
        ui.horizontal(|ui| {
            ui.label(RichText::new("재생 위치가 이 클립 밖입니다").small().color(theme::TEXT_DIM));
            to_clip = ui.small_button("클립으로 이동").on_hover_text("재생 위치를 클립의 시작으로 옮깁니다 (미리보기에서 보며 고칠 수 있게)").clicked();
        });
    }
    ui.add_space(4.0);

    let mut jump = None;
    titles::ui::editor(ui, &mut c.source);
    if kind == TrackKind::Video {
        jump = jump.or(transform::ui::section_ui(ui, c, local, media.as_ref(), pw, ph));
        if media.as_ref().is_some_and(Media::has_video) {
            jump = jump.or(color_grade::ui::section_ui(ui, c, local));
        }
    }
    let heard = media.as_ref().is_some_and(|m| m.has_audio) && (kind == TrackKind::Audio || !c.audio_detached);
    jump = jump.or(clip_audio::ui::section_ui(ui, c, local, heard));
    if kind == TrackKind::Video {
        transition::ui::section_ui(ui, c);
    }
    let new_speed = if media.as_ref().is_some_and(|m| m.kind != MediaKind::Image) { speed::ui::section_ui(ui, c.speed) } else { None };
    keyframes::ui::ease_ui(ui, c, local);

    if let Some(s) = new_speed {
        p.set_speed(id, s);
    }
    out.seek = jump.map(|t| start + t).or(to_clip.then_some(start));
    out
}

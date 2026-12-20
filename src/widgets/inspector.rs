//! The selected clip's settings: what it is, then one page of them at a
//! time (기본: words and place, 움직임, 색, 소리, 효과: transition and speed).

use eframe::egui::{self, RichText};

use crate::entities::project::model::*;
use crate::features::{clip_audio, color_grade, motion, movement, speed, titles, transform, transition};
use crate::shared::lib::timecode;
use crate::shared::ui::{controls, theme};

/// The pages of a clip's settings.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Page {
    #[default]
    Basic,
    Move,
    Color,
    Sound,
    Effects,
}

impl Page {
    fn label(self) -> &'static str {
        match self {
            Page::Basic => "기본",
            Page::Move => "움직임",
            Page::Color => "색",
            Page::Sound => "소리",
            Page::Effects => "효과",
        }
    }
}

#[derive(Default)]
pub struct Out {
    /// Move the playhead here.
    pub seek: Option<f64>,
    /// Start or stop waiting for a movement's stretch on the timeline.
    pub making: Option<bool>,
}

/// `making`: a movement's stretch is being waited for on the timeline.
/// `page`: the page shown; one the clip has none of falls back to its first.
pub fn show(ui: &mut egui::Ui, p: &mut Project, id: Id, playhead: f64, making: bool, page: &mut Page) -> Out {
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

    let picture = kind == TrackKind::Video;
    let color = picture && media.as_ref().is_some_and(Media::has_video);
    let heard = media.as_ref().is_some_and(|m| m.has_audio) && (kind == TrackKind::Audio || !c.audio_detached);
    let timed = media.as_ref().is_some_and(|m| m.kind != MediaKind::Image);
    let has_basic = picture || !matches!(c.source, Source::Media(_));
    let pages: Vec<Page> = [(Page::Basic, has_basic), (Page::Move, true), (Page::Color, color), (Page::Sound, true), (Page::Effects, picture || timed)]
        .into_iter()
        .filter_map(|(pg, on)| on.then_some(pg))
        .collect();
    if !pages.contains(page) {
        *page = pages[0];
    }
    let items: Vec<(Page, &str)> = pages.iter().map(|pg| (*pg, pg.label())).collect();
    controls::tabs(ui, page, &items);

    let mut new_speed = None;
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        // One page at a time: its sections stay open, no folding.
        controls::set_flat(ui, true);
        match *page {
            Page::Basic => {
                titles::ui::editor(ui, &mut c.source);
                if picture {
                    transform::ui::section_ui(ui, c, local, media.as_ref(), pw, ph);
                }
            }
            Page::Move => {
                let mv = movement::ui::section_ui(ui, c, local, start, fps, &movement::ui::Parts { picture, color, sound: heard }, (pw, ph), making);
                out.making = mv.making;
                out.seek = mv.seek.map(|t| start + t);
                if picture {
                    ui.add_space(8.0);
                    motion::ui::section_ui(ui, c);
                }
            }
            Page::Color => color_grade::ui::section_ui(ui, c, local),
            Page::Sound => clip_audio::ui::section_ui(ui, c, local, heard),
            Page::Effects => {
                if picture {
                    transition::ui::section_ui(ui, c);
                    ui.add_space(8.0);
                }
                if timed {
                    new_speed = speed::ui::section_ui(ui, c.speed);
                }
            }
        }
        controls::set_flat(ui, false);
    });

    if let Some(s) = new_speed {
        p.set_speed(id, s);
    }
    out.seek = out.seek.or(to_clip.then_some(start));
    out
}

//! The frame the video is made in: its shape and sharpness, and frame rate.

use crate::entities::project::model::{Media, MediaKind, Project};

/// The shapes people make videos in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    /// 16:9 (YouTube, TV).
    Wide,
    /// 9:16 (Shorts, Reels, TikTok).
    Tall,
    /// 1:1.
    Square,
    /// 4:5 (Instagram feed).
    Portrait,
}

impl Shape {
    pub const ALL: [Shape; 4] = [Shape::Wide, Shape::Tall, Shape::Square, Shape::Portrait];

    pub fn label(self) -> &'static str {
        match self {
            Shape::Wide => "가로 16:9",
            Shape::Tall => "세로 9:16",
            Shape::Square => "정사각 1:1",
            Shape::Portrait => "세로 4:5",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Shape::Wide => "유튜브·TV",
            Shape::Tall => "쇼츠·릴스·틱톡",
            Shape::Square => "인스타그램",
            Shape::Portrait => "인스타 피드",
        }
    }

    /// Width over height.
    pub fn ratio(self) -> (u32, u32) {
        match self {
            Shape::Wide => (16, 9),
            Shape::Tall => (9, 16),
            Shape::Square => (1, 1),
            Shape::Portrait => (4, 5),
        }
    }

    /// The frame size at a sharpness (the short side in pixels: 720, 1080, 2160).
    pub fn size(self, short: u32) -> (u32, u32) {
        let (a, b) = self.ratio();
        let even = |v: u32| v & !1;
        if a >= b { (even(short * a / b), short) } else { (short, even(short * b / a)) }
    }

    pub fn of(w: u32, h: u32) -> Option<Shape> {
        Shape::ALL.into_iter().find(|s| {
            let (a, b) = s.ratio();
            (w as u64 * b as u64).abs_diff(h as u64 * a as u64) <= (a.max(b) as u64) * 2
        })
    }
}

/// The video the frame would follow: the first on the timeline (bottom
/// track first), else the first one brought in.
pub fn first_video(p: &Project) -> Option<&Media> {
    let on_timeline = p.video_tracks_drawn().flat_map(|t| t.clips.iter()).filter_map(|c| p.clip_media(c)).find(|m| m.kind == MediaKind::Video);
    on_timeline.or_else(|| p.media.iter().find(|m| m.kind == MediaKind::Video && m.width > 0))
}

/// Takes the frame's size and rate from `m`, as the first video put in
/// does; the frame follows the video again.
pub fn match_video(p: &mut Project, m: &Media) {
    if m.width > 0 && m.height > 0 {
        p.width = m.width & !1;
        p.height = m.height & !1;
    }
    if (10.0..=120.0).contains(&m.fps) {
        p.fps = (m.fps * 1000.0).round() / 1000.0;
    }
    p.frame_set = false;
}

/// The sharpness steps offered: the short side, and its name.
pub const SHARPNESS: [(u32, &str); 3] = [(720, "720p"), (1080, "1080p"), (2160, "4K")];

pub const FPS: [f64; 5] = [24.0, 25.0, 30.0, 50.0, 60.0];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chosen_frame_stays_and_can_follow_the_video_again() {
        let mut p = Project::new();
        (p.width, p.height) = Shape::Tall.size(1080);
        p.frame_set = true;
        let wide = Media { id: 0, path: "w.mp4".into(), kind: MediaKind::Video, duration: 3.0, width: 1280, height: 720, fps: 25.0, has_audio: false };
        let id = p.add_media(wide);
        p.place_media(id, 0.0, None);
        assert_eq!((p.width, p.height, p.fps), (1080, 1920, 30.0));
        let m = first_video(&p).unwrap().clone();
        match_video(&mut p, &m);
        assert_eq!((p.width, p.height, p.fps, p.frame_set), (1280, 720, 25.0, false));
    }

    #[test]
    fn sizes_and_shapes_round_trip() {
        assert_eq!(Shape::Wide.size(1080), (1920, 1080));
        assert_eq!(Shape::Tall.size(1080), (1080, 1920));
        assert_eq!(Shape::Portrait.size(1080), (1080, 1350));
        assert_eq!(Shape::Wide.size(2160), (3840, 2160));
        for s in Shape::ALL {
            for (q, _) in SHARPNESS {
                let (w, h) = s.size(q);
                assert_eq!(Shape::of(w, h), Some(s), "{s:?} {q}");
            }
        }
        assert_eq!(Shape::of(1000, 300), None);
    }
}

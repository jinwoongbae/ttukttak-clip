//! The frame the video is made in: its shape and sharpness, and frame rate.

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

/// The sharpness steps offered: the short side, and its name.
pub const SHARPNESS: [(u32, &str); 3] = [(720, "720p"), (1080, "1080p"), (2160, "4K")];

pub const FPS: [f64; 5] = [24.0, 25.0, 30.0, 50.0, 60.0];

#[cfg(test)]
mod tests {
    use super::*;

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

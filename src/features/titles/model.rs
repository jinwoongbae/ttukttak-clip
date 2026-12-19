//! 글자·색 화면 clips: the title styles to start from, and putting one down.

use crate::entities::project::model::{Id, Project, Source, TextFont, TextStyle};

/// Title styles to start from, sized for a `w`×`h` frame by its short side
/// (so a tall frame's titles fit across it as a wide frame's do).
pub fn presets(w: f32, h: f32) -> Vec<(&'static str, TextStyle)> {
    let h = w.min(h);
    let s = |size: f32| (h * size).round();
    vec![
        ("기본 제목", TextStyle { text: "제목을 입력하세요".into(), size: s(0.09), ..Default::default() }),
        ("굵은 제목", TextStyle { text: "뚝딱 제목".into(), size: s(0.12), font: TextFont::Black, outline: (h * 0.006).round(), shadow: false, ..Default::default() }),
        ("자막", TextStyle { text: "자막을 입력하세요".into(), size: s(0.05), font: TextFont::Plain, background: Some([0, 0, 0, 150]), shadow: false, ..Default::default() }),
        ("노란 강조", TextStyle { text: "여기를 보세요!".into(), size: s(0.08), color: [255, 214, 64, 255], font: TextFont::Black, outline: (h * 0.005).round(), ..Default::default() }),
        ("테두리 글자", TextStyle { text: "테두리".into(), size: s(0.1), color: [255, 255, 255, 255], outline: (h * 0.008).round(), outline_color: [234, 88, 74, 255], shadow: false, ..Default::default() }),
    ]
}

/// Colours offered for 색 화면.
pub const SOLIDS: [[u8; 4]; 6] = [[0, 0, 0, 255], [255, 255, 255, 255], [234, 88, 74, 255], [52, 92, 150, 255], [38, 176, 124, 255], [255, 214, 64, 255]];

/// Puts a title at `at`, over the pictures. Returns its id.
pub fn add_title(p: &mut Project, st: TextStyle, at: f64) -> Id {
    let name = st.text.lines().next().unwrap_or("글자").to_string();
    p.place_generated(Source::Text(st), &name, at, 4.0)
}

pub fn add_solid(p: &mut Project, c: [u8; 4], at: f64) -> Id {
    p.place_generated(Source::Solid(c), "색 화면", at, 4.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_goes_over_the_pictures() {
        let mut p = Project::new();
        let id = add_title(&mut p, presets(1920.0, 1080.0).remove(0).1, 2.0);
        let (ti, _) = p.find(id).unwrap();
        assert_eq!(p.tracks[ti].kind, crate::entities::project::model::TrackKind::Video);
        assert_eq!(p.clip(id).unwrap().name, "제목을 입력하세요");
    }

    #[test]
    fn a_tall_frame_gets_the_wide_frames_sizes() {
        let size = |w, h| presets(w, h).into_iter().map(|(_, s)| s.size).collect::<Vec<_>>();
        assert_eq!(size(1080.0, 1920.0), size(1920.0, 1080.0));
    }
}

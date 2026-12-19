//! Titles: letters turned into outlines (뚝딱체 built in, 맑은 고딕 from the
//! system for letters 뚝딱체 lacks), laid out in centred lines.

use std::sync::OnceLock;

use tiny_skia::{Path, PathBuilder, Rect};

use crate::entities::project::model::{Align, TextFont, TextStyle};
use crate::shared::lib::fonts;

static BOLD: &[u8] = include_bytes!("../../../assets/fonts/Ttukttak-Bold.ttf");
static BLACK: &[u8] = include_bytes!("../../../assets/fonts/Ttukttak-Black.ttf");

/// An installed Korean font: the fallback and the plain choice.
fn system() -> Option<&'static [u8]> {
    static F: OnceLock<Option<Vec<u8>>> = OnceLock::new();
    F.get_or_init(|| {
        let dir = std::env::var("WINDIR").map(|w| std::path::PathBuf::from(w).join("Fonts")).unwrap_or_else(|_| "C:/Windows/Fonts".into());
        ["malgunbd.ttf", "malgun.ttf", "NanumGothicBold.ttf", "NanumGothic.ttf"]
            .iter()
            .chain(["/usr/share/fonts/truetype/nanum/NanumGothicBold.ttf", "/System/Library/Fonts/AppleSDGothicNeo.ttc"].iter())
            .find_map(|n| std::fs::read(dir.join(n)).ok())
    })
    .as_deref()
}

fn faces(font: &TextFont) -> Vec<ttf_parser::Face<'static>> {
    let first: Option<(&'static [u8], u32)> = match font {
        TextFont::Bold => Some((BOLD, 0)),
        TextFont::Black => Some((BLACK, 0)),
        TextFont::Plain => system().map(|d| (d, 0)),
        TextFont::Installed { path, index, .. } => fonts::bytes(path).map(|d| (d, *index)),
    };
    [first, system().map(|d| (d, 0)), Some((BOLD, 0))].into_iter().flatten().filter_map(|(d, i)| ttf_parser::Face::parse(d, i).ok()).collect()
}

struct Builder<'a> {
    pb: &'a mut PathBuilder,
    x: f32,
    y: f32,
    s: f32,
}

impl ttf_parser::OutlineBuilder for Builder<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        self.pb.move_to(self.x + x * self.s, self.y - y * self.s);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.pb.line_to(self.x + x * self.s, self.y - y * self.s);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.pb.quad_to(self.x + x1 * self.s, self.y - y1 * self.s, self.x + x * self.s, self.y - y * self.s);
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.pb.cubic_to(self.x + x1 * self.s, self.y - y1 * self.s, self.x + x2 * self.s, self.y - y2 * self.s, self.x + x * self.s, self.y - y * self.s);
    }
    fn close(&mut self) {
        self.pb.close();
    }
}

/// The letters' outline, centred on (0, 0) in project pixels, and the box
/// the lines take up.
pub fn layout(st: &TextStyle) -> Option<(Path, Rect)> {
    let faces = faces(&st.font);
    let main = faces.first()?;
    let em = main.units_per_em() as f32;
    let s0 = st.size / em;
    let line_h = st.size * 1.3;
    let ascent = main.ascender() as f32 * s0;
    let descent = -(main.descender() as f32) * s0;
    // Each line's letters: (face, glyph, advance in pixels).
    let lines: Vec<Vec<(usize, ttf_parser::GlyphId, f32)>> = st
        .text
        .split('\n')
        .map(|line| {
            line.chars()
                .filter(|c| !c.is_control())
                .map(|ch| {
                    let (fi, g) = faces.iter().enumerate().find_map(|(i, f)| f.glyph_index(ch).map(|g| (i, g))).unwrap_or((0, ttf_parser::GlyphId(0)));
                    let f = &faces[fi];
                    let s = st.size / f.units_per_em() as f32;
                    (fi, g, f.glyph_hor_advance(g).unwrap_or(0) as f32 * s)
                })
                .collect()
        })
        .collect();
    let widths: Vec<f32> = lines.iter().map(|l| l.iter().map(|g| g.2).sum()).collect();
    let max_w = widths.iter().cloned().fold(0.0, f32::max);
    let total_h = line_h * (lines.len() as f32 - 1.0) + ascent + descent;
    let top = -total_h / 2.0;
    let mut pb = PathBuilder::new();
    for (li, line) in lines.iter().enumerate() {
        let mut x = match st.align {
            Align::Left => -max_w / 2.0,
            Align::Center => -widths[li] / 2.0,
            Align::Right => max_w / 2.0 - widths[li],
        };
        let baseline = top + ascent + li as f32 * line_h;
        for &(fi, g, adv) in line {
            let f = &faces[fi];
            let s = st.size / f.units_per_em() as f32;
            let mut b = Builder { pb: &mut pb, x, y: baseline, s };
            f.outline_glyph(g, &mut b);
            x += adv;
        }
    }
    let bounds = Rect::from_xywh(-max_w / 2.0, top, max_w.max(1.0), total_h.max(1.0))?;
    Some((pb.finish().unwrap_or_else(|| PathBuilder::from_rect(Rect::from_xywh(0.0, 0.0, 0.01, 0.01).unwrap())), bounds))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hangul_and_latin_have_outlines() {
        let st = TextStyle { text: "뚝딱 Video\n두 번째 줄".into(), ..Default::default() };
        let (path, rect) = layout(&st).unwrap();
        let b = path.bounds();
        assert!(b.width() > st.size * 3.0, "{b:?}");
        assert!(rect.height() > st.size * 2.0);
        assert!((rect.left() + rect.right()).abs() < 1.0, "centred");
    }

    #[test]
    fn an_installed_font_draws_differently() {
        let Some(fi) = crate::shared::lib::fonts::list_now().iter().find(|f| f.hangul && !f.name.contains("맑은") && !f.name.contains("뚝딱")).cloned() else { return };
        let mut st = TextStyle { text: "가나다".into(), ..Default::default() };
        let a = layout(&st).unwrap().0.bounds();
        st.font = TextFont::Installed { name: fi.name, path: fi.path, index: fi.index };
        let b = layout(&st).unwrap().0.bounds();
        assert!((a.width() - b.width()).abs() > 0.5 || (a.height() - b.height()).abs() > 0.5, "{a:?} {b:?}");
    }

}

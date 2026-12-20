//! Toolbar icons drawn with the egui painter (crisp at any DPI, no image
//! files), in the same hand as 뚝딱문서 and 뚝딱캐드.

use eframe::egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, pos2, vec2};
use std::f32::consts::{FRAC_PI_2, PI};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    New,
    Open,
    Save,
    SaveAs,
    Import,
    Export,
    Undo,
    Redo,
    Cut,
    Delete,
    Ripple,
    Detach,
    Text,
    Solid,
    Transition,
    VideoTrack,
    AudioTrack,
    Settings,
    Snap,
    Fit,
    Play,
    Pause,
    PrevFrame,
    NextFrame,
    ToStart,
    ToEnd,
    Eye,
    EyeOff,
    Speaker,
    Mute,
    Lock,
    Unlock,
    Grid,
    Film,
    Plus,
    Minus,
    /// Out into a window of its own.
    PopOut,
    /// Back in from a window of its own.
    DockIn,
}

/// Paint `icon` inside `r` (designed on a 24x24 grid). `accent` colours details.
pub fn paint(p: &Painter, r: Rect, icon: Icon, color: Color32, accent: Color32) {
    let s = r.width().min(r.height()) / 24.0;
    let o = r.center() - vec2(12.0, 12.0) * s;
    let at = |x: f32, y: f32| o + vec2(x, y) * s;
    let st = Stroke::new(1.6 * s.max(0.75), color);
    let thin = Stroke::new(1.1 * s.max(0.75), color.gamma_multiply(0.7));
    let acc = Stroke::new(st.width, accent);
    let line = |a: Pos2, b: Pos2, k: Stroke| {
        p.line_segment([a, b], k);
    };
    let poly = |pts: &[(f32, f32)], closed: bool, k: Stroke| {
        let pts: Vec<Pos2> = pts.iter().map(|(x, y)| at(*x, *y)).collect();
        p.add(if closed { Shape::closed_line(pts, k) } else { Shape::line(pts, k) });
    };
    let fill = |pts: &[(f32, f32)], c: Color32| {
        let pts: Vec<Pos2> = pts.iter().map(|(x, y)| at(*x, *y)).collect();
        p.add(Shape::convex_polygon(pts, c, Stroke::NONE));
    };
    let arrow_head = |tip: Pos2, dir: eframe::egui::Vec2, c: Color32| {
        let d = dir.normalized() * 3.6 * s;
        let n = vec2(-d.y, d.x) * 0.75;
        p.add(Shape::convex_polygon(vec![tip, tip - d + n, tip - d - n], c, Stroke::NONE));
    };
    let rect = |x0: f32, y0: f32, x1: f32, y1: f32, rad: f32, k: Stroke| {
        p.rect_stroke(Rect::from_min_max(at(x0, y0), at(x1, y1)), rad * s, k, StrokeKind::Middle);
    };
    // A film frame with sprocket holes: the mark for video.
    let film = |x0: f32, y0: f32, x1: f32, y1: f32| {
        rect(x0, y0, x1, y1, 1.5, st);
        let n = ((x1 - x0) / 4.0).floor() as i32;
        for i in 0..n {
            let x = x0 + 2.2 + i as f32 * 4.0;
            p.rect_filled(Rect::from_min_size(at(x, y0 + 1.3), vec2(1.6, 1.3) * s), 0.0, color.gamma_multiply(0.8));
            p.rect_filled(Rect::from_min_size(at(x, y1 - 2.6), vec2(1.6, 1.3) * s), 0.0, color.gamma_multiply(0.8));
        }
    };
    let speaker = || {
        poly(&[(4.0, 9.5), (8.0, 9.5), (13.0, 5.0), (13.0, 19.0), (8.0, 14.5), (4.0, 14.5)], true, st);
    };
    let padlock = |open: bool| {
        rect(5.0, 11.0, 19.0, 21.0, 2.0, st);
        let pts: Vec<Pos2> = (0..=16)
            .map(|i| {
                let a = PI + PI * i as f32 / 16.0;
                at(12.0 + 4.5 * a.cos(), 11.0 + 5.0 * a.sin() + 0.0)
            })
            .collect();
        let pts: Vec<Pos2> = if open { pts.into_iter().map(|q| q - vec2(0.0, 2.5 * s)).collect() } else { pts };
        p.add(Shape::line(pts, st));
        if open {
            line(at(16.5, 8.5), at(16.5, 10.5), st);
        }
        p.circle_filled(at(12.0, 16.0), 1.3 * s, accent);
    };
    match icon {
        Icon::New => {
            film(4.0, 5.0, 20.0, 19.0);
            line(at(12.0, 9.0), at(12.0, 15.0), acc);
            line(at(9.0, 12.0), at(15.0, 12.0), acc);
        }
        Icon::Open => {
            poly(&[(3.0, 6.0), (9.0, 6.0), (11.0, 8.0), (20.0, 8.0), (20.0, 19.0), (3.0, 19.0)], true, st);
            line(at(3.0, 11.0), at(20.0, 11.0), st);
        }
        Icon::Save | Icon::SaveAs => {
            poly(&[(4.0, 4.0), (17.0, 4.0), (20.0, 7.0), (20.0, 20.0), (4.0, 20.0)], true, st);
            poly(&[(8.0, 4.0), (8.0, 9.0), (15.0, 9.0), (15.0, 4.0)], false, thin);
            rect(7.5, 13.0, 16.5, 20.0, 0.0, thin);
            if icon == Icon::SaveAs {
                line(at(14.0, 22.0), at(22.0, 14.0), acc);
                arrow_head(at(22.5, 13.5), vec2(1.0, -1.0), accent);
            }
        }
        Icon::Import => {
            film(3.0, 11.0, 21.0, 21.0);
            line(at(12.0, 2.5), at(12.0, 8.5), acc);
            arrow_head(at(12.0, 10.0), vec2(0.0, 1.0), accent);
        }
        Icon::Export => {
            film(3.0, 11.0, 21.0, 21.0);
            line(at(12.0, 9.5), at(12.0, 4.0), acc);
            arrow_head(at(12.0, 2.5), vec2(0.0, -1.0), accent);
        }
        Icon::Undo | Icon::Redo => {
            let flip = icon == Icon::Redo;
            let fx = |x: f32| if flip { 24.0 - x } else { x };
            let pts: Vec<Pos2> = (0..=20)
                .map(|i| {
                    let a = -FRAC_PI_2 + PI * i as f32 / 20.0;
                    at(fx(12.0 + 6.5 * a.cos()), 12.5 + 6.5 * a.sin())
                })
                .collect();
            p.add(Shape::line(pts, st));
            line(at(fx(12.0), 6.0), at(fx(7.0), 6.0), st);
            line(at(fx(12.0), 19.0), at(fx(6.0), 19.0), st);
            arrow_head(at(fx(4.5), 6.0), vec2(if flip { 1.0 } else { -1.0 }, 0.0), color);
        }
        Icon::Cut => {
            p.circle_stroke(at(7.0, 17.5), 3.0 * s, st);
            p.circle_stroke(at(17.0, 17.5), 3.0 * s, st);
            line(at(9.0, 15.3), at(18.0, 3.5), st);
            line(at(15.0, 15.3), at(6.0, 3.5), st);
            p.circle_filled(at(12.0, 11.3), 1.2 * s, accent);
        }
        Icon::Delete => {
            line(at(4.0, 6.5), at(20.0, 6.5), st);
            poly(&[(9.0, 6.5), (9.5, 3.5), (14.5, 3.5), (15.0, 6.5)], false, st);
            poly(&[(6.0, 6.5), (7.0, 20.5), (17.0, 20.5), (18.0, 6.5)], false, st);
            line(at(10.0, 10.0), at(10.3, 17.0), Stroke::new(st.width, accent));
            line(at(14.0, 10.0), at(13.7, 17.0), Stroke::new(st.width, accent));
        }
        Icon::Ripple => {
            rect(2.5, 7.0, 8.5, 17.0, 1.5, st);
            rect(15.5, 7.0, 21.5, 17.0, 1.5, st);
            line(at(14.0, 12.0), at(11.0, 12.0), acc);
            arrow_head(at(9.5, 12.0), vec2(-1.0, 0.0), accent);
        }
        Icon::Detach => {
            film(3.0, 3.0, 21.0, 11.0);
            let pts: Vec<Pos2> = (0..=24).map(|i| at(3.0 + i as f32 * 0.75, 18.0 + (i as f32 * 1.1).sin() * 2.5 * if i % 2 == 0 { 1.0 } else { 0.4 })).collect();
            p.add(Shape::line(pts, acc));
        }
        Icon::Text => {
            line(at(5.0, 5.0), at(19.0, 5.0), st);
            line(at(5.0, 5.0), at(5.0, 7.5), st);
            line(at(19.0, 5.0), at(19.0, 7.5), st);
            line(at(12.0, 5.0), at(12.0, 19.0), st);
            line(at(9.0, 19.0), at(15.0, 19.0), st);
            line(at(16.0, 13.0), at(21.0, 13.0), acc);
        }
        Icon::Solid => {
            rect(4.0, 5.0, 20.0, 19.0, 2.0, st);
            p.rect_filled(Rect::from_min_max(at(7.0, 8.0), at(17.0, 16.0)), 1.0 * s, accent);
        }
        Icon::Transition => {
            rect(2.5, 6.0, 12.0, 18.0, 1.5, st);
            p.rect_filled(Rect::from_min_max(at(12.0, 6.0), at(21.5, 18.0)), 1.5 * s, accent.gamma_multiply(0.85));
            line(at(12.0, 3.5), at(12.0, 20.5), Stroke::new(st.width, color));
        }
        Icon::VideoTrack | Icon::AudioTrack => {
            if icon == Icon::VideoTrack {
                film(2.5, 7.0, 16.5, 17.0);
            } else {
                rect(2.5, 7.0, 16.5, 17.0, 1.5, st);
                let pts: Vec<Pos2> = (0..=16).map(|i| at(4.0 + i as f32 * 0.7, 12.0 + (i as f32 * 1.3).sin() * 2.6)).collect();
                p.add(Shape::line(pts, thin));
            }
            plus(p, at(19.5, 12.0), 3.2 * s, 1.6 * s.max(0.75), accent);
        }
        Icon::Settings => {
            p.circle_stroke(at(12.0, 12.0), 3.0 * s, Stroke::new(st.width, accent));
            for i in 0..8 {
                let a = i as f32 * PI / 4.0;
                line(at(12.0 + 6.0 * a.cos(), 12.0 + 6.0 * a.sin()), at(12.0 + 8.8 * a.cos(), 12.0 + 8.8 * a.sin()), Stroke::new(2.2 * s, color));
            }
            p.circle_stroke(at(12.0, 12.0), 6.2 * s, st);
        }
        Icon::Snap => {
            let pts: Vec<Pos2> = (0..=16)
                .map(|i| {
                    let a = PI + PI * i as f32 / 16.0;
                    at(12.0 + 7.0 * a.cos(), 13.0 + 7.0 * a.sin())
                })
                .collect();
            p.add(Shape::line(pts, Stroke::new(3.2 * s, color)));
            line(at(5.0, 13.0), at(5.0, 19.0), Stroke::new(3.2 * s, color));
            line(at(19.0, 13.0), at(19.0, 19.0), Stroke::new(3.2 * s, color));
            line(at(5.0, 17.5), at(5.0, 20.0), Stroke::new(3.2 * s, accent));
            line(at(19.0, 17.5), at(19.0, 20.0), Stroke::new(3.2 * s, accent));
        }
        Icon::Fit => {
            for (x, y, dx, dy) in [(4.0, 4.0, 1.0, 1.0), (20.0, 4.0, -1.0, 1.0), (4.0, 20.0, 1.0, -1.0), (20.0, 20.0, -1.0, -1.0)] {
                line(at(x, y), at(x + 5.0 * dx, y), st);
                line(at(x, y), at(x, y + 5.0 * dy), st);
            }
            line(at(8.0, 12.0), at(16.0, 12.0), acc);
        }
        Icon::Play => fill(&[(7.0, 4.5), (19.5, 12.0), (7.0, 19.5)], color),
        Icon::Pause => {
            p.rect_filled(Rect::from_min_max(at(6.5, 5.0), at(10.5, 19.0)), 1.0 * s, color);
            p.rect_filled(Rect::from_min_max(at(13.5, 5.0), at(17.5, 19.0)), 1.0 * s, color);
        }
        Icon::PrevFrame | Icon::NextFrame => {
            let f = |x: f32| if icon == Icon::NextFrame { 24.0 - x } else { x };
            fill(&[(f(17.0), 6.0), (f(17.0), 18.0), (f(8.0), 12.0)], color);
            p.rect_filled(Rect::from_min_max(at(f(5.0).min(f(7.0)), 6.0), at(f(5.0).max(f(7.0)), 18.0)), 0.0, color);
        }
        Icon::ToStart | Icon::ToEnd => {
            let f = |x: f32| if icon == Icon::ToEnd { 24.0 - x } else { x };
            fill(&[(f(13.0), 6.0), (f(13.0), 18.0), (f(6.5), 12.0)], color);
            fill(&[(f(20.0), 6.0), (f(20.0), 18.0), (f(13.5), 12.0)], color);
            p.rect_filled(Rect::from_min_max(at(f(4.0).min(f(5.8)), 6.0), at(f(4.0).max(f(5.8)), 18.0)), 0.0, color);
        }
        Icon::Eye | Icon::EyeOff => {
            let top: Vec<Pos2> = (0..=16).map(|i| at(3.0 + i as f32 * 18.0 / 16.0, 12.0 - (PI * i as f32 / 16.0).sin() * 6.0)).collect();
            let bot: Vec<Pos2> = (0..=16).map(|i| at(3.0 + i as f32 * 18.0 / 16.0, 12.0 + (PI * i as f32 / 16.0).sin() * 6.0)).collect();
            p.add(Shape::line(top, st));
            p.add(Shape::line(bot, st));
            p.circle_stroke(at(12.0, 12.0), 2.8 * s, st);
            if icon == Icon::EyeOff {
                line(at(4.0, 20.0), at(20.0, 4.0), Stroke::new(st.width, accent));
            } else {
                p.circle_filled(at(12.0, 12.0), 1.2 * s, accent);
            }
        }
        Icon::Speaker | Icon::Mute => {
            speaker();
            if icon == Icon::Mute {
                line(at(16.0, 9.0), at(21.0, 15.0), Stroke::new(st.width, accent));
                line(at(21.0, 9.0), at(16.0, 15.0), Stroke::new(st.width, accent));
            } else {
                for (rad, k) in [(4.0, acc), (7.5, st)] {
                    let pts: Vec<Pos2> = (0..=10)
                        .map(|i| {
                            let a = -0.8 + 1.6 * i as f32 / 10.0;
                            at(13.0 + rad * a.cos(), 12.0 + rad * a.sin())
                        })
                        .collect();
                    p.add(Shape::line(pts, k));
                }
            }
        }
        Icon::Film => {
            film(3.0, 5.0, 21.0, 19.0);
            fill(&[(10.0, 9.0), (15.5, 12.0), (10.0, 15.0)], accent);
        }
        Icon::Grid => {
            rect(3.5, 3.5, 20.5, 20.5, 1.5, st);
            for v in [9.2, 14.8] {
                line(at(v, 3.5), at(v, 20.5), thin);
                line(at(3.5, v), at(20.5, v), thin);
            }
            p.circle_filled(at(14.8, 14.8), 2.2 * s, accent);
        }
        Icon::Lock => padlock(false),
        Icon::Unlock => padlock(true),
        Icon::Plus => plus(p, r.center(), (6.0 * s).max(5.0), 2.0, color),
        Icon::Minus => minus(p, r.center(), (6.0 * s).max(5.0), 2.0, color),
        Icon::PopOut => {
            // Two windows, one over the other (⧉): out into a window of its own.
            poly(&[(8.0, 7.0), (8.0, 4.0), (21.0, 4.0), (21.0, 15.0), (17.0, 15.0)], false, thin);
            rect(3.0, 9.0, 16.0, 20.0, 1.0, st);
            line(at(3.0, 12.0), at(16.0, 12.0), acc);
        }
        Icon::DockIn => {
            // A window with a panel down its right side: back into the panel.
            rect(3.0, 5.0, 21.0, 19.0, 1.0, st);
            p.rect_filled(Rect::from_min_max(at(14.0, 5.0), at(21.0, 19.0)), 0.0, accent.gamma_multiply(0.55));
            line(at(14.0, 5.0), at(14.0, 19.0), acc);
        }
    }
}

/// Snaps a bar of `thick` points to whole screen pixels: returns the pixel
/// count and where the bar's centre must sit so its edges fall on pixel lines.
fn snap(p: &Painter, centre: f32, thick: f32) -> (f32, f32) {
    let ppp = p.pixels_per_point();
    let px = (thick * ppp).round().max(1.0);
    let c = centre * ppp;
    // Odd widths centre on a pixel's middle, even ones on a pixel edge.
    let c = if px as i32 % 2 == 1 { c.floor() + 0.5 } else { c.round() };
    (px / ppp, c / ppp)
}

/// A crisp "+": two filled bars on whole pixels, arms of equal length.
pub fn plus(p: &Painter, centre: Pos2, arm: f32, thick: f32, color: Color32) {
    let (t, cx) = snap(p, centre.x, thick);
    let (_, cy) = snap(p, centre.y, thick);
    let ppp = p.pixels_per_point();
    let a = ((arm - t / 2.0) * ppp).round().max(1.0) / ppp + t / 2.0;
    p.rect_filled(Rect::from_center_size(pos2(cx, cy), vec2(2.0 * a, t)), 0.0, color);
    p.rect_filled(Rect::from_center_size(pos2(cx, cy - (a + t / 2.0) / 2.0), vec2(t, a - t / 2.0)), 0.0, color);
    p.rect_filled(Rect::from_center_size(pos2(cx, cy + (a + t / 2.0) / 2.0), vec2(t, a - t / 2.0)), 0.0, color);
}

/// The matching crisp "−".
pub fn minus(p: &Painter, centre: Pos2, arm: f32, thick: f32, color: Color32) {
    let (t, cx) = snap(p, centre.x, thick);
    let (_, cy) = snap(p, centre.y, thick);
    let ppp = p.pixels_per_point();
    let a = ((arm - t / 2.0) * ppp).round().max(1.0) / ppp + t / 2.0;
    p.rect_filled(Rect::from_center_size(pos2(cx, cy), vec2(2.0 * a, t)), 0.0, color);
}

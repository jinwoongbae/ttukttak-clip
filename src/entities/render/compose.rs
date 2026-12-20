//! One frame of the project: video tracks drawn bottom to top, each clip
//! placed, turned, faded and colour-graded, transitions mixed in.

use tiny_skia::{
    BlendMode, Color, FillRule, FilterQuality, LineJoin, Mask, Paint, PathBuilder, Pixmap, PixmapPaint, PixmapRef, Point, Rect, Stroke, Transform,
};

use super::color::{Grade, grade};
use super::{text, transition_at};
use crate::entities::media::Decoders;
use crate::entities::project::model::*;

/// Draws the project at time `t` into a picture `w`×`h` (the project's
/// shape, any size).
pub fn render(p: &Project, dec: &mut Decoders, t: f64, w: u32, h: u32) -> Pixmap {
    let mut canvas = Pixmap::new(w.max(1), h.max(1)).unwrap();
    let [r, g, b] = p.background;
    canvas.fill(Color::from_rgba8(r, g, b, 255));
    let mut cx = Cx { p, dec, w: w.max(1), h: h.max(1), k: w.max(1) as f32 / p.width.max(1) as f32 };
    for track in p.video_tracks_drawn() {
        if !track.hidden {
            cx.track(&mut canvas, track, t);
        }
    }
    canvas
}

struct Cx<'a> {
    p: &'a Project,
    dec: &'a mut Decoders,
    w: u32,
    h: u32,
    /// Output pixels per project pixel.
    k: f32,
}

impl Cx<'_> {
    fn layer(&self) -> Pixmap {
        Pixmap::new(self.w, self.h).unwrap()
    }

    fn track(&mut self, canvas: &mut Pixmap, track: &Track, t: f64) {
        if let Some((from, to, pr)) = transition_at(track, t) {
            let kind = track.clips[to].transition.map(|x| x.kind).unwrap_or(TransitionKind::Dissolve);
            let mut a = self.layer();
            if let Some(i) = from {
                self.clip(&mut a, &track.clips[i], t, Transform::identity(), 1.0, None);
            }
            let mut b = self.layer();
            self.clip(&mut b, &track.clips[to], t, Transform::identity(), 1.0, None);
            self.mix(canvas, &a, &b, kind, pr.clamp(0.0, 1.0));
        } else if let Some(i) = track.clip_at(t) {
            self.clip(canvas, &track.clips[i], t, Transform::identity(), 1.0, None);
        }
    }

    /// Draws the two sides of a transition at progress `pr`.
    fn mix(&self, canvas: &mut Pixmap, a: &Pixmap, b: &Pixmap, kind: TransitionKind, pr: f32) {
        let (w, h) = (self.w as f32, self.h as f32);
        let plain = |opacity: f32| PixmapPaint { opacity: opacity.clamp(0.0, 1.0), blend_mode: BlendMode::SourceOver, quality: FilterQuality::Bilinear };
        let plus = |opacity: f32| PixmapPaint { opacity: opacity.clamp(0.0, 1.0), blend_mode: BlendMode::Plus, quality: FilterQuality::Bilinear };
        let id = Transform::identity();
        match kind {
            TransitionKind::Dissolve | TransitionKind::Zoom => {
                // Summed, so the two make one whole picture over what is below.
                let mut sum = self.layer();
                let (ta, tb) = if kind == TransitionKind::Zoom {
                    let sa = 1.0 + 0.6 * pr;
                    let sb = 1.0 + 0.6 * (pr - 1.0) * -0.5;
                    (Transform::from_scale(sa, sa).post_translate(w / 2.0 * (1.0 - sa), h / 2.0 * (1.0 - sa)), Transform::from_scale(sb, sb).post_translate(w / 2.0 * (1.0 - sb), h / 2.0 * (1.0 - sb)))
                } else {
                    (id, id)
                };
                sum.draw_pixmap(0, 0, a.as_ref(), &plus(1.0 - pr), ta, None);
                sum.draw_pixmap(0, 0, b.as_ref(), &plus(pr), tb, None);
                canvas.draw_pixmap(0, 0, sum.as_ref(), &plain(1.0), id, None);
            }
            TransitionKind::DipBlack | TransitionKind::DipWhite => {
                let (layer, amount) = if pr < 0.5 { (a, pr * 2.0) } else { (b, (1.0 - pr) * 2.0) };
                canvas.draw_pixmap(0, 0, layer.as_ref(), &plain(1.0), id, None);
                let v = if kind == TransitionKind::DipWhite { 255 } else { 0 };
                let mut paint = Paint::default();
                paint.set_color_rgba8(v, v, v, (amount * 255.0).round() as u8);
                canvas.fill_rect(Rect::from_xywh(0.0, 0.0, w, h).unwrap(), &paint, id, None);
            }
            TransitionKind::WipeLeft | TransitionKind::WipeRight | TransitionKind::Circle => {
                canvas.draw_pixmap(0, 0, a.as_ref(), &plain(1.0), id, None);
                let path = match kind {
                    TransitionKind::WipeLeft => PathBuilder::from_rect(Rect::from_xywh(w * (1.0 - pr), 0.0, (w * pr).max(0.01), h).unwrap()),
                    TransitionKind::WipeRight => PathBuilder::from_rect(Rect::from_xywh(0.0, 0.0, (w * pr).max(0.01), h).unwrap()),
                    _ => {
                        let r = (w * w + h * h).sqrt() / 2.0 * pr;
                        PathBuilder::from_circle(w / 2.0, h / 2.0, r.max(0.01)).unwrap()
                    }
                };
                let mut mask = Mask::new(self.w, self.h).unwrap();
                mask.fill_path(&path, FillRule::Winding, true, id);
                canvas.draw_pixmap(0, 0, b.as_ref(), &plain(1.0), id, Some(&mask));
            }
            TransitionKind::SlideLeft => {
                canvas.draw_pixmap(0, 0, a.as_ref(), &plain(1.0), Transform::from_translate(-w * pr, 0.0), None);
                canvas.draw_pixmap(0, 0, b.as_ref(), &plain(1.0), Transform::from_translate(w * (1.0 - pr), 0.0), None);
            }
            TransitionKind::SlideUp => {
                canvas.draw_pixmap(0, 0, a.as_ref(), &plain(1.0), Transform::from_translate(0.0, -h * pr), None);
                canvas.draw_pixmap(0, 0, b.as_ref(), &plain(1.0), Transform::from_translate(0.0, h * (1.0 - pr)), None);
            }
        }
    }

    /// The clip's placement on the output: centre, turn, size, in output pixels
    /// per project pixel (content is drawn around (0, 0)).
    fn placement(&self, c: &Clip, local: f64) -> Transform {
        let tr = &c.transform;
        let fx = c.motion_fx(local, self.p.width as f32, self.p.height as f32);
        let s = tr.scale.at(local) * fx.scale;
        Transform::from_translate(self.w as f32 / 2.0 + (tr.x.at(local) + fx.dx) * self.k, self.h as f32 / 2.0 + (tr.y.at(local) + fx.dy) * self.k)
            .pre_rotate(tr.rotation.at(local))
            .pre_scale(s * self.k, s * self.k)
    }

    fn clip(&mut self, dst: &mut Pixmap, c: &Clip, t: f64, extra: Transform, alpha: f32, mask: Option<&Mask>) {
        let local = t - c.start;
        let fx = c.motion_fx(local, self.p.width as f32, self.p.height as f32);
        let opacity = (c.transform.opacity.at(local) * c.fade_gain(local.clamp(0.0, c.len)) * fx.alpha * alpha).clamp(0.0, 1.0);
        if opacity <= 0.001 {
            return;
        }
        let place = self.placement(c, local).post_concat(extra);
        match &c.source {
            Source::Media(id) => {
                let Some(m) = self.p.media(*id) else { return };
                if !m.has_video() {
                    return;
                }
                let (dw, dh) = fitted(m, self.p, c.fill);
                // Decoded only as large as it shows (a zoomed clip needs more).
                let most = c.transform.scale.keys.iter().map(|k| k.v).fold(c.transform.scale.value, f32::max).max(1.0);
                let want_w = (dw * self.k * most).ceil() as u32;
                let want_h = (dh * self.k * most).ceil() as u32;
                let Some(f) = self.dec.frame(c.id, m, c.source_time(t), want_w.max(2), want_h.max(2)) else { return };
                let g = Grade {
                    brightness: c.color.brightness.at(local),
                    contrast: c.color.contrast.at(local),
                    saturation: c.color.saturation.at(local),
                    temperature: c.color.temperature.at(local),
                };
                let graded;
                let f = if g.is_identity() {
                    &*f
                } else {
                    graded = grade(&f, &g);
                    &graded
                };
                let Some(src) = PixmapRef::from_bytes(&f.data, f.w, f.h) else { return };
                let tf = place.pre_scale(dw / f.w as f32, dh / f.h as f32).pre_translate(-(f.w as f32) / 2.0, -(f.h as f32) / 2.0);
                let paint = PixmapPaint { opacity, blend_mode: BlendMode::SourceOver, quality: FilterQuality::Bilinear };
                dst.draw_pixmap(0, 0, src, &paint, tf, mask);
            }
            Source::Solid(rgba) => {
                let mut paint = Paint::default();
                paint.set_color_rgba8(rgba[0], rgba[1], rgba[2], (rgba[3] as f32 * opacity) as u8);
                let r = Rect::from_xywh(-(self.p.width as f32) / 2.0, -(self.p.height as f32) / 2.0, self.p.width as f32, self.p.height as f32).unwrap();
                dst.fill_rect(r, &paint, place, mask);
            }
            Source::Text(st) => draw_text(dst, st, place, opacity, mask),
        }
    }
}

/// The clip seen at frame point (`x`, `y`) at time `t`: the topmost one
/// drawn there, on a shown and unlocked video track.
pub fn clip_at(p: &Project, t: f64, x: f32, y: f32) -> Option<crate::entities::project::model::Id> {
    // Tracks run top to bottom, and the top one is drawn over the rest.
    for tr in p.tracks.iter().filter(|tr| tr.kind == crate::entities::project::model::TrackKind::Video && !tr.hidden && !tr.locked) {
        let Some(ci) = tr.clip_at(t) else { continue };
        let c = &tr.clips[ci];
        if let Some(q) = outline(p, c, t)
            && inside(&q, x, y)
        {
            return Some(c.id);
        }
    }
    None
}

/// Whether a point is inside a four-cornered shape (corners in order).
fn inside(q: &[Point; 4], x: f32, y: f32) -> bool {
    let side = |a: Point, b: Point| (b.x - a.x) * (y - a.y) - (b.y - a.y) * (x - a.x);
    let s: Vec<f32> = (0..4).map(|i| side(q[i], q[(i + 1) % 4])).collect();
    s.iter().all(|v| *v >= 0.0) || s.iter().all(|v| *v <= 0.0)
}

/// The size a media clip shows at with scale 1: fitted inside the frame,
/// or (`fill`) covering it.
pub fn fitted(m: &Media, p: &Project, fill: bool) -> (f32, f32) {
    let (mw, mh) = (m.width.max(1) as f32, m.height.max(1) as f32);
    let (a, b) = (p.width as f32 / mw, p.height as f32 / mh);
    let s = if fill { a.max(b) } else { a.min(b) };
    (mw * s, mh * s)
}

fn rgba(c: [u8; 4], opacity: f32) -> Color {
    Color::from_rgba8(c[0], c[1], c[2], (c[3] as f32 * opacity).round() as u8)
}

fn draw_text(dst: &mut Pixmap, st: &TextStyle, place: Transform, opacity: f32, mask: Option<&Mask>) {
    let Some((path, rect)) = text::layout(st) else { return };
    let mut paint = Paint { anti_alias: true, ..Default::default() };
    if let Some(bg) = st.background {
        let pad = st.size * 0.3;
        let r = Rect::from_ltrb(rect.left() - pad, rect.top() - pad * 0.6, rect.right() + pad, rect.bottom() + pad * 0.6).unwrap();
        paint.set_color(rgba(bg, opacity));
        let rr = rounded(r, st.size * 0.18);
        dst.fill_path(&rr, &paint, FillRule::Winding, place, mask);
    }
    if st.shadow {
        let d = st.size * 0.05;
        paint.set_color(Color::from_rgba(0.0, 0.0, 0.0, 0.55 * opacity).unwrap());
        dst.fill_path(&path, &paint, FillRule::Winding, place.pre_translate(d, d), mask);
    }
    if st.outline > 0.0 {
        paint.set_color(rgba(st.outline_color, opacity));
        let stroke = Stroke { width: st.outline * 2.0, line_join: LineJoin::Round, ..Default::default() };
        dst.stroke_path(&path, &paint, &stroke, place, mask);
    }
    paint.set_color(rgba(st.color, opacity));
    dst.fill_path(&path, &paint, FillRule::Winding, place, mask);
}

fn rounded(r: Rect, rad: f32) -> tiny_skia::Path {
    let rad = rad.min(r.width() / 2.0).min(r.height() / 2.0);
    let (l, t, rt, b) = (r.left(), r.top(), r.right(), r.bottom());
    let mut pb = PathBuilder::new();
    pb.move_to(l + rad, t);
    pb.line_to(rt - rad, t);
    pb.quad_to(rt, t, rt, t + rad);
    pb.line_to(rt, b - rad);
    pb.quad_to(rt, b, rt - rad, b);
    pb.line_to(l + rad, b);
    pb.quad_to(l, b, l, b - rad);
    pb.line_to(l, t + rad);
    pb.quad_to(l, t, l + rad, t);
    pb.close();
    pb.finish().unwrap()
}

/// The clip's four corners on the frame at time `t`, in project pixels
/// (for the handles over the preview).
pub fn outline(p: &Project, c: &Clip, t: f64) -> Option<[Point; 4]> {
    let local = (t - c.start).clamp(0.0, c.len);
    let r = match &c.source {
        Source::Media(id) => {
            let m = p.media(*id)?;
            if !m.has_video() {
                return None;
            }
            let (w, h) = fitted(m, p, c.fill);
            Rect::from_xywh(-w / 2.0, -h / 2.0, w, h)?
        }
        Source::Solid(_) => Rect::from_xywh(-(p.width as f32) / 2.0, -(p.height as f32) / 2.0, p.width as f32, p.height as f32)?,
        Source::Text(st) => {
            let (_, r) = text::layout(st)?;
            r
        }
    };
    let tr = &c.transform;
    let fx = c.motion_fx(local, p.width as f32, p.height as f32);
    let s = tr.scale.at(local) * fx.scale;
    let tf = Transform::from_translate(p.width as f32 / 2.0 + tr.x.at(local) + fx.dx, p.height as f32 / 2.0 + tr.y.at(local) + fx.dy).pre_rotate(tr.rotation.at(local)).pre_scale(s, s);
    let mut pts = [Point::from_xy(r.left(), r.top()), Point::from_xy(r.right(), r.top()), Point::from_xy(r.right(), r.bottom()), Point::from_xy(r.left(), r.bottom())];
    tf.map_points(&mut pts);
    Some(pts)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn px(p: &Pixmap, x: u32, y: u32) -> [u8; 4] {
        let c = p.pixel(x, y).unwrap();
        [c.red(), c.green(), c.blue(), c.alpha()]
    }

    fn solid_project(colors: &[[u8; 4]]) -> (Project, Vec<Id>) {
        let mut p = Project::new();
        p.width = 160;
        p.height = 90;
        let ti = p.tracks.iter().rposition(|t| t.kind == TrackKind::Video).unwrap();
        let mut ids = Vec::new();
        for (i, c) in colors.iter().enumerate() {
            let id = p.alloc();
            p.tracks[ti].clips.push(Clip::new(id, "색".into(), Source::Solid(*c), i as f64 * 2.0, 2.0));
            ids.push(id);
        }
        (p, ids)
    }

    #[test]
    fn a_click_finds_the_clip_on_top() {
        let (mut p, ids) = solid_project(&[[255, 0, 0, 255]]);
        // A small one on the track above, in the top-left corner.
        let small = p.place_generated(Source::Solid([0, 0, 255, 255]), "작은 색", 0.0, 2.0);
        let c = p.clip_mut(small).unwrap();
        c.transform.scale.value = 0.25;
        c.transform.x.value = -60.0;
        c.transform.y.value = -30.0;
        assert_eq!(clip_at(&p, 1.0, 20.0, 15.0), Some(small));
        assert_eq!(clip_at(&p, 1.0, 120.0, 60.0), Some(ids[0]));
        // Nothing there after the clips end.
        assert_eq!(clip_at(&p, 3.0, 120.0, 60.0), None);
    }

    #[test]
    fn dissolve_mixes_halfway_at_the_cut() {
        let (mut p, ids) = solid_project(&[[255, 0, 0, 255], [0, 0, 255, 255]]);
        p.clip_mut(ids[1]).unwrap().transition = Some(Transition { kind: TransitionKind::Dissolve, dur: 1.0 });
        let mut dec = Decoders::default();
        let f = render(&p, &mut dec, 2.0, 160, 90);
        let c = px(&f, 80, 45);
        assert!((120..=135).contains(&c[0]) && (120..=135).contains(&c[2]), "{c:?}");
        assert_eq!(px(&render(&p, &mut dec, 1.0, 160, 90), 80, 45), [255, 0, 0, 255]);
        assert_eq!(px(&render(&p, &mut dec, 3.0, 160, 90), 80, 45), [0, 0, 255, 255]);
    }

    #[test]
    fn wipe_shows_both_sides() {
        let (mut p, ids) = solid_project(&[[255, 0, 0, 255], [0, 0, 255, 255]]);
        p.clip_mut(ids[1]).unwrap().transition = Some(Transition { kind: TransitionKind::WipeRight, dur: 1.0 });
        let f = render(&p, &mut Decoders::default(), 2.0, 160, 90);
        assert_eq!(px(&f, 10, 45), [0, 0, 255, 255]);
        assert_eq!(px(&f, 150, 45), [255, 0, 0, 255]);
    }

    #[test]
    fn keyframed_position_moves_the_clip() {
        let (mut p, ids) = solid_project(&[[255, 255, 255, 255]]);
        let c = p.clip_mut(ids[0]).unwrap();
        c.transform.scale.value = 0.25;
        c.transform.x.toggle_key(0.0);
        c.transform.x.set(0.0, -60.0);
        c.transform.x.toggle_key(2.0);
        c.transform.x.set(2.0, 60.0);
        let mut dec = Decoders::default();
        let at0 = render(&p, &mut dec, 0.0, 160, 90);
        assert_eq!(px(&at0, 20, 45)[0], 255);
        assert_eq!(px(&at0, 140, 45)[0], 0);
        let near_end = render(&p, &mut dec, 1.99, 160, 90);
        assert_eq!(px(&near_end, 20, 45)[0], 0);
        assert_eq!(px(&near_end, 140, 45)[0], 255);
    }
}

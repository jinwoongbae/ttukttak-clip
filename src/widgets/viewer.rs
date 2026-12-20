//! The preview: the frame at the playhead, with the selected clip's outline
//! to drag (move) and its corners to pull (resize).

use eframe::egui::{self, Color32, Pos2, Rect, Sense, Shape, Stroke, TextureHandle, pos2, vec2};

use crate::entities::project::anim::KEY_TOL;
use crate::entities::project::model::{Id, Project, TrackKind};
use crate::entities::render::compose;
use crate::features::grid_snap::model::{Grid, snap_1d};
use crate::features::grid_snap::ui as grid_ui;
use crate::shared::ui::theme;

#[derive(Clone, Copy)]
enum Grab {
    /// Clip position when grabbed, and its box then (project pixels:
    /// left, top, right, bottom), for snapping.
    Move(f32, f32, [f32; 4]),
    /// Clip scale and pointer distance from its centre when grabbed.
    Scale(f32, f32),
}

#[derive(Default)]
pub struct Viewer {
    tex: Option<TextureHandle>,
    grab: Option<(Id, Grab, Pos2)>,
}

pub struct Out {
    /// The picture size to ask the renderer for.
    pub want: (u32, u32),
    pub busy: bool,
    /// A click in the picture: the clip there to choose, or None (an empty
    /// spot) to let go of the choice.
    pub pick: Option<Option<Id>>,
}

/// A picture ready to show: premultiplied RGBA.
pub struct Picture<'a> {
    pub w: u32,
    pub h: u32,
    pub rgba: &'a [u8],
}

impl Viewer {
    pub fn set_picture(&mut self, ctx: &egui::Context, pic: Picture) {
        let img = egui::ColorImage::from_rgba_premultiplied([pic.w as usize, pic.h as usize], pic.rgba);
        match &mut self.tex {
            Some(t) => t.set(img, egui::TextureOptions::LINEAR),
            None => self.tex = Some(ctx.load_texture("preview", img, egui::TextureOptions::LINEAR)),
        }
    }

    /// `quality`: 1 full, 0.5 half the pixels across.
    pub fn show(&mut self, ui: &mut egui::Ui, p: &mut Project, playhead: f64, selected: &[Id], quality: f32, grid: &Grid) -> Out {
        let avail = ui.available_rect_before_wrap();
        ui.allocate_rect(avail, Sense::hover());
        ui.painter().rect_filled(avail, 0.0, theme::DESK.gamma_multiply(0.55));
        let aspect = p.width as f32 / p.height.max(1) as f32;
        let inner = avail.shrink(10.0);
        let size = if inner.width() / inner.height().max(1.0) > aspect { vec2(inner.height() * aspect, inner.height()) } else { vec2(inner.width(), inner.width() / aspect) };
        let rect = Rect::from_center_size(inner.center(), size);
        let ppp = ui.ctx().pixels_per_point();
        let scale_px = (rect.width() * ppp * quality).min(p.width as f32);
        let w = (scale_px.round() as u32).max(2) & !1;
        let h = ((w as f32 / aspect).round() as u32).max(2) & !1;

        ui.painter().rect_filled(rect, 0.0, Color32::BLACK);
        if let Some(t) = &self.tex {
            ui.painter().image(t.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
        let mut out = Out { want: (w, h), busy: false, pick: None };
        let frame = (p.width as f32, p.height as f32);
        grid_ui::paint(&ui.painter_at(rect), rect, grid, &[], frame);

        // The selected clip's outline and handles.
        let k = rect.width() / p.width.max(1) as f32;
        // A click chooses what is under it (an empty spot lets go).
        let resp = ui.interact(avail, ui.scope_id().with("viewer"), Sense::click_and_drag());
        if resp.clicked()
            && let Some(pos) = resp.interact_pointer_pos()
        {
            let at = (pos - rect.min) / k;
            let hit = rect.contains(pos).then(|| compose::clip_at(p, playhead, at.x, at.y)).flatten();
            out.pick = Some(hit);
        }
        let to_screen = |x: f32, y: f32| rect.min + vec2(x * k, y * k);
        let Some(&id) = selected.first() else { return out };
        let Some((ti, _)) = p.find(id) else { return out };
        let c = p.clip(id).unwrap();
        if p.tracks[ti].kind != TrackKind::Video || playhead < c.start || playhead >= c.end() || p.tracks[ti].locked {
            return out;
        }
        let Some(pts) = compose::outline(p, c, playhead) else { return out };
        let quad: Vec<Pos2> = pts.iter().map(|q| to_screen(q.x, q.y)).collect();
        let painter = ui.painter_at(avail);
        painter.add(Shape::closed_line(quad.clone(), Stroke::new(1.5, theme::ACCENT)));
        for q in &quad {
            painter.rect_filled(Rect::from_center_size(*q, vec2(9.0, 9.0)), 2.0, Color32::WHITE);
            painter.rect_stroke(Rect::from_center_size(*q, vec2(9.0, 9.0)), 2.0, Stroke::new(1.0, theme::ACCENT), egui::StrokeKind::Inside);
        }
        let centre = quad.iter().fold(Pos2::ZERO, |a, q| a + q.to_vec2()) / 4.0;

        let local = playhead - c.start;
        // A clip with movements is changed at a movement's start or end (its
        // look there); in between it shows the motion and is not dragged.
        let times = c.key_times();
        let free = times.is_empty() || times.iter().any(|t| (t - local).abs() < KEY_TOL);
        if resp.drag_started()
            && free
            && let Some(press) = ui.input(|i| i.pointer.press_origin())
        {
            let near_corner = quad.iter().any(|q| q.distance(press) < 10.0);
            if near_corner {
                self.grab = Some((id, Grab::Scale(c.transform.scale.at(local), press.distance(centre).max(1.0)), press));
            } else if inside(&quad, press) {
                let (l, t, r, b) = pts.iter().fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |a, q| (a.0.min(q.x), a.1.min(q.y), a.2.max(q.x), a.3.max(q.y)));
                self.grab = Some((id, Grab::Move(c.transform.x.at(local), c.transform.y.at(local), [l, t, r, b]), press));
            }
        }
        if let Some(pos) = resp.hover_pos()
            && self.grab.is_none()
        {
            if !free && (inside(&quad, pos) || quad.iter().any(|q| q.distance(pos) < 10.0)) {
                ui.ctx().set_cursor_icon(egui::CursorIcon::NotAllowed);
            } else if quad.iter().any(|q| q.distance(pos) < 10.0) {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeNwSe);
            } else if inside(&quad, pos) {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Move);
            }
        }
        if let (Some((gid, grab, press)), Some(pos)) = (self.grab, resp.interact_pointer_pos())
            && gid == id
            && resp.dragged()
        {
            out.busy = true;
            let c = p.clip_mut(id).unwrap();
            match grab {
                Grab::Move(x0, y0, bx) => {
                    let mut d = (pos - press) / k;
                    // Shift keeps to one direction.
                    if ui.input(|i| i.modifiers.shift) {
                        if d.x.abs() > d.y.abs() { d.y = 0.0 } else { d.x = 0.0 }
                    }
                    // The grid pulls the box's edges and centre onto its lines (Alt: not now).
                    if grid.snap && !ui.input(|i| i.modifiers.alt) {
                        let reach = 8.0 / k;
                        let mut guides = Vec::new();
                        if let Some((dx, l)) = snap_1d(bx[0] + d.x, bx[2] + d.x, &grid.lines(frame.0), reach) {
                            d.x += dx;
                            guides.push((true, l));
                        }
                        if let Some((dy, l)) = snap_1d(bx[1] + d.y, bx[3] + d.y, &grid.lines(frame.1), reach) {
                            d.y += dy;
                            guides.push((false, l));
                        }
                        let no_grid = Grid { show: false, ..*grid };
                        grid_ui::paint(&ui.painter_at(rect), rect, &no_grid, &guides, frame);
                    }
                    c.transform.x.set(local, (x0 + d.x).round());
                    c.transform.y.set(local, (y0 + d.y).round());
                }
                Grab::Scale(s0, d0) => {
                    let s = (s0 * pos.distance(centre) / d0).clamp(0.02, 20.0);
                    c.transform.scale.set(local, (s * 1000.0).round() / 1000.0);
                }
            }
        }
        if resp.drag_stopped() {
            self.grab = None;
        }
        out
    }
}

/// Whether `p` is inside the convex quad.
fn inside(quad: &[Pos2], p: Pos2) -> bool {
    let mut sign = 0.0f32;
    for i in 0..quad.len() {
        let (a, b) = (quad[i], quad[(i + 1) % quad.len()]);
        let cross = (b - a).x * (p - a).y - (b - a).y * (p - a).x;
        if cross != 0.0 {
            if sign != 0.0 && cross.signum() != sign {
                return false;
            }
            sign = cross.signum();
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inside_a_square() {
        let q = [pos2(0.0, 0.0), pos2(10.0, 0.0), pos2(10.0, 10.0), pos2(0.0, 10.0)];
        assert!(inside(&q, pos2(5.0, 5.0)));
        assert!(!inside(&q, pos2(15.0, 5.0)));
    }
}

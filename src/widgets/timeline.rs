//! The timeline: a ruler, track headers, clips to move and trim, the playhead.

use std::collections::HashMap;

use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, pos2, vec2};

use crate::entities::media::api::audio::{AudioData, PEAK_STEP, RATE};
use crate::entities::media::library::Library;
use crate::entities::project::model::*;
use crate::entities::render::window;
use crate::shared::ui::strip::{MediaDrag, Strip};
use crate::shared::ui::icons::{self, Icon};
use crate::shared::ui::theme;

const HEADER_W: f32 = 140.0;
const RULER_H: f32 = 26.0;
const VIDEO_H: f32 = 60.0;
const AUDIO_H: f32 = 46.0;
/// Pointer distance (points) within which edges catch.
const SNAP_PX: f32 = 9.0;
const EDGE_PX: f32 = 7.0;

#[derive(Clone)]
enum Drag {
    /// Moving clips; `grab` is the pointer's time minus the main clip's start.
    Move { main: Id, grab: f64, track: usize, start: f64 },
    Trim { id: Id, left: bool },
    Fade { id: Id, out: bool },
    Scrub,
    /// Dragging out a new movement on a clip, from `from` (seconds into it).
    NewMove { id: Id, from: f64, to: f64 },
    /// Dragging the end of a movement (its keys at `t`, seconds into the clip).
    MoveKey { id: Id, t: f64 },
}

pub struct Timeline {
    /// Points per second.
    pub pps: f32,
    /// Seconds at the left edge.
    pub scroll: f64,
    vscroll: f32,
    pub snap: bool,
    drag: Option<Drag>,
    /// Where the menu was opened: on a clip, or on a track at a time.
    menu: Option<(Option<Id>, usize, f64)>,
    /// Tracks area and each track's row, as last drawn (for files dropped from outside).
    rows: Vec<(usize, Rect)>,
    area: Rect,
    /// Keep the playhead in view while playing.
    pub follow: bool,
    /// Fit the whole timeline in view on the next draw (a project opened).
    pub fit_later: bool,
    /// Tracks ticked in their headers (by track id), for removing together.
    pub checked: Vec<Id>,
    /// The clip waiting for a movement's stretch to be dragged out on it.
    pub making: Option<Id>,
}

#[derive(Default)]
pub struct Out {
    /// The playhead was moved by hand.
    pub seeked: bool,
    /// A file from the library was dropped at a time, on a track.
    pub drop_media: Option<(Id, f64, Option<usize>)>,
    /// The mouse is moving or trimming something.
    pub busy: bool,
    pub status: Option<String>,
    /// A movement dragged out on a clip: (clip, from, to) seconds into it.
    pub new_move: Option<(Id, f64, f64)>,
}

impl Default for Timeline {
    fn default() -> Self {
        Timeline { pps: 60.0, scroll: 0.0, vscroll: 0.0, snap: true, drag: None, menu: None, rows: Vec::new(), area: Rect::NOTHING, follow: true, fit_later: false, checked: Vec::new(), making: None }
    }
}

fn track_h(t: &Track) -> f32 {
    if t.kind == TrackKind::Video { VIDEO_H } else { AUDIO_H }
}

fn clip_color(c: &Clip, kind: TrackKind) -> Color32 {
    match (&c.source, kind) {
        (Source::Text(_), _) => Color32::from_rgb(124, 82, 168),
        (Source::Solid(_), _) => Color32::from_rgb(150, 112, 52),
        (_, TrackKind::Audio) => Color32::from_rgb(40, 120, 92),
        _ => Color32::from_rgb(52, 92, 150),
    }
}

impl Timeline {
    fn x(&self, t: f64) -> f32 {
        self.area.left() + ((t - self.scroll) * self.pps as f64) as f32
    }

    fn t(&self, x: f32) -> f64 {
        self.scroll + ((x - self.area.left()) / self.pps) as f64
    }

    /// The time and track under a point, for files dropped from outside.
    pub fn place_at(&self, pos: Pos2) -> Option<(f64, Option<usize>)> {
        if !self.area.contains(pos) {
            return None;
        }
        let track = self.rows.iter().find(|(_, r)| r.y_range().contains(pos.y)).map(|(i, _)| *i);
        Some((self.t(pos.x).max(0.0), track))
    }

    pub fn zoom_by(&mut self, f: f32, around: f64) {
        let before = self.x(around);
        self.pps = (self.pps * f).clamp(2.0, 1200.0);
        self.scroll = (around - ((before - self.area.left()) / self.pps) as f64).max(0.0);
    }

    /// Fits the whole timeline in view.
    pub fn fit(&mut self, dur: f64) {
        if self.area.width() > 50.0 && dur > 0.0 {
            self.pps = ((self.area.width() - 40.0) / dur as f32).clamp(2.0, 1200.0);
            self.scroll = 0.0;
        }
    }

    /// Snaps `t` to the nearest edge or the playhead within reach.
    fn snap_t(&self, t: f64, edges: &[f64], playhead: f64) -> (f64, bool) {
        if !self.snap {
            return (t, false);
        }
        let reach = (SNAP_PX / self.pps) as f64;
        edges.iter().chain(std::iter::once(&playhead)).map(|&e| (e, (e - t).abs())).filter(|(_, d)| *d < reach).min_by(|a, b| a.1.total_cmp(&b.1)).map_or((t, false), |(e, _)| (e, true))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn show(&mut self, ui: &mut egui::Ui, p: &mut Project, playhead: &mut f64, selected: &mut Vec<Id>, strips: &HashMap<Id, Strip>, lib: &Library, playing: bool) -> Out {
        let mut out = Out::default();
        let full = ui.available_rect_before_wrap();
        ui.allocate_rect(full, Sense::hover());
        let painter = ui.painter_at(full);
        painter.rect_filled(full, 0.0, theme::PANEL_DARK);
        self.area = Rect::from_min_max(pos2(full.left() + HEADER_W, full.top() + RULER_H), full.max);
        let ruler = Rect::from_min_max(pos2(self.area.left(), full.top()), pos2(full.right(), full.top() + RULER_H));
        if std::mem::take(&mut self.fit_later) {
            self.fit(p.duration());
        }

        // Rows, scrolled.
        let total_h: f32 = p.tracks.iter().map(track_h).sum();
        self.vscroll = self.vscroll.clamp(0.0, (total_h - self.area.height() + 20.0).max(0.0));
        self.rows.clear();
        let mut y = self.area.top() - self.vscroll;
        for (i, t) in p.tracks.iter().enumerate() {
            let h = track_h(t);
            self.rows.push((i, Rect::from_min_size(pos2(self.area.left(), y), vec2(self.area.width(), h))));
            y += h;
        }

        // Scrolling and zooming.
        let pointer = ui.input(|i| i.pointer.hover_pos());
        if let Some(pos) = pointer
            && full.contains(pos)
        {
            let (zoom, scroll, shift) = ui.input(|i| (i.zoom_delta(), i.smooth_scroll_delta, i.modifiers.alt));
            if zoom != 1.0 {
                self.zoom_by(zoom, self.t(pos.x).max(0.0));
            }
            if pos.x < self.area.left() || shift {
                self.vscroll -= scroll.y;
            } else if scroll != egui::Vec2::ZERO {
                let dx = if scroll.x != 0.0 { scroll.x } else { scroll.y };
                self.scroll = (self.scroll - (dx / self.pps) as f64).max(0.0);
                if scroll.x != 0.0 && scroll.y != 0.0 {
                    self.vscroll -= scroll.y;
                }
            }
        }
        if playing && self.follow {
            let w = (self.area.width() / self.pps) as f64;
            if *playhead > self.scroll + w * 0.92 || *playhead < self.scroll {
                self.scroll = (*playhead - w * 0.08).max(0.0);
            }
        }

        // Rows' backgrounds and the clips.
        let tracks_clip = Rect::from_min_max(pos2(full.left(), self.area.top()), full.max);
        let tp = ui.painter_at(tracks_clip);
        for (i, r) in &self.rows {
            let shade = if i % 2 == 0 { Color32::from_rgb(30, 33, 38) } else { Color32::from_rgb(27, 30, 34) };
            tp.rect_filled(*r, 0.0, shade);
            tp.line_segment([r.left_bottom(), r.right_bottom()], Stroke::new(1.0, theme::BORDER));
        }
        // The boundary between video and audio tracks.
        if let Some((_, r)) = self.rows.iter().find(|(i, _)| p.tracks[*i].kind == TrackKind::Audio) {
            tp.line_segment([pos2(full.left(), r.top()), pos2(full.right(), r.top())], Stroke::new(2.0, Color32::from_rgb(60, 66, 76)));
        }

        let resp = ui.interact(self.area, ui.scope_id().with("tracks"), Sense::click_and_drag());
        let hover_t = resp.hover_pos().map(|pos| self.t(pos.x));
        let hover_track = resp.hover_pos().and_then(|pos| self.rows.iter().find(|(_, r)| r.y_range().contains(pos.y)).map(|(i, _)| *i));

        // What the pointer is over: (clip id, track, part).
        #[derive(Clone, Copy, PartialEq)]
        enum Part {
            Body,
            Left,
            Right,
            FadeIn,
            FadeOut,
        }
        let hit = |pos: Pos2, me: &Timeline| -> Option<(Id, usize, Part)> {
            let (ti, row) = me.rows.iter().find(|(_, r)| r.y_range().contains(pos.y))?;
            let tr = &p.tracks[*ti];
            for c in &tr.clips {
                let (x0, x1) = (me.x(c.start), me.x(c.end()));
                if pos.x >= x0 - 2.0 && pos.x <= x1 + 2.0 {
                    let top = pos.y < row.top() + 12.0;
                    let edge = EDGE_PX.min((x1 - x0) / 3.0);
                    let part = if top && pos.x < x0 + 14.0 + (c.fade_in as f32 * me.pps) && pos.x > x0 + (c.fade_in as f32 * me.pps) - 6.0 {
                        Part::FadeIn
                    } else if top && pos.x > x1 - 14.0 - (c.fade_out as f32 * me.pps) && pos.x < x1 - (c.fade_out as f32 * me.pps) + 6.0 {
                        Part::FadeOut
                    } else if pos.x < x0 + edge {
                        Part::Left
                    } else if pos.x > x1 - edge {
                        Part::Right
                    } else {
                        Part::Body
                    };
                    return Some((c.id, *ti, part));
                }
            }
            None
        };

        // Pointer shape.
        if self.drag.is_none()
            && let Some(pos) = resp.hover_pos()
        {
            match hit(pos, self).map(|h| h.2) {
                Some(Part::Left | Part::Right) => ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal),
                Some(Part::FadeIn | Part::FadeOut) => ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand),
                _ => {}
            }
        }

        // The ends of the chosen clip's movements, as drawn: (clip, key time, x, row bottom).
        let move_ends: Vec<(Id, f64, f32, f32)> = match selected.as_slice() {
            [id] => p.find(*id).and_then(|(ti, _)| self.rows.iter().find(|(t, _)| *t == ti).map(|(_, r)| (*r, p.clip(*id).unwrap()))).map_or(Vec::new(), |(row, c)| {
                c.moves().iter().flat_map(|m| [m.start, m.end]).map(|t| (c.id, t, self.x(c.start + t), row.bottom())).collect()
            }),
            _ => Vec::new(),
        };
        let end_at = |pos: Pos2| move_ends.iter().find(|(_, _, x, y)| (pos.x - x).abs() < 6.0 && pos.y > y - 16.0 && pos.y < *y).copied();

        // Pressing: select and start a drag.
        if resp.drag_started_by(egui::PointerButton::Primary)
            && let Some(pos) = resp.interact_pointer_pos()
        {
            let press = ui.input(|i| i.pointer.press_origin()).unwrap_or(pos);
            let on = hit(press, self);
            if let Some(mid) = self.making {
                // Dragging out a movement on the clip waiting for one.
                match on {
                    Some((id, _, _)) if id == mid => {
                        let c = p.clip(id).unwrap();
                        let from = p.snap_frame(self.t(press.x) - c.start).clamp(0.0, c.len);
                        self.drag = Some(Drag::NewMove { id, from, to: from });
                    }
                    _ => self.making = None,
                }
            } else if let Some((id, t, _, _)) = end_at(press) {
                self.drag = Some(Drag::MoveKey { id, t });
            }
        }
        if resp.drag_started_by(egui::PointerButton::Primary)
            && self.drag.is_none()
            && let Some(pos) = resp.interact_pointer_pos()
        {
            let press = ui.input(|i| i.pointer.press_origin()).unwrap_or(pos);
            match hit(press, self) {
                Some((id, ti, part)) if !p.tracks[ti].locked => {
                    if !selected.contains(&id) {
                        if !ui.input(|i| i.modifiers.command || i.modifiers.shift) {
                            selected.clear();
                        }
                        selected.push(id);
                    }
                    let c = p.clip(id).unwrap();
                    self.drag = Some(match part {
                        Part::Body => Drag::Move { main: id, grab: self.t(press.x) - c.start, track: ti, start: c.start },
                        Part::Left => Drag::Trim { id, left: true },
                        Part::Right => Drag::Trim { id, left: false },
                        Part::FadeIn => Drag::Fade { id, out: false },
                        Part::FadeOut => Drag::Fade { id, out: true },
                    });
                }
                Some(_) => {}
                None => self.drag = Some(Drag::Scrub),
            }
        }
        if resp.clicked()
            && let Some(pos) = resp.interact_pointer_pos()
        {
            match hit(pos, self) {
                Some((id, _, _)) => {
                    if ui.input(|i| i.modifiers.command || i.modifiers.shift) {
                        if let Some(k) = selected.iter().position(|s| *s == id) {
                            selected.remove(k);
                        } else {
                            selected.push(id);
                        }
                    } else {
                        selected.clear();
                        selected.push(id);
                    }
                }
                None => {
                    selected.clear();
                    *playhead = p.snap_frame(self.t(pos.x).max(0.0));
                    out.seeked = true;
                }
            }
        }
        if resp.secondary_clicked()
            && let Some(pos) = resp.interact_pointer_pos()
        {
            let ti = self.rows.iter().find(|(_, r)| r.y_range().contains(pos.y)).map(|(i, _)| *i);
            if let Some(ti) = ti {
                let on = hit(pos, self).map(|h| h.0);
                if let Some(id) = on
                    && !selected.contains(&id)
                {
                    selected.clear();
                    selected.push(id);
                }
                self.menu = Some((on, ti, self.t(pos.x).max(0.0)));
            }
        }

        // Dragging.
        let mut edges_cache: Option<Vec<f64>> = None;
        if let (Some(drag), Some(pos)) = (self.drag.clone(), resp.interact_pointer_pos().or(pointer)) {
            out.busy = true;
            let tp_ = self.t(pos.x);
            match drag {
                Drag::Scrub => {
                    *playhead = p.snap_frame(tp_.max(0.0));
                    out.seeked = true;
                }
                Drag::NewMove { id, from, .. } => {
                    if let Some(c) = p.clip(id) {
                        let to = p.snap_frame(tp_ - c.start).clamp(0.0, c.len);
                        self.drag = Some(Drag::NewMove { id, from, to });
                        out.status = Some(format!("움직임 구간 {} 동안", crate::shared::lib::timecode::secs((to - from).abs())));
                    }
                }
                Drag::MoveKey { id, t } => {
                    let fps = p.fps;
                    if let Some(c) = p.clip_mut(id) {
                        let want = ((tp_ - c.start) * fps).round() / fps;
                        let now = c.move_key(t, want);
                        self.drag = Some(Drag::MoveKey { id, t: now });
                        out.status = Some(format!("움직임 시간 {}", crate::shared::lib::timecode::timecode(c.start + now, fps)));
                    }
                }
                Drag::Move { main, grab, .. } => {
                    let c = p.clip(main).unwrap().clone();
                    let edges = edges_cache.get_or_insert_with(|| p.edges(selected));
                    let mut start = (tp_ - grab).max(0.0);
                    let (s1, a) = self.snap_t(start, edges, *playhead);
                    let (s2, b) = self.snap_t(start + c.len, edges, *playhead);
                    if a {
                        start = s1;
                    } else if b {
                        start = s2 - c.len;
                    }
                    let kind = p.tracks[p.find(main).unwrap().0].kind;
                    let track = hover_track.filter(|&t| p.tracks[t].kind == kind && !p.tracks[t].locked).unwrap_or(match &self.drag {
                        Some(Drag::Move { track, .. }) => *track,
                        _ => 0,
                    });
                    self.drag = Some(Drag::Move { main, grab, track, start: p.snap_frame(start.max(0.0)) });
                    out.status = Some(format!("{} 옮기는 중", crate::shared::lib::timecode::timecode(start, p.fps)));
                }
                Drag::Trim { id, left } => {
                    let edges = edges_cache.get_or_insert_with(|| p.edges(&[id]));
                    let (t, _) = self.snap_t(tp_, edges, *playhead);
                    let t = p.snap_frame(t);
                    if left {
                        p.set_start(id, t, true);
                    } else {
                        p.set_end(id, t, true);
                    }
                    if let Some(c) = p.clip(id) {
                        out.status = Some(format!("길이 {}", crate::shared::lib::timecode::timecode(c.len, p.fps)));
                    }
                }
                Drag::Fade { id, out: is_out } => {
                    if let Some(c) = p.clip_mut(id) {
                        let v = if is_out { c.end() - tp_ } else { tp_ - c.start };
                        let v = (v.max(0.0) * 20.0).round() / 20.0;
                        let v = v.min(c.len);
                        if is_out {
                            c.fade_out = v;
                        } else {
                            c.fade_in = v;
                        }
                        out.status = Some(format!("{} {}", if is_out { "페이드 아웃" } else { "페이드 인" }, crate::shared::lib::timecode::secs(v)));
                    }
                }
            }
        }
        if resp.drag_stopped() || (self.drag.is_some() && !ui.input(|i| i.pointer.any_down())) {
            let ended = self.drag.take();
            if let Some(Drag::NewMove { id, from, to }) = ended {
                self.making = None;
                out.new_move = Some((id, from, to));
            }
            if let Some(Drag::Move { main, track, start, .. }) = ended {
                let c = p.clip(main).unwrap().clone();
                let dt = start - c.start;
                let (from, _) = p.find(main).unwrap();
                if selected.len() <= 1 || !selected.contains(&main) {
                    p.move_clip(main, track, start);
                } else {
                    // Several clips: all by the same time, each on its own track
                    // (or all down/up by the same number of tracks of their kind).
                    let shift = track as isize - from as isize;
                    let mut moving: Vec<(Id, f64, usize)> = selected.iter().filter_map(|&id| p.find(id).map(|(ti, ci)| (id, p.tracks[ti].clips[ci].start, ti))).collect();
                    moving.sort_by(|a, b| if dt > 0.0 { b.1.total_cmp(&a.1) } else { a.1.total_cmp(&b.1) });
                    for (id, s, ti) in moving {
                        let to = ti as isize + shift;
                        let to = if to >= 0 && (to as usize) < p.tracks.len() && p.tracks[to as usize].kind == p.tracks[ti].kind { to as usize } else { ti };
                        p.move_clip(id, to, s + dt);
                    }
                }
            }
        }

        // Dropped from the library.
        if let Some(payload) = resp.dnd_release_payload::<MediaDrag>()
            && let Some(t) = hover_t
        {
            out.drop_media = Some((payload.0, p.snap_frame(t.max(0.0)), hover_track));
        }

        // Clips.
        let moving = match &self.drag {
            Some(Drag::Move { main, track, start, .. }) => Some((*main, *track, *start)),
            _ => None,
        };
        for (ti, row) in self.rows.clone() {
            let track = &p.tracks[ti];
            for (ci, c) in track.clips.iter().enumerate() {
                let r = Rect::from_min_max(pos2(self.x(c.start), row.top() + 2.0), pos2(self.x(c.end()), row.bottom() - 2.0));
                if r.right() < self.area.left() || r.left() > self.area.right() {
                    continue;
                }
                let ghosted = moving.is_some_and(|(m, _, _)| m == c.id || (selected.contains(&m) && selected.len() > 1 && selected.contains(&c.id)));
                self.paint_clip(&tp, p, track, ci, r, selected.contains(&c.id), ghosted, strips, lib);
            }
            if track.locked {
                tp.rect_filled(row, 0.0, Color32::from_black_alpha(70));
            }
        }
        // The clip being moved, where it would land.
        if let Some((main, track, start)) = moving
            && let Some(c) = p.clip(main)
            && let Some((_, row)) = self.rows.iter().find(|(i, _)| *i == track)
        {
            let dt = start - c.start;
            let r = Rect::from_min_max(pos2(self.x(start), row.top() + 2.0), pos2(self.x(start + c.len), row.bottom() - 2.0));
            tp.rect_filled(r, CornerRadius::same(4), clip_color(c, p.tracks[track].kind).gamma_multiply(0.8));
            tp.rect_stroke(r, CornerRadius::same(4), Stroke::new(2.0, Color32::WHITE), StrokeKind::Inside);
            tp.text(r.left_top() + vec2(6.0, 4.0), Align2::LEFT_TOP, &c.name, FontId::proportional(12.0), Color32::WHITE);
            // Others selected, moved along by the same time.
            for &id in selected.iter().filter(|&&id| id != main) {
                if let (Some(o), Some((oti, _))) = (p.clip(id), p.find(id))
                    && let Some((_, orow)) = self.rows.iter().find(|(i, _)| *i == oti)
                {
                    let r = Rect::from_min_max(pos2(self.x(o.start + dt), orow.top() + 2.0), pos2(self.x(o.end() + dt), orow.bottom() - 2.0));
                    tp.rect_stroke(r, CornerRadius::same(4), Stroke::new(2.0, Color32::WHITE), StrokeKind::Inside);
                }
            }
        }
        // A file being dragged in: where it would go.
        if let Some(payload) = resp.dnd_hover_payload::<MediaDrag>()
            && let (Some(t), Some(m)) = (hover_t, p.media(payload.0))
        {
            let len = if m.kind == MediaKind::Image { 5.0 } else { m.duration };
            let row = hover_track.and_then(|ti| self.rows.iter().find(|(i, _)| *i == ti)).map(|(_, r)| *r).unwrap_or(self.area);
            let r = Rect::from_min_max(pos2(self.x(t.max(0.0)), row.top() + 2.0), pos2(self.x(t.max(0.0) + len), row.bottom() - 2.0));
            tp.rect_filled(r, CornerRadius::same(4), theme::ACCENT.gamma_multiply(0.35));
            tp.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.5, theme::ACCENT), StrokeKind::Inside);
        }

        self.paint_headers(ui, p, full);
        self.paint_ruler(ui, &painter, ruler, p, playhead, &mut out);

        // The playhead.
        let px = self.x(*playhead);
        if px >= self.area.left() && px <= full.right() {
            painter.line_segment([pos2(px, ruler.top()), pos2(px, full.bottom())], Stroke::new(1.5, theme::ACCENT));
            let head = vec![pos2(px - 6.0, ruler.top()), pos2(px + 6.0, ruler.top()), pos2(px + 6.0, ruler.top() + 8.0), pos2(px, ruler.top() + 14.0), pos2(px - 6.0, ruler.top() + 8.0)];
            painter.add(Shape::convex_polygon(head, theme::ACCENT, Stroke::NONE));
        }

        self.context_menu(&resp, p, playhead, selected);
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_clip(&self, tp: &egui::Painter, p: &Project, track: &Track, ci: usize, r: Rect, sel: bool, ghosted: bool, strips: &HashMap<Id, Strip>, lib: &Library) {
        let c = &track.clips[ci];
        let base = clip_color(c, track.kind);
        let rad = CornerRadius::same(4);
        let alpha = if ghosted { 0.35 } else { 1.0 };
        tp.rect_filled(r, rad, base.gamma_multiply(0.55 * alpha));
        let cp = tp.with_clip_rect(r.intersect(tp.clip_rect()).shrink(1.0));
        let media = p.clip_media(c);

        // Small pictures along a video clip.
        if track.kind == TrackKind::Video
            && let Some(m) = media
            && let Some(s) = strips.get(&m.id)
        {
            let ph = if m.has_audio && !c.audio_detached { r.height() * 0.62 } else { r.height() - 2.0 };
            let cell = (ph * s.aspect()).max(8.0);
            let mut x = r.left();
            while x < r.right() {
                if x + cell >= cp.clip_rect().left() && x <= cp.clip_rect().right() {
                    let src = c.source_time(self.t(x + cell / 2.0));
                    let i = if m.kind == MediaKind::Image { 0 } else { ((src / m.duration.max(0.01)) * s.n as f64).floor().max(0.0) as usize };
                    let cr = Rect::from_min_size(pos2(x, r.top() + 1.0), vec2(cell, ph));
                    cp.image(s.tex.id(), cr, s.uv(i), Color32::WHITE.gamma_multiply(alpha));
                }
                x += cell;
            }
        }
        // Sound.
        let wave_top = if track.kind == TrackKind::Audio { r.top() + 14.0 } else { r.top() + r.height() * 0.64 };
        if let Some(m) = media
            && m.has_audio
            && (track.kind == TrackKind::Audio || !c.audio_detached)
            && let Some(a) = lib.sound(m.id)
        {
            let wr = Rect::from_min_max(pos2(r.left(), wave_top), pos2(r.right(), r.bottom() - 1.0));
            if track.kind == TrackKind::Video {
                cp.rect_filled(wr, 0.0, Color32::from_rgb(28, 70, 56).gamma_multiply(alpha));
            }
            self.paint_wave(&cp, c, &a, wr, track.volume, Color32::from_rgb(120, 220, 170).gamma_multiply(alpha));
        }
        // Text clips show their words.
        if let Some(st) = c.text() {
            let first = st.text.lines().next().unwrap_or("");
            cp.text(pos2(r.left() + 6.0, r.center().y + 6.0), Align2::LEFT_CENTER, first, FontId::proportional(13.0), Color32::WHITE.gamma_multiply(alpha));
        }
        if let Source::Solid(col) = c.source {
            cp.rect_filled(Rect::from_min_size(pos2(r.left() + 6.0, r.center().y), vec2(18.0, 12.0)), 2.0, Color32::from_rgb(col[0], col[1], col[2]));
        }

        // Fades: darkened ramps with a handle.
        let fade = |cp: &egui::Painter, x0: f32, x1: f32, rising: bool| {
            let pts = if rising { vec![pos2(x0, r.top()), pos2(x1, r.top()), pos2(x0, r.bottom())] } else { vec![pos2(x0, r.top()), pos2(x1, r.top()), pos2(x1, r.bottom())] };
            cp.add(Shape::convex_polygon(pts, Color32::from_black_alpha(110), Stroke::NONE));
            let (a, b) = if rising { (pos2(x0, r.bottom()), pos2(x1, r.top())) } else { (pos2(x0, r.top()), pos2(x1, r.bottom())) };
            cp.line_segment([a, b], Stroke::new(1.0, Color32::from_white_alpha(140)));
        };
        if c.fade_in > 0.0 {
            fade(&cp, r.left(), r.left() + c.fade_in as f32 * self.pps, true);
        }
        if c.fade_out > 0.0 {
            fade(&cp, r.right() - c.fade_out as f32 * self.pps, r.right(), false);
        }
        if sel && !ghosted {
            for x in [r.left() + c.fade_in as f32 * self.pps, r.right() - c.fade_out as f32 * self.pps] {
                cp.circle_filled(pos2(x.clamp(r.left() + 5.0, r.right() - 5.0), r.top() + 5.0), 4.0, Color32::WHITE);
            }
        }

        // Name and speed.
        let mut label = c.name.clone();
        if c.speed != 1.0 {
            label = format!("{label}  ×{}", (c.speed * 100.0).round() / 100.0);
        }
        if c.audio_detached {
            label.push_str("  (소리 분리됨)");
        }
        let galley = cp.layout_no_wrap(label, FontId::proportional(11.5), Color32::WHITE);
        let lr = Rect::from_min_size(pos2(r.left() + 3.0, r.top() + 2.0), galley.size() + vec2(8.0, 2.0));
        cp.rect_filled(lr, 3.0, Color32::from_black_alpha(130));
        cp.galley(lr.min + vec2(4.0, 1.0), galley, Color32::WHITE);

        // Movements of the selected clip: a bar for each, ends to drag.
        if sel {
            let gold = Color32::from_rgb(255, 210, 90);
            let y = r.bottom() - 7.0;
            for m in c.moves() {
                let (x0, x1) = (self.x(c.start + m.start), self.x(c.start + m.end));
                cp.rect_filled(Rect::from_min_max(pos2(x0, y - 3.0), pos2(x1, y + 3.0)), 2.0, gold.gamma_multiply(0.75));
                for x in [x0, x1] {
                    cp.rect_filled(Rect::from_center_size(pos2(x, y), vec2(5.0, 12.0)), 1.5, gold);
                    cp.rect_stroke(Rect::from_center_size(pos2(x, y), vec2(5.0, 12.0)), 1.5, Stroke::new(1.0, Color32::BLACK), StrokeKind::Outside);
                }
            }
            // Other keys (from steps or older projects) as small marks.
            let ends: Vec<f64> = c.moves().iter().flat_map(|m| [m.start, m.end]).collect();
            for kt in c.key_times().into_iter().filter(|t| !ends.iter().any(|e| (e - t).abs() < 1e-3)) {
                let x = self.x(c.start + kt);
                cp.add(Shape::convex_polygon(vec![pos2(x, y - 4.0), pos2(x + 4.0, y), pos2(x, y + 4.0), pos2(x - 4.0, y)], gold, Stroke::new(1.0, Color32::BLACK)));
            }
        }
        // A movement being dragged out, and the clip waiting for one.
        if let Some(Drag::NewMove { id, from, to }) = self.drag
            && id == c.id
        {
            let (x0, x1) = (self.x(c.start + from.min(to)), self.x(c.start + from.max(to)));
            cp.rect_filled(Rect::from_min_max(pos2(x0, r.top()), pos2(x1, r.bottom())), 0.0, Color32::from_rgba_unmultiplied(255, 210, 90, 70));
            cp.rect_stroke(Rect::from_min_max(pos2(x0, r.top()), pos2(x1, r.bottom())), 0.0, Stroke::new(1.5, Color32::from_rgb(255, 210, 90)), StrokeKind::Inside);
        } else if self.making == Some(c.id) {
            cp.rect_stroke(r, rad, Stroke::new(2.0, Color32::from_rgb(255, 210, 90)), StrokeKind::Outside);
            cp.text(r.center(), Align2::CENTER_CENTER, "여기서 끌어 움직임 구간 정하기", FontId::proportional(12.0), Color32::WHITE);
        }

        // The transition into this clip.
        if let Some((a, b, _)) = window(track, ci) {
            let mid = if track.kind == TrackKind::Video { r.top() + r.height() * 0.36 } else { r.center().y };
            let tr = Rect::from_min_max(pos2(self.x(a), mid - 9.0), pos2(self.x(b), mid + 9.0));
            tp.rect_filled(tr, 3.0, Color32::from_black_alpha(170));
            tp.rect_stroke(tr, 3.0, Stroke::new(1.0, Color32::WHITE), StrokeKind::Inside);
            let name = c.transition.map(|t| t.kind.label()).unwrap_or("");
            tp.with_clip_rect(tr).text(tr.center(), Align2::CENTER_CENTER, name, FontId::proportional(10.5), Color32::WHITE);
        }

        let stroke = if sel { Stroke::new(2.0, theme::ACCENT) } else { Stroke::new(1.0, base.gamma_multiply(1.3)) };
        tp.rect_stroke(r, rad, stroke, StrokeKind::Inside);
    }

    fn paint_wave(&self, cp: &egui::Painter, c: &Clip, a: &AudioData, r: Rect, gain: f32, col: Color32) {
        let mid = r.center().y;
        let half = r.height() / 2.0 - 1.0;
        let x0 = r.left().max(cp.clip_rect().left()).floor();
        let x1 = r.right().min(cp.clip_rect().right());
        let step = 2.0;
        let vol = c.volume.value.max(0.0) * gain;
        let mut x = x0;
        while x < x1 {
            let s0 = c.source_time(self.t(x));
            let s1 = c.source_time(self.t(x + step));
            let i0 = ((s0 * RATE as f64) as usize) / PEAK_STEP;
            let i1 = (((s1 * RATE as f64) as usize) / PEAK_STEP).max(i0 + 1).min(a.peaks.len());
            if i0 < a.peaks.len() && s0 >= 0.0 {
                let v = a.peaks[i0..i1].iter().copied().max().unwrap_or(0) as f32 / 255.0;
                let h = (v * vol.sqrt()).min(1.0) * half;
                cp.line_segment([pos2(x, mid - h), pos2(x, mid + h)], Stroke::new(step - 0.5, col));
            }
            x += step;
        }
    }

    fn paint_headers(&mut self, ui: &mut egui::Ui, p: &mut Project, full: Rect) {
        let hp = ui.painter_at(Rect::from_min_max(pos2(full.left(), self.area.top()), pos2(self.area.left(), full.bottom())));
        hp.rect_filled(hp.clip_rect(), 0.0, theme::PANEL);
        let mut remove = None;
        let mut add = None;
        for (ti, row) in self.rows.clone() {
            let hr = Rect::from_min_max(pos2(full.left(), row.top()), pos2(self.area.left() - 1.0, row.bottom()));
            if hr.bottom() < self.area.top() || hr.top() > full.bottom() {
                continue;
            }
            hp.line_segment([hr.left_bottom(), hr.right_bottom()], Stroke::new(1.0, theme::BORDER));
            // The name: right-click for the track's menu.
            let kinds = p.tracks.iter().filter(|t| t.kind == p.tracks[ti].kind).count();
            let t = &mut p.tracks[ti];
            if hr.top() >= self.area.top() - 1.0 {
                let hresp = ui.interact(hr, ui.scope_id().with(("head", t.id)), Sense::click());
                if hresp.hovered() {
                    hp.rect_filled(hr.shrink(1.0), 0.0, theme::HOVER.gamma_multiply(0.5));
                }
                let hresp = hresp.on_hover_text("오른쪽 클릭: 트랙 지우기·추가");
                hresp.context_menu(|ui| {
                    ui.set_min_width(200.0);
                    let label = format!("{} 트랙 지우기{}", t.name, if t.clips.is_empty() { "" } else { " (클립도 함께)" });
                    if ui.add_enabled(kinds > 1, egui::Button::new(label)).on_disabled_hover_text("같은 종류의 트랙이 하나뿐이라 지울 수 없습니다").clicked() {
                        remove = Some(ti);
                        ui.close();
                    }
                    ui.separator();
                    if ui.button("비디오 트랙 추가").clicked() {
                        add = Some(TrackKind::Video);
                        ui.close();
                    }
                    if ui.button("오디오 트랙 추가").clicked() {
                        add = Some(TrackKind::Audio);
                        ui.close();
                    }
                });
            }
            let col = if t.kind == TrackKind::Video { Color32::from_rgb(110, 150, 220) } else { Color32::from_rgb(100, 200, 150) };
            hp.text(hr.left_center() + vec2(32.0, 0.0), Align2::LEFT_CENTER, &t.name, theme::title_font(14.0), col);
            // The tick box, for removing several tracks at once.
            let cb = Rect::from_center_size(pos2(hr.left() + 16.0, hr.center().y), vec2(20.0, 20.0));
            if hr.top() >= self.area.top() - 1.0 {
                let on = self.checked.contains(&t.id);
                let rc = ui.interact(cb, ui.scope_id().with(("check", t.id)), Sense::click()).on_hover_text("트랙 체크: 체크한 트랙은 위의 '체크한 트랙 지우기'로 한 번에 지웁니다");
                let bx = Rect::from_center_size(cb.center(), vec2(13.0, 13.0));
                if on {
                    hp.rect_filled(bx, 3.0, theme::ACCENT);
                    hp.add(egui::Shape::line(vec![bx.center() + vec2(-3.5, 0.0), bx.center() + vec2(-1.0, 2.8), bx.center() + vec2(3.8, -3.0)], Stroke::new(1.8, Color32::WHITE)));
                } else {
                    hp.rect_stroke(bx, 3.0, Stroke::new(1.2, if rc.hovered() { theme::TEXT } else { theme::TEXT_DIM }), egui::StrokeKind::Inside);
                }
                if rc.clicked() {
                    if on {
                        self.checked.retain(|x| *x != t.id);
                    } else {
                        self.checked.push(t.id);
                    }
                }
            }
            // Toggles: 보기/소리, 잠금.
            let b1 = Rect::from_center_size(pos2(hr.right() - 50.0, hr.center().y), vec2(24.0, 22.0));
            let b2 = Rect::from_center_size(pos2(hr.right() - 20.0, hr.center().y), vec2(24.0, 22.0));
            if ui.is_rect_visible(b1) && hr.top() >= self.area.top() - 1.0 {
                let (on1, icon1, tip1) = if t.kind == TrackKind::Video { (!t.hidden, if t.hidden { Icon::EyeOff } else { Icon::Eye }, "트랙 보이기/숨기기") } else { (!t.muted, if t.muted { Icon::Mute } else { Icon::Speaker }, "소리 켜기/끄기") };
                let r1 = ui.interact(b1, ui.scope_id().with(("vis", t.id)), Sense::click()).on_hover_text(tip1);
                hp.rect_filled(b1, 4.0, if r1.hovered() { theme::HOVER } else { Color32::TRANSPARENT });
                icons::paint(&hp, b1.shrink(3.0), icon1, if on1 { theme::TEXT } else { theme::TEXT_DIM }, if on1 { theme::ACCENT } else { theme::WARN });
                if r1.clicked() {
                    if t.kind == TrackKind::Video {
                        t.hidden = !t.hidden;
                    } else {
                        t.muted = !t.muted;
                    }
                }
                let r2 = ui.interact(b2, ui.scope_id().with(("lock", t.id)), Sense::click()).on_hover_text("트랙 잠그기");
                hp.rect_filled(b2, 4.0, if r2.hovered() { theme::HOVER } else { Color32::TRANSPARENT });
                icons::paint(&hp, b2.shrink(3.0), if t.locked { Icon::Lock } else { Icon::Unlock }, if t.locked { theme::WARN } else { theme::TEXT_DIM }, if t.locked { theme::WARN } else { theme::TEXT_DIM });
                if r2.clicked() {
                    t.locked = !t.locked;
                }
            }
        }
        if let Some(ti) = remove {
            p.remove_track(ti);
        }
        if let Some(k) = add {
            p.add_track(k);
        }
        hp.line_segment([pos2(self.area.left() - 1.0, self.area.top()), pos2(self.area.left() - 1.0, full.bottom())], Stroke::new(1.0, theme::BORDER));
        // Above the headers, beside the ruler.
        let corner = Rect::from_min_max(full.min, pos2(self.area.left(), self.area.top()));
        let cp = ui.painter_at(corner);
        cp.rect_filled(corner, 0.0, theme::PANEL);
        cp.line_segment([corner.left_bottom(), corner.right_bottom()], Stroke::new(1.0, theme::BORDER));
    }

    fn paint_ruler(&self, ui: &mut egui::Ui, painter: &egui::Painter, ruler: Rect, p: &Project, playhead: &mut f64, out: &mut Out) {
        painter.rect_filled(ruler, 0.0, theme::PANEL);
        painter.line_segment([ruler.left_bottom(), ruler.right_bottom()], Stroke::new(1.0, theme::BORDER));
        let steps = [1.0 / p.fps, 0.1, 0.25, 0.5, 1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0, 600.0, 1800.0];
        let major = steps.iter().copied().find(|s| s * self.pps as f64 >= 80.0).unwrap_or(3600.0);
        let minor = steps.iter().copied().rev().find(|s| *s < major && s * self.pps as f64 >= 8.0 && (major / s).fract().abs() < 1e-6).unwrap_or(major);
        let rp = painter.with_clip_rect(ruler);
        let start = (self.scroll / minor).floor() * minor;
        let end = self.t(ruler.right());
        let mut t = start;
        while t <= end {
            let x = self.x(t);
            let is_major = ((t / major).round() * major - t).abs() < minor * 0.01;
            let h = if is_major { 10.0 } else { 4.0 };
            rp.line_segment([pos2(x, ruler.bottom() - h), pos2(x, ruler.bottom())], Stroke::new(1.0, theme::TEXT_DIM));
            if is_major {
                let label = if major < 1.0 {
                    crate::shared::lib::timecode::timecode(t, p.fps)[3..].to_string()
                } else {
                    crate::shared::lib::timecode::short(t)
                };
                rp.text(pos2(x + 4.0, ruler.top() + 3.0), Align2::LEFT_TOP, label, FontId::proportional(11.0), theme::TEXT_DIM);
            }
            t += minor;
        }
        let r = ui.interact(ruler, ui.scope_id().with("ruler"), Sense::click_and_drag());
        if (r.clicked() || r.dragged())
            && let Some(pos) = r.interact_pointer_pos()
        {
            *playhead = p.snap_frame(self.t(pos.x).max(0.0));
            out.seeked = true;
            out.busy = r.dragged();
        }
    }

    fn context_menu(&mut self, resp: &egui::Response, p: &mut Project, playhead: &mut f64, selected: &mut Vec<Id>) {
        let Some((on, ti, at)) = self.menu else { return };
        resp.context_menu(|ui| {
            ui.set_min_width(190.0);
            if let Some(id) = on {
                if ui.button("✂  재생 위치에서 자르기  (S)").clicked() {
                    p.split_at(*playhead, selected);
                    ui.close();
                }
                if ui.button("지우기  (Delete)").clicked() {
                    p.delete(selected);
                    selected.clear();
                    ui.close();
                }
                if ui.button("지우고 뒤 클립 당기기  (Shift+Delete)").clicked() {
                    p.ripple_delete(selected);
                    selected.clear();
                    ui.close();
                }
                ui.separator();
                let can_detach = p.clip(id).is_some_and(|c| !c.audio_detached && p.tracks[ti].kind == TrackKind::Video && p.clip_media(c).is_some_and(|m| m.has_audio));
                if ui.add_enabled(can_detach, egui::Button::new("소리 분리")).clicked() {
                    p.detach_audio(id);
                    ui.close();
                }
                if p.clip(id).is_some_and(|c| c.transition.is_some()) && ui.button("전환 없애기").clicked() {
                    if let Some(c) = p.clip_mut(id) {
                        c.transition = None;
                    }
                    ui.close();
                }
                if ui.button("클립 처음으로 재생 위치 옮기기").clicked() {
                    if let Some(c) = p.clip(id) {
                        *playhead = c.start;
                    }
                    ui.close();
                }
            } else {
                let _ = at;
                if ui.button("비디오 트랙 추가").clicked() {
                    p.add_track(TrackKind::Video);
                    ui.close();
                }
                if ui.button("오디오 트랙 추가").clicked() {
                    p.add_track(TrackKind::Audio);
                    ui.close();
                }
                ui.separator();
                let empty = p.tracks.get(ti).is_some_and(|t| t.clips.is_empty());
                let label = format!("{} 트랙 지우기{}", p.tracks.get(ti).map(|t| t.name.as_str()).unwrap_or(""), if empty { "" } else { " (클립도 함께)" });
                if ui.button(label).clicked() {
                    p.remove_track(ti);
                    ui.close();
                }
                if ui.button("빈 트랙 모두 지우기").clicked() {
                    p.remove_empty_tracks();
                    ui.close();
                }
            }
        });
        if !resp.context_menu_opened() {
            self.menu = None;
        }
    }
}

#[cfg(test)]
mod dragging_a_movement {
    use super::*;
    use crate::entities::project::model::{Clip, Source};

    /// Runs the timeline for a frame with these pointer events.
    fn frame(ctx: &egui::Context, tl: &mut Timeline, p: &mut Project, sel: &mut Vec<Id>, events: Vec<egui::Event>) -> Out {
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 400.0))), events, ..Default::default() };
        let mut out = None;
        let (mut playhead, strips, lib) = (0.0, HashMap::new(), Library::default());
        let mut o = ctx.run_ui(input, |ui| out = Some(tl.show(ui, p, &mut playhead, sel, &strips, &lib, false)));
        o.textures_delta.clear();
        out.unwrap()
    }

    fn press(pos: Pos2, down: bool) -> egui::Event {
        egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: down, modifiers: Default::default() }
    }

    #[test]
    fn dragged_out_on_the_clip_then_its_end_dragged() {
        let mut p = Project::new();
        let ti = p.tracks.iter().rposition(|t| t.kind == TrackKind::Video).unwrap();
        let id = p.alloc();
        p.tracks[ti].clips.push(Clip::new(id, "색".into(), Source::Solid([9, 9, 9, 255]), 0.0, 10.0));
        let ctx = egui::Context::default();
        let mut tl = Timeline::default();
        let mut sel = vec![id];
        frame(&ctx, &mut tl, &mut p, &mut sel, vec![]);
        let row = tl.rows.iter().find(|(t, _)| *t == ti).unwrap().1;
        let (a, b) = (pos2(tl.x(1.0), row.center().y), pos2(tl.x(3.0), row.center().y));

        // Waiting for a stretch: press at 1 s, drag to 3 s, let go.
        tl.making = Some(id);
        frame(&ctx, &mut tl, &mut p, &mut sel, vec![egui::Event::PointerMoved(a), press(a, true)]);
        for i in 1..=6 {
            let x = a.x + (b.x - a.x) * i as f32 / 6.0;
            frame(&ctx, &mut tl, &mut p, &mut sel, vec![egui::Event::PointerMoved(pos2(x, a.y))]);
        }
        let out = frame(&ctx, &mut tl, &mut p, &mut sel, vec![press(b, false)]);
        let (cid, from, to) = out.new_move.expect("a movement dragged out");
        assert_eq!(cid, id);
        assert!((from - 1.0).abs() < 0.05 && (to - 3.0).abs() < 0.05, "{from} {to}");
        assert_eq!(tl.making, None);
        p.clip_mut(id).unwrap().add_move(from, to).unwrap();
        // Nothing moved the clip meanwhile.
        assert_eq!(p.clip(id).unwrap().start, 0.0);

        // Its end, dragged from 3 s to 5 s.
        frame(&ctx, &mut tl, &mut p, &mut sel, vec![]);
        let end = pos2(tl.x(to), row.bottom() - 7.0);
        let x5 = tl.x(5.0);
        frame(&ctx, &mut tl, &mut p, &mut sel, vec![egui::Event::PointerMoved(end), press(end, true)]);
        for i in 1..=6 {
            frame(&ctx, &mut tl, &mut p, &mut sel, vec![egui::Event::PointerMoved(pos2(end.x + (x5 - end.x) * i as f32 / 6.0, end.y))]);
        }
        frame(&ctx, &mut tl, &mut p, &mut sel, vec![press(pos2(x5, end.y), false)]);
        let m = p.clip(id).unwrap().moves()[0];
        assert!((m.end - 5.0).abs() < 0.05, "end now {}", m.end);
        assert_eq!(p.clip(id).unwrap().start, 0.0);
    }
}

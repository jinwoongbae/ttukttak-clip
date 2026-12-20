//! Changes to the timeline: putting clips down, cutting, trimming, moving.

use super::model::*;

const EPS: f64 = 1e-6;

impl Project {
    /// Adds a file already probed, taking the project's size and frame rate
    /// from the first video when the timeline is still empty (and the frame
    /// was not chosen on purpose).
    pub fn add_media(&mut self, mut m: Media) -> Id {
        if let Some(old) = self.media.iter().find(|x| x.path == m.path) {
            return old.id;
        }
        m.id = self.alloc();
        if m.kind == MediaKind::Video && !self.frame_set && self.duration() == 0.0 && m.width > 0 && m.height > 0 {
            self.width = m.width & !1;
            self.height = m.height & !1;
            if m.fps >= 10.0 && m.fps <= 120.0 {
                self.fps = (m.fps * 1000.0).round() / 1000.0;
            }
        }
        let id = m.id;
        self.media.push(m);
        id
    }

    /// The track of `kind` where [s, e) is free, from `prefer` on; a new one
    /// when none is.
    fn free_track(&mut self, kind: TrackKind, s: f64, e: f64, prefer: Option<usize>) -> usize {
        if let Some(p) = prefer
            && self.tracks.get(p).is_some_and(|t| t.kind == kind && !t.locked && t.is_free(s, e, None))
        {
            return p;
        }
        // Video: bottom track first, as editors fill V1 before V2.
        let order: Vec<usize> = match kind {
            TrackKind::Video => (0..self.tracks.len()).rev().collect(),
            TrackKind::Audio => (0..self.tracks.len()).collect(),
        };
        for i in order {
            let t = &self.tracks[i];
            if t.kind == kind && !t.locked && t.is_free(s, e, None) {
                return i;
            }
        }
        self.add_track(kind)
    }

    /// After the frame changed from `w0`×`h0` to its size now: moves every
    /// clip's position (keys too) in proportion, and grows or shrinks
    /// titles with the frame's short side, so what sat at the top stays at
    /// the top and in the frame. Pictures already fit the frame by themselves.
    pub fn follow_frame(&mut self, w0: u32, h0: u32) {
        if w0 == 0 || h0 == 0 || (w0, h0) == (self.width, self.height) {
            return;
        }
        let sx = self.width as f32 / w0 as f32;
        let sy = self.height as f32 / h0 as f32;
        let ss = self.width.min(self.height) as f32 / w0.min(h0) as f32;
        let scale = |a: &mut super::anim::Anim, k: f32| {
            a.value *= k;
            for key in &mut a.keys {
                key.v *= k;
            }
        };
        for c in self.tracks.iter_mut().flat_map(|t| t.clips.iter_mut()) {
            scale(&mut c.transform.x, sx);
            scale(&mut c.transform.y, sy);
            if let Source::Text(st) = &mut c.source {
                st.size = (st.size * ss).max(4.0);
                st.outline *= ss;
            }
        }
    }

    /// Puts a media file on the timeline at `at`. Returns the clip's id.
    pub fn place_media(&mut self, media: Id, at: f64, track: Option<usize>) -> Option<Id> {
        let m = self.media(media)?.clone();
        let len = if m.kind == MediaKind::Image { 5.0 } else { m.duration.max(self.frame_dur()) };
        let kind = if m.has_video() { TrackKind::Video } else { TrackKind::Audio };
        let at = self.snap_frame(at.max(0.0));
        let ti = self.free_track(kind, at, at + len, track);
        let id = self.alloc();
        let clip = Clip::new(id, m.name(), Source::Media(media), at, len);
        self.tracks[ti].clips.push(clip);
        self.tracks[ti].sort();
        Some(id)
    }

    /// Puts a clip that has no file (글자, 색) at `at`, on a free video track.
    pub fn place_generated(&mut self, source: Source, name: &str, at: f64, len: f64) -> Id {
        let at = self.snap_frame(at.max(0.0));
        // Over the pictures: the top video track that is free, else a new one on top.
        let ti = (0..self.tracks.len())
            .find(|&i| {
                let t = &self.tracks[i];
                t.kind == TrackKind::Video && !t.locked && t.is_free(at, at + len, None) && t.clips.iter().all(|c| c.media_id().is_none())
            })
            .unwrap_or_else(|| self.add_track(TrackKind::Video));
        let id = self.alloc();
        self.tracks[ti].clips.push(Clip::new(id, name.into(), source, at, len));
        self.tracks[ti].sort();
        id
    }

    /// Cuts the clip at `t` (timeline). Returns the new right-hand clip's id.
    pub fn split(&mut self, id: Id, t: f64) -> Option<Id> {
        let (ti, ci) = self.find(id)?;
        let c = &self.tracks[ti].clips[ci];
        if self.tracks[ti].locked || t <= c.start + EPS || t >= c.end() - EPS {
            return None;
        }
        let new_id = self.alloc();
        let c = &mut self.tracks[ti].clips[ci];
        let local = t - c.start;
        let mut right = c.clone();
        right.id = new_id;
        right.start = t;
        right.len = c.len - local;
        right.offset = c.offset + local * c.speed;
        for (l, r) in c.anims_mut().into_iter().zip(right.anims_mut()) {
            *r = l.split_off(local);
        }
        right.transition = None;
        right.enter = None;
        right.fade_in = 0.0;
        c.len = local;
        c.exit = None;
        c.fade_out = 0.0;
        self.tracks[ti].clips.insert(ci + 1, right);
        Some(new_id)
    }

    /// Cuts every clip under `t` on unlocked tracks, or only `only` when given.
    pub fn split_at(&mut self, t: f64, only: &[Id]) -> usize {
        let ids: Vec<Id> = self
            .tracks
            .iter()
            .filter(|tr| !tr.locked)
            .flat_map(|tr| tr.clips.iter())
            .filter(|c| c.start + EPS < t && t < c.end() - EPS && (only.is_empty() || only.contains(&c.id)))
            .map(|c| c.id)
            .collect();
        ids.iter().filter(|&&id| self.split(id, t).is_some()).count()
    }

    pub fn delete(&mut self, ids: &[Id]) {
        for t in &mut self.tracks {
            if !t.locked {
                t.clips.retain(|c| !ids.contains(&c.id));
            }
        }
    }

    /// Deletes the clips and pulls what follows on their tracks back over the gap.
    pub fn ripple_delete(&mut self, ids: &[Id]) {
        for t in &mut self.tracks {
            if t.locked {
                continue;
            }
            let mut removed: Vec<(f64, f64)> = t.clips.iter().filter(|c| ids.contains(&c.id)).map(|c| (c.start, c.len)).collect();
            removed.sort_by(|a, b| b.0.total_cmp(&a.0));
            t.clips.retain(|c| !ids.contains(&c.id));
            for (s, l) in removed {
                for c in &mut t.clips {
                    if c.start >= s - EPS {
                        c.start = (c.start - l).max(0.0);
                    }
                }
            }
        }
    }

    /// Pulls the clips of track `main` left so no empty space is left
    /// between them (its first clip stays where it is), and everything on
    /// the other tracks after each space moves with them, so titles and
    /// music stay with their pictures. A space that something on another
    /// track sits in (a title over black) is meant: it stays. Locked tracks
    /// do not move, and do not keep a space either (lock the music laid
    /// under everything to close the spaces beneath it). Returns (spaces closed, spaces kept).
    pub fn close_gaps(&mut self, main: usize) -> (usize, usize) {
        let Some(t) = self.tracks.get(main) else { return (0, 0) };
        if t.locked {
            return (0, 0);
        }
        let mut gaps: Vec<(f64, f64)> = t.clips.windows(2).filter(|w| w[1].start > w[0].end() + EPS).map(|w| (w[0].end(), w[1].start)).collect();
        // From the right, so the places still to do do not move.
        gaps.reverse();
        let (mut closed, mut kept) = (0, 0);
        for (gs, ge) in gaps {
            let meant = self.tracks.iter().enumerate().any(|(ti, t)| ti != main && !t.locked && t.clips.iter().any(|c| c.start < ge - EPS && c.end() > gs + EPS));
            if meant {
                kept += 1;
                continue;
            }
            for t in self.tracks.iter_mut().filter(|t| !t.locked) {
                for c in t.clips.iter_mut().filter(|c| c.start >= ge - EPS) {
                    c.start -= ge - gs;
                }
            }
            closed += 1;
        }
        (closed, kept)
    }

    /// Clears [s, e) on a track: clips there are cut back, split or removed.
    /// `keep` is left alone.
    pub fn clear_range(&mut self, ti: usize, s: f64, e: f64, keep: Id) {
        let mut ids: Vec<Id> = self.tracks[ti].clips.iter().filter(|c| c.id != keep && c.end() > s + EPS && c.start < e - EPS).map(|c| c.id).collect();
        // A clip that spans the whole range is split, its right part handled below.
        for id in ids.clone() {
            let c = self.clip(id).cloned().unwrap();
            if c.start < s - EPS && c.end() > e + EPS
                && let Some(r) = self.split(id, e)
            {
                ids.push(r);
            }
        }
        let mut gone = Vec::new();
        for id in ids {
            let Some(c) = self.clip(id).cloned() else { continue };
            if c.start >= s - EPS && c.end() <= e + EPS {
                gone.push(id);
            } else if c.start < s {
                self.set_end(id, s, false);
            } else {
                self.set_start(id, e, false);
            }
        }
        self.tracks[ti].clips.retain(|c| !gone.contains(&c.id));
        self.tracks[ti].sort();
    }

    /// Moves a clip to another start and track (of the same kind). What it
    /// lands on is cut away, as in overwrite editing.
    pub fn move_clip(&mut self, id: Id, to_track: usize, start: f64) -> bool {
        let Some((ti, ci)) = self.find(id) else { return false };
        let Some(dest) = self.tracks.get(to_track) else { return false };
        if dest.kind != self.tracks[ti].kind || dest.locked || self.tracks[ti].locked {
            return false;
        }
        let mut c = self.tracks[ti].clips.remove(ci);
        c.start = self.snap_frame(start.max(0.0));
        let (s, e) = (c.start, c.end());
        self.tracks[to_track].clips.push(c);
        self.clear_range(to_track, s, e, id);
        self.tracks[to_track].sort();
        true
    }

    /// How far left the clip's start can go: the source's beginning, the
    /// timeline's, and (when `fence`) the clip before it.
    pub fn start_limit(&self, id: Id, fence: bool) -> f64 {
        let Some((ti, ci)) = self.find(id) else { return 0.0 };
        let c = &self.tracks[ti].clips[ci];
        let mut lo = 0.0f64;
        if matches!(self.clip_media(c).map(|m| m.kind), Some(MediaKind::Video | MediaKind::Audio)) {
            lo = lo.max(c.start - c.offset / c.speed);
        }
        if fence && ci > 0 {
            lo = lo.max(self.tracks[ti].clips[ci - 1].end());
        }
        lo
    }

    /// How far right the clip's end can go.
    pub fn end_limit(&self, id: Id, fence: bool) -> f64 {
        let Some((ti, ci)) = self.find(id) else { return f64::INFINITY };
        let c = &self.tracks[ti].clips[ci];
        let mut hi = f64::INFINITY;
        if let Some(m) = self.clip_media(c) {
            hi = hi.min(c.start + (m.source_len() - c.offset) / c.speed);
        }
        if fence && let Some(n) = self.tracks[ti].clips.get(ci + 1) {
            hi = hi.min(n.start);
        }
        hi
    }

    /// Moves the clip's left edge, keeping its end and what is shown there.
    pub fn set_start(&mut self, id: Id, t: f64, fence: bool) {
        let lo = self.start_limit(id, fence);
        let fd = self.frame_dur();
        let Some(c) = self.clip_mut(id) else { return };
        let t = t.clamp(lo, c.end() - fd);
        let d = t - c.start;
        c.start = t;
        c.len -= d;
        c.offset += d * c.speed;
        for a in c.anims_mut() {
            a.shift(-d);
        }
    }

    /// Moves the clip's right edge.
    pub fn set_end(&mut self, id: Id, t: f64, fence: bool) {
        let hi = self.end_limit(id, fence);
        let fd = self.frame_dur();
        let Some(c) = self.clip_mut(id) else { return };
        c.len = (t.min(hi) - c.start).max(fd);
    }

    /// Changes playback speed; the clip gets shorter or longer to match, and
    /// is kept from running into the next clip or past its source.
    pub fn set_speed(&mut self, id: Id, speed: f64) {
        let speed = speed.clamp(0.1, 16.0);
        let Some((ti, ci)) = self.find(id) else { return };
        let next = self.tracks[ti].clips.get(ci + 1).map(|n| n.start).unwrap_or(f64::INFINITY);
        let src_len = self.clip_media(&self.tracks[ti].clips[ci]).map(Media::source_len).unwrap_or(f64::INFINITY);
        let c = &mut self.tracks[ti].clips[ci];
        let f = c.speed / speed;
        let mut len = c.len * f;
        len = len.min(next - c.start).min((src_len - c.offset) / speed);
        c.len = len.max(1.0 / 120.0);
        for a in c.anims_mut() {
            a.scale_time(f);
        }
        c.speed = speed;
    }

    /// Moves a video clip's sound onto an audio track. Returns the audio clip's id.
    pub fn detach_audio(&mut self, id: Id) -> Option<Id> {
        let c = self.clip(id)?.clone();
        let m = self.clip_media(&c)?;
        if !m.has_audio || c.audio_detached || self.tracks[self.find(id)?.0].kind != TrackKind::Video {
            return None;
        }
        let ti = self.free_track(TrackKind::Audio, c.start, c.end(), None);
        let new_id = self.alloc();
        let mut a = Clip::new(new_id, c.name.clone(), c.source.clone(), c.start, c.len);
        a.offset = c.offset;
        a.speed = c.speed;
        a.volume = c.volume.clone();
        a.fade_in = c.fade_in;
        a.fade_out = c.fade_out;
        self.tracks[ti].clips.push(a);
        self.tracks[ti].sort();
        self.clip_mut(id)?.audio_detached = true;
        Some(new_id)
    }

    /// Removes a track and its clips; keeps one track of each kind.
    pub fn remove_track(&mut self, ti: usize) -> bool {
        let kind = self.tracks[ti].kind;
        if self.tracks.iter().filter(|t| t.kind == kind).count() <= 1 {
            return false;
        }
        self.tracks.remove(ti);
        self.rename_tracks();
        true
    }

    /// Removes the tracks with these ids (and their clips), keeping at least
    /// one of each kind. Returns how many went.
    pub fn remove_tracks(&mut self, ids: &[Id]) -> usize {
        let mut n = 0;
        let mut ti = self.tracks.len();
        while ti > 0 {
            ti -= 1;
            if ids.contains(&self.tracks[ti].id) && self.remove_track(ti) {
                n += 1;
            }
        }
        n
    }

    /// Removes every track with no clips, keeping at least one of each kind.
    /// Returns how many went.
    pub fn remove_empty_tracks(&mut self) -> usize {
        let mut n = 0;
        let mut ti = self.tracks.len();
        while ti > 0 {
            ti -= 1;
            if self.tracks[ti].clips.is_empty() && self.remove_track(ti) {
                n += 1;
            }
        }
        n
    }

    /// Removes a media file and the clips that use it.
    pub fn remove_media(&mut self, id: Id) {
        self.media.retain(|m| m.id != id);
        for t in &mut self.tracks {
            t.clips.retain(|c| c.media_id() != Some(id));
        }
    }

    /// Clip edges and the timeline's start, for snapping.
    pub fn edges(&self, except: &[Id]) -> Vec<f64> {
        let mut v = vec![0.0];
        for t in &self.tracks {
            for c in &t.clips {
                if !except.contains(&c.id) {
                    v.push(c.start);
                    v.push(c.end());
                }
            }
        }
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_stays_in_the_frame_when_the_frame_turns() {
        let mut p = Project::new();
        (p.width, p.height) = (1080, 1920);
        let st = TextStyle { size: 130.0, ..Default::default() };
        let id = p.place_generated(Source::Text(st), "제목", 0.0, 2.0);
        p.clip_mut(id).unwrap().transform.y.value = -600.0;
        (p.width, p.height) = (1280, 720);
        p.follow_frame(1080, 1920);
        let c = p.clip(id).unwrap();
        // Still in the top part: 600 of 960 above the middle is 225 of 360.
        assert_eq!(c.transform.y.value, -225.0);
        assert!((c.text().unwrap().size - 130.0 * 720.0 / 1080.0).abs() < 0.01);
    }

    fn video(p: &mut Project, dur: f64) -> Id {
        p.add_media(Media { id: 0, path: format!("v{dur}.mp4").into(), kind: MediaKind::Video, duration: dur, width: 1280, height: 720, fps: 30.0, has_audio: true })
    }

    #[test]
    fn first_video_sets_the_project_size() {
        let mut p = Project::new();
        video(&mut p, 10.0);
        assert_eq!((p.width, p.height, p.fps), (1280, 720, 30.0));
    }

    #[test]
    fn split_then_trim_stays_within_the_source() {
        let mut p = Project::new();
        let m = video(&mut p, 10.0);
        let a = p.place_media(m, 0.0, None).unwrap();
        let b = p.split(a, 4.0).unwrap();
        assert_eq!(p.clip(b).unwrap().offset, 4.0);
        // The right part cannot grow left past the cut's neighbour.
        p.set_start(b, 1.0, true);
        assert_eq!(p.clip(b).unwrap().start, 4.0);
        // Nor past the source's end.
        p.set_end(b, 30.0, true);
        assert_eq!(p.clip(b).unwrap().end(), 10.0);
        p.delete(&[a]);
        p.set_start(b, 0.0, true);
        assert_eq!(p.clip(b).unwrap().start, 0.0);
        assert_eq!(p.clip(b).unwrap().offset, 0.0);
    }

    #[test]
    fn moving_onto_a_clip_overwrites_it() {
        let mut p = Project::new();
        let m = video(&mut p, 10.0);
        let a = p.place_media(m, 0.0, None).unwrap();
        let ti = p.find(a).unwrap().0;
        let b = p.place_media(m, 10.0, Some(ti)).unwrap();
        assert_eq!(p.find(b).unwrap().0, ti);
        p.set_end(b, 13.0, true);
        assert!(p.move_clip(b, ti, 2.0));
        let clips = &p.tracks[ti].clips;
        assert_eq!(clips.len(), 3);
        assert_eq!((clips[0].start, clips[0].end()), (0.0, 2.0));
        assert_eq!((clips[1].id, clips[1].start), (b, 2.0));
        assert_eq!((clips[2].start, clips[2].offset), (5.0, 5.0));
    }

    #[test]
    fn ripple_delete_closes_the_gap() {
        let mut p = Project::new();
        let m = video(&mut p, 10.0);
        let a = p.place_media(m, 0.0, None).unwrap();
        let b = p.split(a, 3.0).unwrap();
        let c = p.split(b, 5.0).unwrap();
        p.ripple_delete(&[b]);
        assert_eq!(p.clip(c).unwrap().start, 3.0);
    }

    #[test]
    fn speed_changes_length_and_detach_makes_an_audio_clip() {
        let mut p = Project::new();
        let m = video(&mut p, 10.0);
        let a = p.place_media(m, 0.0, None).unwrap();
        p.set_speed(a, 2.0);
        assert_eq!(p.clip(a).unwrap().len, 5.0);
        let au = p.detach_audio(a).unwrap();
        assert_eq!(p.tracks[p.find(au).unwrap().0].kind, TrackKind::Audio);
        assert_eq!(p.clip(au).unwrap().speed, 2.0);
        assert!(p.clip(a).unwrap().audio_detached);
    }

    #[test]
    fn empty_tracks_go_but_one_of_each_kind_stays() {
        let mut p = Project::new();
        for _ in 0..5 {
            p.add_track(TrackKind::Video);
            p.add_track(TrackKind::Audio);
        }
        let ti = p.tracks.iter().position(|t| t.kind == TrackKind::Video).unwrap();
        p.tracks[ti].clips.push(Clip::new(1, "a".into(), Source::Solid([0, 0, 0, 255]), 0.0, 1.0));
        p.remove_empty_tracks();
        let count = |k| p.tracks.iter().filter(|t| t.kind == k).count();
        assert_eq!((count(TrackKind::Video), count(TrackKind::Audio)), (1, 1));
        assert_eq!(p.tracks[0].clips.len(), 1);
        assert_eq!(p.tracks[0].name, "V1");
    }


    #[test]
    fn ticked_tracks_go_together() {
        let mut p = Project::new();
        p.add_track(TrackKind::Video);
        p.add_track(TrackKind::Video);
        let ids: Vec<Id> = p.tracks.iter().map(|t| t.id).collect();
        // Every track ticked: one of each kind must stay.
        assert_eq!(p.remove_tracks(&ids), ids.len() - 2);
        assert_eq!(p.tracks.len(), 2);
    }


    #[test]
    fn closing_spaces_takes_the_other_tracks_along() {
        let mut p = Project::new();
        let v = p.tracks.iter().position(|t| t.kind == TrackKind::Video).unwrap();
        let a = p.tracks.iter().position(|t| t.kind == TrackKind::Audio).unwrap();
        let solid = |id: Id, s: f64, l: f64| Clip::new(id, "c".into(), Source::Solid([0, 0, 0, 255]), s, l);
        // Pictures 1-3, 5-6, 10-12, 14-15; spaces at 3-5, 6-10, 12-14.
        p.tracks[v].clips = vec![solid(1, 1.0, 2.0), solid(2, 5.0, 1.0), solid(3, 10.0, 2.0), solid(4, 14.0, 1.0)];
        // Sound under the second picture, and some in the 12-14 space (so it stays).
        p.tracks[a].clips = vec![solid(5, 5.0, 1.0), solid(6, 12.5, 1.0)];
        assert_eq!(p.close_gaps(v), (2, 1));
        fn starts(p: &Project, t: usize) -> Vec<f64> {
            p.tracks[t].clips.iter().map(|c| c.start).collect()
        }
        assert_eq!(starts(&p, v), vec![1.0, 3.0, 4.0, 8.0]);
        // The sound kept its place under its picture, and its space too.
        assert_eq!(starts(&p, a), vec![3.0, 6.5]);
        assert_eq!(p.close_gaps(v), (0, 1));
        // Locked, the sound no longer keeps the space (and stays put).
        p.tracks[a].locked = true;
        assert_eq!(p.close_gaps(v), (1, 0));
        assert_eq!(starts(&p, a), vec![3.0, 6.5]);
    }

}

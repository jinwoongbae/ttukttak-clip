//! The project: media files, tracks, and the clips on them.
//!
//! Times are seconds. A clip's keyframes count from the clip's start.
//! `tracks` is in the order shown, top to bottom: video tracks first (the
//! top one is drawn last, over the others), then audio tracks.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::anim::Anim;

pub type Id = u64;

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Project {
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    /// Behind every track.
    #[serde(default)]
    pub background: [u8; 3],
    /// The frame was chosen on purpose: the first video put in does not
    /// change it.
    #[serde(default)]
    pub frame_set: bool,
    pub media: Vec<Media>,
    pub tracks: Vec<Track>,
    pub next_id: Id,
}

#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq, Eq)]
pub enum MediaKind {
    Video,
    Audio,
    Image,
}

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Media {
    pub id: Id,
    pub path: PathBuf,
    pub kind: MediaKind,
    /// Seconds; for a still picture, how long it lasts when put down.
    pub duration: f64,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub has_audio: bool,
}

impl Media {
    pub fn name(&self) -> String {
        self.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
    }

    pub fn has_video(&self) -> bool {
        self.kind != MediaKind::Audio
    }

    /// How far the source runs; a picture never runs out.
    pub fn source_len(&self) -> f64 {
        if self.kind == MediaKind::Image { f64::INFINITY } else { self.duration }
    }
}

#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq, Eq)]
pub enum TrackKind {
    Video,
    Audio,
}

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Track {
    pub id: Id,
    pub kind: TrackKind,
    pub name: String,
    #[serde(default)]
    pub muted: bool,
    #[serde(default)]
    pub hidden: bool,
    #[serde(default)]
    pub locked: bool,
    #[serde(default = "one")]
    pub volume: f32,
    /// Sorted by start; they do not overlap.
    pub clips: Vec<Clip>,
}

fn one() -> f32 {
    1.0
}

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub enum Source {
    Media(Id),
    Text(TextStyle),
    /// A plain colour filling the frame.
    Solid([u8; 4]),
}

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq, Eq, Default)]
pub enum TextFont {
    /// 뚝딱체 Bold.
    #[default]
    Bold,
    /// 뚝딱체 Black.
    Black,
    /// 맑은 고딕 (or another installed Korean font).
    Plain,
    /// A font installed on the computer, by its file (and face, in a
    /// collection). Missing on another computer: 맑은 고딕 stands in.
    Installed { name: String, path: std::path::PathBuf, index: u32 },
}

impl TextFont {
    /// The fonts that come with the program.
    pub const BUILT_IN: [TextFont; 3] = [TextFont::Bold, TextFont::Black, TextFont::Plain];

    pub fn label(&self) -> &str {
        match self {
            TextFont::Bold => "뚝딱체 Bold",
            TextFont::Black => "뚝딱체 Black",
            TextFont::Plain => "맑은 고딕",
            TextFont::Installed { name, .. } => name,
        }
    }
}

#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq, Eq, Default)]
pub enum Align {
    Left,
    #[default]
    Center,
    Right,
}

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct TextStyle {
    pub text: String,
    /// Letter height in project pixels.
    pub size: f32,
    pub color: [u8; 4],
    #[serde(default)]
    pub font: TextFont,
    #[serde(default)]
    pub align: Align,
    /// Outline width in project pixels; 0 for none.
    #[serde(default)]
    pub outline: f32,
    #[serde(default = "black")]
    pub outline_color: [u8; 4],
    #[serde(default)]
    pub shadow: bool,
    /// A box behind the letters.
    #[serde(default)]
    pub background: Option<[u8; 4]>,
}

fn black() -> [u8; 4] {
    [0, 0, 0, 255]
}

impl Default for TextStyle {
    fn default() -> Self {
        TextStyle {
            text: "글자를 입력하세요".into(),
            size: 72.0,
            color: [255, 255, 255, 255],
            font: TextFont::Bold,
            align: Align::Center,
            outline: 0.0,
            outline_color: black(),
            shadow: true,
            background: None,
        }
    }
}

#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq, Eq)]
pub enum TransitionKind {
    Dissolve,
    DipBlack,
    DipWhite,
    WipeLeft,
    WipeRight,
    SlideLeft,
    SlideUp,
    Zoom,
    Circle,
}

impl TransitionKind {
    pub const ALL: [TransitionKind; 9] = [
        TransitionKind::Dissolve,
        TransitionKind::DipBlack,
        TransitionKind::DipWhite,
        TransitionKind::WipeLeft,
        TransitionKind::WipeRight,
        TransitionKind::SlideLeft,
        TransitionKind::SlideUp,
        TransitionKind::Zoom,
        TransitionKind::Circle,
    ];

    pub fn label(self) -> &'static str {
        match self {
            TransitionKind::Dissolve => "디졸브",
            TransitionKind::DipBlack => "검은 화면",
            TransitionKind::DipWhite => "흰 화면",
            TransitionKind::WipeLeft => "닦아내기 ←",
            TransitionKind::WipeRight => "닦아내기 →",
            TransitionKind::SlideLeft => "밀어내기 ←",
            TransitionKind::SlideUp => "밀어내기 ↑",
            TransitionKind::Zoom => "확대",
            TransitionKind::Circle => "원형",
        }
    }
}

/// How a clip comes in or goes out: moved in from (out to) an edge, grown
/// or shrunk, or faded. Worked out from the clip's own placement, so it
/// stays right when the clip is moved, trimmed or keyframed.
#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq, Eq)]
pub enum MotionKind {
    Fade,
    Left,
    Right,
    Top,
    Bottom,
    /// From nothing to full size (out: to nothing).
    Grow,
    /// From larger, faded (out: to larger, fading).
    Shrink,
}

impl MotionKind {
    pub const ALL: [MotionKind; 7] = [MotionKind::Fade, MotionKind::Left, MotionKind::Right, MotionKind::Top, MotionKind::Bottom, MotionKind::Grow, MotionKind::Shrink];

    /// The name for coming in (`out` false) or going out.
    pub fn label(self, out: bool) -> &'static str {
        match (self, out) {
            (MotionKind::Fade, false) => "서서히 나타나기",
            (MotionKind::Fade, true) => "서서히 사라지기",
            (MotionKind::Left, false) => "왼쪽에서",
            (MotionKind::Left, true) => "왼쪽으로",
            (MotionKind::Right, false) => "오른쪽에서",
            (MotionKind::Right, true) => "오른쪽으로",
            (MotionKind::Top, false) => "위에서",
            (MotionKind::Top, true) => "위로",
            (MotionKind::Bottom, false) => "아래에서",
            (MotionKind::Bottom, true) => "아래로",
            (MotionKind::Grow, false) => "커지며",
            (MotionKind::Grow, true) => "작아지며",
            (MotionKind::Shrink, false) => "작아지며",
            (MotionKind::Shrink, true) => "커지며",
        }
    }

    /// Its name in steps (JSON).
    pub fn key(self) -> &'static str {
        match self {
            MotionKind::Fade => "fade",
            MotionKind::Left => "left",
            MotionKind::Right => "right",
            MotionKind::Top => "top",
            MotionKind::Bottom => "bottom",
            MotionKind::Grow => "grow",
            MotionKind::Shrink => "shrink",
        }
    }
}

#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq)]
pub struct Motion {
    pub kind: MotionKind,
    /// Seconds.
    pub dur: f64,
}

/// What the coming in and going out do at one moment, on top of the clip's
/// own placement.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MotionFx {
    /// Project pixels.
    pub dx: f32,
    pub dy: f32,
    pub scale: f32,
    pub alpha: f32,
}

/// Into this clip from the one before it on the track. It is centred on the
/// cut when the two touch (each runs on into its source for half of it);
/// otherwise it brings this clip in over what is below.
#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq)]
pub struct Transition {
    pub kind: TransitionKind,
    pub dur: f64,
}

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Transform {
    /// Offset of the clip's centre from the frame's centre, project pixels.
    pub x: Anim,
    pub y: Anim,
    /// 1 fits the frame.
    pub scale: Anim,
    /// Degrees, clockwise.
    pub rotation: Anim,
    /// 0 to 1.
    pub opacity: Anim,
}

impl Default for Transform {
    fn default() -> Self {
        Transform { x: Anim::new(0.0), y: Anim::new(0.0), scale: Anim::new(1.0), rotation: Anim::new(0.0), opacity: Anim::new(1.0) }
    }
}

/// Each from -1 to 1, 0 leaves the picture as it is.
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct ColorAdjust {
    pub brightness: Anim,
    pub contrast: Anim,
    pub saturation: Anim,
    pub temperature: Anim,
}

impl Default for ColorAdjust {
    fn default() -> Self {
        ColorAdjust { brightness: Anim::new(0.0), contrast: Anim::new(0.0), saturation: Anim::new(0.0), temperature: Anim::new(0.0) }
    }
}

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Clip {
    pub id: Id,
    pub name: String,
    pub source: Source,
    /// On the timeline.
    pub start: f64,
    pub len: f64,
    /// Where in the source the clip begins.
    #[serde(default)]
    pub offset: f64,
    #[serde(default = "one64")]
    pub speed: f64,
    #[serde(default)]
    pub transform: Transform,
    #[serde(default)]
    pub color: ColorAdjust,
    #[serde(default = "full")]
    pub volume: Anim,
    #[serde(default)]
    pub fade_in: f64,
    #[serde(default)]
    pub fade_out: f64,
    /// A video clip whose sound was moved to an audio track.
    #[serde(default)]
    pub audio_detached: bool,
    /// At size 1 the picture covers the frame (cut at the edges) instead of
    /// fitting inside it (bars at the sides).
    #[serde(default)]
    pub fill: bool,
    #[serde(default)]
    pub transition: Option<Transition>,
    /// Coming in at the start, going out at the end.
    #[serde(default)]
    pub enter: Option<Motion>,
    #[serde(default)]
    pub exit: Option<Motion>,
}

fn one64() -> f64 {
    1.0
}

fn full() -> Anim {
    Anim::new(1.0)
}

impl Clip {
    pub fn new(id: Id, name: String, source: Source, start: f64, len: f64) -> Self {
        Clip {
            id,
            name,
            source,
            start,
            len,
            offset: 0.0,
            speed: 1.0,
            transform: Transform::default(),
            color: ColorAdjust::default(),
            volume: full(),
            fade_in: 0.0,
            fade_out: 0.0,
            audio_detached: false,
            fill: false,
            transition: None,
            enter: None,
            exit: None,
        }
    }

    pub fn end(&self) -> f64 {
        self.start + self.len
    }

    /// Where in the source the timeline time `t` falls.
    pub fn source_time(&self, t: f64) -> f64 {
        self.offset + (t - self.start) * self.speed
    }

    pub fn media_id(&self) -> Option<Id> {
        match self.source {
            Source::Media(id) => Some(id),
            _ => None,
        }
    }

    pub fn text(&self) -> Option<&TextStyle> {
        match &self.source {
            Source::Text(t) => Some(t),
            _ => None,
        }
    }

    /// Every animated value, with its name, for the keyframe marks.
    pub fn anims(&self) -> [&Anim; 10] {
        let (t, c) = (&self.transform, &self.color);
        [&t.x, &t.y, &t.scale, &t.rotation, &t.opacity, &c.brightness, &c.contrast, &c.saturation, &c.temperature, &self.volume]
    }

    pub fn anims_mut(&mut self) -> [&mut Anim; 10] {
        let (t, c) = (&mut self.transform, &mut self.color);
        [&mut t.x, &mut t.y, &mut t.scale, &mut t.rotation, &mut t.opacity, &mut c.brightness, &mut c.contrast, &mut c.saturation, &mut c.temperature, &mut self.volume]
    }

    /// The coming in and going out at `local` seconds into the clip, in a
    /// `w`×`h` frame.
    pub fn motion_fx(&self, local: f64, w: f32, h: f32) -> MotionFx {
        let mut fx = MotionFx { dx: 0.0, dy: 0.0, scale: 1.0, alpha: 1.0 };
        let mut add = |m: Motion, r: f32| {
            match m.kind {
                MotionKind::Fade => fx.alpha *= 1.0 - r,
                MotionKind::Left => fx.dx -= w * r,
                MotionKind::Right => fx.dx += w * r,
                MotionKind::Top => fx.dy -= h * r,
                MotionKind::Bottom => fx.dy += h * r,
                MotionKind::Grow => fx.scale *= 1.0 - r,
                MotionKind::Shrink => {
                    fx.scale *= 1.0 + 0.6 * r;
                    fx.alpha *= 1.0 - r;
                }
            }
        };
        // How far from in place: 1 at the edge of the clip, 0 once in.
        // Slowing as it arrives, speeding up as it leaves.
        if let Some(m) = self.enter.filter(|m| m.dur > 0.0 && local < m.dur) {
            let u = (local / m.dur).clamp(0.0, 1.0) as f32;
            add(m, (1.0 - u).powi(3));
        }
        if let Some(m) = self.exit.filter(|m| m.dur > 0.0 && local > self.len - m.dur) {
            let u = ((local - (self.len - m.dur)) / m.dur).clamp(0.0, 1.0) as f32;
            add(m, u.powi(3));
        }
        fx
    }

    /// Fade-in and fade-out at `local` seconds into the clip, 0 to 1.
    pub fn fade_gain(&self, local: f64) -> f32 {
        let mut g = 1.0f64;
        if self.fade_in > 0.0 {
            g = g.min(local / self.fade_in);
        }
        if self.fade_out > 0.0 {
            g = g.min((self.len - local) / self.fade_out);
        }
        g.clamp(0.0, 1.0) as f32
    }
}

impl Default for Project {
    fn default() -> Self {
        Project::new()
    }
}

impl Project {
    pub fn new() -> Self {
        let mut p = Project { width: 1920, height: 1080, fps: 30.0, background: [0, 0, 0], frame_set: false, media: Vec::new(), tracks: Vec::new(), next_id: 1 };
        p.add_track(TrackKind::Video);
        p.add_track(TrackKind::Video);
        p.add_track(TrackKind::Audio);
        p.add_track(TrackKind::Audio);
        p
    }

    pub fn alloc(&mut self) -> Id {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn media(&self, id: Id) -> Option<&Media> {
        self.media.iter().find(|m| m.id == id)
    }

    pub fn clip_media(&self, c: &Clip) -> Option<&Media> {
        c.media_id().and_then(|id| self.media(id))
    }

    /// The end of the last clip.
    pub fn duration(&self) -> f64 {
        self.tracks.iter().flat_map(|t| t.clips.iter().map(Clip::end)).fold(0.0, f64::max)
    }

    pub fn frame_dur(&self) -> f64 {
        1.0 / self.fps
    }

    /// `t` moved onto the nearest frame.
    pub fn snap_frame(&self, t: f64) -> f64 {
        (t * self.fps).round() / self.fps
    }

    /// (track index, clip index) of the clip with this id.
    pub fn find(&self, id: Id) -> Option<(usize, usize)> {
        self.tracks.iter().enumerate().find_map(|(ti, t)| t.clips.iter().position(|c| c.id == id).map(|ci| (ti, ci)))
    }

    pub fn clip(&self, id: Id) -> Option<&Clip> {
        self.find(id).map(|(t, c)| &self.tracks[t].clips[c])
    }

    pub fn clip_mut(&mut self, id: Id) -> Option<&mut Clip> {
        self.find(id).map(|(t, c)| &mut self.tracks[t].clips[c])
    }

    /// Adds a track at the bottom of its kind's group, named V1, V2… / A1, A2…
    /// (video counted from the bottom up, as drawn).
    pub fn add_track(&mut self, kind: TrackKind) -> usize {
        let id = self.alloc();
        let track = Track { id, kind, name: String::new(), muted: false, hidden: false, locked: false, volume: 1.0, clips: Vec::new() };
        let at = match kind {
            // A new video track goes on top.
            TrackKind::Video => 0,
            TrackKind::Audio => self.tracks.len(),
        };
        self.tracks.insert(at, track);
        self.rename_tracks();
        at
    }

    pub fn rename_tracks(&mut self) {
        let nv = self.tracks.iter().filter(|t| t.kind == TrackKind::Video).count();
        let (mut v, mut a) = (nv, 0);
        for t in &mut self.tracks {
            match t.kind {
                TrackKind::Video => {
                    t.name = format!("V{v}");
                    v -= 1;
                }
                TrackKind::Audio => {
                    a += 1;
                    t.name = format!("A{a}");
                }
            }
        }
    }

    /// Video tracks bottom to top: the order they are drawn in.
    pub fn video_tracks_drawn(&self) -> impl Iterator<Item = &Track> {
        self.tracks.iter().rev().filter(|t| t.kind == TrackKind::Video)
    }
}

impl Track {
    pub fn sort(&mut self) {
        self.clips.sort_by(|a, b| a.start.total_cmp(&b.start));
    }

    /// The clip under time `t`.
    pub fn clip_at(&self, t: f64) -> Option<usize> {
        self.clips.iter().position(|c| c.start <= t && t < c.end())
    }

    /// Whether [s, e) holds no clip but `except`.
    pub fn is_free(&self, s: f64, e: f64, except: Option<Id>) -> bool {
        const EPS: f64 = 1e-6;
        self.clips.iter().all(|c| Some(c.id) == except || c.end() <= s + EPS || c.start >= e - EPS)
    }
}

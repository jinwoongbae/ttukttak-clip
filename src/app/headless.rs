//! Projects without a window: opening, drawing frames, a sheet of frames to
//! look over, and exporting. The command line and the MCP server both work
//! through these.

use std::path::{Path, PathBuf};

use tiny_skia::{Color, Pixmap, PixmapPaint, Transform};

use crate::entities::media::{self, Decoders, api::probe};
use crate::entities::project::{api, model::Project};
use crate::entities::render::compose;
use crate::features::export::model::{self as export, Encoder};

/// A project file, or a media file put alone on a new project.
pub fn open_any(path: &Path) -> Result<Project, String> {
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case(api::EXT)) {
        return api::load(path);
    }
    let mut p = Project::new();
    let id = p.add_media(probe::probe(path)?);
    p.place_media(id, 0.0, None);
    Ok(p)
}

/// The frame at `t`, `w` pixels wide (the project's own width when 0).
pub fn frame(p: &Project, dec: &mut Decoders, t: f64, w: u32) -> Pixmap {
    let w = if w == 0 { p.width } else { w }.max(2);
    let h = ((w as f64 * p.height as f64 / p.width as f64).round() as u32).max(2);
    compose::render(p, dec, t, w, h)
}

/// The times of `n` frames spread over the project (the middle of each part).
pub fn spread(p: &Project, n: usize) -> Vec<f64> {
    let d = p.duration();
    let n = n.max(1);
    (0..n).map(|i| ((i as f64 + 0.5) * d / n as f64 * 1000.0).round() / 1000.0).collect()
}

/// Frames at `times` side by side in rows of `cols`, each `w` wide, with a
/// thin gap: one picture to look a whole edit over.
pub fn sheet(p: &Project, times: &[f64], w: u32, cols: usize) -> Result<Pixmap, String> {
    let mut dec = Decoders::default();
    let frames: Vec<Pixmap> = times.iter().map(|&t| frame(p, &mut dec, t, w)).collect();
    let (fw, fh) = frames.first().map(|f| (f.width(), f.height())).ok_or("보여 줄 시간이 없습니다")?;
    let cols = cols.clamp(1, frames.len());
    let rows = frames.len().div_ceil(cols);
    const GAP: u32 = 4;
    let mut out = Pixmap::new(cols as u32 * (fw + GAP) + GAP, rows as u32 * (fh + GAP) + GAP).ok_or("그림이 너무 큽니다")?;
    out.fill(Color::from_rgba8(40, 40, 46, 255));
    for (i, f) in frames.iter().enumerate() {
        let (x, y) = ((i % cols) as u32 * (fw + GAP) + GAP, (i / cols) as u32 * (fh + GAP) + GAP);
        out.draw_pixmap(x as i32, y as i32, f.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
    }
    Ok(out)
}

pub fn encoder(name: &str) -> Result<Encoder, String> {
    Ok(match name {
        "cpu" => Encoder::Cpu,
        "nvidia" => Encoder::Nvidia,
        "amd" => Encoder::Amd,
        "intel" => Encoder::Intel,
        _ => return Err(format!("인코더는 cpu, nvidia, amd, intel: {name}")),
    })
}

/// Writes the mp4. `quality` 18 is close to the original, 23 the usual, 28 small.
pub fn export(p: &Project, out: &Path, encoder: Encoder, quality: u8, width: Option<u32>, on_progress: impl Fn(u64, u64)) -> Result<String, String> {
    if let Some(dir) = out.parent().filter(|d| !d.as_os_str().is_empty())
        && !dir.is_dir()
    {
        return Err(format!("폴더가 없습니다: {}", dir.display()));
    }
    let (w, h) = match width {
        Some(w) => (w & !1, ((w as f64 * p.height as f64 / p.width as f64).round() as u32) & !1),
        None => (p.width, p.height),
    };
    let audio = media::load_audio(p);
    let s = export::Settings { out: PathBuf::from(out), width: w, height: h, quality: quality.min(51), encoder };
    let start = std::time::Instant::now();
    export::run_blocking(p, &audio, &s, on_progress)?;
    Ok(format!("저장: {} ({w}x{h}, {:.1}초 영상, {:.1}초 걸림)", out.display(), p.duration(), start.elapsed().as_secs_f64()))
}

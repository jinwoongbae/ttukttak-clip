//! A file's small pictures, side by side in one texture.

use eframe::egui::{self, Rect, TextureHandle, pos2};

pub struct Strip {
    pub tex: TextureHandle,
    /// How many pictures, each `w`×`h`.
    pub n: usize,
    pub w: u32,
    pub h: u32,
}

impl Strip {
    /// From pictures all the same size (RGBA).
    pub fn new(ctx: &egui::Context, name: &str, frames: &[(u32, u32, &[u8])]) -> Option<Strip> {
        let &(w, h, _) = frames.first()?;
        let n = frames.len();
        let mut rgba = vec![0u8; (w as usize * n) * h as usize * 4];
        for (i, (_, _, d)) in frames.iter().enumerate() {
            for y in 0..h as usize {
                let src = &d[y * w as usize * 4..(y + 1) * w as usize * 4];
                let at = (y * w as usize * n + i * w as usize) * 4;
                rgba[at..at + w as usize * 4].copy_from_slice(src);
            }
        }
        let img = egui::ColorImage::from_rgba_premultiplied([w as usize * n, h as usize], &rgba);
        let tex = ctx.load_texture(name, img, egui::TextureOptions::LINEAR);
        Some(Strip { tex, n, w, h })
    }

    /// Where picture `i` sits in the texture.
    pub fn uv(&self, i: usize) -> Rect {
        let i = i.min(self.n - 1) as f32;
        let n = self.n as f32;
        Rect::from_min_max(pos2(i / n, 0.0), pos2((i + 1.0) / n, 1.0))
    }

    pub fn aspect(&self) -> f32 {
        self.w as f32 / self.h.max(1) as f32
    }
}

/// A library file (its media id) being dragged towards the timeline.
#[derive(Clone, Copy)]
pub struct MediaDrag(pub u64);

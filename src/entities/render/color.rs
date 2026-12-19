//! 밝기·대비·채도·색온도 on a picture.

use crate::entities::media::api::video::Frame;

#[derive(Clone, Copy, PartialEq)]
pub struct Grade {
    pub brightness: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub temperature: f32,
}

impl Grade {
    pub fn is_identity(&self) -> bool {
        self.brightness == 0.0 && self.contrast == 0.0 && self.saturation == 0.0 && self.temperature == 0.0
    }

    /// One table per channel for brightness, contrast and warmth.
    fn luts(&self) -> [[u8; 256]; 3] {
        // Contrast: -1 flattens to grey, +1 doubles the spread (and more past that).
        let c = if self.contrast >= 0.0 { 1.0 + self.contrast * 1.5 } else { 1.0 + self.contrast };
        let b = self.brightness * 110.0;
        let warm = [self.temperature * 28.0, self.temperature * 6.0, -self.temperature * 28.0];
        let mut l = [[0u8; 256]; 3];
        for (ch, lut) in l.iter_mut().enumerate() {
            for (i, v) in lut.iter_mut().enumerate() {
                let x = (i as f32 - 128.0) * c + 128.0 + b + warm[ch];
                *v = x.round().clamp(0.0, 255.0) as u8;
            }
        }
        l
    }
}

/// A graded copy. Works on premultiplied pixels by grading the colour under
/// the alpha (pictures with see-through parts keep their edges).
pub fn grade(f: &Frame, g: &Grade) -> Frame {
    let l = g.luts();
    let sat = 1.0 + g.saturation;
    let mut out = f.data.clone();
    for px in out.as_chunks_mut::<4>().0 {
        let a = px[3];
        if a == 0 {
            continue;
        }
        let un = |c: u8| if a == 255 { c } else { ((c as u16 * 255 + a as u16 / 2) / a as u16).min(255) as u8 };
        let mut r = l[0][un(px[0]) as usize] as f32;
        let mut gg = l[1][un(px[1]) as usize] as f32;
        let mut b = l[2][un(px[2]) as usize] as f32;
        if sat != 1.0 {
            let y = 0.299 * r + 0.587 * gg + 0.114 * b;
            r = y + (r - y) * sat;
            gg = y + (gg - y) * sat;
            b = y + (b - y) * sat;
        }
        let pm = |v: f32| (v.clamp(0.0, 255.0) * a as f32 / 255.0).round() as u8;
        px[0] = pm(r);
        px[1] = pm(gg);
        px[2] = pm(b);
    }
    Frame { w: f.w, h: f.h, data: out }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grading_moves_colours_the_right_way() {
        let f = Frame { w: 1, h: 1, data: vec![200, 100, 50, 255] };
        let same = grade(&f, &Grade { brightness: 0.0, contrast: 0.0, saturation: 0.0, temperature: 0.0 });
        assert_eq!(same.data, f.data);
        let grey = grade(&f, &Grade { brightness: 0.0, contrast: 0.0, saturation: -1.0, temperature: 0.0 });
        assert!(grey.data[0].abs_diff(grey.data[2]) <= 1);
        let bright = grade(&f, &Grade { brightness: 0.5, contrast: 0.0, saturation: 0.0, temperature: 0.0 });
        assert!(bright.data[1] > 100);
        let warm = grade(&f, &Grade { brightness: 0.0, contrast: 0.0, saturation: 0.0, temperature: 1.0 });
        assert!(warm.data[0] > 200 && warm.data[2] < 50);
    }
}

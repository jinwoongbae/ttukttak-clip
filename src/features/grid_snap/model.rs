//! Snapping what is dragged in the preview to a grid on the frame: its
//! edges and centre land on the grid's lines when they come near.

/// The grid, and whether things snap to it. A setting of the program, not
/// of the project.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    pub snap: bool,
    /// Draw the lines over the preview.
    pub show: bool,
    /// Cells across and down.
    pub div: u32,
}

impl Default for Grid {
    fn default() -> Self {
        Grid { snap: true, show: false, div: 4 }
    }
}

pub const DIVISIONS: [(u32, &str); 5] = [(2, "2칸 (가운데만)"), (3, "3칸 (삼등분)"), (4, "4칸"), (6, "6칸"), (8, "8칸")];

impl Grid {
    /// The lines across one side `len` long: both edges, and each division.
    pub fn lines(&self, len: f32) -> Vec<f32> {
        let n = self.div.max(1);
        (0..=n).map(|i| len * i as f32 / n as f32).collect()
    }
}

/// Where a box from `lo` to `hi` (one direction) should move by, so that
/// its start, centre or end sits on the nearest line within `reach`.
/// Returns the shift and the line it snapped to.
pub fn snap_1d(lo: f32, hi: f32, lines: &[f32], reach: f32) -> Option<(f32, f32)> {
    let mid = (lo + hi) / 2.0;
    let mut best: Option<(f32, f32)> = None;
    for &l in lines {
        for a in [lo, mid, hi] {
            let d = l - a;
            if d.abs() <= reach && best.is_none_or(|b| d.abs() < b.0.abs()) {
                best = Some((d, l));
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snaps_the_nearest_edge_or_centre() {
        let g = Grid { div: 4, ..Default::default() };
        let lines = g.lines(1920.0);
        assert_eq!(lines, vec![0.0, 480.0, 960.0, 1440.0, 1920.0]);
        // Centre at 955: moves 5 to the middle line.
        assert_eq!(snap_1d(855.0, 1055.0, &lines, 10.0), Some((5.0, 960.0)));
        // Left edge 3 past the left side.
        assert_eq!(snap_1d(3.0, 300.0, &lines, 10.0), Some((-3.0, 0.0)));
        // Nothing near.
        assert_eq!(snap_1d(100.0, 200.0, &lines, 10.0), None);
    }
}

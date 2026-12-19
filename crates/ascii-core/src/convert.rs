//! Image to glyph grid: area-average each cell, luma picks the glyph, the average color
//! colors it.

use crate::frame::RgbaFrame;
use crate::grid::{Cell, Grid, GridSize, Rgb};

/// Glyphs ordered from empty to dense.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ramp(Vec<u8>);

impl Ramp {
    pub const CLASSIC: &'static str = " .:-=+*#%@";
    pub const DETAILED: &'static str = " .'`^\",:;Il!i><~+_-?][}{1)(|/tfjrxnuvczXYUJCLQ0OZmwqpdbkhao*#MW&8%B@$";

    /// Keeps printable ASCII only; an input with none of it falls back to `CLASSIC`.
    pub fn new(glyphs: &str) -> Self {
        let bytes: Vec<u8> = glyphs.bytes().filter(|b| (0x20..0x7f).contains(b)).collect();
        if bytes.len() < 2 {
            return Self(Self::CLASSIC.as_bytes().to_vec());
        }
        Self(bytes)
    }

    /// The glyph for a brightness level in 0..=1 (clamped).
    pub fn glyph(&self, level: f32) -> u8 {
        let last = self.0.len() - 1;
        let i = (level.clamp(0.0, 1.0) * last as f32).round() as usize;
        self.0[i.min(last)]
    }

    pub fn glyphs(&self) -> &[u8] {
        &self.0
    }
}

impl Default for Ramp {
    fn default() -> Self {
        Self::new(Self::DETAILED)
    }
}

/// Fits `frame` to cover `size` (crops the overflow, keeps aspect) and averages each cell.
/// `cell_aspect` is cell height / width in pixels, because glyph cells are not square.
pub fn convert(frame: &RgbaFrame, size: GridSize, cell_aspect: f32) -> Grid {
    let mut grid = Grid::new(size);
    if size.is_empty() {
        return grid;
    }
    let (fw, fh) = (frame.width() as f32, frame.height() as f32);
    // Grid area in "pixel" units, so the crop matches what is on screen.
    let (gw, gh) = (size.cols as f32, size.rows as f32 * cell_aspect);
    let scale = (fw / gw).min(fh / gh);
    let (cw, ch) = (scale, scale * cell_aspect);
    let (ox, oy) = ((fw - gw * scale) / 2.0, (fh - gh * scale) / 2.0);
    let data = frame.data();
    let stride = frame.width() as usize * 4;
    // At most 4x4 samples per cell: enough for an average, cheap for 1080p video.
    let steps = 4;
    for row in 0..size.rows {
        for col in 0..size.cols {
            let (x0, y0) = (ox + col as f32 * cw, oy + row as f32 * ch);
            let (mut r, mut g, mut b, mut a) = (0u32, 0u32, 0u32, 0u32);
            for sy in 0..steps {
                for sx in 0..steps {
                    let x = (x0 + (sx as f32 + 0.5) * cw / steps as f32) as usize;
                    let y = (y0 + (sy as f32 + 0.5) * ch / steps as f32) as usize;
                    let x = x.min(frame.width() as usize - 1);
                    let y = y.min(frame.height() as usize - 1);
                    let i = y * stride + x * 4;
                    let alpha = data[i + 3] as u32;
                    r += data[i] as u32 * alpha;
                    g += data[i + 1] as u32 * alpha;
                    b += data[i + 2] as u32 * alpha;
                    a += alpha;
                }
            }
            let n = (steps * steps) as u32;
            let avg = |sum: u32| sum.checked_div(a).unwrap_or(0) as u8;
            let color = Rgb(avg(r), avg(g), avg(b));
            // Transparent pixels read as black: premultiply the level by coverage.
            let level = color.luma() * (a as f32 / (n * 255) as f32);
            grid.set(col, row, Cell { level, color });
        }
    }
    grid
}

/// Auto-contrast: maps the 2nd..98th percentile of levels to 0..1, so a low-contrast image
/// still uses the whole glyph ramp. A flat image is left as it is.
pub fn stretch(grid: &mut Grid) {
    let mut levels: Vec<f32> = grid.cells().iter().map(|c| c.level).collect();
    if levels.len() < 2 {
        return;
    }
    let n = levels.len() - 1;
    let lo = *levels.select_nth_unstable_by(n * 2 / 100, f32::total_cmp).1;
    let hi = *levels.select_nth_unstable_by(n * 98 / 100, f32::total_cmp).1;
    if hi - lo < 0.05 {
        return;
    }
    for c in grid.cells_mut() {
        c.level = ((c.level - lo) / (hi - lo)).clamp(0.0, 1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(w: u32, h: u32, px: [u8; 4]) -> RgbaFrame {
        RgbaFrame::new(w, h, px.repeat((w * h) as usize)).unwrap()
    }

    #[test]
    fn ramp_maps_ends_to_first_and_last_glyph() {
        let r = Ramp::new(Ramp::CLASSIC);
        assert_eq!(r.glyph(0.0), b' ');
        assert_eq!(r.glyph(1.0), b'@');
        assert_eq!(r.glyph(7.0), b'@');
        assert_eq!(r.glyph(-1.0), b' ');
    }

    #[test]
    fn ramp_rejects_non_printable_input() {
        assert_eq!(Ramp::new("\n\t").glyphs(), Ramp::CLASSIC.as_bytes());
    }

    #[test]
    fn white_image_gives_full_level_white_cells() {
        let g = convert(&solid(64, 64, [255, 255, 255, 255]), GridSize { cols: 8, rows: 4 }, 2.0);
        assert!(g.cells().iter().all(|c| (c.level - 1.0).abs() < 1e-3 && c.color == Rgb(255, 255, 255)));
    }

    #[test]
    fn transparent_image_gives_empty_cells() {
        let g = convert(&solid(16, 16, [255, 0, 0, 0]), GridSize { cols: 4, rows: 2 }, 2.0);
        assert!(g.cells().iter().all(|c| c.level == 0.0));
    }

    #[test]
    fn left_half_red_right_half_blue_keeps_sides() {
        let (w, h) = (64u32, 32u32);
        let mut data = Vec::new();
        for _y in 0..h {
            for x in 0..w {
                data.extend_from_slice(if x < w / 2 { &[255, 0, 0, 255] } else { &[0, 0, 255, 255] });
            }
        }
        let g = convert(&RgbaFrame::new(w, h, data).unwrap(), GridSize { cols: 8, rows: 2 }, 2.0);
        assert_eq!(g.get(0, 0).unwrap().color, Rgb(255, 0, 0));
        assert_eq!(g.get(7, 1).unwrap().color, Rgb(0, 0, 255));
    }

    #[test]
    fn stretch_spreads_a_narrow_range_and_keeps_flat_images() {
        let mut g = Grid::new(GridSize { cols: 100, rows: 1 });
        for (i, c) in g.cells_mut().iter_mut().enumerate() {
            c.level = 0.4 + 0.2 * i as f32 / 99.0;
        }
        stretch(&mut g);
        assert!(g.cells()[0].level < 0.02 && g.cells()[99].level > 0.98);
        let mut flat = Grid::new(GridSize { cols: 10, rows: 1 });
        for c in flat.cells_mut() {
            c.level = 0.5;
        }
        stretch(&mut flat);
        assert!(flat.cells().iter().all(|c| c.level == 0.5));
    }

    #[test]
    fn bad_frame_length_is_an_error() {
        assert!(matches!(RgbaFrame::new(2, 2, vec![0; 3]), Err(crate::FrameError::BadLength { .. })));
        assert_eq!(RgbaFrame::new(0, 2, vec![]), Err(crate::FrameError::Empty));
    }
}

//! The tone pipeline shared by every render mode: source level → brightness, contrast and
//! vignette → tone curve → noise field → background dots and inverse. Also the edge map
//! that Dot Cross draws its crosses from.

use crate::grid::GridSize;
use crate::style::Ink;

/// Dot Cross tone glyphs, dark to light. Five glyphs match five dither steps.
pub const DOT_RAMP: &str = " .:oO";
/// Dot Cross draws a cross where the edge strength (0..=1) passes this.
const EDGE_MIN: f32 = 0.2;

/// Per-frame buffers, kept between frames so a frame allocates nothing.
#[derive(Default)]
pub struct Toner {
    noise: Vec<f32>,
    coarse: Vec<f32>,
    edges: Vec<f32>,
}

impl Toner {
    /// Samples the noise field for this frame. Features are `scale` cells wide, so it is
    /// sampled every `scale / 12` cells and interpolated between: same look, far fewer samples.
    pub fn prepare(&mut self, ink: &Ink, size: GridSize, aspect: f32, t: f32) {
        if !ink.noise.is_on() {
            self.noise.clear();
            return;
        }
        let (w, h) = (size.cols as usize, size.rows as usize);
        let step = (ink.noise.scale / 12.0).floor().clamp(1.0, 16.0) as usize;
        let (gw, gh) = (w.div_ceil(step) + 1, h.div_ceil(step) + 1);
        self.coarse.clear();
        for gy in 0..gh {
            for gx in 0..gw {
                let (col, row) = ((gx * step) as f32 + 0.5, (gy * step) as f32 + 0.5);
                self.coarse.push(ink.noise.factor(col, row, aspect, t));
            }
        }
        self.noise.resize(w * h, 1.0);
        let inv = 1.0 / step as f32;
        for y in 0..h {
            let (gy, fy) = (y / step, (y % step) as f32 * inv);
            for x in 0..w {
                let (gx, fx) = (x / step, (x % step) as f32 * inv);
                let at = |dx: usize, dy: usize| self.coarse[(gy + dy) * gw + gx + dx];
                let top = at(0, 0) + (at(1, 0) - at(0, 0)) * fx;
                let bottom = at(0, 1) + (at(1, 1) - at(0, 1)) * fx;
                self.noise[y * w + x] = top + (bottom - top) * fy;
            }
        }
    }

    /// The final tone (0..=1) of a level in cell `cell` at (col, row), which may be a
    /// sub-pixel position in cell units.
    pub fn tone(&self, ink: &Ink, level: f32, cell: usize, col: f32, row: f32, size: GridSize) -> f32 {
        let u = col / size.cols as f32 * 2.0 - 1.0;
        let v = row / size.rows as f32 * 2.0 - 1.0;
        // The noise multiplies after the bg floor, so it also moves the dots in empty areas:
        // the field covers the whole screen, not only the lit parts of the picture.
        let mut t = ink.grade.floor(ink.tone(ink.grade.adjust(level, u, v)));
        if let Some(f) = self.noise.get(cell) {
            t *= f;
        }
        ink.grade.invert(t.clamp(0.0, 1.0))
    }

    /// Edge strength per cell (Sobel on `tones`, 0..=1).
    pub fn find_edges(&mut self, tones: &[f32], size: GridSize) {
        let (w, h) = (size.cols as usize, size.rows as usize);
        self.edges.resize(w * h, 0.0);
        let at = |x: isize, y: isize| {
            let (x, y) = (x.clamp(0, w as isize - 1) as usize, y.clamp(0, h as isize - 1) as usize);
            tones[y * w + x]
        };
        for y in 0..h as isize {
            for x in 0..w as isize {
                let gx = at(x + 1, y - 1) + 2.0 * at(x + 1, y) + at(x + 1, y + 1)
                    - at(x - 1, y - 1)
                    - 2.0 * at(x - 1, y)
                    - at(x - 1, y + 1);
                let gy = at(x - 1, y + 1) + 2.0 * at(x, y + 1) + at(x + 1, y + 1)
                    - at(x - 1, y - 1)
                    - 2.0 * at(x, y - 1)
                    - at(x + 1, y - 1);
                self.edges[y as usize * w + x as usize] = ((gx * gx + gy * gy).sqrt() / 4.0).min(1.0);
            }
        }
    }

    /// The Dot Cross cross for cell `i`, if its edge is strong enough.
    pub fn cross(&self, i: usize) -> Option<u8> {
        match self.edges.get(i).copied().unwrap_or(0.0) {
            e if e < EDGE_MIN => None,
            e if e < 0.4 => Some(b'+'),
            e if e < 0.6 => Some(b'x'),
            _ => Some(b'X'),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::Grade;

    const SIZE: GridSize = GridSize { cols: 10, rows: 4 };

    #[test]
    fn neutral_ink_keeps_the_tone_curve() {
        let ink = Ink::default();
        let t = Toner::default();
        assert!((t.tone(&ink, 0.4, 0, 3.0, 2.0, SIZE) - ink.tone(0.4)).abs() < 1e-6);
    }

    #[test]
    fn grade_lifts_the_floor_and_contrast_spreads_tones() {
        let t = Toner::default();
        let bg = Ink { grade: Grade { bg_dither: 0.2, ..Grade::default() }, ..Ink::default() };
        assert!((t.tone(&bg, 0.0, 0, 5.0, 2.0, SIZE) - 0.1).abs() < 1e-6, "empty areas get a floor");
        let hard = Ink { grade: Grade { contrast: 2.0, ..Grade::default() }, ..Ink::default() };
        assert!(t.tone(&hard, 0.7, 0, 5.0, 2.0, SIZE) > 0.85);
        assert!(t.tone(&hard, 0.3, 0, 5.0, 2.0, SIZE) < 0.15);
        let vig = Ink { grade: Grade { vignette: 1.0, ..Grade::default() }, ..Ink::default() };
        assert!(t.tone(&vig, 0.8, 0, 0.0, 0.0, SIZE) < t.tone(&vig, 0.8, 0, 5.0, 2.0, SIZE), "corners darker");
    }

    #[test]
    fn edges_mark_a_step_and_crosses_follow_strength() {
        let tones: Vec<f32> = (0..SIZE.len()).map(|i| if i % 10 < 5 { 0.0 } else { 1.0 }).collect();
        let mut t = Toner::default();
        t.find_edges(&tones, SIZE);
        assert_eq!(t.cross(10 + 1), None, "flat area");
        assert_eq!(t.cross(10 + 5), Some(b'X'), "hard edge");
    }

    #[test]
    fn noise_moves_the_bg_dots_in_empty_areas() {
        let mut ink = Ink { noise: crate::noise::NoiseField { strength: 0.6, ..Default::default() }, ..Ink::default() };
        ink.grade.bg_dither = 0.2;
        let size = GridSize { cols: 40, rows: 10 };
        let mut t = Toner::default();
        t.prepare(&ink, size, 2.0, 1.0);
        let tones: Vec<f32> =
            (0..size.len()).map(|i| t.tone(&ink, 0.0, i, (i % 40) as f32, (i / 40) as f32, size)).collect();
        let (lo, hi) = tones.iter().fold((1.0f32, 0.0f32), |(a, b), &x| (a.min(x), b.max(x)));
        assert!(hi - lo > 0.03, "black area should vary with the noise: {lo}..{hi}");
    }

    #[test]
    fn coarse_noise_matches_direct_sampling() {
        let ink = Ink {
            noise: crate::noise::NoiseField { strength: 0.6, scale: 58.0, ..Default::default() },
            ..Ink::default()
        };
        let size = GridSize { cols: 90, rows: 30 };
        let mut t = Toner::default();
        t.prepare(&ink, size, 2.0, 3.0);
        let worst = (0..size.len())
            .map(|i| {
                let (c, r) = ((i % 90) as f32 + 0.5, (i / 90) as f32 + 0.5);
                (t.noise[i] - ink.noise.factor(c, r, 2.0, 3.0)).abs()
            })
            .fold(0.0f32, f32::max);
        assert!(worst < 0.06, "interpolation error {worst}");
    }
}

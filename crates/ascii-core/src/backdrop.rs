//! The solid block behind each lit cell. Three rules, in order:
//! 1. Its color is a blurred copy of the glyph colors around it.
//! 2. It is capped below the cell's own glyph, so a block never outshines its character.
//! 3. Neighboring blocks differ by at most `MAX_STEP` per channel (empty cells count as
//!    black), so where rule 2 cuts a block down, the blocks around it ease down to meet
//!    it instead of leaving a hard edge.

use crate::grid::{GridSize, Rgb};
use crate::scene::Glyph;

/// A block is at most this fraction of its own glyph's color, per channel.
pub const BLOCK_CAP: f32 = 0.8;

/// The largest color change between two neighboring blocks, per channel (0..=255).
pub const MAX_STEP: f32 = 28.0;

/// 1-4-6-4-1: a radius-2 Gaussian, applied across then down.
const KERNEL: [f32; 5] = [1.0, 4.0, 6.0, 4.0, 1.0];

/// Reusable buffers for the blur, so a frame allocates nothing.
#[derive(Default)]
pub struct Backdrop {
    a: Vec<[f32; 3]>,
    b: Vec<[f32; 3]>,
}

impl Backdrop {
    /// Sets `out[i].bg` for every cell with a non-black `ground[i]` (the glyph color before
    /// pointer glow; black for empty cells, text and particles). `strength` is 0..=1.
    ///
    /// `glow` (0..=1) also lets the blurred color spill into empty cells as a soft halo
    /// around shapes; it follows the same step limit, so it fades out smoothly.
    pub fn fill(&mut self, ground: &[Rgb], size: GridSize, strength: f32, glow: f32, out: &mut [Glyph]) {
        let k = strength.clamp(0.0, 1.0);
        let halo = (glow.clamp(0.0, 1.0) * 3.0).min(1.0);
        if k <= 0.0 && halo <= 0.0 {
            return;
        }
        let (w, h) = (size.cols as usize, size.rows as usize);
        self.a.clear();
        self.a.extend(ground.iter().map(|c| [f32::from(c.0), f32::from(c.1), f32::from(c.2)]));
        self.b.resize(self.a.len(), [0.0; 3]);
        // Empty neighbors count as black, so blocks fade out toward the edge of a shape.
        blur(&self.a, &mut self.b, w, h, 1, 0);
        blur(&self.b, &mut self.a, w, h, w, 1);
        for (v, c) in self.a.iter_mut().zip(ground) {
            let own = [f32::from(c.0), f32::from(c.1), f32::from(c.2)];
            let lit = *c != Rgb::default();
            for ch in 0..3 {
                v[ch] = if lit { (v[ch] * k.max(halo)).min(own[ch] * BLOCK_CAP) } else { v[ch] * halo };
            }
        }
        ease(&mut self.a, w, h);
        for (i, g) in out.iter_mut().enumerate().take(ground.len()) {
            if ground[i] == Rgb::default() && halo <= 0.0 {
                continue;
            }
            let [r, gg, b] = self.a[i];
            g.bg = Rgb(r as u8, gg as u8, b as u8);
        }
    }
}

/// Lowers values until every two neighbors (8-connected) differ by at most `MAX_STEP`.
/// Only lowers, so the caps hold. Two sweeps (forward, then backward) settle it.
fn ease(v: &mut [[f32; 3]], w: usize, h: usize) {
    let near = |v: &mut [[f32; 3]], i: usize, j: usize| {
        for c in 0..3 {
            v[i][c] = v[i][c].min(v[j][c] + MAX_STEP);
        }
    };
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if x > 0 {
                near(v, i, i - 1);
            }
            if y > 0 {
                near(v, i, i - w);
                if x > 0 {
                    near(v, i, i - w - 1);
                }
                if x + 1 < w {
                    near(v, i, i - w + 1);
                }
            }
        }
    }
    for y in (0..h).rev() {
        for x in (0..w).rev() {
            let i = y * w + x;
            if x + 1 < w {
                near(v, i, i + 1);
            }
            if y + 1 < h {
                near(v, i, i + w);
                if x + 1 < w {
                    near(v, i, i + w + 1);
                }
                if x > 0 {
                    near(v, i, i + w - 1);
                }
            }
        }
    }
}

/// One blur pass along a line: `step` is 1 across a row, `w` down a column. `axis` 0
/// walks x, 1 walks y. Edge weights are renormalized, so the border does not darken.
fn blur(src: &[[f32; 3]], dst: &mut [[f32; 3]], w: usize, h: usize, step: usize, axis: usize) {
    let len = if axis == 0 { w } else { h };
    for (i, d) in dst.iter_mut().enumerate().take(w * h) {
        let pos = if axis == 0 { i % w } else { i / w };
        let (mut acc, mut sum) = ([0.0f32; 3], 0.0);
        for (t, &kw) in KERNEL.iter().enumerate() {
            let p = pos as isize + t as isize - 2;
            if p < 0 || p >= len as isize {
                continue;
            }
            let j = (i as isize + (t as isize - 2) * step as isize) as usize;
            for c in 0..3 {
                acc[c] += src[j][c] * kw;
            }
            sum += kw;
        }
        *d = acc.map(|v| v / sum);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: GridSize = GridSize { cols: 12, rows: 4 };

    fn run(ground: &[Rgb], k: f32) -> Vec<Rgb> {
        let mut out = vec![Glyph::default(); ground.len()];
        Backdrop::default().fill(ground, SIZE, k, 0.0, &mut out);
        out.iter().map(|g| g.bg).collect()
    }

    #[test]
    fn a_block_never_outshines_its_glyph() {
        let ground = vec![Rgb(200, 100, 40); SIZE.len()];
        for bg in run(&ground, 1.0) {
            assert!(bg.0 <= 160 && bg.1 <= 80 && bg.2 <= 32, "{bg:?}");
        }
        let mid = run(&ground, 0.5)[SIZE.cols as usize + 5];
        assert_eq!(mid, Rgb(100, 50, 20), "half strength in a flat area");
    }

    #[test]
    fn blocks_change_gradually_across_an_edge_and_skip_empty_cells() {
        // Left half bright, right half dim: neighboring blocks differ by a fraction only.
        let ground: Vec<Rgb> =
            (0..SIZE.len()).map(|i| if i % 12 < 6 { Rgb(240, 240, 240) } else { Rgb(60, 60, 60) }).collect();
        let bg = run(&ground, 1.0);
        let row: Vec<u8> = bg[12..24].iter().map(|c| c.0).collect();
        for pair in row.windows(2) {
            assert!(f32::from(pair[0].abs_diff(pair[1])) <= MAX_STEP + 1.0, "too sharp a step: {row:?}");
        }
        for (b, g) in bg.iter().zip(&ground) {
            assert!(f32::from(b.0) <= f32::from(g.0) * BLOCK_CAP + 1.0, "brighter than its glyph: {b:?} {g:?}");
        }
        let mut sparse = vec![Rgb::default(); SIZE.len()];
        sparse[5] = Rgb(200, 200, 200);
        let bg = run(&sparse, 1.0);
        assert!(bg[5].0 > 0 && f32::from(bg[5].0) <= MAX_STEP, "a lone cell gets a faint block: {:?}", bg[5]);
        assert!(bg.iter().enumerate().all(|(i, c)| i == 5 || *c == Rgb::default()), "empty cells stay black");
        assert!(run(&ground, 0.0).iter().all(|c| *c == Rgb::default()), "off");
    }

    #[test]
    fn glow_spills_a_fading_halo_into_empty_cells() {
        let mut ground = vec![Rgb::default(); SIZE.len()];
        ground[12 + 5] = Rgb(200, 200, 200);
        let mut out = vec![Glyph::default(); ground.len()];
        Backdrop::default().fill(&ground, SIZE, 0.0, 1.0, &mut out);
        let row: Vec<u8> = out[12..24].iter().map(|g| g.bg.0).collect();
        assert!(row[4] > 0 && row[6] > 0, "neighbors glow: {row:?}");
        assert!(row[0] < row[4], "and fade with distance: {row:?}");
    }
}

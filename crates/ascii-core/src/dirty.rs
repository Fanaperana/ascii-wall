//! Incremental raster: redraws only the cells of a reused frame buffer whose pixels can
//! change. The result is the same, byte for byte, as a full `draw_into` of the same glyphs.
//!
//! The wallpaper double-buffers (Rune hands back the buffer of two frames ago), so the
//! raster remembers, per buffer, the glyphs it last drew into it and diffs against those.
//!
//! A pixel shows its own cell's backdrop and every glyph whose box (offset by up to
//! `REACH` cells) covers it, drawn in row-major order. So when a glyph changes, the cells
//! under its old and new boxes are dirty. A dirty run of cells is cleared and repainted from
//! the glyphs that can reach it, clipped to the run, in the same order as a full draw.

use crate::grid::GridSize;
use crate::raster::{Atlas, Clip, REACH, Target, draw_into, glyph_origin};
use crate::scene::Glyph;

/// Above this share of dirty cells, one full redraw costs less than cell by cell. A dirty
/// cell costs about 3x a cell of a full draw (scattered rows miss the cache), and ripples
/// add neighbor glyphs to repaint: measured break-even at 2560x1600 is near a quarter.
const FULL_SHARE: f32 = 0.25;
/// The quick check compares every this-many-th glyph before the full diff.
const SAMPLE: usize = 16;
/// Buffers remembered: two for a double buffer, one spare for a frame Rune held back.
const SLOTS: usize = 3;

/// How a `Raster::draw` filled the buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Redraw {
    Full,
    /// Only this many cells were repainted.
    Cells(usize),
}

/// What one buffer shows.
struct Slot {
    /// Identity of the buffer: its heap address. A buffer handed back by Rune is one we
    /// filled; a new or reallocated buffer never matches a slot until it is drawn in full.
    addr: usize,
    drawn: Vec<Glyph>,
    size: GridSize,
    /// `footprint` of each glyph in `drawn`, so a neighbor that cannot reach a dirty cell
    /// is skipped by an integer compare. Built only when the cell path needs it: a busy
    /// source that always redraws in full never pays for it.
    boxes: Vec<Area>,
    boxes_stale: bool,
    /// Draw counter at the last use, to drop the oldest slot.
    used: u64,
}

pub struct Raster {
    width: u32,
    height: u32,
    slots: Vec<Slot>,
    dirty: Vec<bool>,
    clock: u64,
}

/// Inclusive cell range `(col0, row0, col1, row1)`.
type Area = (u32, u32, u32, u32);

impl Raster {
    pub fn new(width: u32, height: u32) -> Self {
        Self { width, height, slots: Vec::new(), dirty: Vec::new(), clock: 0 }
    }

    /// Draws `glyphs` into `buf` (`width * height * 4` RGBA8 bytes, resized if needed),
    /// repainting only what changed since this raster last drew into the same buffer.
    pub fn draw(&mut self, buf: &mut Vec<u8>, atlas: &Atlas, size: GridSize, glyphs: &[Glyph]) -> Redraw {
        self.clock += 1;
        let need = self.width as usize * self.height as usize * 4;
        let addr = buf.as_ptr() as usize;
        let known = buf.len() == need && !buf.is_empty();
        let slot = self.slots.iter().position(|s| known && s.addr == addr && s.size == size);
        let Some(at) = slot else { return self.full(buf, atlas, size, glyphs) };
        let mut slot = self.slots.swap_remove(at);
        slot.used = self.clock;
        let result = self.partial(&mut slot, buf, atlas, size, glyphs);
        self.slots.push(slot);
        result
    }

    fn full(&mut self, buf: &mut Vec<u8>, atlas: &Atlas, size: GridSize, glyphs: &[Glyph]) -> Redraw {
        draw_into(buf, self.width, self.height, atlas, size, glyphs);
        let addr = buf.as_ptr() as usize;
        // Reuse the slot of this buffer, or the oldest one, so its glyph vector is recycled.
        let oldest = || (0..self.slots.len()).min_by_key(|&i| self.slots[i].used);
        let at =
            self.slots.iter().position(|s| s.addr == addr).or_else(|| oldest().filter(|_| self.slots.len() >= SLOTS));
        let mut slot = match at {
            Some(i) => self.slots.swap_remove(i),
            None => Slot { addr, drawn: Vec::new(), size, boxes: Vec::new(), boxes_stale: true, used: 0 },
        };
        slot.addr = addr;
        slot.drawn.clear();
        slot.drawn.extend_from_slice(glyphs);
        slot.size = size;
        slot.boxes_stale = true;
        slot.used = self.clock;
        self.slots.push(slot);
        Redraw::Full
    }

    fn partial(
        &mut self,
        slot: &mut Slot,
        buf: &mut Vec<u8>,
        atlas: &Atlas,
        size: GridSize,
        glyphs: &[Glyph],
    ) -> Redraw {
        if glyphs.len() != slot.drawn.len() {
            return self.redraw_slot(slot, buf, atlas, size, glyphs);
        }
        let sampled = glyphs.iter().step_by(SAMPLE).zip(slot.drawn.iter().step_by(SAMPLE));
        let changed = sampled.filter(|(a, b)| a != b).count();
        if changed as f32 > FULL_SHARE * glyphs.len().div_ceil(SAMPLE) as f32 {
            return self.redraw_slot(slot, buf, atlas, size, glyphs);
        }
        let (cw, ch) = atlas.cell();
        let (cw, ch) = (cw as i64, ch as i64);
        if slot.boxes_stale {
            slot.boxes.clear();
            for row in 0..size.rows {
                for col in 0..size.cols {
                    let g = &slot.drawn[(row * size.cols + col) as usize];
                    slot.boxes.push(footprint(col, row, g, cw, ch, size));
                }
            }
            slot.boxes_stale = false;
        }
        self.dirty.clear();
        self.dirty.resize(glyphs.len(), false);
        let mut count = 0usize;
        let limit = (FULL_SHARE * glyphs.len() as f32) as usize;
        // One pass: find changed glyphs, mark their old and new boxes, keep the new box.
        for row in 0..size.rows {
            for col in 0..size.cols {
                let i = (row * size.cols + col) as usize;
                if slot.drawn[i] == glyphs[i] {
                    continue;
                }
                let (old, new) = (slot.boxes[i], footprint(col, row, &glyphs[i], cw, ch, size));
                count += mark(&mut self.dirty, size, old);
                if new != old {
                    count += mark(&mut self.dirty, size, new);
                    slot.boxes[i] = new;
                }
                if count > limit {
                    // The rest of the diff would not change the answer.
                    return self.redraw_slot(slot, buf, atlas, size, glyphs);
                }
            }
        }
        if count > 0 {
            self.repaint(buf, atlas, size, glyphs, &slot.boxes);
            slot.drawn.copy_from_slice(glyphs);
        }
        Redraw::Cells(count)
    }

    /// A full draw into a buffer whose slot is already out of `slots`.
    fn redraw_slot(
        &self,
        slot: &mut Slot,
        buf: &mut Vec<u8>,
        atlas: &Atlas,
        size: GridSize,
        glyphs: &[Glyph],
    ) -> Redraw {
        draw_into(buf, self.width, self.height, atlas, size, glyphs);
        slot.addr = buf.as_ptr() as usize;
        slot.drawn.clear();
        slot.drawn.extend_from_slice(glyphs);
        slot.size = size;
        slot.boxes_stale = true;
        Redraw::Full
    }

    /// Repaints every run of dirty cells.
    fn repaint(&self, buf: &mut [u8], atlas: &Atlas, size: GridSize, glyphs: &[Glyph], boxes: &[Area]) {
        let (cw, ch) = atlas.cell();
        let (cw, ch) = (cw as i64, ch as i64);
        let (w, h) = (self.width as i64, self.height as i64);
        let mut t = Target { rgba: buf, w, atlas };
        for row in 0..size.rows {
            let line = &self.dirty[(row * size.cols) as usize..][..size.cols as usize];
            let mut col = 0;
            // One run of adjacent dirty cells at a time: one clip, wide clears.
            while let Some(start) = line[col..].iter().position(|&d| d).map(|p| p + col) {
                let end = line[start..].iter().position(|&d| !d).map_or(line.len(), |p| p + start) - 1;
                col = end + 1;
                let (start, end) = (start as u32, end as u32);
                let clip = Clip {
                    x0: (start as i64 * cw).min(w),
                    y0: (row as i64 * ch).min(h),
                    x1: ((end as i64 + 1) * cw).min(w),
                    y1: ((row as i64 + 1) * ch).min(h),
                };
                if clip.x0 >= clip.x1 || clip.y0 >= clip.y1 {
                    continue;
                }
                for y in clip.y0..clip.y1 {
                    let base = (y * w * 4) as usize;
                    t.rgba[base + clip.x0 as usize * 4..base + clip.x1 as usize * 4].fill(0);
                }
                for c in start..=end {
                    t.backdrop(c, row, &glyphs[(row * size.cols + c) as usize], clip);
                }
                // Every glyph whose box touches the run, in row-major order like a full draw.
                for r in row.saturating_sub(REACH)..(row + REACH + 1).min(size.rows) {
                    for c in start.saturating_sub(REACH)..(end + REACH + 1).min(size.cols) {
                        let i = (r * size.cols + c) as usize;
                        let (c0, r0, c1, r1) = boxes[i];
                        if c0 <= end && c1 >= start && (r0..=r1).contains(&row) {
                            t.glyph(c, r, &glyphs[i], clip);
                        }
                    }
                }
            }
        }
    }
}

/// Cells a glyph paints, clamped to the grid: its home (the backdrop) and, unless it is a
/// space or sits at home, the box at its offset.
fn footprint(col: u32, row: u32, g: &Glyph, cw: i64, ch: i64, size: GridSize) -> Area {
    let (mut c0, mut r0, mut c1, mut r1) = (col as i64, row as i64, col as i64, row as i64);
    if g.ch != u16::from(b' ') && (g.dx != 0.0 || g.dy != 0.0) {
        let (x0, y0) = glyph_origin(col, row, g, cw, ch);
        c0 = c0.min(x0.div_euclid(cw));
        r0 = r0.min(y0.div_euclid(ch));
        c1 = c1.max((x0 + cw - 1).div_euclid(cw));
        r1 = r1.max((y0 + ch - 1).div_euclid(ch));
    }
    let clamp = |v: i64, n: u32| v.clamp(0, n as i64 - 1) as u32;
    (clamp(c0, size.cols), clamp(r0, size.rows), clamp(c1, size.cols), clamp(r1, size.rows))
}

/// Marks the cells of `area` dirty and returns how many were not dirty before.
fn mark(dirty: &mut [bool], size: GridSize, (c0, r0, c1, r1): Area) -> usize {
    let mut added = 0;
    for row in r0..=r1 {
        for col in c0..=c1 {
            let d = &mut dirty[(row * size.cols + col) as usize];
            added += usize::from(!*d);
            *d = true;
        }
    }
    added
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::Rgb;
    use crate::style::hash;

    fn full(atlas: &Atlas, w: u32, h: u32, size: GridSize, glyphs: &[Glyph]) -> Vec<u8> {
        let mut rgba = Vec::new();
        draw_into(&mut rgba, w, h, atlas, size, glyphs);
        rgba
    }

    /// A pseudo-random glyph: some are spaces, about half are moved, some have a backdrop.
    fn glyph(seed: u32) -> Glyph {
        let r = |salt: u32| hash(seed.wrapping_mul(0x9e37_79b9) ^ salt);
        let shift = |v: f32| if v < 0.5 { 0.0 } else { (v - 0.75) * 6.0 };
        Glyph {
            ch: if r(1) < 0.2 { 32 } else { u16::from(b'#') },
            color: Rgb((r(2) * 255.0) as u8, (r(3) * 255.0) as u8, 90),
            bg: if r(4) < 0.3 { Rgb(40, (r(5) * 80.0) as u8, 10) } else { Rgb::default() },
            dx: shift(r(6)),
            dy: shift(r(7)),
        }
    }

    /// Runs frames through `buffers` buffers in turn, like Rune's double buffer, and checks
    /// each against a full draw.
    fn check_frames(buffers: usize) {
        let atlas = Atlas::solid(3, 4);
        // A partial last column and row, to cover the clipping at the edges.
        let (w, h) = (3 * 20 - 1, 4 * 12 - 2);
        let size = atlas.grid_for(w, h);
        let n = size.len();
        let mut glyphs: Vec<Glyph> = (0..n as u32).map(glyph).collect();
        let mut raster = Raster::new(w, h);
        let mut bufs: Vec<Vec<u8>> = vec![Vec::new(); buffers];
        let mut partial = 0;
        for frame in 0..60u32 {
            // Change a few cells, or (every 10th frame) most of them.
            let changes = if frame % 10 == 9 { n } else { 1 + frame as usize % 7 };
            for k in 0..changes {
                let i = (hash(frame * 131 + k as u32) * n as f32) as usize % n;
                glyphs[i] = glyph(frame * 1000 + k as u32);
            }
            let buf = &mut bufs[frame as usize % buffers];
            let redraw = raster.draw(buf, &atlas, size, &glyphs);
            partial += usize::from(redraw != Redraw::Full);
            assert_eq!(buf, &full(&atlas, w, h, size, &glyphs), "frame {frame}: {redraw:?}");
        }
        assert!(partial > 30, "the cell path ran on {partial} of 60 frames");
    }

    #[test]
    fn matches_a_full_draw_into_one_reused_buffer() {
        check_frames(1);
    }

    #[test]
    fn matches_a_full_draw_through_a_double_buffer() {
        check_frames(2);
    }

    #[test]
    fn a_new_buffer_or_grid_size_draws_in_full() {
        let atlas = Atlas::solid(2, 2);
        let mut raster = Raster::new(8, 8);
        let g = Glyph { ch: u16::from(b'#'), ..Default::default() };
        let mut buf = Vec::new();
        assert_eq!(raster.draw(&mut buf, &atlas, GridSize { cols: 4, rows: 4 }, &[g; 16]), Redraw::Full);
        assert_eq!(raster.draw(&mut buf, &atlas, GridSize { cols: 4, rows: 4 }, &[g; 16]), Redraw::Cells(0));
        assert_eq!(raster.draw(&mut buf, &atlas, GridSize { cols: 2, rows: 2 }, &[g; 4]), Redraw::Full);
        let mut other = vec![7u8; 8 * 8 * 4];
        assert_eq!(raster.draw(&mut other, &atlas, GridSize { cols: 2, rows: 2 }, &[g; 4]), Redraw::Full);
    }
}

//! Draws glyphs into an RGBA8 buffer from a pre-rasterized ASCII atlas.

use crate::grid::{GridSize, Rgb};
use crate::render::{BLOCK_BASE, BRAILLE_BASE, coverage as drawn};
use crate::scene::Glyph;

#[derive(Debug, thiserror::Error)]
pub enum FontError {
    #[error("font could not be parsed: {0}")]
    Parse(&'static str),
}

/// Coverage bitmaps in one fixed cell size (pixels): printable ASCII from the font, then
/// the 16 block and 256 braille glyphs, drawn as shapes (a font may lack them).
pub struct Atlas {
    cell_w: u32,
    cell_h: u32,
    /// Glyph slots, each `cell_w * cell_h` coverage bytes: ASCII 0x20..0x7f, blocks, braille.
    coverage: Vec<u8>,
}

const FIRST: u8 = 0x20;
const COUNT: usize = 95;
const BLOCKS: usize = 16;
const BRAILLE: usize = 256;

/// Appends the drawn block and braille glyphs after the ASCII slots.
fn append_drawn(coverage: &mut Vec<u8>, cw: u32, ch: u32) {
    let codes = (0..BLOCKS as u16).map(|m| BLOCK_BASE + m).chain((0..BRAILLE as u16).map(|m| BRAILLE_BASE + m));
    for code in codes {
        coverage.extend(drawn(code, cw, ch).unwrap_or_else(|| vec![0; (cw * ch) as usize]));
    }
}

impl Atlas {
    /// Rasterizes a monospace font at `px` pixels per em.
    pub fn from_font(bytes: &[u8], px: f32) -> Result<Self, FontError> {
        let font = fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default()).map_err(FontError::Parse)?;
        let lines = font.horizontal_line_metrics(px).ok_or(FontError::Parse("no horizontal metrics"))?;
        let cell_w = font.metrics('M', px).advance_width.ceil().max(1.0) as u32;
        let cell_h = (lines.ascent - lines.descent).ceil().max(1.0) as u32;
        let baseline = lines.ascent.round() as i32;
        let mut coverage = vec![0u8; COUNT * (cell_w * cell_h) as usize];
        for (i, ch) in (FIRST..FIRST + COUNT as u8).enumerate() {
            let (m, bitmap) = font.rasterize(ch as char, px);
            let slot = &mut coverage[i * (cell_w * cell_h) as usize..][..(cell_w * cell_h) as usize];
            let top = baseline - m.height as i32 - m.ymin;
            for y in 0..m.height {
                for x in 0..m.width {
                    let (cx, cy) = (x as i32 + m.xmin, y as i32 + top);
                    if cx < 0 || cy < 0 || cx >= cell_w as i32 || cy >= cell_h as i32 {
                        continue;
                    }
                    slot[(cy as u32 * cell_w + cx as u32) as usize] = bitmap[y * m.width + x];
                }
            }
        }
        append_drawn(&mut coverage, cell_w, cell_h);
        Ok(Self { cell_w, cell_h, coverage })
    }

    /// A test atlas: every glyph except space is a solid block.
    pub fn solid(cell_w: u32, cell_h: u32) -> Self {
        let n = (cell_w * cell_h) as usize;
        let mut coverage = vec![255u8; COUNT * n];
        coverage[..n].fill(0);
        append_drawn(&mut coverage, cell_w, cell_h);
        Self { cell_w, cell_h, coverage }
    }

    pub fn cell(&self) -> (u32, u32) {
        (self.cell_w, self.cell_h)
    }

    /// Cell height / width.
    pub fn aspect(&self) -> f32 {
        self.cell_h as f32 / self.cell_w as f32
    }

    /// How many cells cover `width x height` pixels (partial cells round up).
    pub fn grid_for(&self, width: u32, height: u32) -> GridSize {
        GridSize { cols: width.div_ceil(self.cell_w), rows: height.div_ceil(self.cell_h) }
    }

    fn glyph(&self, code: u16) -> Option<&[u8]> {
        let i = match code {
            c if (BLOCK_BASE..BLOCK_BASE + BLOCKS as u16).contains(&c) => COUNT + usize::from(c - BLOCK_BASE),
            c if (BRAILLE_BASE..BRAILLE_BASE + BRAILLE as u16).contains(&c) => {
                COUNT + BLOCKS + usize::from(c - BRAILLE_BASE)
            }
            c => match u8::try_from(c).ok()?.checked_sub(FIRST)? as usize {
                i if i < COUNT => i,
                _ => return None,
            },
        };
        let n = (self.cell_w * self.cell_h) as usize;
        Some(&self.coverage[i * n..][..n])
    }
}

/// Glyph offsets are clamped to this many cells.
const MAX_SHIFT: f32 = 2.0;

/// An RGBA8 target.
pub struct Canvas {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Canvas {
    pub fn new(width: u32, height: u32) -> Self {
        Self { width, height, rgba: vec![0; width as usize * height as usize * 4] }
    }

    pub fn draw(&mut self, atlas: &Atlas, size: GridSize, glyphs: &[Glyph]) {
        draw_into(&mut self.rgba, self.width, self.height, atlas, size, glyphs);
    }
}

/// Clears `rgba` (`width * height * 4` bytes, resized if needed) to transparent and draws
/// every glyph at its offset, opaque. Single-threaded on purpose: worker threads raised
/// total CPU for a 30 fps wallpaper (measured 0.86 vs 0.71 cores at 2560x1600).
pub fn draw_into(rgba: &mut Vec<u8>, width: u32, height: u32, atlas: &Atlas, size: GridSize, glyphs: &[Glyph]) {
    let (w, h) = (width as usize, height as usize);
    rgba.resize(w * h * 4, 0);
    rgba.fill(0);
    let (cw, ch) = (atlas.cell_w as i64, atlas.cell_h as i64);
    let (wi, hi) = (w as i64, h as i64);
    // Backdrops first, at each cell's home, so displaced glyphs draw over them.
    for row in 0..size.rows {
        for col in 0..size.cols {
            let Some(g) = glyphs.get((row * size.cols + col) as usize) else { continue };
            if g.bg == Rgb::default() {
                continue;
            }
            let (xs, xe) = ((col as i64 * cw).min(wi), ((col as i64 + 1) * cw).min(wi));
            let px = [g.bg.0, g.bg.1, g.bg.2, 255];
            for y in (row as i64 * ch).min(hi)..((row as i64 + 1) * ch).min(hi) {
                let base = (y * wi * 4) as usize;
                for p in rgba[base + xs as usize * 4..base + xe as usize * 4].as_chunks_mut::<4>().0 {
                    *p = px;
                }
            }
        }
    }
    for row in 0..size.rows {
        for col in 0..size.cols {
            let Some(g) = glyphs.get((row * size.cols + col) as usize) else { continue };
            if g.ch == u16::from(b' ') {
                continue;
            }
            let Some(cov) = atlas.glyph(g.ch) else { continue };
            let x0 = col as i64 * cw + (g.dx.clamp(-MAX_SHIFT, MAX_SHIFT) * cw as f32).round() as i64;
            let y0 = row as i64 * ch + (g.dy.clamp(-MAX_SHIFT, MAX_SHIFT) * ch as f32).round() as i64;
            let (xs, xe) = (x0.max(0), (x0 + cw).min(wi));
            let (ys, ye) = (y0.max(0), (y0 + ch).min(hi));
            if xs >= xe || ys >= ye {
                continue;
            }
            let [r, gg, b] = [g.color.0 as u32, g.color.1 as u32, g.color.2 as u32];
            // Over a backdrop the glyph blends by coverage, so a darker glyph shows as a
            // cut-out. Elsewhere max blend: overlapping displaced glyphs never darken.
            let over = g.bg != Rgb::default();
            for y in ys..ye {
                let src = &cov[((y - y0) * cw + (xs - x0)) as usize..][..(xe - xs) as usize];
                let base = (y * wi * 4) as usize;
                let dst = &mut rgba[base + xs as usize * 4..base + xe as usize * 4];
                for (p, &a) in dst.as_chunks_mut::<4>().0.iter_mut().zip(src) {
                    if a == 0 {
                        continue;
                    }
                    let a = a as u32;
                    if over {
                        let mix = |d: u8, s: u32| ((d as u32 * (255 - a) + s * a + 127) / 255) as u8;
                        p[0] = mix(p[0], r);
                        p[1] = mix(p[1], gg);
                        p[2] = mix(p[2], b);
                    } else {
                        p[0] = p[0].max(((r * a + 255) >> 8) as u8);
                        p[1] = p[1].max(((gg * a + 255) >> 8) as u8);
                        p[2] = p[2].max(((b * a + 255) >> 8) as u8);
                    }
                    p[3] = 255;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::Rgb;

    #[test]
    fn draws_glyph_color_in_its_cell_and_skips_spaces() {
        let atlas = Atlas::solid(2, 3);
        let size = atlas.grid_for(4, 3);
        assert_eq!(size, GridSize { cols: 2, rows: 1 });
        let mut c = Canvas::new(4, 3);
        let glyphs = [
            Glyph { ch: u16::from(b'#'), color: Rgb(255, 0, 0), dx: 0.0, dy: 0.0, ..Default::default() },
            Glyph { ch: 32, ..Default::default() },
        ];
        c.draw(&atlas, size, &glyphs);
        assert_eq!(&c.rgba[0..4], &[255, 0, 0, 255]);
        assert_eq!(&c.rgba[8..12], &[0, 0, 0, 0], "space cell stays empty");
    }

    #[test]
    fn offset_glyph_moves_and_clips_at_the_edge() {
        let atlas = Atlas::solid(2, 2);
        let size = GridSize { cols: 1, rows: 1 };
        let mut c = Canvas::new(2, 2);
        c.draw(
            &atlas,
            size,
            &[Glyph { ch: u16::from(b'#'), color: Rgb(0, 255, 0), dx: 0.5, dy: 0.0, ..Default::default() }],
        );
        assert_eq!(&c.rgba[0..4], &[0, 0, 0, 0], "left pixel empty after a half-cell shift");
        assert_eq!(&c.rgba[4..8], &[0, 255, 0, 255]);
    }

    #[test]
    fn glyph_shifted_across_a_band_edge_draws_in_both_bands() {
        let atlas = Atlas::solid(1, 2);
        let size = GridSize { cols: 1, rows: 2 };
        let mut c = Canvas::new(1, 4);
        // Row 0 shifted down by half a cell: covers pixel rows 1 and 2 (two bands).
        c.draw(
            &atlas,
            size,
            &[
                Glyph { ch: u16::from(b'#'), color: Rgb(9, 9, 9), dx: 0.0, dy: 0.5, ..Default::default() },
                Glyph { ch: 32, ..Default::default() },
            ],
        );
        let rows: Vec<u8> = c.rgba.chunks(4).map(|p| p[0]).collect();
        assert_eq!(rows, vec![0, 9, 9, 0]);
    }

    #[test]
    fn backdrop_stays_home_and_a_darker_glyph_cuts_out_of_it() {
        let atlas = Atlas::solid(2, 2);
        let size = GridSize { cols: 1, rows: 1 };
        let mut c = Canvas::new(2, 2);
        let g = Glyph { ch: u16::from(b'#'), color: Rgb(10, 10, 10), bg: Rgb(200, 0, 0), dx: 0.5, dy: 0.0 };
        c.draw(&atlas, size, &[g]);
        assert_eq!(&c.rgba[0..4], &[200, 0, 0, 255], "the block does not move with the glyph");
        assert_eq!(&c.rgba[4..8], &[10, 10, 10, 255], "a darker glyph shows over the block");
    }

    #[test]
    fn real_font_rasterizes_when_available() {
        let Ok(bytes) = std::fs::read("C:/Windows/Fonts/consola.ttf") else { return };
        let atlas = Atlas::from_font(&bytes, 16.0).unwrap();
        let (w, h) = atlas.cell();
        assert!(w >= 7 && h >= 14, "cell {w}x{h}");
        assert!(atlas.glyph(u16::from(b'@')).unwrap().iter().any(|&a| a > 128));
        assert!(atlas.glyph(32).unwrap().iter().all(|&a| a == 0));
        let full = atlas.glyph(BLOCK_BASE + 15).unwrap();
        assert!(full.iter().all(|&a| a == 255), "full block covers the cell");
        assert!(atlas.glyph(BRAILLE_BASE + 255).unwrap().iter().any(|&a| a > 128));
        assert_eq!(atlas.glyph(0x7f), None);
    }
}

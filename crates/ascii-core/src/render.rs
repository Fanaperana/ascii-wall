//! Render modes: how many sub-pixels one cell shows, and how levels become on/off dots.
//!
//! `Ascii` is one level per cell, drawn as a ramp glyph. `Blocks` (2x2) and `Braille`
//! (2x4) split each cell into sub-pixels that are each on or off, so edges are 4 or 8
//! times finer. Dithering decides which sub-pixels are on, so dots also carry tone.

/// One cell is `cols x rows` sub-pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Ascii,
    Blocks,
    Braille,
}

impl Mode {
    pub const ALL: [Mode; 3] = [Mode::Ascii, Mode::Blocks, Mode::Braille];

    pub fn name(self) -> &'static str {
        match self {
            Mode::Ascii => "ascii",
            Mode::Blocks => "blocks",
            Mode::Braille => "braille",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.name().eq_ignore_ascii_case(name))
    }

    /// Sub-pixels per cell: (columns, rows).
    pub fn sub(self) -> (u32, u32) {
        match self {
            Mode::Ascii => (1, 1),
            Mode::Blocks => (2, 2),
            Mode::Braille => (2, 4),
        }
    }

    /// The glyph code for a sub-pixel mask (bit `row * 2 + col` set = on). Ascii has none.
    pub fn code(self, mask: u8) -> u16 {
        match self {
            Mode::Ascii => u16::from(b' '),
            Mode::Blocks => BLOCK_BASE + u16::from(mask & 0x0f),
            Mode::Braille => BRAILLE_BASE + u16::from(mask),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Dither {
    /// A sub-pixel is on when its level is at least one half (ascii: nearest glyph).
    #[default]
    None,
    /// Ordered 4x4 Bayer threshold: a fixed, regular dot pattern that does not crawl.
    Bayer,
    /// Floyd–Steinberg error diffusion: organic grain, finest tone, shifts as things move.
    Diffuse,
}

impl Dither {
    pub const ALL: [Dither; 3] = [Dither::None, Dither::Bayer, Dither::Diffuse];

    pub fn name(self) -> &'static str {
        match self {
            Dither::None => "none",
            Dither::Bayer => "bayer",
            Dither::Diffuse => "diffuse",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|d| d.name().eq_ignore_ascii_case(name))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Render {
    pub mode: Mode,
    pub dither: Dither,
}

/// Glyph codes below this are ASCII bytes.
pub const BLOCK_BASE: u16 = 0x100;
pub const BRAILLE_BASE: u16 = 0x200;

const BAYER4: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];

/// The Bayer threshold at sub-pixel (x, y), in (0, 1).
pub fn bayer(x: u32, y: u32) -> f32 {
    (f32::from(BAYER4[(y % 4) as usize][(x % 4) as usize]) + 0.5) / 16.0
}

/// Turns `levels` (a `w x h` sub-pixel field, 0..=1) into on/off in place: 1.0 or 0.0.
pub fn dither(levels: &mut [f32], w: usize, h: usize, kind: Dither) {
    quantize(levels, w, h, kind, 2);
}

/// Snaps `levels` (a `w x h` field, 0..=1) in place to `steps` evenly spaced values
/// (0, 1/(steps-1), .. 1). `kind` picks how values between two steps are split: the
/// nearest step (None), a 4x4 ordered pattern (Bayer) or Floyd–Steinberg error diffusion.
pub fn quantize(levels: &mut [f32], w: usize, h: usize, kind: Dither, steps: u32) {
    let n = steps.max(2) as f32 - 1.0;
    match kind {
        Dither::None => levels.iter_mut().for_each(|l| *l = (l.clamp(0.0, 1.0) * n).round() / n),
        Dither::Bayer => {
            for y in 0..h {
                for x in 0..w {
                    let l = &mut levels[y * w + x];
                    let v = l.clamp(0.0, 1.0) * n;
                    let up = v.fract() > bayer(x as u32, y as u32);
                    *l = (v.floor() + f32::from(u8::from(up))).min(n) / n;
                }
            }
        }
        Dither::Diffuse => {
            for y in 0..h {
                for x in 0..w {
                    let i = y * w + x;
                    let old = levels[i];
                    let new = (old.clamp(0.0, 1.0) * n).round() / n;
                    levels[i] = new;
                    let e = old - new;
                    if x + 1 < w {
                        levels[i + 1] += e * 7.0 / 16.0;
                    }
                    if y + 1 < h {
                        if x > 0 {
                            levels[i + w - 1] += e * 3.0 / 16.0;
                        }
                        levels[i + w] += e * 5.0 / 16.0;
                        if x + 1 < w {
                            levels[i + w + 1] += e / 16.0;
                        }
                    }
                }
            }
        }
    }
}

/// Coverage of a drawn sub-pixel glyph in a `cw x ch` cell, or None for other codes.
/// Blocks fill their quadrants edge to edge (pixel-art look). Braille draws a 2x4 grid of
/// dots with a one-pixel gap between them.
pub fn coverage(code: u16, cw: u32, ch: u32) -> Option<Vec<u8>> {
    let (mode, mask) = match code {
        c if (BLOCK_BASE..BLOCK_BASE + 16).contains(&c) => (Mode::Blocks, (c - BLOCK_BASE) as u8),
        c if (BRAILLE_BASE..BRAILLE_BASE + 256).contains(&c) => (Mode::Braille, (c - BRAILLE_BASE) as u8),
        _ => return None,
    };
    let (sx, sy) = mode.sub();
    let mut out = vec![0u8; (cw * ch) as usize];
    // Blocks fill their slots edge to edge, with slot edges on whole pixels. Braille dots
    // all get the same whole-pixel size (the smallest slot minus a one-pixel gap) and sit
    // centered in their slots: uneven dot sizes read as stripes at small font sizes.
    let edge = |i: u32, n: u32, len: u32| i * len / n;
    let (dw, dh) = ((cw / sx).saturating_sub(1).max(1), (ch / sy).saturating_sub(1).max(1));
    let round = dw >= 4 && dh >= 4;
    for by in 0..sy {
        for bx in 0..sx {
            if mask & (1 << (by * sx + bx)) == 0 {
                continue;
            }
            let (x0, x1, y0, y1) = match mode {
                Mode::Blocks => (edge(bx, sx, cw), edge(bx + 1, sx, cw), edge(by, sy, ch), edge(by + 1, sy, ch)),
                _ => {
                    let cx = (bx * 2 + 1) * cw / (sx * 2);
                    let cy = (by * 2 + 1) * ch / (sy * 2);
                    let (x0, y0) = (cx.saturating_sub(dw / 2), cy.saturating_sub(dh / 2));
                    (x0, x0 + dw, y0, y0 + dh)
                }
            };
            let rounded = mode == Mode::Braille && round;
            for y in y0..y1.min(ch) {
                for x in x0..x1.min(cw) {
                    let corner = (x == x0 || x == x1 - 1) && (y == y0 || y == y1 - 1);
                    if !(rounded && corner) {
                        out[(y * cw + x) as usize] = 255;
                    }
                }
            }
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_name_round_trip() {
        for m in Mode::ALL {
            assert_eq!(Mode::parse(m.name()), Some(m));
        }
        for d in Dither::ALL {
            assert_eq!(Dither::parse(d.name()), Some(d));
        }
        assert_eq!(Mode::parse("BRAILLE"), Some(Mode::Braille));
        assert_eq!(Mode::parse("pixels"), None);
    }

    #[test]
    fn bayer_covers_its_range_evenly() {
        let mut t: Vec<f32> = (0..16).map(|i| bayer(i % 4, i / 4)).collect();
        t.sort_by(f32::total_cmp);
        for (i, v) in t.iter().enumerate() {
            assert!((v - (i as f32 + 0.5) / 16.0).abs() < 1e-6);
        }
    }

    #[test]
    fn dithering_keeps_the_average_tone() {
        for kind in [Dither::Bayer, Dither::Diffuse] {
            let (w, h) = (32, 32);
            let mut f = vec![0.3f32; w * h];
            dither(&mut f, w, h, kind);
            assert!(f.iter().all(|&v| v == 0.0 || v == 1.0));
            let mean = f.iter().sum::<f32>() / (w * h) as f32;
            assert!((mean - 0.3).abs() < 0.03, "{kind:?}: {mean}");
        }
    }

    #[test]
    fn no_dither_is_a_plain_threshold() {
        let mut f = vec![0.49, 0.5, 0.9, 0.1];
        dither(&mut f, 2, 2, Dither::None);
        assert_eq!(f, vec![0.0, 1.0, 1.0, 0.0]);
    }

    #[test]
    fn block_glyphs_fill_exactly_their_quadrants() {
        // Mask 0b0001: top-left only.
        let c = coverage(Mode::Blocks.code(0b0001), 4, 4).unwrap();
        let on: Vec<bool> = c.iter().map(|&a| a > 0).collect();
        #[rustfmt::skip]
        let want = [true, true, false, false, true, true, false, false,
                    false, false, false, false, false, false, false, false];
        assert_eq!(on, want);
        assert!(coverage(Mode::Blocks.code(0b1111), 4, 4).unwrap().iter().all(|&a| a == 255));
    }

    #[test]
    fn braille_dots_sit_in_their_slots_and_leave_gaps() {
        let (cw, ch) = (10, 20);
        // Bit 7 = column 1, row 3: the bottom-right dot.
        let c = coverage(Mode::Braille.code(1 << 7), cw, ch).unwrap();
        let lit: Vec<(u32, u32)> = (0..cw * ch).filter(|&i| c[i as usize] > 128).map(|i| (i % cw, i / cw)).collect();
        assert!(!lit.is_empty());
        assert!(lit.iter().all(|&(x, y)| x >= cw / 2 && y >= ch * 3 / 4), "{lit:?}");
        assert!(coverage(Mode::Braille.code(0xff), cw, ch).unwrap().contains(&0), "dots keep gaps");
        assert_eq!(coverage(u16::from(b'#'), cw, ch), None);
    }

    #[test]
    fn quantize_snaps_to_steps_and_keeps_the_mean() {
        for kind in [Dither::Bayer, Dither::Diffuse] {
            let mut v = vec![0.3f32; 64 * 64];
            quantize(&mut v, 64, 64, kind, 5);
            assert!(v.iter().all(|l| [0.0, 0.25, 0.5, 0.75, 1.0].contains(l)), "{kind:?}");
            let mean = v.iter().sum::<f32>() / v.len() as f32;
            assert!((mean - 0.3).abs() < 0.02, "{kind:?} mean {mean}");
            assert!(v.contains(&0.25) && v.contains(&0.5), "{kind:?} mixes the two nearest steps");
        }
    }
}

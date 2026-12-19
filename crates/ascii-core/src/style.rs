//! Ink: how cell levels become glyphs and colors. Dark cells below the threshold stay
//! empty, so light carries the picture and black is space.

use crate::convert::Ramp;
use crate::field::Mouse;
use crate::grid::{Cell, Rgb};
use crate::noise::NoiseField;
use crate::render::Render;

/// The strongest backdrop. Even then a block stays dimmer than its glyph
/// (`backdrop::BLOCK_CAP`).
pub const MAX_BACKDROP: f32 = 1.0;

/// Overrides from flags or the tray. They win over a style or a mod's choice, and they
/// survive mod reloads.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look {
    pub render: Option<Render>,
    pub backdrop: Option<f32>,
    /// `--set key=value` flags, in order (checked when parsed).
    pub sets: Vec<(String, crate::knobs::Setting)>,
}

impl Look {
    pub fn apply(&self, ink: &mut Ink) {
        if let Some(r) = self.render {
            ink.render = r;
        }
        if let Some(b) = self.backdrop {
            ink.backdrop = b.clamp(0.0, MAX_BACKDROP);
        }
        for (key, value) in &self.sets {
            // Checked at parse time, so an error here cannot happen; skip it if it does.
            let _ = crate::knobs::set(ink, key, value);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tint {
    /// The source color as averaged.
    Source,
    /// Source hue, value lifted so dim glyphs stay readable.
    Vivid,
    /// Source color mixed toward grey by `1 - saturation`, then lifted.
    Muted { saturation: f32 },
    /// Two-tone ramp from `dark` to `light` by level; the source color is ignored.
    Duo { dark: Rgb, light: Rgb },
}

/// Tone shaping before the glyph is chosen: picture adjustments, then dither tweaks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grade {
    /// -1..=1, added to the level.
    pub brightness: f32,
    /// 0..=3, around mid grey (1 is neutral).
    pub contrast: f32,
    /// 0..=1: darkens toward the corners.
    pub vignette: f32,
    /// 0..=1: lifts the dark floor, so empty areas get sparse dithered dots.
    pub bg_dither: f32,
    /// 0..=1: mixes in the inverted tone.
    pub inverse_dither: f32,
    /// 0..=2: how strong the dither pattern is (see `render::quantize`).
    pub dither_strength: f32,
}

impl Default for Grade {
    fn default() -> Self {
        Self {
            brightness: 0.0,
            contrast: 1.0,
            vignette: 0.0,
            bg_dither: 0.0,
            inverse_dither: 0.0,
            dither_strength: 1.0,
        }
    }
}

impl Grade {
    /// Brightness, contrast and vignette on a source level. `u`, `v` are the cell's position
    /// from the center, -1..=1.
    pub fn adjust(&self, level: f32, u: f32, v: f32) -> f32 {
        let mut l = (level + self.brightness - 0.5) * self.contrast + 0.5;
        if self.vignette > 0.0 {
            l *= 1.0 - self.vignette.clamp(0.0, 1.0) * ((u * u + v * v) * 0.5).min(1.0);
        }
        l.clamp(0.0, 1.0)
    }

    /// Background dots and inverse on a toned value.
    pub fn finish(&self, tone: f32) -> f32 {
        self.invert(self.floor(tone))
    }

    /// Lifts dark tones to the bg dither floor, so empty areas get sparse dots.
    pub fn floor(&self, tone: f32) -> f32 {
        let floor = self.bg_dither.clamp(0.0, 1.0) * 0.5;
        floor + (1.0 - floor) * tone
    }

    pub fn invert(&self, tone: f32) -> f32 {
        let k = self.inverse_dither.clamp(0.0, 1.0);
        tone + (1.0 - 2.0 * tone) * k
    }

    pub fn is_neutral(&self) -> bool {
        *self == Self { dither_strength: self.dither_strength, ..Self::default() }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ink {
    pub ramp: Ramp,
    /// Levels below this draw nothing.
    pub threshold: f32,
    /// Applied after the threshold: values above 1 darken mid tones.
    pub gamma: f32,
    pub tint: Tint,
    /// 0..=1: bright cells flicker their glyph, like light on water.
    pub shimmer: f32,
    /// Sub-pixel mode and dithering. The mode is fixed when a scene is built.
    pub render: Render,
    /// 0..=1: a solid block behind each lit cell, a blurred copy of the glyph colors around
    /// it scaled by this value. 0 is off.
    pub backdrop: f32,
    pub grade: Grade,
    pub noise: NoiseField,
    /// 0..=1: a soft halo of glyph color that spills into the empty cells around shapes.
    pub glow: f32,
    /// How the pointer moves glyphs.
    pub mouse: Mouse,
}

impl Default for Ink {
    fn default() -> Self {
        Self {
            ramp: Ramp::default(),
            threshold: 0.0,
            gamma: 1.0,
            tint: Tint::Vivid,
            shimmer: 0.0,
            render: Render::default(),
            backdrop: 0.0,
            grade: Grade::default(),
            noise: NoiseField::default(),
            glow: 0.0,
            mouse: Mouse::default(),
        }
    }
}

pub const PRESETS: [&str; 5] = ["classic", "snow", "gold", "river", "sea"];

impl Ink {
    pub fn preset(name: &str) -> Option<Self> {
        let ink = match name.to_ascii_lowercase().as_str() {
            "classic" => Self::default(),
            "snow" => Self {
                ramp: Ramp::new(" .:-=+*%8#@"),
                threshold: 0.2,
                gamma: 1.5,
                tint: Tint::Duo { dark: Rgb(70, 82, 100), light: Rgb(236, 242, 255) },
                shimmer: 0.1,
                ..Self::default()
            },
            "gold" => Self {
                ramp: Ramp::new(" .,:;+*ox%O@"),
                threshold: 0.16,
                gamma: 1.3,
                tint: Tint::Duo { dark: Rgb(110, 70, 12), light: Rgb(255, 214, 120) },
                shimmer: 0.35,
                ..Self::default()
            },
            "river" => Self {
                ramp: Ramp::new(" .:-=+xoO0@"),
                threshold: 0.1,
                gamma: 1.25,
                tint: Tint::Muted { saturation: 0.55 },
                shimmer: 0.5,
                ..Self::default()
            },
            "sea" => Self {
                ramp: Ramp::new(" .:~+ox08@"),
                threshold: 0.14,
                gamma: 1.4,
                tint: Tint::Duo { dark: Rgb(24, 64, 74), light: Rgb(180, 245, 232) },
                shimmer: 0.2,
                ..Self::default()
            },
            _ => return None,
        };
        Some(ink)
    }

    /// True when the output changes with time even if the source does not.
    pub fn animates(&self) -> bool {
        self.shimmer > 0.0 || self.noise.is_on()
    }

    /// The tone curve: 0 below the threshold, then the gamma curve up to 1.
    pub fn tone(&self, level: f32) -> f32 {
        let span = (1.0 - self.threshold).max(1e-3);
        ((level - self.threshold) / span).max(0.0).powf(self.gamma.max(0.05))
    }

    /// The level whose `tone` is `t`: undoes threshold and gamma. 0 stays 0 (empty).
    pub fn untone(&self, t: f32) -> f32 {
        if t <= 0.0 {
            return 0.0;
        }
        self.threshold + (1.0 - self.threshold) * t.min(1.0).powf(1.0 / self.gamma.max(0.05))
    }

    /// The glyph and color for `cell`. `seed` and `t` drive the shimmer.
    pub fn ink(&self, cell: &Cell, seed: u32, t: f32) -> (u8, Rgb) {
        self.glyph_for(self.tone(cell.level), cell.color, seed, t)
    }

    /// The glyph and color for an already toned value (0..=1) of source color `src`.
    pub fn glyph_for(&self, tone: f32, src: Rgb, seed: u32, t: f32) -> (u8, Rgb) {
        let mut level = tone;
        if level <= 0.0 {
            return (b' ', Rgb::default());
        }
        if self.shimmer > 0.0 && level > 0.45 {
            // A new random offset about 8 times a second, per cell.
            let tick = (t * 8.0) as u32;
            let r = hash(seed ^ tick.wrapping_mul(0x9e37_79b9));
            level = (level + (r - 0.5) * 0.4 * self.shimmer * level).clamp(0.0, 1.0);
        }
        // Never draw a space for a lit cell: the first glyph after the space is the minimum.
        let ch = match self.ramp.glyph(level) {
            b' ' => self.ramp.glyphs().get(1).copied().unwrap_or(b'.'),
            c => c,
        };
        (ch, self.color(src, level))
    }

    /// The tint for a source color at a toned level.
    pub fn color(&self, src: Rgb, level: f32) -> Rgb {
        match self.tint {
            Tint::Source => at_least(src, MIN_VALUE),
            Tint::Vivid => lift(src),
            Tint::Muted { saturation } => {
                let l = (src.luma() * 255.0) as u8;
                lift(Rgb(l, l, l).lerp(src, saturation))
            }
            Tint::Duo { dark, light } => dark.lerp(light, level),
        }
    }
}

/// The dimmest a drawn glyph gets in source color: a dot on a black pixel stays visible.
const MIN_VALUE: u8 = 60;

/// Raises the brightest channel to `min` and keeps hue; brighter colors do not change.
pub fn at_least(c: Rgb, min: u8) -> Rgb {
    let max = c.0.max(c.1).max(c.2);
    if max >= min {
        return c;
    }
    if max == 0 {
        return Rgb(min, min, min);
    }
    c.scale(min as f32 / max as f32)
}

/// Lifts value to 0.35..1 and keeps hue.
pub fn lift(c: Rgb) -> Rgb {
    let max = c.0.max(c.1).max(c.2);
    if max == 0 {
        return Rgb(60, 60, 60);
    }
    let target = 0.35 + 0.65 * max as f32 / 255.0;
    c.scale(target * 255.0 / max as f32)
}

/// Integer hash to 0..1 (lowbias32).
pub fn hash(mut x: u32) -> f32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    (x >> 8) as f32 / (1u32 << 24) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cell(level: f32) -> Cell {
        Cell { level, color: Rgb(200, 100, 50) }
    }

    #[test]
    fn every_preset_parses_and_dark_cells_stay_empty() {
        for name in PRESETS {
            let ink = Ink::preset(name).unwrap();
            if ink.threshold > 0.0 {
                assert_eq!(ink.ink(&cell(ink.threshold * 0.5), 1, 0.0).0, b' ', "{name}");
            }
            assert_ne!(ink.ink(&cell(1.0), 1, 0.0).0, b' ', "{name} draws light");
        }
        assert!(Ink::preset("nope").is_none());
    }

    #[test]
    fn a_dim_lit_cell_never_becomes_a_space() {
        let ink = Ink::preset("snow").unwrap();
        assert_eq!(ink.ink(&cell(0.21), 1, 0.0).0, b'.');
    }

    #[test]
    fn duo_tint_follows_level_not_source() {
        let ink = Ink { tint: Tint::Duo { dark: Rgb(0, 0, 0), light: Rgb(200, 200, 200) }, ..Ink::default() };
        assert_eq!(ink.ink(&cell(1.0), 0, 0.0).1, Rgb(200, 200, 200));
    }

    #[test]
    fn shimmer_changes_bright_glyphs_over_time() {
        let ink = Ink { shimmer: 1.0, ..Ink::default() };
        let frames: std::collections::HashSet<u8> = (0..40).map(|i| ink.ink(&cell(0.7), 7, i as f32 / 8.0).0).collect();
        assert!(frames.len() > 1);
    }

    #[test]
    fn source_color_keeps_a_drawn_glyph_visible() {
        let ink = Ink { tint: Tint::Source, ..Ink::default() };
        assert_eq!(ink.color(Rgb(0, 0, 0), 0.2), Rgb(MIN_VALUE, MIN_VALUE, MIN_VALUE));
        assert_eq!(ink.color(Rgb(200, 100, 0), 0.8), Rgb(200, 100, 0));
        let dim = ink.color(Rgb(20, 10, 0), 0.2);
        assert_eq!(dim.0, MIN_VALUE);
        assert!(dim.1 > dim.2, "hue kept: {dim:?}");
    }
}

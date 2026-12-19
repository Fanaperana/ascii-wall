//! Every look setting by name: the one entry point that `look.toml`, the `--set` flag and
//! mod styles use to change an [`Ink`]. Values are parsed here, at the boundary.

use crate::convert::Ramp;
use crate::field::MouseMode;
use crate::grid::Rgb;
use crate::noise::Direction;
use crate::render::{Dither, Mode};
use crate::style::{Ink, MAX_BACKDROP, Tint};

/// A raw setting value, before it is checked against its key.
#[derive(Clone, Debug, PartialEq)]
pub enum Setting {
    Num(f32),
    Text(String),
    Bool(bool),
}

/// The keys `set` takes, in the order the docs list them.
pub const KEYS: [&str; 24] = [
    "mode",
    "dither",
    "dither_strength",
    "bg_dither",
    "inverse_dither",
    "brightness",
    "contrast",
    "vignette",
    "threshold",
    "gamma",
    "color",
    "ramp",
    "shimmer",
    "noise",
    "noise_direction",
    "noise_scale",
    "noise_speed",
    "backdrop",
    "glow",
    "mouse",
    "mouse_strength",
    "mouse_radius",
    "mouse_spread",
    "font_size",
];

/// Sets `key` on `ink`. Numbers are clamped to their range; an unknown key or a value of
/// the wrong kind is an error and changes nothing. `font_size` is accepted but belongs to
/// the app (it sizes the glyph atlas), so it does not touch the ink.
pub fn set(ink: &mut Ink, key: &str, value: &Setting) -> Result<(), String> {
    let num = |lo: f32, hi: f32| match value {
        Setting::Num(n) if n.is_finite() => Ok(n.clamp(lo, hi)),
        other => Err(format!("{key} takes a number from {lo} to {hi}, not {other:?}")),
    };
    let text = || match value {
        Setting::Text(t) => Ok(t.as_str()),
        other => Err(format!("{key} takes a name, not {other:?}")),
    };
    match key {
        "mode" => {
            ink.render.mode = named(Mode::parse(text()?), key, "ascii, dotcross, blocks or braille")?;
        }
        "dither" => ink.render.dither = named(Dither::parse(text()?), key, "none, bayer or floyd-steinberg")?,
        "dither_strength" => ink.grade.dither_strength = num(0.0, 2.0)?,
        "bg_dither" => ink.grade.bg_dither = num(0.0, 1.0)?,
        "inverse_dither" => ink.grade.inverse_dither = num(0.0, 1.0)?,
        "brightness" => ink.grade.brightness = num(-1.0, 1.0)?,
        "contrast" => ink.grade.contrast = num(0.0, 3.0)?,
        "vignette" => ink.grade.vignette = num(0.0, 1.0)?,
        "threshold" => ink.threshold = num(0.0, 0.95)?,
        "gamma" => ink.gamma = num(0.1, 5.0)?,
        "color" => {
            ink.tint = color_mode(text()?)
                .ok_or_else(|| format!("{key}: use full, vivid, grayscale, matrix, amber or a #rrggbb color"))?
        }
        "ramp" => {
            let r = text()?;
            if r.len() < 2 || !r.bytes().all(|b| (0x20..0x7f).contains(&b)) {
                return Err(format!("{key}: two or more ASCII characters, dark to light"));
            }
            ink.ramp = Ramp::new(r);
        }
        "shimmer" => ink.shimmer = num(0.0, 1.0)?,
        "noise" => ink.noise.strength = num(0.0, 1.0)?,
        "noise_direction" => {
            ink.noise.direction = named(Direction::parse(text()?), key, "up, down, left, right, up-left, ...")?
        }
        "noise_scale" => ink.noise.scale = num(1.0, 400.0)?,
        "noise_speed" => ink.noise.speed = num(0.0, 20.0)?,
        "backdrop" => ink.backdrop = num(0.0, MAX_BACKDROP)?,
        "glow" => ink.glow = num(0.0, 1.0)?,
        "mouse" => ink.mouse.mode = named(MouseMode::parse(text()?), key, "push, attract or off")?,
        "mouse_strength" => ink.mouse.strength = num(0.0, 4.0)?,
        "mouse_radius" => ink.mouse.radius = num(1.0, 200.0)?,
        "mouse_spread" => ink.mouse.spread = num(0.25, 4.0)?,
        "font_size" => {
            num(4.0, 64.0)?;
        }
        _ => return Err(format!("unknown setting '{key}'")),
    }
    Ok(())
}

fn named<T>(found: Option<T>, key: &str, choices: &str) -> Result<T, String> {
    found.ok_or_else(|| format!("{key}: use {choices}"))
}

/// The color modes: the source color, or a fixed palette that follows tone.
pub fn color_mode(name: &str) -> Option<Tint> {
    let duo = |light: Rgb| Tint::Duo { dark: light.scale(0.18), light };
    Some(match name.to_ascii_lowercase().as_str() {
        "full" | "source" => Tint::Source,
        "vivid" => Tint::Vivid,
        "grayscale" | "greyscale" | "gray" | "grey" => Tint::Muted { saturation: 0.0 },
        "matrix" | "matrix-green" => duo(Rgb(70, 255, 120)),
        "amber" => duo(Rgb(255, 176, 0)),
        hex => duo(parse_hex(hex)?),
    })
}

fn parse_hex(s: &str) -> Option<Rgb> {
    let h = s.strip_prefix('#')?;
    if h.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(h, 16).ok()?;
    Some(Rgb((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(x: f32) -> Setting {
        Setting::Num(x)
    }
    fn t(x: &str) -> Setting {
        Setting::Text(x.into())
    }

    #[test]
    fn every_key_takes_a_good_value() {
        let good = |k: &str| match k {
            "mode" => t("dotcross"),
            "dither" => t("floyd-steinberg"),
            "color" => t("#ff8800"),
            "ramp" => t(" .:oO"),
            "noise_direction" => t("down-left"),
            "mouse" => t("attract"),
            _ => n(0.5),
        };
        for key in KEYS {
            let mut ink = Ink::default();
            set(&mut ink, key, &good(key)).unwrap_or_else(|e| panic!("{key}: {e}"));
        }
    }

    #[test]
    fn values_clamp_and_bad_ones_change_nothing() {
        let mut ink = Ink::default();
        set(&mut ink, "noise", &n(7.0)).unwrap();
        assert_eq!(ink.noise.strength, 1.0);
        let before = ink.clone();
        assert!(set(&mut ink, "noise", &t("lots")).is_err());
        assert!(set(&mut ink, "mode", &t("pixels")).is_err());
        assert!(set(&mut ink, "colour", &t("full")).is_err());
        assert!(set(&mut ink, "color", &t("#12345")).is_err());
        assert!(set(&mut ink, "ramp", &t("é")).is_err());
        assert_eq!(ink, before);
        set(&mut ink, "color", &t("Amber")).unwrap();
        assert!(matches!(ink.tint, Tint::Duo { light: Rgb(255, 176, 0), .. }));
    }
}

//! The look settings the panel shows, and edits to `look.toml`. Every edit is checked by
//! `ascii_core::set` (the one entry point for look settings) before it is written.

use crate::error::{AppError, AppResult};
use ascii_control::look;
use ascii_core::{Ink, Setting};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Control {
    Range {
        min: f32,
        max: f32,
        step: f32,
    },
    /// `value` is what goes in the file, `label` what the panel shows.
    Choice {
        options: Vec<(&'static str, &'static str)>,
    },
    /// A named palette or a `#rrggbb` color.
    Color {
        options: Vec<(&'static str, &'static str)>,
    },
}

#[derive(Serialize)]
pub struct Knob {
    pub key: &'static str,
    pub label: &'static str,
    pub group: &'static str,
    pub hint: &'static str,
    pub control: Control,
    /// A change rebuilds the glyph atlas (about 50 ms), so the panel sends it once, when the drag ends.
    pub on_release: bool,
    /// The value in the seeded `look.toml`, or the built-in one.
    pub default: Value,
}

fn range(min: f32, max: f32, step: f32) -> Control {
    Control::Range { min, max, step }
}

fn choice(options: &[(&'static str, &'static str)]) -> Control {
    Control::Choice { options: options.to_vec() }
}

const DIRECTIONS: [(&str, &str); 8] = [
    ("up", "Up"),
    ("down", "Down"),
    ("left", "Left"),
    ("right", "Right"),
    ("up-left", "Up left"),
    ("up-right", "Up right"),
    ("down-left", "Down left"),
    ("down-right", "Down right"),
];

/// Every setting, grouped as the panel shows them.
pub fn schema() -> Vec<Knob> {
    let defaults: BTreeMap<String, Value> =
        look::parse(look::DEFAULT).0.into_iter().map(|(k, v)| (k, json_of(&v))).collect();
    let builtin = |k: &str, v: Value| defaults.get(k).cloned().unwrap_or(v);
    let k = |key, label, group, hint, control, fallback: Value| Knob {
        key,
        label,
        group,
        hint,
        control,
        on_release: key == "font_size",
        default: builtin(key, fallback),
    };
    vec![
        k(
            "mode",
            "Art style",
            "Style",
            "",
            choice(&[
                ("ascii", "Classic ASCII"),
                ("dotcross", "Dot Cross"),
                ("blocks", "Blocks"),
                ("braille", "Braille"),
            ]),
            json!("ascii"),
        ),
        k(
            "ramp",
            "Character set",
            "Style",
            "Dark to light",
            choice(&[
                (" .:-=+*#%@", "Standard"),
                (" .'`^\",:;Il!i><~+_-?][}{1)(|/tfjrxnuvczXYUJCLQ0OZmwqpdbkhao*#MW&8%B@$", "Detailed"),
                (" .oO@", "Round"),
                (" .,:;+xX$&", "Soft"),
                (" #", "Binary"),
            ]),
            json!(" .:-=+*#%@"),
        ),
        k("font_size", "Font size", "Style", "Glyph size in points", range(6.0, 32.0, 1.0), json!(12)),
        k(
            "dither",
            "Dither",
            "Dither",
            "",
            choice(&[("none", "None"), ("bayer", "Bayer"), ("floyd-steinberg", "Floyd-Steinberg")]),
            json!("none"),
        ),
        k("dither_strength", "Dither strength", "Dither", "", range(0.0, 2.0, 0.05), json!(1.0)),
        k("bg_dither", "Background dither", "Dither", "Sparse dots in dark areas", range(0.0, 1.0, 0.05), json!(0.0)),
        k("inverse_dither", "Inverse dither", "Dither", "", range(0.0, 1.0, 0.05), json!(0.0)),
        k("brightness", "Brightness", "Tone", "", range(-1.0, 1.0, 0.05), json!(0.0)),
        k("contrast", "Contrast", "Tone", "1 is neutral", range(0.0, 3.0, 0.05), json!(1.0)),
        k("gamma", "Gamma", "Tone", "Above 1 darkens mid tones", range(0.1, 5.0, 0.05), json!(1.0)),
        k("threshold", "Threshold", "Tone", "Levels below this draw nothing", range(0.0, 0.95, 0.01), json!(0.0)),
        k("vignette", "Vignette", "Tone", "", range(0.0, 1.0, 0.05), json!(0.0)),
        k(
            "color",
            "Color",
            "Color",
            "",
            Control::Color {
                options: vec![
                    ("full", "Original"),
                    ("vivid", "Vivid"),
                    ("grayscale", "Grayscale"),
                    ("matrix", "Matrix green"),
                    ("amber", "Amber monitor"),
                ],
            },
            json!("full"),
        ),
        k("glow", "Glow", "Color", "Soft blocks around shapes", range(0.0, 1.0, 0.05), json!(0.0)),
        k("backdrop", "Backdrop", "Color", "Block behind each glyph", range(0.0, 1.0, 0.05), json!(0.0)),
        k("shimmer", "Shimmer", "Color", "Bright cells flicker", range(0.0, 1.0, 0.05), json!(0.0)),
        k("noise", "Noise strength", "Noise", "0 is off", range(0.0, 1.0, 0.05), json!(0.0)),
        k("noise_direction", "Direction", "Noise", "", choice(&DIRECTIONS), json!("right")),
        k("noise_scale", "Noise scale", "Noise", "Feature size, in cells", range(1.0, 200.0, 1.0), json!(24)),
        k("noise_speed", "Noise speed", "Noise", "1 is one feature per 2 s", range(0.0, 5.0, 0.05), json!(1.0)),
        k(
            "mouse",
            "Mouse",
            "Mouse",
            "",
            choice(&[("push", "Push"), ("attract", "Attract"), ("off", "Off")]),
            json!("push"),
        ),
        k("mouse_strength", "Hover strength", "Mouse", "", range(0.0, 4.0, 0.05), json!(1.0)),
        k("mouse_radius", "Area size", "Mouse", "Reach, in cells", range(1.0, 200.0, 1.0), json!(32)),
        k("mouse_spread", "Spread", "Mouse", "", range(0.25, 4.0, 0.05), json!(1.0)),
    ]
}

fn json_of(v: &Setting) -> Value {
    match v {
        Setting::Num(n) => json!(n),
        Setting::Bool(b) => json!(b),
        Setting::Text(t) => json!(t),
    }
}

fn setting_of(key: &str, v: &Value) -> AppResult<Setting> {
    Ok(match v {
        Value::Number(n) => Setting::Num(n.as_f64().unwrap_or(0.0) as f32),
        Value::Bool(b) => Setting::Bool(*b),
        Value::String(s) => Setting::Text(s.clone()),
        _ => return Err(AppError::msg(format!("{key}: a number, a name or true/false"))),
    })
}

fn file() -> AppResult<std::path::PathBuf> {
    look::path().ok_or_else(|| AppError::msg("no config folder for look.toml"))
}

fn read() -> AppResult<String> {
    match std::fs::read_to_string(file()?) {
        Ok(t) => Ok(t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(look::DEFAULT.to_string()),
        Err(e) => Err(e.into()),
    }
}

/// The values in `look.toml` (the last line of a key wins, as the wallpaper reads it).
pub fn values() -> AppResult<BTreeMap<String, Value>> {
    Ok(look::parse(&read()?).0.into_iter().map(|(k, v)| (k, json_of(&v))).collect())
}

/// `text` with every key of the default file that it lacks, at its default value. A key that is
/// missing shows its default in the panel but the built-in value on the desktop; filling it in
/// makes the two agree. Keys that are there keep their values and comments.
fn completed(text: &str) -> String {
    let have: Vec<String> = look::parse(text).0.into_iter().map(|(k, _)| k).collect();
    look::parse(look::DEFAULT)
        .0
        .into_iter()
        .filter(|(k, _)| !have.contains(k))
        .fold(text.to_string(), |t, (k, v)| look::set_value(&t, &k, &v))
}

/// Fills in the keys `look.toml` lacks (see `completed`). True when it wrote the file.
pub fn complete() -> AppResult<bool> {
    let path = file()?;
    let Ok(text) = std::fs::read_to_string(&path) else { return Ok(false) };
    let full = completed(&text);
    if full == text {
        return Ok(false);
    }
    std::fs::write(&path, full)?;
    Ok(true)
}

/// Checks one setting with the core and writes it, keeping the file's comments.
pub fn set(key: &str, value: &Value) -> AppResult<()> {
    let setting = setting_of(key, value)?;
    ascii_core::set(&mut Ink::default(), key, &setting).map_err(AppError::Msg)?;
    let path = file()?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(&path, look::set_value(&read()?, key, &setting))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn completed_adds_only_the_missing_keys_and_keeps_the_rest() {
        let full = completed("dither_strength = 0.85\n");
        let entries = look::parse(&full).0;
        assert!(entries.contains(&("dither_strength".into(), Setting::Num(0.85))), "the user's value stays");
        let defaults = look::parse(look::DEFAULT).0;
        for (k, _) in &defaults {
            assert!(entries.iter().any(|(e, _)| e == k), "{k} is missing");
        }
        assert_eq!(completed(&full), full, "a complete file is left alone");
    }

    #[test]
    fn every_knob_is_a_key_the_core_takes_and_its_default_applies() {
        let knobs = schema();
        for k in &knobs {
            assert!(ascii_core::KEYS.contains(&k.key), "{} is not a core key", k.key);
            let s = setting_of(k.key, &k.default).unwrap();
            ascii_core::set(&mut Ink::default(), k.key, &s).unwrap_or_else(|e| panic!("{}: {e}", k.key));
            if let Control::Choice { options } = &k.control {
                for (v, _) in options {
                    ascii_core::set(&mut Ink::default(), k.key, &Setting::Text((*v).into()))
                        .unwrap_or_else(|e| panic!("{} = {v}: {e}", k.key));
                }
            }
        }
        assert_eq!(knobs.len(), ascii_core::KEYS.len(), "a core key has no control");
    }
}

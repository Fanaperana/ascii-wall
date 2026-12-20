//! `look.toml` as text: the user's look settings, one `key = value` per line. Keys are the
//! ones `ascii_core::set` takes. Pure string functions plus where the file lives, shared by
//! the wallpaper (which watches it) and the manager (which edits it).

use ascii_core::Setting;
use std::path::PathBuf;

/// The seeded file: the default look, with every key documented.
pub const DEFAULT: &str = r##"# ascii-wall look. Save this file and the wallpaper updates within a second.
# Applies to pictures, videos and effects (a mod keeps its own style).
# Remove a line to use the built-in default for it.

# Art style: ascii | dotcross | blocks | braille
mode = "dotcross"
# Dither: none | bayer | floyd-steinberg
dither = "floyd-steinberg"
dither_strength = 1.05   # 0..2
bg_dither = 0.2          # 0..1: sparse dots in dark areas
inverse_dither = 0.0     # 0..1

brightness = -0.2        # -1..1
contrast = 0.7           # 0..3, 1 is neutral
vignette = 0.0           # 0..1

# Color: full (the picture's own colors) | vivid | grayscale | matrix | amber | "#rrggbb"
color = "full"
glow = 0.0               # 0..1: soft cell-sized blocks around shapes (tiles at low values)
backdrop = 0.0           # 0..1: smooth block behind each glyph

# Noise field: moves a still picture.
noise = 0.45             # 0..1, 0 is off
noise_direction = "down" # up | down | left | right | up-left | up-right | down-left | down-right
noise_scale = 24         # feature size, in cells
noise_speed = 0.5        # 0..20, 1 = one feature per 2 s

# Mouse: push | attract | off
mouse = "push"
mouse_strength = 1.0     # 0..4
mouse_radius = 32        # reach, in cells
mouse_spread = 1.0       # 0.25..4

font_size = 12           # read at start only
"##;

/// The user's `look.toml`: `%APPDATA%\\ascii-wall` on Windows, `$XDG_CONFIG_HOME/ascii-wall` or
/// `~/.config/ascii-wall` elsewhere.
pub fn path() -> Option<PathBuf> {
    let dir = std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(dir.join("ascii-wall").join("look.toml"))
}

/// One `key = value` line.
pub type Entry = (String, Setting);

/// Parses the text. Bad lines are reported with their line number and skipped.
pub fn parse(text: &str) -> (Vec<Entry>, Vec<String>) {
    let (mut entries, mut errors) = (Vec::new(), Vec::new());
    for (n, raw) in text.lines().enumerate() {
        let line = strip_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        match line.split_once('=') {
            Some((k, v)) if !k.trim().is_empty() => entries.push((k.trim().to_string(), value(v.trim()))),
            _ => errors.push(format!("line {}: expected key = value", n + 1)),
        }
    }
    (entries, errors)
}

/// A `#` starts a comment unless it is inside quotes (so "#ff8800" survives).
fn strip_comment(line: &str) -> &str {
    let mut quoted = false;
    for (i, c) in line.char_indices() {
        match c {
            '"' => quoted = !quoted,
            '#' if !quoted => return &line[..i],
            _ => {}
        }
    }
    line
}

/// A number, `true`/`false`, or text (quotes optional).
pub fn value(v: &str) -> Setting {
    if let Ok(n) = v.parse::<f32>() {
        return Setting::Num(n);
    }
    match v {
        "true" => Setting::Bool(true),
        "false" => Setting::Bool(false),
        _ => Setting::Text(v.trim_matches('"').to_string()),
    }
}

/// The text form of a value, as `parse` reads it back.
pub fn format(v: &Setting) -> String {
    match v {
        Setting::Num(n) => format!("{}", (n * 1000.0).round() / 1000.0),
        Setting::Bool(b) => b.to_string(),
        Setting::Text(t) => format!("\"{}\"", t.replace('"', "")),
    }
}

/// Splits a line into its setting part and its comment (with the leading spaces kept).
fn split_comment(line: &str) -> (&str, &str) {
    let body = strip_comment(line);
    (body, &line[body.len()..])
}

fn key_of(line: &str) -> Option<&str> {
    let (k, _) = strip_comment(line).split_once('=')?;
    Some(k.trim()).filter(|k| !k.is_empty())
}

/// Sets `key` to `v` in the text. The last line with that key wins when the file is read,
/// so that line changes, keeping its comment and alignment; earlier duplicates are left
/// as they are. A key not in the text is appended.
pub fn set_value(text: &str, key: &str, v: &Setting) -> String {
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let value = format(v);
    match lines.iter().rposition(|l| key_of(l) == Some(key)) {
        Some(i) => {
            let (body, comment) = split_comment(&lines[i]);
            let width = body.trim_end().len();
            let mut line = format!("{} = {value}", body.split_once('=').map_or(key, |(k, _)| k.trim_end()));
            if !comment.is_empty() {
                // Keep the comment column when the new value fits before it.
                let pad = (body.len().max(width)).saturating_sub(line.len()).max(1);
                line = format!("{line}{}{}", " ".repeat(pad), comment.trim_start());
            }
            lines[i] = line;
        }
        None => lines.push(format!("{key} = {value}")),
    }
    lines.join("\n") + "\n"
}

/// Removes every line that sets `key`, so the built-in default applies again.
pub fn remove(text: &str, key: &str) -> String {
    let kept: Vec<&str> = text.lines().filter(|l| key_of(l) != Some(key)).collect();
    kept.join("\n") + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_value_changes_the_line_and_keeps_its_comment() {
        let text = "# header\nnoise = 0.45             # 0..1, 0 is off\ncolor = \"grayscale\"\n";
        let out = set_value(text, "noise", &Setting::Num(0.8));
        assert_eq!(out, "# header\nnoise = 0.8              # 0..1, 0 is off\ncolor = \"grayscale\"\n");
        let (entries, errors) = parse(&out);
        assert!(errors.is_empty());
        assert_eq!(entries[0], ("noise".into(), Setting::Num(0.8)));
    }

    #[test]
    fn set_value_appends_a_new_key_and_the_last_duplicate_changes() {
        let out = set_value("a = 1\na = 2\n", "a", &Setting::Num(3.0));
        assert_eq!(out, "a = 1\na = 3\n");
        let out = set_value("a = 1\n", "color", &Setting::Text("#ff8800".into()));
        assert_eq!(out, "a = 1\ncolor = \"#ff8800\"\n");
        assert_eq!(parse(&out).0[1], ("color".into(), Setting::Text("#ff8800".into())));
    }

    #[test]
    fn remove_drops_every_line_of_the_key() {
        assert_eq!(remove("a = 1\n# a = 9\nb = 2\na = 3\n", "a"), "# a = 9\nb = 2\n");
    }
}

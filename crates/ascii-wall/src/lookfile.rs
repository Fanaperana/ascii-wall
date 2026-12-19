//! `look.toml`: the user's look settings, one `key = value` per line, read at start and
//! again whenever the file changes. Keys are the ones `ascii_core::set` takes. Applies to
//! pictures, videos and effects; a mod keeps its own style.

use ascii_core::{Ink, Setting, set};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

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

# Color: full | vivid | grayscale | matrix | amber | "#rrggbb"
color = "grayscale"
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

pub fn path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join("ascii-wall").join("look.toml"))
}

/// Writes the default file when there is none. Errors only cost the default, so they are logged.
pub fn seed() {
    let Some(path) = path() else { return };
    if path.exists() {
        return;
    }
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Err(e) = std::fs::write(&path, DEFAULT) {
        eprintln!("cannot write {}: {e}", path.display());
    }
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

/// Applies the entries in order; returns the errors of those that did not apply.
pub fn apply(ink: &mut Ink, entries: &[Entry]) -> Vec<String> {
    entries.iter().filter_map(|(k, v)| set(ink, k, v).err()).collect()
}

pub fn font_size(entries: &[Entry]) -> Option<f32> {
    entries.iter().rev().find_map(|(k, v)| match (k.as_str(), v) {
        ("font_size", Setting::Num(n)) => Some(n.clamp(4.0, 64.0)),
        _ => None,
    })
}

/// Reads `path` and returns its entries, printing any problems.
pub fn load(path: &Path) -> Vec<Entry> {
    let Ok(text) = std::fs::read_to_string(path) else { return Vec::new() };
    let (entries, errors) = parse(&text);
    let mut probe = Ink::default();
    for e in errors.iter().chain(&apply(&mut probe, &entries)) {
        eprintln!("{}: {e}", path.display());
    }
    entries
}

/// Notices when the file changes, checking at most twice a second.
pub struct Watcher {
    path: PathBuf,
    modified: Option<SystemTime>,
    last_check: Instant,
}

const CHECK: Duration = Duration::from_millis(400);

impl Watcher {
    pub fn new(path: PathBuf) -> Self {
        let modified = modified(&path);
        Self { path, modified, last_check: Instant::now() }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// True once after each change on disk.
    pub fn changed(&mut self) -> bool {
        if self.last_check.elapsed() < CHECK {
            return false;
        }
        self.last_check = Instant::now();
        let now = modified(&self.path);
        if now == self.modified {
            return false;
        }
        self.modified = now;
        true
    }
}

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ascii_core::{Dither, Mode, Tint};

    #[test]
    fn the_default_file_parses_cleanly_and_sets_the_preset() {
        let (entries, errors) = parse(DEFAULT);
        assert!(errors.is_empty(), "{errors:?}");
        let mut ink = Ink::default();
        assert!(apply(&mut ink, &entries).is_empty());
        assert_eq!((ink.render.mode, ink.render.dither), (Mode::DotCross, Dither::Diffuse));
        assert_eq!(ink.tint, Tint::Muted { saturation: 0.0 });
        assert_eq!(ink.noise.strength, 0.45);
        assert_eq!(font_size(&entries), Some(12.0));
    }

    #[test]
    fn comments_quotes_and_bad_lines() {
        let (entries, errors) = parse("color = \"#ff8800\" # a custom color\n\nnot a setting\nnoise=0.3");
        assert_eq!(entries[0], ("color".to_string(), Setting::Text("#ff8800".into())));
        assert_eq!(entries[1], ("noise".to_string(), Setting::Num(0.3)));
        assert_eq!(errors, vec!["line 3: expected key = value".to_string()]);
        let mut ink = Ink::default();
        let bad = apply(&mut ink, &[("nosie".into(), Setting::Num(1.0)), ("noise".into(), Setting::Num(0.2))]);
        assert_eq!(bad.len(), 1, "the typo is reported");
        assert_eq!(ink.noise.strength, 0.2, "the good line still applies");
    }

    #[test]
    fn watcher_reports_each_change_once() {
        let dir = std::env::temp_dir().join(format!("ascii-wall-look-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("look.toml");
        std::fs::write(&path, "noise = 0.1").unwrap();
        let mut w = Watcher::new(path.clone());
        w.last_check -= CHECK;
        assert!(!w.changed(), "no change yet");
        // Move the stamp back so the rewrite below is a change even on a coarse clock.
        w.modified = Some(SystemTime::UNIX_EPOCH);
        std::fs::write(&path, "noise = 0.9").unwrap();
        w.last_check -= CHECK;
        assert!(w.changed());
        w.last_check -= CHECK;
        assert!(!w.changed(), "reported once");
        assert_eq!(load(&path), vec![("noise".to_string(), Setting::Num(0.9))]);
        let _ = std::fs::remove_dir_all(dir);
    }
}

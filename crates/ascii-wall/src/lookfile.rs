//! `look.toml`: the user's look settings, read at start and again whenever the file
//! changes. The text format lives in `ascii_control::look`. Applies to pictures, videos and
//! effects; a mod keeps its own style.

pub use ascii_control::look::{DEFAULT, Entry, parse, path, value};
use ascii_core::{Ink, Setting, set};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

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
    forced: bool,
}

const CHECK: Duration = Duration::from_millis(400);

impl Watcher {
    pub fn new(path: PathBuf) -> Self {
        let modified = modified(&path);
        Self { path, modified, last_check: Instant::now(), forced: false }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Makes the next `changed` true, without waiting for the file check.
    pub fn force(&mut self) {
        self.forced = true;
    }

    /// True once after each change on disk, or after `force`.
    pub fn changed(&mut self) -> bool {
        if std::mem::take(&mut self.forced) {
            self.modified = modified(&self.path);
            return true;
        }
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
        assert_eq!(ink.tint, Tint::Source, "the default keeps the picture's own colors");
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

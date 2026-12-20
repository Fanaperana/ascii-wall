//! The source library: built-in effects, the mods folder, and the pictures and videos the
//! user added. Added files are referenced where they are (picked with the file dialog) or
//! copied into the library folder (dropped, pasted or downloaded).

use crate::error::{AppError, AppResult};
use crate::paths;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Image,
    Gif,
    Video,
    Mod,
    Effect,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Item {
    /// Stable id: a hash of `source`.
    pub id: String,
    pub kind: Kind,
    pub name: String,
    /// What the wallpaper's `Show` takes: an effect or mod name, or a file path.
    pub source: String,
    /// The URL a downloaded picture came from.
    #[serde(default)]
    pub origin: Option<String>,
    /// Seconds since 1970 when it was added; 0 for built-ins.
    #[serde(default)]
    pub added: u64,
}

#[derive(Default, Serialize, Deserialize)]
struct Index {
    items: Vec<Item>,
}

pub const IMAGES: [&str; 6] = ["png", "jpg", "jpeg", "webp", "bmp", "gif"];
pub const VIDEOS: [&str; 7] = ["mp4", "m4v", "mov", "wmv", "avi", "mkv", "webm"];
pub const MODS: [&str; 2] = ["lua", "js"];

pub fn id_of(source: &str) -> String {
    let hash = Sha256::digest(source.as_bytes());
    hash[..8].iter().map(|b| format!("{b:02x}")).collect()
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn ext(path: &Path) -> String {
    path.extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase()
}

/// The kind of a file, from its extension.
pub fn kind_of(path: &Path) -> Option<Kind> {
    let e = ext(path);
    match e.as_str() {
        "gif" => Some(Kind::Gif),
        e if IMAGES.contains(&e) => Some(Kind::Image),
        e if VIDEOS.contains(&e) => Some(Kind::Video),
        e if MODS.contains(&e) => Some(Kind::Mod),
        _ => None,
    }
}

fn load() -> AppResult<Index> {
    match std::fs::read_to_string(paths::index()?) {
        Ok(text) => Ok(serde_json::from_str(&text)?),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Index::default()),
        Err(e) => Err(e.into()),
    }
}

fn save(index: &Index) -> AppResult<()> {
    // Write then rename, so a crash never leaves half an index.
    let path = paths::index()?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(index)?)?;
    std::fs::rename(tmp, path)?;
    Ok(())
}

fn builtin(kind: Kind, name: String, source: String) -> Item {
    Item { id: id_of(&source), kind, name, source, origin: None, added: 0 }
}

/// Everything the wallpaper can show: effects, mods, then added files newest first.
/// Added files that were deleted on disk are left out.
pub fn list() -> AppResult<Vec<Item>> {
    let mut out: Vec<Item> = ascii_core::EffectKind::ALL
        .iter()
        .map(|k| builtin(Kind::Effect, k.name().to_string(), k.name().to_string()))
        .collect();
    let mut mods: Vec<PathBuf> = std::fs::read_dir(paths::mods()?)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| kind_of(p) == Some(Kind::Mod))
        .collect();
    mods.sort();
    for p in mods {
        let name = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        out.push(builtin(Kind::Mod, name.clone(), name));
    }
    let mut added: Vec<Item> = load()?.items.into_iter().filter(|i| Path::new(&i.source).is_file()).collect();
    added.sort_by_key(|i| std::cmp::Reverse(i.added));
    out.extend(added);
    Ok(out)
}

/// Checks that a picture decodes far enough to know its size (cheap, catches non-images).
pub fn check_picture(path: &Path) -> AppResult<()> {
    image::ImageReader::open(path)?
        .with_guessed_format()?
        .into_dimensions()
        .map(|_| ())
        .map_err(|e| AppError::msg(format!("{} is not a picture ascii-wall can read: {e}", name_of(path))))
}

fn name_of(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.display().to_string())
}

/// Adds a file where it is.
pub fn add_path(path: &Path, origin: Option<String>) -> AppResult<Item> {
    let kind = kind_of(path).ok_or_else(|| {
        AppError::msg(format!("{} is not a picture, video or mod (.lua, .js)", name_of(path)))
    })?;
    if !path.is_file() {
        return Err(AppError::msg(format!("{} does not exist", path.display())));
    }
    if matches!(kind, Kind::Image | Kind::Gif) {
        check_picture(path)?;
    }
    let source = path.display().to_string();
    let mut index = load()?;
    index.items.retain(|i| i.source != source);
    let name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let item = Item { id: id_of(&source), kind, name, source, origin, added: now() };
    index.items.push(item.clone());
    save(&index)?;
    Ok(item)
}

/// Saves dropped or pasted bytes into the library folder and adds them. The format comes
/// from the bytes for pictures (a pasted screenshot has no name), else from `name`.
pub fn add_bytes(name: &str, bytes: &[u8]) -> AppResult<Item> {
    let given = Path::new(name);
    let ext = match image::guess_format(bytes) {
        Ok(f) => f.extensions_str().first().copied().unwrap_or("png").to_string(),
        Err(_) => ext(given),
    };
    if kind_of(Path::new(&format!("x.{ext}"))).is_none() {
        return Err(AppError::msg(format!("{name} is not a picture, video or mod (.lua, .js)")));
    }
    let stem = given.file_stem().map(|s| s.to_string_lossy().into_owned()).filter(|s| !s.is_empty());
    let hash = id_of(&String::from_utf8_lossy(&Sha256::digest(bytes)));
    let file = format!("{}-{hash}.{ext}", stem.unwrap_or_else(|| "pasted".into()));
    let path = paths::library()?.join(sanitize(&file));
    if !path.is_file() {
        std::fs::write(&path, bytes)?;
    }
    add_path(&path, None).inspect_err(|_| {
        let _ = std::fs::remove_file(&path);
    })
}

/// Keeps a file name safe on every system.
pub fn sanitize(name: &str) -> String {
    name.chars().map(|c| if c.is_alphanumeric() || "-_.".contains(c) { c } else { '_' }).collect()
}

/// Removes an added item; a copy in the library folder is deleted too, a file the user
/// picked where it is stays.
pub fn remove(id: &str) -> AppResult<()> {
    let mut index = load()?;
    let lib = paths::library()?;
    for item in index.items.iter().filter(|i| i.id == id) {
        let path = Path::new(&item.source);
        if path.starts_with(&lib) {
            std::fs::remove_file(path).ok();
        }
    }
    index.items.retain(|i| i.id != id);
    save(&index)?;
    if let Ok(thumbs) = paths::thumbs() {
        std::fs::remove_file(thumbs.join(format!("{id}.png"))).ok();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_come_from_the_extension() {
        assert_eq!(kind_of(Path::new("a/b.JPG")), Some(Kind::Image));
        assert_eq!(kind_of(Path::new("clip.webm")), Some(Kind::Video));
        assert_eq!(kind_of(Path::new("x.gif")), Some(Kind::Gif));
        assert_eq!(kind_of(Path::new("m.lua")), Some(Kind::Mod));
        assert_eq!(kind_of(Path::new("notes.txt")), None);
    }

    #[test]
    fn ids_are_stable_and_names_are_safe() {
        assert_eq!(id_of("plasma"), id_of("plasma"));
        assert_ne!(id_of("plasma"), id_of("rain"));
        assert_eq!(sanitize("my pic?.png"), "my_pic_.png");
    }
}

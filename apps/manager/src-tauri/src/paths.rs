//! Where the manager keeps things: next to `look.toml` in the wallpaper's config folder.

use crate::error::{AppError, AppResult};
use std::path::PathBuf;

pub fn base() -> AppResult<PathBuf> {
    ascii_control::look::path()
        .and_then(|p| p.parent().map(PathBuf::from))
        .ok_or_else(|| AppError::msg("no config folder (APPDATA, XDG_CONFIG_HOME and HOME are unset)"))
}

fn dir(name: &str) -> AppResult<PathBuf> {
    let d = base()?.join(name);
    std::fs::create_dir_all(&d)?;
    Ok(d)
}

/// Imported pictures and videos (copies of dropped and pasted files, downloaded URLs).
pub fn library() -> AppResult<PathBuf> {
    dir("library")
}

/// ASCII thumbnails and previews rendered by the wallpaper binary.
pub fn thumbs() -> AppResult<PathBuf> {
    dir("thumbs")
}

pub fn mods() -> AppResult<PathBuf> {
    dir("mods")
}

/// The library index and the manager's own state.
pub fn index() -> AppResult<PathBuf> {
    Ok(base()?.join("library.json"))
}

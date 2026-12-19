//! The mods folder (`%APPDATA%\ascii-wall\mods`), seeded with the bundled examples.

use std::path::PathBuf;

/// Bundled mods: written into the folder when missing, never over a user's edit.
const BUNDLED: [(&str, &str); 10] = [
    ("snow.lua", include_str!("../../../mods/snow.lua")),
    ("gold.js", include_str!("../../../mods/gold.js")),
    ("river.lua", include_str!("../../../mods/river.lua")),
    ("sea.js", include_str!("../../../mods/sea.js")),
    ("orbits.lua", include_str!("../../../mods/orbits.lua")),
    ("magnet.js", include_str!("../../../mods/magnet.js")),
    ("nightcity.lua", include_str!("../../../mods/nightcity.lua")),
    ("moonpeak.js", include_str!("../../../mods/moonpeak.js")),
    ("aurora.lua", include_str!("../../../mods/aurora.lua")),
    ("README.md", include_str!("../../../mods/README.md")),
];

/// Media the bundled mods use. Written only when missing, like the scripts.
const BUNDLED_MEDIA: [(&str, &[u8]); 1] = [("aurora.mp4", include_bytes!("../../../mods/aurora.mp4"))];

pub fn dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join("ascii-wall").join("mods"))
}

pub fn dir_label() -> String {
    dir().map(|d| d.display().to_string()).unwrap_or_else(|| "the mods folder".into())
}

/// Writes bundled mods that are missing. Errors only cost the examples, so they are logged.
pub fn seed() {
    let Some(dir) = dir() else { return };
    if let Err(e) = std::fs::create_dir_all(&dir) {
        eprintln!("cannot create {}: {e}", dir.display());
        return;
    }
    let files = BUNDLED.iter().map(|(n, t)| (*n, t.as_bytes())).chain(BUNDLED_MEDIA);
    for (name, bytes) in files {
        let path = dir.join(name);
        if !path.exists()
            && let Err(e) = std::fs::write(&path, bytes)
        {
            eprintln!("cannot write {}: {e}", path.display());
        }
    }
}

/// `name` or `name.lua`/`name.js` in the mods folder.
pub fn find(name: &str) -> Option<PathBuf> {
    let dir = dir()?;
    if name.contains(['/', '\\']) {
        return None;
    }
    [name.to_string(), format!("{name}.lua"), format!("{name}.js")]
        .into_iter()
        .map(|n| dir.join(n))
        .find(|p| p.is_file() && ascii_script::Mod::is_mod(p))
}

/// Mod files in the folder, sorted by name, for the tray menu.
pub fn list() -> Vec<PathBuf> {
    let Some(dir) = dir() else { return Vec::new() };
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut out: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| ascii_script::Mod::is_mod(p)).collect();
    out.sort();
    out
}

//! Tray menu: pick a mod, an effect or a file, pause, quit. Commands go to the engine thread.

use crate::engine::Command;
use crate::sources::Input;
use ascii_core::{Dither, EffectKind, Mode, Render};
use rune::{Tray, TrayEvent, TrayIcon, TrayItem, TraySpec};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

fn icon() -> TrayIcon {
    // A 4x4 block of "#" dots on a 32 px icon: reads as text art at tray size.
    const S: u32 = 32;
    let mut px = vec![0u8; (S * S * 4) as usize];
    for y in 0..S {
        for x in 0..S {
            let on = (x % 8 < 5) && (y % 8 < 6) && ((x / 8 + y / 8) % 2 == 0 || x / 8 == y / 8);
            let i = ((y * S + x) * 4) as usize;
            if on {
                px[i..i + 4].copy_from_slice(&[120, 230, 160, 255]);
            }
        }
    }
    TrayIcon::rgba(S, S, px)
}

fn menu(paused: bool) -> Vec<TrayItem> {
    let mut mods: Vec<TrayItem> = crate::mods::list()
        .iter()
        .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .map(|n| TrayItem::action(format!("mod:{n}"), n))
        .collect();
    if !mods.is_empty() {
        mods.push(TrayItem::Separator);
    }
    mods.push(TrayItem::action("mods-folder", "Open mods folder"));
    vec![
        TrayItem::submenu("Mods", mods),
        TrayItem::submenu(
            "Effect",
            EffectKind::ALL.iter().map(|k| TrayItem::action(format!("effect:{}", k.name()), k.name())),
        ),
        TrayItem::submenu("Render", LOOKS.iter().map(|(id, label, _)| TrayItem::action(format!("look:{id}"), *label))),
        TrayItem::submenu(
            "Backdrop",
            BACKDROPS.iter().map(|(id, label, _)| TrayItem::action(format!("backdrop:{id}"), *label)),
        ),
        TrayItem::action("open", "Open image, video or mod…"),
        TrayItem::action("edit-look", "Edit look (look.toml)…"),
        TrayItem::Separator,
        TrayItem::check("pause", "Pause", paused),
        TrayItem::action("quit", "Quit"),
    ]
}

/// Tray render choices: id, label, override (None follows the style or mod).
const LOOKS: [(&str, &str, Option<Render>); 8] = [
    ("auto", "As the style or mod says", None),
    ("ascii", "ASCII", Some(Render { mode: Mode::Ascii, dither: Dither::None })),
    ("ascii-dither", "ASCII, dithered", Some(Render { mode: Mode::Ascii, dither: Dither::Bayer })),
    ("dotcross", "Dot Cross", Some(Render { mode: Mode::DotCross, dither: Dither::Diffuse })),
    ("blocks", "Blocks (2x2)", Some(Render { mode: Mode::Blocks, dither: Dither::Bayer })),
    ("blocks-grain", "Blocks, fine grain", Some(Render { mode: Mode::Blocks, dither: Dither::Diffuse })),
    ("braille", "Braille dots (2x4)", Some(Render { mode: Mode::Braille, dither: Dither::Bayer })),
    ("braille-grain", "Braille dots, fine grain", Some(Render { mode: Mode::Braille, dither: Dither::Diffuse })),
];

/// Tray backdrop choices: id, label, override (None follows the style or mod).
const BACKDROPS: [(&str, &str, Option<f32>); 5] = [
    ("auto", "As the style or mod says", None),
    ("off", "Off", Some(0.0)),
    ("dim", "Dim block", Some(0.3)),
    ("soft", "Soft block", Some(0.6)),
    ("full", "Full block", Some(1.0)),
];

fn pick_file(commands: Sender<Command>) {
    std::thread::spawn(move || {
        let picked = rfd::FileDialog::new()
            .set_title("Choose a wallpaper source")
            .add_filter(
                "Images, video and mods",
                &[
                    "png", "jpg", "jpeg", "webp", "bmp", "gif", "mp4", "m4v", "mov", "wmv", "avi", "mkv", "webm",
                    "lua", "js",
                ],
            )
            .pick_file();
        let Some(path) = picked else { return };
        match Input::parse(&path.to_string_lossy()) {
            Ok(input) => {
                let _ = commands.send(Command::Show(input));
            }
            Err(e) => eprintln!("{e:#}"),
        }
    });
}

/// Creates the tray. The returned value must stay alive for the icon to stay.
pub fn start(commands: Sender<Command>) -> Option<Arc<Mutex<Option<Tray>>>> {
    let slot: Arc<Mutex<Option<Tray>>> = Arc::new(Mutex::new(None));
    let paused = Arc::new(AtomicBool::new(false));
    let tray_for_cb = slot.clone();
    let commands = Mutex::new(commands);
    let spec = TraySpec::new("dev.ascii-wall", "ASCII Wallpaper", icon()).tooltip("ASCII Wallpaper").menu(menu(false));
    let tray = Tray::new(spec, move |event| {
        if let TrayEvent::MenuOpened = event {
            // New mod files show up without a restart.
            if let Ok(guard) = tray_for_cb.lock()
                && let Some(t) = guard.as_ref()
            {
                t.set_menu(menu(paused.load(Ordering::Relaxed)));
            }
            return;
        }
        let TrayEvent::Menu(id) = event else { return };
        let Ok(tx) = commands.lock().map(|c| c.clone()) else { return };
        match id.as_str() {
            "open" => pick_file(tx),
            "edit-look" => {
                // Saving the file applies it: the engine watches it.
                if let Some(path) = crate::lookfile::path() {
                    crate::lookfile::seed();
                    let _ = std::process::Command::new("notepad.exe").arg(path).spawn();
                }
            }
            "pause" => {
                let now = !paused.fetch_xor(true, Ordering::Relaxed);
                let _ = tx.send(Command::SetPaused(now));
                if let Ok(guard) = tray_for_cb.lock()
                    && let Some(t) = guard.as_ref()
                {
                    t.set_menu(menu(now));
                }
            }
            "quit" => {
                let _ = tx.send(Command::Quit);
            }
            "mods-folder" => {
                if let Some(dir) = crate::mods::dir() {
                    let _ = std::process::Command::new("explorer").arg(dir).spawn();
                }
            }
            other => {
                if let (Some(name), Some(dir)) = (other.strip_prefix("mod:"), crate::mods::dir()) {
                    let _ = tx.send(Command::Show(Input::Mod(dir.join(name))));
                } else if let Some((_, _, look)) =
                    other.strip_prefix("look:").and_then(|id| LOOKS.iter().find(|l| l.0 == id))
                {
                    let _ = tx.send(Command::SetRender(*look));
                } else if let Some((_, _, k)) =
                    other.strip_prefix("backdrop:").and_then(|id| BACKDROPS.iter().find(|b| b.0 == id))
                {
                    let _ = tx.send(Command::SetBackdrop(*k));
                } else if let Some(kind) = other.strip_prefix("effect:").and_then(EffectKind::parse) {
                    let _ = tx.send(Command::Show(Input::Effect(kind)));
                }
            }
        }
    });
    match tray {
        Ok(t) => {
            *slot.lock().ok()? = Some(t);
            Some(slot)
        }
        Err(e) => {
            eprintln!("tray unavailable: {e}");
            None
        }
    }
}

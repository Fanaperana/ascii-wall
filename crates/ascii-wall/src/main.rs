//! ASCII wallpaper: a Rune window behind the desktop icons that draws colored, animated
//! ASCII and reacts to the mouse.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod control;
mod desktop;
mod engine;
mod hook;
mod lookfile;
mod lowimpact;
mod mods;
mod settings;
mod show;
mod single;
mod snapshot;
mod sources;
mod tray;

use anyhow::{Context, Result};
use ascii_core::Atlas;
use rune::{AppSpec, Cx, El, Pixels, WindowHandle, WindowOptions, WindowSpec, el};
use std::sync::{Arc, Mutex, mpsc::channel};

struct State {
    frame: Pixels,
}

fn view(s: &State, _: &mut Cx<State>) -> El {
    el().w_full().h_full().fill(rune::Color { r: 0.0, g: 0.0, b: 0.0, a: 1.0 }).pixels(&s.frame)
}

const FONTS: [&str; 3] = ["C:/Windows/Fonts/consola.ttf", "C:/Windows/Fonts/lucon.ttf", "C:/Windows/Fonts/cour.ttf"];

pub(crate) fn font_bytes() -> Result<Vec<u8>> {
    FONTS
        .iter()
        .find_map(|p| std::fs::read(p).ok())
        .context("no monospace font found (Consolas, Lucida Console or Courier New)")
}

fn atlas(points: f32, scale: f64) -> Result<Atlas> {
    Ok(Atlas::from_font(&font_bytes()?, points * scale as f32)?)
}

fn hwnd_of(window: &WindowHandle) -> Option<isize> {
    window
        .with_raw_handle(|h| match h.as_raw() {
            rune::raw_window_handle::RawWindowHandle::Win32(w) => Some(w.hwnd.get()),
            _ => None,
        })
        .ok()
        .flatten()
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{e:#}");
        std::process::exit(2);
    }
}

fn run() -> Result<()> {
    mods::seed();
    lookfile::seed();
    let mut settings = settings::parse(std::env::args().skip(1))?;
    settings::resolve_look(&mut settings);
    if let Some(out) = settings.render.clone() {
        return snapshot::render(&settings, &atlas(settings.font_size, 1.0)?, &out);
    }

    // A desktop copy (not a windowed debug run, not a headless render) runs alone.
    if !settings.windowed && !single::claim() {
        eprintln!("another wallpaper is already running; this one exits");
        std::process::exit(3);
    }
    rune::run_windows(move |displays| {
        let display = displays.iter().find(|d| d.primary).or(displays.first()).cloned();
        let (pos, size, scale) = display.map(|d| (d.position, d.size, d.scale)).unwrap_or(((0, 0), (1920, 1080), 1.0));
        let rect = (pos.0, pos.1, size.0 as i32, size.1 as i32);
        let frame = Pixels::new();
        let (tx, rx) = channel();
        let status = control::Shared::default();
        if !settings.windowed {
            control::start(tx.clone(), status.clone());
        }
        let window_slot: Arc<Mutex<Option<WindowHandle>>> = Arc::new(Mutex::new(None));
        let hwnd_slot: Arc<Mutex<Option<isize>>> = Arc::new(Mutex::new(None));

        match atlas(settings.font_size, scale) {
            Ok(atlas) => {
                let cfg = engine::Config {
                    rect,
                    atlas,
                    font: (!settings.font_given).then(|| font_bytes().ok()).flatten().map(|bytes| engine::Font {
                        bytes,
                        scale: scale as f32,
                        points: settings.font_size,
                    }),
                    fps: settings.fps,
                    ink: settings.ink.clone(),
                    look: settings.look.clone(),
                    look_file: settings.look_file.clone(),
                    particles: settings.particles.clone(),
                    windowed: settings.windowed,
                    status: status.clone(),
                };
                let (window_q, hwnd_q) = (window_slot.clone(), hwnd_slot.clone());
                let spawned = engine::spawn(cfg, settings.input.clone(), frame.clone(), rx, move || {
                    if let Ok(Some(hwnd)) = hwnd_q.lock().map(|h| *h) {
                        desktop::detach(hwnd as _);
                    }
                    if let Ok(Some(w)) = window_q.lock().map(|w| w.clone()) {
                        w.close();
                    }
                });
                if let Err(e) = spawned {
                    eprintln!("cannot start the render thread: {e}");
                }
            }
            Err(e) => eprintln!("{e:#}"),
        }

        let options = WindowOptions::default()
            .borderless(true)
            .resizable(false)
            .position(pos)
            .physical_size(size)
            .windows(|w| w.tool_window(true).no_activate(true));
        let spec =
            AppSpec::new("ASCII Wallpaper", (size.0 as f32, size.1 as f32), || State { frame: Pixels::new() }, view);
        let (windowed, tray) = (settings.windowed, settings.tray);
        vec![WindowSpec::new("wallpaper", spec).state(State { frame }).options(options).on_created(move |window| {
            let hwnd = hwnd_of(&window);
            *window_slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(window);
            if !windowed {
                match hwnd.map(|h| desktop::attach(h as _, rect)) {
                    Some(Ok(layout)) => eprintln!("attached to desktop ({layout:?} layout)"),
                    Some(Err(e)) => eprintln!("desktop attach failed: {e}"),
                    None => eprintln!("no Win32 window handle"),
                }
                *hwnd_slot.lock().unwrap_or_else(|e| e.into_inner()) = hwnd;
            }
            if tray {
                // The tray lives as long as the process.
                std::mem::forget(tray::start(tx));
            } else {
                // The engine quits when every sender is gone; without a tray, keep this one.
                std::mem::forget(tx);
            }
        })]
    });
    Ok(())
}

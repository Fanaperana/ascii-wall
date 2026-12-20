//! Start at login: the manager registers itself (a per-user Run key on Windows) and, started
//! that way, stays in the tray and only starts the wallpaper.

use crate::error::{AppError, AppResult};
use crate::paths;
use tauri::menu::CheckMenuItem;
use tauri::{AppHandle, Manager, Wry};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

/// The argument the login entry passes: start hidden in the tray.
pub const HIDDEN: &str = "--hidden";

/// The tray's "Start at login" item, kept so the window's switch can update it.
pub struct TrayItem(pub CheckMenuItem<Wry>);

pub fn plugin() -> tauri::plugin::TauriPlugin<Wry> {
    tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, Some(vec![HIDDEN]))
}

pub fn started_hidden() -> bool {
    std::env::args().any(|a| a == HIDDEN)
}

pub fn enabled(app: &AppHandle) -> AppResult<bool> {
    app.autolaunch().is_enabled().map_err(|e| AppError::msg(format!("cannot read the login entry: {e}")))
}

/// Turns the login entry on or off and keeps the tray item in step.
pub fn set(app: &AppHandle, on: bool) -> AppResult<()> {
    let launch = app.autolaunch();
    let done = if on { launch.enable() } else { launch.disable() };
    done.map_err(|e| AppError::msg(format!("cannot change the login entry: {e}")))?;
    if let Some(item) = app.try_state::<TrayItem>() {
        item.0.set_checked(on).ok();
    }
    Ok(())
}

/// On the very first run, start at login is turned on: the wallpaper is the first thing the
/// user sees after signing in. Later runs keep the user's choice, but an entry that is on is
/// rewritten so it names this exe (after an update or a move). Dev builds never touch it, so
/// `pnpm tauri dev` cannot point the login entry at a debug exe.
pub fn first_run(app: &AppHandle) -> AppResult<()> {
    if cfg!(debug_assertions) {
        return Ok(());
    }
    let marker = paths::base()?.join("manager-login-set");
    if marker.exists() {
        return if enabled(app)? { set(app, true) } else { Ok(()) };
    }
    set(app, true)?;
    std::fs::write(marker, "start at login was turned on at first run\n")?;
    Ok(())
}

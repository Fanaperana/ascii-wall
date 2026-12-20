//! The manager: a window to pick and tune the wallpaper, and the tray icon that opens it.
//! Commands talk to the running wallpaper over `ascii_control`; look changes go through
//! `look.toml`, which the wallpaper also reads.

mod error;
mod fetch;
mod library;
mod login;
mod look;
mod paths;
mod wall;

use ascii_control::{Request, Status};
use error::{AppError, AppResult};
use library::Item;
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, WindowEvent};

/// One headless render at a time: each is a whole wallpaper process.
static RENDER: Mutex<()> = Mutex::new(());

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> AppResult<T> + Send + 'static) -> AppResult<T> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| AppError::msg(format!("task failed: {e}")))?
}

fn last_file() -> AppResult<PathBuf> {
    Ok(paths::base()?.join("manager-last-source.txt"))
}

fn last_source() -> Option<String> {
    std::fs::read_to_string(last_file().ok()?).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

#[tauri::command]
async fn wall_status() -> AppResult<Option<Status>> {
    blocking(wall::status).await
}

#[tauri::command]
async fn wall_start() -> AppResult<Status> {
    blocking(|| wall::start(last_source().as_deref())).await
}

#[tauri::command]
async fn wall_stop() -> AppResult<()> {
    blocking(wall::stop).await
}

#[tauri::command]
async fn wall_show(source: String) -> AppResult<Status> {
    blocking(move || {
        match wall::status()? {
            None => {
                wall::start(Some(&source))?;
            }
            Some(_) => wall::send(&Request::Show { source: source.clone() })?,
        }
        std::fs::write(last_file()?, &source)?;
        wall::status()?.ok_or_else(|| AppError::msg("the wallpaper stopped"))
    })
    .await
}

#[tauri::command]
async fn wall_pause(paused: bool) -> AppResult<()> {
    blocking(move || wall::send(&Request::Pause { paused })).await
}

#[tauri::command]
async fn library_list() -> AppResult<Vec<Item>> {
    blocking(library::list).await
}

#[derive(Serialize)]
struct Added {
    items: Vec<Item>,
    errors: Vec<String>,
}

#[tauri::command]
async fn library_add_paths(paths: Vec<String>) -> AppResult<Added> {
    blocking(move || {
        let (mut items, mut errors) = (Vec::new(), Vec::new());
        for p in paths {
            match library::add_path(Path::new(&p), None) {
                Ok(item) => items.push(item),
                Err(e) => errors.push(e.to_string()),
            }
        }
        Ok(Added { items, errors })
    })
    .await
}

/// Dropped or pasted file contents, sent as the raw request body with the file name in
/// the `x-name` header (JSON arrays of bytes are slow for a video).
#[tauri::command]
async fn library_add_bytes(request: tauri::ipc::Request<'_>) -> AppResult<Item> {
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err(AppError::msg("expected the file contents as raw bytes"));
    };
    let name = request.headers().get("x-name").and_then(|v| v.to_str().ok()).map(percent_decode);
    let name = name.unwrap_or_else(|| "pasted".into());
    let bytes = bytes.clone();
    blocking(move || library::add_bytes(&name, &bytes)).await
}

/// Undoes the frontend's `encodeURIComponent` (headers are ASCII only).
fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = |b: u8| (b as char).to_digit(16);
        match (bytes[i], bytes.get(i + 1).copied().and_then(hex), bytes.get(i + 2).copied().and_then(hex)) {
            (b'%', Some(h), Some(l)) => {
                out.push((h * 16 + l) as u8);
                i += 3;
            }
            (b, _, _) => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[derive(Serialize)]
struct FromUrl {
    item: Item,
    /// The network failed and an earlier download was used.
    cached: bool,
}

#[tauri::command]
async fn library_add_url(url: String) -> AppResult<FromUrl> {
    let fetched = fetch::image(&url).await?;
    let item = blocking(move || library::add_path(&fetched.path, Some(url))).await?;
    Ok(FromUrl { item, cached: fetched.cached })
}

#[tauri::command]
async fn library_remove(id: String) -> AppResult<()> {
    blocking(move || library::remove(&id)).await
}

/// The ASCII thumbnail of a source, rendered once and kept.
#[tauri::command]
async fn thumb(source: String) -> AppResult<String> {
    blocking(move || {
        let out = paths::thumbs()?.join(format!("{}.png", library::id_of(&source)));
        if !out.is_file() {
            let _one = RENDER.lock().unwrap_or_else(|e| e.into_inner());
            wall::render(&source, &out, (480, 300), 1.0)?;
        }
        data_url(&out)
    })
    .await
}

/// A PNG as a `data:` URL: works in every webview with no file-access scope to configure.
fn data_url(path: &Path) -> AppResult<String> {
    use base64::Engine;
    let bytes = std::fs::read(path)?;
    Ok(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
}

/// A fresh render of `source` with the current look, for the panel's preview.
#[tauri::command]
async fn preview(source: String, width: u32, height: u32) -> AppResult<String> {
    blocking(move || {
        let _one = RENDER.lock().unwrap_or_else(|e| e.into_inner());
        let dir = paths::thumbs()?;
        let stamp =
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
        let out = dir.join(format!("preview-{stamp}.png"));
        wall::render(&source, &out, (width.clamp(160, 1920), height.clamp(100, 1200)), 1.0)?;
        let url = data_url(&out);
        std::fs::remove_file(&out).ok();
        url
    })
    .await
}

#[tauri::command]
fn look_schema() -> Vec<look::Knob> {
    look::schema()
}

#[tauri::command]
async fn look_values() -> AppResult<BTreeMap<String, Value>> {
    blocking(look::values).await
}

#[tauri::command]
async fn look_set(key: String, value: Value) -> AppResult<()> {
    blocking(move || {
        look::set(&key, &value)?;
        if wall::status()?.is_none() {
            return Ok(());
        }
        wall::send(&Request::ReloadLook)
    })
    .await
}

#[tauri::command]
fn login_get(app: AppHandle) -> AppResult<bool> {
    login::enabled(&app)
}

#[tauri::command]
fn login_set(app: AppHandle, on: bool) -> AppResult<()> {
    login::set(&app, on)
}

fn show_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

fn tray(app: &tauri::App) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open manager", true, None::<&str>)?;
    let pause = CheckMenuItem::with_id(app, "pause", "Pause wallpaper", true, false, None::<&str>)?;
    let at_login = login::enabled(app.handle()).unwrap_or(false);
    let login_item = CheckMenuItem::with_id(app, "login", "Start at login", true, at_login, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&open, &pause, &login_item, &sep, &quit])?;
    app.manage(login::TrayItem(login_item.clone()));
    let mut builder = TrayIconBuilder::with_id("main").tooltip("ASCII Wall").menu(&menu).show_menu_on_left_click(false);
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder
        .on_menu_event(move |app, event| match event.id().as_ref() {
            "open" => show_window(app),
            "pause" => {
                let paused = pause.is_checked().unwrap_or(false);
                std::thread::spawn(move || wall::send(&Request::Pause { paused }).ok());
            }
            "login" => {
                let on = login_item.is_checked().unwrap_or(false);
                if let Err(e) = login::set(app, on) {
                    eprintln!("{e}");
                }
            }
            "quit" => {
                wall::stop().ok();
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                show_window(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // A second launch (from the Start menu while the login copy runs) opens the first one.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show_window(app)))
        .plugin(tauri_plugin_dialog::init())
        .plugin(login::plugin())
        .setup(|app| {
            if let Err(e) = login::first_run(app.handle()) {
                eprintln!("{e}");
            }
            match look::complete() {
                Ok(true) => eprintln!("look.toml: filled in the missing keys"),
                Ok(false) => {}
                Err(e) => eprintln!("look.toml: {e}"),
            }
            tray(app)?;
            // The window starts hidden (tauri.conf.json): a login start stays in the tray.
            if !login::started_hidden() {
                show_window(app.handle());
            }
            // The wallpaper runs while the manager runs; start it on the last source.
            std::thread::spawn(|| {
                if let Err(e) = wall::start(last_source().as_deref()) {
                    eprintln!("cannot start the wallpaper: {e}");
                }
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the window keeps the manager in the tray.
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            wall_status,
            wall_start,
            wall_stop,
            wall_show,
            wall_pause,
            library_list,
            library_add_paths,
            library_add_bytes,
            library_add_url,
            library_remove,
            thumb,
            preview,
            look_schema,
            look_values,
            look_set,
            login_get,
            login_set,
        ])
        .run(tauri::generate_context!())
        .unwrap_or_else(|e| eprintln!("the manager failed: {e}"));
}

#[cfg(test)]
mod tests {
    #[test]
    fn percent_decode_undoes_encode_uri_component() {
        assert_eq!(super::percent_decode("my%20photo%E2%9C%93.png"), "my photo✓.png");
        assert_eq!(super::percent_decode("100%"), "100%");
    }
}

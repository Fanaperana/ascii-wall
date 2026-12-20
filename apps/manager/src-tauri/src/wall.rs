//! The running wallpaper: find its binary, start it, send it requests, and run it headless
//! to render thumbnails and previews (the same code path as the desktop, so they match).

use crate::error::{AppError, AppResult};
use ascii_control::{LinkError, Reply, Request, Status, link::SOCKET};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[cfg(windows)]
const EXE: &str = "ascii-wall.exe";
#[cfg(not(windows))]
const EXE: &str = "ascii-wall";

/// The wallpaper binary: `ASCII_WALL_EXE`, then next to the manager, then the repository's
/// release build (for `pnpm tauri dev`).
pub fn exe() -> AppResult<PathBuf> {
    let beside = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join(EXE)));
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../target/release").join(EXE);
    std::env::var_os("ASCII_WALL_EXE")
        .map(PathBuf::from)
        .into_iter()
        .chain(beside)
        .chain([repo])
        .find(|p| p.is_file())
        .ok_or_else(|| AppError::msg(format!("cannot find {EXE}: put it next to the manager or set ASCII_WALL_EXE")))
}

fn quiet(cmd: &mut Command) -> &mut Command {
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW: no console flashes for the headless renders.
        cmd.creation_flags(0x0800_0000);
    }
    cmd
}

/// The wallpaper's status, or None when it is not running.
pub fn status() -> AppResult<Option<Status>> {
    match ascii_control::request(SOCKET, &Request::Status) {
        Ok(Reply::Status(s)) => Ok(Some(s)),
        Ok(other) => Err(AppError::msg(format!("unexpected reply {other:?}"))),
        Err(LinkError::NotRunning) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// Sends a request that answers Done or Failed.
pub fn send(req: &Request) -> AppResult<()> {
    match ascii_control::request(SOCKET, req)? {
        Reply::Failed { message } => Err(AppError::Msg(message)),
        _ => Ok(()),
    }
}

/// Starts the wallpaper (without its own tray: the manager has one) unless it runs, and
/// waits until it answers.
pub fn start(source: Option<&str>) -> AppResult<Status> {
    if let Some(s) = status()? {
        return Ok(s);
    }
    let mut cmd = Command::new(exe()?);
    cmd.args(source).arg("--no-tray");
    quiet(&mut cmd).spawn()?;
    let deadline = Instant::now() + Duration::from_secs(8);
    while Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(100));
        if let Some(s) = status()? {
            return Ok(s);
        }
    }
    Err(AppError::msg("the wallpaper started but does not answer; see its log"))
}

/// Asks it to quit and waits until the socket is free, so a restart can take it.
pub fn stop() -> AppResult<()> {
    match send(&Request::Quit) {
        Err(AppError::Link(LinkError::NotRunning)) => return Ok(()),
        other => other?,
    }
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if status()?.is_none() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err(AppError::msg("the wallpaper did not quit"))
}

/// Renders `source` headless into the PNG `out`, `seconds` into the animation.
pub fn render(source: &str, out: &Path, size: (u32, u32), seconds: f32) -> AppResult<()> {
    let mut cmd = Command::new(exe()?);
    cmd.arg(source).arg("--render").arg(out).arg("--size").arg(format!("{}x{}", size.0, size.1));
    cmd.arg("--seconds").arg(seconds.to_string());
    let mut child = quiet(&mut cmd).spawn()?;
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        if let Some(code) = child.try_wait()? {
            return if code.success() && out.is_file() {
                Ok(())
            } else {
                Err(AppError::msg(format!("cannot render {source} ({code})")))
            };
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            return Err(AppError::msg(format!("rendering {source} took over 30 s")));
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

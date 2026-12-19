//! Mod scripting: one `.lua` or `.js` file is one wallpaper. Both languages get the same
//! `wall` drawing API and the same hooks: `setup(e)`, `frame(e)`, `move(e)`, `click(e)`.

mod decode;
mod js;
mod lua;
mod value;

pub use decode::{ModConfig, SourceRef};
pub use value::Value;

use ascii_core::Cmd;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

#[derive(Debug, thiserror::Error)]
pub enum ModError {
    #[error("cannot read mod {path}: {source}")]
    Read { path: PathBuf, source: std::io::Error },
    #[error("mod {0} must end in .lua or .js")]
    Language(PathBuf),
    #[error("{0}")]
    Script(String),
}

/// Time a hook may run before it is stopped (Lua); PsychoScript applies its own limit.
const BUDGET: Duration = Duration::from_millis(40);

enum Host {
    Lua(lua::LuaHost),
    Js(js::JsHost),
}

impl Host {
    fn start(path: &Path, source: &str) -> Result<Self, String> {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        match path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() {
            Some("lua") => lua::LuaHost::new(source, &name).map(Host::Lua),
            Some("js") => js::JsHost::new(source, &name).map(Host::Js),
            _ => Err("unknown language".into()),
        }
    }

    fn call(&mut self, hook: &str, arg: &Value) -> Result<(Value, Value), String> {
        match self {
            Host::Lua(h) => h.call(hook, arg, BUDGET),
            Host::Js(h) => h.call(hook, arg),
        }
    }
}

/// Grid facts a hook sees.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub t: f32,
    pub dt: f32,
    pub cols: u32,
    pub rows: u32,
    /// Pointer in cells, when it is over the desktop.
    pub mouse: Option<(f32, f32)>,
}

pub struct Mod {
    path: PathBuf,
    host: Host,
    modified: Option<SystemTime>,
    error: Option<String>,
    last_check: Instant,
}

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

fn setup(host: &mut Host, path: &Path, cols: u32, rows: u32) -> Result<ModConfig, String> {
    let arg = Value::map([("cols", Value::Num(cols as f64)), ("rows", Value::Num(rows as f64))]);
    let (ret, _) = host.call("setup", &arg)?;
    let dir = path.parent().unwrap_or(Path::new("."));
    decode::config(&ret, dir)
}

impl Mod {
    pub fn is_mod(path: &Path) -> bool {
        matches!(path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref(), Some("lua" | "js"))
    }

    /// Loads, starts and runs `setup`. `cols`/`rows` are the grid the mod will draw on.
    pub fn load(path: &Path, cols: u32, rows: u32) -> Result<(Self, ModConfig), ModError> {
        if !Self::is_mod(path) {
            return Err(ModError::Language(path.to_path_buf()));
        }
        let source =
            std::fs::read_to_string(path).map_err(|source| ModError::Read { path: path.to_path_buf(), source })?;
        let mut host = Host::start(path, &source).map_err(ModError::Script)?;
        let config = setup(&mut host, path, cols, rows).map_err(ModError::Script)?;
        let m =
            Self { path: path.to_path_buf(), host, modified: modified(path), error: None, last_check: Instant::now() };
        Ok((m, config))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
    /// The last script error, shown on the wallpaper until the mod runs cleanly again.
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Reloads when the file changed (checked at most twice a second). A broken new version
    /// keeps the old one running and sets [`Mod::error`].
    pub fn reload_if_changed(&mut self, cols: u32, rows: u32) -> Option<ModConfig> {
        if self.last_check.elapsed() < Duration::from_millis(500) {
            return None;
        }
        self.last_check = Instant::now();
        let now = modified(&self.path);
        if now == self.modified {
            return None;
        }
        self.modified = now;
        let source = match std::fs::read_to_string(&self.path) {
            Ok(s) => s,
            Err(e) => {
                self.error = Some(e.to_string());
                return None;
            }
        };
        let started =
            Host::start(&self.path, &source).and_then(|mut h| setup(&mut h, &self.path, cols, rows).map(|c| (h, c)));
        match started {
            Ok((host, config)) => {
                self.host = host;
                self.error = None;
                Some(config)
            }
            Err(e) => {
                self.error = Some(e);
                None
            }
        }
    }

    fn run(&mut self, hook: &str, arg: Value) -> Vec<Cmd> {
        match self.host.call(hook, &arg) {
            Ok((_, cmds)) => {
                let (cmds, problem) = decode::commands(&cmds);
                if let Some(p) = problem {
                    self.error = Some(p);
                }
                cmds
            }
            Err(e) => {
                self.error = Some(e);
                Vec::new()
            }
        }
    }

    pub fn frame(&mut self, f: Frame) -> Vec<Cmd> {
        let mouse = match f.mouse {
            Some((x, y)) => Value::map([("x", Value::Num(x as f64)), ("y", Value::Num(y as f64))]),
            None => Value::Nil,
        };
        let arg = Value::map([
            ("t", Value::Num(f.t as f64)),
            ("dt", Value::Num(f.dt as f64)),
            ("cols", Value::Num(f.cols as f64)),
            ("rows", Value::Num(f.rows as f64)),
            ("mouse", mouse),
        ]);
        self.run("frame", arg)
    }

    pub fn pointer(&mut self, hook: PointerHook, x: f32, y: f32, t: f32) -> Vec<Cmd> {
        let arg = Value::map([("x", Value::Num(x as f64)), ("y", Value::Num(y as f64)), ("t", Value::Num(t as f64))]);
        self.run(hook.name(), arg)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerHook {
    Move,
    Click,
}

impl PointerHook {
    fn name(self) -> &'static str {
        match self {
            Self::Move => "move",
            Self::Click => "click",
        }
    }
}

#[cfg(test)]
mod tests;

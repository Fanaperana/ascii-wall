//! The render loop, on its own thread: input → scene step → raster → `Pixels`.
//! Rune only shows the finished frame, so the UI thread never waits on ASCII work.

use crate::hook::{self, MouseEvent};
use crate::sources::{self, Input};
use ascii_core::{Atlas, ColorMode, Pointer, Ramp, RgbaFrame, Scene, draw_into};
use rune::Pixels;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

pub enum Command {
    Show(Input),
    SetPaused(bool),
    Quit,
}

pub struct Config {
    /// Screen rect of the wallpaper in physical pixels: x, y, width, height.
    pub rect: (i32, i32, i32, i32),
    pub atlas: Atlas,
    pub fps: u32,
    pub colors: ColorMode,
    pub ramp: Ramp,
    /// Skip the over-desktop and covered-desktop checks (windowed debug mode).
    pub windowed: bool,
}

struct Loaded {
    scene: Scene,
    video: Option<Receiver<(RgbaFrame, f32)>>,
}

/// How often to check whether a maximized window hides the desktop.
const VISIBILITY_EVERY: Duration = Duration::from_millis(500);

pub fn spawn(
    cfg: Config,
    input: Input,
    frame: Pixels,
    commands: Receiver<Command>,
    on_quit: impl FnOnce() + Send + 'static,
) -> std::io::Result<()> {
    std::thread::Builder::new()
        .name("ascii-engine".into())
        .spawn(move || run(cfg, input, frame, commands, on_quit))
        .map(|_| ())
}

fn load(cfg: &Config, input: &Input) -> Option<Loaded> {
    let size = cfg.atlas.grid_for(cfg.rect.2 as u32, cfg.rect.3 as u32);
    let source = match sources::load(input) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{e:#}");
            return None;
        }
    };
    let scene = Scene::new(source, size, cfg.atlas.aspect(), cfg.ramp.clone(), cfg.colors);
    let video = match input {
        Input::Video(path) => {
            let (tx, rx) = channel();
            // About 4 source pixels per cell: enough for the area average.
            let max_size = (size.cols.max(size.rows) * 4).min(1920);
            if let Err(e) = sources::video::start(path, max_size, tx) {
                eprintln!("{e:#}");
                return None;
            }
            Some(rx)
        }
        _ => None,
    };
    eprintln!("showing {} on a {}x{} grid", input.label(), size.cols, size.rows);
    Some(Loaded { scene, video })
}

fn run(cfg: Config, input: Input, frame: Pixels, commands: Receiver<Command>, on_quit: impl FnOnce()) {
    let mouse = hook::start();
    let Some(mut loaded) = load(&cfg, &input).or_else(|| load(&cfg, &Input::Effect(ascii_core::EffectKind::Plasma)))
    else {
        return;
    };
    let (w, h) = (cfg.rect.2 as u32, cfg.rect.3 as u32);
    let mut spare: Vec<u8> = Vec::new();
    let tick = Duration::from_secs_f64(1.0 / cfg.fps.clamp(1, 120) as f64);
    let (cw, ch) = cfg.atlas.cell();
    let mut paused = false;
    let mut visible = true;
    let mut last_visibility = Instant::now().checked_sub(VISIBILITY_EVERY).unwrap_or_else(Instant::now);
    let mut last = Instant::now();
    let mut stats = (0u32, Duration::ZERO, Instant::now());

    loop {
        let started = Instant::now();
        loop {
            match commands.try_recv() {
                Ok(Command::Show(input)) => {
                    if let Some(l) = load(&cfg, &input) {
                        loaded = l;
                    }
                }
                Ok(Command::SetPaused(p)) => paused = p,
                Ok(Command::Quit) | Err(TryRecvError::Disconnected) => {
                    on_quit();
                    return;
                }
                Err(TryRecvError::Empty) => break,
            }
        }
        if !cfg.windowed && started - last_visibility >= VISIBILITY_EVERY {
            visible = hook::desktop_visible(cfg.rect);
            last_visibility = started;
        }
        if let Some(rx) = &loaded.video {
            // Bounded per tick so a fast decoder never stalls a frame.
            for _ in 0..8 {
                let Ok((f, d)) = rx.try_recv() else { break };
                loaded.scene.push_frame(&f, d);
            }
        }
        if let Some(rx) = &mouse {
            let mut pointer = None;
            for e in rx.try_iter() {
                let (x, y, down) = match e {
                    MouseEvent::Move { x, y } => (x, y, false),
                    MouseEvent::Down { x, y } => (x, y, true),
                };
                let inside =
                    x >= cfg.rect.0 && y >= cfg.rect.1 && x < cfg.rect.0 + cfg.rect.2 && y < cfg.rect.1 + cfg.rect.3;
                let shown = inside && (cfg.windowed || hook::over_desktop(x, y));
                let p = Pointer { col: (x - cfg.rect.0) as f32 / cw as f32, row: (y - cfg.rect.1) as f32 / ch as f32 };
                pointer = Some(shown.then_some(p));
                if down && shown {
                    loaded.scene.field_mut().click(p);
                }
            }
            if let Some(p) = pointer {
                loaded.scene.field_mut().set_pointer(p);
            }
        }

        let now = Instant::now();
        let dt = (now - last).as_secs_f32();
        last = now;
        if !paused && visible && loaded.scene.step(dt) {
            let t0 = Instant::now();
            // Double buffer: Pixels hands back the previous frame's bytes for reuse.
            let mut out = std::mem::take(&mut spare);
            draw_into(&mut out, w, h, &cfg.atlas, loaded.scene.size(), loaded.scene.glyphs());
            spare = frame.replace(w, h, out);
            stats.0 += 1;
            stats.1 += t0.elapsed();
        }
        if stats.2.elapsed() >= Duration::from_secs(10) && stats.0 > 0 {
            eprintln!(
                "engine: {} frames in 10 s, raster {:.2} ms/frame",
                stats.0,
                stats.1.as_secs_f64() * 1000.0 / stats.0 as f64
            );
            stats = (0, Duration::ZERO, Instant::now());
        }
        // Paused, hidden or resting: wake rarely, but fast enough to catch the mouse.
        let idle = paused || !visible;
        let wait = if idle { Duration::from_millis(100) } else { tick.saturating_sub(started.elapsed()) };
        std::thread::sleep(wait);
    }
}

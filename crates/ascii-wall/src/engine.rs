//! The render loop, on its own background-priority thread: input → show tick → raster →
//! `Pixels`. Rune only presents the finished frame, so the UI thread never waits on ASCII
//! work, and the pacer slows the loop down whenever the user's apps need the machine.

use crate::hook::{self, MouseEvent};
use crate::lookfile;
use crate::lowimpact::Load;
use crate::show::{PointerInput, Show};
use crate::sources::Input;
use ascii_core::{Atlas, Ink, Look, Pacer, ParticleSpec, Pointer, Raster, Render};
use rune::Pixels;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

pub enum Command {
    Show(Input),
    SetPaused(bool),
    /// Render mode override from the tray; None follows the style or mod.
    /// Override the render mode and dither (None: back to the style's).
    SetRender(Option<Render>),
    /// Override the backdrop strength (None: back to the style's).
    SetBackdrop(Option<f32>),
    /// Re-read `look.toml` now.
    ReloadLook,
    Quit,
}

/// The font behind the atlas, kept so a `font_size` change in `look.toml` rebuilds the atlas live.
pub struct Font {
    pub bytes: Vec<u8>,
    /// Display scale: atlas pixels = points * scale.
    pub scale: f32,
    pub points: f32,
}

pub struct Config {
    /// Screen rect of the wallpaper in physical pixels: x, y, width, height.
    pub rect: (i32, i32, i32, i32),
    pub atlas: Atlas,
    /// None when `--font-size` fixed the size: look.toml then does not change it.
    pub font: Option<Font>,
    pub fps: u32,
    pub ink: Ink,
    pub particles: Option<ParticleSpec>,
    pub look: Look,
    /// The `look.toml` in use: watched, and applied to pictures, videos and effects.
    pub look_file: Option<std::path::PathBuf>,
    /// Skip the over-desktop and covered-desktop checks (windowed debug mode).
    pub windowed: bool,
    /// What the control socket reports; the engine keeps it current.
    pub status: crate::control::Shared,
}

/// How often to check whether a maximized window hides the desktop, and to read system load.
const CHECK_EVERY: Duration = Duration::from_millis(500);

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

fn open(cfg: &Config, input: &Input) -> Option<Show> {
    let size = cfg.atlas.grid_for(cfg.rect.2 as u32, cfg.rect.3 as u32);
    match Show::open(input, size, cfg.atlas.aspect(), &cfg.ink, cfg.particles.as_ref(), cfg.look.clone()) {
        Ok(show) => {
            eprintln!("showing {} on a {}x{} grid", input.label(), size.cols, size.rows);
            crate::settings::save_last(input);
            Some(show)
        }
        Err(e) => {
            eprintln!("{e:#}");
            None
        }
    }
}

/// Rebuilds the atlas when look.toml asks for another font size. True when it changed.
fn resize_font(cfg: &mut Config, points: Option<f32>) -> bool {
    let (Some(font), Some(points)) = (&mut cfg.font, points) else { return false };
    if points == font.points {
        return false;
    }
    match Atlas::from_font(&font.bytes, points * font.scale) {
        Ok(atlas) => {
            cfg.atlas = atlas;
            font.points = points;
            true
        }
        Err(e) => {
            eprintln!("look.toml: font_size {points}: {e}");
            false
        }
    }
}

fn report(cfg: &Config, change: impl FnOnce(&mut ascii_control::Status)) {
    change(&mut cfg.status.lock().unwrap_or_else(|e| e.into_inner()));
}

fn run(mut cfg: Config, input: Input, frame: Pixels, commands: Receiver<Command>, on_quit: impl FnOnce()) {
    let mouse = hook::start();
    let fallback = Input::Effect(ascii_core::EffectKind::Plasma);
    let Some(mut show) = open(&cfg, &input).or_else(|| open(&cfg, &fallback)) else { return };
    let mut current = input;
    let (w, h) = (cfg.rect.2 as u32, cfg.rect.3 as u32);
    let mut raster = Raster::new(w, h);
    let mut spare: Vec<u8> = Vec::new();
    let (mut cw, mut ch) = cfg.atlas.cell();
    let mut pacer = Pacer::new(show.fps.unwrap_or(cfg.fps));
    let mut look_watch = cfg.look_file.clone().map(lookfile::Watcher::new);
    report(&cfg, |st| {
        st.version = ascii_control::protocol::VERSION;
        st.pid = std::process::id();
        st.source = current.arg();
        st.look_file = cfg.look_file.as_ref().map(|p| p.display().to_string());
    });
    let mut load = Load::new();
    let mut paused = false;
    let mut visible = true;
    let mut last_check = Instant::now().checked_sub(CHECK_EVERY).unwrap_or_else(Instant::now);
    let mut last = Instant::now();
    let mut work_ms = 0.0f32;
    let mut stats = (0u32, Duration::ZERO, Instant::now());
    // Gaps between drawn frames this period: uneven gaps are what the eye sees as stutter.
    let mut gaps: Vec<f32> = Vec::new();
    let mut last_frame: Option<Instant> = None;

    loop {
        let started = Instant::now();
        loop {
            match commands.try_recv() {
                Ok(Command::Show(input)) => {
                    if let Some(s) = open(&cfg, &input) {
                        show = s;
                        pacer = Pacer::new(show.fps.unwrap_or(cfg.fps));
                        current = input;
                        report(&cfg, |st| st.source = current.arg());
                    }
                }
                Ok(cmd @ (Command::SetRender(_) | Command::SetBackdrop(_))) => {
                    match cmd {
                        Command::SetRender(r) => cfg.look.render = r,
                        Command::SetBackdrop(b) => cfg.look.backdrop = b,
                        _ => {}
                    }
                    // The sub-pixel grid is fixed per scene, so rebuild the current one.
                    if let Some(s) = open(&cfg, &current) {
                        show = s;
                        pacer = Pacer::new(show.fps.unwrap_or(cfg.fps));
                    }
                }
                Ok(Command::SetPaused(p)) => {
                    paused = p;
                    report(&cfg, |st| st.paused = p);
                }
                Ok(Command::ReloadLook) => {
                    if let Some(watch) = &mut look_watch {
                        watch.force();
                    }
                }
                Ok(Command::Quit) | Err(TryRecvError::Disconnected) => {
                    on_quit();
                    return;
                }
                Err(TryRecvError::Empty) => break,
            }
        }
        if let Some(watch) = &mut look_watch
            && watch.changed()
        {
            // The new look applies to everything but mods, which keep their own style.
            let entries = lookfile::load(watch.path());
            let mut ink = Ink::default();
            for e in lookfile::apply(&mut ink, &entries) {
                eprintln!("look.toml: {e}");
            }
            cfg.ink = ink;
            let resized = resize_font(&mut cfg, lookfile::font_size(&entries));
            if resized {
                (cw, ch) = cfg.atlas.cell();
            }
            // A new font size changes the grid, so mods are rebuilt too.
            if (resized || !matches!(current, Input::Mod(_)))
                && let Some(s) = open(&cfg, &current)
            {
                show = s;
                pacer = Pacer::new(show.fps.unwrap_or(cfg.fps));
                eprintln!("look.toml reloaded");
            }
        }
        if started - last_check >= CHECK_EVERY {
            if !cfg.windowed {
                visible = hook::desktop_visible(cfg.rect);
            }
            pacer.update(load.sample(), work_ms);
            last_check = started;
        }

        let mut pointer = PointerInput::default();
        if let Some(rx) = &mouse {
            for e in rx.try_iter() {
                let (x, y, down) = match e {
                    MouseEvent::Move { x, y } => (x, y, false),
                    MouseEvent::Down { x, y } => (x, y, true),
                };
                let inside =
                    x >= cfg.rect.0 && y >= cfg.rect.1 && x < cfg.rect.0 + cfg.rect.2 && y < cfg.rect.1 + cfg.rect.3;
                let shown = inside && (cfg.windowed || hook::over_desktop(x, y));
                let p = Pointer { col: (x - cfg.rect.0) as f32 / cw as f32, row: (y - cfg.rect.1) as f32 / ch as f32 };
                pointer.moved = Some(shown.then_some(p));
                if down && shown {
                    pointer.clicks.push(p);
                }
            }
        }

        let now = Instant::now();
        let dt = (now - last).as_secs_f32();
        last = now;
        if paused || !visible {
            // Keep decoding a video in the background so it is ready, but draw nothing.
            show.pull_video(2);
        } else if show.tick(dt, pointer) {
            // Double buffer: Pixels hands back the previous frame's bytes for reuse, and the
            // raster repaints only the cells that changed since it last drew into them.
            let mut out = std::mem::take(&mut spare);
            raster.draw(&mut out, &cfg.atlas, show.scene.size(), show.scene.glyphs());
            spare = frame.replace(w, h, out);
            stats.0 += 1;
            let shown = Instant::now();
            if let Some(prev) = last_frame {
                gaps.push((shown - prev).as_secs_f32() * 1000.0);
            }
            last_frame = Some(shown);
        } else {
            last_frame = None;
        }
        let spent = started.elapsed();
        work_ms = spent.as_secs_f32() * 1000.0;
        stats.1 += spent;
        if stats.2.elapsed() >= Duration::from_secs(10) {
            if stats.0 > 0 {
                gaps.sort_by(f32::total_cmp);
                let at = |q: usize| gaps.get((gaps.len() * q / 100).min(gaps.len().saturating_sub(1))).copied();
                eprintln!(
                    "engine: {} frames in 10 s, {:.2} ms/frame, pacer {:.0} fps, gap p50 {:.1} p95 {:.1} max {:.1} ms",
                    stats.0,
                    stats.1.as_secs_f64() * 1000.0 / stats.0 as f64,
                    pacer.fps(),
                    at(50).unwrap_or(0.0),
                    at(95).unwrap_or(0.0),
                    gaps.last().copied().unwrap_or(0.0)
                );
            }
            stats = (0, Duration::ZERO, Instant::now());
            gaps.clear();
        }
        // Paused or hidden: wake rarely, but often enough to notice the desktop again.
        let tick = Duration::from_secs_f32(1.0 / pacer.fps());
        let wait = if paused || !visible { Duration::from_millis(150) } else { tick.saturating_sub(spent) };
        std::thread::sleep(wait);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(font: Option<Font>) -> Option<Config> {
        let bytes = crate::font_bytes().ok()?;
        Some(Config {
            rect: (0, 0, 640, 400),
            atlas: Atlas::from_font(&bytes, 12.0).ok()?,
            font: font.map(|f| Font { bytes, ..f }),
            fps: 30,
            ink: Ink::default(),
            particles: None,
            look: Look::default(),
            look_file: None,
            windowed: true,
            status: Default::default(),
        })
    }

    #[test]
    fn a_new_font_size_rebuilds_the_atlas_in_place() {
        let Some(mut cfg) = config(Some(Font { bytes: Vec::new(), scale: 1.0, points: 12.0 })) else { return };
        let small = cfg.atlas.cell();
        assert!(!resize_font(&mut cfg, Some(12.0)), "same size: no rebuild");
        assert!(!resize_font(&mut cfg, None), "no font_size key: no rebuild");
        assert!(resize_font(&mut cfg, Some(24.0)));
        let big = cfg.atlas.cell();
        assert!(big.0 > small.0 && big.1 > small.1, "{small:?} -> {big:?}");
    }

    #[test]
    fn a_size_fixed_by_the_flag_ignores_look_toml() {
        let Some(mut cfg) = config(None) else { return };
        assert!(!resize_font(&mut cfg, Some(24.0)));
    }
}

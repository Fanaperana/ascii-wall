//! One thing on the wallpaper: a source (effect, image, GIF, video) or a mod script that
//! picks its own source and draws over it. Used by the live engine and by `--render`.

use crate::sources::{self, Input};
use anyhow::{Result, bail};
use ascii_core::{Cmd, GridSize, Ink, ParticleSpec, Pointer, Render, Rgb, RgbaFrame, Scene, Source};
use ascii_script::{Frame, Mod, ModConfig, PointerHook, SourceRef};
use std::sync::mpsc::{Receiver, channel};

/// Pointer input for one tick, already coalesced: the last move and every click.
#[derive(Clone, Debug, Default)]
pub struct PointerInput {
    /// `Some(None)` means the pointer left the desktop.
    pub moved: Option<Option<Pointer>>,
    pub clicks: Vec<Pointer>,
}

pub struct Show {
    pub scene: Scene,
    video: Option<VideoRx>,
    script: Option<Mod>,
    pointer: Option<Pointer>,
    aspect: f32,
    /// Frame rate a mod asked for.
    pub fps: Option<u32>,
    /// Render override (flags or tray), kept across mod reloads.
    look: Option<Render>,
}

/// Decoded video frames with their display time in seconds.
type VideoRx = Receiver<(RgbaFrame, f32)>;

const ERROR_RED: Rgb = Rgb(255, 90, 80);

fn open_source(input: &Input, size: GridSize) -> Result<(Source, Option<VideoRx>)> {
    let source = sources::load(input)?;
    let video = match input {
        Input::Video(path) => {
            let (tx, rx) = channel();
            // About 4 source pixels per cell: enough for the area average.
            sources::video::start(path, (size.cols.max(size.rows) * 4).min(1920), tx)?;
            Some(rx)
        }
        _ => None,
    };
    Ok((source, video))
}

fn mod_source(config: &ModConfig, size: GridSize) -> Result<(Source, Option<VideoRx>)> {
    match &config.source {
        SourceRef::None => Ok((Source::Empty, None)),
        SourceRef::Effect(k) => Ok((Source::Effect(*k), None)),
        SourceRef::File(path) => {
            let input = Input::parse(&path.to_string_lossy())?;
            if matches!(input, Input::Mod(_)) {
                bail!("a mod's source cannot be another mod");
            }
            open_source(&input, size)
        }
    }
}

impl Show {
    pub fn open(
        input: &Input,
        size: GridSize,
        aspect: f32,
        ink: &Ink,
        particles: Option<&ParticleSpec>,
        look: Option<Render>,
    ) -> Result<Self> {
        if let Input::Mod(path) = input {
            let (script, config) = Mod::load(path, size.cols, size.rows)?;
            let mut show = Self {
                scene: Scene::new(Source::Empty, size, aspect, Ink::default()),
                video: None,
                script: Some(script),
                pointer: None,
                aspect,
                fps: None,
                look,
            };
            show.configure(&config, size, aspect)?;
            return Ok(show);
        }
        let (source, video) = open_source(input, size)?;
        let mut ink = ink.clone();
        if let Some(r) = look {
            ink.render = r;
        }
        let mut scene = Scene::new(source, size, aspect, ink);
        scene.set_particles(particles.cloned());
        Ok(Self { scene, video, script: None, pointer: None, aspect, fps: None, look })
    }

    fn configure(&mut self, config: &ModConfig, size: GridSize, aspect: f32) -> Result<()> {
        let (source, video) = mod_source(config, size)?;
        let mut ink = config.ink.clone();
        if let Some(r) = self.look {
            ink.render = r;
        }
        let mut scene = Scene::new(source, size, aspect, ink);
        scene.set_particles(config.particles.clone());
        scene.set_reactions(config.reactions);
        self.scene = scene;
        self.video = video;
        self.fps = config.fps;
        Ok(())
    }

    pub fn has_video(&self) -> bool {
        self.video.is_some()
    }

    /// Pulls decoded video frames: at most `max` per call, so a fast decoder never stalls
    /// a frame. Returns how many arrived.
    pub fn pull_video(&mut self, max: usize) -> usize {
        let Some(rx) = &self.video else { return 0 };
        let mut n = 0;
        while n < max {
            let Ok((f, d)) = rx.try_recv() else { break };
            self.scene.push_frame(&f, d);
            n += 1;
        }
        n
    }

    /// Runs one frame: hot reload, pointer input, script hooks, then the scene step.
    /// Returns true when the glyphs changed.
    pub fn tick(&mut self, dt: f32, input: PointerInput) -> bool {
        let size = self.scene.size();
        if let Some(m) = &mut self.script
            && let Some(config) = m.reload_if_changed(size.cols, size.rows)
        {
            let (size, aspect) = (self.scene.size(), self.aspect);
            if let Err(e) = self.configure(&config, size, aspect) {
                eprintln!("{e:#}");
            }
        }
        self.pull_video(8);
        self.scene.clear_overlay();
        let t = self.scene.clock();
        let mut cmds: Vec<Cmd> = Vec::new();
        if let Some(moved) = input.moved {
            self.pointer = moved;
            self.scene.set_pointer(moved);
            if let (Some(p), Some(m)) = (moved, &mut self.script) {
                cmds.extend(m.pointer(PointerHook::Move, p.col, p.row, t));
            }
        }
        for p in input.clicks {
            self.scene.click(p);
            if let Some(m) = &mut self.script {
                cmds.extend(m.pointer(PointerHook::Click, p.col, p.row, t));
            }
        }
        if let Some(m) = &mut self.script {
            let mouse = self.pointer.map(|p| (p.col, p.row));
            cmds.extend(m.frame(Frame { t: t + dt, dt, cols: size.cols, rows: size.rows, mouse }));
            if let Some(err) = m.error() {
                let name = m.path().file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let line: String = format!(" {name}: {err} ")
                    .chars()
                    .filter(|c| c.is_ascii() && !c.is_ascii_control())
                    .take(size.cols as usize)
                    .collect();
                cmds.push(Cmd::Text {
                    x: 0.0,
                    y: size.rows.saturating_sub(1) as f32,
                    text: line,
                    color: Some(ERROR_RED),
                });
            }
        }
        self.scene.apply(&cmds);
        self.scene.step(dt)
    }
}

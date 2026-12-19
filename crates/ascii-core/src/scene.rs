//! A scene: one source (effect, still image or clip) styled by an ink, plus the pointer
//! field, particles and the script overlay, composed into the glyph list the renderer draws.

use crate::convert::{convert, stretch};
use crate::draw::{Cmd, Overlay};
use crate::effects::{Effect, EffectKind};
use crate::field::{Field, Pointer};
use crate::frame::RgbaFrame;
use crate::grid::{Cell, Grid, GridSize, Rgb};
use crate::particles::{ParticleKind, ParticleSpec, Particles};
use crate::style::Ink;

pub enum Source {
    /// Nothing under the overlay and particles (a script draws everything).
    Empty,
    Effect(EffectKind),
    Still(RgbaFrame),
    /// Frames with their display time in seconds. May start empty and grow with
    /// [`Scene::push_frame`] while a video decodes.
    Clip(Vec<(RgbaFrame, f32)>),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Glyph {
    pub ch: u8,
    pub color: Rgb,
    /// Offset from the cell's home, in cells.
    pub dx: f32,
    pub dy: f32,
}

enum Body {
    Static,
    Effect(Effect),
    Clip { frames: Vec<(Grid, f32)>, shown: Option<usize> },
}

/// Sparks per click when built-in reactions are on.
const CLICK_SPARKS: usize = 28;

pub struct Scene {
    size: GridSize,
    aspect: f32,
    body: Body,
    base: Grid,
    field: Field,
    ink: Ink,
    particles: Option<Particles>,
    sparks: Particles,
    overlay: Overlay,
    overlay_drawn: bool,
    pointer: Option<Pointer>,
    reactions: bool,
    out: Vec<Glyph>,
    levels: Vec<f32>,
    clock: f32,
    dirty: bool,
}

impl Scene {
    pub fn new(source: Source, size: GridSize, aspect: f32, ink: Ink) -> Self {
        let mut base = Grid::new(size);
        let body = match source {
            Source::Empty => Body::Static,
            Source::Effect(kind) => Body::Effect(Effect::new(kind, size)),
            Source::Still(frame) => {
                base = stretched(&frame, size, aspect);
                Body::Static
            }
            Source::Clip(frames) => Body::Clip {
                frames: frames.iter().map(|(f, d)| (stretched(f, size, aspect), d.max(0.001))).collect(),
                shown: None,
            },
        };
        Self {
            size,
            aspect,
            body,
            base,
            field: Field::new(size, aspect),
            ink,
            particles: None,
            sparks: Particles::new(ParticleSpec::new(ParticleKind::Spark), size),
            overlay: Overlay::new(size),
            overlay_drawn: false,
            pointer: None,
            reactions: true,
            out: vec![Glyph::default(); size.len()],
            levels: vec![0.0; size.len()],
            clock: 0.0,
            dirty: true,
        }
    }

    pub fn size(&self) -> GridSize {
        self.size
    }
    pub fn glyphs(&self) -> &[Glyph] {
        &self.out
    }
    pub fn clock(&self) -> f32 {
        self.clock
    }

    pub fn set_ink(&mut self, ink: Ink) {
        self.ink = ink;
        self.dirty = true;
    }

    pub fn set_particles(&mut self, spec: Option<ParticleSpec>) {
        self.particles = spec.map(|s| Particles::new(s, self.size));
        self.dirty = true;
    }

    /// Built-in reactions: the cursor pushes glyphs, a click ripples and bursts.
    /// Mods turn them off to define their own.
    pub fn set_reactions(&mut self, on: bool) {
        self.reactions = on;
    }

    pub fn set_pointer(&mut self, pointer: Option<Pointer>) {
        self.pointer = pointer;
        self.field.set_pointer(if self.reactions { pointer } else { None });
    }

    pub fn click(&mut self, at: Pointer) {
        if !self.reactions {
            return;
        }
        self.field.click(at);
        self.sparks.burst(at, CLICK_SPARKS);
    }

    /// Adds a clip frame. Ignored when the scene is not a clip.
    pub fn push_frame(&mut self, frame: &RgbaFrame, duration: f32) {
        if let Body::Clip { frames, .. } = &mut self.body {
            frames.push((stretched(frame, self.size, self.aspect), duration.max(0.001)));
        }
    }

    pub fn frame_count(&self) -> usize {
        match &self.body {
            Body::Clip { frames, .. } => frames.len(),
            _ => 1,
        }
    }

    /// Drops what scripts drew last frame. Call before applying a frame's commands.
    pub fn clear_overlay(&mut self) {
        self.overlay.clear();
    }

    /// Applies script commands: shapes go to the overlay, the rest act on field and sparks.
    pub fn apply(&mut self, cmds: &[Cmd]) {
        for cmd in cmds {
            match *cmd {
                Cmd::Push { x, y, r, strength } => self.field.push(Pointer { col: x, row: y }, r, strength),
                Cmd::Ripple { x, y } => self.field.click(Pointer { col: x, row: y }),
                Cmd::Burst { x, y, n } => self.sparks.burst(Pointer { col: x, row: y }, n as usize),
                _ => self.overlay.apply(cmd),
            }
        }
    }

    /// Advances time by `dt` seconds. Returns true when the glyphs changed and must redraw.
    pub fn step(&mut self, dt: f32) -> bool {
        self.clock += dt;
        let mut changed = std::mem::take(&mut self.dirty);
        match &mut self.body {
            Body::Effect(effect) => {
                effect.fill(&mut self.base, self.clock, dt);
                changed = true;
            }
            Body::Static => {}
            Body::Clip { frames, shown } => {
                if let Some(i) = clip_index(frames, self.clock)
                    && *shown != Some(i)
                {
                    self.base = frames[i].0.clone();
                    *shown = Some(i);
                    changed = true;
                }
            }
        }
        let was_active = self.field.is_active();
        self.field.step(dt);
        changed |= was_active || self.field.is_active();
        if let Some(p) = &mut self.particles {
            p.step(dt, self.size, self.pointer);
            changed = true;
        }
        if !self.sparks.is_empty() {
            self.sparks.step(dt, self.size, None);
            changed = true;
        }
        changed |= self.ink.animates();
        // Redraw once more after the overlay empties, so its last marks go away.
        let drawn = self.overlay.is_used();
        changed |= drawn || self.overlay_drawn;
        self.overlay_drawn = drawn;
        if changed {
            self.compose();
        }
        changed
    }

    fn compose(&mut self) {
        let white = Rgb(255, 255, 255);
        let t = self.clock;
        let size = self.size;
        for (i, cell) in self.base.cells().iter().enumerate() {
            let glow = self.field.glow(i);
            let lit = Cell { level: (cell.level + glow * 0.45).min(1.0), color: cell.color };
            let (mut ch, mut color) = self.ink.ink(&lit, i as u32, t);
            let mut level = if ch == b' ' { 0.0 } else { lit.level };
            let mark = self.overlay.get(i);
            if mark.ch != 0 {
                (ch, color, level) = (mark.ch, mark.color.unwrap_or(white), 1.0);
            } else if mark.level > 0.0 && mark.level >= level {
                let src = Cell { level: mark.level, color: mark.color.unwrap_or(cell.color) };
                let (c, inked) = self.ink.ink(&src, i as u32, t);
                // An explicit color wins over the ink's tint.
                let col = mark.color.map_or(inked, |c| c.scale(0.45 + 0.55 * mark.level));
                if c != b' ' {
                    (ch, color, level) = (c, col, mark.level);
                }
            }
            let [dx, dy] = self.field.offset(i);
            self.out[i] = Glyph { ch, color: color.lerp(white, glow * 0.55), dx, dy };
            self.levels[i] = level;
        }
        let (out, levels) = (&mut self.out, &mut self.levels);
        let mut dot = |d: crate::particles::Dot| {
            let i = (d.row * size.cols + d.col) as usize;
            if d.level >= levels[i] {
                out[i].ch = d.ch;
                out[i].color = d.color;
                levels[i] = d.level;
            }
        };
        if let Some(p) = &self.particles {
            p.dots(size, &mut dot);
        }
        self.sparks.dots(size, &mut dot);
    }
}

fn stretched(frame: &RgbaFrame, size: GridSize, aspect: f32) -> Grid {
    let mut g = convert(frame, size, aspect);
    stretch(&mut g);
    g
}

/// The frame showing at `clock`, looping over the clip's total length.
fn clip_index(frames: &[(Grid, f32)], clock: f32) -> Option<usize> {
    let total: f32 = frames.iter().map(|(_, d)| d).sum();
    if frames.is_empty() || total <= 0.0 {
        return None;
    }
    let mut t = clock.rem_euclid(total);
    for (i, (_, d)) in frames.iter().enumerate() {
        if t < *d {
            return Some(i);
        }
        t -= d;
    }
    Some(frames.len() - 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::convert::Ramp;
    use crate::style::Tint;

    const SIZE: GridSize = GridSize { cols: 20, rows: 10 };

    fn solid(px: [u8; 4]) -> RgbaFrame {
        RgbaFrame::new(8, 8, px.repeat(64)).unwrap()
    }
    fn plain() -> Ink {
        Ink { ramp: Ramp::new(Ramp::CLASSIC), tint: Tint::Source, ..Ink::default() }
    }

    #[test]
    fn still_scene_draws_once_then_rests_until_the_pointer_moves() {
        let mut s = Scene::new(Source::Still(solid([200, 100, 0, 255])), SIZE, 2.0, Ink::default());
        assert!(s.step(1.0 / 60.0), "first frame draws");
        assert!(!s.step(1.0 / 60.0), "a still image rests: no CPU while idle");
        s.set_pointer(Some(Pointer { col: 10.0, row: 5.0 }));
        assert!(s.step(1.0 / 60.0));
        let c = s.glyphs()[0].color;
        assert!(c.0 > 200 && c.1 > 90 && c.1 < 120 && c.2 == 0, "vivid lifts value, keeps hue: {c:?}");
    }

    #[test]
    fn clip_loops_through_frames_by_duration() {
        let frames = vec![(solid([0, 0, 0, 255]), 0.5), (solid([255, 255, 255, 255]), 0.5)];
        let mut s = Scene::new(Source::Clip(frames), SIZE, 2.0, plain());
        s.step(0.1);
        assert_eq!(s.glyphs()[0].ch, b' ');
        s.step(0.5);
        assert_eq!(s.glyphs()[0].ch, b'@');
        s.step(0.5);
        assert_eq!(s.glyphs()[0].ch, b' ', "loops back");
    }

    #[test]
    fn empty_clip_waits_for_pushed_frames() {
        let mut s = Scene::new(Source::Clip(Vec::new()), SIZE, 2.0, plain());
        s.step(0.1);
        s.push_frame(&solid([255, 255, 255, 255]), 1.0 / 24.0);
        assert!(s.step(0.1));
        assert_eq!(s.glyphs()[0].ch, b'@');
        assert_eq!(s.frame_count(), 1);
    }

    #[test]
    fn script_text_and_shapes_draw_over_an_empty_scene_then_clear() {
        let mut s = Scene::new(Source::Empty, SIZE, 2.0, plain());
        s.apply(&[Cmd::Text { x: 0.0, y: 0.0, text: "hi".into(), color: Some(Rgb(1, 2, 3)) }]);
        assert!(s.step(0.1));
        assert_eq!((s.glyphs()[0].ch, s.glyphs()[0].color), (b'h', Rgb(1, 2, 3)));
        s.clear_overlay();
        assert!(s.step(0.1), "one more frame erases it");
        assert_eq!(s.glyphs()[0].ch, b' ');
        assert!(!s.step(0.1), "then it rests");
    }

    #[test]
    fn reactions_off_ignores_the_pointer_and_clicks() {
        let mut s = Scene::new(Source::Still(solid([255, 255, 255, 255])), SIZE, 2.0, plain());
        s.set_reactions(false);
        s.step(0.1);
        s.set_pointer(Some(Pointer { col: 10.0, row: 5.0 }));
        s.click(Pointer { col: 10.0, row: 5.0 });
        assert!(!s.step(0.1));
    }

    #[test]
    fn click_bursts_sparks_that_fade() {
        let mut s = Scene::new(Source::Empty, SIZE, 2.0, plain());
        s.step(0.1);
        s.click(Pointer { col: 10.0, row: 5.0 });
        s.step(1.0 / 30.0);
        assert!(s.glyphs().iter().any(|g| g.ch != b' '));
        for _ in 0..60 {
            s.step(1.0 / 30.0);
        }
        assert!(s.glyphs().iter().all(|g| g.ch == b' '));
    }
}

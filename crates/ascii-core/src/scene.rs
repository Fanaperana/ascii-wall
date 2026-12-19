//! A scene: one source (effect, still image or clip) styled by an ink, plus the pointer
//! field, particles and the script overlay, composed into the glyph list the renderer draws.

use crate::backdrop::Backdrop;
use crate::convert::Ramp;
use crate::convert::{convert, stretch};
use crate::draw::{Cmd, Overlay};
use crate::effects::{Effect, EffectKind};
use crate::field::{Field, FieldTuning, Pointer};
use crate::frame::RgbaFrame;
use crate::grid::{Cell, Grid, GridSize, Rgb};
use crate::particles::{ParticleKind, ParticleSpec, Particles};
use crate::render::{Dither, Mode, dither, quantize};
use crate::style::Ink;
use crate::tone::{DOT_RAMP, Toner};

/// Tones in dithered ASCII: space plus four glyphs. Fewer steps make a bolder pattern.
const ASCII_DITHER_STEPS: u32 = 5;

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
    /// An ASCII byte, or a block/braille code (see `render`).
    pub ch: u16,
    pub color: Rgb,
    /// The solid block behind the cell, drawn at the cell's home (it does not move with
    /// the glyph). Black is none.
    pub bg: Rgb,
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
    /// Sub-pixel mode, fixed for the scene's life: `base` is `size` times `mode.sub()`.
    mode: Mode,
    body: Body,
    base: Grid,
    /// Sub-pixel levels for dithering (blocks and braille only).
    fine: Vec<f32>,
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
    /// Each cell's glyph color before pointer glow, black where no backdrop belongs.
    ground: Vec<Rgb>,
    backdrop: Backdrop,
    toner: Toner,
    clock: f32,
    dirty: bool,
}

impl Scene {
    pub fn new(source: Source, size: GridSize, aspect: f32, ink: Ink) -> Self {
        let mode = ink.render.mode;
        let (res, sub_aspect) = fine_res(size, aspect, mode);
        let mut base = Grid::new(res);
        let body = match source {
            Source::Empty => Body::Static,
            Source::Effect(kind) => Body::Effect(Effect::new(kind, res)),
            Source::Still(frame) => {
                base = stretched(&frame, res, sub_aspect);
                Body::Static
            }
            Source::Clip(frames) => Body::Clip {
                frames: frames.iter().map(|(f, d)| (stretched(f, res, sub_aspect), d.max(0.001))).collect(),
                shown: None,
            },
        };
        Self {
            size,
            aspect,
            mode,
            body,
            fine: if mode.is_char() { Vec::new() } else { vec![0.0; res.len()] },
            base,
            field: Field::with_tuning(size, aspect, FieldTuning::with_mouse(ink.mouse)),
            ink: for_mode(ink, mode),
            particles: None,
            sparks: Particles::new(ParticleSpec::new(ParticleKind::Spark), size),
            overlay: Overlay::with_sub(size, mode.sub()),
            overlay_drawn: false,
            pointer: None,
            reactions: true,
            out: vec![Glyph::default(); size.len()],
            levels: vec![0.0; size.len()],
            ground: vec![Rgb::default(); size.len()],
            backdrop: Backdrop::default(),
            toner: Toner::default(),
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

    /// Changes the ink. The sub-pixel mode stays the one the scene was built with, because
    /// the source was sampled at that resolution; dithering does change.
    pub fn set_ink(&mut self, ink: Ink) {
        self.field.set_tuning(FieldTuning::with_mouse(ink.mouse));
        self.ink = for_mode(ink, self.mode);
        self.dirty = true;
    }

    pub fn mode(&self) -> Mode {
        self.mode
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
            let (res, sub_aspect) = fine_res(self.size, self.aspect, self.mode);
            frames.push((stretched(frame, res, sub_aspect), duration.max(0.001)));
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
        self.toner.prepare(&self.ink, self.size, self.aspect, self.clock);
        if self.mode.is_char() {
            self.compose_ascii();
        } else {
            self.compose_fine();
        }
        self.backdrop.fill(&self.ground, self.size, self.ink.backdrop, self.ink.glow, &mut self.out);
        self.compose_particles();
    }

    fn compose_ascii(&mut self) {
        let white = Rgb(255, 255, 255);
        let t = self.clock;
        let cols = self.size.cols;
        // Every cell's tone through the shared pipeline. Dithered ASCII and Dot Cross then
        // keep only ASCII_DITHER_STEPS tones (space plus four glyphs), so gradients become a
        // visible pattern of those glyphs, the way blocks and braille show dots.
        let size = self.size;
        self.fine.resize(size.len(), 0.0);
        for (i, (f, cell)) in self.fine.iter_mut().zip(self.base.cells()).enumerate() {
            let level = (cell.level + self.field.glow(i) * 0.45).min(1.0);
            let (col, row) = ((i as u32 % cols) as f32 + 0.5, (i as u32 / cols) as f32 + 0.5);
            *f = self.toner.tone(&self.ink, level, i, col, row, size);
        }
        let dotcross = self.mode == Mode::DotCross;
        if dotcross {
            self.toner.find_edges(&self.fine, size);
        }
        if dotcross || self.ink.render.dither != Dither::None {
            let (w, h) = (cols as usize, size.rows as usize);
            quantize(&mut self.fine, w, h, self.ink.render.dither, ASCII_DITHER_STEPS, self.ink.grade.dither_strength);
        }
        for (i, cell) in self.base.cells().iter().enumerate() {
            let glow = self.field.glow(i);
            let tone = self.fine[i];
            let (mut ch, mut color) = self.ink.glyph_for(tone, cell.color, i as u32, t);
            if dotcross
                && ch != b' '
                && let Some(x) = self.toner.cross(i)
            {
                ch = x;
            }
            let mut level = if ch == b' ' { 0.0 } else { tone };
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
            self.ground[i] = if ch == b' ' || mark.ch != 0 { Rgb::default() } else { color };
            self.out[i] =
                Glyph { ch: u16::from(ch), color: color.lerp(white, glow * 0.55), bg: Rgb::default(), dx, dy };
            self.levels[i] = level;
        }
    }

    /// Blocks and braille: tone every sub-pixel, dither the whole field, then pack each
    /// cell's on/off pattern into one glyph. Script text and particles stay characters.
    fn compose_fine(&mut self) {
        let white = Rgb(255, 255, 255);
        let (sx, sy) = self.mode.sub();
        let (cols, rows) = (self.size.cols, self.size.rows);
        let fw = (cols * sx) as usize;
        let cells = self.base.cells();
        for (j, f) in self.fine.iter_mut().enumerate() {
            let (fx, fy) = (j % fw, j / fw);
            let i = (fy as u32 / sy * cols + fx as u32 / sx) as usize;
            let level = (cells[j].level + self.field.glow(i) * 0.45).min(1.0);
            let (col, row) = ((fx as f32 + 0.5) / sx as f32, (fy as f32 + 0.5) / sy as f32);
            let base = self.toner.tone(&self.ink, level, i, col, row, self.size);
            let mark = self.overlay.shape(j);
            *f = if mark.level > 0.0 { base.max(self.ink.tone(mark.level)) } else { base };
        }
        dither(&mut self.fine, fw, (rows * sy) as usize, self.ink.render.dither, self.ink.grade.dither_strength);
        for row in 0..rows {
            for col in 0..cols {
                let i = (row * cols + col) as usize;
                let (mut mask, mut on) = (0u8, 0u32);
                let (mut r, mut g, mut b, mut sum) = (0f32, 0f32, 0f32, 0f32);
                // The brightest script shape in this cell, if it beats the source there.
                let mut shape: Option<(f32, Rgb)> = None;
                for y in 0..sy {
                    for x in 0..sx {
                        let j = ((row * sy + y) * cols * sx + col * sx + x) as usize;
                        let c = cells[j];
                        // Color: the source average weighted by brightness, on dots or not.
                        r += f32::from(c.color.0) * c.level;
                        g += f32::from(c.color.1) * c.level;
                        b += f32::from(c.color.2) * c.level;
                        sum += c.level;
                        if self.fine[j] > 0.5 {
                            mask |= 1 << (y * sx + x);
                            on += 1;
                        }
                        let m = self.overlay.shape(j);
                        if m.level > 0.0 && m.level >= c.level && shape.is_none_or(|(l, _)| m.level > l) {
                            shape = Some((m.level, m.color.unwrap_or(white)));
                        }
                    }
                }
                let density = on as f32 / (sx * sy) as f32;
                let src = if sum > 0.0 { Rgb((r / sum) as u8, (g / sum) as u8, (b / sum) as u8) } else { white };
                let glow = self.field.glow(i);
                let text = self.overlay.text(i);
                let (ch, color, level) = if text.ch != 0 {
                    (u16::from(text.ch), text.color.unwrap_or(white), 1.0)
                } else if mask == 0 {
                    (u16::from(b' '), Rgb::default(), 0.0)
                } else if let Some((l, c)) = shape {
                    (self.mode.code(mask), c.scale(0.55 + 0.45 * l), l)
                } else {
                    let tone = self.ink.tone(sum / (sx * sy) as f32).max(density * 0.5);
                    (self.mode.code(mask), self.ink.color(src, tone), density)
                };
                let [dx, dy] = self.field.offset(i);
                self.ground[i] = if mask == 0 || text.ch != 0 { Rgb::default() } else { color };
                self.out[i] = Glyph { ch, color: color.lerp(white, glow * 0.55), bg: Rgb::default(), dx, dy };
                self.levels[i] = level;
            }
        }
    }

    fn compose_particles(&mut self) {
        let size = self.size;
        let (out, levels) = (&mut self.out, &mut self.levels);
        let mut dot = |d: crate::particles::Dot| {
            let i = (d.row * size.cols + d.col) as usize;
            if d.level >= levels[i] {
                out[i].ch = u16::from(d.ch);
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

/// Dot Cross draws its tones with its own dot ramp, whatever the ink's ramp is.
fn for_mode(mut ink: Ink, mode: Mode) -> Ink {
    ink.render.mode = mode;
    if mode == Mode::DotCross {
        ink.ramp = Ramp::new(DOT_RAMP);
    }
    ink
}

/// The source grid for `mode`: `size` times the sub-pixels per cell, and the aspect of
/// one sub-pixel (height / width).
fn fine_res(size: GridSize, aspect: f32, mode: Mode) -> (GridSize, f32) {
    let (sx, sy) = mode.sub();
    (GridSize { cols: size.cols * sx, rows: size.rows * sy }, aspect * sx as f32 / sy as f32)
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
        assert_eq!(s.glyphs()[0].ch, u16::from(b' '));
        s.step(0.5);
        assert_eq!(s.glyphs()[0].ch, u16::from(b'@'));
        s.step(0.5);
        assert_eq!(s.glyphs()[0].ch, u16::from(b' '), "loops back");
    }

    #[test]
    fn empty_clip_waits_for_pushed_frames() {
        let mut s = Scene::new(Source::Clip(Vec::new()), SIZE, 2.0, plain());
        s.step(0.1);
        s.push_frame(&solid([255, 255, 255, 255]), 1.0 / 24.0);
        assert!(s.step(0.1));
        assert_eq!(s.glyphs()[0].ch, u16::from(b'@'));
        assert_eq!(s.frame_count(), 1);
    }

    #[test]
    fn script_text_and_shapes_draw_over_an_empty_scene_then_clear() {
        let mut s = Scene::new(Source::Empty, SIZE, 2.0, plain());
        s.apply(&[Cmd::Text { x: 0.0, y: 0.0, text: "hi".into(), color: Some(Rgb(1, 2, 3)) }]);
        assert!(s.step(0.1));
        assert_eq!((s.glyphs()[0].ch, s.glyphs()[0].color), (u16::from(b'h'), Rgb(1, 2, 3)));
        s.clear_overlay();
        assert!(s.step(0.1), "one more frame erases it");
        assert_eq!(s.glyphs()[0].ch, u16::from(b' '));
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

    fn mode(m: Mode, d: Dither) -> Ink {
        Ink { render: crate::render::Render { mode: m, dither: d }, ..plain() }
    }

    #[test]
    fn braille_packs_a_lit_frame_into_full_cells() {
        let mut s =
            Scene::new(Source::Still(solid([255, 255, 255, 255])), SIZE, 2.0, mode(Mode::Braille, Dither::None));
        s.step(0.1);
        assert!(s.glyphs().iter().all(|g| g.ch == Mode::Braille.code(0xff)));
    }

    #[test]
    fn blocks_dither_a_mid_tone_into_partial_cells() {
        let mut s =
            Scene::new(Source::Still(solid([128, 128, 128, 255])), SIZE, 2.0, mode(Mode::Blocks, Dither::Bayer));
        s.step(0.1);
        let on: u32 = s.glyphs().iter().map(|g| u32::from(g.ch - crate::render::BLOCK_BASE).count_ones()).sum();
        let frac = on as f32 / (SIZE.len() * 4) as f32;
        assert!((0.35..0.65).contains(&frac), "about half the sub-pixels on: {frac}");
    }

    #[test]
    fn script_shapes_draw_at_sub_pixel_resolution_and_text_stays_a_character() {
        let mut s = Scene::new(Source::Empty, SIZE, 2.0, mode(Mode::Braille, Dither::None));
        // A one-row band that starts half way down row 2: only the lower dots are on.
        s.apply(&[
            Cmd::Columns { x: 3.0, tops: vec![2.5], bottoms: vec![2.0], level: 1.0, color: Some(Rgb(9, 9, 9)) },
            Cmd::Text { x: 0.0, y: 0.0, text: "A".into(), color: None },
        ]);
        s.step(0.1);
        assert_eq!(s.glyphs()[2 * SIZE.cols as usize + 3].ch, Mode::Braille.code(0b1111_0000));
        assert_eq!(s.glyphs()[0].ch, u16::from(b'A'));
    }

    #[test]
    fn backdrop_puts_a_dimmer_block_behind_lit_cells_but_not_text_or_empty_ones() {
        let ink = Ink { backdrop: 1.0, ..plain() };
        let mut s = Scene::new(Source::Still(solid([200, 100, 0, 255])), SIZE, 2.0, ink.clone());
        s.apply(&[Cmd::Text { x: 0.0, y: 0.0, text: "A".into(), color: None }]);
        s.step(0.1);
        let g = s.glyphs()[SIZE.cols as usize + 5];
        assert!(g.bg.0 > 0 && g.bg.0 < g.color.0 && g.bg.1 <= g.color.1, "dimmer, same hue: {g:?}");
        assert_eq!(s.glyphs()[0].bg, Rgb::default(), "text has no block");

        let mut s = Scene::new(Source::Still(solid([0, 0, 0, 255])), SIZE, 2.0, ink);
        s.step(0.1);
        assert!(s.glyphs().iter().all(|g| g.bg == Rgb::default()), "empty cells stay black");
    }

    #[test]
    fn dot_cross_draws_dots_for_tone_and_crosses_on_edges() {
        // Left half white, right half black: dots on the left, crosses along the border.
        let mut px = Vec::new();
        for _y in 0..8 {
            for x in 0..8 {
                px.extend_from_slice(if x < 4 { &[255, 255, 255, 255] } else { &[0, 0, 0, 255] });
            }
        }
        let frame = RgbaFrame::new(8, 8, px).unwrap();
        let ink = Ink { render: crate::render::Render { mode: Mode::DotCross, dither: Dither::Diffuse }, ..plain() };
        let mut s = Scene::new(Source::Still(frame), SIZE, 2.0, ink);
        s.step(0.1);
        let row: String =
            s.glyphs()[5 * SIZE.cols as usize..6 * SIZE.cols as usize].iter().map(|g| char::from(g.ch as u8)).collect();
        assert!(row.starts_with("OOO"), "bright side is full dots: {row:?}");
        assert!(row.contains('X') || row.contains('x') || row.contains('+'), "edge has a cross: {row:?}");
        assert!(row.ends_with("   "), "dark side empty: {row:?}");
    }

    #[test]
    fn noise_field_animates_a_still_picture() {
        let ink = Ink { noise: crate::noise::NoiseField { strength: 0.8, ..Default::default() }, ..plain() };
        let mut s = Scene::new(Source::Still(solid([128, 128, 128, 255])), SIZE, 2.0, ink);
        s.step(0.1);
        let first: Vec<u16> = s.glyphs().iter().map(|g| g.ch).collect();
        assert!(s.step(1.5), "keeps redrawing");
        let later: Vec<u16> = s.glyphs().iter().map(|g| g.ch).collect();
        assert_ne!(first, later, "the pattern moved");
        assert!(first.iter().collect::<std::collections::HashSet<_>>().len() > 2, "a flat grey varies under noise");
    }

    #[test]
    fn set_ink_keeps_the_mode_the_scene_was_built_with() {
        let mut s = Scene::new(Source::Empty, SIZE, 2.0, mode(Mode::Blocks, Dither::Bayer));
        s.set_ink(mode(Mode::Braille, Dither::Diffuse));
        assert_eq!(s.mode(), Mode::Blocks);
    }

    #[test]
    fn click_bursts_sparks_that_fade() {
        let mut s = Scene::new(Source::Empty, SIZE, 2.0, plain());
        s.step(0.1);
        s.click(Pointer { col: 10.0, row: 5.0 });
        s.step(1.0 / 30.0);
        assert!(s.glyphs().iter().any(|g| g.ch != u16::from(b' ')));
        for _ in 0..60 {
            s.step(1.0 / 30.0);
        }
        assert!(s.glyphs().iter().all(|g| g.ch == u16::from(b' ')));
    }
}

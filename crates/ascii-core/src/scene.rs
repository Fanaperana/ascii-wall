//! A scene: one source (effect, still image or clip) plus the pointer field, composed
//! into the glyph list the renderer draws.

use crate::convert::{Ramp, convert, stretch};
use crate::effects::{Effect, EffectKind};
use crate::field::Field;
use crate::frame::RgbaFrame;
use crate::grid::{Grid, GridSize, Rgb};

pub enum Source {
    Effect(EffectKind),
    Still(RgbaFrame),
    /// Frames with their display time in seconds. May start empty and grow with
    /// [`Scene::push_frame`] while a video decodes.
    Clip(Vec<(RgbaFrame, f32)>),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ColorMode {
    /// The source color as averaged.
    Natural,
    /// Each color raised to full value: hue comes from the image, brightness from the glyph.
    #[default]
    Vivid,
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
    Effect(Effect),
    Still,
    Clip { frames: Vec<(Grid, f32)>, shown: Option<usize> },
}

pub struct Scene {
    size: GridSize,
    aspect: f32,
    body: Body,
    base: Grid,
    field: Field,
    ramp: Ramp,
    colors: ColorMode,
    out: Vec<Glyph>,
    clock: f32,
    dirty: bool,
}

impl Scene {
    pub fn new(source: Source, size: GridSize, aspect: f32, ramp: Ramp, colors: ColorMode) -> Self {
        let mut base = Grid::new(size);
        let body = match source {
            Source::Effect(kind) => Body::Effect(Effect::new(kind, size)),
            Source::Still(frame) => {
                base = convert(&frame, size, aspect);
                stretch(&mut base);
                Body::Still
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
            ramp,
            colors,
            out: vec![Glyph::default(); size.len()],
            clock: 0.0,
            dirty: true,
        }
    }

    pub fn size(&self) -> GridSize {
        self.size
    }
    pub fn field_mut(&mut self) -> &mut Field {
        &mut self.field
    }
    pub fn glyphs(&self) -> &[Glyph] {
        &self.out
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

    /// Advances time by `dt` seconds. Returns true when the glyphs changed and must redraw.
    pub fn step(&mut self, dt: f32) -> bool {
        self.clock += dt;
        let mut changed = std::mem::take(&mut self.dirty);
        match &mut self.body {
            Body::Effect(effect) => {
                effect.fill(&mut self.base, self.clock, dt);
                changed = true;
            }
            Body::Still => {}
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
        if changed {
            self.compose();
        }
        changed
    }

    fn compose(&mut self) {
        let white = Rgb(255, 255, 255);
        for (i, (cell, out)) in self.base.cells().iter().zip(self.out.iter_mut()).enumerate() {
            let glow = self.field.glow(i);
            let level = (cell.level + glow * 0.45).min(1.0);
            let color = match self.colors {
                ColorMode::Natural => cell.color,
                ColorMode::Vivid => vivid(cell.color),
            };
            let [dx, dy] = self.field.offset(i);
            *out = Glyph { ch: self.ramp.glyph(level), color: color.lerp(white, glow * 0.55), dx, dy };
        }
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

/// Lifts value to 0.35..1 and keeps hue: dark areas stay darker than bright ones, but no
/// glyph is drawn too dark to read.
fn vivid(c: Rgb) -> Rgb {
    let max = c.0.max(c.1).max(c.2);
    if max == 0 {
        return Rgb(60, 60, 60);
    }
    let v = max as f32 / 255.0;
    let target = 0.35 + 0.65 * v;
    c.scale(target * 255.0 / max as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::Pointer;

    const SIZE: GridSize = GridSize { cols: 20, rows: 10 };

    fn solid(px: [u8; 4]) -> RgbaFrame {
        RgbaFrame::new(8, 8, px.repeat(64)).unwrap()
    }

    #[test]
    fn still_scene_draws_once_then_rests_until_the_pointer_moves() {
        let mut s = Scene::new(Source::Still(solid([200, 100, 0, 255])), SIZE, 2.0, Ramp::default(), ColorMode::Vivid);
        assert!(s.step(1.0 / 60.0), "first frame draws");
        assert!(!s.step(1.0 / 60.0), "a still image rests: no CPU while idle");
        s.field_mut().set_pointer(Some(Pointer { col: 10.0, row: 5.0 }));
        assert!(s.step(1.0 / 60.0));
        let c = s.glyphs()[0].color;
        assert!(c.0 > 200 && c.1 > 90 && c.1 < 120 && c.2 == 0, "vivid lifts value, keeps hue: {c:?}");
    }

    #[test]
    fn clip_loops_through_frames_by_duration() {
        let frames = vec![(solid([0, 0, 0, 255]), 0.5), (solid([255, 255, 255, 255]), 0.5)];
        let mut s = Scene::new(Source::Clip(frames), SIZE, 2.0, Ramp::new(Ramp::CLASSIC), ColorMode::Natural);
        s.step(0.1);
        assert_eq!(s.glyphs()[0].ch, b' ');
        s.step(0.5);
        assert_eq!(s.glyphs()[0].ch, b'@');
        s.step(0.5);
        assert_eq!(s.glyphs()[0].ch, b' ', "loops back");
    }

    #[test]
    fn empty_clip_waits_for_pushed_frames() {
        let mut s = Scene::new(Source::Clip(Vec::new()), SIZE, 2.0, Ramp::new(Ramp::CLASSIC), ColorMode::Natural);
        s.step(0.1);
        s.push_frame(&solid([255, 255, 255, 255]), 1.0 / 24.0);
        assert!(s.step(0.1));
        assert_eq!(s.glyphs()[0].ch, b'@');
        assert_eq!(s.frame_count(), 1);
    }
}

//! Procedural backgrounds that fill a grid each frame.

use crate::grid::{Cell, Grid, GridSize, Rgb};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectKind {
    Plasma,
    Rain,
    Flow,
}

impl EffectKind {
    pub const ALL: [EffectKind; 3] = [EffectKind::Plasma, EffectKind::Rain, EffectKind::Flow];

    pub fn name(self) -> &'static str {
        match self {
            Self::Plasma => "plasma",
            Self::Rain => "rain",
            Self::Flow => "flow",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.name().eq_ignore_ascii_case(name))
    }
}

/// Small deterministic RNG (xorshift32): effects must not depend on an OS source.
#[derive(Clone, Debug)]
struct Rng(u32);

impl Rng {
    fn next(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }
    fn unit(&mut self) -> f32 {
        (self.next() >> 8) as f32 / (1u32 << 24) as f32
    }
}

#[derive(Clone, Debug)]
struct RainDrop {
    head: f32,
    speed: f32,
    len: f32,
}

#[derive(Clone, Debug)]
enum Inner {
    Plasma,
    Rain { drops: Vec<RainDrop>, rng: Rng },
    Flow,
}

#[derive(Clone, Debug)]
pub struct Effect(Inner);

impl Effect {
    pub fn new(kind: EffectKind, size: GridSize) -> Self {
        match kind {
            EffectKind::Plasma => Self(Inner::Plasma),
            EffectKind::Flow => Self(Inner::Flow),
            EffectKind::Rain => {
                let mut rng = Rng(0x9e37_79b9);
                let drops = (0..size.cols)
                    .map(|_| RainDrop {
                        head: rng.unit() * size.rows as f32 * 2.0 - size.rows as f32,
                        speed: 8.0 + rng.unit() * 22.0,
                        len: 6.0 + rng.unit() * 18.0,
                    })
                    .collect();
                Self(Inner::Rain { drops, rng })
            }
        }
    }

    pub fn kind(&self) -> EffectKind {
        match self.0 {
            Inner::Plasma => EffectKind::Plasma,
            Inner::Rain { .. } => EffectKind::Rain,
            Inner::Flow => EffectKind::Flow,
        }
    }

    /// Writes frame `t` (seconds) into `grid`. `dt` advances stateful effects.
    pub fn fill(&mut self, grid: &mut Grid, t: f32, dt: f32) {
        let size = grid.size();
        match &mut self.0 {
            Inner::Plasma => {
                let (w, h) = (size.cols as f32, size.rows as f32);
                for row in 0..size.rows {
                    for col in 0..size.cols {
                        let (x, y) = (col as f32 / w * 6.0, row as f32 / h * 4.0);
                        let v = (x + t * 0.6).sin()
                            + (y * 1.3 - t * 0.4).sin()
                            + ((x + y + t * 0.5) * 0.7).sin()
                            + ((x * x + y * y).sqrt() * 1.2 - t).sin();
                        let v = v / 4.0 * 0.5 + 0.5;
                        let color = Rgb::from_hsv(v * 0.6 + t * 0.03, 0.75, 1.0);
                        grid.set(col, row, Cell { level: v * v, color });
                    }
                }
            }
            Inner::Flow => {
                for row in 0..size.rows {
                    for col in 0..size.cols {
                        let (x, y) = (col as f32 * 0.08, row as f32 * 0.16);
                        let a = (x * 1.7 + (y * 2.3 + t * 0.35).sin() * 1.5 + t * 0.2).sin();
                        let b = (y * 1.9 + (x * 1.1 - t * 0.25).cos() * 1.5).cos();
                        let v = (a * b) * 0.5 + 0.5;
                        let band = (v * 9.0).fract();
                        let level = if band > 0.82 { 0.9 } else { v * 0.25 };
                        let color = Rgb(40, 90, 120).lerp(Rgb(120, 230, 255), v);
                        grid.set(col, row, Cell { level, color });
                    }
                }
            }
            Inner::Rain { drops, rng } => {
                for c in grid.cells_mut() {
                    *c = Cell { level: 0.0, color: Rgb(0, 0, 0) };
                }
                let rows = size.rows as f32;
                for (col, d) in drops.iter_mut().enumerate() {
                    d.head += d.speed * dt;
                    if d.head - d.len > rows {
                        d.head = -rng.unit() * rows * 0.5;
                        d.speed = 8.0 + rng.unit() * 22.0;
                        d.len = 6.0 + rng.unit() * 18.0;
                    }
                    let top = (d.head - d.len).floor().max(0.0) as u32;
                    let bottom = d.head.floor().min(rows - 1.0);
                    if bottom < 0.0 {
                        continue;
                    }
                    for row in top..=bottom as u32 {
                        let k = 1.0 - (d.head - row as f32) / d.len;
                        let head = (d.head - row as f32) < 1.0;
                        let color = if head { Rgb(220, 255, 220) } else { Rgb(30, 255, 90).scale(0.35 + 0.65 * k) };
                        grid.set(col as u32, row, Cell { level: if head { 1.0 } else { 0.25 + 0.6 * k }, color });
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: GridSize = GridSize { cols: 30, rows: 12 };

    #[test]
    fn every_effect_fills_levels_in_range_and_changes_over_time() {
        for kind in EffectKind::ALL {
            let mut e = Effect::new(kind, SIZE);
            let mut a = Grid::new(SIZE);
            let mut b = Grid::new(SIZE);
            e.fill(&mut a, 0.0, 0.0);
            for _ in 0..30 {
                e.fill(&mut b, 1.0, 1.0 / 30.0);
            }
            assert!(a.cells().iter().all(|c| (0.0..=1.0).contains(&c.level)), "{kind:?} in range");
            assert_ne!(a, b, "{kind:?} animates");
        }
    }

    #[test]
    fn effect_names_round_trip() {
        for kind in EffectKind::ALL {
            assert_eq!(EffectKind::parse(kind.name()), Some(kind));
        }
        assert_eq!(EffectKind::parse("nope"), None);
    }
}

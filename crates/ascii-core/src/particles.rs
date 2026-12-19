//! Particles drawn over the picture: snow, sparkles, dust, and short click bursts.
//! Positions are in cells; the pointer pushes particles away.

use crate::field::Pointer;
use crate::grid::{GridSize, Rgb};
use crate::style::hash;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParticleKind {
    /// Falls and sways.
    Snow,
    /// Stays in place and twinkles.
    Sparkle,
    /// Drifts slowly on a curl of sines.
    Dust,
    /// Flies out from a point and fades (click bursts).
    Spark,
}

impl ParticleKind {
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name.to_ascii_lowercase().as_str() {
            "snow" => Self::Snow,
            "sparkle" | "glimmer" => Self::Sparkle,
            "dust" => Self::Dust,
            "spark" => Self::Spark,
            _ => return None,
        })
    }

    pub fn default_glyphs(self) -> &'static str {
        match self {
            Self::Snow => ".,:+*o",
            Self::Sparkle => ".+*x+.",
            Self::Dust => ".'`",
            Self::Spark => "@*+.",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ParticleSpec {
    pub kind: ParticleKind,
    pub count: usize,
    pub color: Rgb,
    /// Glyphs from faint to bright.
    pub glyphs: String,
    /// Speed multiplier.
    pub speed: f32,
}

impl ParticleSpec {
    pub fn new(kind: ParticleKind) -> Self {
        let color = match kind {
            ParticleKind::Snow => Rgb(225, 235, 255),
            ParticleKind::Sparkle => Rgb(255, 220, 140),
            ParticleKind::Dust => Rgb(160, 160, 170),
            ParticleKind::Spark => Rgb(255, 255, 255),
        };
        Self { kind, count: 300, color, glyphs: kind.default_glyphs().to_string(), speed: 1.0 }
    }
}

#[derive(Clone, Copy, Debug)]
struct Particle {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    /// Seconds left; only sparks die.
    life: f32,
    seed: u32,
}

/// One drawn particle: cell position, glyph, color.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dot {
    pub col: u32,
    pub row: u32,
    pub ch: u8,
    pub color: Rgb,
    pub level: f32,
}

pub struct Particles {
    spec: ParticleSpec,
    items: Vec<Particle>,
    counter: u32,
    clock: f32,
}

/// Hard cap so a script cannot ask for millions.
pub const MAX_PARTICLES: usize = 5000;
const SPARK_LIFE: f32 = 0.9;
const PUSH_RADIUS: f32 = 7.0;

impl Particles {
    pub fn new(spec: ParticleSpec, size: GridSize) -> Self {
        let mut p = Self { spec, items: Vec::new(), counter: 1, clock: 0.0 };
        let n = if p.spec.kind == ParticleKind::Spark { 0 } else { p.spec.count.min(MAX_PARTICLES) };
        for _ in 0..n {
            let part = p.spawn(size, true);
            p.items.push(part);
        }
        p
    }

    pub fn kind(&self) -> ParticleKind {
        self.spec.kind
    }
    pub fn len(&self) -> usize {
        self.items.len()
    }
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    fn rand(&mut self) -> f32 {
        self.counter = self.counter.wrapping_add(0x9e37_79b9);
        hash(self.counter)
    }

    fn spawn(&mut self, size: GridSize, anywhere: bool) -> Particle {
        let (w, h) = (size.cols as f32, size.rows as f32);
        let seed = self.rand().to_bits();
        let x = self.rand() * w;
        let y =
            if anywhere || self.spec.kind != ParticleKind::Snow { self.rand() * h } else { -1.0 - self.rand() * 4.0 };
        let (vx, vy) = match self.spec.kind {
            ParticleKind::Snow => (0.0, 2.0 + self.rand() * 5.0),
            _ => (0.0, 0.0),
        };
        Particle { x, y, vx, vy, life: f32::INFINITY, seed }
    }

    /// Adds `n` sparks flying out of `at`.
    pub fn burst(&mut self, at: Pointer, n: usize) {
        for _ in 0..n.min(MAX_PARTICLES.saturating_sub(self.items.len())) {
            let angle = self.rand() * std::f32::consts::TAU;
            let speed = (8.0 + self.rand() * 22.0) * self.spec.speed;
            let seed = self.rand().to_bits();
            let life = SPARK_LIFE * (0.6 + 0.4 * self.rand());
            self.items.push(Particle {
                x: at.col,
                y: at.row,
                // Cells are about twice as tall as wide: halve vertical speed to look round.
                vx: angle.cos() * speed,
                vy: angle.sin() * speed * 0.5,
                life,
                seed,
            });
        }
    }

    pub fn step(&mut self, dt: f32, size: GridSize, pointer: Option<Pointer>) {
        let dt = dt.clamp(0.0, 1.0 / 20.0);
        self.clock += dt;
        let t = self.clock;
        let speed = self.spec.speed;
        let (w, h) = (size.cols as f32, size.rows as f32);
        let kind = self.spec.kind;
        let mut respawn = Vec::new();
        for (i, p) in self.items.iter_mut().enumerate() {
            let phase = (p.seed % 1000) as f32 * 0.00628;
            // Pointer wind: push away inside the radius, aspect-corrected.
            let (mut ax, mut ay) = (0.0, 0.0);
            if let Some(m) = pointer {
                let (dx, dy) = (p.x - m.col, (p.y - m.row) * 2.0);
                let d = (dx * dx + dy * dy).sqrt();
                if d < PUSH_RADIUS {
                    let k = (1.0 - d / PUSH_RADIUS) * 120.0 / d.max(0.5);
                    ax += dx * k;
                    ay += dy * k * 0.5;
                }
            }
            match kind {
                ParticleKind::Snow => {
                    let sway = (t * 0.9 + phase).sin() * 1.5;
                    p.vx += (ax + (sway - p.vx) * 2.0) * dt;
                    p.vy += (ay + ((2.0 + (p.seed % 5) as f32) - p.vy) * 1.5) * dt;
                    p.x += p.vx * dt * speed;
                    p.y += p.vy * dt * speed;
                }
                ParticleKind::Dust => {
                    let fx = (p.y * 0.15 + t * 0.3 + phase).sin() * 0.8;
                    let fy = (p.x * 0.11 - t * 0.2 + phase).cos() * 0.4;
                    p.vx += (ax + (fx - p.vx) * 1.5) * dt;
                    p.vy += (ay + (fy - p.vy) * 1.5) * dt;
                    p.x += p.vx * dt * speed;
                    p.y += p.vy * dt * speed;
                }
                ParticleKind::Sparkle => {
                    // Home is where it spawned; the pointer pushes, a spring brings it back.
                    p.vx += (ax - p.vx * 4.0) * dt;
                    p.vy += (ay - p.vy * 4.0) * dt;
                    p.x += p.vx * dt;
                    p.y += p.vy * dt;
                }
                ParticleKind::Spark => {
                    p.vx *= 1.0 - 2.5 * dt;
                    p.vy = p.vy * (1.0 - 2.5 * dt) + 6.0 * dt;
                    p.x += p.vx * dt;
                    p.y += p.vy * dt;
                    p.life -= dt;
                }
            }
            if p.x < -2.0 {
                p.x += w + 4.0
            } else if p.x > w + 2.0 {
                p.x -= w + 4.0
            }
            let gone = match kind {
                ParticleKind::Snow => p.y > h + 1.0,
                ParticleKind::Dust => {
                    if p.y < -2.0 {
                        p.y += h + 4.0
                    } else if p.y > h + 2.0 {
                        p.y -= h + 4.0
                    }
                    false
                }
                ParticleKind::Sparkle => false,
                ParticleKind::Spark => p.life <= 0.0,
            };
            if gone {
                respawn.push(i);
            }
        }
        if kind == ParticleKind::Spark {
            self.items.retain(|p| p.life > 0.0);
            return;
        }
        for i in respawn {
            let fresh = self.spawn(size, false);
            self.items[i] = fresh;
        }
    }

    /// Visits each particle that is on the grid.
    pub fn dots(&self, size: GridSize, mut f: impl FnMut(Dot)) {
        let glyphs = self.spec.glyphs.as_bytes();
        if glyphs.is_empty() {
            return;
        }
        let t = self.clock;
        for p in &self.items {
            if p.x < 0.0 || p.y < 0.0 {
                continue;
            }
            let (col, row) = (p.x as u32, p.y as u32);
            if col >= size.cols || row >= size.rows {
                continue;
            }
            let level = match self.spec.kind {
                ParticleKind::Snow => 0.35 + 0.65 * ((p.seed % 7) as f32 / 6.0),
                ParticleKind::Dust => 0.25 + 0.35 * ((p.seed % 5) as f32 / 4.0),
                ParticleKind::Sparkle => {
                    let rate = 0.6 + (p.seed % 13) as f32 * 0.15;
                    let s = ((t * rate + (p.seed % 997) as f32).sin() * 0.5 + 0.5).powi(4);
                    if s < 0.08 {
                        continue;
                    }
                    s
                }
                ParticleKind::Spark => (p.life / SPARK_LIFE).clamp(0.0, 1.0),
            };
            let i = ((level * (glyphs.len() - 1) as f32).round() as usize).min(glyphs.len() - 1);
            f(Dot { col, row, ch: glyphs[i], color: self.spec.color.scale(0.45 + 0.55 * level), level });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: GridSize = GridSize { cols: 80, rows: 30 };

    fn count(p: &Particles) -> usize {
        let mut n = 0;
        p.dots(SIZE, |_| n += 1);
        n
    }

    #[test]
    fn snow_keeps_its_count_while_falling_for_a_long_time() {
        let mut p = Particles::new(ParticleSpec { count: 200, ..ParticleSpec::new(ParticleKind::Snow) }, SIZE);
        for _ in 0..1200 {
            p.step(1.0 / 30.0, SIZE, None);
        }
        assert_eq!(p.len(), 200);
        assert!(count(&p) > 100, "most flakes are on screen");
    }

    #[test]
    fn sparks_burst_then_die() {
        let mut p = Particles::new(ParticleSpec::new(ParticleKind::Spark), SIZE);
        assert!(p.is_empty());
        p.burst(Pointer { col: 40.0, row: 15.0 }, 30);
        assert_eq!(p.len(), 30);
        for _ in 0..60 {
            p.step(1.0 / 30.0, SIZE, None);
        }
        assert!(p.is_empty());
    }

    #[test]
    fn pointer_pushes_sparkles_off_their_home() {
        let mut p = Particles::new(ParticleSpec { count: 1, ..ParticleSpec::new(ParticleKind::Sparkle) }, SIZE);
        let start = p.items[0];
        let m = Pointer { col: start.x - 1.0, row: start.y };
        for _ in 0..10 {
            p.step(1.0 / 30.0, SIZE, Some(m));
        }
        assert!(p.items[0].x > start.x + 0.2, "pushed right: {} -> {}", start.x, p.items[0].x);
    }

    #[test]
    fn count_is_capped() {
        let p = Particles::new(ParticleSpec { count: 1_000_000, ..ParticleSpec::new(ParticleKind::Dust) }, SIZE);
        assert_eq!(p.len(), MAX_PARTICLES);
    }
}

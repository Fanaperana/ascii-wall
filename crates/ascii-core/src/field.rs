//! Pointer physics on the grid: the cursor pushes glyphs away, a click sends a ripple,
//! and springs pull every glyph back home. Units are cells; time is seconds.

use crate::grid::GridSize;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pointer {
    pub col: f32,
    pub row: f32,
}

#[derive(Clone, Copy, Debug)]
struct Ripple {
    at: Pointer,
    age: f32,
}

/// What the pointer does to the glyphs around it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MouseMode {
    #[default]
    Push,
    Attract,
    /// No bend and no glow from the cursor (clicks still ripple).
    Off,
}

impl MouseMode {
    pub const ALL: [MouseMode; 3] = [MouseMode::Push, MouseMode::Attract, MouseMode::Off];

    pub fn name(self) -> &'static str {
        match self {
            MouseMode::Push => "push",
            MouseMode::Attract => "attract",
            MouseMode::Off => "off",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.name().eq_ignore_ascii_case(name))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mouse {
    pub mode: MouseMode,
    /// 0..=4: 1 is the default push.
    pub strength: f32,
    /// Reach, in cell widths.
    pub radius: f32,
    /// 0.25..=4: how far the force keeps its strength toward the edge (1 is a smooth falloff).
    pub spread: f32,
}

impl Default for Mouse {
    fn default() -> Self {
        Self { mode: MouseMode::Push, strength: 1.0, radius: 9.0, spread: 1.0 }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct FieldTuning {
    /// Cursor influence radius, in cell widths.
    pub radius: f32,
    /// Peak push at the cursor, in cells per second squared.
    pub push: f32,
    pub spring: f32,
    pub damping: f32,
    /// Ripple ring speed, in cell widths per second.
    pub ripple_speed: f32,
    pub ripple_life: f32,
    pub ripple_width: f32,
    /// Cursor force falls off as `(1 - d / radius) ^ falloff`.
    pub falloff: f32,
}

impl Default for FieldTuning {
    fn default() -> Self {
        Self {
            radius: 9.0,
            push: BASE_PUSH,
            spring: 90.0,
            damping: 12.0,
            ripple_speed: 45.0,
            ripple_life: 1.6,
            ripple_width: 2.5,
            falloff: 2.0,
        }
    }
}

impl FieldTuning {
    /// The default tuning with the cursor set by `mouse` (attract is a negative push).
    pub fn with_mouse(mouse: Mouse) -> Self {
        let base = Self::default();
        let sign = match mouse.mode {
            MouseMode::Push => 1.0,
            MouseMode::Attract => -1.0,
            MouseMode::Off => 0.0,
        };
        Self {
            radius: if mouse.mode == MouseMode::Off { 0.0 } else { mouse.radius.clamp(1.0, 200.0) },
            push: base.push * sign * mouse.strength.clamp(0.0, 4.0),
            falloff: 2.0 / mouse.spread.clamp(0.25, 4.0),
            ..base
        }
    }
}

pub struct Field {
    size: GridSize,
    /// Cell height / width, so distances are round on screen.
    aspect: f32,
    tuning: FieldTuning,
    offset: Vec<[f32; 2]>,
    vel: Vec<[f32; 2]>,
    glow: Vec<f32>,
    pointer: Option<Pointer>,
    ripples: Vec<Ripple>,
    /// One-frame pushes from scripts: point, radius, strength (1 = like the cursor).
    pushes: Vec<(Pointer, f32, f32)>,
    /// True while any glyph is away from home or a ripple runs: the frame must redraw.
    active: bool,
}

const MAX_RIPPLES: usize = 8;
/// The default push, the unit for cursor and script strengths.
const BASE_PUSH: f32 = 260.0;
const REST: f32 = 0.002;
/// exp(-x^2) < 0.01 past this many ripple widths from the ring.
const BAND_CUT: f32 = 2.15;

impl Field {
    pub fn new(size: GridSize, aspect: f32) -> Self {
        Self::with_tuning(size, aspect, FieldTuning::default())
    }

    pub fn with_tuning(size: GridSize, aspect: f32, tuning: FieldTuning) -> Self {
        let n = size.len();
        Self {
            size,
            aspect,
            tuning,
            offset: vec![[0.0; 2]; n],
            vel: vec![[0.0; 2]; n],
            glow: vec![0.0; n],
            pointer: None,
            ripples: Vec::new(),
            pushes: Vec::new(),
            active: false,
        }
    }

    pub fn set_tuning(&mut self, tuning: FieldTuning) {
        self.tuning = tuning;
    }

    pub fn size(&self) -> GridSize {
        self.size
    }
    pub fn is_active(&self) -> bool {
        self.active || self.pointer.is_some() || !self.ripples.is_empty()
    }

    pub fn set_pointer(&mut self, pointer: Option<Pointer>) {
        self.pointer = pointer;
    }

    pub fn click(&mut self, at: Pointer) {
        if self.ripples.len() == MAX_RIPPLES {
            self.ripples.remove(0);
        }
        self.ripples.push(Ripple { at, age: 0.0 });
    }

    /// Pushes glyphs away from `at` during the next step only.
    pub fn push(&mut self, at: Pointer, radius: f32, strength: f32) {
        if self.pushes.len() < 64 {
            self.pushes.push((at, radius.clamp(0.0, 200.0), strength.clamp(-4.0, 4.0)));
        }
    }

    /// Glyph offset from its home, in cells.
    pub fn offset(&self, i: usize) -> [f32; 2] {
        self.offset[i]
    }
    /// Extra brightness in 0..=1 from the cursor and ripples.
    pub fn glow(&self, i: usize) -> f32 {
        self.glow[i]
    }

    pub fn step(&mut self, dt: f32) {
        // Large gaps (sleep, pause) must not explode the springs.
        let dt = dt.clamp(0.0, 1.0 / 30.0);
        let t = self.tuning;
        for r in &mut self.ripples {
            r.age += dt;
        }
        self.ripples.retain(|r| r.age < t.ripple_life);

        // Each ripple's ring, as squared inner and outer radii: outside it the band is below
        // the 0.01 cut, so most cells skip the sqrt and exp. Many clicks stay cheap.
        let reach = t.ripple_width * BAND_CUT;
        let rings: Vec<(Pointer, f32, f32, f32, f32)> = self
            .ripples
            .iter()
            .map(|r| {
                let ring = t.ripple_speed * r.age;
                let inner = (ring - reach).max(0.0);
                (r.at, ring, inner * inner, (ring + reach).powi(2), 1.0 - r.age / t.ripple_life)
            })
            .collect();
        let mut moving = false;
        for row in 0..self.size.rows {
            for col in 0..self.size.cols {
                let i = (row * self.size.cols + col) as usize;
                let (cx, cy) = (col as f32 + 0.5, row as f32 + 0.5);
                let mut force = [0.0f32; 2];
                let mut glow = 0.0f32;
                // Script pushes keep their own sign: they scale the default push, not the
                // cursor's (which attract may flip).
                let cursor = self.pointer.map(|p| (p, t.radius, t.push / BASE_PUSH));
                for (p, radius, strength) in cursor.into_iter().chain(self.pushes.iter().copied()) {
                    let (dx, dy) = (cx - p.col, (cy - p.row) * self.aspect);
                    let d = (dx * dx + dy * dy).sqrt();
                    if d < radius {
                        let k = 1.0 - d / radius;
                        let k2 = k.powf(t.falloff) * strength;
                        let inv = 1.0 / d.max(0.3);
                        force[0] += dx * inv * BASE_PUSH * k2;
                        force[1] += dy * inv * BASE_PUSH * k2 / self.aspect;
                        glow = glow.max(k2.abs() * 0.6);
                    }
                }
                for &(at, ring, inner2, outer2, fade) in &rings {
                    let (dx, dy) = (cx - at.col, (cy - at.row) * self.aspect);
                    let d2 = dx * dx + dy * dy;
                    if d2 < inner2 || d2 > outer2 {
                        continue;
                    }
                    let d = d2.sqrt();
                    let band = (-((d - ring) / t.ripple_width).powi(2)).exp();
                    let k = band * fade;
                    if k > 0.01 {
                        let inv = 1.0 / d.max(0.3);
                        force[0] += dx * inv * BASE_PUSH * 1.5 * k;
                        force[1] += dy * inv * BASE_PUSH * 1.5 * k / self.aspect;
                        glow = glow.max(k);
                    }
                }
                let (o, v) = (&mut self.offset[i], &mut self.vel[i]);
                for a in 0..2 {
                    let acc = force[a] - t.spring * o[a] - t.damping * v[a];
                    v[a] += acc * dt;
                    o[a] += v[a] * dt;
                }
                if o[0].abs() > REST || o[1].abs() > REST || v[0].abs() > REST || v[1].abs() > REST {
                    moving = true;
                } else {
                    *o = [0.0; 2];
                    *v = [0.0; 2];
                }
                // Glow follows its target fast up, slower down.
                let g = &mut self.glow[i];
                *g = if glow > *g { glow } else { (*g - dt * 2.5).max(glow) };
                if *g > REST {
                    moving = true;
                }
            }
        }
        self.pushes.clear();
        self.active = moving;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: GridSize = GridSize { cols: 40, rows: 20 };

    fn idx(col: u32, row: u32) -> usize {
        (row * SIZE.cols + col) as usize
    }

    #[test]
    fn cursor_pushes_neighbours_away_and_springs_return_them() {
        let mut f = Field::new(SIZE, 2.0);
        f.set_pointer(Some(Pointer { col: 20.0, row: 10.0 }));
        for _ in 0..30 {
            f.step(1.0 / 60.0);
        }
        // The cell right of the cursor moves right; the one to the left moves left.
        assert!(f.offset(idx(22, 9))[0] > 0.1, "right neighbour {:?}", f.offset(idx(22, 9)));
        assert!(f.offset(idx(17, 9))[0] < -0.1);
        // Far cells stay home.
        assert_eq!(f.offset(idx(0, 0)), [0.0, 0.0]);
        f.set_pointer(None);
        for _ in 0..300 {
            f.step(1.0 / 60.0);
        }
        assert!(f.offset(idx(22, 9))[0].abs() < 0.01);
        assert!(!f.is_active(), "field comes to rest");
    }

    #[test]
    fn ripple_ring_travels_outward_and_dies() {
        let mut f = Field::new(SIZE, 2.0);
        f.click(Pointer { col: 20.0, row: 10.0 });
        for _ in 0..12 {
            f.step(1.0 / 60.0);
        }
        // After 0.2 s the ring is about 9 cells out: a cell there glows, the centre less.
        let ring = f.glow(idx(29, 10));
        assert!(ring > 0.3, "ring glow {ring}");
        for _ in 0..200 {
            f.step(1.0 / 60.0);
        }
        assert!(!f.is_active());
    }

    #[test]
    fn huge_time_step_is_clamped() {
        let mut f = Field::new(SIZE, 2.0);
        f.set_pointer(Some(Pointer { col: 20.0, row: 10.0 }));
        f.step(10.0);
        assert!(f.offset(idx(21, 10))[0].abs() < 5.0);
    }

    #[test]
    fn attract_pulls_neighbours_in_and_off_leaves_them() {
        let mouse = |mode| Mouse { mode, ..Mouse::default() };
        let mut f = Field::with_tuning(SIZE, 2.0, FieldTuning::with_mouse(mouse(MouseMode::Attract)));
        f.set_pointer(Some(Pointer { col: 20.0, row: 10.0 }));
        for _ in 0..30 {
            f.step(1.0 / 60.0);
        }
        assert!(f.offset(idx(23, 9))[0] < -0.1, "pulled left toward the cursor: {:?}", f.offset(idx(23, 9)));
        let mut f = Field::with_tuning(SIZE, 2.0, FieldTuning::with_mouse(mouse(MouseMode::Off)));
        f.set_pointer(Some(Pointer { col: 20.0, row: 10.0 }));
        f.step(1.0 / 60.0);
        assert_eq!(f.offset(idx(21, 10)), [0.0, 0.0]);
        assert_eq!(MouseMode::parse("Attract"), Some(MouseMode::Attract));
    }
}

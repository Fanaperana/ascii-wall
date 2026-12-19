//! The noise field: slow value noise that drifts across the grid and scales each cell's
//! tone, so a still picture breathes and moves. Pure function of position and time.

use crate::style::hash;

/// Where the noise pattern drifts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Direction {
    Up,
    Down,
    Left,
    #[default]
    Right,
    UpLeft,
    UpRight,
    DownLeft,
    DownRight,
}

impl Direction {
    pub const ALL: [Direction; 8] = [
        Direction::Up,
        Direction::Down,
        Direction::Left,
        Direction::Right,
        Direction::UpLeft,
        Direction::UpRight,
        Direction::DownLeft,
        Direction::DownRight,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Direction::Up => "up",
            Direction::Down => "down",
            Direction::Left => "left",
            Direction::Right => "right",
            Direction::UpLeft => "up-left",
            Direction::UpRight => "up-right",
            Direction::DownLeft => "down-left",
            Direction::DownRight => "down-right",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|d| d.name().eq_ignore_ascii_case(name))
    }

    /// Unit vector in cells (x right, y down).
    fn vector(self) -> [f32; 2] {
        const D: f32 = std::f32::consts::FRAC_1_SQRT_2;
        match self {
            Direction::Up => [0.0, -1.0],
            Direction::Down => [0.0, 1.0],
            Direction::Left => [-1.0, 0.0],
            Direction::Right => [1.0, 0.0],
            Direction::UpLeft => [-D, -D],
            Direction::UpRight => [D, -D],
            Direction::DownLeft => [-D, D],
            Direction::DownRight => [D, D],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoiseField {
    /// 0..=1: how far the noise scales a tone (0 is off, 0.5 is 0.5x to 1.5x).
    pub strength: f32,
    pub direction: Direction,
    /// Size of one noise feature, in cell widths.
    pub scale: f32,
    /// Drift, in noise features per 4 seconds (1 is a slow drift).
    pub speed: f32,
}

impl Default for NoiseField {
    fn default() -> Self {
        Self { strength: 0.0, direction: Direction::Right, scale: 24.0, speed: 1.0 }
    }
}

impl NoiseField {
    pub fn is_on(&self) -> bool {
        self.strength > 0.0
    }

    /// The tone multiplier at cell (col, row) at time `t`: 1 - strength .. 1 + strength.
    /// `aspect` is cell height / width, so features are round on screen.
    pub fn factor(&self, col: f32, row: f32, aspect: f32, t: f32) -> f32 {
        let n = self.sample(col, row, aspect, t);
        1.0 + self.strength.clamp(0.0, 1.0) * (2.0 * n - 1.0)
    }

    /// Noise in 0..=1: two octaves of value noise, drifting and slowly changing shape.
    pub fn sample(&self, col: f32, row: f32, aspect: f32, t: f32) -> f32 {
        let scale = self.scale.max(1.0);
        let [dx, dy] = self.direction.vector();
        let drift = t * self.speed * 0.25;
        let (x, y) = (col / scale - dx * drift, row * aspect / scale - dy * drift);
        let z = t * self.speed * 0.08;
        let a = value3(x, y, z);
        let b = value3(x * 2.03 + 17.1, y * 2.03 - 9.4, z * 1.7);
        // Stretch the middle of the range: value noise rarely reaches its ends.
        ((a * 0.67 + b * 0.33 - 0.5) * 1.6 + 0.5).clamp(0.0, 1.0)
    }
}

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

fn lattice(x: i32, y: i32, z: i32) -> f32 {
    hash(
        (x as u32).wrapping_mul(0x8da6_b343)
            ^ (y as u32).wrapping_mul(0xd816_3841)
            ^ (z as u32).wrapping_mul(0xcb1a_b31f),
    )
}

fn value3(x: f32, y: f32, z: f32) -> f32 {
    let (x0, y0, z0) = (x.floor(), y.floor(), z.floor());
    let (fx, fy, fz) = (smooth(x - x0), smooth(y - y0), smooth(z - z0));
    let (ix, iy, iz) = (x0 as i32, y0 as i32, z0 as i32);
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let plane = |z: i32| {
        let top = lerp(lattice(ix, iy, z), lattice(ix + 1, iy, z), fx);
        let bottom = lerp(lattice(ix, iy + 1, z), lattice(ix + 1, iy + 1, z), fx);
        lerp(top, bottom, fy)
    };
    lerp(plane(iz), plane(iz + 1), fz)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_stays_in_range_varies_and_drifts_with_time() {
        let n = NoiseField { strength: 0.5, ..NoiseField::default() };
        let samples: Vec<f32> =
            (0..400).map(|i| n.sample((i % 40) as f32 * 3.0, (i / 40) as f32 * 3.0, 2.0, 0.0)).collect();
        assert!(samples.iter().all(|s| (0.0..=1.0).contains(s)));
        let (lo, hi) = samples.iter().fold((1.0f32, 0.0f32), |(l, h), &s| (l.min(s), h.max(s)));
        assert!(hi - lo > 0.6, "uses the range: {lo}..{hi}");
        assert_ne!(n.sample(5.0, 5.0, 2.0, 0.0), n.sample(5.0, 5.0, 2.0, 2.0), "moves over time");
        let f = n.factor(5.0, 5.0, 2.0, 1.0);
        assert!((0.5..=1.5).contains(&f));
        assert_eq!(NoiseField::default().factor(5.0, 5.0, 2.0, 1.0), 1.0, "off is neutral");
    }

    #[test]
    fn rightward_drift_moves_the_pattern_right() {
        // Shape change over time is slow, so the pattern at x after dt matches the one at x - shift.
        let n = NoiseField { strength: 1.0, speed: 1.0, scale: 10.0, ..NoiseField::default() };
        let shift = 1.0 * 0.25 * 10.0; // cells per second
        let now: Vec<f32> = (0..30).map(|c| n.sample(c as f32, 4.0, 2.0, 0.0)).collect();
        let later: Vec<f32> = (0..30).map(|c| n.sample(c as f32 + shift, 4.0, 2.0, 1.0)).collect();
        let err: f32 = now.iter().zip(&later).map(|(a, b)| (a - b).abs()).sum::<f32>() / 30.0;
        assert!(err < 0.12, "pattern followed the drift: mean error {err}");
    }

    #[test]
    fn directions_parse_by_name() {
        for d in Direction::ALL {
            assert_eq!(Direction::parse(d.name()), Some(d));
        }
        assert_eq!(Direction::parse("sideways"), None);
    }
}

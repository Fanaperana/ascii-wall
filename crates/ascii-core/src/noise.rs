//! The noise field: Perlin (gradient) noise that flows across the grid in one direction and
//! scales each cell's tone, so a still picture moves. Pure function of position and time.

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
    /// 0..=1: how far the noise moves a tone (0 is off, 0.5 is -0.25 to +0.25).
    pub strength: f32,
    pub direction: Direction,
    /// Size of one noise feature, in cell widths.
    pub scale: f32,
    /// Flow, in noise features per 2 seconds (1 is a calm flow).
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

    /// The tone offset at cell (col, row) at time `t`: -strength/2 .. +strength/2. An offset,
    /// not a multiplier, so the field also shows as waves of dots where the picture is black.
    /// `aspect` is cell height / width, so features are round on screen.
    pub fn offset(&self, col: f32, row: f32, aspect: f32, t: f32) -> f32 {
        let n = self.sample(col, row, aspect, t);
        self.strength.clamp(0.0, 1.0) * (n - 0.5)
    }

    /// Noise in 0..=1: two octaves of Perlin noise. Both octaves flow the same way, and the
    /// shape changes only slowly, so the eye reads one directed flow, not a boil.
    pub fn sample(&self, col: f32, row: f32, aspect: f32, t: f32) -> f32 {
        let scale = self.scale.max(1.0);
        let [dx, dy] = self.direction.vector();
        let drift = t * self.speed * FLOW;
        let (x, y) = (col / scale - dx * drift, row * aspect / scale - dy * drift);
        let z = t * self.speed * 0.04;
        let a = perlin3(x, y, z);
        let b = perlin3(x * 2.03 + 17.1, y * 2.03 - 9.4, z * 1.7);
        // Perlin output is about -0.7..0.7 in practice; stretch it to use the range.
        (0.5 + (a * 0.7 + b * 0.3) * 0.85).clamp(0.0, 1.0)
    }
}

/// Noise features per second at speed 1.
pub const FLOW: f32 = 0.5;

/// Perlin's quintic fade: no visible grid lines, unlike a cubic.
fn fade(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

fn lattice(x: i32, y: i32, z: i32) -> f32 {
    hash(
        (x as u32).wrapping_mul(0x8da6_b343)
            ^ (y as u32).wrapping_mul(0xd816_3841)
            ^ (z as u32).wrapping_mul(0xcb1a_b31f),
    )
}

/// The dot product of a lattice gradient (one of Perlin's 12 cube-edge vectors) and the
/// offset from that lattice point.
fn grad(ix: i32, iy: i32, iz: i32, x: f32, y: f32, z: f32) -> f32 {
    let h = (lattice(ix, iy, iz) * 12.0) as u32 % 12;
    match h {
        0 => x + y,
        1 => -x + y,
        2 => x - y,
        3 => -x - y,
        4 => x + z,
        5 => -x + z,
        6 => x - z,
        7 => -x - z,
        8 => y + z,
        9 => -y + z,
        10 => y - z,
        _ => -y - z,
    }
}

/// 3D gradient noise, about -1..1.
fn perlin3(x: f32, y: f32, z: f32) -> f32 {
    let (x0, y0, z0) = (x.floor(), y.floor(), z.floor());
    let (rx, ry, rz) = (x - x0, y - y0, z - z0);
    let (u, v, w) = (fade(rx), fade(ry), fade(rz));
    let (ix, iy, iz) = (x0 as i32, y0 as i32, z0 as i32);
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let plane = |dz: i32| {
        let (k, z) = (iz + dz, rz - dz as f32);
        let top = lerp(grad(ix, iy, k, rx, ry, z), grad(ix + 1, iy, k, rx - 1.0, ry, z), u);
        let bottom = lerp(grad(ix, iy + 1, k, rx, ry - 1.0, z), grad(ix + 1, iy + 1, k, rx - 1.0, ry - 1.0, z), u);
        lerp(top, bottom, v)
    };
    lerp(plane(0), plane(1), w)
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
        let f = n.offset(5.0, 5.0, 2.0, 1.0);
        assert!((-0.25..=0.25).contains(&f));
        assert_eq!(NoiseField::default().offset(5.0, 5.0, 2.0, 1.0), 0.0, "off is neutral");
    }

    #[test]
    fn rightward_drift_moves_the_pattern_right() {
        // Shape change over time is slow, so the pattern at x after dt matches the one at x - shift.
        let n = NoiseField { strength: 1.0, speed: 1.0, scale: 10.0, ..NoiseField::default() };
        let shift = 1.0 * FLOW * 10.0; // cells per second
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

//! Frame pacing that yields to the user's apps: the wallpaper slows down when the system
//! is busy or when its own frames get expensive, and speeds back up slowly.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pacer {
    /// The frame rate asked for when the system is quiet.
    target: f32,
    current: f32,
}

/// System CPU use above this starts to slow the wallpaper down.
const BUSY: f32 = 0.55;
/// Above this the wallpaper drops to its floor rate.
const VERY_BUSY: f32 = 0.85;
const FLOOR_FPS: f32 = 4.0;
/// Own work may use at most this share of each frame interval.
const WORK_SHARE: f32 = 0.35;

impl Pacer {
    pub fn new(target_fps: u32) -> Self {
        let target = (target_fps as f32).clamp(1.0, 120.0);
        Self { target, current: target }
    }

    pub fn fps(&self) -> f32 {
        self.current
    }

    /// Updates the rate from system CPU use (0..=1) and the last frame's own work in ms.
    /// Drops at once; recovers by 10% per update so a short pause in load does not flap.
    pub fn update(&mut self, system_busy: f32, work_ms: f32) -> f32 {
        let load_cap = if system_busy >= VERY_BUSY {
            FLOOR_FPS
        } else if system_busy > BUSY {
            let k = (system_busy - BUSY) / (VERY_BUSY - BUSY);
            self.target + (FLOOR_FPS - self.target) * k
        } else {
            self.target
        };
        let work_cap = if work_ms > 0.0 { 1000.0 * WORK_SHARE / work_ms } else { self.target };
        let want = load_cap.min(work_cap).clamp(FLOOR_FPS.min(self.target), self.target);
        self.current = if want < self.current { want } else { (self.current * 1.1).min(want) };
        self.current
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quiet_system_runs_at_target() {
        let mut p = Pacer::new(30);
        assert_eq!(p.update(0.1, 3.0), 30.0);
    }

    #[test]
    fn busy_system_drops_at_once_and_recovers_slowly() {
        let mut p = Pacer::new(30);
        assert_eq!(p.update(0.95, 3.0), FLOOR_FPS);
        let next = p.update(0.1, 3.0);
        assert!(next > FLOOR_FPS && next < 5.0, "recovers 10% per update: {next}");
        for _ in 0..60 {
            p.update(0.1, 3.0);
        }
        assert_eq!(p.fps(), 30.0);
    }

    #[test]
    fn expensive_frames_lower_the_rate() {
        let mut p = Pacer::new(60);
        // 20 ms of work at 35% share allows 17.5 fps.
        assert!((p.update(0.0, 20.0) - 17.5).abs() < 0.01);
    }

    #[test]
    fn mid_load_scales_between_target_and_floor() {
        let mut p = Pacer::new(30);
        let f = p.update(0.70, 1.0);
        assert!(f < 30.0 && f > FLOOR_FPS, "{f}");
    }
}

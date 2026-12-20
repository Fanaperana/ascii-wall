//! System load reading for the frame pacer.
//!
//! The process stays at normal priority on purpose. Measured under 16 busy threads: idle or
//! below-normal priority let Windows stall the wallpaper for 2.5 to 6.8 s, and EcoQoS
//! doubled the work per frame (7 to 13 ms) by lowering the CPU clock. The pacer keeps the
//! cost low instead: it cuts the frame rate, not the priority, when the system is busy.

use windows_sys::Win32::Foundation::FILETIME;
use windows_sys::Win32::System::Threading::GetSystemTimes;

fn ticks(t: FILETIME) -> u64 {
    (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64
}

/// System CPU use since the last call, 0..=1.
pub struct Load {
    last: Option<(u64, u64)>,
}

impl Load {
    pub fn new() -> Self {
        Self { last: None }
    }

    pub fn sample(&mut self) -> f32 {
        let zero = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
        let (mut idle, mut kernel, mut user) = (zero, zero, zero);
        if unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } == 0 {
            return 0.0;
        }
        // Kernel time includes idle time.
        let (idle, total) = (ticks(idle), ticks(kernel) + ticks(user));
        let busy = match self.last {
            Some((i0, t0)) if total > t0 => 1.0 - (idle - i0) as f32 / (total - t0) as f32,
            _ => 0.0,
        };
        self.last = Some((idle, total));
        busy.clamp(0.0, 1.0)
    }
}

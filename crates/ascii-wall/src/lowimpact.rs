//! Keeps the wallpaper out of the user's way: Windows efficiency mode (EcoQoS) and idle
//! priority for the process, background mode for the render thread, and a system load
//! reading for the frame pacer.

use windows_sys::Win32::Foundation::FILETIME;
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentThread, GetSystemTimes, IDLE_PRIORITY_CLASS, PROCESS_POWER_THROTTLING_CURRENT_VERSION,
    PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_STATE, ProcessPowerThrottling, SetPriorityClass,
    SetProcessInformation, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN,
};

/// Efficiency mode, as Task Manager shows it: EcoQoS plus idle priority class.
/// Failures are ignored: the wallpaper still works at normal priority.
pub fn enter_efficiency_mode() {
    let state = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        StateMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
    };
    unsafe {
        let me = GetCurrentProcess();
        SetProcessInformation(
            me,
            ProcessPowerThrottling,
            &state as *const _ as *const _,
            std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        );
        SetPriorityClass(me, IDLE_PRIORITY_CLASS);
    }
}

/// Lowers CPU, disk and memory priority of the calling thread.
pub fn background_thread() {
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN) };
}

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

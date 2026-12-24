//! Small wrappers around the Windows APIs the island reads from.

use std::sync::OnceLock;
use std::time::Instant;

use windows::core::{w, Result, HSTRING, PCWSTR};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, FILETIME, HWND, RECT};
use windows::Win32::Globalization::{
    GetDateFormatEx, GetTimeFormatEx, ENUM_DATE_FORMATS_FLAGS, TIME_NOSECONDS,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, HMONITOR, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::Registry::{
    RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ,
};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;
use windows::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetForegroundWindow, GetWindowRect, IsWindowVisible,
};

use crate::model::Battery;

/// Seconds since the app started.
pub fn now() -> f64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f64()
}

/// Current time in the user's own format, for example `9:41 PM` or `21:41`.
pub fn time_text() -> String {
    let mut buffer = [0u16; 64];
    let len = unsafe {
        GetTimeFormatEx(
            PCWSTR::null(),
            TIME_NOSECONDS,
            None,
            PCWSTR::null(),
            Some(&mut buffer),
        )
    };
    from_wide(&buffer, len)
}

/// Current date in the user's language, for example `Friday, 25 December`.
pub fn date_text() -> String {
    let mut buffer = [0u16; 128];
    let len = unsafe {
        GetDateFormatEx(
            PCWSTR::null(),
            ENUM_DATE_FORMATS_FLAGS(0),
            None,
            w!("dddd, d MMMM"),
            Some(&mut buffer),
            PCWSTR::null(),
        )
    };
    from_wide(&buffer, len)
}

/// `len` includes the terminating null, and is 0 on failure.
fn from_wide(buffer: &[u16], len: i32) -> String {
    String::from_utf16_lossy(&buffer[..(len.max(1) - 1) as usize])
}

/// `None` on a computer without a battery.
pub fn battery() -> Option<Battery> {
    const NO_BATTERY: u8 = 128;
    const UNKNOWN: u8 = 255;
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut s) }.ok()?;
    if s.BatteryFlag == UNKNOWN || s.BatteryFlag & NO_BATTERY != 0 || s.BatteryLifePercent > 100 {
        return None;
    }
    Some(Battery {
        percent: s.BatteryLifePercent,
        plugged_in: s.ACLineStatus == 1,
    })
}

pub fn memory_load() -> f32 {
    let mut s = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    match unsafe { GlobalMemoryStatusEx(&mut s) } {
        Ok(()) => s.dwMemoryLoad as f32 / 100.0,
        Err(_) => 0.0,
    }
}

/// Measures CPU use between two calls to `sample`.
#[derive(Default)]
pub struct CpuMeter {
    idle: u64,
    total: u64,
}

impl CpuMeter {
    pub fn sample(&mut self) -> Option<f32> {
        let (mut idle, mut kernel, mut user) = Default::default();
        unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.ok()?;
        // Kernel time already includes idle time.
        Some(self.update(ticks(idle), ticks(kernel) + ticks(user)))
    }

    fn update(&mut self, idle: u64, total: u64) -> f32 {
        let idle_delta = idle.saturating_sub(self.idle) as f32;
        let total_delta = total.saturating_sub(self.total) as f32;
        (self.idle, self.total) = (idle, total);
        if total_delta > 0.0 {
            (1.0 - idle_delta / total_delta).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }
}

fn ticks(t: FILETIME) -> u64 {
    u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime)
}

/// True when another app covers the whole monitor the island is on, such as a
/// game or a full-screen video.
pub fn fullscreen_app_on(monitor: HMONITOR, own: HWND) -> bool {
    unsafe {
        let window = GetForegroundWindow();
        if window.is_invalid() || window == own || !IsWindowVisible(window).as_bool() {
            return false;
        }
        if MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST) != monitor {
            return false;
        }
        let mut class = [0u16; 64];
        let len = GetClassNameW(window, &mut class).max(0) as usize;
        let class = String::from_utf16_lossy(&class[..len]);
        // The desktop itself also covers the whole monitor.
        if class == "Progman" || class == "WorkerW" {
            return false;
        }
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let mut rect = RECT::default();
        GetMonitorInfoW(monitor, &mut info).as_bool()
            && GetWindowRect(window, &mut rect).is_ok()
            && covers(rect, info.rcMonitor)
    }
}

fn covers(window: RECT, monitor: RECT) -> bool {
    window.left <= monitor.left
        && window.top <= monitor.top
        && window.right >= monitor.right
        && window.bottom >= monitor.bottom
}

const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const RUN_VALUE: PCWSTR = w!("DynamicWindowIsland");

pub fn starts_with_windows() -> bool {
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            RUN_KEY,
            RUN_VALUE,
            RRF_RT_REG_SZ,
            None,
            None,
            None,
        )
    }
    .is_ok()
}

pub fn set_starts_with_windows(enabled: bool) -> Result<()> {
    if !enabled {
        let result = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, RUN_VALUE) };
        return if result == ERROR_FILE_NOT_FOUND {
            Ok(())
        } else {
            result.ok()
        };
    }
    let exe = std::env::current_exe().map_err(windows::core::Error::from)?;
    let mut command: Vec<u16> = HSTRING::from(format!("\"{}\"", exe.display()))
        .as_wide()
        .to_vec();
    command.push(0);
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            RUN_KEY,
            RUN_VALUE,
            REG_SZ.0,
            Some(command.as_ptr().cast()),
            (command.len() * 2) as u32,
        )
    }
    .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_is_the_busy_share_of_elapsed_time() {
        let mut m = CpuMeter::default();
        m.update(1000, 2000);
        assert_eq!(m.update(1075, 2100), 0.25);
        assert_eq!(m.update(1075, 2100), 0.0, "no time passed");
    }

    #[test]
    fn maximised_window_does_not_count_as_fullscreen() {
        let rect = |left, top, right, bottom| RECT {
            left,
            top,
            right,
            bottom,
        };
        let monitor = rect(0, 0, 2560, 1440);
        assert!(covers(rect(0, 0, 2560, 1440), monitor));
        assert!(
            !covers(rect(-8, -8, 2568, 1400), monitor),
            "taskbar visible"
        );
    }

    #[test]
    fn windows_calls_return_sane_values() {
        assert!(!time_text().is_empty());
        assert!(!date_text().is_empty());
        let memory = memory_load();
        assert!(memory > 0.0 && memory <= 1.0);
        assert!(CpuMeter::default().sample().is_some());
    }
}

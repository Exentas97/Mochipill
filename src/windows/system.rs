use std::sync::OnceLock;
use std::time::Instant;

use windows::core::{w, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{FILETIME, HWND, RECT, SYSTEMTIME};
use windows::Win32::Globalization::{
    GetDateFormatEx, GetLocaleInfoEx, GetTimeFormatEx, ENUM_DATE_FORMATS_FLAGS,
    LOCALE_IFIRSTDAYOFWEEK, LOCALE_SSHORTESTDAYNAME1, TIME_FORMAT_FLAGS, TIME_NOSECONDS,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, HMONITOR, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives};
use windows::Win32::System::Diagnostics::Debug::{SetThreadErrorMode, SEM_FAILCRITICALERRORS};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::RemoteDesktop::{
    WTSFreeMemory, WTSQuerySessionInformationW, WTSSessionInfo, WTSINFOW,
    WTS_CURRENT_SERVER_HANDLE, WTS_CURRENT_SESSION,
};
use windows::Win32::System::SystemInformation::{
    GetLocalTime, GetTickCount64, GlobalMemoryStatusEx, MEMORYSTATUSEX,
};
use windows::Win32::System::Threading::GetSystemTimes;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, VIRTUAL_KEY, VK_CAPITAL, VK_NUMLOCK,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetForegroundWindow, GetWindowRect, IsWindowVisible,
};

use crate::features::calendar::Day;
use crate::model::{Battery, Drive, Locks};
use crate::platform::gpu::Counter;
use crate::settings::Hours;

pub fn now() -> f64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f64()
}

pub fn time_text(hours: Hours, seconds: bool) -> String {
    let mut buffer = [0u16; 64];
    let form = match (hours, seconds) {
        (Hours::Windows, _) => PCWSTR::null(),
        (Hours::Twelve, false) => w!("h:mm tt"),
        (Hours::Twelve, true) => w!("h:mm:ss tt"),
        (Hours::TwentyFour, false) => w!("HH:mm"),
        (Hours::TwentyFour, true) => w!("HH:mm:ss"),
    };
    let flags = if form.is_null() && !seconds {
        TIME_NOSECONDS
    } else {
        TIME_FORMAT_FLAGS(0)
    };
    let len = unsafe { GetTimeFormatEx(PCWSTR::null(), flags, None, form, Some(&mut buffer)) };
    from_wide(&buffer, len)
}

pub fn today() -> Day {
    let time = unsafe { GetLocalTime() };
    Day {
        year: time.wYear.into(),
        month: time.wMonth.into(),
        day: time.wDay.into(),
    }
}

pub fn hour_and_minute() -> (i32, i32) {
    let time = unsafe { GetLocalTime() };
    (time.wHour.into(), time.wMinute.into())
}

pub fn month_title(year: i32, month: i32) -> String {
    let date = SYSTEMTIME {
        wYear: year as u16,
        wMonth: month as u16,
        wDay: 1,
        ..Default::default()
    };
    let mut buffer = [0u16; 128];
    let len = unsafe {
        GetDateFormatEx(
            PCWSTR::null(),
            ENUM_DATE_FORMATS_FLAGS(0),
            Some(&date),
            w!("MMMM yyyy"),
            Some(&mut buffer),
            PCWSTR::null(),
        )
    };
    from_wide(&buffer, len)
}

fn locale(what: u32) -> String {
    let mut buffer = [0u16; 64];
    let len = unsafe { GetLocaleInfoEx(PCWSTR::null(), what, Some(&mut buffer)) };
    from_wide(&buffer, len)
}

// 0 is monday
pub fn first_weekday() -> i32 {
    let day = locale(LOCALE_IFIRSTDAYOFWEEK).parse();
    day.unwrap_or(0)
}

pub fn weekday_name(day: i32) -> String {
    locale(LOCALE_SSHORTESTDAYNAME1 + day.rem_euclid(7) as u32)
}

// until the clock shows its next second
pub fn next_second() -> f64 {
    let time = unsafe { GetLocalTime() };
    f64::from(1000 - time.wMilliseconds.min(999)) / 1000.0
}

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

fn from_wide(buffer: &[u16], len: i32) -> String {
    String::from_utf16_lossy(&buffer[..(len.max(1) - 1) as usize])
}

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
        minutes: (s.BatteryLifeTime != u32::MAX).then_some(s.BatteryLifeTime / 60),
    })
}

// how much of it is in use, and all of it in bytes
pub fn memory() -> (f32, u64) {
    let mut s = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    if unsafe { GlobalMemoryStatusEx(&mut s) }.is_err() || s.ullTotalPhys == 0 {
        return (0.0, 0);
    }
    let free = s.ullAvailPhys as f64 / s.ullTotalPhys as f64;
    ((1.0 - free) as f32, s.ullTotalPhys)
}

// sticks and memory cards too, but nothing from the network
pub fn drives() -> Vec<Drive> {
    const REMOVABLE: u32 = 2;
    const FIXED: u32 = 3;
    let present = unsafe {
        // an empty card reader would ask for a disk otherwise
        let _ = SetThreadErrorMode(SEM_FAILCRITICALERRORS, None);
        GetLogicalDrives()
    };
    ('A'..='Z')
        .enumerate()
        .filter(|(i, _)| present & (1 << i) != 0)
        .filter_map(|(_, letter)| {
            let root = HSTRING::from(format!("{letter}:\\"));
            let (mut free, mut total) = (0, 0);
            unsafe {
                match GetDriveTypeW(&root) {
                    FIXED => {}
                    // a and b are floppies, and those would rattle
                    REMOVABLE if letter > 'B' => {}
                    _ => return None,
                }
                GetDiskFreeSpaceExW(&root, None, Some(&mut total), Some(&mut free)).ok()?;
            }
            Drive::new(format!("{letter}:"), free, total)
        })
        .collect()
}

pub fn seconds_since_sign_in() -> Option<f64> {
    let mut buffer = PWSTR::null();
    let mut len = 0;
    unsafe {
        WTSQuerySessionInformationW(
            WTS_CURRENT_SERVER_HANDLE,
            WTS_CURRENT_SESSION,
            WTSSessionInfo,
            &mut buffer,
            &mut len,
        )
        .ok()?;
        let fits = len as usize >= std::mem::size_of::<WTSINFOW>();
        let info = fits.then(|| buffer.0.cast::<WTSINFOW>().read_unaligned());
        WTSFreeMemory(buffer.0.cast());
        let info = info.filter(|info| info.LogonTime > 0)?;
        Some((info.CurrentTime - info.LogonTime) as f64 / 1e7)
    }
}

pub fn uptime_minutes() -> u64 {
    unsafe { GetTickCount64() / 60_000 }
}

pub fn locks() -> Locks {
    let on = |key: VIRTUAL_KEY| unsafe { GetKeyState(key.0.into()) } & 1 != 0;
    Locks {
        caps: on(VK_CAPITAL),
        num: on(VK_NUMLOCK),
    }
}

// how fast it really runs, the same way the task manager works it out
pub struct CpuSpeed {
    share: Option<Counter>,
    usual: Option<Counter>,
}

impl CpuSpeed {
    pub fn open() -> Self {
        let path = w!("\\Processor Information(_Total)\\% Processor Performance");
        Self {
            share: Counter::new(path),
            usual: Counter::new(w!("\\Processor Information(_Total)\\Processor Frequency")),
        }
    }

    pub fn hertz(&self) -> Option<f32> {
        let first = |counter: &Option<Counter>| Some(counter.as_ref()?.read().first()?.1);
        let hertz = first(&self.share)? / 100.0 * first(&self.usual)? * 1e6;
        (hertz > 1e8).then_some(hertz as f32)
    }
}

#[derive(Default)]
pub struct CpuMeter {
    idle: u64,
    total: u64,
}

impl CpuMeter {
    pub fn sample(&mut self) -> Option<f32> {
        let (mut idle, mut kernel, mut user) = Default::default();
        unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.ok()?;
        // kernel time already has idle in it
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
        // the desktop is full screen too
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

// bytes in and out since the start
pub fn traffic() -> Option<[u64; 2]> {
    const HARDWARE: u8 = 1;
    unsafe {
        let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        GetIfTable2(&mut table).ok().ok()?;
        let count = (*table).NumEntries as usize;
        let rows = std::slice::from_raw_parts((*table).Table.as_ptr(), count);
        let mut sum = [0; 2];
        for row in rows {
            // virtual adapters repeat what the real one sends
            let real = row.InterfaceAndOperStatusFlags._bitfield & HARDWARE != 0;
            if real && row.OperStatus == IfOperStatusUp {
                sum[0] += row.InOctets;
                sum[1] += row.OutOctets;
            }
        }
        FreeMibTable(table.cast());
        Some(sum)
    }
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
        assert!(!time_text(Hours::Windows, false).is_empty());
        assert!(!date_text().is_empty());
        let (used, all) = memory();
        assert!(used > 0.0 && used <= 1.0 && all > 1 << 28);
        assert!(CpuMeter::default().sample().is_some());
        let drives = drives();
        assert!(!drives.is_empty());
        for d in drives {
            assert!(d.free <= d.total && d.name.ends_with(':'), "{d:?}");
        }
    }

    #[test]
    fn processor_speed_is_believable() {
        let speed = CpuSpeed::open();
        std::thread::sleep(std::time::Duration::from_millis(120));
        let hertz = speed.hertz();
        println!("{hertz:?}");
        assert!(hertz.map_or(true, |h| (1e8..1e10).contains(&h)));
    }

    #[test]
    fn time_follows_the_settings() {
        let colons = |text: String| text.matches(':').count();
        assert_eq!(time_text(Hours::TwentyFour, false).len(), 5);
        assert_eq!(time_text(Hours::TwentyFour, true).len(), 8);
        assert_eq!(colons(time_text(Hours::Twelve, true)), 2);
        assert_eq!(colons(time_text(Hours::Twelve, false)), 1);
        assert!((0.0..=1.0).contains(&next_second()));
    }

    #[test]
    fn calendar_words_come_from_windows() {
        assert!(month_title(2026, 12).contains("2026"));
        assert!((0..7).contains(&first_weekday()));
        assert!((0..7).all(|day| !weekday_name(day).is_empty()));
        assert!(today().year > 2025);
    }
}

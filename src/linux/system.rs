use std::ffi::CString;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use crate::features::calendar::{self, Day};
use crate::model::{Battery, Drive, Locks};
use crate::settings::Hours;

const DAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const POWER: &str = "/sys/class/power_supply";
const LIGHTS: &str = "/sys/class/leds";

pub fn now() -> f64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f64()
}

fn since_1970() -> f64 {
    let passed = SystemTime::now().duration_since(UNIX_EPOCH);
    passed.map_or(0.0, |d| d.as_secs_f64())
}

fn local_time() -> libc::tm {
    let seconds = since_1970() as _;
    unsafe {
        let mut time = std::mem::zeroed();
        libc::localtime_r(&seconds, &mut time);
        time
    }
}

pub fn time_text(hours: Hours, seconds: bool) -> String {
    let time = local_time();
    time_of((time.tm_hour, time.tm_min, time.tm_sec), hours, seconds)
}

fn time_of((hour, minute, second): (i32, i32, i32), hours: Hours, seconds: bool) -> String {
    let more = if seconds {
        format!(":{second:02}")
    } else {
        String::new()
    };
    if hours == Hours::TwentyFour {
        return format!("{hour:02}:{minute:02}{more}");
    }
    let half = if hour < 12 { "AM" } else { "PM" };
    let hour = (hour + 11) % 12 + 1;
    format!("{hour}:{minute:02}{more} {half}")
}

pub fn today() -> Day {
    let time = local_time();
    Day {
        year: time.tm_year + 1900,
        month: time.tm_mon + 1,
        day: time.tm_mday,
    }
}

pub fn hour_and_minute() -> (i32, i32) {
    let time = local_time();
    (time.tm_hour, time.tm_min)
}

pub fn month_title(year: i32, month: i32) -> String {
    format!("{} {year}", MONTHS[(month - 1) as usize])
}

// 0 is monday
pub fn first_weekday() -> i32 {
    let set = |name| std::env::var(name).ok().filter(|v| !v.is_empty());
    let place = ["LC_ALL", "LC_TIME", "LANG"].into_iter().find_map(set);
    first_day_in(&place.unwrap_or_default())
}

fn first_day_in(locale: &str) -> i32 {
    const SUNDAY: [&str; 18] = [
        "US", "CA", "MX", "BR", "CO", "PE", "VE", "JP", "KR", "TW", "HK", "IN", "BD", "PK", "PH",
        "TH", "IL", "ZA",
    ];
    const SATURDAY: [&str; 9] = ["AE", "AF", "BH", "DZ", "EG", "IQ", "JO", "KW", "QA"];
    let country = locale.split(['.', '@']).next().unwrap_or("");
    let country = country.split_once('_').map_or("", |(_, country)| country);
    match country {
        c if SUNDAY.contains(&c) => 6,
        c if SATURDAY.contains(&c) => 5,
        _ => 0,
    }
}

pub fn weekday_name(day: i32) -> String {
    DAYS[day.rem_euclid(7) as usize][..2].to_owned()
}

// until the clock shows its next second
pub fn next_second() -> f64 {
    1.0 - since_1970().fract()
}

pub fn date_text() -> String {
    let Day { year, month, day } = today();
    let name = DAYS[calendar::weekday(year, month, day).rem_euclid(7) as usize];
    format!("{name}, {day} {}", MONTHS[(month - 1) as usize])
}

pub fn read(path: impl AsRef<Path>) -> Option<String> {
    Some(fs::read_to_string(path).ok()?.trim().to_owned())
}

pub fn number(path: impl AsRef<Path>) -> Option<f64> {
    read(path)?.parse().ok()
}

pub fn folders(path: &str) -> Vec<PathBuf> {
    let found = fs::read_dir(path).into_iter().flatten().flatten();
    let mut found: Vec<_> = found.map(|entry| entry.path()).collect();
    found.sort();
    found
}

pub fn battery() -> Option<Battery> {
    let of = |folder: &PathBuf, name: &str| number(folder.join(name));
    let all = folders(POWER);
    let kind = |folder: &PathBuf| read(folder.join("type")).unwrap_or_default();
    // a mouse has a battery as well
    let ours = |f: &&PathBuf| {
        kind(f) == "Battery" && read(f.join("scope")).map_or(true, |scope| scope != "Device")
    };
    let folder = all.iter().find(ours)?;
    let status = read(folder.join("status")).unwrap_or_default();
    let charger = all
        .iter()
        .any(|f| kind(f) == "Mains" && of(f, "online") == Some(1.0));
    let left = of(folder, "energy_now").or(of(folder, "charge_now"));
    let use_now = of(folder, "power_now").or(of(folder, "current_now"));
    let plugged_in = charger || matches!(status.as_str(), "Charging" | "Full");
    let minutes = match (left, use_now) {
        (Some(left), Some(rate)) if !plugged_in && rate > 0.0 => {
            Some((left / rate.abs() * 60.0) as u32)
        }
        _ => None,
    };
    Some(Battery {
        percent: of(folder, "capacity")?.clamp(0.0, 100.0) as u8,
        plugged_in,
        minutes,
    })
}

// how much of it is in use, and all of it in bytes
pub fn memory() -> (f32, u64) {
    let text = read("/proc/meminfo").unwrap_or_default();
    memory_in(&text).unwrap_or_default()
}

fn memory_in(text: &str) -> Option<(f32, u64)> {
    let line = |name: &str| -> Option<f64> {
        let line = text.lines().find_map(|l| l.strip_prefix(name))?;
        line.split_whitespace().next()?.parse().ok()
    };
    let all = line("MemTotal:").filter(|all| *all > 0.0)?;
    let used = 1.0 - line("MemAvailable:")? / all;
    Some((used as f32, all as u64 * 1024))
}

// the system disk, then the home folder if it has its own, then the rest
pub fn drives() -> Vec<Drive> {
    let text = fs::read_to_string("/proc/mounts").unwrap_or_default();
    let home = std::env::var("HOME").unwrap_or_default();
    disks_in(&text, &home)
        .into_iter()
        .filter_map(|(name, place)| {
            let (free, total) = space(&place)?;
            Drive::new(name, free, total)
        })
        .collect()
}

// name and folder of every real disk
fn disks_in(mounts: &str, home: &str) -> Vec<(String, String)> {
    const PICTURES: [&str; 3] = ["squashfs", "iso9660", "erofs"];
    let mut found: Vec<(String, String)> = mounts
        .lines()
        .filter_map(|line| {
            let mut words = line.split(' ');
            let (disk, place, kind) = (words.next()?, words.next()?, words.next()?);
            // a pool can have many parts, all with the same room
            let disk = if kind == "zfs" {
                disk.split('/').next()?
            } else {
                disk
            };
            let real = disk.starts_with("/dev/") && !disk.starts_with("/dev/loop");
            let real = (real && !PICTURES.contains(&kind)) || kind == "zfs" || place == "/";
            let place = plain(place);
            let ours = place.starts_with("/boot") || place.starts_with("/efi");
            (real && !ours).then(|| (disk.to_owned(), place))
        })
        .collect();
    let holds_home = |place: &str| {
        let inside = home.strip_prefix(place);
        place != "/" && inside.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    };
    found.sort_by_key(|(_, place)| (place != "/", !holds_home(place), place.clone()));
    let mut seen = Vec::new();
    found.retain(|(disk, _)| {
        let new = !seen.contains(disk);
        seen.push(disk.clone());
        new
    });
    let name = |place: &str| match place {
        "/" => "Disk".to_owned(),
        home if holds_home(home) => "Home".to_owned(),
        other => other.rsplit('/').next().unwrap_or(other).to_owned(),
    };
    let named = found.into_iter().map(|(_, place)| (name(&place), place));
    named.collect()
}

// spaces are written as \040 there
fn plain(place: &str) -> String {
    let mut bytes = Vec::new();
    let mut rest = place.as_bytes();
    while let Some((&first, more)) = rest.split_first() {
        let code = more.get(..3).and_then(|c| std::str::from_utf8(c).ok());
        let code = code.and_then(|c| u8::from_str_radix(c, 8).ok());
        match code.filter(|_| first == b'\\') {
            Some(byte) => {
                bytes.push(byte);
                rest = &more[3..];
            }
            None => {
                bytes.push(first);
                rest = more;
            }
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

// free and all of it, in bytes
fn space(path: &str) -> Option<(u64, u64)> {
    let path = CString::new(path).ok()?;
    let disk = unsafe {
        let mut disk: libc::statvfs = std::mem::zeroed();
        if libc::statvfs(path.as_ptr(), &mut disk) != 0 {
            return None;
        }
        disk
    };
    let block = disk.f_frsize as u64;
    Some((disk.f_bavail as u64 * block, disk.f_blocks as u64 * block))
}

// the folder of the session is made when someone signs in
pub fn seconds_since_sign_in() -> Option<f64> {
    let folder = std::env::var_os("XDG_RUNTIME_DIR")?;
    let made = fs::metadata(folder).ok()?.created().ok()?;
    let passed = SystemTime::now().duration_since(made).ok()?;
    Some(passed.as_secs_f64())
}

pub fn uptime_minutes() -> u64 {
    let text = read("/proc/uptime").unwrap_or_default();
    let seconds = text.split(' ').next().and_then(|s| s.parse::<f64>().ok());
    (seconds.unwrap_or(0.0) / 60.0) as u64
}

// the lights on the keyboard, which also work on wayland
pub fn locks() -> Locks {
    static FOUND: OnceLock<[Vec<PathBuf>; 2]> = OnceLock::new();
    let [caps, num] = FOUND.get_or_init(|| {
        ["::capslock", "::numlock"].map(|end| {
            let all = folders(LIGHTS).into_iter();
            all.filter(|f| f.to_string_lossy().ends_with(end))
                .map(|f| f.join("brightness"))
                .collect()
        })
    });
    let on = |lights: &[PathBuf]| lights.iter().any(|l| number(l).is_some_and(|v| v > 0.0));
    Locks {
        caps: on(caps),
        num: on(num),
    }
}

// bytes in and out since the start, only counting real adapters
pub fn traffic() -> Option<[u64; 2]> {
    let mut sum = [0; 2];
    for folder in folders("/sys/class/net") {
        if folder.join("device").exists() {
            for (sum, name) in sum.iter_mut().zip(["rx_bytes", "tx_bytes"]) {
                let bytes = read(folder.join("statistics").join(name));
                *sum += bytes.and_then(|b| b.parse::<u64>().ok()).unwrap_or(0);
            }
        }
    }
    Some(sum)
}

// how fast the quickest core runs
pub struct CpuSpeed;

impl CpuSpeed {
    pub fn open() -> Self {
        Self
    }

    pub fn hertz(&self) -> Option<f32> {
        let cores = folders("/sys/devices/system/cpu").into_iter();
        let thousands = cores.filter_map(|core| number(core.join("cpufreq/scaling_cur_freq")));
        let fastest = thousands.max_by(f64::total_cmp).map(|khz| khz * 1e3);
        // virtual machines only have it here
        let fastest = fastest.or_else(|| {
            let text = read("/proc/cpuinfo")?;
            let lines = text.lines().filter(|line| line.starts_with("cpu MHz"));
            let mhz = lines.filter_map(|line| line.rsplit(' ').next()?.parse::<f64>().ok());
            mhz.max_by(f64::total_cmp).map(|mhz| mhz * 1e6)
        });
        fastest.map(|hertz| hertz as f32)
    }
}

#[derive(Default)]
pub struct CpuMeter {
    idle: u64,
    total: u64,
}

impl CpuMeter {
    pub fn sample(&mut self) -> Option<f32> {
        let text = read("/proc/stat")?;
        let line = text.lines().next()?.strip_prefix("cpu")?;
        let ticks: Vec<u64> = line
            .split_whitespace()
            .take(8)
            .filter_map(|n| n.parse().ok())
            .collect();
        let idle = ticks.get(3)? + ticks.get(4)?;
        Some(self.update(idle, ticks.iter().sum()))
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
    fn twelve_hours_start_with_twelve() {
        let twelve = |h, m| time_of((h, m, 7), Hours::Twelve, false);
        assert_eq!(twelve(0, 5), "12:05 AM");
        assert_eq!(twelve(12, 0), "12:00 PM");
        assert_eq!(twelve(23, 59), "11:59 PM");
        assert_eq!(time_of((9, 5, 7), Hours::TwentyFour, true), "09:05:07");
    }

    #[test]
    fn weeks_start_where_people_expect_it() {
        assert_eq!(first_day_in("en_US.UTF-8"), 6);
        assert_eq!(first_day_in("ar_EG"), 5);
        assert_eq!(first_day_in("de_DE.UTF-8@euro"), 0);
        assert_eq!(first_day_in("C.UTF-8"), 0);
    }

    #[test]
    fn memory_counts_what_is_still_available() {
        let text = "MemTotal:  1000 kB\nMemFree:  100 kB\nMemAvailable:  250 kB";
        assert_eq!(memory_in(text), Some((0.75, 1_024_000)));
        assert_eq!(memory_in("nothing"), None);
    }

    #[test]
    fn every_real_disk_is_found_once() {
        let mounts = "\
proc /proc proc rw 0 0
/dev/nvme0n1p2 / ext4 rw 0 0
/dev/nvme0n1p1 /boot/efi vfat rw 0 0
/dev/loop3 /snap/core22/1 squashfs ro 0 0
/dev/sdc1 /media/sam/My\\040Passport ntfs3 rw 0 0
/dev/sdb1 /home btrfs rw,subvol=/@home 0 0
/dev/sdb1 /var/cache btrfs rw,subvol=/@cache 0 0
tank/games /mnt/games zfs rw 0 0
tank/films /mnt/films zfs rw 0 0
server:/files /mnt/nas nfs4 rw 0 0
tmpfs /run tmpfs rw 0 0";
        let found = disks_in(mounts, "/home/sam");
        let names: Vec<_> = found.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, ["Disk", "Home", "My Passport", "films"]);
        assert_eq!(found[2].1, "/media/sam/My Passport");
        assert_eq!(disks_in("overlay / overlay rw 0 0", "/root").len(), 1);
    }

    #[test]
    fn this_computer_returns_sane_values() {
        let (used, all) = memory();
        assert!(used > 0.0 && used <= 1.0 && all > 1 << 28);
        assert!(CpuSpeed::open().hertz().map_or(true, |h| h > 1e8));
        assert!(CpuMeter::default().sample().is_some());
        let drives = drives();
        assert!(drives[0].name == "Disk" && drives[0].free > 0, "{drives:?}");
        assert!(today().year > 2025 && !date_text().is_empty());
        assert!((0.0..=1.0).contains(&next_second()));
        assert!(traffic().is_some());
        locks();
        battery();
    }
}

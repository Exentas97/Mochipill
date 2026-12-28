use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::OnceLock;

use crate::platform::system::{folders, number, read};

const CARDS: &str = "/sys/class/drm";
const HEAT: &str = "/sys/class/hwmon";

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Card {
    pub degrees: Option<f32>,
}

// amd says how busy it is in a file, nvidia has a tool for it
pub struct Gpu;

impl Gpu {
    pub fn open() -> Self {
        Self
    }

    pub fn load(&self) -> Option<f32> {
        let busy = folders(CARDS)
            .into_iter()
            .find_map(|card| number(card.join("device/gpu_busy_percent")));
        let busy = busy.map(|percent| percent as f32).or_else(|| nvidia(0));
        busy.map(|percent| (percent / 100.0).clamp(0.0, 1.0))
    }

    // in bytes
    pub fn memory(&self) -> Option<u64> {
        let mut cards = folders(CARDS).into_iter();
        let used = cards.find_map(|card| number(card.join("device/mem_info_vram_used")));
        used.map(|bytes| bytes as u64)
    }
}

pub fn card() -> Card {
    let sensor = sensor(&["amdgpu", "nouveau", "radeon", "i915", "xe"]);
    let of = |name: &str| number(sensor.as_ref()?.join(name));
    Card {
        degrees: of("temp1_input")
            .map(|t| (t / 1000.0) as f32)
            .or_else(|| nvidia(1)),
    }
}

// the board itself, the processor has its own sensors
pub struct Zones;

impl Zones {
    pub fn open() -> Self {
        Self
    }

    pub fn degrees(&self) -> Option<f32> {
        let folder = sensor(&["acpitz"])?;
        Some((number(folder.join("temp1_input"))? / 1000.0) as f32)
    }
}

fn sensor(names: &[&str]) -> Option<PathBuf> {
    let all = folders(HEAT);
    names.iter().find_map(|name| {
        let named = |f: &&PathBuf| read(f.join("name")).as_deref() == Some(name);
        all.iter().find(named).cloned()
    })
}

// how busy, then how warm
fn nvidia(which: usize) -> Option<f32> {
    static HAS_ONE: OnceLock<bool> = OnceLock::new();
    if !HAS_ONE.get_or_init(|| std::path::Path::new("/proc/driver/nvidia/version").exists()) {
        return None;
    }
    let what = ["utilization.gpu", "temperature.gpu"][which];
    let output = Command::new("nvidia-smi")
        .arg(format!("--query-gpu={what}"))
        .arg("--format=csv,noheader,nounits")
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    text.lines().next()?.trim().parse().ok()
}

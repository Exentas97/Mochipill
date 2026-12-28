// how warm the whole processor is
use super::driver::{processor_name, Calls, Turn, PCI};

pub enum Processor<M> {
    Intel(M),
    // some of the first ryzens report more than it is
    Amd(M, f32),
}

impl<M: Calls> Processor<M> {
    // a module does not load on a processor it is not for
    pub fn find(load: impl Fn(&str) -> Option<M>) -> Option<Self> {
        if let Some(module) = load("IntelMSR.bin") {
            return Some(Self::Intel(module));
        }
        let module = load("AMDFamily17.bin")?;
        Some(Self::Amd(module, too_much(&processor_name())))
    }

    pub fn degrees(&self) -> Option<f32> {
        match self {
            Self::Intel(module) => intel(|register| module.get("ioctl_read_msr", &[register])),
            Self::Amd(module, too_much) => {
                let turn = Turn::wait(PCI)?;
                let value = module.get("ioctl_read_smn", &[0x59800])?;
                drop(turn);
                Some(amd(value)? - too_much)
            }
        }
    }
}

// it only says how far it is from too hot
fn intel(read: impl Fn(u64) -> Option<u64>) -> Option<f32> {
    const LIMIT: u64 = 0x1a2;
    const PACKAGE: u64 = 0x1b1;
    const CORE: u64 = 0x19c;
    let limit = read(LIMIT).map_or(0, |v| (v >> 16) & 0xff);
    let limit = if (70..=120).contains(&limit) {
        limit
    } else {
        100
    };
    let below = |v: u64| (v >> 16) & 0x7f;
    // a virtual computer answers with nothing but zeros
    let package = read(PACKAGE).filter(|v| below(*v) > 0 || v & 1 != 0);
    let core = || read(CORE).filter(|v| v >> 31 & 1 != 0);
    let value = package.or_else(core)?;
    Some(limit as f32 - below(value) as f32)
}

fn amd(value: u64) -> Option<f32> {
    let value = value as u32;
    if value == 0 || value == u32::MAX {
        return None;
    }
    let degrees = (value >> 21) as f32 * 0.125;
    let shifted = value & 1 << 19 != 0 || value >> 16 & 3 == 3;
    Some(if shifted { degrees - 49.0 } else { degrees })
}

fn too_much(name: &str) -> f32 {
    const ALL: [(&str, f32); 6] = [
        ("Ryzen 5 1600X", 20.0),
        ("Ryzen 7 1700X", 20.0),
        ("Ryzen 7 1800X", 20.0),
        ("Ryzen 7 2700X", 10.0),
        ("Threadripper 19", 27.0),
        ("Threadripper 29", 27.0),
    ];
    let known = ALL.iter().find(|(part, _)| name.contains(part));
    known.map_or(0.0, |(_, degrees)| *degrees)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intel_counts_down_from_the_limit() {
        let read = |limit: u64, package: Option<u64>, core: Option<u64>| {
            intel(move |register| match register {
                0x1a2 => Some(limit << 16),
                0x1b1 => package,
                _ => core,
            })
        };
        assert_eq!(read(100, Some(49 << 16), None), Some(51.0));
        assert_eq!(read(90, Some(40 << 16), None), Some(50.0));
        assert_eq!(read(0, Some(49 << 16), None), Some(51.0));
        assert_eq!(read(100, Some(1), None), Some(100.0), "really that hot");
        assert_eq!(read(100, Some(0), Some(0)), None, "a virtual computer");
        assert_eq!(read(100, None, Some(1 << 31 | 60 << 16)), Some(40.0));
        assert_eq!(intel(|_| None), None);
    }

    #[test]
    fn amd_has_two_ranges() {
        let degrees = |d: u64| (d * 8) << 21;
        assert_eq!(amd(degrees(63)), Some(63.0));
        assert_eq!(amd(degrees(100) | 1 << 19), Some(51.0));
        assert_eq!(amd(degrees(100) | 3 << 16), Some(51.0));
        assert_eq!(amd(degrees(100) | 1 << 16), Some(100.0));
        assert_eq!((amd(0), amd(0xffff_ffff)), (None, None));
    }

    #[test]
    fn the_first_ryzens_exaggerate() {
        assert_eq!(too_much("AMD Ryzen 7 2700X Eight-Core Processor"), 10.0);
        assert_eq!(too_much("AMD Ryzen Threadripper 1950X 16-Core"), 27.0);
        assert_eq!(too_much("AMD Ryzen 7 2700 Eight-Core Processor"), 0.0);
        assert_eq!(too_much("AMD Ryzen 7 9800X3D 8-Core Processor"), 0.0);
    }
}

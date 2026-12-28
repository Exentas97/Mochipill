use std::collections::HashMap;
use std::sync::Mutex;

use windows::core::{w, PCWSTR};
use windows::Wdk::Graphics::Direct3D::{
    D3DKMTCloseAdapter, D3DKMTEnumAdapters2, D3DKMTQueryAdapterInfo, D3DKMT_ADAPTERINFO,
    D3DKMT_ADAPTER_PERFDATA, D3DKMT_CLOSEADAPTER, D3DKMT_ENUMADAPTERS2, D3DKMT_QUERYADAPTERINFO,
    KMTQAITYPE_ADAPTERPERFDATA,
};
use windows::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW,
    PdhOpenQueryW, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE,
};

// one of the windows performance counters, with all of its instances
pub struct Counter {
    query: isize,
    counter: isize,
}

impl Counter {
    pub fn new(path: PCWSTR) -> Option<Self> {
        let mut new = Self {
            query: 0,
            counter: 0,
        };
        unsafe {
            if PdhOpenQueryW(None, 0, &mut new.query) != 0 {
                return None;
            }
            // from here on drop closes it
            if PdhAddEnglishCounterW(new.query, path, 0, &mut new.counter) != 0 {
                return None;
            }
            PdhCollectQueryData(new.query);
        }
        Some(new)
    }

    pub fn read(&self) -> Vec<(String, f64)> {
        let (mut size, mut count) = (0, 0);
        unsafe {
            if PdhCollectQueryData(self.query) != 0 {
                return Vec::new();
            }
            let read = |size: &mut u32, count: &mut u32, to| {
                PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, size, count, to)
            };
            read(&mut size, &mut count, None);
            let item = std::mem::size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
            // the names sit behind the items
            let mut items =
                vec![PDH_FMT_COUNTERVALUE_ITEM_W::default(); (size as usize).div_ceil(item).max(1)];
            if read(&mut size, &mut count, Some(items.as_mut_ptr())) != 0 {
                return Vec::new();
            }
            items[..count as usize]
                .iter()
                .filter(|i| i.FmtValue.CStatus == 0)
                .filter_map(|i| {
                    let name = i.szName.to_string().ok()?;
                    Some((name, i.FmtValue.Anonymous.doubleValue))
                })
                .collect()
        }
    }
}

impl Drop for Counter {
    fn drop(&mut self) {
        unsafe { PdhCloseQuery(self.query) };
    }
}

pub struct Gpu {
    engines: Option<Counter>,
    // its own, then what it borrows
    memory: [Option<Counter>; 2],
}

impl Gpu {
    pub fn open() -> Self {
        Self {
            engines: Counter::new(w!("\\GPU Engine(*)\\Utilization Percentage")),
            memory: [
                Counter::new(w!("\\GPU Adapter Memory(*)\\Dedicated Usage")),
                Counter::new(w!("\\GPU Adapter Memory(*)\\Shared Usage")),
            ],
        }
    }

    pub fn load(&self) -> Option<f32> {
        let engines = self.engines.as_ref()?.read();
        (!engines.is_empty()).then(|| busiest(&engines))
    }

    // in bytes, of the card that uses the most
    pub fn memory(&self) -> Option<u64> {
        let mut cards: HashMap<String, f64> = HashMap::new();
        for counter in self.memory.iter().flatten() {
            for (name, bytes) in counter.read() {
                *cards.entry(name).or_default() += bytes;
            }
        }
        let most = cards.into_values().fold(0.0, f64::max);
        (most > 0.0).then_some(most as u64)
    }
}

// each program has its own row, "pid_12_luid_0x0_0x1_phys_0_eng_3_engtype_3D"
fn busiest(rows: &[(String, f64)]) -> f32 {
    let mut engines: HashMap<&str, f64> = HashMap::new();
    for (name, percent) in rows {
        let engine = name.find("luid").map_or(name.as_str(), |i| &name[i..]);
        *engines.entry(engine).or_default() += percent;
    }
    let most = engines.into_values().fold(0.0, f64::max);
    (most / 100.0).min(1.0) as f32
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Card {
    // celsius, of the hottest one
    pub degrees: Option<f32>,
}

pub fn card() -> Card {
    let mut found = [D3DKMT_ADAPTERINFO::default(); 16];
    let mut list = D3DKMT_ENUMADAPTERS2 {
        NumAdapters: found.len() as u32,
        pAdapters: found.as_mut_ptr(),
    };
    let mut card = Card::default();
    unsafe {
        if D3DKMTEnumAdapters2(&mut list).is_err() {
            return card;
        }
        for adapter in &found[..list.NumAdapters as usize] {
            let mut data = D3DKMT_ADAPTER_PERFDATA::default();
            let mut ask = D3DKMT_QUERYADAPTERINFO {
                hAdapter: adapter.hAdapter,
                Type: KMTQAITYPE_ADAPTERPERFDATA,
                pPrivateDriverData: std::ptr::addr_of_mut!(data).cast(),
                PrivateDriverDataSize: std::mem::size_of_val(&data) as u32,
            };
            let known = D3DKMTQueryAdapterInfo(&mut ask).is_ok();
            let _ = D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER {
                hAdapter: adapter.hAdapter,
            });
            // in tenths, and 0 when the driver does not say
            if known && data.Temperature > 0 {
                let degrees = data.Temperature as f32 / 10.0;
                card.degrees = Some(card.degrees.unwrap_or(0.0).max(degrees));
            }
        }
    }
    card
}

// the hottest place the board itself reports, usually around the processor
pub struct Zones(Option<Counter>);

impl Zones {
    pub fn open() -> Self {
        let path = w!("\\Thermal Zone Information(*)\\High Precision Temperature");
        Self(Counter::new(path))
    }

    pub fn degrees(&self) -> Option<f32> {
        let zones = self.0.as_ref()?.read();
        let tenths = zones.into_iter().map(|(_, value)| value as f32);
        let degrees = tenths.map(|kelvin| kelvin / 10.0 - 273.15);
        let degrees = degrees
            .filter(|d| (5.0..125.0).contains(d))
            .max_by(f32::total_cmp)?;
        static PROOF: Mutex<Proof> = Mutex::new(Proof::NONE);
        PROOF.lock().unwrap().accepts(degrees).then_some(degrees)
    }
}

// many desktops say 27.9 degrees all day long, so only believe one that has moved
struct Proof {
    first: Option<f32>,
    moved: bool,
}

impl Proof {
    const NONE: Self = Self {
        first: None,
        moved: false,
    };

    fn accepts(&mut self, degrees: f32) -> bool {
        let first = *self.first.get_or_insert(degrees);
        self.moved |= (degrees - first).abs() > 0.15;
        self.moved
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_is_the_busiest_engine_of_all_programs() {
        let rows = [
            ("pid_1_luid_0x0_0x1_phys_0_eng_0_engtype_3D", 30.0),
            ("pid_2_luid_0x0_0x1_phys_0_eng_0_engtype_3D", 25.0),
            ("pid_2_luid_0x0_0x1_phys_0_eng_4_engtype_Copy", 40.0),
        ];
        let rows = rows.map(|(name, percent)| (name.to_owned(), percent));
        assert!((busiest(&rows) - 0.55).abs() < 0.001);
        assert_eq!(busiest(&[]), 0.0);
    }

    #[test]
    fn a_board_that_never_moves_is_not_believed() {
        let mut proof = Proof::NONE;
        assert!((0..500).all(|_| !proof.accepts(27.85)));
        assert!(proof.accepts(28.85));
        assert!(proof.accepts(27.85), "once it moved it is real");
    }

    #[test]
    fn asking_a_computer_without_a_gpu_is_fine() {
        let gpu = Gpu::open();
        std::thread::sleep(std::time::Duration::from_millis(120));
        let (load, degrees) = (gpu.load(), card().degrees);
        let zone = Zones::open().degrees();
        println!("zone {zone:?}, card {:?}", card());
        println!(
            "load {load:?}, {degrees:?} degrees, {:?} bytes",
            gpu.memory()
        );
        assert!(load.map_or(true, |l| (0.0..=1.0).contains(&l)));
        assert!(degrees.map_or(true, |d| (1.0..150.0).contains(&d)));
    }
}

use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;

use crate::gpu::{self, Card, Gpu, Zones};
use crate::model::Drive;
use crate::system::{self, now};

const EVERY: Duration = Duration::from_secs(1);
const HARDWARE: u8 = 1;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Readings {
    pub drives: [Option<Drive>; 2],
    // bytes per second, down and up
    pub network: [f32; 2],
    pub gpu: Option<f32>,
    pub card: Card,
    pub zone_degrees: Option<f32>,
}

// reads the slow things on its own thread, and only while someone is looking
pub struct Sensors {
    state: Arc<Mutex<Readings>>,
    looking: Sender<bool>,
    on: bool,
}

impl Sensors {
    pub fn start(wake: impl Fn() + Send + 'static) -> Self {
        let state = Arc::new(Mutex::new(Readings::default()));
        let (looking, changes) = channel();
        let shared = state.clone();
        std::thread::spawn(move || {
            let mut network = Network::default();
            let mut graphics = None;
            let mut zones = None;
            while let Ok(mut on) = changes.recv() {
                while on {
                    let new = Readings {
                        drives: system::drives(),
                        network: network.speed(),
                        gpu: graphics.get_or_insert_with(Gpu::open).load(),
                        card: gpu::card(),
                        zone_degrees: zones.get_or_insert_with(Zones::open).degrees(),
                    };
                    *shared.lock().unwrap() = new;
                    wake();
                    match changes.recv_timeout(EVERY) {
                        Ok(changed) => on = changed,
                        Err(RecvTimeoutError::Timeout) => {}
                        Err(RecvTimeoutError::Disconnected) => return,
                    }
                }
                graphics = None;
                zones = None;
            }
        });
        Self {
            state,
            looking,
            on: false,
        }
    }

    pub fn look(&mut self, on: bool) {
        if on != self.on {
            self.on = on;
            let _ = self.looking.send(on);
        }
    }

    pub fn readings(&self) -> Readings {
        *self.state.lock().unwrap()
    }
}

#[derive(Default)]
struct Network {
    bytes: [u64; 2],
    at: f64,
}

impl Network {
    fn speed(&mut self) -> [f32; 2] {
        match traffic() {
            Some(bytes) => self.update(bytes, now()),
            None => [0.0; 2],
        }
    }

    fn update(&mut self, bytes: [u64; 2], now: f64) -> [f32; 2] {
        let passed = now - self.at;
        let old = std::mem::replace(&mut self.bytes, bytes);
        self.at = now;
        // the first reading, or the first after a long break
        if passed > 5.0 || passed <= 0.0 {
            return [0.0; 2];
        }
        std::array::from_fn(|i| (bytes[i].saturating_sub(old[i]) as f64 / passed) as f32)
    }
}

fn traffic() -> Option<[u64; 2]> {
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
    fn speed_is_bytes_over_time() {
        let mut n = Network::default();
        assert_eq!(n.update([1000, 50], 100.0), [0.0; 2], "nothing to compare");
        assert_eq!(n.update([5000, 50], 102.0), [2000.0, 0.0]);
        assert_eq!(n.update([10, 10], 103.0), [0.0; 2], "the counter restarted");
        assert_eq!(n.update([9010, 10], 200.0), [0.0; 2], "after a break");
    }

    #[test]
    fn reads_this_computer() {
        assert!(traffic().is_some());
    }
}

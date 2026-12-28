use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::features::heat::{self, Heat};
use crate::model::Drive;
use crate::platform::gpu::{self, Card, Gpu, Zones};
use crate::platform::heat::sources;
use crate::platform::system::{self, now, CpuSpeed};

const EVERY: Duration = Duration::from_secs(1);
const DRIVES_EVERY: Duration = Duration::from_secs(3);
const HEAT_EVERY: Duration = Duration::from_secs(2);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Readings {
    pub drives: Vec<Drive>,
    // bytes per second, down and up
    pub network: [f32; 2],
    // hertz
    pub speed: Option<f32>,
    pub gpu: Option<f32>,
    // in bytes
    pub gpu_memory: Option<u64>,
    pub card: Card,
    pub zone_degrees: Option<f32>,
    pub heat: Heat,
}

type State = Mutex<Readings>;

// reads the slow things on other threads, and only while someone is looking
pub struct Sensors {
    state: Arc<State>,
    readers: [Sender<bool>; 3],
    on: bool,
}

impl Sensors {
    pub fn start(wake: impl Fn() + Send + Clone + 'static) -> Self {
        let state = Arc::<State>::default();
        let quick = reader(EVERY, &state, wake.clone(), || {
            let (mut network, speed) = (Network::default(), CpuSpeed::open());
            let (graphics, zones) = (Gpu::open(), Zones::open());
            move |state: &State| {
                let (moved, hertz, load) = (network.speed(), speed.hertz(), graphics.load());
                let (card, memory, zone) = (gpu::card(), graphics.memory(), zones.degrees());
                let mut all = state.lock().unwrap();
                (all.network, all.speed, all.gpu) = (moved, hertz, load);
                (all.card, all.gpu_memory, all.zone_degrees) = (card, memory, zone);
            }
        });
        // a sleeping disk can take seconds to answer, so it gets its own
        let drives = reader(DRIVES_EVERY, &state, wake.clone(), || {
            |state: &State| {
                let drives = system::drives();
                state.lock().unwrap().drives = drives;
            }
        });
        // and so do other programs
        let heat = reader(HEAT_EVERY, &state, wake, || {
            |state: &State| {
                let heat = heat::find(sources());
                state.lock().unwrap().heat = heat;
            }
        });
        Self {
            state,
            readers: [quick, drives, heat],
            on: false,
        }
    }

    pub fn look(&mut self, on: bool) {
        if on != self.on {
            self.on = on;
            for reader in &self.readers {
                let _ = reader.send(on);
            }
        }
    }

    pub fn readings(&self) -> Readings {
        self.state.lock().unwrap().clone()
    }
}

// what `open` gives back is dropped again when nobody looks
fn reader<R: FnMut(&State)>(
    every: Duration,
    state: &Arc<State>,
    wake: impl Fn() + Send + 'static,
    open: impl Fn() -> R + Send + 'static,
) -> Sender<bool> {
    let (looking, changes) = channel();
    let state = state.clone();
    std::thread::spawn(move || {
        while let Ok(mut on) = changes.recv() {
            let mut read = None;
            while on {
                read.get_or_insert_with(&open)(&state);
                wake();
                match changes.recv_timeout(every) {
                    Ok(changed) => on = changed,
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
        }
    });
    looking
}

#[derive(Default)]
struct Network {
    bytes: [u64; 2],
    at: f64,
}

impl Network {
    fn speed(&mut self) -> [f32; 2] {
        match system::traffic() {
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
    fn reads_only_while_someone_looks() {
        let (tell, told) = channel();
        let mut sensors = Sensors::start(move || tell.send(()).unwrap_or_default());
        let wait = |time| told.recv_timeout(Duration::from_secs(time)).is_ok();
        assert!(!wait(0) && sensors.readings() == Readings::default());
        sensors.look(true);
        while sensors.readings().drives.is_empty() {
            assert!(wait(20));
        }
        assert!(system::traffic().is_some());
    }
}

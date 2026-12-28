// the part that may ask the driver for temperatures. it runs as a service of its own,
// because the pill has no rights to do that. it sleeps until the pill wants a number
mod board;
mod driver;
mod processor;
mod service;
pub mod share;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub use service::run;

use crate::features::heat::{self, Heat, On, Probe};
use board::Board;
use driver::Module;
use processor::Processor;

const FIRST_WAIT: Duration = Duration::from_secs(5);
const TRIES: u32 = 8;
const MISSES: u32 = 4;

// another program may be talking to the chip, that is no reason to blink
struct Steady<T> {
    last: Option<T>,
    misses: u32,
}

impl<T: Clone> Steady<T> {
    fn new() -> Self {
        Self {
            last: None,
            misses: 0,
        }
    }

    fn next(&mut self, new: Option<T>) -> Option<T> {
        self.misses = if new.is_some() { 0 } else { self.misses + 1 };
        if new.is_some() || self.misses >= MISSES {
            self.last = new;
        }
        self.last.clone()
    }
}

struct Sensors {
    folder: PathBuf,
    processor: Option<Processor<Module>>,
    board: Option<Board<Module>>,
    on_processor: Steady<f32>,
    on_board: Steady<Vec<Probe>>,
    tries: u32,
    again: Instant,
}

impl Sensors {
    fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            processor: None,
            board: None,
            on_processor: Steady::new(),
            on_board: Steady::new(),
            tries: 0,
            again: Instant::now(),
        }
    }

    fn read(&mut self) -> Heat {
        self.look_again();
        let mut probes = Vec::new();
        let new = self.processor.as_ref().and_then(Processor::degrees);
        if let Some(degrees) = self.on_processor.next(new) {
            probes.push(Probe {
                on: On::Processor,
                name: "CPU Package".to_owned(),
                degrees,
            });
        }
        let new = self.board.as_ref().and_then(Board::probes);
        match self.on_board.next(new) {
            Some(found) => probes.extend(found),
            None => self.board = None,
        }
        if self.processor.is_some() && self.board.is_some() {
            self.tries = 0;
        }
        heat::find([probes])
    }

    fn chip(&self) -> u32 {
        self.board.as_ref().map_or(0, |board| board.id.into())
    }

    // chips forget their settings while the computer sleeps, so look for lost ones again,
    // but not forever, most computers just do not have all of them
    fn look_again(&mut self) {
        let complete = self.processor.is_some() && self.board.is_some();
        if complete || self.tries >= TRIES || Instant::now() < self.again {
            return;
        }
        self.again = Instant::now() + FIRST_WAIT * 2u32.pow(self.tries);
        self.tries += 1;
        let load = |name: &str| Module::load(&self.folder.join(name));
        if self.processor.is_none() {
            self.processor = Processor::find(load);
        }
        if self.board.is_none() && !driver::is_laptop() {
            let maker = driver::board_maker();
            self.board = load("LpcIO.bin").and_then(|module| Board::find(module, &maker));
        }
    }
}

fn own_folder() -> PathBuf {
    let exe = std::env::current_exe().unwrap_or_default();
    exe.parent().map_or_else(PathBuf::new, Path::to_path_buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_silence_does_not_show() {
        let mut heat = Steady::new();
        assert_eq!(heat.next(None), None);
        assert_eq!(heat.next(Some(42)), Some(42));
        for _ in 1..MISSES {
            assert_eq!(heat.next(None), Some(42));
        }
        assert_eq!(heat.next(None), None);
        assert_eq!(heat.next(Some(40)), Some(40));
    }

    #[test]
    fn without_a_driver_nothing_is_known() {
        let mut sensors = Sensors::new(PathBuf::from("nowhere"));
        assert_eq!(sensors.read(), Heat::default());
        assert_eq!((sensors.chip(), sensors.tries), (0, 1));
        sensors.read();
        assert_eq!(sensors.tries, 1, "it waits before it looks again");
    }
}

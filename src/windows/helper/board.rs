// the chip on the motherboard that watches fans and heat. the numbers below are the
// same ones the linux drivers nct6775, nct6683, it87 and f71882fg use
use super::driver::{Calls, Turn, BOARD};
use crate::features::heat::{On, Probe};

const DEVICE: u8 = 0x07;
const ID: u8 = 0x20;
const BASE: u8 = 0x60;
const LEAVE_ITE: u8 = 0x02;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    // nuvoton. any of several places can hold the case, another number tells which
    Listed(&'static [(u16, u16)]),
    // nuvoton, always in the same place
    Fixed { locked: bool },
    // nuvoton with its own small processor, on msi and asrock boards
    Embedded,
    Fintek,
    Ite { banks: bool },
}

const OLDER: Kind = Kind::Listed(&[
    (0x073, 0x100),
    (0x075, 0x200),
    (0x077, 0x300),
    (0x150, 0x622),
    (0x250, 0x623),
    (0x027, 0x621),
]);
const SMALL: Kind = Kind::Listed(&[
    (0x10, 0xb0),
    (0x11, 0xb1),
    (0x12, 0xb2),
    (0x13, 0xb3),
    (0x14, 0xb4),
    (0x15, 0xb5),
]);

impl Kind {
    fn device(self) -> u8 {
        match self {
            Self::Fintek | Self::Ite { .. } => 0x04,
            _ => 0x0b,
        }
    }
}

fn nuvoton_or_fintek(id: u16) -> Option<Kind> {
    match id {
        0x0541 | 0x0601 | 0x0723 | 0x0814 | 0x0909 | 0x1005 | 0x1007 | 0x1106 => Some(Kind::Fintek),
        0xb470..=0xb47f | 0xc330..=0xc33f => Some(OLDER),
        0xc450..=0xc45f => Some(SMALL),
        0xc560..=0xc56f => Some(Kind::Fixed { locked: false }),
        0xc803 | 0xc911 | 0xc913 | 0xd121 | 0xd352 | 0xd423 | 0xd42a | 0xd42b | 0xd451 | 0xd802
        | 0xd806 => Some(Kind::Fixed { locked: true }),
        0xc732 | 0xd440 | 0xd441 | 0xd592 => Some(Kind::Embedded),
        _ => None,
    }
}

fn ite(id: u16) -> Option<Kind> {
    match id {
        0x8655 | 0x8665 | 0x8689 | 0x8696 => Some(Kind::Ite { banks: true }),
        0x8613 | 0x8620 | 0x8625 | 0x8628 | 0x8631 | 0x8638 | 0x8686 | 0x8688 | 0x8712 | 0x8716
        | 0x8718 | 0x8720 | 0x8721 | 0x8726 | 0x8728 | 0x8771 | 0x8772 | 0x8790 => {
            Some(Kind::Ite { banks: false })
        }
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Maker {
    Asus,
    Gigabyte,
    Msi,
    AsRock,
    Other,
}

impl Maker {
    fn named(name: &str) -> Self {
        let name = name.to_lowercase();
        let known = [
            ("asustek", Self::Asus),
            ("gigabyte", Self::Gigabyte),
            ("micro-star", Self::Msi),
            ("asrock", Self::AsRock),
        ];
        let maker = known.iter().find(|(part, _)| name.contains(part));
        maker.map_or(Self::Other, |(_, maker)| *maker)
    }
}

pub struct Board<M> {
    pub id: u16,
    port: Port<M>,
    kind: Kind,
    base: u16,
    maker: Maker,
}

impl<M: Calls> Board<M> {
    pub fn find(module: M, maker: &str) -> Option<Self> {
        let _turn = Turn::wait(BOARD)?;
        let mut port = Port { module, index: 0 };
        for (slot, index) in [(0, 0x2e), (1, 0x4e)] {
            port.index = index;
            port.module.tell("ioctl_select_slot", &[slot])?;
            if let Some((id, kind, base)) = port.identify() {
                return Some(Self {
                    id,
                    port,
                    kind,
                    base,
                    maker: Maker::named(maker),
                });
            }
        }
        None
    }

    // none when the chip stopped answering
    pub fn probes(&self) -> Option<Vec<Probe>> {
        let _turn = Turn::wait(BOARD)?;
        let on_board = |name: &str, degrees: f32| Probe {
            on: On::Board,
            name: name.to_owned(),
            degrees,
        };
        let sane = |degrees: &f32| (1.0..=115.0).contains(degrees);
        let case = self.case().filter(sane)?;
        let mut all = vec![on_board("System", case)];
        if self.kind == Kind::Embedded && self.maker == Maker::Msi {
            let processor = self.embedded(0x100).filter(sane);
            all.extend(processor.map(|degrees| on_board("CPU", degrees)));
        }
        Some(all)
    }

    fn case(&self) -> Option<f32> {
        match self.kind {
            Kind::Listed(places) => {
                let is_case = |(_, source): &&(u16, u16)| {
                    self.banked(*source).is_some_and(|label| label & 0x1f == 1)
                };
                let (place, _) = places.iter().find(is_case)?;
                self.banked(*place).map(whole)
            }
            Kind::Fixed { .. } => self.banked(0x490).map(whole),
            Kind::Embedded => match self.maker {
                Maker::Msi | Maker::AsRock => self.embedded(0x102),
                _ => None,
            },
            Kind::Fintek => self.plain(0x76).map(whole),
            Kind::Ite { banks } => {
                // makers connect them in different ways
                let place = match self.maker {
                    Maker::Gigabyte => 0x29,
                    Maker::Asus => 0x2a,
                    _ => return None,
                };
                if banks {
                    let bank = self.plain(0x06)?;
                    if bank & 0x60 != 0 {
                        self.port.write(self.base + 6, bank & !0x60)?;
                    }
                }
                self.plain(place).map(whole)
            }
        }
    }

    fn plain(&self, place: u8) -> Option<u8> {
        self.port.write(self.base + 5, place)?;
        self.port.read(self.base + 6)
    }

    fn banked(&self, place: u16) -> Option<u8> {
        self.port.write(self.base + 5, 0x4e)?;
        self.port.write(self.base + 6, (place >> 8) as u8)?;
        self.plain(place as u8)
    }

    fn embedded(&self, place: u16) -> Option<f32> {
        const MONITORING: u16 = 0x180;
        let read = |place: u16| {
            self.port.write(self.base + 4, 0xff)?;
            self.port.write(self.base + 4, (place >> 8) as u8)?;
            self.plain(place as u8)
        };
        let on = read(MONITORING)?;
        if on & 0x80 == 0 {
            self.port.write(self.base + 6, on | 0x80)?;
        }
        let half = f32::from(read(place + 1)? >> 7) * 0.5;
        Some(whole(read(place)?) + half)
    }
}

fn whole(byte: u8) -> f32 {
    f32::from(byte as i8)
}

struct Port<M> {
    module: M,
    index: u16,
}

impl<M: Calls> Port<M> {
    fn read(&self, port: u16) -> Option<u8> {
        let value = self.module.get("ioctl_pio_inb", &[port.into()])?;
        Some(value as u8)
    }

    fn write(&self, port: u16, value: u8) -> Option<()> {
        let input = [port.into(), value.into()];
        self.module.tell("ioctl_pio_outb", &input)
    }

    fn setting(&self, place: u8) -> Option<u8> {
        let value = self.module.get("ioctl_superio_inb", &[place.into()])?;
        Some(value as u8)
    }

    fn two(&self, place: u8) -> Option<u16> {
        Some(u16::from_be_bytes([
            self.setting(place)?,
            self.setting(place + 1)?,
        ]))
    }

    fn set(&self, place: u8, value: u8) -> Option<()> {
        let input = [place.into(), value.into()];
        self.module.tell("ioctl_superio_outb", &input)
    }

    // each family opens its settings with a knock of its own
    fn identify(&self) -> Option<(u16, Kind, u16)> {
        self.knock(&[0x87, 0x87])?;
        let id = self.two(ID)?;
        let found = nuvoton_or_fintek(id).map(|kind| self.open(kind));
        self.knock(&[0xaa])?;
        if let Some(base) = found {
            return Some((id, nuvoton_or_fintek(id)?, base?));
        }
        let last = if self.index == 0x4e { 0xaa } else { 0x55 };
        self.knock(&[0x87, 0x01, 0x55, last])?;
        let id = self.two(ID)?;
        let found = ite(id).map(|kind| self.open(kind));
        // nothing there reads as all ones
        if id != 0xffff {
            self.set(LEAVE_ITE, 0x02)?;
        }
        Some((id, ite(id)?, found??))
    }

    fn knock(&self, keys: &[u8]) -> Option<()> {
        keys.iter().try_for_each(|key| self.write(self.index, *key))
    }

    // where the sensors of the chip are
    fn open(&self, kind: Kind) -> Option<u16> {
        const LOCK: u8 = 0x28;
        self.module.tell("ioctl_find_bars", &[])?;
        self.set(DEVICE, kind.device())?;
        let base = self.two(BASE)?;
        if base != self.two(BASE)? {
            return None;
        }
        if kind == (Kind::Fixed { locked: true }) {
            let lock = self.setting(LOCK)?;
            if lock & 0x10 != 0 {
                self.set(LOCK, lock & !0x10)?;
            }
        }
        // some of them already add 5
        let base = if base & 7 == 5 { base & !7 } else { base };
        (base >= 0x100 && base & 0xf007 == 0).then_some(base)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::HashMap;

    use super::*;
    use crate::features::heat::{find, Heat};

    // a chip in memory, it only listens after the right knock
    #[derive(Default)]
    struct Chip {
        slot: u64,
        id: u16,
        knock: Vec<u8>,
        base: u16,
        lock: u8,
        cells: HashMap<u16, u8>,
        now: State,
    }

    #[derive(Default)]
    struct State {
        slot: u64,
        heard: Vec<u8>,
        open: bool,
        index: u8,
        device: u8,
        opened: bool,
        page: u8,
        bank: u8,
        place: u8,
    }

    impl Chip {
        fn listens(&self) -> bool {
            self.now.open && self.now.slot == self.slot
        }

        fn setting(&self, place: u8) -> u8 {
            let right = self.now.device == if self.knock.len() > 2 { 4 } else { 0x0b };
            let right = right || self.id < 0x2000 && self.now.device == 4;
            match place {
                _ if !self.listens() => 0xff,
                0x20 => (self.id >> 8) as u8,
                0x21 => self.id as u8,
                0x28 => self.lock,
                0x60 if right => (self.base >> 8) as u8,
                0x61 if right => self.base as u8,
                _ => 0,
            }
        }

        fn write(&mut self, port: u16, value: u8) -> Option<()> {
            let index = if self.now.slot == 0 { 0x2e } else { 0x4e };
            let base = self.base & !7;
            let embedded = matches!(self.id, 0xd592 | 0xc732);
            if port == index {
                self.now.heard.push(value);
                if value == 0xaa && self.knock.len() == 2 {
                    self.now.open = false;
                } else if self.now.slot == self.slot && self.now.heard.ends_with(&self.knock) {
                    self.now.open = true;
                }
                self.now.index = value;
                return Some(());
            }
            if !self.now.opened {
                return None;
            }
            match port - base {
                4 => self.now.page = value,
                5 => self.now.place = value,
                6 if self.now.place == 0x4e && !embedded => self.now.bank = value,
                6 => {
                    let high = if embedded { self.now.page } else { 0 };
                    let cell = u16::from_be_bytes([high, self.now.place]);
                    self.cells.insert(cell, value);
                }
                _ => return None,
            }
            Some(())
        }

        fn read(&self, port: u16) -> Option<u8> {
            if !self.now.opened || port != (self.base & !7) + 6 {
                return None;
            }
            let high = match self.id {
                0xd592 | 0xc732 => self.now.page,
                _ => self.now.bank,
            };
            let cell = u16::from_be_bytes([high, self.now.place]);
            let off = self.cells.get(&0x180).is_some_and(|on| on & 0x80 == 0);
            let locked = self.lock & 0x10 != 0 || off && cell != 0x180;
            let value = self.cells.get(&cell).filter(|_| !locked);
            Some(value.copied().unwrap_or(0xff))
        }
    }

    impl Calls for RefCell<Chip> {
        fn call(&self, name: &str, input: &[u64], output: &mut [u64]) -> Option<()> {
            let mut chip = self.borrow_mut();
            let answer = match (name, input) {
                ("ioctl_select_slot", [slot]) => {
                    chip.now = State {
                        slot: *slot,
                        ..State::default()
                    };
                    0
                }
                ("ioctl_find_bars", []) => {
                    chip.now.opened = chip.listens();
                    0
                }
                ("ioctl_superio_inb", [place]) => chip.setting(*place as u8).into(),
                ("ioctl_superio_outb", [place, value]) => {
                    match *place as u8 {
                        _ if !chip.listens() => {}
                        0x07 => chip.now.device = *value as u8,
                        0x28 => chip.lock = *value as u8,
                        0x02 if chip.knock.len() > 2 => chip.now.open = false,
                        place => panic!("changed setting {place:#x}"),
                    }
                    0
                }
                ("ioctl_pio_inb", [port]) => chip.read(*port as u16)?.into(),
                ("ioctl_pio_outb", [port, value]) => {
                    chip.write(*port as u16, *value as u8)?;
                    0
                }
                _ => panic!("no such call: {name} {input:?}"),
            };
            if let [first] = output {
                *first = answer;
            }
            Some(())
        }
    }

    fn chip(id: u16, slot: u64, cells: &[(u16, u8)]) -> Chip {
        let is_ite = id >> 8 == 0x86 || id >> 8 == 0x87;
        let last = if slot == 1 { 0xaa } else { 0x55 };
        let knock = if is_ite {
            vec![0x87, 0x01, 0x55, last]
        } else {
            vec![0x87, 0x87]
        };
        Chip {
            slot,
            id,
            knock,
            base: 0x0a20,
            cells: cells.iter().copied().collect(),
            ..Chip::default()
        }
    }

    fn heat_of(chip: Chip, maker: &str) -> Option<Heat> {
        let board = Board::find(RefCell::new(chip), maker)?;
        let heat = find(board.probes());
        assert!(
            !board.port.module.borrow().now.open,
            "settings are closed again"
        );
        Some(heat)
    }

    fn case(chip: Chip, maker: &str) -> Option<f32> {
        heat_of(chip, maker)?.case
    }

    const MSI: &str = "Micro-Star International Co., Ltd.";
    const GIGABYTE: &str = "Gigabyte Technology Co., Ltd.";
    const ASUS: &str = "ASUSTeK COMPUTER INC.";

    #[test]
    fn msi_boards_know_the_case_and_the_processor() {
        let cells = [(0x100, 47), (0x101, 0), (0x102, 42), (0x103, 0x80)];
        let heat = heat_of(chip(0xd592, 1, &cells), MSI).unwrap();
        assert_eq!((heat.processor, heat.case), (Some(47.0), Some(42.5)));
        assert_eq!(case(chip(0xd592, 0, &cells), MSI), Some(42.5));
        assert_eq!(case(chip(0xd592, 0, &cells), "Intel Corporation"), None);
        let asleep = [(0x180, 0x01), (0x102, 42), (0x103, 0)];
        assert_eq!(case(chip(0xd592, 0, &asleep), MSI), Some(42.0));
    }

    #[test]
    fn nuvoton_boards_know_the_case() {
        assert_eq!(case(chip(0xc562, 0, &[(0x490, 31)]), ASUS), Some(31.0));
        let mut locked = chip(0xd42b, 0, &[(0x490, 33)]);
        locked.lock = 0x18;
        assert_eq!(case(locked, ASUS), Some(33.0));
        let older = [(0x100, 2), (0x073, 60), (0x200, 1), (0x075, 36)];
        assert_eq!(case(chip(0xc333, 0, &older), "ASRock"), Some(36.0));
        let small = [(0xb0, 2), (0x10, 60), (0xb2, 1), (0x12, 35)];
        assert_eq!(case(chip(0xc452, 0, &small), "ASRock"), Some(35.0));
    }

    #[test]
    fn ite_boards_differ_by_maker() {
        let cells = [(0x29, 34), (0x2a, 29), (0x2b, 60)];
        assert_eq!(case(chip(0x8688, 0, &cells), GIGABYTE), Some(34.0));
        assert_eq!(
            case(chip(0x8665, 0, &[(6, 0x20), (0x2a, 29)]), ASUS),
            Some(29.0)
        );
        assert_eq!(case(chip(0x8688, 1, &cells), GIGABYTE), Some(34.0));
        assert_eq!(case(chip(0x8688, 0, &cells), "Somebody"), None);
    }

    #[test]
    fn fintek_boards_know_the_case() {
        let mut fintek = chip(0x0541, 0, &[(0x76, 38)]);
        fintek.base = 0x0a25;
        assert_eq!(case(fintek, MSI), Some(38.0));
    }

    #[test]
    fn nonsense_and_strangers_are_left_alone() {
        assert!(heat_of(chip(0x1234, 0, &[]), MSI).is_none());
        assert!(heat_of(chip(0xffff, 0, &[]), MSI).is_none());
        let mut nowhere = chip(0xd592, 0, &[]);
        nowhere.base = 0;
        assert!(heat_of(nowhere, MSI).is_none());
        for broken in [0, 0x80, 0xff, 0x7f] {
            assert_eq!(case(chip(0xc562, 0, &[(0x490, broken)]), ASUS), None);
        }
    }
}

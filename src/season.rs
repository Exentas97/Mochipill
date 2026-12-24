use crate::calendar::Day;
use crate::scene::Scene;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Season {
    Christmas,
    NewYear,
    Eid,
}

const GOLD: [f32; 3] = [1.0, 0.80, 0.36];
const WHITE: [f32; 3] = [1.0, 1.0, 1.0];

impl Season {
    pub fn on(day: Day) -> Option<Self> {
        match (day.month, day.day) {
            (12, 24..=26) => Some(Self::Christmas),
            (12, 31) | (1, 1) => Some(Self::NewYear),
            _ => is_eid(day).then_some(Self::Eid),
        }
    }

    pub fn scene(self) -> Scene {
        match self {
            Self::Christmas => Scene::Snow,
            Self::NewYear => Scene::Confetti,
            Self::Eid => Scene::Crescent,
        }
    }

    pub fn lights(self) -> &'static [[f32; 3]] {
        match self {
            Self::Christmas => &[
                [1.0, 0.30, 0.28],
                GOLD,
                [0.30, 0.86, 0.50],
                [0.38, 0.66, 1.0],
            ],
            Self::NewYear => &[GOLD, WHITE, [1.0, 0.52, 0.76]],
            Self::Eid => &[GOLD, [0.42, 0.90, 0.72]],
        }
    }
}

// the moon decides and countries differ by a day or so, so this covers a few
fn is_eid(day: Day) -> bool {
    matches!(islamic(day), (10, 1..=4) | (12, 10..=13))
}

// month and day in the counted islamic calendar
fn islamic(date: Day) -> (i32, i32) {
    let (y, m) = if date.month < 3 {
        (date.year - 1, date.month + 12)
    } else {
        (date.year, date.month)
    };
    let days = 365 * y + y / 4 - y / 100 + y / 400 + (153 * (m - 3) + 2) / 5 + date.day - 1;
    // days since the first of muharram of year 1
    let since = days - 227_320;
    let cycle = since.rem_euclid(10_631);
    let start = |year: i32| year * 354 + (3 + 11 * year) / 30;
    let year = (0..30).rev().find(|y| start(y + 1) - start(1) <= cycle);
    let left = cycle - (start(year.unwrap_or(0) + 1) - start(1));
    let month = (0..12).rev().find(|m| (59 * m + 1) / 2 <= left);
    let month = month.unwrap_or(0);
    (month + 1, left - (59 * month + 1) / 2 + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(year: i32, month: i32, day: i32) -> Day {
        Day { year, month, day }
    }

    #[test]
    fn finds_both_eids() {
        // the days they were celebrated in mecca, or will be
        for (y, m, d) in [
            (2023, 4, 21),
            (2023, 6, 28),
            (2024, 4, 10),
            (2024, 6, 16),
            (2025, 3, 30),
            (2025, 6, 6),
            (2026, 3, 20),
            (2026, 5, 27),
            (2027, 3, 9),
            (2027, 5, 16),
        ] {
            let near = (0..3).any(|more| is_eid(day(y, m, d + more)));
            assert!(near, "{y}-{m}-{d} is {:?}", islamic(day(y, m, d)));
        }
        assert!(!is_eid(day(2026, 2, 18)) && !is_eid(day(2026, 12, 25)));
    }

    #[test]
    fn islamic_days_follow_each_other() {
        let mut old = islamic(day(2020, 1, 1));
        for year in 2020..2060 {
            for month in 1..=12 {
                for d in 1..=crate::calendar::days_in(year, month) {
                    let new = islamic(day(year, month, d));
                    let next = new == (old.0, old.1 + 1);
                    let turned = new.1 == 1 && old.1 >= 29 && new.0 == old.0 % 12 + 1;
                    assert!(next || turned || new == old, "{old:?} then {new:?}");
                    assert!((year, month, d) == (2020, 1, 1) || new != old);
                    old = new;
                }
            }
        }
    }

    #[test]
    fn other_days_are_plain() {
        assert_eq!(Season::on(day(2026, 12, 25)), Some(Season::Christmas));
        assert_eq!(Season::on(day(2027, 1, 1)), Some(Season::NewYear));
        assert_eq!(Season::on(day(2027, 1, 2)), None);
    }
}

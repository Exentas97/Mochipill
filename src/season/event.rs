// what happens on the home page on each of the last days of the year
use crate::features::calendar::Day;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    // only the snowman, no one comes to see him
    Snowman,
    Reindeer,
    Penguin,
    Gingerbread,
    Rocket,
    Countdown,
    NewYear,
}

impl Event {
    pub fn on(day: Day) -> Option<Self> {
        match (day.month, day.day) {
            (12, 24..=26) => Some(Self::Snowman),
            (12, 27) => Some(Self::Reindeer),
            (12, 28) => Some(Self::Penguin),
            (12, 29) => Some(Self::Gingerbread),
            (12, 30) => Some(Self::Rocket),
            (12, 31) => Some(Self::Countdown),
            (1, 1) => Some(Self::NewYear),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_day_has_its_own() {
        let on = |month, day| {
            Event::on(Day {
                year: 2026,
                month,
                day,
            })
        };
        let days: Vec<_> = (26..=31).map(|day| on(12, day)).collect();
        assert!(days.windows(2).all(|two| two[0] != two[1]));
        assert!(days.iter().all(Option::is_some));
        assert_eq!(on(1, 1), Some(Event::NewYear));
        assert_eq!((on(12, 23), on(1, 2)), (None, None));
    }
}

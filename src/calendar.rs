#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Day {
    pub year: i32,
    // from 1
    pub month: i32,
    pub day: i32,
}

pub fn is_leap(year: i32) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

pub fn days_in(year: i32, month: i32) -> i32 {
    match month {
        2 if is_leap(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

// 0 is monday
pub fn weekday(year: i32, month: i32, day: i32) -> i32 {
    // counting january and february to the year before puts the leap day last
    let (y, m) = if month < 3 {
        (year - 1, month + 12)
    } else {
        (year, month)
    };
    (day + 2 * m + 3 * (m + 1) / 5 + y + y / 4 - y / 100 + y / 400).rem_euclid(7)
}

// counts on by one every day
pub fn number(date: Day) -> i32 {
    let (y, m) = if date.month < 3 {
        (date.year - 1, date.month + 12)
    } else {
        (date.year, date.month)
    };
    365 * y + y / 4 - y / 100 + y / 400 + (153 * (m - 3) + 2) / 5 + date.day - 1
}

// the month `by` months away
pub fn shifted(from: Day, by: i32) -> (i32, i32) {
    let months = from.year * 12 + from.month - 1 + by;
    (months.div_euclid(12), months.rem_euclid(12) + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_weekday() {
        assert_eq!(weekday(2026, 12, 25), 4, "a friday");
        assert_eq!(weekday(2024, 2, 29), 3, "a thursday");
        assert_eq!(weekday(2000, 1, 1), 5, "a saturday");
        assert_eq!(weekday(2027, 3, 1), 0, "a monday");
    }

    #[test]
    fn every_day_follows_the_one_before() {
        let mut expected = weekday(1999, 1, 1);
        for year in 1999..2105 {
            for month in 1..=12 {
                for day in 1..=days_in(year, month) {
                    assert_eq!(weekday(year, month, day), expected, "{year}-{month}-{day}");
                    expected = (expected + 1) % 7;
                }
            }
        }
    }

    #[test]
    fn months_roll_over_the_year() {
        let day = Day {
            year: 2026,
            month: 12,
            day: 25,
        };
        assert_eq!(shifted(day, 0), (2026, 12));
        assert_eq!(shifted(day, 1), (2027, 1));
        assert_eq!(shifted(day, -12), (2025, 12));
        assert_eq!(shifted(day, -13), (2025, 11));
    }
}

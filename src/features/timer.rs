#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Timer {
    total: f64,
    // what was left at `since`, or is left while it stands still
    left: f64,
    since: Option<f64>,
}

const LONGEST: f64 = 24.0 * 3600.0;

impl Timer {
    pub fn is_set(&self) -> bool {
        self.total > 0.0
    }

    pub fn is_running(&self) -> bool {
        self.since.is_some()
    }

    pub fn left(&self, now: f64) -> f64 {
        let passed = self.since.map_or(0.0, |since| now - since);
        (self.left - passed).max(0.0)
    }

    pub fn share(&self, now: f64) -> f32 {
        if self.is_set() {
            (self.left(now) / self.total) as f32
        } else {
            0.0
        }
    }

    // a new one starts right away
    pub fn add(&mut self, seconds: f64, now: f64) {
        let left = (self.left(now) + seconds).min(LONGEST);
        if !self.is_set() || self.is_running() {
            self.since = Some(now);
        }
        self.left = left;
        self.total = (self.total + seconds).clamp(left, LONGEST.max(left));
    }

    pub fn pause_or_go(&mut self, now: f64) {
        if self.is_set() {
            self.left = self.left(now);
            self.since = if self.is_running() { None } else { Some(now) };
        }
    }

    // true once, when it runs out
    pub fn ran_out(&mut self, now: f64) -> bool {
        let done = self.is_running() && self.left(now) <= 0.0;
        if done {
            *self = Self::default();
        }
        done
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_down_and_ends_once() {
        let mut t = Timer::default();
        assert!(!t.ran_out(0.0));
        t.add(60.0, 10.0);
        assert_eq!(t.left(25.0), 45.0);
        assert_eq!(t.share(25.0), 0.75);
        assert!(!t.ran_out(69.0));
        assert!(t.ran_out(70.0));
        assert!(!t.is_set() && !t.ran_out(71.0));
    }

    #[test]
    fn stands_still_while_paused() {
        let mut t = Timer::default();
        t.pause_or_go(0.0);
        assert!(!t.is_running(), "nothing to start");
        t.add(60.0, 0.0);
        t.pause_or_go(20.0);
        assert_eq!(t.left(500.0), 40.0);
        t.add(60.0, 500.0);
        assert_eq!(t.left(900.0), 100.0, "adding does not start it");
        t.pause_or_go(900.0);
        assert_eq!(t.left(950.0), 50.0);
    }
}

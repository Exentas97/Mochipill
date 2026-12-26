// winter on the small pill: snow that piles up on top of it until it is swept off

pub fn is_winter(month: i32) -> bool {
    matches!(month, 12 | 1 | 2)
}

pub const COLUMNS: usize = 48;
// seconds from bare to full
const FILL: f64 = 45.0;
// how far to each side of the cursor it sweeps, as a share of the width
const REACH: f32 = 0.06;
// how long swept snow takes to fall
pub const PUFF: f64 = 0.7;

pub struct Heap {
    // 0 is bare, 1 is as high as it gets
    depth: [f32; COLUMNS],
    swept: [f64; COLUMNS],
    last: Option<f64>,
    cursor: Option<f32>,
}

impl Default for Heap {
    fn default() -> Self {
        Self {
            depth: [0.0; COLUMNS],
            swept: [f64::NEG_INFINITY; COLUMNS],
            last: None,
            cursor: None,
        }
    }
}

// where a column is, 0 being the left end
pub fn place(i: usize) -> f32 {
    i as f32 / (COLUMNS - 1) as f32
}

impl Heap {
    // `cursor` is where it is along the pill, while it is in the snow
    pub fn step(&mut self, now: f64, cursor: Option<f32>) {
        let passed = self.last.map_or(0.0, |last| (now - last).clamp(0.0, 1.0));
        self.last = Some(now);
        for depth in &mut self.depth {
            *depth = (*depth + (passed / FILL) as f32).min(1.0);
        }
        if let Some(to) = cursor {
            // everything it went over since the last look, however fast
            let from = self.cursor.unwrap_or(to);
            let (low, high) = (from.min(to) - REACH, from.max(to) + REACH);
            for i in 0..COLUMNS {
                if (low..=high).contains(&place(i)) {
                    if self.depth[i] > 0.15 {
                        self.swept[i] = now;
                    }
                    self.depth[i] = 0.0;
                }
            }
        }
        self.cursor = cursor;
    }

    // a little uneven, like real snow, and smooth at the edges of a sweep
    pub fn height(&self, i: usize) -> f32 {
        let at = |i: usize| self.depth[i.min(COLUMNS - 1)];
        let depth = (at(i.saturating_sub(1)) + 2.0 * at(i) + at(i + 1)) / 4.0;
        let t = place(i);
        let waves = (t * 17.0).sin() + 0.6 * (t * 37.0 + 1.0).sin();
        depth * (7.8 + 1.1 * waves)
    }

    // between two columns too, `along` is 0 at the left end and 1 at the right
    pub fn height_at(&self, along: f32) -> f32 {
        let at = along.clamp(0.0, 1.0) * (COLUMNS - 1) as f32;
        let (left, part) = (at.floor(), at.fract());
        let left = left as usize;
        let right = (left + 1).min(COLUMNS - 1);
        self.height(left) * (1.0 - part) + self.height(right) * part
    }

    // 0 to 1 while the snow swept off this column is still falling
    pub fn falling(&self, i: usize, now: f64) -> Option<f32> {
        let age = (now - self.swept[i]) / PUFF;
        (0.0..1.0).contains(&age).then_some(age as f32)
    }

    // how much snow lies on the pill, 0 bare to 1 full
    pub fn settled(&self) -> f32 {
        self.depth.iter().sum::<f32>() / COLUMNS as f32
    }
}

// where the icicles hang, as a share of the width, and how long they are
pub const ICICLES: [(f32, f32); 7] = [
    (0.17, 4.0),
    (0.23, 7.0),
    (0.36, 3.0),
    (0.55, 5.0),
    (0.68, 8.0),
    (0.74, 4.0),
    (0.85, 5.0),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_in_winter() {
        assert!(is_winter(12) && is_winter(2) && !is_winter(3) && !is_winter(11));
    }

    #[test]
    fn piles_up_from_nothing_and_can_be_swept_off() {
        let mut heap = Heap::default();
        heap.step(0.0, None);
        assert_eq!(heap.height(20), 0.0);
        for second in 1..=50 {
            heap.step(f64::from(second), None);
        }
        assert!((0..COLUMNS).all(|i| (5.0..10.0).contains(&heap.height(i))));
        let (left, right) = (heap.height(20), heap.height(21));
        let between = heap.height_at((place(20) + place(21)) / 2.0);
        assert!((between - (left + right) / 2.0).abs() < 0.01);
        heap.step(50.1, Some(0.2));
        heap.step(50.2, Some(0.8));
        assert_eq!(heap.height(COLUMNS / 2), 0.0, "all of the stroke");
        assert!(heap.height(0) > 5.0 && heap.height(COLUMNS - 1) > 5.0);
        assert!(heap.falling(COLUMNS / 2, 50.3).is_some());
        assert!(heap.falling(COLUMNS / 2, 52.0).is_none());
    }

    #[test]
    fn settles_only_after_snow_has_fallen() {
        let mut heap = Heap::default();
        heap.step(0.0, None);
        assert_eq!(heap.settled(), 0.0);
        for second in 1..=10 {
            heap.step(f64::from(second), None);
        }
        assert!((0.15..0.3).contains(&heap.settled()));
        for second in 11..=50 {
            heap.step(f64::from(second), None);
        }
        assert!((heap.settled() - 1.0).abs() < 0.01);
    }
}

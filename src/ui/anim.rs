use crate::ui::layout::Rect;

const STEP: f32 = 1.0 / 240.0;

#[derive(Clone, Copy, Debug)]
pub struct Spring {
    pub value: f32,
    pub target: f32,
    velocity: f32,
    stiffness: f32,
    damping: f32,
}

impl Spring {
    pub fn fluid(value: f32) -> Self {
        Self::new(value, 250.0, 27.0)
    }

    pub fn smooth(value: f32) -> Self {
        Self::new(value, 400.0, 40.0)
    }

    pub fn quick(value: f32) -> Self {
        Self::new(value, 900.0, 60.0)
    }

    pub fn gentle(value: f32) -> Self {
        Self::new(value, 150.0, 24.0)
    }

    fn new(value: f32, stiffness: f32, damping: f32) -> Self {
        Self {
            value,
            target: value,
            velocity: 0.0,
            stiffness,
            damping,
        }
    }

    pub fn step(&mut self, dt: f32) {
        let mut left = dt.clamp(0.0, 0.1);
        while left > 0.0 {
            let h = left.min(STEP);
            let force = (self.target - self.value) * self.stiffness - self.velocity * self.damping;
            self.velocity += force * h;
            self.value += self.velocity * h;
            left -= h;
        }
        if self.settled() {
            self.value = self.target;
            self.velocity = 0.0;
        }
    }

    pub fn settled(&self) -> bool {
        (self.target - self.value).abs() < 0.005 && self.velocity.abs() < 0.05
    }
}

#[derive(Clone, Copy, Debug)]
pub struct RectSpring([Spring; 4]);

impl RectSpring {
    pub fn new(r: Rect) -> Self {
        Self([r.x, r.y, r.w, r.h].map(Spring::fluid))
    }

    pub fn aim(&mut self, r: Rect) {
        for (spring, target) in self.0.iter_mut().zip([r.x, r.y, r.w, r.h]) {
            spring.target = target;
        }
    }

    pub fn step(&mut self, dt: f32) {
        for spring in &mut self.0 {
            spring.step(dt);
        }
    }

    pub fn settled(&self) -> bool {
        self.0.iter().all(Spring::settled)
    }

    pub fn rect(&self) -> Rect {
        let [x, y, w, h] = self.0.map(|s| s.value);
        Rect::new(x, y, w, h)
    }
}

pub fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

// 0 before `start`, 1 after `end`, quick at first and soft at the end
pub fn arrive(t: f32, start: f32, end: f32) -> f32 {
    let left = 1.0 - ((t - start) / (end - start)).clamp(0.0, 1.0);
    1.0 - left * left * left
}

// after an idle wait the clock has run on, but nothing was moving yet
pub fn frame_time(elapsed: f32, was_moving: bool) -> f32 {
    if was_moving {
        elapsed
    } else {
        elapsed.min(1.0 / 120.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ease_runs_from_zero_to_one() {
        assert_eq!(ease(-1.0), 0.0);
        assert_eq!(ease(0.5), 0.5);
        assert_eq!(ease(2.0), 1.0);
        assert!(ease(0.1) < 0.1 && ease(0.9) > 0.9);
    }

    #[test]
    fn arrive_waits_then_slows_down() {
        assert_eq!(arrive(0.1, 0.2, 0.6), 0.0);
        assert_eq!(arrive(0.7, 0.2, 0.6), 1.0);
        assert!(arrive(0.4, 0.2, 0.6) > 0.8);
    }

    #[test]
    fn waking_from_idle_does_not_skip_the_start() {
        let mut width = Spring::fluid(108.0);
        width.target = 230.0;
        width.step(frame_time(0.5, false));
        assert!(width.value < 112.0, "{}", width.value);
        assert_eq!(frame_time(0.02, true), 0.02);
    }

    #[test]
    fn rect_glides_from_one_place_to_another() {
        let (from, to) = (
            Rect::new(0.0, 0.0, 24.0, 24.0),
            Rect::new(20.0, 10.0, 66.0, 66.0),
        );
        let mut r = RectSpring::new(from);
        assert!(r.settled());
        r.aim(to);
        r.step(0.05);
        let part = r.rect();
        assert!(part.w > from.w && part.w < to.w, "moves rather than jumps");
        for _ in 0..180 {
            r.step(1.0 / 60.0);
        }
        assert!(r.settled());
        assert_eq!(r.rect(), to);
    }

    #[test]
    fn settles_exactly_on_target() {
        let mut s = Spring::fluid(124.0);
        s.target = 360.0;
        for _ in 0..180 {
            s.step(1.0 / 60.0);
        }
        assert!(s.settled());
        assert_eq!(s.value, 360.0);
    }

    #[test]
    fn smooth_never_overshoots() {
        let mut s = Spring::smooth(0.0);
        s.target = 1.0;
        for _ in 0..240 {
            s.step(1.0 / 60.0);
            assert!(s.value <= 1.001, "overshot to {}", s.value);
        }
    }

    #[test]
    fn survives_a_long_pause() {
        let mut s = Spring::fluid(0.0);
        s.target = 100.0;
        s.step(3600.0);
        assert!(s.value.is_finite() && s.value.abs() < 200.0);
    }

    #[test]
    fn result_does_not_depend_much_on_frame_rate() {
        let run = |fps: usize| {
            let mut s = Spring::fluid(0.0);
            s.target = 100.0;
            for _ in 0..fps / 5 {
                s.step(1.0 / fps as f32);
            }
            s.value
        };
        assert!((run(60) - run(240)).abs() < 1.0);
    }
}

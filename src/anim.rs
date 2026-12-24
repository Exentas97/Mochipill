//! Spring animation used for every size and opacity change.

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
    /// Slightly under-damped: settles quickly, with a barely visible overshoot.
    pub fn fluid(value: f32) -> Self {
        Self::new(value, 250.0, 27.0)
    }

    /// Critically damped: never overshoots. Used for opacity.
    pub fn smooth(value: f32) -> Self {
        Self::new(value, 400.0, 40.0)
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

    /// Advances by `dt` seconds. Long pauses are capped so the spring never explodes.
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

#[cfg(test)]
mod tests {
    use super::*;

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

//! Spring animation used for every size and opacity change.

use crate::layout::Rect;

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

/// A rectangle that glides to a new place and size.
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

/// Seconds for the water to rise, glow and drain when a service connects.
pub const POUR_LENGTH: f32 = 3.4;
/// How far the surface can be from its average level, in pixels.
const WAVE: f32 = 5.0;

/// Starts and ends gently. Takes and returns 0 to 1.
pub fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How full the island is, from 0 to 1, `t` seconds after a service connects.
pub fn water_level(t: f32) -> f32 {
    ease((t - 0.15) / 1.25) * (1.0 - ease((t - 2.65) / 0.7))
}

/// Strength of the light around the full island, from 0 to 1.
pub fn water_glow(t: f32) -> f32 {
    ease((t - 1.15) / 0.35) * (1.0 - ease((t - 2.35) / 0.4))
}

/// Height of the water surface in `island`, at `x` from 0 (left) to 1 (right).
/// Fully clear of the island when empty and when full.
pub fn water_surface(island: Rect, x: f32, t: f32, phase: f32) -> f32 {
    let ripple = 0.32 * (x * 9.0 + t * 6.5 + phase).sin() + 0.18 * (x * 17.0 - t * 8.0).sin();
    // Tips from side to side, and calms down as it fills.
    let slosh = 0.5 * (x * 2.0 - 1.0) * (t * 5.5 + phase * 0.3).cos() / (1.0 + t);
    let empty = island.y + island.h + WAVE;
    empty - water_level(t) * (island.h + 2.0 * WAVE) + WAVE * (ripple + slosh)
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
    fn water_fills_the_island_then_drains() {
        let island = Rect::new(80.0, 10.0, 230.0, 38.0);
        let everywhere = |t: f32, test: fn(f32) -> bool| {
            (0..=50).all(|i| test(water_surface(island, i as f32 / 50.0, t, 1.9)))
        };
        assert!(everywhere(0.0, |y| y >= 48.0), "empty at first");
        assert!(everywhere(2.0, |y| y <= 10.0), "full while it glows");
        assert!(everywhere(POUR_LENGTH, |y| y >= 48.0), "empty at the end");
        assert_eq!(water_glow(1.0), 0.0);
        assert_eq!(water_glow(2.0), 1.0);
        assert_eq!(water_glow(POUR_LENGTH), 0.0);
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

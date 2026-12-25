use std::f32::consts::{PI, TAU};

use crate::season::corner::{mixed, Glow, Spot, Stroke};
use crate::ui::scene::random;

const MIDDLE: Spot = (27.0, 14.0);
const TRAILS: u32 = 130;
const STEPS: u32 = 22;
const SPARKS: u32 = 10;

const EMBER: [f32; 3] = [0.78, 0.42, 0.14];
const GOLD: [f32; 3] = [1.0, 0.78, 0.44];
const HEAD: [f32; 3] = [1.0, 0.95, 0.82];

struct Trail {
    aim: Spot,
    // 0 at the back, 1 at the front
    near: f32,
    reach: f32,
}

impl Trail {
    fn new(i: u32) -> Self {
        let [turn, depth, far] = [0, 1, 2].map(|k| random(9000 + i * 3 + k));
        // evenly over a ball, seen from the front
        let z = 2.0 * depth - 1.0;
        let flat = (1.0 - z * z).sqrt();
        let (sin, cos) = (turn * TAU).sin_cos();
        let mut trail = Self {
            aim: (flat * cos, flat * sin),
            near: (z + 1.0) / 2.0,
            reach: 24.0 + 10.0 * far,
        };
        while !(1..=STEPS).all(|k| fits(trail.at(k as f32 / STEPS as f32))) {
            trail.reach *= 0.80 + 0.12 * far;
        }
        trail
    }

    // fast at first, then the air slows it and it falls
    fn at(&self, t: f32) -> Spot {
        let out = self.reach * (1.0 - (-2.6 * t).exp());
        let fall = 0.36 * self.reach * t * t;
        (
            MIDDLE.0 + self.aim.0 * out,
            MIDDLE.1 + self.aim.1 * out + fall,
        )
    }
}

// round, and longer down the side where there is no text
fn fits((x, y): Spot) -> bool {
    let long = if x < 22.0 { 46.0 } else { 33.0 };
    ((x - MIDDLE.0) / 34.0).hypot((y - MIDDLE.1) / long) < 1.0
}

pub fn strokes() -> Vec<Stroke> {
    let mut all = Vec::new();
    for i in 0..TRAILS {
        let trail = Trail::new(i);
        let light = 0.35 + 0.65 * trail.near;
        for k in 2..STEPS {
            let t = (k + 1) as f32 / STEPS as f32;
            let [r, g, b] = mixed(EMBER, GOLD, t);
            all.push(Stroke {
                from: trail.at(k as f32 / STEPS as f32),
                to: trail.at(t),
                width: 0.30 + 0.36 * t,
                tint: [r, g, b, light * (0.06 + 0.86 * t * t)],
            });
        }
        let end = trail.at(1.0);
        let [r, g, b] = HEAD;
        all.push(Stroke {
            from: end,
            to: (end.0, end.1 + 0.05),
            width: 0.7 + 0.6 * trail.near,
            tint: [r, g, b, light],
        });
    }
    all
}

// sparks that run down the trails while the island is open
pub fn sparks(now: f64, open: f32) -> impl Iterator<Item = Glow> {
    (0..SPARKS).map(move |i| {
        let pace = f64::from(2.6 + 2.0 * random(i + 300));
        let start = f64::from(random(i + 400));
        let t = (now / pace + start).rem_euclid(1.0) as f32;
        let at = Trail::new(i * 9).at(0.15 + 0.85 * t);
        (at, 0.32, open * (t * PI).sin())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stays_off_the_text() {
        assert!(strokes().iter().all(|s| fits(s.from) && fits(s.to)));
    }

    #[test]
    fn sparks_never_jump() {
        let at = |frame: u32| sparks(500.0 + f64::from(frame) / 60.0, 1.0);
        for frame in 0..900 {
            for ((a, _, seen), (b, _, new)) in at(frame).zip(at(frame + 1)) {
                assert!((seen - new).abs() < 0.03);
                let moved = (a.0 - b.0).hypot(a.1 - b.1);
                assert!(seen < 0.05 || moved < 1.2, "{moved}");
            }
        }
        assert!(sparks(9.0, 0.0).all(|(.., seen)| seen == 0.0));
    }
}

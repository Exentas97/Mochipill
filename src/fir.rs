use crate::scene::random;

// a corner of fir, measured from the corner of the pill: across, then down
pub const WIDE: f32 = 84.0;
pub const TALL: f32 = 92.0;
// room for needles that start outside the pill
pub const SPARE: f32 = 12.0;

type Spot = (f32, f32);

#[derive(Clone, Copy, Debug)]
pub struct Stroke {
    pub from: Spot,
    pub to: Spot,
    pub width: f32,
    pub tint: [f32; 4],
}

struct Twig {
    ends: [Spot; 3],
    needle: f32,
}

const fn twig(a: Spot, b: Spot, c: Spot, needle: f32) -> Twig {
    Twig {
        ends: [a, b, c],
        needle,
    }
}

// from the back to the front
const TWIGS: [Twig; 12] = [
    twig((6.0, 6.0), (2.0, 50.0), (13.0, 84.0), 6.8),
    twig((8.0, -4.0), (40.0, -4.0), (67.0, 7.0), 6.4),
    twig((3.0, 36.0), (15.0, 44.0), (17.0, 63.0), 5.4),
    twig((34.0, -3.0), (52.0, 3.0), (57.0, 19.0), 5.6),
    twig((1.0, 20.0), (15.0, 27.0), (22.0, 46.0), 6.0),
    twig((20.0, -3.0), (40.0, 4.0), (50.0, 27.0), 6.8),
    twig((-1.0, 56.0), (4.0, 62.0), (4.0, 75.0), 5.0),
    twig((16.0, 4.0), (26.0, 20.0), (27.0, 42.0), 6.2),
    twig((8.0, 2.0), (34.0, 8.0), (45.0, 20.0), 6.0),
    twig((3.0, 14.0), (7.0, 28.0), (14.0, 40.0), 6.0),
    twig((26.0, 6.0), (33.0, 10.0), (43.0, 11.0), 4.6),
    twig((4.0, 3.0), (25.0, 12.0), (37.0, 38.0), 7.4),
];

// where, and how big
pub const LIGHTS: [(f32, f32, f32); 5] = [
    (54.0, 9.5, 0.75),
    (36.0, 23.0, 1.0),
    (19.0, 16.0, 0.7),
    (17.5, 40.0, 0.9),
    (9.0, 67.0, 0.75),
];

const DARK: [f32; 3] = [0.020, 0.058, 0.045];
const GREEN: [f32; 3] = [0.17, 0.31, 0.225];
const FROST: [f32; 3] = [0.80, 0.90, 0.90];
const LIT: [f32; 3] = [0.98, 0.76, 0.46];

pub fn strokes() -> Vec<Stroke> {
    let mut all = Vec::new();
    let mut n = 6000;
    let mut next = || {
        n += 1;
        random(n)
    };
    let count = TWIGS.len() as f32;
    for (i, twig) in TWIGS.iter().enumerate() {
        let near = (i as f32 + 1.0) / count;
        let bend = (next() - 0.5) * 7.0;
        let [a, b, c] = twig.ends;
        let b = (b.0 + bend, b.1 - bend);
        let at = |t: f32| {
            let mix = |a: f32, b: f32, c: f32| {
                a * (1.0 - t) * (1.0 - t) + b * 2.0 * t * (1.0 - t) + c * t * t
            };
            (mix(a.0, b.0, c.0), mix(a.1, b.1, c.1))
        };
        let long = (c.0 - a.0).hypot(c.1 - a.1);
        let wood = [0.17, 0.12, 0.085, 1.0];
        for k in 0..12 {
            let (from, to) = (at(k as f32 / 12.0), at((k + 1) as f32 / 12.0));
            let width = 1.5 - k as f32 * 0.07;
            all.push(Stroke {
                from,
                to,
                width,
                tint: wood,
            });
        }
        // the ones lying on top come last
        for layer in 0..3 {
            let rows = (long / 0.8) as i32;
            for row in 0..=rows {
                for hand in [-1.0, 1.0] {
                    let t = ((row as f32 + next()) / rows as f32).min(1.0);
                    let root = at(t);
                    let ahead = at((t + 0.02).min(1.02));
                    let along = (ahead.1 - root.1).atan2(ahead.0 - root.0);
                    let spread = [0.80, 0.56, 0.24][layer] * (1.0 - 0.35 * t);
                    let angle = along + hand * (spread + 0.22 * (next() - 0.5));
                    let length = twig.needle * (1.0 - 0.38 * t * t) * (0.78 + 0.3 * next());
                    let tip = (root.0 + length * angle.cos(), root.1 + length * angle.sin());
                    let light = (0.12 + 0.28 * layer as f32 + 0.3 * next()) * (0.45 + 0.55 * near);
                    let base = mixed(DARK, GREEN, light);
                    let warm = |p: Spot| {
                        let close = LIGHTS.iter().map(|&(x, y, size)| {
                            let d = (p.0 - x).hypot(p.1 - y) / (6.5 * size);
                            (-d * d).exp()
                        });
                        close.fold(0.0, f32::max)
                    };
                    let mut add = |from: Spot, to: Spot, width, tint: [f32; 3], seen: f32| {
                        let middle = ((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0);
                        let [r, g, b] = mixed(tint, LIT, 0.55 * warm(middle));
                        all.push(Stroke {
                            from,
                            to,
                            width,
                            tint: [r, g, b, seen],
                        });
                    };
                    let part =
                        |t: f32| (root.0 + (tip.0 - root.0) * t, root.1 + (tip.1 - root.1) * t);
                    add(root, part(0.55), 0.62, base, 1.0);
                    add(part(0.5), tip, 0.42, base.map(|c| c * 1.3), 1.0);
                    // frost stays on what faces up
                    let up = (-angle.sin()).max(0.0) * 0.6 + 0.4 * next();
                    if layer > 0 && up > 0.24 {
                        add(part(0.5), tip, 0.4, FROST, (up * 0.95).min(0.75));
                    }
                }
            }
        }
    }
    all
}

fn mixed(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

// how bright a light is, steady while the island is closed
pub fn shine(light: usize, now: f64, open: f32) -> f32 {
    let i = light as u32;
    let pace = f64::from(0.7 + 0.6 * random(i + 40));
    let start = f64::from(random(i + 80)) * 6.3;
    1.0 - open * 0.24 * (0.5 + 0.5 * (now * pace + start).sin() as f32)
}

// a small swing when the island opens, then it hardly moves
pub fn sway(now: f64, open: f32) -> f32 {
    use std::f32::consts::TAU;
    let swing = 0.09 * (open * TAU).sin() * (1.0 - open);
    let air = (now * 0.8).sin() as f32;
    swing + 0.010 * air * open
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_clear_of_the_page() {
        for s in strokes() {
            for (x, y) in [s.from, s.to] {
                assert!(x < WIDE && y < TALL, "{x} {y} is cut off");
                assert!(x < 27.0 || y < 48.0, "{x} {y} lies on the text");
            }
        }
    }

    #[test]
    fn moves_without_jumps() {
        let open = |frame: i32| (frame as f32 / 27.0).min(1.0);
        let now = |frame| 500.0 + f64::from(frame) / 60.0;
        let turn = |frame| sway(now(frame), open(frame));
        let glow = |frame| shine(2, now(frame), open(frame));
        for frame in 0..600 {
            assert!((turn(frame + 1) - turn(frame)).abs() < 0.03);
            assert!((glow(frame + 1) - glow(frame)).abs() < 0.03);
        }
        assert_eq!((sway(9.0, 0.0), shine(2, 9.0, 0.0)), (0.0, 1.0));
    }
}

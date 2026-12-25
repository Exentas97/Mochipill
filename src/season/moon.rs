use crate::season::corner::{mixed, Spot};
use crate::ui::scene::random;

// how far the glow reaches, in radiuses
pub const REACH: f32 = 1.7;
pub const RADIUS: f32 = 17.0;
const PLACE: Spot = (36.0, 27.0);
// the round end of the closed pill
const END: f32 = 16.5;

const IVORY: [f32; 3] = [1.0, 0.94, 0.80];
const AMBER: [f32; 3] = [0.86, 0.56, 0.26];
const EARTHSHINE: [f32; 3] = [0.34, 0.40, 0.50];

#[derive(Clone, Copy, Debug)]
pub struct Moon {
    // from the corner: across, then down
    pub at: Spot,
    pub radius: f32,
    pub turn: f32,
}

// it lies along the end of the closed pill, and rises from there
pub fn place(corner: f32, full: f32, size: f32) -> Moon {
    let t = ((corner - END) / (full - END)).clamp(0.0, 1.0);
    let mix = |a: f32, b: f32| a + (b - a) * t;
    let at = (mix(corner, PLACE.0 * size), mix(corner, PLACE.1 * size));
    // never past the round corner on the way
    let room = corner - (corner - at.0).hypot(corner - at.1) - 0.5;
    Moon {
        at,
        radius: mix(corner - 2.4, RADIUS * size).min(room),
        turn: mix(0.10, 0.62),
    }
}

// a thin new moon lit from the right, as premultiplied bgra
pub fn paint(side: usize) -> Vec<u8> {
    const LIGHT: (f32, f32) = (0.714, -0.70);
    let pixel = 2.0 * REACH / side as f32;
    let mut bgra = Vec::with_capacity(side * side * 4);
    for i in 0..side * side {
        let x = ((i % side) as f32 + 0.5) * pixel - REACH;
        let y = ((i / side) as f32 + 0.5) * pixel - REACH;
        let r = x.hypot(y);
        let inside = ((1.0 - r) / pixel + 0.5).clamp(0.0, 1.0);

        let z = (1.0 - r * r).max(0.0).sqrt();
        let seas = smooth((clouds(x * 1.7 + 4.0, y * 1.7 + 9.0) - 0.42) / 0.22);
        let rough = clouds(x * 7.0 + 30.0, y * 7.0 + 3.0) - 0.5;
        let ground = 1.0 - 0.34 * seas + 0.30 * rough;
        let sun = x * LIGHT.0 + z * LIGHT.1 + 0.05 * rough;
        let lit = smooth(sun / 0.30);
        let [r1, g1, b1] = mixed(AMBER, IVORY, smooth(sun / 0.45));
        let dark = 0.26 + 0.16 * r * r;
        let shade = |sunny: f32, earth: f32| {
            (sunny * lit * (0.72 + 0.28 * ground) + earth * dark * ground * (1.0 - lit)).min(1.0)
        };

        // the glow is on the lit side
        let toward = (0.5 + 0.5 * x / r.max(0.01)).powi(3);
        let edge = 1.0 - smooth((r - 1.0) / (REACH - 1.0));
        let glow = 0.20 * toward * edge * (-(r - 1.0).max(0.0) / 0.20).exp() * (1.0 - inside);
        let mut put = |ball: f32, around: f32| {
            let value = ball * inside + around * glow;
            bgra.push((value * 255.0 + 0.5) as u8);
        };
        put(shade(b1, EARTHSHINE[2]), 0.42);
        put(shade(g1, EARTHSHINE[1]), 0.74);
        put(shade(r1, EARTHSHINE[0]), 1.0);
        put(1.0, 1.0);
    }
    bgra
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

// soft patches between 0 and 1
fn clouds(x: f32, y: f32) -> f32 {
    let (mut sum, mut part, mut zoom) = (0.0, 0.5, 1.0);
    for _ in 0..4 {
        sum += part * noise(x * zoom, y * zoom);
        part /= 2.0;
        zoom *= 2.0;
    }
    sum / 0.9375
}

fn noise(x: f32, y: f32) -> f32 {
    let (left, top) = (x.floor(), y.floor());
    let (h, v) = (smooth(x - left), smooth(y - top));
    let at = |dx: i32, dy: i32| {
        let (x, y) = (left as i32 + dx, top as i32 + dy);
        random((x * 419 + y * 7919) as u32)
    };
    let row = |dy| at(0, dy) + (at(1, dy) - at(0, dy)) * h;
    row(0) + (row(1) - row(0)) * v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_thin_edge_is_lit() {
        let side = 100;
        let moon = paint(side);
        assert_eq!(moon.len(), side * side * 4);
        let red = |x: f32| {
            let column = ((x + REACH) / (2.0 * REACH) * side as f32) as usize;
            moon[(side / 2 * side + column) * 4 + 2]
        };
        assert!(red(0.93) > 200, "{}", red(0.93));
        assert!(red(0.4) < 40 && red(-0.8) < 40);
        assert_eq!((red(-1.6), red(1.68)), (0, 0));
        // premultiplied, so no colour is stronger than the alpha
        assert!(moon.chunks(4).all(|p| p[..3].iter().all(|c| *c <= p[3])));
    }

    #[test]
    fn stays_inside_and_moves_evenly() {
        for size in [0.6, 1.0] {
            let mut old = place(END, 38.0, size);
            for step in 0..=215 {
                let corner = END + step as f32 / 10.0;
                let new = place(corner, 38.0, size);
                let moved = (new.at.0 - old.at.0).hypot(new.at.1 - old.at.1);
                assert!(moved < 0.3 && (new.radius - old.radius).abs() < 0.2);
                let out = (corner - new.at.0).hypot(corner - new.at.1) + new.radius;
                assert!(out < corner, "{new:?} is cut off at {corner}");
                old = new;
            }
        }
    }
}

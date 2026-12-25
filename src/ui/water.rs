use crate::ui::anim::ease;
use crate::ui::layout::{corner_radius, Rect};

const STEP: f32 = 1.0 / 240.0;
const GRAVITY: f32 = 2200.0;
const SPACING: f32 = 4.6;
const REACH: f32 = 10.0;
const REST: f32 = 2.0;
const STIFF: f32 = 26000.0;
const STIFF_NEAR: f32 = 42000.0;
const THICK: f32 = 5.0;
const TOP_SPEED: f32 = 1100.0;

const POUR_START: f32 = 0.3;
const POUR_SPEED: f32 = 600.0;
const STREAM: usize = 4;
pub const FULL: f32 = 1.6;

const BLOB: f32 = 9.0;
const EDGE: f32 = 0.7;

pub const LENGTH: f32 = 2.9;

type Point = (f32, f32);

pub struct Water {
    island: Rect,
    capacity: usize,
    pos: Vec<Point>,
    vel: Vec<Point>,
    inside: Vec<bool>,
    time: f32,
    next_row: f32,
    seed: u32,
}

pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub bgra: Vec<u8>,
}

impl Water {
    pub fn new(island: Rect) -> Self {
        let r = corner_radius(island.h);
        let area = island.w * island.h - (4.0 - std::f32::consts::PI) * r * r;
        Self {
            island,
            capacity: (area * 0.88 / (SPACING * SPACING * 0.866)) as usize,
            pos: Vec::new(),
            vel: Vec::new(),
            inside: Vec::new(),
            time: 0.0,
            next_row: POUR_START,
            seed: 7,
        }
    }

    pub fn time(&self) -> f32 {
        self.time
    }

    pub fn advance_to(&mut self, t: f32) {
        while self.time + STEP <= t.min(LENGTH) {
            self.time += STEP;
            self.pour();
            self.step();
        }
    }

    fn random(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.seed >> 8) as f32 / (1 << 23) as f32 - 1.0
    }

    fn pour(&mut self) {
        while self.time >= self.next_row && self.pos.len() < self.capacity {
            let left = self.capacity - self.pos.len();
            // narrow tip and tail, like a real pour
            let row = STREAM
                .min(1 + self.pos.len() / 3)
                .min(1 + left / 8)
                .min(left);
            let drift = (self.time * 9.0).sin() * 1.2;
            for i in 0..row {
                let x = (i as f32 - (row - 1) as f32 / 2.0) * SPACING;
                let (a, b) = (self.random(), self.random());
                self.pos
                    .push((self.island.center_x() + x + drift + a * 0.5, -8.0 + b));
                self.vel.push((a * 14.0, POUR_SPEED + b * 25.0));
                self.inside.push(false);
            }
            self.next_row += SPACING / POUR_SPEED;
        }
    }

    fn step(&mut self) {
        let before = self.pos.clone();
        for (p, v) in self.pos.iter_mut().zip(&mut self.vel) {
            v.1 += GRAVITY * STEP;
            let speed = length(v.0, v.1);
            if speed > TOP_SPEED {
                *v = (v.0 * TOP_SPEED / speed, v.1 * TOP_SPEED / speed);
            }
            *p = (p.0 + v.0 * STEP, p.1 + v.1 * STEP);
        }
        let pairs = self.pairs();
        self.thicken(&pairs);
        self.push_apart(&pairs);
        self.keep_inside();
        for ((p, v), old) in self.pos.iter().zip(&mut self.vel).zip(before) {
            *v = ((p.0 - old.0) / STEP, (p.1 - old.1) / STEP);
        }
    }

    fn pairs(&self) -> Vec<(u16, u16, f32)> {
        let columns = (self.island.w / REACH) as usize + 3;
        let rows = ((self.island.y + self.island.h + 40.0) / REACH) as usize + 3;
        let cell = |p: Point| {
            let x = ((p.0 - self.island.x) / REACH + 1.0).clamp(0.0, (columns - 1) as f32);
            let y = ((p.1 + 40.0) / REACH).clamp(0.0, (rows - 1) as f32);
            y as usize * columns + x as usize
        };
        let mut starts = vec![0u16; columns * rows + 1];
        for &p in &self.pos {
            starts[cell(p) + 1] += 1;
        }
        for i in 1..starts.len() {
            starts[i] += starts[i - 1];
        }
        let mut next = starts.clone();
        let mut sorted = vec![0u16; self.pos.len()];
        for (i, &p) in self.pos.iter().enumerate() {
            let c = cell(p);
            sorted[next[c] as usize] = i as u16;
            next[c] += 1;
        }
        let members = |c: usize| &sorted[starts[c] as usize..starts[c + 1] as usize];
        let mut pairs = Vec::with_capacity(self.pos.len() * 9);
        let mut check = |i: u16, j: u16| {
            let (a, b) = (self.pos[i as usize], self.pos[j as usize]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let d2 = dx * dx + dy * dy;
            if d2 < REACH * REACH {
                pairs.push((i, j, d2.sqrt()));
            }
        };
        for c in 0..columns * rows {
            let own = members(c);
            for (n, &i) in own.iter().enumerate() {
                for &j in &own[n + 1..] {
                    check(i, j);
                }
                let (x, y) = (c % columns, c / columns);
                for (dx, dy) in [(1, 0), (-1, 1), (0, 1), (1, 1)] {
                    let x = x as i32 + dx;
                    if x < 0 || x >= columns as i32 || y + dy >= rows {
                        continue;
                    }
                    for &j in members((y + dy) * columns + x as usize) {
                        check(i, j);
                    }
                }
            }
        }
        pairs
    }

    fn thicken(&mut self, pairs: &[(u16, u16, f32)]) {
        for &(i, j, d) in pairs {
            let (i, j) = (i as usize, j as usize);
            let share = (THICK * STEP * (1.0 - d / REACH)).min(0.5);
            let (a, b) = (self.vel[i], self.vel[j]);
            let (dx, dy) = ((b.0 - a.0) * share * STEP, (b.1 - a.1) * share * STEP);
            self.pos[i].0 += dx;
            self.pos[i].1 += dy;
            self.pos[j].0 -= dx;
            self.pos[j].1 -= dy;
        }
    }

    fn push_apart(&mut self, pairs: &[(u16, u16, f32)]) {
        let mut dense = vec![(0.0f32, 0.0f32); self.pos.len()];
        for &(i, j, d) in pairs {
            let q = 1.0 - d / REACH;
            for k in [i, j] {
                dense[k as usize].0 += q * q;
                dense[k as usize].1 += q * q * q;
            }
        }
        for &(i, j, d) in pairs {
            let (i, j) = (i as usize, j as usize);
            let q = 1.0 - d / REACH;
            let push = STIFF * ((dense[i].0 - REST).max(-0.25) + (dense[j].0 - REST).max(-0.25));
            let near = STIFF_NEAR * (dense[i].1 + dense[j].1);
            let move_by = (STEP * STEP * (push * q + near * q * q) * 0.25).clamp(-0.4, 0.9);
            let (a, b) = (self.pos[i], self.pos[j]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            // d is stale by now, neighbours have already moved
            let d = length(dx, dy);
            let (nx, ny) = if d > 0.01 {
                (dx / d, dy / d)
            } else {
                (1.0, 0.0)
            };
            self.pos[i] = (a.0 - nx * move_by, a.1 - ny * move_by);
            self.pos[j] = (b.0 + nx * move_by, b.1 + ny * move_by);
        }
    }

    fn keep_inside(&mut self) {
        let gap = SPACING * 0.45;
        let island = self.island;
        let r = corner_radius(island.h);
        for (p, inside) in self.pos.iter_mut().zip(&mut self.inside) {
            if !*inside {
                *inside = p.1 > island.y + SPACING * 2.0;
                continue;
            }
            let cx = p.0.clamp(island.x + r, island.x + island.w - r);
            let cy = p.1.clamp(island.y + r, island.y + island.h - r);
            let (dx, dy) = (p.0 - cx, p.1 - cy);
            let d = length(dx, dy);
            if d > r - gap {
                *p = (cx + dx / d * (r - gap), cy + dy / d * (r - gap));
            }
        }
    }

    // soft blobs on a 1px grid, sharpened later at screen resolution
    fn field(&self) -> (usize, Vec<f32>, Vec<f32>) {
        let (w, h) = (
            self.island.w as usize + 3,
            (self.island.y + self.island.h) as usize + 3,
        );
        let (mut mass, mut rush) = (vec![0.0f32; w * h], vec![0.0f32; w * h]);
        for (p, v) in self.pos.iter().zip(&self.vel) {
            let (px, py) = (p.0 - self.island.x + 1.0, p.1 + 1.0);
            let speed = (length(v.0, v.1) / 600.0).min(1.0);
            let range = |c: f32, max: usize| {
                let from = (c - BLOB).ceil().max(0.0) as usize;
                let to = (c + BLOB).floor().min(max as f32 - 1.0);
                from..(to + 1.0).max(0.0) as usize
            };
            for y in range(py, h) {
                for x in range(px, w) {
                    let (dx, dy) = (x as f32 - px, y as f32 - py);
                    let k = 1.0 - (dx * dx + dy * dy) / (BLOB * BLOB);
                    if k > 0.0 {
                        mass[y * w + x] += k * k * k;
                        rush[y * w + x] += k * k * k * speed;
                    }
                }
            }
        }
        (w, mass, rush)
    }

    pub fn paint(&self, scale: f32, light: [f32; 3], deep: [f32; 3]) -> Picture {
        let island = self.island;
        let (stride, mass, rush) = self.field();
        let width = (island.w * scale).round() as usize;
        let height = ((island.y + island.h) * scale).round() as usize;
        let mut bgra = vec![0u8; width * height * 4];
        let falling = 1.0 - ease((self.time - FULL - 0.15) / 0.1);
        let filled = ease((self.time - FULL) / 0.35);
        let bright = glow(self.time) * 0.3;
        let r = corner_radius(island.h);
        for (row, line) in bgra.chunks_exact_mut(width * 4).enumerate() {
            let y = (row as f32 + 0.5) / scale;
            let above = y < island.y;
            let full = if above { 0.0 } else { filled };
            let reach = if above { 24.0 } else { island.w };
            let depth = ((y - island.y) / island.h).clamp(0.0, 1.0);
            let base: [f32; 3] = std::array::from_fn(|k| {
                let base = light[k] + (deep[k] - light[k]) * depth;
                base + (light[k] - base) * bright
            });
            let dy = y - y.clamp(island.y + r, island.y + island.h - r);
            let iy = (y + 1.0) as usize;
            let ty = y + 1.0 - iy as f32;
            for (column, pixel) in line.chunks_exact_mut(4).enumerate() {
                let x = (column as f32 + 0.5) / scale;
                if (x - island.w / 2.0).abs() > reach {
                    continue;
                }
                let ix = (x + 1.0) as usize;
                let tx = x + 1.0 - ix as f32;
                let at = iy * stride + ix;
                let corners = |f: &[f32]| (f[at], f[at + 1], f[at + stride], f[at + stride + 1]);
                let blend = |(a, b, c, d): (f32, f32, f32, f32)| {
                    (a + (b - a) * tx) * (1.0 - ty) + (c + (d - c) * tx) * ty
                };
                let (a, b, c, d) = corners(&mass);
                if full == 0.0 && a.max(b).max(c).max(d) < EDGE * 0.6 {
                    continue;
                }
                let dx = x - x.clamp(r, island.w - r);
                let wall = r - length(dx, dy);
                let mask = if above {
                    falling
                } else {
                    (wall * scale + 0.5).clamp(0.0, 1.0)
                };
                let m = blend((a, b, c, d));
                let slope = ((b - a + d - c) * 0.5, (c - a + d - b) * 0.5);
                let steep = length(slope.0, slope.1).max(0.03);
                let over = m - EDGE + full * 4.0;
                let alpha = (over / steep * scale + 0.5).clamp(0.0, 1.0) * mask;
                if alpha == 0.0 {
                    continue;
                }
                let open = if above { 1.0 } else { ease(wall / 6.0) };
                let rim = (1.0 - over / 1.6).clamp(0.0, 1.0) * open;
                let facing = (slope.1 / steep * 0.8 + slope.0 / steep * 0.4).clamp(0.0, 1.0);
                // fast water carries air
                let foam = (blend(corners(&rush)) / m.max(1.2) - 0.25).max(0.0) * (1.0 - full);
                let shade = 1.0 - 0.22 * (slope.0 * 0.9 - slope.1 * 0.5).clamp(-0.6, 0.6) * open;
                let white = rim * rim * (0.05 + 0.75 * facing) + foam * 0.2;
                for (k, base) in base.iter().enumerate() {
                    let base = (base * shade).min(1.0);
                    let value = base + (1.0 - base) * white.min(0.85);
                    pixel[2 - k] = (value * alpha * 255.0 + 0.5) as u8;
                }
                pixel[3] = (alpha * 255.0 + 0.5) as u8;
            }
        }
        Picture {
            width,
            height,
            bgra,
        }
    }
}

// much faster than hypot
fn length(x: f32, y: f32) -> f32 {
    (x * x + y * y).sqrt()
}

pub fn glow(t: f32) -> f32 {
    ease((t - FULL) / 0.35) * (1.0 - ease((t - LENGTH + 0.3) / 0.3))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ISLAND: Rect = Rect::new(75.0, 34.0, 250.0, 60.0);

    fn at(t: f32) -> Water {
        let mut water = Water::new(ISLAND);
        water.advance_to(t);
        water
    }

    fn reach(water: &Water) -> (f32, f32) {
        water
            .pos
            .iter()
            .fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.0), b.max(p.0)))
    }

    #[test]
    fn falls_before_it_spreads() {
        let (left, right) = reach(&at(POUR_START + 0.08));
        assert!(right - left < 24.0, "{left} {right}");
    }

    #[test]
    fn splits_to_both_ends() {
        let (left, right) = reach(&at(1.0));
        assert!(left < ISLAND.x + 12.0, "{left}");
        assert!(right > ISLAND.x + ISLAND.w - 12.0, "{right}");
        let water = at(1.0);
        let on_left = water.pos.iter().filter(|p| p.0 < ISLAND.center_x()).count();
        let share = on_left as f32 / water.pos.len() as f32;
        assert!((0.4..0.6).contains(&share), "{share}");
    }

    #[test]
    fn never_leaks() {
        for t in [0.6, 1.0, 1.5, 2.0, 2.9] {
            for p in at(t).pos {
                assert!(p.0 > ISLAND.x && p.0 < ISLAND.x + ISLAND.w, "{t} {p:?}");
                assert!(p.1 < ISLAND.y + ISLAND.h, "{t} {p:?}");
            }
        }
    }

    #[test]
    fn ends_up_full_and_calm() {
        let water = at(2.2);
        let picture = water.paint(1.0, [0.0, 1.0, 0.0], [0.0, 0.5, 0.0]);
        let middle = (ISLAND.y as usize + 1..picture.height - 1)
            .all(|y| picture.bgra[(y * picture.width + picture.width / 2) * 4 + 3] == 255);
        assert!(middle);
        let speed =
            water.vel.iter().map(|v| length(v.0, v.1)).sum::<f32>() / water.vel.len() as f32;
        assert!(speed < 120.0, "{speed}");
    }
}

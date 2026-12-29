// new year's day on the home page: a lantern street, and fireworks over it
use std::f32::consts::TAU;

use super::*;

// seconds for the whole show to come round again
const ROUND: f64 = 4.2;
// shares of a round: the climb, then the burst
const CLIMB: f32 = 0.30;
const BURST: f32 = 0.55;
const STREAKS: u32 = 96;

struct Shot {
    // across the pill, and up from its bottom edge
    across: f32,
    up: f32,
    reach: f32,
    start: f32,
    // how much of the way the tail covers
    tail: f32,
    // 0 flies straight, anything else wriggles like a snake
    wriggle: f32,
    tints: [Color; 3],
}

const AMBER: Color = [1.0, 0.59, 0.2, 1.0];
const ROSE: Color = [1.0, 0.25, 0.37, 1.0];
const BLUE: Color = [0.39, 0.45, 1.0, 1.0];
const GOLDEN: Color = [1.0, 0.82, 0.38, 1.0];
const VIOLET: Color = [0.88, 0.38, 1.0, 1.0];
const HEART: Color = [1.0, 0.88, 0.72, 1.0];
const GREETING: Color = [1.0, 0.84, 0.43, 1.0];

#[rustfmt::skip]
const SHOTS: [Shot; 5] = [
    Shot { across: 0.50, up: 88.0, reach: 42.0, start: 0.00, tail: 1.0, wriggle: 14.0, tints: [AMBER, ROSE, BLUE] },
    Shot { across: 0.38, up: 74.0, reach: 34.0, start: 0.30, tail: 0.3, wriggle: 0.0, tints: [ROSE, VIOLET, GOLDEN] },
    Shot { across: 0.60, up: 104.0, reach: 32.0, start: 0.46, tail: 1.0, wriggle: 12.0, tints: [BLUE, VIOLET, AMBER] },
    Shot { across: 0.46, up: 66.0, reach: 28.0, start: 0.66, tail: 0.3, wriggle: 0.0, tints: [GOLDEN, AMBER, ROSE] },
    Shot { across: 0.54, up: 118.0, reach: 30.0, start: 0.80, tail: 1.0, wriggle: 0.0, tints: [GOLDEN, ROSE, BLUE] },
];

impl Renderer {
    // a jpeg and its mask, like the winter picture
    pub(super) fn new_year_banner(&self) -> Result<ID2D1Bitmap> {
        let colours = include_bytes!("../../assets/newyear.jpg");
        let mask = include_bytes!("../../assets/newyear-mask.png");
        let (w, h, mut pixels) = self.canvas.decode(colours, f32::MAX)?;
        let (_, _, mask) = self.canvas.decode(mask, f32::MAX)?;
        for (pixel, mask) in pixels.chunks_exact_mut(4).zip(mask.chunks_exact(4)) {
            let seen = u16::from(mask[0]);
            for part in pixel {
                *part = (u16::from(*part) * seen / 255) as u8;
            }
        }
        self.canvas.bitmap(w, h, &pixels)
    }

    pub(super) fn new_year(&self, f: &Frame, pill: Rect, radius: f32) -> Result<()> {
        let o = ease((f.winter - 0.4) / 0.6);
        if o <= 0.0 || !f.model.new_year_picture() {
            return Ok(());
        }
        let Some(picture) = self.newyear.as_ref() else {
            return Ok(());
        };
        let size = unsafe { picture.GetSize() };
        let h = pill.w * size.height / size.width;
        let area = Rect::new(pill.x, pill.y + pill.h - h, pill.w, h);
        self.inside(pill, radius, || {
            // behind the picture: they rise from behind the roofs and trees
            for (i, shot) in SHOTS.iter().enumerate() {
                self.shot(f, pill, i as u32, shot, o)?;
            }
            unsafe {
                self.canvas.target.DrawBitmap(
                    picture,
                    Some(&rect(area)),
                    o,
                    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                    None,
                );
            }
            let words = format!("Happy New Year {}!", f.model.today.year);
            let line = Rect::new(pill.x, pill.y + pill.h - 28.0, pill.w, 22.0);
            let dark = Rect::new(line.x + 1.0, line.y + 1.0, line.w, line.h);
            self.text(&words, dark, 17.0, BOLD, CENTER, [0.05, 0.03, 0.12, 1.0], o)?;
            self.text(&words, line, 17.0, BOLD, CENTER, GREETING, o)
        })
    }

    fn shot(&self, f: &Frame, pill: Rect, i: u32, shot: &Shot, o: f32) -> Result<()> {
        let q = (f.now / ROUND - f64::from(shot.start)).rem_euclid(1.0) as f32;
        let x = pill.x + pill.w * shot.across;
        let ground = pill.y + pill.h - 45.0;
        let peak = pill.y + pill.h - shot.up;

        // the way up: a thin tail, straight or wriggling
        let head = q / CLIMB;
        if head < 1.0 + shot.tail {
            let along = |s: f32| {
                let climbed = 1.0 - (1.0 - s) * (1.0 - s);
                let sway = (s * 14.0 + i as f32 * 2.0).sin() * shot.wriggle * (1.0 - s * 0.7);
                point(x + sway, ground + (peak - ground) * climbed)
            };
            for k in 0..24 {
                let from = head - shot.tail * k as f32 / 24.0;
                let to = head - shot.tail * (k + 1) as f32 / 24.0;
                if from > 1.0 || to < 0.0 {
                    continue;
                }
                let near = 1.0 - k as f32 / 24.0;
                let brush = self.brush(shot.tints[0], o * near)?;
                self.stroke(&[along(from), along(to)], 0.4 + 1.4 * near, &brush)?;
            }
        }

        let t = (q - CLIMB) / BURST;
        if !(0.0..1.0).contains(&t) {
            return Ok(());
        }
        let out = 1.0 - (-4.0 * t).exp();
        let fade = o * (1.0 - t.powf(2.2));
        let drop = 17.0 * t * t;
        for k in 0..STREAKS {
            let seed = i * 1000 + k;
            let (sin, cos) = (random(seed) * TAU).sin_cos();
            let far = shot.reach * (0.15 + 0.85 * random(seed + 500)).sqrt() * out;
            let at = |share: f32| {
                let r = far * share;
                point(x + cos * r, peak + sin * r + drop * share)
            };
            let inner = 0.25 + 0.7 * t;
            let middle = (inner + 1.0) / 2.0;
            let tint = shot.tints[(k % 3) as usize];
            let dim = self.brush(tint, fade * 0.55)?;
            self.stroke(&[at(inner), at(middle)], 0.6, &dim)?;
            let bright = self.brush(tint, fade)?;
            self.stroke(&[at(middle), at(1.0)], 1.0, &bright)?;
        }
        // the white hot middle
        let core = 1.0 - t * 2.2;
        if core > 0.0 {
            let wide = shot.reach * 0.3 * (0.5 + out);
            for (share, strength) in [(1.0, 0.18), (0.65, 0.3), (0.35, 0.8)] {
                let r = wide * share;
                let disc = Rect::new(x - r, peak - r, r * 2.0, r * 2.0);
                self.fill(disc, r, HEART, o * core * strength)?;
            }
        }
        Ok(())
    }
}

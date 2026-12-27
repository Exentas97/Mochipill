use super::*;

const FLAKE: Color = [0.93, 0.97, 1.0, 1.0];
const ICE: Color = [0.66, 0.86, 1.0, 1.0];

impl Renderer {
    pub(super) fn update_corner(&mut self, f: &Frame) -> Result<()> {
        let season = f.season.filter(|_| f.corner > 0.0);
        if season != self.corner.as_ref().map(|(season, _)| *season) {
            self.corner = match season {
                Some(season) => Some((season, self.paint_corner(season)?)),
                None => None,
            };
        }
        Ok(())
    }

    pub(super) fn paint_corner(&self, season: Season) -> Result<ID2D1Bitmap> {
        let strokes = match season {
            Season::Christmas => fir::strokes(),
            Season::NewYear => firework::strokes(),
            Season::Eid => {
                // twice as fine, because it turns
                let side = 2.0 * moon::REACH * moon::RADIUS * self.scale * 2.0;
                let side = side.ceil() as u32;
                return self.canvas.bitmap(side, side, &moon::paint(side as usize));
            }
        };
        let size = D2D_SIZE_F {
            width: corner::WIDE + corner::SPARE,
            height: corner::TALL + corner::SPARE,
        };
        let at = |(x, y): (f32, f32)| point(x + corner::SPARE, y + corner::SPARE);
        self.canvas.picture(size, |target| {
            for s in strokes {
                unsafe {
                    let brush = target.CreateSolidColorBrush(&color(s.tint, 1.0), None)?;
                    target.DrawLine(at(s.from), at(s.to), &brush, s.width, &self.canvas.round);
                }
            }
            Ok(())
        })
    }

    // snow piled on a small pill, icicles under it, and weather around them
    pub(super) fn frost(&self, f: &Frame, pill: Rect, radius: f32) -> Result<()> {
        if f.view == View::Game || !f.model.frosty() {
            return Ok(());
        }
        // the snow on a big pill is the small one zoomed, drawn on top of it
        // and without ice, so it has to sit outside the clip of the page
        self.big_snow(f, pill, radius)?;
        // gone as soon as it starts to open
        let o = f.opacity * (1.0 - f.open * 4.0).max(0.0);
        if o <= 0.0 {
            return Ok(());
        }
        // ice forms only once enough snow has settled on the pill
        let ice_level = ease((self.heap.settled() - 0.05) / 0.25);
        if ice_level > 0.0 {
            let rim = Rect::new(pill.x + 0.7, pill.y + 0.7, pill.w - 1.4, pill.h - 1.4);
            unsafe {
                self.canvas.target.DrawRoundedRectangle(
                    &rounded(rim, radius - 0.7),
                    &self.brush(ICE, 0.55 * o * ice_level)?,
                    1.2,
                    None,
                );
            }
        }
        self.heap(f, pill, radius, o, 1.0)?;

        let bottom = pill.y + pill.h - 1.0;
        if ice_level > 0.0 {
            let ice = self.brush(ICE, 0.9 * o * ice_level)?;
            for (at, long) in frost::ICICLES {
                let x = pill.x + pill.w * at;
                let icicle = [
                    point(x - 2.0, bottom),
                    point(x + 2.0, bottom),
                    point(x, bottom + long),
                ];
                self.soft_polygon(&icicle, &ice, 0.6)?;
            }
        }
        // frost caught low in the two ends, not over the cover of a song or a logo
        let ends = [(0.07, 0.70, 1.2), (0.12, 0.86, 0.8), (0.93, 0.74, 1.0)];
        for (x, y, size) in ends.into_iter().filter(|_| f.view == View::Clock) {
            let at = (pill.x + pill.w * x, pill.y + pill.h * y);
            let r = Rect::new(at.0 - size, at.1 - size, size * 2.0, size * 2.0);
            self.fill(r, size, FLAKE, 0.8 * o)?;
        }
        self.snowfall(pill, o, ice_level)
    }

    // the same snow as on the small pill, zoomed with the big one, without ice
    pub(super) fn big_snow(&self, f: &Frame, pill: Rect, radius: f32) -> Result<()> {
        if !f.model.frosty() || layout::is_small(f.big) {
            return Ok(());
        }
        // it stays while pages swap by the tabs, so it follows the pill's size
        let o = ease((f.height - 70.0) / 30.0);
        if o <= 0.0 {
            return Ok(());
        }
        let zoom = (pill.w / layout::USUAL.clock).clamp(1.0, 3.5);
        // the pile grows with the pill, as far as the room above it allows
        let grow = zoom.min((pill.y - 0.5) / 9.6);
        // only the snow on top, nothing falls inside or below the big pill
        self.heap(f, pill, radius, o, grow)
    }

    // falls inside a small pill, behind the words so they stay easy to read
    pub(super) fn snow_inside(&self, f: &Frame, pill: Rect, radius: f32) -> Result<()> {
        // speed, size and strength, from far away to close by
        const DEPTHS: [(f32, f32, f32); 3] =
            [(0.13, 0.55, 0.3), (0.2, 0.85, 0.5), (0.29, 1.25, 0.8)];
        let o = f.opacity * (1.0 - f.open * 4.0).max(0.0);
        if o <= 0.0 || f.view == View::Game || !f.model.frosty() {
            return Ok(());
        }
        self.inside(pill, radius, || {
            for (depth, (speed, size, strength)) in DEPTHS.into_iter().enumerate() {
                let brush = self.brush(FLAKE, strength * o)?;
                for i in 0..6 {
                    let seed = 300 + 40 * depth as u32 + i;
                    let t = self.turn(speed + 0.05 * random(seed), random(seed + 200));
                    let sway = (t * 7.0 + i as f32 * 2.0).sin() * 1.6 * size;
                    let x = pill.x + pill.w * (i as f32 + random(seed + 400)) / 6.0 + sway;
                    // in and out of sight before it starts over
                    let y = pill.y - 2.0 + (pill.h + 4.0) * t;
                    self.speck((x, y), size, &brush);
                }
            }
            Ok(())
        })
    }

    // the winter picture, with the small pill's snow falling over it and nowhere else
    #[cfg(windows)]
    pub(super) fn winter(&self, f: &Frame, p: Rect) -> Result<()> {
        // where the painting is inside the file, as shares of its size
        const LEFT: f32 = 6.0 / 1672.0;
        const RIGHT: f32 = 1670.0 / 1672.0;
        const HIGH: f32 = 263.0 / 941.0;
        const LOW: f32 = 925.0 / 941.0;
        // speed, size and strength, the same as on the small pill
        const DEPTHS: [(f32, f32, f32); 3] =
            [(0.13, 0.55, 0.3), (0.2, 0.85, 0.5), (0.29, 1.25, 0.8)];
        let Some(picture) = &self.winter else {
            return Ok(());
        };
        let o = f.opacity * arrive(f.open, LAST.0, LAST.1);
        // edge to edge, so it is part of the card
        let w = p.w;
        let h = w * (662.0 / 1664.0);
        let area = Rect::new(p.x, p.y + p.h - h - 7.0, w, h);
        let size = unsafe { picture.GetSize() };
        let from = D2D_RECT_F {
            left: size.width * LEFT,
            top: size.height * HIGH,
            right: size.width * RIGHT,
            bottom: size.height * LOW,
        };
        // cut along the round corners, so nothing hangs outside the card
        let pill = layout::pill(f.top, f.width, f.height);
        let snow = [
            (0.0, [0.49, 0.64, 0.98, 1.0]),
            (1.0, [0.31, 0.45, 0.85, 1.0]),
        ];
        let base = pill.y + pill.h - 16.0;
        let down = (point(0.0, base), point(0.0, pill.y + pill.h));
        self.inside(pill, layout::corner_radius(pill.h), || {
            // snow right down to the edge, under the picture's own
            let ground = Rect::new(pill.x, base, pill.w, 16.0);
            self.fill_with(ground, 0.0, &self.fade_between(&snow, down, o)?);
            // a drift up each side
            for (in_from, up, r) in [(0.0, 30.0, 11.0), (8.0, 18.0, 12.0), (20.0, 10.0, 11.0)] {
                for x in [pill.x + in_from, pill.x + pill.w - in_from] {
                    let y = pill.y + pill.h - up;
                    let drift = Rect::new(x - r, y - r, r * 2.0, r * 2.0);
                    self.fill(drift, r, snow[0].1, o)?;
                }
            }
            unsafe {
                self.canvas.target.DrawBitmap(
                    picture,
                    Some(&rect(area)),
                    o,
                    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                    Some(&from),
                );
            }
            Ok(())
        })?;
        for (depth, (speed, size, strength)) in DEPTHS.into_iter().enumerate() {
            let brush = self.brush(FLAKE, 1.0)?;
            for i in 0..10 {
                let seed = 500 + 40 * depth as u32 + i;
                // the fall is longer than in the pill, so it takes more time
                let t = self.turn(0.7 * (speed + 0.05 * random(seed)), random(seed + 200));
                let sway = (t * 14.0 + i as f32 * 2.0).sin() * 2.5 * size;
                let x = area.x + area.w * (i as f32 + random(seed + 400)) / 10.0 + sway;
                // starts under the words
                let y = area.y + area.h - 80.0 + 74.0 * t;
                let seen = (t * 6.0).min((1.0 - t) * 6.0).min(1.0);
                unsafe { brush.SetOpacity(strength * o * seen) };
                self.speck((x, y), size, &brush);
            }
        }
        Ok(())
    }

    // cold blue glass behind the home page, with a little snow in the air
    pub(super) fn winter_glass(&self, f: &Frame, pill: Rect, radius: f32) -> Result<()> {
        let o = f.opacity * self.frozen.get();
        if o <= 0.0 {
            return Ok(());
        }
        let shades = [
            (0.0, [0.07, 0.12, 0.24, 1.0]),
            (0.6, [0.04, 0.08, 0.18, 1.0]),
            (1.0, [0.12, 0.22, 0.40, 1.0]),
        ];
        let down = (point(0.0, pill.y), point(0.0, pill.y + pill.h));
        // a bit of the glass theme still shows through
        let solid = o * (1.0 - 0.36 * f.glass);
        self.fill_with(pill, radius, &self.fade_between(&shades, down, solid)?);
        self.inside(pill, radius, || {
            let flakes = self.brush(FLAKE, 1.0)?;
            for i in 0..16 {
                let t = self.turn(0.05 + 0.04 * random(i + 1100), random(i + 1200));
                let x = pill.x + pill.w * random(i + 1300) + (t * 9.0 + i as f32).sin() * 4.0;
                unsafe { flakes.SetOpacity(0.3 * o * (t * 6.0).min(1.0) * (1.0 - t)) };
                self.speck((x, pill.y + pill.h * t), 0.6 + random(i + 1400), &flakes);
            }
            Ok(())
        })
    }

    // from 0 to 1 again and again
    fn turn(&self, speed: f32, from: f32) -> f32 {
        (self.now * f64::from(speed) + f64::from(from)).fract() as f32
    }

    fn speck(&self, (x, y): (f32, f32), size: f32, brush: &ID2D1SolidColorBrush) {
        let spot = D2D1_ELLIPSE {
            point: point(x, y),
            radiusX: size,
            radiusY: size,
        };
        unsafe { self.canvas.target.FillEllipse(&spot, brush) };
    }

    // what falls on past the pill, and drips from the ice
    fn snowfall(&self, pill: Rect, o: f32, ice_level: f32) -> Result<()> {
        let bottom = pill.y + pill.h;
        let flakes = self.brush(FLAKE, 1.0)?;
        for i in 0..8 {
            let t = self.turn(0.22 + 0.16 * random(i + 700), random(i + 800));
            let sway = (t * 6.0 + i as f32).sin() * 4.0;
            let x = pill.x + 8.0 + (pill.w - 16.0) * random(i + 900) + sway;
            unsafe { flakes.SetOpacity(0.9 * o * (t * 6.0).min(1.0) * (1.0 - t)) };
            let size = 0.7 + 0.8 * random(i + 950);
            self.speck((x, bottom + 26.0 * t), size, &flakes);
        }
        if ice_level <= 0.0 {
            return Ok(());
        }
        // drops gather at the tip of an icicle, then let go
        let drops = self.brush(ICE, 1.0)?;
        for (i, (at, long)) in frost::ICICLES.into_iter().enumerate().skip(1).step_by(2) {
            let t = self.turn(0.4, i as f32 * 0.29);
            let grown = (t / 0.6).min(1.0);
            let fallen = ((t - 0.6) / 0.4).max(0.0);
            unsafe { drops.SetOpacity(o * ice_level * grown * (1.0 - fallen)) };
            let y = bottom - 1.0 + long + 18.0 * fallen * fallen;
            self.speck((pill.x + pill.w * at, y), 0.6 + 1.2 * grown, &drops);
        }
        Ok(())
    }

    // the snow lying on the pill, following its round ends
    fn heap(&self, f: &Frame, pill: Rect, radius: f32, o: f32, grow: f32) -> Result<()> {
        const WHITE: Color = [0.97, 0.985, 1.0, 1.0];
        const SOFT_BLUE: Color = [0.76, 0.86, 0.97, 1.0];
        const SHADE: Color = [0.64, 0.78, 0.95, 1.0];
        const POINTS: usize = 72;
        // it would slide off where the ends get steep
        let start = 0.2 * radius;
        let spots: Vec<_> = (0..POINTS)
            .map(|i| {
                // close together at the ends, where it bends
                let turn = i as f32 / (POINTS - 1) as f32 * std::f32::consts::PI;
                let x = start + (pill.w - 2.0 * start) * (1.0 - turn.cos()) / 2.0;
                let end = x.min(pill.w - x);
                let near = end.min(radius);
                let drop = radius - (radius * radius - (radius - near).powi(2)).max(0.0).sqrt();
                let thick = ease((end - start) / radius);
                let high = self.heap.height_at(x / pill.w) * thick * grow;
                (pill.x + x, pill.y + drop + 0.6, high)
            })
            .collect();
        if spots.iter().any(|spot| spot.2 > 0.3) {
            let top = spots.iter().map(|&(x, y, high)| point(x, y - high));
            let under = spots.iter().rev().map(|&(x, y, _)| point(x, y));
            let shape = self
                .canvas
                .path(&top.chain(under).collect::<Vec<_>>(), true)?;
            // white on top, and bluer where it lies on the glass
            let (high, low) = (8.5 * grow, 1.0 + 0.3 * radius);
            let glass = high / (high + low);
            let shades = [
                (0.0, WHITE),
                (0.45 * glass, WHITE),
                (glass, SOFT_BLUE),
                (1.0, SHADE),
            ];
            let down = (point(0.0, pill.y - high), point(0.0, pill.y + low));
            let snow = self.fade_between(&shades, down, o)?;
            unsafe {
                let target = &self.canvas.target;
                target.FillGeometry(&shape, &snow, None);
                target.DrawGeometry(&shape, &snow, 0.8, &self.canvas.round);
            }
        }
        // what was just swept off flies and falls
        for i in (0..frost::COLUMNS).step_by(2) {
            let Some(age) = self.heap.falling(i, f.now) else {
                continue;
            };
            let side = random(i as u32 + 1200) * 2.0 - 1.0;
            let x = pill.x + pill.w * frost::place(i) + side * 12.0 * age;
            let y = pill.y - 6.0 * (1.0 - age) + 22.0 * age * age;
            let size = 1.0 + random(i as u32 + 1300);
            self.speck((x, y), size, &self.brush(FLAKE, o * (1.0 - age))?);
        }
        Ok(())
    }

    // grows with the corner of the pill
    pub(super) fn corner(&self, f: &Frame, pill: Rect, radius: f32) -> Result<()> {
        let Some((season, painted)) = self.corner.as_ref().filter(|_| f.corner > 0.0) else {
            return Ok(());
        };
        let full = layout::corner_radius(f32::MAX);
        let size = f.corner_size * radius / full;
        // measured from the right corner, so across goes left
        let turned = |(x, y): (f32, f32), wide: f32, tall: f32, turn: f32| {
            let (sin, cos) = turn.sin_cos();
            Matrix3x2 {
                M11: wide * cos,
                M12: tall * sin,
                M21: -wide * sin,
                M22: tall * cos,
                M31: pill.x + pill.w - x,
                M32: pill.y + y,
            }
        };
        let spare = corner::SPARE;
        let whole = Rect::new(-spare, -spare, corner::WIDE + spare, corner::TALL + spare);
        let (turned, whole) = match season {
            Season::Christmas => {
                let sway = fir::sway(f.now, f.open);
                (turned((0.0, 0.0), -size, size, sway), whole)
            }
            Season::NewYear => (turned((0.0, 0.0), -size, size, 0.0), whole),
            Season::Eid => {
                let moon = moon::place(radius, full, f.corner_size);
                let reach = moon.radius * moon::REACH;
                let whole = Rect::new(-reach, -reach, reach * 2.0, reach * 2.0);
                (turned(moon.at, 1.0, 1.0, moon.turn), whole)
            }
        };
        self.layer(pill, radius, f.corner, || {
            let mut before = Matrix3x2::default();
            unsafe {
                self.canvas.target.GetTransform(&mut before);
                self.canvas.target.SetTransform(&turned);
                self.canvas.target.DrawBitmap(
                    painted,
                    Some(&rect(whole)),
                    1.0,
                    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                    None,
                );
            }
            let light = |(at, size, shine)| self.small_light(at, size, shine);
            let drawn = match season {
                Season::Christmas => fir::lights(f.now, f.open).try_for_each(light),
                Season::NewYear => firework::sparks(f.now, f.open).try_for_each(light),
                Season::Eid => Ok(()),
            };
            unsafe { self.canvas.target.SetTransform(&before) };
            drawn
        })
    }

    pub(super) fn small_light(&self, (x, y): (f32, f32), size: f32, shine: f32) -> Result<()> {
        let stop = |position, tint| D2D1_GRADIENT_STOP {
            position,
            color: color(tint, shine),
        };
        let radius = 11.0 * size;
        unsafe {
            let stops = self.canvas.target.CreateGradientStopCollection(
                &[
                    stop(0.0, [1.0, 0.97, 0.88, 1.0]),
                    stop(0.09, [1.0, 0.90, 0.68, 1.0]),
                    stop(0.17, [1.0, 0.72, 0.36, 0.50]),
                    stop(0.45, [1.0, 0.58, 0.22, 0.14]),
                    stop(1.0, [1.0, 0.50, 0.16, 0.0]),
                ],
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            )?;
            let round = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                center: point(x, y),
                gradientOriginOffset: point(0.0, 0.0),
                radiusX: radius,
                radiusY: radius,
            };
            let brush = self
                .canvas
                .target
                .CreateRadialGradientBrush(&round, None, &stops)?;
            let spot = D2D1_ELLIPSE {
                point: point(x, y),
                radiusX: radius,
                radiusY: radius,
            };
            self.canvas.target.FillEllipse(&spot, &brush);
        }
        Ok(())
    }
}

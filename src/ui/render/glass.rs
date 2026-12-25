use super::*;

impl Renderer {
    // dark polished glass, lit from inside by the time of day
    pub(super) fn surface(&self, f: &Frame, pill: Rect, radius: f32) -> Result<()> {
        let o = 1.0 - 0.36 * f.glass;
        let shades = [
            (0.0, [0.082, 0.082, 0.108, 1.0]),
            (0.4, [0.040, 0.040, 0.056, 1.0]),
            (1.0, [0.016, 0.016, 0.024, 1.0]),
        ];
        let down = (point(0.0, pill.y), point(0.0, pill.y + pill.h));
        self.fill_with(pill, radius, &self.fade_between(&shades, down, o)?);

        // the colours of the album take over
        let o = o * (1.0 - 0.85 * f.art_opacity);
        let (above, below) = light::at(f.model.daylight);
        let wide = pill.w.max(150.0);
        let tall = pill.h.max(56.0);
        for ([r, g, b], (x, y), (rx, ry), strength) in [
            (above, (0.10, -0.12), (0.85 * wide, 1.05 * tall), 0.42),
            (below, (0.98, 1.10), (0.70 * wide, 0.85 * tall), 0.30),
        ] {
            let at = point(pill.x + pill.w * x, pill.y + pill.h * y);
            let shades = [
                (0.0, [r, g, b, strength]),
                (0.35, [r, g, b, strength * 0.52]),
                (0.7, [r, g, b, strength * 0.12]),
                (1.0, [r, g, b, 0.0]),
            ];
            self.fill_with(pill, radius, &self.fade_around(&shades, at, (rx, ry), o)?);
        }
        let Some(grain) = &self.grain else {
            return Ok(());
        };
        unsafe {
            let brush = self.canvas.target.CreateBitmapBrush(
                grain,
                Some(&D2D1_BITMAP_BRUSH_PROPERTIES {
                    extendModeX: D2D1_EXTEND_MODE_WRAP,
                    extendModeY: D2D1_EXTEND_MODE_WRAP,
                    interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                }),
                Some(&D2D1_BRUSH_PROPERTIES {
                    opacity: o,
                    transform: Matrix3x2 {
                        M11: 1.0 / self.scale,
                        M22: 1.0 / self.scale,
                        ..Default::default()
                    },
                }),
            )?;
            self.canvas
                .target
                .FillRoundedRectangle(&rounded(pill, radius), &brush);
        }
        Ok(())
    }

    pub(super) fn fill_with(&self, r: Rect, radius: f32, brush: &ID2D1Brush) {
        unsafe {
            self.canvas
                .target
                .FillRoundedRectangle(&rounded(r, radius), brush)
        };
    }

    pub(super) fn stops(&self, shades: &[(f32, Color)]) -> Result<ID2D1GradientStopCollection> {
        let key = shades
            .iter()
            .flat_map(|(position, [r, g, b, a])| [position, r, g, b, a].map(|v| v.to_bits()))
            .collect();
        let mut kept = self.gradients.borrow_mut();
        if let Some(stops) = kept.get(&key) {
            return Ok(stops.clone());
        }
        if kept.len() >= 96 {
            kept.clear();
        }
        let list: Vec<_> = shades
            .iter()
            .map(|(position, tint)| D2D1_GRADIENT_STOP {
                position: *position,
                color: color(*tint, 1.0),
            })
            .collect();
        let stops = unsafe {
            self.canvas.target.CreateGradientStopCollection(
                &list,
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            )?
        };
        kept.insert(key, stops.clone());
        Ok(stops)
    }

    pub(super) fn fade_between(
        &self,
        shades: &[(f32, Color)],
        (from, to): (D2D_POINT_2F, D2D_POINT_2F),
        opacity: f32,
    ) -> Result<ID2D1Brush> {
        let ends = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
            startPoint: from,
            endPoint: to,
        };
        let stops = self.stops(shades)?;
        let brush = unsafe {
            self.canvas.target.CreateLinearGradientBrush(
                &ends,
                Some(&see_through(opacity)),
                &stops,
            )?
        };
        Ok(brush.into())
    }

    pub(super) fn fade_around(
        &self,
        shades: &[(f32, Color)],
        middle: D2D_POINT_2F,
        (wide, tall): (f32, f32),
        opacity: f32,
    ) -> Result<ID2D1Brush> {
        let round = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
            center: middle,
            gradientOriginOffset: point(0.0, 0.0),
            radiusX: wide,
            radiusY: tall,
        };
        let stops = self.stops(shades)?;
        let brush = unsafe {
            self.canvas.target.CreateRadialGradientBrush(
                &round,
                Some(&see_through(opacity)),
                &stops,
            )?
        };
        Ok(brush.into())
    }

    // a piece of glass on the glass, with its own bright upper edge
    pub(super) fn pane(
        &self,
        r: Rect,
        radius: f32,
        light: f32,
        tint: Color,
        opacity: f32,
    ) -> Result<()> {
        if opacity <= 0.0 {
            return Ok(());
        }
        let [red, green, blue, _] = tint;
        let shade = |alpha: f32| [red, green, blue, alpha];
        let down = (point(0.0, r.y), point(0.0, r.y + r.h));
        let body = [(0.0, shade(light)), (1.0, shade(light * 0.40))];
        self.fill_with(r, radius, &self.fade_between(&body, down, opacity)?);
        let rim = [(0.0, shade(light * 1.7)), (0.6, shade(light * 0.35))];
        let rim = self.fade_between(&rim, down, opacity)?;
        let edge = Rect::new(r.x + 0.5, r.y + 0.5, r.w - 1.0, r.h - 1.0);
        unsafe {
            self.canvas
                .target
                .DrawRoundedRectangle(&rounded(edge, radius - 0.5), &rim, 1.0, None);
        }
        Ok(())
    }

    // light falling on the glass from above
    pub(super) fn sheen(&self, pill: Rect, radius: f32, glass: f32) -> Result<()> {
        if glass <= 0.0 {
            return Ok(());
        }
        let shades = [(0.0, 0.17), (0.45, 0.04), (1.0, 0.09)];
        let shades = shades.map(|(at, alpha)| (at, [1.0, 1.0, 1.0, alpha]));
        let down = (point(0.0, pill.y), point(0.0, pill.y + pill.h));
        self.fill_with(pill, radius, &self.fade_between(&shades, down, glass)?);
        Ok(())
    }

    // a cut edge: bright where the light from above meets it
    pub(super) fn hairline(&self, pill: Rect, radius: f32, glass: f32) -> Result<()> {
        let edge = Rect::new(pill.x + 0.5, pill.y + 0.5, pill.w - 1.0, pill.h - 1.0);
        let white = |alpha: f32| [1.0, 1.0, 1.0, alpha + 0.16 * glass];
        let down = (point(0.0, pill.y), point(0.0, pill.y + pill.h));
        let rim = [(0.0, white(0.26)), (0.35, white(0.10)), (1.0, white(0.17))];
        let rim = self.fade_between(&rim, down, 1.0)?;
        let [r, g, b, _] = CHAMPAGNE;
        let glint = [(0.0, [r, g, b, 0.85]), (1.0, [r, g, b, 0.0])];
        let at = point(pill.x + pill.w * 0.30, pill.y);
        let glint = self.fade_around(&glint, at, (pill.w * 0.34, pill.h * 0.5), 1.0)?;
        let edge = rounded(edge, radius - 0.5);
        unsafe {
            self.canvas
                .target
                .DrawRoundedRectangle(&edge, &rim, 1.0, None);
            self.canvas
                .target
                .DrawRoundedRectangle(&edge, &glint, 1.0, None);
        }
        Ok(())
    }

    // colours that slowly go around the pill
    pub(super) fn moving_edge(&self, f: &Frame, pill: Rect, radius: f32) -> Result<()> {
        const TURN: f64 = 9.0;
        if f.colours <= 0.0 {
            return Ok(());
        }
        let first = self.accent(f.now, [0.62, 0.47, 1.0]);
        let stop = |position, [r, g, b]: [f32; 3]| D2D1_GRADIENT_STOP {
            position,
            color: color([r, g, b, 0.95], f.colours),
        };
        let angle = (f.now / TURN).fract() as f32 * std::f32::consts::TAU;
        // the ends stay on an ellipse around the pill, so it turns evenly
        let (x, y) = (angle.cos() * pill.w / 2.0, angle.sin() * pill.h / 2.0);
        let middle = (pill.center_x(), pill.y + pill.h / 2.0);
        let edge = Rect::new(pill.x + 0.7, pill.y + 0.7, pill.w - 1.4, pill.h - 1.4);
        unsafe {
            let stops = self.canvas.target.CreateGradientStopCollection(
                &[
                    stop(0.0, first),
                    stop(0.5, [1.0, 0.45, 0.68]),
                    stop(1.0, [0.30, 0.78, 1.0]),
                ],
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            )?;
            let ends = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                startPoint: point(middle.0 - x, middle.1 - y),
                endPoint: point(middle.0 + x, middle.1 + y),
            };
            let brush = self
                .canvas
                .target
                .CreateLinearGradientBrush(&ends, None, &stops)?;
            self.canvas.target.DrawRoundedRectangle(
                &rounded(edge, radius - 0.7),
                &brush,
                1.4,
                None,
            );
        }
        Ok(())
    }

    pub(super) fn glow(&self, f: &Frame, pill: Rect, radius: f32) -> Result<()> {
        let [r, g, b] = self.accent(f.now, [0.0; 3]);
        if f.art_opacity == 0.0 || [r, g, b] == [0.0; 3] {
            return Ok(());
        }
        let grown = ((f.cover.w - 24.0) / 42.0).clamp(0.0, 1.0);
        let between = |small: f32, large: f32| small + (large - small) * grown;
        let (rx, ry) = (between(90.0, 250.0), between(60.0, 190.0));
        let strength = between(0.55, 1.0);
        let shades = [(0.0, 0.44), (0.24, 0.25), (0.5, 0.10), (0.8, 0.0)];
        let shades = shades.map(|(at, alpha)| (at, [r, g, b, alpha * strength]));
        let middle = point(f.cover.center_x(), f.cover.y + f.cover.h * 0.4);
        let light = self.fade_around(&shades, middle, (rx, ry), f.art_opacity)?;
        self.fill_with(pill, radius, &light);
        Ok(())
    }

    pub(super) fn accent(&self, now: f64, fallback: [f32; 3]) -> [f32; 3] {
        let of = |cover: &Option<Cover>| cover.as_ref().and_then(|c| c.accent).unwrap_or(fallback);
        let new = of(&self.cover);
        if !self.new_cover(now) {
            return new;
        }
        let old = of(&self.old_cover);
        let t = self.fade(now);
        std::array::from_fn(|i| old[i] + (new[i] - old[i]) * t)
    }

    // light on the lower edge of a small pill
    pub(super) fn edge(&self, f: &Frame, view: View, p: Rect) -> Result<()> {
        let pill = Rect::new(p.center_x() - f.width / 2.0, p.y, f.width, f.height);
        match (view, f.model.seen_media(), f.model.battery) {
            (View::Media | View::Song, Some(media), _) if media.duration > 0.0 => {
                let played = (media.progress_at(f.now) + f.behind).clamp(0.0, 1.0);
                let [r, g, b] = self.accent(f.now, [1.0; 3]);
                let points = edge_points(pill, 1.8, played);
                self.line_through(&points, 1.8, [r, g, b, 1.0], f.opacity)
            }
            (View::Clock, ..) if f.timer_set > 0.01 => {
                let points = edge_points(pill, 1.8, f.timer);
                self.line_through(&points, 1.8, CHAMPAGNE, f.opacity * f.timer_set)
            }
            (View::Power, _, Some(battery)) => {
                let charge = f32::from(battery.percent) / 100.0 * f.opacity;
                self.edge_light(pill, charge, charge_tint(battery), f.opacity)
            }
            _ => Ok(()),
        }
    }

    pub(super) fn edge_light(
        &self,
        pill: Rect,
        value: f32,
        tint: Color,
        opacity: f32,
    ) -> Result<()> {
        let [r, g, b, _] = tint;
        let stroke = |width: f32, fraction: f32, color: Color| -> Result<()> {
            self.line_through(&edge_points(pill, width, fraction), width, color, opacity)
        };
        stroke(1.8, 1.0, TRACK)?;
        if value < 0.005 {
            return Ok(());
        }
        for i in 0..14 {
            stroke(13.0 - i as f32 * 0.75, value, [r, g, b, 0.03])?;
        }
        stroke(2.2, value, tint)
    }

    pub(super) fn line_through(
        &self,
        points: &[D2D_POINT_2F],
        width: f32,
        color: Color,
        opacity: f32,
    ) -> Result<()> {
        self.stroke(points, width, &self.brush(color, opacity)?.into())
    }

    pub(super) fn stroke(
        &self,
        points: &[D2D_POINT_2F],
        width: f32,
        brush: &ID2D1Brush,
    ) -> Result<()> {
        let path = self.canvas.path(points, false)?;
        unsafe {
            self.canvas
                .target
                .DrawGeometry(&path, brush, width, &self.canvas.round);
        }
        Ok(())
    }

    pub(super) fn halo(&self, f: &Frame, pill: Rect, radius: f32) -> Result<()> {
        const STEPS: i32 = 28;
        const SPREAD: f32 = 17.0;
        let Some(splash) = self.splash.as_ref().filter(|_| f.view == View::Connected) else {
            return Ok(());
        };
        let strength = water::glow((f.now - splash.since) as f32);
        if strength == 0.0 {
            return Ok(());
        }
        let [r, g, b] = brand(splash.service);
        for i in 1..=STEPS {
            let share = i as f32 / STEPS as f32;
            let grow = share * SPREAD;
            let ring = Rect::new(
                pill.x - grow,
                pill.y - grow,
                pill.w + grow * 2.0,
                pill.h + grow * 2.0,
            );
            let alpha = 0.06 * (1.0 - share) * (1.0 - share) + 0.004;
            self.fill(ring, radius + grow, [r, g, b, alpha], strength)?;
        }
        Ok(())
    }
}

pub(super) fn edge_points(pill: Rect, width: f32, fraction: f32) -> Vec<D2D_POINT_2F> {
    layout::lower_edge(pill, width / 2.0, fraction)
        .into_iter()
        .map(|(x, y)| point(x, y))
        .collect()
}

pub(super) const GRAIN: u32 = 128;

// keeps the dark gradients from showing steps
pub(super) fn grain() -> Vec<u8> {
    let pixels = (0..GRAIN * GRAIN).flat_map(|i| {
        let much = random(i + 20_000) * 2.0 - 1.0;
        if much > 0.0 {
            [(much * 4.0) as u8; 4]
        } else {
            [0, 0, 0, (much * -9.0) as u8]
        }
    });
    pixels.collect()
}

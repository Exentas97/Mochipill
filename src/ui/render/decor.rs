use super::*;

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

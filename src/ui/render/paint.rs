use super::*;

impl Renderer {
    pub(super) fn button(&self, label: &str, r: Rect, hover: f32, opacity: f32) -> Result<()> {
        let tint = mixed(WHITE, CHAMPAGNE, hover);
        self.pane(r, r.h / 2.0, 0.13 + 0.14 * hover, tint, opacity)?;
        self.text(label, r, 13.0, BOLD, CENTER, tint, opacity)
    }

    // a round button of polished metal
    pub(super) fn coin(&self, r: Rect, [light, deep]: [Color; 2], opacity: f32) -> Result<()> {
        if opacity <= 0.0 {
            return Ok(());
        }
        let middle = point(r.center_x(), r.y + r.h / 2.0);
        self.shine(middle, r.w * 0.85, deep, opacity * 0.8)?;
        let slope = (
            point(r.x + r.w * 0.2, r.y),
            point(r.x + r.w * 0.8, r.y + r.h),
        );
        let shades = [(0.0, mixed(light, WHITE, 0.5)), (0.45, light), (1.0, deep)];
        self.fill_with(r, r.h / 2.0, &self.fade_between(&shades, slope, opacity)?);
        Ok(())
    }

    pub(super) fn soft_polygon(
        &self,
        points: &[D2D_POINT_2F],
        brush: &ID2D1SolidColorBrush,
        rounding: f32,
    ) -> Result<()> {
        let shape = self.canvas.path(points, true)?;
        unsafe {
            self.canvas.target.FillGeometry(&shape, brush, None);
            self.canvas
                .target
                .DrawGeometry(&shape, brush, rounding, &self.canvas.round);
        }
        Ok(())
    }

    pub(super) fn meter(&self, r: Rect, value: f32, tints: [Color; 2], opacity: f32) -> Result<()> {
        if opacity <= 0.0 {
            return Ok(());
        }
        let deep = [(0.0, [0.0, 0.0, 0.0, 0.34]), (1.0, [1.0, 1.0, 1.0, 0.13])];
        let down = (point(0.0, r.y), point(0.0, r.y + r.h));
        self.fill(r, r.h / 2.0, [1.0, 1.0, 1.0, 0.07], opacity)?;
        self.fill_with(r, r.h / 2.0, &self.fade_between(&deep, down, opacity)?);
        let value = value.clamp(0.0, 1.0);
        if value <= 0.0 {
            return Ok(());
        }
        let filled = Rect::new(r.x, r.y, (r.w * value).max(r.h), r.h);
        let end = filled.x + filled.w;
        let along = (point(r.x, 0.0), point(end, 0.0));
        let shades = [(0.0, tints[0]), (1.0, tints[1])];
        self.fill_with(
            filled,
            r.h / 2.0,
            &self.fade_between(&shades, along, opacity)?,
        );
        self.shine(
            point(end - r.h / 2.0, r.y + r.h / 2.0),
            r.h * 2.6,
            tints[1],
            opacity,
        )
    }

    // a soft light around the end of a bar
    pub(super) fn shine(
        &self,
        at: D2D_POINT_2F,
        size: f32,
        tint: Color,
        opacity: f32,
    ) -> Result<()> {
        let [r, g, b, a] = tint;
        let shades = [
            (0.0, [r, g, b, 0.50 * a]),
            (0.4, [r, g, b, 0.18 * a]),
            (1.0, [r, g, b, 0.0]),
        ];
        let brush = self.fade_around(&shades, at, (size, size), opacity)?;
        let spot = D2D1_ELLIPSE {
            point: at,
            radiusX: size,
            radiusY: size,
        };
        unsafe { self.canvas.target.FillEllipse(&spot, &brush) };
        Ok(())
    }

    // a share as a glowing ring, warmer when it is nearly full
    pub(super) fn ring(
        &self,
        (x, y): (f32, f32),
        size: f32,
        value: f32,
        opacity: f32,
    ) -> Result<()> {
        const WIDE: f32 = 4.0;
        if opacity <= 0.0 {
            return Ok(());
        }
        let radius = size - WIDE / 2.0;
        let around = D2D1_ELLIPSE {
            point: point(x, y),
            radiusX: radius,
            radiusY: radius,
        };
        let hot = ease((value - 0.75) / 0.2);
        let tints = [mixed(GOLD, EMBER, hot), mixed(CHAMPAGNE, ORANGE, hot)];
        let across = (point(x - size, y + size), point(x + size, y - size));
        let shades = [(0.15, tints[0]), (0.85, tints[1])];
        unsafe {
            let track = self.brush([1.0, 1.0, 1.0, 0.10], opacity)?;
            self.canvas.target.DrawEllipse(&around, &track, WIDE, None);
        }
        let value = value.clamp(0.0, 1.0);
        if value < 0.004 {
            return Ok(());
        }
        let steps = (60.0 * value).ceil().max(2.0) as i32;
        let points: Vec<_> = (0..=steps)
            .map(|i| {
                let turn = value * i as f32 / steps as f32;
                let (sin, cos) = (turn * std::f32::consts::TAU).sin_cos();
                point(x + radius * sin, y - radius * cos)
            })
            .collect();
        let glow = self.fade_between(&shades, across, opacity * 0.05)?;
        for wide in [3.4, 2.7, 2.1, 1.6] {
            self.stroke(&points, WIDE * wide, &glow)?;
        }
        self.stroke(&points, WIDE, &self.fade_between(&shades, across, opacity)?)?;
        self.shine(points[points.len() - 1], WIDE * 1.8, tints[1], opacity)
    }

    pub(super) fn icon(
        &self,
        glyph: &str,
        r: Rect,
        size: f32,
        tint: Color,
        opacity: f32,
    ) -> Result<()> {
        self.write(
            self.canvas.icon_font,
            glyph,
            r,
            size,
            NORMAL,
            CENTER,
            tint,
            opacity,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn text(
        &self,
        text: &str,
        r: Rect,
        size: f32,
        weight: DWRITE_FONT_WEIGHT,
        align: DWRITE_TEXT_ALIGNMENT,
        tint: Color,
        opacity: f32,
    ) -> Result<()> {
        let (font, weight) = self.face.get().unwrap_or((self.font(size), weight));
        self.write(font, text, r, size, weight, align, tint, opacity)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn write(
        &self,
        font: PCWSTR,
        text: &str,
        r: Rect,
        size: f32,
        weight: DWRITE_FONT_WEIGHT,
        align: DWRITE_TEXT_ALIGNMENT,
        tint: Color,
        opacity: f32,
    ) -> Result<()> {
        if opacity <= 0.0 {
            return Ok(());
        }
        let Some((wording, t)) = self.replaced(text) else {
            let line = self.line(font, text, r.w, r.h, size, weight, align)?;
            return self.write_line(&line, r, size, align, tint, opacity);
        };
        let old = wording.old.as_str();
        let mut same = unchanged(old, text);
        let mut old_face = (font, weight);
        if wording.face != wording.old_face {
            same.fill(false);
            old_face = wording.old_face.unwrap_or((self.font(size), BOLD));
        }
        let part = |text: &str, face: Face, still: bool, y: f32, opacity: f32| -> Result<()> {
            let line = self.line(face.0, text, r.w, r.h, size, face.1, align)?;
            let clear = self.brush([0.0; 4], 0.0)?;
            for (i, _) in same.iter().enumerate().filter(|(_, s)| **s != still) {
                let range = DWRITE_TEXT_RANGE {
                    startPosition: i as u32,
                    length: 1,
                };
                unsafe { line.SetDrawingEffect(&clear, range)? };
            }
            let at = Rect::new(r.x, r.y + y, r.w, r.h);
            self.write_line(&line, at, size, align, tint, opacity)
        };
        let move_by = size * 0.4;
        let (gone, here) = (ease(t / 0.45), arrive(t, 0.3, 1.0));
        if same.contains(&true) {
            part(text, (font, weight), true, 0.0, opacity)?;
        }
        part(
            old,
            old_face,
            false,
            -move_by * gone,
            opacity * (1.0 - gone),
        )?;
        part(
            text,
            (font, weight),
            false,
            move_by * (1.0 - here),
            opacity * here,
        )
    }

    pub(super) fn write_line(
        &self,
        line: &IDWriteTextLayout,
        r: Rect,
        size: f32,
        align: DWRITE_TEXT_ALIGNMENT,
        tint: Color,
        opacity: f32,
    ) -> Result<()> {
        let hidden = text_width(line)? - r.w;
        if hidden > 0.0 && align == LEFT {
            let scrolled = self.title_scroll.get().clamp(0.0, hidden);
            let fade = |cut: f32| (cut * 1.5).min(size * 1.6) / r.w;
            let edges = (fade(scrolled), fade(hidden - scrolled));
            let brush = self.fading_edges(r, edges, tint, opacity)?;
            unsafe {
                line.SetMaxWidth(r.w + hidden + 1.0)?;
                self.canvas
                    .target
                    .PushAxisAlignedClip(&rect(r), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
                self.canvas.target.DrawTextLayout(
                    point(r.x - scrolled, r.y),
                    line,
                    &brush,
                    D2D1_DRAW_TEXT_OPTIONS_NONE,
                );
                self.canvas.target.PopAxisAlignedClip();
            }
            return Ok(());
        }
        let metal = self.metal.get();
        let brush: ID2D1Brush = if metal > 0.0 {
            let [r1, g1, b1, a] = tint;
            let shade = |r2: f32, g2: f32, b2: f32| {
                let [r2, g2, b2, _] = mixed(WHITE, [r2, g2, b2, 1.0], metal);
                [r1 * r2, g1 * g2, b1 * b2, a]
            };
            let middle = r.y + r.h / 2.0;
            let down = (
                point(0.0, middle - size * 0.34),
                point(0.0, middle + size * 0.40),
            );
            let shades = [
                (0.0, tint),
                (0.45, shade(1.0, 0.97, 0.91)),
                (1.0, shade(0.90, 0.74, 0.52)),
            ];
            self.fade_between(&shades, down, opacity)?
        } else {
            self.brush(tint, opacity)?.into()
        };
        unsafe {
            self.canvas.target.DrawTextLayout(
                point(r.x, r.y),
                line,
                &brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
            );
        }
        Ok(())
    }

    // see-through at both ends, by these shares of the width
    pub(super) fn fading_edges(
        &self,
        area: Rect,
        (left, right): (f32, f32),
        [r, g, b, a]: Color,
        opacity: f32,
    ) -> Result<ID2D1LinearGradientBrush> {
        let stop = |position: f32, a: f32| D2D1_GRADIENT_STOP {
            position,
            color: color([r, g, b, a], opacity),
        };
        let first = if left > 0.0 { 0.0 } else { a };
        let last = if right > 0.0 { 0.0 } else { a };
        unsafe {
            let stops = self.canvas.target.CreateGradientStopCollection(
                &[
                    stop(0.0, first),
                    stop(left, a),
                    stop(1.0 - right, a),
                    stop(1.0, last),
                ],
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            )?;
            self.canvas.target.CreateLinearGradientBrush(
                &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                    startPoint: point(area.x, 0.0),
                    endPoint: point(area.x + area.w, 0.0),
                },
                None,
                &stops,
            )
        }
    }

    pub(super) fn font(&self, size: f32) -> PCWSTR {
        if size >= DISPLAY_SIZE {
            self.canvas.display_font
        } else {
            self.canvas.text_font
        }
    }

    pub(super) fn text_width(&self, text: &str, size: f32) -> Result<f32> {
        let (font, weight) = self.face.get().unwrap_or((self.font(size), BOLD));
        text_width(&self.line(font, text, 1000.0, 100.0, size, weight, LEFT)?)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn line(
        &self,
        font: PCWSTR,
        text: &str,
        width: f32,
        height: f32,
        size: f32,
        weight: DWRITE_FONT_WEIGHT,
        align: DWRITE_TEXT_ALIGNMENT,
    ) -> Result<IDWriteTextLayout> {
        let spacing = if size >= DISPLAY_SIZE {
            size * -0.02
        } else {
            0.0
        };
        self.canvas
            .line(font, text, (width, height), size, weight, align, spacing)
    }

    pub(super) fn fill(&self, r: Rect, radius: f32, tint: Color, opacity: f32) -> Result<()> {
        let brush = self.brush(tint, opacity)?;
        unsafe {
            if (r.w - r.h).abs() < 0.01 && radius * 2.0 >= r.w {
                let circle = D2D1_ELLIPSE {
                    point: D2D_POINT_2F {
                        x: r.center_x(),
                        y: r.y + r.h / 2.0,
                    },
                    radiusX: r.w / 2.0,
                    radiusY: r.h / 2.0,
                };
                self.canvas.target.FillEllipse(&circle, &brush);
            } else {
                self.canvas
                    .target
                    .FillRoundedRectangle(&rounded(r, radius), &brush);
            }
        }
        Ok(())
    }

    pub(super) fn brush(&self, tint: Color, opacity: f32) -> Result<ID2D1SolidColorBrush> {
        unsafe {
            self.canvas
                .target
                .CreateSolidColorBrush(&color(tint, opacity), None)
        }
    }
}

pub(super) fn color([r, g, b, a]: Color, opacity: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r,
        g,
        b,
        a: a * opacity.clamp(0.0, 1.0),
    }
}

pub(super) fn point(x: f32, y: f32) -> D2D_POINT_2F {
    D2D_POINT_2F { x, y }
}

pub(super) fn rect(r: Rect) -> D2D_RECT_F {
    D2D_RECT_F {
        left: r.x,
        top: r.y,
        right: r.x + r.w,
        bottom: r.y + r.h,
    }
}

pub(super) fn rounded(r: Rect, radius: f32) -> D2D1_ROUNDED_RECT {
    D2D1_ROUNDED_RECT {
        rect: rect(r),
        radiusX: radius,
        radiusY: radius,
    }
}

pub(super) fn text_width(line: &IDWriteTextLayout) -> Result<f32> {
    let mut metrics = DWRITE_TEXT_METRICS::default();
    unsafe { line.GetMetrics(&mut metrics)? };
    Ok(metrics.width)
}

pub(super) fn mixed(a: Color, b: Color, t: f32) -> Color {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

// the first line with something in it
pub(super) fn one_line(text: &str) -> &str {
    let line = text.lines().map(str::trim).find(|line| !line.is_empty());
    let line = line.unwrap_or_default();
    let end = line.char_indices().nth(120).map_or(line.len(), |(i, _)| i);
    &line[..end]
}

// letters that stay put when one text takes over from another, like the hour in a clock
pub(super) fn unchanged(old: &str, new: &str) -> Vec<bool> {
    let (a, b): (Vec<_>, Vec<_>) = (old.encode_utf16().collect(), new.encode_utf16().collect());
    let same: Vec<_> = a.iter().zip(&b).map(|(a, b)| a == b).collect();
    let count = same.iter().filter(|s| **s).count();
    if a.len() == b.len() && count * 2 > a.len() {
        same
    } else {
        vec![false; a.len().max(b.len())]
    }
}

pub(super) fn slid(r: Rect, x: f32) -> Rect {
    Rect { x: r.x + x, ..r }
}

pub(super) fn inset(r: Rect, dx: f32) -> Rect {
    Rect::new(r.x + dx, r.y, r.w - dx * 2.0, r.h)
}

pub(super) fn see_through(opacity: f32) -> D2D1_BRUSH_PROPERTIES {
    D2D1_BRUSH_PROPERTIES {
        opacity,
        transform: Matrix3x2::identity(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_changed_digits_move() {
        let moved = |old, new| unchanged(old, new).iter().filter(|s| !**s).count();
        assert_eq!(moved("3:54 AM", "3:55 AM"), 1);
        assert_eq!(moved("9:59 AM", "10:00 AM"), 8, "nothing lines up");
        assert_eq!(moved("Night", "Light"), 1);
        assert_eq!(moved("Hello", "World"), 5);
    }
}

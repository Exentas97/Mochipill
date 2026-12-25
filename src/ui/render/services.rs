use super::*;

impl Renderer {
    pub(super) fn connected(&self, f: &Frame, p: Rect) -> Result<()> {
        const LOGO: f32 = 34.0;
        const GAP: f32 = 12.0;
        let Some(splash) = &self.splash else {
            return Ok(());
        };
        let t = (f.now - splash.since) as f32 - water::FULL;
        let service = splash.service;
        let ink = ink(service);
        let arrive = |delay: f32| ease((t - delay) / 0.35);

        let name_width = self.text_width(service.name(), 17.0)?;
        let status_width = self.text_width("Connected", 12.5)?;
        let width = LOGO + GAP + name_width.max(status_width);
        let left = p.center_x() - width / 2.0;
        let middle = p.y + p.h / 2.0;

        let logo = arrive(0.0);
        let size = LOGO * (0.7 + 0.3 * logo);
        self.logo(service, (left + LOGO / 2.0, middle), size, logo)?;
        for (text, size, weight, y, delay) in [
            (service.name(), 17.0, BOLD, -23.5, 0.08),
            ("Connected", 12.5, BOLD, -1.5, 0.16),
        ] {
            let shown = arrive(delay);
            let rise = 6.0 * (1.0 - shown);
            let line = Rect::new(left + LOGO + GAP, middle + y + rise, 140.0, 26.0);
            self.text(text, line, size, weight, LEFT, ink, shown)?;
        }
        Ok(())
    }

    pub(super) fn logo(
        &self,
        service: Service,
        center: (f32, f32),
        size: f32,
        opacity: f32,
    ) -> Result<()> {
        let scale = size / 24.0;
        let at =
            |x: f32, y: f32| point(center.0 + (x - 12.0) * scale, center.1 + (y - 12.0) * scale);
        let ink = ink(service);
        let [r, g, b] = brand(service);
        let mark = [r, g, b, 1.0];
        match service {
            Service::Spotify => {
                let corner = at(0.5, 0.5);
                let disc = Rect::new(corner.x, corner.y, 23.0 * scale, 23.0 * scale);
                self.fill(disc, disc.w / 2.0, ink, opacity)?;
                for (a, b, c, width) in [
                    ((5.3, 8.5), (12.6, 6.2), (18.9, 9.9), 2.2),
                    ((5.9, 12.2), (12.3, 10.3), (17.6, 13.4), 1.9),
                    ((6.4, 15.6), (11.9, 14.1), (16.3, 16.6), 1.6),
                ] {
                    let curve: Vec<_> = (0..=16)
                        .map(|i| {
                            let t = i as f32 / 16.0;
                            let mix = |a: f32, b: f32, c: f32| {
                                a * (1.0 - t) * (1.0 - t) + 2.0 * b * t * (1.0 - t) + c * t * t
                            };
                            at(mix(a.0, b.0, c.0), mix(a.1, b.1, c.1))
                        })
                        .collect();
                    self.line_through(&curve, width * scale, mark, opacity)?;
                }
                Ok(())
            }
            Service::YouTube => {
                let corner = at(0.5, 3.9);
                let screen = Rect::new(corner.x, corner.y, 23.0 * scale, 16.2 * scale);
                self.fill(screen, 4.8 * scale, ink, opacity)?;
                let play = [at(10.1, 9.1), at(10.1, 14.9), at(15.1, 12.0)];
                self.soft_polygon(&play, &self.brush(mark, opacity)?, 0.9 * scale)
            }
            Service::Netflix => {
                let side = self.brush(ink, 0.78 * opacity)?;
                for x in [5.6, 14.6] {
                    let bar = [(x, 2.6), (x + 3.8, 2.6), (x + 3.8, 21.4), (x, 21.4)];
                    self.soft_polygon(&bar.map(|(x, y)| at(x, y)), &side, 0.0)?;
                }
                let ribbon = [(5.6, 2.6), (9.6, 2.6), (18.4, 21.4), (14.4, 21.4)];
                let front = self.brush(ink, opacity)?;
                self.soft_polygon(&ribbon.map(|(x, y)| at(x, y)), &front, 0.0)
            }
            Service::Discord => {
                let half = [
                    (10.4, 5.4),
                    (9.5, 4.3),
                    (6.4, 5.0),
                    (4.6, 6.2),
                    (2.4, 11.6),
                    (1.7, 16.9),
                    (4.0, 18.6),
                    (6.6, 19.5),
                    (7.9, 17.4),
                ];
                let right = half.iter().rev().map(|(x, y)| (24.0 - x, *y));
                let face: Vec<_> = half
                    .iter()
                    .copied()
                    .chain(right)
                    .map(|(x, y)| at(x, y))
                    .collect();
                self.soft_polygon(&face, &self.brush(ink, opacity)?, 0.9 * scale)?;
                for x in [8.4, 15.6] {
                    let corner = at(x - 1.95, 10.3);
                    let eye = Rect::new(corner.x, corner.y, 3.9 * scale, 4.3 * scale);
                    self.fill(eye, 1.95 * scale, mark, opacity)?;
                }
                Ok(())
            }
            Service::Steam => {
                let dot = |x: f32, y: f32, radius: f32, tint: Color| {
                    let corner = at(x - radius, y - radius);
                    let size = radius * 2.0 * scale;
                    let r = Rect::new(corner.x, corner.y, size, size);
                    self.fill(r, size / 2.0, tint, opacity)
                };
                dot(12.0, 12.0, 11.5, ink)?;
                let arm = [at(3.0, 13.6), at(8.4, 16.0)];
                self.line_through(&arm, 4.6 * scale, mark, opacity)?;
                let arm = [at(8.4, 16.0), at(14.8, 9.6)];
                self.line_through(&arm, 4.4 * scale, mark, opacity)?;
                dot(8.4, 16.0, 3.3, mark)?;
                dot(8.4, 16.0, 2.0, ink)?;
                dot(15.4, 9.0, 4.4, mark)?;
                dot(15.4, 9.0, 3.1, ink)?;
                dot(15.4, 9.0, 2.0, mark)
            }
        }
    }

    pub(super) fn update_splash(&mut self, f: &Frame) -> Result<()> {
        let on = f.view == View::Connected;
        let Some((service, since)) = f
            .model
            .connected()
            .filter(|_| on || (f.from == View::Connected && f.leaving < 1.0))
        else {
            self.splash = None;
            return Ok(());
        };
        let mut splash = match self.splash.take() {
            Some(splash) if splash.since == since && splash.service == service => splash,
            _ => Splash {
                service,
                since,
                water: Water::new(layout::target(View::Connected, layout::USUAL)),
                bitmap: None,
            },
        };
        if on || splash.bitmap.is_none() {
            splash.water.advance_to((f.now - since) as f32);
            let light = brand(service);
            let picture = splash
                .water
                .paint(self.scale, light, light.map(|c| c * 0.74));
            splash.bitmap = Some(self.canvas.bitmap(
                picture.width as u32,
                picture.height as u32,
                &picture.bgra,
            )?);
        }
        self.splash = Some(splash);
        Ok(())
    }

    pub(super) fn water(&self, y: f32) {
        let Some(bitmap) = self.splash.as_ref().and_then(|s| s.bitmap.as_ref()) else {
            return;
        };
        let x = layout::target(View::Connected, layout::USUAL).x;
        let snap = |v: f32| (v * self.scale).round() / self.scale;
        unsafe {
            let size = bitmap.GetSize();
            let place = rect(Rect::new(
                snap(x),
                snap(y),
                size.width / self.scale,
                size.height / self.scale,
            ));
            self.canvas.target.DrawBitmap(
                bitmap,
                Some(&place),
                1.0,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                None,
            );
        }
    }

    pub(super) fn update_logo(&mut self, f: &Frame) {
        let logo = f.model.message.as_ref().and_then(|m| m.logo.as_ref());
        if logo.map(|l| l.id) != self.logo.as_ref().map(|l| l.id) {
            let new = logo.map(|logo| self.load_cover(logo));
            self.old_logo = std::mem::replace(&mut self.logo, new);
            self.logo_changed = f.now;
        }
    }
}

pub(super) fn brand(service: Service) -> [f32; 3] {
    match service {
        Service::Spotify => [0.118, 0.843, 0.376],
        Service::YouTube => [1.0, 0.0, 0.0],
        Service::Netflix => [0.80, 0.03, 0.07],
        Service::Discord => [0.345, 0.396, 0.949],
        Service::Steam => [0.09, 0.40, 0.72],
    }
}

// white is unreadable on spotify green
pub(super) fn ink(service: Service) -> Color {
    match service {
        Service::Spotify => BLACK,
        _ => WHITE,
    }
}

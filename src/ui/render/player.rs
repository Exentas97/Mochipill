use super::*;

impl Renderer {
    pub(super) fn artwork(&self, f: &Frame) -> Result<()> {
        let Some(media) = f.model.seen_media().filter(|_| f.art_opacity > 0.0) else {
            return Ok(());
        };
        let radius = 7.0 + (f.cover.w - 24.0) * 8.0 / 42.0;
        if self.new_cover(f.now) {
            let t = self.fade(f.now);
            let covers = self.cover.as_ref().is_some_and(|c| c.bitmap.is_some());
            let old = if covers { 1.0 } else { 1.0 - t };
            self.cover(&self.old_cover, f.cover, radius, f.art_opacity * old)?;
            self.cover(&self.cover, f.cover, radius, f.art_opacity * t)?;
        } else {
            self.cover(&self.cover, f.cover, radius, f.art_opacity)?;
        }
        let edge = Rect::new(
            f.cover.x + 0.5,
            f.cover.y + 0.5,
            f.cover.w - 1.0,
            f.cover.h - 1.0,
        );
        let down = (point(0.0, edge.y), point(0.0, edge.y + edge.h));
        let rim = [(0.0, [1.0, 1.0, 1.0, 0.42]), (0.6, [1.0, 1.0, 1.0, 0.06])];
        let rim = self.fade_between(&rim, down, f.art_opacity)?;
        unsafe {
            self.canvas
                .target
                .DrawRoundedRectangle(&rounded(edge, radius - 0.5), &rim, 1.0, None);
        }
        let hover = f.hover[Control::Cover.slot()] * f.art_opacity;
        let shade = match self.cover.as_ref().and_then(|c| c.bitmap.as_ref()) {
            Some(_) => [0.0, 0.0, 0.0, 0.5],
            None => [0.13, 0.13, 0.13, 1.0],
        };
        self.fill(f.cover, radius, shade, hover)?;
        self.icon(icon::OPEN, f.cover, f.cover.h * 0.32, WHITE, hover)?;
        self.bars(f, media)
    }

    pub(super) fn player(&self, f: &Frame, p: Rect) -> Result<()> {
        const TIME: f32 = 13.0;
        let Some(media) = f.model.seen_media() else {
            return Ok(());
        };
        // the time takes the place of the sound bars while paused
        let time_width = self.in_clock_face(f, || self.text_width(f.time, TIME))? + 2.0;
        let corner = Rect::new(p.x + 352.0 - time_width, p.y + 31.0, time_width, 20.0);
        let mut at = player_title(p);
        at.w += (corner.x - 14.0 - at.x - at.w).min(0.0) * f.paused;

        let title = title_of(media);
        let overflow = self.text_width(title, 18.0)? - at.w;
        self.title_overflow.set(overflow.max(0.0));
        let carried = matches!(f.to, View::Media | View::Song) && self.carries(f, f.to, f.big);
        if carried {
            let small = small_title(media, if f.to == View::Song { 1.0 } else { 0.0 });
            self.title_scroll.set(f.title_scroll);
            let drawn = self.song_title(title, small, at, self.grown(f), f.opacity);
            self.title_scroll.set(0.0);
            drawn?;
        }
        let small_time = self.clock_time(f)?;
        let time_carried = self.carries(f, View::Clock, View::Player);
        let scale = f.cover.w / 66.0;
        self.beside_cover(f, p, |f| {
            if !carried {
                let t = arrive(f.open, TITLE.0, TITLE.1);
                let mut at = slid(at, 12.0 * (1.0 - t));
                if time_carried {
                    // stop short of the time while it is still on its way
                    let time = small_time.x + (corner.x - small_time.x) * self.grown(f);
                    let left = f.cover.x + (at.x - p.x - 20.0) * scale;
                    at.w = at.w.min((time - 10.0 - left) / scale).max(0.0);
                }
                self.title_scroll.set(f.title_scroll);
                let drawn = self.text(title, at, 18.0, BOLD, LEFT, WHITE, f.opacity * t);
                self.title_scroll.set(0.0);
                drawn?;
            }
            let t = arrive(f.open, SECOND.0, SECOND.1);
            let at = Rect::new(p.x + 102.0 + 12.0 * (1.0 - t), p.y + 54.0, 212.0, 20.0);
            self.text(&media.artist, at, 14.0, NORMAL, LEFT, GREY, f.opacity * t)
        })?;

        let seen = f.opacity * f.paused;
        if time_carried {
            let t = self.grown(f);
            let seen = seen * (1.0 + (GREY[3] - 1.0) * t);
            self.in_clock_face(f, || {
                self.carried(f.time, (small_time, 14.0), (corner, TIME), t, seen)
            })?;
        } else if f.paused > 0.0 {
            let seen = seen * arrive(f.open, LAST.0, LAST.1);
            let seen = seen * ease((f.width / p.w - 0.65) / 0.3);
            let corner = slid(corner, (f.width - p.w) / 2.0);
            self.in_clock_face(f, || {
                self.text(f.time, corner, TIME, BOLD, LEFT, GREY, seen)
            })?;
        }
        self.fitted(f, p, |f| self.player_controls(f, media, p))
    }

    pub(super) fn player_controls(&self, f: &Frame, media: &Media, p: Rect) -> Result<()> {
        let part = |(start, end)| arrive(f.open, start, end);
        let t = part(SECOND);
        if media.duration > 0.0 {
            let bar = layout::progress_bar(p);
            let grow = 2.0 * f.hover[Control::Seek(0.0).slot()];
            let line = Rect::new(bar.x, bar.y - grow, bar.w, bar.h + grow * 2.0);
            let shown = (media.progress_at(f.now) + f.behind).clamp(0.0, 1.0);
            let played = shown * part(THIRD);
            let [r, g, b] = self.accent(f.now, [GOLD[0], GOLD[1], GOLD[2]]);
            let tints = [[r, g, b, 1.0], mixed([r, g, b, 1.0], WHITE, 0.8)];
            self.meter(line, played, tints, f.opacity * t)?;
            let o = f.opacity * part(THIRD);
            let times = Rect::new(bar.x, p.y + 115.0, bar.w, 16.0);
            let position = track_time(f64::from(shown) * media.duration);
            self.text(&position, times, 12.0, NORMAL, LEFT, GREY, o)?;
            let duration = track_time(media.duration);
            self.text(&duration, times, 12.0, NORMAL, RIGHT, GREY, o)?;
        }

        let beside = Rect::new(p.x + 268.0, p.y + 141.0, 82.0, 18.0);
        self.volume_label(f, beside, RIGHT, f.opacity * part(LAST) * f.volume_seen)?;

        for (control, r) in layout::buttons(p) {
            let t = part(if control == Control::PlayPause {
                THIRD
            } else {
                LAST
            });
            let o = f.opacity * t;
            // the outer two slide out from behind play
            let r = slid(r, (p.center_x() - r.center_x()) * 0.35 * (1.0 - t));
            let middle = (r.center_x(), r.y + r.h / 2.0);
            self.scaled(0.6 + 0.4 * t, middle, || {
                let hover = f.hover[control.slot()];
                if control == Control::PlayPause {
                    let [r1, g1, b1] = self.accent(f.now, [GOLD[0], GOLD[1], GOLD[2]]);
                    let accent = [r1, g1, b1, 1.0];
                    let metal = [mixed(accent, WHITE, 0.82), mixed(accent, WHITE, 0.35)];
                    self.scaled(0.94 + 0.06 * hover, middle, || self.coin(r, metal, o))?;
                    return self
                        .scaled(0.74, middle, || self.control(control, f.paused, r, INK, o));
                }
                self.scaled(0.8 + 0.2 * hover, middle, || {
                    self.pane(r, r.w / 2.0, 0.14, WHITE, o * hover)
                })?;
                self.control(control, f.paused, r, WHITE, o)
            })?;
        }
        Ok(())
    }

    pub(super) fn control(
        &self,
        control: Control,
        paused: f32,
        r: Rect,
        tint: Color,
        opacity: f32,
    ) -> Result<()> {
        let size = if control == Control::PlayPause {
            29.0
        } else {
            22.0
        };
        let scale = size / 22.0;
        let at = |x: f32, y: f32| {
            point(
                r.center_x() + (x - 11.0) * scale,
                r.y + r.h / 2.0 + (y - 11.0) * scale,
            )
        };
        let brush = self.brush(tint, opacity)?;
        let line = |x: f32, top: f32, bottom: f32, width: f32| unsafe {
            self.canvas.target.DrawLine(
                at(x, top),
                at(x, bottom),
                &brush,
                width * scale,
                &self.canvas.round,
            );
        };
        let triangle = match control {
            Control::Previous => {
                line(5.5, 5.4, 16.6, 1.9);
                [at(16.5, 5.0), at(16.5, 17.0), at(8.5, 11.0)]
            }
            Control::Next => {
                line(16.5, 5.4, 16.6, 1.9);
                [at(5.5, 5.0), at(5.5, 17.0), at(13.5, 11.0)]
            }
            _ => {
                let middle = (r.center_x(), r.y + r.h / 2.0);
                self.scaled(1.0 - 0.4 * paused, middle, || {
                    unsafe { brush.SetOpacity(1.0 - paused) };
                    line(7.0, 5.0, 17.0, 4.0);
                    line(15.0, 5.0, 17.0, 4.0);
                    Ok(())
                })?;
                unsafe { brush.SetOpacity(paused) };
                let play = [at(7.0, 4.5), at(7.0, 17.5), at(17.5, 11.0)];
                return self.scaled(0.6 + 0.4 * paused, middle, || {
                    self.soft_polygon(&play, &brush, 1.6 * scale)
                });
            }
        };
        self.soft_polygon(&triangle, &brush, 1.6 * scale)
    }

    pub(super) fn bars(&self, f: &Frame, media: &Media) -> Result<()> {
        const COUNT: usize = 5;
        let [r, g, b] = self.accent(f.now, [1.0; 3]);
        let tint = [r, g, b, 1.0];
        let r = f.bars;
        let step = r.w / (COUNT as f32 - 0.5);
        let width = step / 2.0;
        let level = if media.playing { f.level.sqrt() } else { 0.0 };
        for i in 0..COUNT {
            let phase = f.now as f32 * (5.0 + i as f32 * 1.3) + i as f32 * 1.7;
            let wave = 0.62 + 0.38 * phase.sin();
            let h = (r.h * level * wave).clamp(width, r.h);
            let x = r.x + i as f32 * step;
            let bar = Rect::new(x, r.y + (r.h - h) / 2.0, width, h);
            self.fill(bar, width / 2.0, tint, f.art_opacity * (1.0 - f.paused))?;
        }
        Ok(())
    }

    pub(super) fn cover(
        &self,
        cover: &Option<Cover>,
        r: Rect,
        radius: f32,
        opacity: f32,
    ) -> Result<()> {
        let bitmap = cover.as_ref().and_then(|c| c.bitmap.as_ref());
        let Some(bitmap) = bitmap else {
            self.fill(r, radius, TRACK, opacity)?;
            return self.icon(icon::MUSIC, r, r.h * 0.5, GREY, opacity);
        };
        unsafe {
            let size = bitmap.GetSize();
            let scale = r.w / size.width.min(size.height);
            let transform = Matrix3x2 {
                M11: scale,
                M12: 0.0,
                M21: 0.0,
                M22: scale,
                M31: r.x + (r.w - size.width * scale) / 2.0,
                M32: r.y + (r.h - size.height * scale) / 2.0,
            };
            let brush = self.canvas.target.CreateBitmapBrush(
                bitmap,
                Some(&D2D1_BITMAP_BRUSH_PROPERTIES {
                    extendModeX: D2D1_EXTEND_MODE_CLAMP,
                    extendModeY: D2D1_EXTEND_MODE_CLAMP,
                    interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                }),
                Some(&D2D1_BRUSH_PROPERTIES { opacity, transform }),
            )?;
            self.canvas
                .target
                .FillRoundedRectangle(&rounded(r, radius), &brush);
        }
        Ok(())
    }

    pub(super) fn update_cover(&mut self, f: &Frame) {
        let art = f.model.seen_media().and_then(|m| m.art.as_ref());
        if art.map(|a| a.id) != self.cover.as_ref().map(|c| c.id) {
            let new = art.map(|art| self.load_cover(art));
            self.old_cover = std::mem::replace(&mut self.cover, new);
            self.cover_changed = if f.art_opacity > 0.5 {
                f.now
            } else {
                f64::NEG_INFINITY
            };
        }
        if !self.new_cover(f.now) {
            self.old_cover = None;
        }
    }

    pub(super) fn load_cover(&self, art: &Art) -> Cover {
        let (bitmap, accent) = match self.decode(&art.bytes) {
            Ok((bitmap, accent)) => (Some(bitmap), accent),
            Err(_) => (None, None),
        };
        Cover {
            id: art.id,
            bitmap,
            accent,
        }
    }

    pub(super) fn decode(&self, bytes: &[u8]) -> Result<(ID2D1Bitmap, Option<[f32; 3]>)> {
        const SHORT_SIDE: f32 = 132.0;
        let (w, h, pixels) = self.canvas.decode(bytes, SHORT_SIDE)?;
        Ok((self.canvas.bitmap(w, h, &pixels)?, accent(&pixels)))
    }
}

pub(super) fn silence(f: &Frame) -> f32 {
    f.muted.max(1.0 - (f.volume * 100.0).clamp(0.0, 1.0))
}

pub(super) fn player_title(p: Rect) -> Rect {
    Rect::new(p.x + 102.0, p.y + 28.0, 212.0, 26.0)
}

pub(super) fn title_of(media: &Media) -> &str {
    if media.title.is_empty() {
        "Unknown track"
    } else {
        &media.title
    }
}

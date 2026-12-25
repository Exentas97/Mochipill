use super::*;

impl Renderer {
    pub(super) fn clock(&self, f: &Frame, p: Rect) -> Result<()> {
        let carried = self.carries(f, View::Clock, View::Dashboard)
            || (self.carries(f, View::Clock, View::Player) && f.model.seen_media().is_some());
        let time = if carried { "" } else { f.time };
        let Some(battery) = f.model.battery else {
            return self.in_clock_face(f, || {
                self.text(time, p, 14.0, BOLD, CENTER, WHITE, f.opacity)
            });
        };
        let inner = inset(p, 17.0);
        self.in_clock_face(f, || {
            self.text(time, inner, 14.0, BOLD, LEFT, WHITE, f.opacity)
        })?;
        let tint = match (battery.plugged_in, battery.is_low()) {
            (true, _) => GREEN,
            (_, true) => RED,
            _ => GREY,
        };
        let label = format!("{}%", battery.percent);
        self.text(&label, inner, 13.0, BOLD, RIGHT, tint, f.opacity)
    }

    pub(super) fn in_clock_face<T>(&self, f: &Frame, draw: impl FnOnce() -> T) -> T {
        self.face.set(clock_face(f.model.settings.clock_style));
        self.metal.set(1.0);
        let drawn = draw();
        self.metal.set(0.0);
        self.face.set(None);
        drawn
    }

    // where the clock pill draws the time
    pub(super) fn clock_time(&self, f: &Frame) -> Result<Rect> {
        let battery = f.model.battery.is_some();
        let p = layout::target(View::Clock, f.model.room());
        let w = self.in_clock_face(f, || self.text_width(f.time, 14.0))?;
        let x = if battery {
            p.x + 17.0
        } else {
            p.center_x() - w / 2.0
        };
        Ok(Rect::new(x, p.y, w + 2.0, p.h))
    }

    pub(super) fn media(&self, f: &Frame) -> Result<()> {
        let Some(media) = f.model.seen_media() else {
            return Ok(());
        };
        let t = announced(f);
        let artist = Rect::new(
            layout::target(View::Song, layout::USUAL).x + 59.0,
            layout::TOP + 28.0 + 8.0 * (1.0 - t),
            180.0,
            18.0,
        );
        let o = f.opacity * ease((t - 0.4) / 0.6);
        self.text(&media.artist, artist, 12.5, NORMAL, LEFT, GREY, o)?;
        if self.carries(f, f.to, View::Player) {
            return Ok(());
        }
        // drawn like the moving one, so nothing shifts when it lands
        let big = player_title(layout::content(View::Player));
        self.title_scroll.set(f.title_scroll);
        let drawn = self.song_title(title_of(media), small_title(media, t), big, 0.0, f.opacity);
        self.title_scroll.set(0.0);
        drawn
    }

    pub(super) fn song_title(
        &self,
        text: &str,
        small: Rect,
        big: Rect,
        t: f32,
        opacity: f32,
    ) -> Result<()> {
        self.carried(text, (small, 13.5), (big, 18.0), t, opacity)
    }

    pub(super) fn volume(&self, f: &Frame, p: Rect) -> Result<()> {
        let tint = mixed(WHITE, GREY, silence(f));
        let at = Rect::new(p.x + 14.0, p.y, 20.0, p.h);
        self.speaker(f, at, 16.0, tint, f.opacity)?;
        let bar = layout::volume_bar(p);
        let grow = 1.5 * f.hover[VOLUME];
        let line = Rect::new(bar.x, bar.y - grow, bar.w, bar.h + grow * 2.0);
        let quiet = silence(f);
        let tints = [mixed(GOLD, GREY, quiet), mixed(CHAMPAGNE, GREY, quiet)];
        self.meter(line, f.volume, tints, f.opacity)?;
        let at = inset(p, 17.0);
        let label = format!("{:.0}", f.volume * 100.0);
        let sound = f.opacity * (1.0 - f.muted);
        self.text(&label, at, 13.0, BOLD, RIGHT, tint, sound)?;
        self.text("Mute", at, 13.0, BOLD, RIGHT, tint, f.opacity * f.muted)
    }

    pub(super) fn speaker(
        &self,
        f: &Frame,
        r: Rect,
        size: f32,
        tint: Color,
        opacity: f32,
    ) -> Result<()> {
        let silent = silence(f);
        self.icon(icon::VOLUME, r, size, tint, opacity * (1.0 - silent))?;
        self.icon(icon::MUTE, r, size, tint, opacity * silent)
    }

    pub(super) fn volume_label(
        &self,
        f: &Frame,
        r: Rect,
        align: DWRITE_TEXT_ALIGNMENT,
        opacity: f32,
    ) -> Result<()> {
        const ICON: f32 = 15.0;
        const GAP: f32 = 7.0;
        if opacity == 0.0 {
            return Ok(());
        }
        let label = format!("{:.0}%", f.volume * 100.0);
        // room for 100%, so the icon stays still
        let width = self.text_width("100%", 13.0)?;
        let x = if align == RIGHT {
            r.x + r.w - width - GAP - ICON
        } else {
            r.x
        };
        let at = Rect::new(x, r.y, ICON, r.h);
        self.speaker(f, at, ICON, WHITE, opacity)?;
        let at = Rect::new(x + ICON + GAP, r.y, width + 1.0, r.h);
        self.text(&label, at, 13.0, BOLD, align, WHITE, opacity)
    }

    pub(super) fn power(&self, f: &Frame, p: Rect) -> Result<()> {
        let Some(battery) = f.model.battery else {
            return Ok(());
        };
        let tint = charge_tint(battery);
        let label = match (battery.plugged_in, battery.is_low()) {
            _ if battery.is_full() => "Fully charged",
            (true, _) => "Charging",
            (_, true) => "Low battery",
            _ => "On battery",
        };
        const GAP: f32 = 9.0;
        const SIZE: f32 = 13.5;
        let percent = format!("{}%", battery.percent);
        let label_width = self.text_width(label, SIZE)?;
        let width = label_width + GAP + self.text_width(&percent, SIZE)?;
        let line = Rect::new(p.center_x() - width / 2.0, p.y, width + 1.0, p.h);
        self.text(label, line, SIZE, BOLD, LEFT, WHITE, f.opacity)?;
        let after = Rect::new(line.x + label_width + GAP, p.y, width, p.h);
        self.text(&percent, after, SIZE, BOLD, LEFT, tint, f.opacity)
    }

    pub fn note_width(&self, note: &Note) -> f32 {
        const LONGEST: f32 = 300.0;
        let text = self.text_width(&note.text, 13.5).unwrap_or(0.0);
        (text + NOTE_ICON + NOTE_GAP + 40.0).min(LONGEST).ceil()
    }

    pub(super) fn call(&self, f: &Frame, p: Rect) -> Result<()> {
        let Some(call) = f.model.call.as_ref() else {
            return Ok(());
        };
        let line = Rect::new(p.x + 24.0, p.y + 11.0, p.w - 130.0, 20.0);
        self.text(&call.who, line, 14.5, BOLD, LEFT, WHITE, f.opacity)?;
        let line = Rect::new(line.x, p.y + 30.0, line.w, 18.0);
        self.text(&call.about, line, 12.5, NORMAL, LEFT, GREY, f.opacity)?;
        let looks = [(icon::ANSWER, GREEN), (icon::HANG_UP, RED)];
        for (i, (r, (glyph, tint))) in layout::call_buttons().into_iter().zip(looks).enumerate() {
            let hover = f.hover[PAGE + i];
            let tint = mixed(tint, WHITE, 0.18 * hover);
            let metal = [mixed(tint, WHITE, 0.22), mixed(tint, BLACK, 0.22)];
            self.coin(r, metal, f.opacity)?;
            self.icon(glyph, r, 16.0, WHITE, f.opacity)?;
        }
        Ok(())
    }

    pub(super) fn message(&self, f: &Frame, p: Rect) -> Result<()> {
        let Some(message) = f.model.message.as_ref() else {
            return Ok(());
        };
        let place = Rect::new(p.x + 15.0, p.y + 12.0, 32.0, 32.0);
        let t = ease(((f.now - self.logo_changed) / COVER_FADE) as f32);
        for (logo, seen) in [(&self.old_logo, 1.0 - t), (&self.logo, t)] {
            let o = f.opacity * seen;
            match logo.as_ref().filter(|l| l.bitmap.is_some()) {
                Some(_) => self.cover(logo, place, 7.0, o)?,
                None => self.icon(icon::BELL, place, 19.0, CHAMPAGNE, o)?,
            }
        }
        let x = place.x + place.w + 12.0;
        let w = p.x + p.w - 20.0 - x;
        let alone = message.text.is_empty();
        let y = p.y + if alone { 18.0 } else { 9.0 };
        let line = Rect::new(x, y, w, 20.0);
        self.text(&message.title, line, 14.0, BOLD, LEFT, WHITE, f.opacity)?;
        let line = Rect::new(x, p.y + 28.0, w, 18.0);
        self.text(&message.text, line, 12.5, NORMAL, LEFT, GREY, f.opacity)
    }

    pub(super) fn game(&self, f: &Frame, p: Rect) -> Result<()> {
        let facts = f.model.game_facts();
        for (i, fact) in facts.iter().enumerate() {
            let x = p.x + 17.0 + i as f32 * layout::GAME_CELL;
            let (name, value, _) = describe(f, *fact);
            let named = *fact != Fact::GpuHeat;
            if named {
                let at = Rect::new(x, p.y, 32.0, p.h);
                self.text(&name, at, 12.5, NORMAL, LEFT, GREY, f.opacity)?;
            }
            let x = if named { x + 32.0 } else { x };
            let at = Rect::new(x, p.y, 42.0, p.h);
            self.text(&value, at, 12.5, BOLD, LEFT, WHITE, f.opacity)?;
        }
        Ok(())
    }

    pub(super) fn note(&self, f: &Frame, p: Rect) -> Result<()> {
        let Some(note) = f.model.note() else {
            return Ok(());
        };
        // stays in the middle while the pill still changes its width
        let left = p.x + 20.0;
        let at = Rect::new(left, p.y, NOTE_ICON, p.h);
        self.icon(
            glyph(note.sign),
            at,
            NOTE_ICON,
            sign_tint(note.sign),
            f.opacity,
        )?;
        let x = left + NOTE_ICON + NOTE_GAP;
        let at = Rect::new(x, p.y, p.x + p.w - 18.0 - x, p.h);
        self.text(&note.text, at, 13.5, BOLD, LEFT, WHITE, f.opacity)
    }

    pub(super) fn update(&self, f: &Frame, p: Rect) -> Result<()> {
        const ICON: f32 = 15.0;
        const GAP: f32 = 8.0;
        let lift = 0.14 * f.hover[UPDATE];
        // the bright side drifts across while installing
        let drift = ((f.now as f32 * 2.4).sin() * 0.5 + 0.5) * f.installing;
        let stop = |position: f32, [r, g, b]: [f32; 3]| D2D1_GRADIENT_STOP {
            position,
            color: color([r + lift, g + lift, b + lift, 1.0], f.opacity),
        };
        let start = p.x + p.w * drift * 0.6;
        unsafe {
            let stops = self.canvas.target.CreateGradientStopCollection(
                &[
                    stop(0.0, [1.0, 0.30, 0.62]),
                    stop(0.42, [0.62, 0.11, 0.38]),
                    stop(1.0, [0.09, 0.03, 0.08]),
                ],
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            )?;
            let brush = self.canvas.target.CreateLinearGradientBrush(
                &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                    startPoint: point(start, p.y),
                    endPoint: point(start + p.w, p.y + p.h),
                },
                None,
                &stops,
            )?;
            self.canvas
                .target
                .FillRoundedRectangle(&rounded(p, layout::corner_radius(p.h)), &brush);
        }

        let (ready, busy) = ("Update available", "Updating\u{2026}");
        let (wide, narrow) = (self.text_width(ready, 13.5)?, self.text_width(busy, 13.5)?);
        let width = ICON + GAP + wide + (narrow - wide) * f.installing;
        let left = p.center_x() - width / 2.0;
        let at = Rect::new(left, p.y, ICON, p.h);
        self.icon(icon::DOWNLOAD, at, ICON, WHITE, f.opacity)?;
        let at = Rect::new(left + ICON + GAP, p.y, p.w, p.h);
        let o = f.opacity * (1.0 - f.installing);
        self.text(ready, at, 13.5, BOLD, LEFT, WHITE, o)?;
        self.text(busy, at, 13.5, BOLD, LEFT, WHITE, f.opacity * f.installing)
    }
}

pub(super) fn charge_tint(battery: Battery) -> Color {
    match (battery.plugged_in, battery.is_low()) {
        (true, _) => GREEN,
        (_, true) => RED,
        _ => WHITE,
    }
}

pub(super) fn clock_face(style: ClockStyle) -> Option<Face> {
    match style {
        ClockStyle::Bold => None,
        ClockStyle::Light => Some((w!("Segoe UI"), DWRITE_FONT_WEIGHT_LIGHT)),
        ClockStyle::Technical => Some((w!("Bahnschrift"), BOLD)),
        ClockStyle::Mono => Some((w!("Consolas"), BOLD)),
        ClockStyle::Serif => Some((w!("Cambria"), BOLD)),
    }
}

pub(super) fn big_time(f: &Frame) -> f32 {
    let mono = f.model.settings.clock_style == ClockStyle::Mono;
    if f.model.settings.seconds && mono {
        27.0
    } else if f.model.settings.seconds {
        30.0
    } else {
        38.0
    }
}

pub(super) fn timer_text(f: &Frame) -> String {
    track_time(f.model.timer.left(f.now).ceil())
}

pub(super) fn glyph(sign: Sign) -> &'static str {
    match sign {
        Sign::Locked => icon::LOCKED,
        Sign::Unlocked => icon::UNLOCKED,
        Sign::Busy => icon::SYSTEM,
        Sign::Download => icon::DOWNLOAD,
        Sign::Bell => icon::BELL,
        Sign::Star => icon::STAR,
        Sign::Clock => icon::CLOCK,
        Sign::Sun => icon::SUN,
        Sign::Moon => icon::MOON,
    }
}

pub(super) fn sign_tint(sign: Sign) -> Color {
    match sign {
        Sign::Busy => ORANGE,
        Sign::Star | Sign::Sun => SUN,
        Sign::Moon => MOONLIGHT,
        Sign::Download => GREEN,
        _ => CHAMPAGNE,
    }
}

// 0 for the music pill, 1 when it has grown for a new song
pub(super) fn announced(f: &Frame) -> f32 {
    if f.from == View::Song || f.to == View::Song {
        let place = |view| layout::target(view, layout::USUAL);
        layout::grown(f.width, place(View::Media), place(View::Song))
    } else {
        0.0
    }
}

pub(super) fn small_title(media: &Media, t: f32) -> Rect {
    let (small, large) = (
        media_title(layout::target(View::Media, layout::USUAL)),
        layout::target(View::Song, layout::USUAL),
    );
    let up = if media.artist.is_empty() { 0.0 } else { 9.0 };
    let mix = |a: f32, b: f32| a + (b - a) * t;
    Rect::new(
        mix(small.x, large.x + 59.0),
        mix(small.y, large.y + (large.h - small.h) / 2.0 - up),
        mix(small.w, 180.0),
        small.h,
    )
}

pub(super) fn media_title(p: Rect) -> Rect {
    Rect::new(p.x + 41.0, p.y, 144.0, p.h)
}

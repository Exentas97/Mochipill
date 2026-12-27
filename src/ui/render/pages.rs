use super::*;

impl Renderer {
    pub(super) fn dashboard(&self, f: &Frame, p: Rect) -> Result<()> {
        let height = f.height - layout::STRIP;
        let place = Rect::new(p.center_x() - f.width / 2.0, p.y, f.width, height);
        self.scenery(f, place)?;
        let time = Rect::new(p.x + 24.0, p.y + 16.0, 190.0, 46.0);
        if self.carries(f, View::Clock, View::Dashboard) {
            let small = self.clock_time(f)?;
            self.in_clock_face(f, || {
                let big = (time, big_time(f));
                self.carried(f.time, (small, 14.0), big, self.grown(f), f.opacity)
            })?;
        }
        self.fitted(f, p, |f| self.dashboard_parts(f, p))
    }

    pub(super) fn scenery(&self, f: &Frame, place: Rect) -> Result<()> {
        let Some(scene) = f.scene else { return Ok(()) };
        let o = f.opacity * f.scene_seen * ease((f.open - 0.3) / 0.7);
        if o <= 0.0 {
            return Ok(());
        }
        // from the top of the pill, behind the tabs
        let top = place.y - layout::STRIP;
        let tall = place.h + layout::STRIP;
        for speck in scene.specks(f.now) {
            let (x, y) = (place.x + place.w * speck.x, top + tall * speck.y);
            let o = o * speck.light;
            if scene == Scene::Rain {
                let points = [point(x, y), point(x - speck.size * 0.22, y + speck.size)];
                self.line_through(&points, 1.0, RAIN, o)?;
            } else {
                let size = speck.size;
                let r = Rect::new(x - size, y - size, size * 2.0, size * 2.0);
                self.fill(r, size, WHITE, o)?;
            }
        }
        Ok(())
    }

    pub(super) fn dashboard_parts(&self, f: &Frame, p: Rect) -> Result<()> {
        let part = |(start, end)| arrive(f.open, start, end);
        if !self.carries(f, View::Clock, View::Dashboard) {
            let t = part(TITLE);
            let time = Rect::new(p.x + 24.0, p.y + 16.0, 190.0, 46.0);
            let time = slid(time, 14.0 * (1.0 - t));
            self.in_clock_face(f, || {
                let size = big_time(f);
                self.text(f.time, time, size, BOLD, LEFT, WHITE, f.opacity * t)
            })?;
        }
        let t = part(SECOND);
        let date = Rect::new(p.x + 25.0, p.y + 66.0 - 8.0 * (1.0 - t), 184.0, 20.0);
        self.text(
            f.date,
            date,
            14.0,
            NORMAL,
            LEFT,
            GREY,
            f.opacity * t * (1.0 - f.volume_seen),
        )?;
        self.volume_label(f, date, LEFT, f.opacity * t * f.volume_seen)?;

        let [cpu, memory, ..] = f.stats;
        for (name, value, from_right, timing) in
            [("CPU", cpu, 104.0, SECOND), ("RAM", memory, 47.0, THIRD)]
        {
            let t = part(timing);
            let o = f.opacity * t;
            let middle = (p.x + p.w - from_right, p.y + 45.0);
            self.scaled(0.8 + 0.2 * t, middle, || {
                self.ring(middle, 23.0, value * part(LAST), o)?;
                let inside = Rect::new(middle.0 - 23.0, middle.1 - 10.0, 46.0, 20.0);
                let label = format!("{:.0}%", value * 100.0);
                self.text(&label, inside, 12.5, BOLD, CENTER, WHITE, o)?;
                let below = Rect::new(inside.x, middle.1 + 26.0, 46.0, 16.0);
                self.text(name, below, 11.0, NORMAL, CENTER, GREY, o)
            })?;
        }
        self.weather_row(f, p)?;
        self.quote(f, p)?;
        #[cfg(windows)]
        let picture = f.model.winter_picture();
        #[cfg(not(windows))]
        let picture = false;
        if picture {
            #[cfg(windows)]
            self.winter(f, p)?;
        } else if let Some(event) = f.model.event() {
            self.event(f, p, event)?;
        }
        Ok(())
    }

    pub(super) fn quote(&self, f: &Frame, p: Rect) -> Result<()> {
        let (words, by) = quotes::of(f.model.today);
        let t = arrive(f.open, LAST.0, LAST.1);
        let o = f.opacity * t * f.quote;
        let y = p.y + 96.0 + layout::WEATHER * f.weather + 8.0 * (1.0 - t);
        let line = Rect::new(p.x + 25.0, y, p.w - 50.0, 20.0);
        self.text(words, line, 13.0, NORMAL, LEFT, SOFT_WHITE, o)?;
        let line = Rect::new(line.x, y + 18.0, line.w, 17.0);
        self.text(by, line, 11.5, NORMAL, LEFT, GREY, o)
    }

    pub(super) fn weather_row(&self, f: &Frame, p: Rect) -> Result<()> {
        let Some((weather, place)) = f.model.weather() else {
            return Ok(());
        };
        let t = arrive(f.open, THIRD.0, THIRD.1);
        let o = f.opacity * t * f.weather;
        let row = Rect::new(p.x + 24.0, p.y + 97.0 + 8.0 * (1.0 - t), p.w - 48.0, 22.0);
        let middle = (row.x + 11.0, row.y + 11.0);
        if o < 1.0 {
            // the parts overlap
            let place = Rect::new(row.x - 4.0, row.y - 4.0, 30.0, 30.0);
            self.layer(place, 0.0, o, || self.sky(*weather, middle, 1.0))?;
        } else {
            self.sky(*weather, middle, 1.0)?;
        }
        let words = Rect::new(row.x + 32.0, row.y, 170.0, row.h);
        let label = f.model.weather_text();
        self.text(&label, words, 14.0, BOLD, LEFT, WHITE, o)?;
        let city = Rect::new(row.x + row.w - 104.0, row.y, 104.0, row.h);
        self.text(place, city, 13.0, NORMAL, RIGHT, GREY, o)
    }

    // about 22 wide, around the middle
    pub(super) fn sky(&self, weather: Weather, (x, y): (f32, f32), opacity: f32) -> Result<()> {
        let dot = |x: f32, y: f32, radius: f32, tint: Color| {
            let r = Rect::new(x - radius, y - radius, radius * 2.0, radius * 2.0);
            self.fill(r, radius, tint, opacity)
        };
        let stroke = |from: (f32, f32), to: (f32, f32), tint: Color| {
            let points = [point(from.0, from.1), point(to.0, to.1)];
            self.line_through(&points, 1.6, tint, opacity)
        };
        let light = |x: f32, y: f32, radius: f32| -> Result<()> {
            if !weather.day {
                let r = Rect::new(x - 10.0, y - 10.0, 20.0, 20.0);
                return self.icon(icon::SLEEP, r, radius * 3.0, MOON, opacity);
            }
            dot(x, y, radius, SUN)?;
            for i in 0..8 {
                let (sin, cos) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                let at = |far: f32| (x + cos * far, y + sin * far);
                stroke(at(radius + 2.2), at(radius + 4.2), SUN)?;
            }
            Ok(())
        };
        let cloud = |x: f32, y: f32, tint: Color| -> Result<()> {
            dot(x - 4.6, y + 1.4, 3.8, tint)?;
            dot(x + 0.4, y - 1.6, 5.2, tint)?;
            dot(x + 5.4, y + 1.6, 3.6, tint)?;
            self.fill(Rect::new(x - 4.6, y, 10.0, 5.2), 0.0, tint, opacity)
        };
        match weather.sky {
            Sky::Clear => light(x, y, 4.6),
            Sky::Partly => {
                light(x + 3.5, y - 3.5, 3.6)?;
                cloud(x - 1.5, y + 2.5, WHITE)
            }
            Sky::Cloudy => cloud(x, y, WHITE),
            Sky::Fog => {
                for (i, wide) in [7.0, 9.0, 6.0].into_iter().enumerate() {
                    let y = y - 5.0 + 5.0 * i as f32;
                    stroke((x - wide, y), (x + wide, y), WHITE)?;
                }
                Ok(())
            }
            Sky::Rain => {
                cloud(x, y - 3.0, WHITE)?;
                for x in [x - 4.5, x + 0.3, x + 5.1] {
                    stroke((x, y + 5.0), (x - 1.8, y + 9.0), RAIN)?;
                }
                Ok(())
            }
            Sky::Snow => {
                cloud(x, y - 3.0, WHITE)?;
                for (x, y) in [(x - 4.5, y + 6.0), (x + 0.3, y + 8.6), (x + 5.1, y + 6.0)] {
                    dot(x, y, 1.3, RAIN)?;
                }
                Ok(())
            }
            Sky::Thunder => {
                cloud(x, y - 3.0, WHITE)?;
                stroke((x + 1.6, y + 3.4), (x - 1.4, y + 6.8), SUN)?;
                stroke((x - 1.4, y + 6.8), (x + 1.8, y + 6.8), SUN)?;
                stroke((x + 1.8, y + 6.8), (x - 1.2, y + 10.4), SUN)
            }
        }
    }

    pub(super) fn tabs(&self, f: &Frame, pill: Rect, opacity: f32) -> Result<()> {
        let pages = f.model.pages();
        let open = layout::tab(pill, f.tab);
        self.pane(open, open.h / 2.0, 0.24, CHAMPAGNE, opacity)?;
        for (i, page) in pages.iter().enumerate() {
            let offset = layout::tab_offset(i, pages.len());
            let near = 1.0 - ((offset - f.tab).abs() / 20.0).min(1.0);
            let lit = near.max(f.hover.get(TABS + i).copied().unwrap_or(0.0));
            let glyph = match page {
                View::Player => icon::MUSIC,
                View::System => icon::SYSTEM,
                View::Calendar => icon::CALENDAR,
                View::Tools => icon::TIMER,
                View::Clipboard => icon::CLIPBOARD,
                _ => icon::HOME,
            };
            let at = layout::tab(pill, offset);
            self.icon(glyph, at, 13.0, mixed(GREY, CHAMPAGNE, lit), opacity)?;
        }
        Ok(())
    }

    pub(super) fn system(&self, f: &Frame, p: Rect) -> Result<()> {
        self.fitted(f, p, |f| {
            let mut count = 0;
            for (row, cells) in f.model.system_rows().iter().enumerate() {
                for (column, cell) in cells.iter().enumerate() {
                    let start = 0.1 + 0.05 * count as f32;
                    count += 1;
                    let t = arrive(f.open, start, start + 0.4);
                    let o = f.opacity * t;
                    let r = layout::system_cell(row, column, cells.len() == 1);
                    let r = slid(r, 14.0 * (1.0 - t));
                    let (name, value, share) = describe(f, *cell);
                    let lower = if share < 0.0 { 3.5 } else { 0.0 };
                    let card = Rect::new(r.x - 9.0, r.y - 5.0, r.w + 18.0, layout::ROW - 5.0);
                    self.pane(card, 11.0, 0.075, WHITE, o)?;
                    let at = Rect::new(r.x, r.y + lower, r.w, r.h);
                    self.text(&name, at, 13.0, NORMAL, LEFT, GREY, o)?;
                    self.text(&value, at, 13.0, BOLD, RIGHT, WHITE, o)?;
                    let bar = Rect::new(r.x, r.y + 22.0, r.w, 4.0);
                    if share >= 0.0 {
                        self.meter(
                            bar,
                            share * arrive(f.open, start, 1.0),
                            [GOLD, CHAMPAGNE],
                            o,
                        )?;
                    }
                }
            }
            Ok(())
        })
    }

    pub(super) fn calendar(&self, f: &Frame, p: Rect) -> Result<()> {
        const TURN: f32 = 60.0;
        self.fitted(f, p, |f| {
            let t = arrive(f.open, SECOND.0, SECOND.1);
            let arrows = layout::month_arrows().into_iter();
            for (i, (r, glyph)) in arrows.zip([icon::LEFT, icon::RIGHT]).enumerate() {
                let hover = f.hover[PAGE + i];
                self.fill(r, r.h / 2.0, [1.0, 1.0, 1.0, 0.13], f.opacity * t * hover)?;
                self.icon(glyph, r, 11.0, mixed(GREY, WHITE, hover), f.opacity * t)?;
            }
            let first = system::first_weekday();
            for column in 0..7 {
                let r = layout::month_cell(0, column);
                let name = system::weekday_name(first + column as i32);
                self.text(&name, r, 11.5, NORMAL, CENTER, GREY, f.opacity * t)?;
            }
            for by in [f.month.floor(), f.month.floor() + 1.0] {
                let away = by - f.month;
                let o = f.opacity * (1.0 - away.abs() * 1.6).max(0.0);
                if o > 0.0 {
                    self.shifted((away * TURN, 0.0), || self.month(f, p, by as i32, first, o))?;
                }
            }
            Ok(())
        })
    }

    pub(super) fn tools(&self, f: &Frame, p: Rect) -> Result<()> {
        self.fitted(f, p, |f| {
            let part = |(start, end)| arrive(f.open, start, end);
            let buttons = layout::timer_buttons();
            let t = part(TITLE);
            let time = Rect::new(p.x + 24.0, p.y + 12.0, 190.0, 46.0);
            let time = slid(time, 14.0 * (1.0 - t));
            let tint = mixed(GREY, WHITE, f.timer_set);
            let label = timer_text(f);
            self.metal.set(f.timer_set);
            let drawn = self.text(&label, time, 36.0, BOLD, LEFT, tint, f.opacity * t);
            self.metal.set(0.0);
            drawn?;

            let t = part(SECOND);
            let o = f.opacity * t * (0.35 + 0.65 * f.timer_set);
            for spot in [4, 5] {
                let r = slid(buttons[spot], 14.0 * (1.0 - t));
                let light = 0.13 + 0.12 * f.hover[PAGE + spot] * f.timer_set;
                self.pane(r, r.h / 2.0, light, WHITE, o)?;
                if spot == 5 {
                    self.icon(icon::RESET, r, 14.0, WHITE, o)?;
                } else {
                    let middle = (r.center_x(), r.y + r.h / 2.0);
                    self.coin(r, [CHAMPAGNE, GOLD], o * f.timer_set)?;
                    let tint = mixed(WHITE, INK, f.timer_set);
                    self.scaled(0.62, middle, || {
                        self.control(Control::PlayPause, 1.0 - f.ticking, r, tint, o)
                    })?;
                }
            }
            let bar = Rect::new(p.x + 24.0, p.y + 66.0, p.w - 48.0, 4.0);
            self.meter(bar, f.timer * part(LAST), [GOLD, CHAMPAGNE], f.opacity * t)?;

            for (i, minutes) in TIMER_STEPS.iter().enumerate() {
                let start = THIRD.0 + 0.05 * i as f32;
                let t = arrive(f.open, start, start + 0.4);
                let mut r = buttons[i];
                r.y += 8.0 * (1.0 - t);
                self.button(
                    &format!("+{minutes} min"),
                    r,
                    f.hover[PAGE + i],
                    f.opacity * t,
                )?;
            }
            self.power_row(f)
        })
    }

    pub(super) fn clipboard(&self, f: &Frame, p: Rect) -> Result<()> {
        self.fitted(f, p, |f| {
            let t = arrive(f.open, TITLE.0, TITLE.1);
            let o = f.opacity * t;
            let title = Rect::new(p.x + 24.0, p.y + 12.0 + 6.0 * (1.0 - t), 200.0, 22.0);
            self.text("Copied", title, 14.0, BOLD, LEFT, WHITE, o)?;
            let seen = ease((f.clips_gone - 0.5) / 0.5);
            let r = slid(layout::clip_row(0), 10.0);
            self.text("Nothing yet", r, 13.0, NORMAL, LEFT, GREY, o * seen)?;
            let o = o * (1.0 - ease(f.clips_gone / 0.5));
            let hover = f.hover[PAGE + CLEAR];
            let clear = layout::clear_button();
            self.fill(clear, clear.h / 2.0, [1.0, 1.0, 1.0, 0.13], o * hover)?;
            self.icon(icon::CLEAR, clear, 13.0, mixed(GREY, WHITE, hover), o)?;

            let clips = f.model.clips.iter().chain(&f.model.clips_going);
            for (i, clip) in clips.enumerate() {
                let start = 0.18 + 0.05 * i as f32;
                let t = arrive(f.open, start, start + 0.4);
                let new = if i == 0 { 1.0 + f.clips_moved } else { 1.0 };
                let o = f.opacity * t * new.clamp(0.0, 1.0) * (1.0 - ease(f.clips_gone / 0.5));
                let mut r = layout::clip_row(i);
                r.y += 8.0 * (1.0 - t) + f.clips_moved * layout::CLIP;
                let hover = f.hover[PAGE + i];
                self.pane(
                    r,
                    9.0,
                    0.07 + 0.11 * hover,
                    mixed(WHITE, CHAMPAGNE, hover),
                    o,
                )?;
                let words = Rect::new(r.x + 10.0, r.y, r.w - 46.0, r.h);
                self.text(one_line(clip), words, 13.0, NORMAL, LEFT, WHITE, o)?;
            }
            let mut r = layout::clip_row(0);
            r.y += (f.clip + f.clips_moved) * layout::CLIP;
            let tick = Rect::new(r.x + r.w - 30.0, r.y, 22.0, r.h);
            let there = f.clip_seen * (1.0 - ease(f.clips_gone / 0.5));
            let o = f.opacity * there * arrive(f.open, 0.3, 0.8);
            self.icon(icon::TICK, tick, 12.0, GREEN, o)
        })
    }

    // the question takes the place of the buttons
    pub(super) fn power_row(&self, f: &Frame) -> Result<()> {
        let t = arrive(f.open, 0.45, 0.95);
        let places = layout::power_buttons().map(|mut r| {
            r.y += 8.0 * (1.0 - t);
            r
        });
        let o = f.opacity * t * (1.0 - ease(f.asking / 0.5));
        if o > 0.0 {
            for (r, (spot, glyph, label)) in places.into_iter().zip([
                (LOCK, icon::LOCK, "Lock"),
                (SLEEP, icon::SLEEP, "Sleep"),
                (RESTART, icon::POWER, "Restart"),
            ]) {
                const GAP: f32 = 7.0;
                const SIZE: f32 = 13.0;
                self.button("", r, f.hover[PAGE + spot], o)?;
                let words = self.text_width(label, SIZE)?;
                let left = r.center_x() - (SIZE + GAP + words) / 2.0;
                self.icon(glyph, Rect::new(left, r.y, SIZE, r.h), SIZE, WHITE, o)?;
                let at = Rect::new(left + SIZE + GAP, r.y, words + 2.0, r.h);
                self.text(label, at, SIZE, BOLD, LEFT, WHITE, o)?;
            }
        }
        let o = f.opacity * t * ease((f.asking - 0.5) / 0.5);
        if o > 0.0 {
            let [question, sure, cancel] = places;
            self.text("Restart now?", question, 13.0, BOLD, LEFT, WHITE, o)?;
            let [r, g, b, _] = RED;
            let light = 0.55 + 0.25 * f.hover[PAGE + SURE];
            self.fill(sure, sure.h / 2.0, [r, g, b, light], o)?;
            self.text("Restart", sure, 13.0, BOLD, CENTER, WHITE, o)?;
            self.button("Cancel", cancel, f.hover[PAGE + CANCEL], o)?;
        }
        Ok(())
    }

    pub(super) fn month(
        &self,
        f: &Frame,
        p: Rect,
        by: i32,
        first: i32,
        opacity: f32,
    ) -> Result<()> {
        let today = f.model.today;
        let (year, month) = calendar::shifted(today, by);
        let t = arrive(f.open, TITLE.0, TITLE.1);
        let title = Rect::new(p.x, p.y + 12.0 + 6.0 * (1.0 - t), p.w, 22.0);
        let name = system::month_title(year, month);
        self.text(&name, title, 14.0, BOLD, CENTER, WHITE, opacity * t)?;
        let start = (calendar::weekday(year, month, 1) - first).rem_euclid(7);
        for day in 1..=calendar::days_in(year, month) {
            let cell = (start + day - 1) as usize;
            let (row, column) = (cell / 7 + 1, cell % 7);
            let at = 0.15 + 0.06 * row as f32;
            let t = arrive(f.open, at, at + 0.4);
            let mut r = layout::month_cell(row, column);
            r.y += 8.0 * (1.0 - t);
            let is_today = by == 0 && day == today.day;
            let tint = if is_today {
                let dot = Rect::new(r.center_x() - 10.5, r.y, 21.0, 21.0);
                self.coin(dot, [CHAMPAGNE, GOLD], opacity * t)?;
                INK
            } else if column as i32 == (5 - first).rem_euclid(7)
                || column as i32 == (6 - first).rem_euclid(7)
            {
                GREY
            } else {
                WHITE
            };
            let weight = if is_today { BOLD } else { NORMAL };
            let label = day.to_string();
            self.text(&label, r, 12.5, weight, CENTER, tint, opacity * t)?;
        }
        Ok(())
    }
}

pub(super) fn amount(bytes: u64) -> String {
    let gb = bytes as f64 / 1_073_741_824.0;
    if gb >= 1000.0 {
        format!("{:.1} TB", gb / 1024.0)
    } else if gb >= 10.0 {
        format!("{gb:.0} GB")
    } else {
        format!("{gb:.1} GB")
    }
}

// name, value and how full the bar is, below 0 without one
pub(super) fn describe(f: &Frame, cell: Fact) -> (String, String, f32) {
    let [cpu, memory, first, second, down, up, gpu, degrees, charge, zone, fan] = f.stats;
    let percent = |share: f32| format!("{:.0}%", share * 100.0);
    let celsius = |share: f32| format!("{:.0}\u{b0}C", share * 100.0);
    let (name, value, share) = match cell {
        Fact::Cpu => ("CPU", percent(cpu), cpu),
        Fact::Memory => ("RAM", percent(memory), memory),
        Fact::Gpu => ("GPU", percent(gpu), gpu),
        Fact::GpuHeat => ("GPU heat", celsius(degrees), degrees),
        Fact::Download => ("Download", speed_text(down), down),
        Fact::Upload => ("Upload", speed_text(up), up),
        Fact::Drive(i) => {
            let drive = f.model.stats.sensors.drives[i].unwrap_or_default();
            let free = format!("{} free", amount(drive.free));
            let name = match drive.letter {
                // linux has folders instead of letters
                '/' => "Disk".to_owned(),
                '~' => "Home".to_owned(),
                letter => format!("{letter}:"),
            };
            return (name, free, [first, second][i]);
        }
        Fact::Battery => {
            let battery = f.model.battery.unwrap_or_default();
            let more = match battery.minutes {
                _ if battery.is_full() => ", fully charged".to_owned(),
                _ if battery.plugged_in => ", charging".to_owned(),
                Some(minutes) => format!(", {} left", minutes_text(minutes)),
                None => String::new(),
            };
            ("Battery", percent(charge) + &more, charge)
        }
        Fact::ZoneHeat => ("Board heat", celsius(zone), zone),
        Fact::Fan => {
            let rpm = (fan * FASTEST_FAN / 10.0).round() * 10.0;
            ("GPU fan", format!("{rpm:.0} rpm"), fan)
        }
        Fact::Uptime => {
            let minutes = f.model.stats.uptime_minutes;
            ("Running for", uptime_text(minutes), -1.0)
        }
    };
    (name.to_owned(), value, share)
}

use super::*;
use crate::model::MOST_MEMORY;
use crate::ui::dots::{COLUMNS, ROWS};
use crate::ui::layout::NUMBER;

const PITCH: f32 = 5.9;
const LAMP: f32 = 2.25;
// from one digit to the next, in lamps
const DIGIT: f32 = 6.2;
const DARK: Color = [1.0, 1.0, 1.0, 0.095];
const FULL: Color = [1.0, 0.42, 0.33, 1.0];
const SMALL: f32 = 13.0;

impl Renderer {
    pub(super) fn system(&self, f: &Frame, p: Rect) -> Result<()> {
        self.fitted(f, p, |f| {
            let (x, y) = (p.x, p.y - layout::STRIP);
            // first it fades, then the others move over
            let gpu = second_half(f.seen(Gauge::Gpu));
            let gone = 1.0 - first_half(f.seen(Gauge::Gpu));
            let line = |i: f32, seen: f32| {
                let at = Rect::new(x + 114.0 + i * NUMBER, y + 54.0, 1.0, 78.0);
                self.fill(at, 0.0, TRACK, f.opacity * seen * arrive(f.open, 0.2, 0.6))
            };
            line(0.0, 1.0)?;
            line(1.0, gpu)?;
            let columns = [
                ("CPU %", 0.0, 1.0, [Gauge::CpuHeat, Gauge::CpuSpeed]),
                ("GPU %", 1.0, gpu, [Gauge::GpuHeat, Gauge::GpuMemory]),
                ("RAM %", 2.0 - gone, 1.0, [Gauge::Memory, Gauge::Memory]),
            ];
            for (i, (name, column, seen, more)) in columns.into_iter().enumerate() {
                let start = 0.1 + 0.07 * i as f32;
                let t = arrive(f.open, start, start + 0.4);
                let o = f.opacity * t * seen;
                if o <= 0.0 {
                    continue;
                }
                let x = x + 31.0 + column * NUMBER + 14.0 * (1.0 - t);
                self.number(&f.dots[i], (x, y + 56.0), (f.open - start) / 0.5, o)?;
                let label = Rect::new(x - 2.0, y + 98.5, 90.0, 20.0);
                self.text(name, label, 12.5, NORMAL, LEFT, GREY, o)?;
                let [first, second] = more;
                let place = (x - 2.0, y + 127.5);
                if first == second {
                    let used = f.of(first) * f.model.stats.memory_size as f32;
                    self.pair("Used", &amount(used as u64), place, o)?;
                    continue;
                }
                // one is gone before the other comes in
                for gauge in more {
                    let (name, value) = worded(f, gauge);
                    self.pair(name, &value, place, o * second_half(f.seen(gauge)))?;
                }
            }
            self.storage(f, layout::storage_card(gone))?;
            self.foot(f, (x, y))
        })
    }

    fn number(&self, dots: &Dots, (x, y): (f32, f32), opened: f32, opacity: f32) -> Result<()> {
        let dark = self.brush(DARK, opacity)?;
        let bright = self.brush(CHAMPAGNE, opacity)?;
        let lamp = |column: f32, row: usize, lit: f32| -> Result<()> {
            let at = point(x + column * PITCH, y + row as f32 * PITCH);
            let spot = D2D1_ELLIPSE {
                point: at,
                radiusX: LAMP,
                radiusY: LAMP,
            };
            // they light up from the left when the page opens
            let lit = ease(lit * ((opened - column * 0.03) / 0.5).clamp(0.0, 1.0));
            let mixed_one;
            let brush = match lit {
                0.0 => &dark,
                1.0 => &bright,
                _ => {
                    mixed_one = self.brush(mixed(DARK, CHAMPAGNE, lit), opacity)?;
                    &mixed_one
                }
            };
            unsafe { self.canvas.target.FillEllipse(&spot, brush) };
            Ok(())
        };
        let hundred = ease(dots.hundred());
        if hundred > 0.0 {
            let bright = self.brush(CHAMPAGNE, opacity * hundred)?;
            for row in 0..ROWS {
                let spot = D2D1_ELLIPSE {
                    point: point(x, y + row as f32 * PITCH),
                    radiusX: LAMP,
                    radiusY: LAMP,
                };
                unsafe { self.canvas.target.FillEllipse(&spot, &bright) };
            }
        }
        for digit in 0..2 {
            let from = digit as f32 * DIGIT + hundred * 2.1;
            for (i, lit) in dots.lamps(digit).iter().enumerate() {
                lamp(from + (i % COLUMNS) as f32, i / COLUMNS, *lit)?;
            }
        }
        Ok(())
    }

    // a grey word and a white number behind it, around the middle of a line
    fn pair(&self, name: &str, value: &str, (x, y): (f32, f32), opacity: f32) -> Result<()> {
        if opacity <= 0.0 {
            return Ok(());
        }
        let r = Rect::new(x, y - 10.0, 200.0, 20.0);
        self.text(name, r, SMALL, NORMAL, LEFT, GREY, opacity)?;
        let r = slid(r, self.plain_width(name)? + 4.0);
        self.text(value, r, SMALL, BOLD, LEFT, WHITE, opacity)
    }

    fn plain_width(&self, text: &str) -> Result<f32> {
        let font = self.font(SMALL);
        text_width(&self.line(font, text, 1000.0, 20.0, SMALL, NORMAL, LEFT)?)
    }

    fn storage(&self, f: &Frame, card: Rect) -> Result<()> {
        let t = arrive(f.open, 0.28, 0.7);
        let card = slid(card, 14.0 * (1.0 - t));
        let o = f.opacity * t;
        self.pane(card, 18.0, 0.13 + 0.05 * f.hover[PAGE], WHITE, o)?;
        let count = f.drives.len();
        let pages = count.div_ceil(layout::DRIVES);
        let o = o * f.drives_seen;
        let rows = || {
            for (i, shown) in f.drives.iter().enumerate() {
                let away = (i / layout::DRIVES) as f32 - f.drives_page;
                if away.abs() < 1.0 {
                    let mut r = layout::drive_row(card, count, i);
                    r.y -= f.drives_page * card.h;
                    let grown = arrive(f.open, 0.35 + 0.04 * (i % layout::DRIVES) as f32, 1.0);
                    self.drive(shown, r, count, grown, o * (1.0 - ease(away.abs())))?;
                }
            }
            Ok(())
        };
        if f.drives_page.fract() == 0.0 {
            rows()?;
        } else {
            self.inside(card, 18.0, rows)?;
        }
        if pages < 2 {
            return Ok(());
        }
        for page in 0..pages {
            let near = 1.0 - (page as f32 - f.drives_page).abs().min(1.0);
            let on_it = f.drives.iter().skip(page * layout::DRIVES);
            let fullest = on_it.take(layout::DRIVES).map(|d| d.used.value / 100.0);
            let full = fullest.map(nearly_full).fold(0.0, f32::max);
            let up = page as f32 - (pages as f32 - 1.0) / 2.0;
            let (x, y) = (card.x + card.w - 10.5, card.y + card.h / 2.0 + up * 9.0);
            let size = 3.4 + 1.2 * near;
            let r = Rect::new(x - size / 2.0, y - size / 2.0, size, size);
            let tint = mixed(mixed(TRACK, [1.0; 4], 0.1), CHAMPAGNE, near);
            self.fill(r, size / 2.0, mixed(tint, FULL, full * (1.0 - near)), o)?;
        }
        Ok(())
    }

    fn drive(&self, shown: &Shown, r: Rect, count: usize, grown: f32, o: f32) -> Result<()> {
        let drive = &shown.drive;
        let tight = count == 3 || count > 4;
        let (size, bar, below) = if tight {
            (12.0, 4.0, 15.0)
        } else {
            (SMALL, 5.0, 17.0)
        };
        let free = match count {
            0..=3 => format!("{} free", amount(drive.free)),
            _ => amount(drive.free),
        };
        let line = Rect::new(r.x, r.y - 4.5, r.w, 20.0);
        self.text(&free, line, size, BOLD, RIGHT, WHITE, o)?;
        let left = Rect::new(r.x, line.y, r.w - self.text_width(&free, size)? - 6.0, 20.0);
        self.text(&drive.name, left, size, NORMAL, LEFT, GREY, o)?;
        let used = shown.used.value / 100.0;
        let full = nearly_full(used);
        let tints = [mixed(GOLD, FULL, full), mixed(CHAMPAGNE, FULL, full)];
        let at = Rect::new(r.x, r.y + below, r.w, bar);
        self.meter(at, used * grown, tints, o)?;
        if count == 1 {
            let taken = drive.total.saturating_sub(drive.free);
            let text = format!("{} of {} used", amount(taken), amount(drive.total));
            let line = Rect::new(r.x, at.y + 8.0, r.w, 20.0);
            self.text(&text, line, 12.0, NORMAL, LEFT, GREY, o)?;
        }
        Ok(())
    }

    fn foot(&self, f: &Frame, (x, y): (f32, f32)) -> Result<()> {
        const SPEEDS: f32 = 86.0;
        let t = arrive(f.open, 0.42, 0.95);
        let o = f.opacity * t;
        self.fill(Rect::new(x + 29.0, y + 149.5, 542.0, 1.0), 0.0, TRACK, o)?;
        let middle = y + 168.5 + 6.0 * (1.0 - t);
        let mut at = x + 29.0;
        for gauge in [Gauge::CaseHeat, Gauge::BoardHeat] {
            let (name, value) = worded(f, gauge);
            let seen = f.seen(gauge);
            self.pair(name, &value, (x + 29.0, middle), o * second_half(seen))?;
            at = at.max(x + 29.0 + 112.0 * first_half(seen));
        }
        let tint = self.brush(CHAMPAGNE, o)?.into();
        for (gauge, down) in [(Gauge::Down, 1.0), (Gauge::Up, -1.0)] {
            let to = |dx: f32, dy: f32| point(at + 5.5 + dx, middle + dy * down);
            self.stroke(&[to(0.0, -5.0), to(0.0, 5.0)], 1.2, &tint)?;
            self.stroke(&[to(-3.7, 1.3), to(0.0, 5.0), to(3.7, 1.3)], 1.2, &tint)?;
            let r = Rect::new(at + 16.0, middle - 10.0, 100.0, 20.0);
            self.text(&speed_text(f.of(gauge)), r, SMALL, BOLD, LEFT, WHITE, o)?;
            at += SPEEDS;
        }
        let battery = f.seen(Gauge::Charge);
        if battery > 0.0 {
            self.battery(f, (at + 2.0, middle), o * battery)?;
        }
        let name = if f.model.battery.is_some() {
            "On for"
        } else {
            "Running for"
        };
        let value = uptime_text(f.model.stats.uptime_minutes);
        let r = Rect::new(x + 371.0, middle - 10.0, 200.0, 20.0);
        self.text(&value, r, SMALL, BOLD, RIGHT, WHITE, o)?;
        let r = slid(r, -self.text_width(&value, SMALL)? - 7.0);
        self.text(name, r, SMALL, NORMAL, RIGHT, GREY, o)
    }

    fn battery(&self, f: &Frame, (x, y): (f32, f32), opacity: f32) -> Result<()> {
        let battery = f.model.battery.unwrap_or_default();
        let charge = f.of(Gauge::Charge).clamp(0.0, 1.0);
        self.fill(Rect::new(x, y - 5.0, 19.0, 10.0), 3.0, TRACK, opacity)?;
        self.fill(Rect::new(x + 20.0, y - 2.0, 1.6, 4.0), 0.8, TRACK, opacity)?;
        let inside = Rect::new(x + 1.5, y - 3.5, 2.0 + 14.0 * charge, 7.0);
        let tint = charge_tint(battery);
        let tint = if tint == WHITE { CHAMPAGNE } else { tint };
        self.fill(inside, 1.8, tint, opacity)?;
        let more = match battery.minutes {
            _ if battery.is_full() => ", full".to_owned(),
            _ if battery.plugged_in => ", charging".to_owned(),
            Some(minutes) if minutes >= 600 => format!(", {} h left", minutes / 60),
            Some(minutes) => format!(", {} left", minutes_text(minutes)),
            None => String::new(),
        };
        let text = format!("{:.0}%{more}", charge * 100.0);
        let r = Rect::new(x + 27.0, y - 10.0, 160.0, 20.0);
        self.text(&text, r, SMALL, BOLD, LEFT, WHITE, opacity)
    }
}

fn first_half(seen: f32) -> f32 {
    ease(seen * 2.0)
}

fn second_half(seen: f32) -> f32 {
    ease(seen * 2.0 - 1.0)
}

// 0 while there is room, 1 when there is hardly any
fn nearly_full(used: f32) -> f32 {
    ease((used - 0.86) / 0.05)
}

fn worded(f: &Frame, gauge: Gauge) -> (&'static str, String) {
    let value = f.of(gauge);
    let celsius = || format!("{:.0}\u{b0}C", value * 100.0);
    match gauge {
        Gauge::CpuSpeed => ("At", format!("{:.1} GHz", value * 10.0)),
        Gauge::GpuMemory => ("Uses", amount((value * MOST_MEMORY) as u64)),
        Gauge::CaseHeat => ("Case heat", celsius()),
        Gauge::BoardHeat => ("Board heat", celsius()),
        _ => ("Heat", celsius()),
    }
}

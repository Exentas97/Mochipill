use std::process::{Command, Stdio};
use std::rc::Rc;

use x11rb::connection::Connection;
use x11rb::protocol::xproto::*;
use x11rb::protocol::Event as Sent;
use x11rb::{CURRENT_TIME, NONE};

use island::features::weather::{self, Place};
use island::platform::draw::*;
use island::platform::system::now;
use island::platform::x::X;
use island::settings::Settings;
use island::ui::anim::Spring;

use crate::app::Action;
use crate::window::{Glass, Screen};

const WIDTH: f32 = 272.0;
const ROW: f32 = 34.0;
const LINE: f32 = 11.0;
const EDGE: f32 = 7.0;
const TICK: &str = "\u{E73E}";
// closes by itself when the pointer stays away
const AWAY: f64 = 1.5;

const GOLD: [f32; 3] = [1.0, 0.86, 0.62];
const WHITE: [f32; 3] = [0.96, 0.96, 0.98];

enum Row {
    Item(String, bool, Action),
    Line,
}

impl Row {
    fn height(&self) -> f32 {
        match self {
            Self::Item(..) => ROW,
            Self::Line => LINE,
        }
    }
}

pub struct Menu {
    x: Rc<X>,
    glass: Glass,
    canvas: Canvas,
    scale: f32,
    rows: Vec<Row>,
    under: Option<usize>,
    // where the light behind the row is, and how bright
    light: Spring,
    glow: Spring,
    open: Spring,
    left_at: Option<f64>,
    last: f64,
    pub chosen: Option<Action>,
}

fn rows(settings: &Settings, update: bool) -> Vec<Row> {
    let item = |label: &str, on, action| Row::Item(label.to_owned(), on, action);
    let changed = |change: &dyn Fn(&mut Settings)| {
        let mut new = settings.clone();
        change(&mut new);
        Action::Change(new)
    };
    let mut rows = Vec::new();
    if update {
        rows.push(item("Update later", false, Action::UpdateLater));
        rows.push(Row::Line);
    }
    match &settings.place {
        None => rows.push(item("Weather: choose city...", false, Action::ChooseCity)),
        Some(place) => {
            let label = format!("Change city ({})...", place.name);
            rows.push(item(&label, false, Action::ChooseCity));
            let action = changed(&|s| s.fahrenheit = !s.fahrenheit);
            rows.push(item("Fahrenheit", settings.fahrenheit, action));
            let action = changed(&|s| s.effects = !s.effects);
            rows.push(item("Rain, snow and stars", settings.effects, action));
            let action = changed(&|s| s.place = None);
            rows.push(item("Turn weather off", false, action));
        }
    }
    rows.push(Row::Line);
    rows.push(item("Quit", false, Action::Quit));
    rows
}

impl Menu {
    pub fn open(
        x: &Rc<X>,
        screen: Screen,
        at: (i32, i32),
        settings: &Settings,
        update: bool,
    ) -> Result<Self> {
        let rows = rows(settings, update);
        let scale = screen.dpi as f32 / 96.0;
        let height = rows.iter().map(Row::height).sum::<f32>() + EDGE * 2.0;
        let width = (WIDTH * scale).ceil() as i32;
        let height = (height * scale).ceil() as i32;
        let events = EventMask::POINTER_MOTION
            | EventMask::LEAVE_WINDOW
            | EventMask::BUTTON_PRESS
            | EventMask::BUTTON_RELEASE;
        let glass = Glass::new(x, events)?;
        let left = (at.0 - width / 2).clamp(screen.x, (screen.x + screen.w - width).max(screen.x));
        let top = at.1.min(screen.y + screen.h - height).max(screen.y);
        glass.place(left, top, width, height)?;
        glass.show();
        // clicks next to it come here too, and close it
        let mask = EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE | EventMask::POINTER_MOTION;
        let mode = GrabMode::ASYNC;
        x.conn
            .grab_pointer(true, glass.id, mask, mode, mode, NONE, NONE, CURRENT_TIME)?;
        x.conn.flush()?;
        let mut open = Spring::smooth(0.0);
        open.target = 1.0;
        Ok(Self {
            x: x.clone(),
            glass,
            canvas: Canvas::new(width, height, screen.dpi as f32)?,
            scale,
            rows,
            under: None,
            light: Spring::quick(EDGE),
            glow: Spring::quick(0.0),
            open,
            left_at: None,
            last: now(),
            chosen: None,
        })
    }

    pub fn hear(&mut self, sent: &Sent) {
        match sent {
            Sent::MotionNotify(e) if e.event == self.glass.id => self.point(e.event_x, e.event_y),
            Sent::LeaveNotify(e) if e.event == self.glass.id => {
                self.under = None;
                self.left_at.get_or_insert_with(now);
            }
            Sent::ButtonPress(e) if e.event != self.glass.id => self.close(),
            Sent::ButtonPress(e) => {
                self.point(e.event_x, e.event_y);
                // left_at is set while the pointer is outside
                if self.left_at.is_some() {
                    self.close();
                }
            }
            Sent::ButtonRelease(e) if e.event == self.glass.id && e.detail == 1 => {
                self.point(e.event_x, e.event_y);
                if let Some(Row::Item(_, _, action)) = self.under.map(|i| &self.rows[i]) {
                    if self.open.target > 0.0 {
                        self.chosen = Some(action.clone());
                    }
                    self.close();
                }
            }
            _ => {}
        }
    }

    fn point(&mut self, x: i16, y: i16) {
        let (x, y) = (f32::from(x) / self.scale, f32::from(y) / self.scale);
        let height = self.canvas.height as f32 / self.scale;
        if !(0.0..WIDTH).contains(&x) || !(0.0..height).contains(&y) {
            self.under = None;
            self.left_at.get_or_insert_with(now);
            return;
        }
        self.left_at = None;
        self.under = row_at(&self.rows, y);
    }

    fn close(&mut self) {
        self.open.target = 0.0;
        let _ = self.x.conn.ungrab_pointer(CURRENT_TIME);
    }

    pub fn is_gone(&self) -> bool {
        self.open.target == 0.0 && self.open.settled()
    }

    pub fn tick(&mut self) -> Result<()> {
        let now = now();
        let dt = (now - self.last) as f32;
        self.last = now;
        if self.left_at.is_some_and(|left| now - left > AWAY) && self.open.target > 0.0 {
            self.close();
        }
        self.glow.target = if self.under.is_some() { 1.0 } else { 0.0 };
        if let Some(i) = self.under {
            let top = EDGE + self.rows[..i].iter().map(Row::height).sum::<f32>();
            // comes up in place, then follows
            if self.glow.value < 0.05 {
                self.light.value = top;
            }
            self.light.target = top;
        }
        for spring in [&mut self.glow, &mut self.light, &mut self.open] {
            spring.step(dt);
        }
        self.draw()?;
        let open = self.open.value.clamp(0.0, 1.0);
        let up = (1.0 - open) * 6.0 * self.scale;
        self.glass.present(self.canvas.pixels(), up as usize, open)
    }

    fn draw(&self) -> Result<()> {
        let canvas = &self.canvas;
        let paint = &canvas.target;
        let brush = |[r, g, b]: [f32; 3], a| {
            paint.CreateSolidColorBrush(&D2D1_COLOR_F { r, g, b, a }, None)
        };
        let round = |left: f32, top: f32, right: f32, bottom: f32, radius: f32| D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left,
                top,
                right,
                bottom,
            },
            radiusX: radius,
            radiusY: radius,
        };
        let height = canvas.height as f32 / self.scale;
        canvas.begin(0, canvas.width)?;
        let panel = round(0.5, 0.5, WIDTH - 0.5, height - 0.5, 14.0);
        let stop = |position, [r, g, b]: [f32; 3]| D2D1_GRADIENT_STOP {
            position,
            color: D2D1_COLOR_F { r, g, b, a: 1.0 },
        };
        let stops = [
            stop(0.0, [0.1, 0.115, 0.19]),
            stop(1.0, [0.045, 0.045, 0.075]),
        ];
        let past = D2D1_EXTEND_MODE_CLAMP;
        let stops = paint.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, past)?;
        let ends = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
            startPoint: D2D_POINT_2F::default(),
            endPoint: D2D_POINT_2F { x: 0.0, y: height },
        };
        let glass = paint.CreateLinearGradientBrush(&ends, None, &stops)?;
        paint.FillRoundedRectangle(&panel, &glass);
        paint.DrawRoundedRectangle(&panel, &brush(GOLD, 0.34)?, 1.0, None);
        let top = self.light.value;
        let lit = round(EDGE, top, WIDTH - EDGE, top + ROW, 9.0);
        let glow = self.glow.value.clamp(0.0, 1.0);
        paint.FillRoundedRectangle(&lit, &brush(GOLD, 0.13 * glow)?);
        let mut top = EDGE;
        for row in &self.rows {
            match row {
                Row::Line => {
                    let y = top + LINE / 2.0;
                    let line = round(EDGE + 11.0, y - 0.5, WIDTH - EDGE - 11.0, y + 0.5, 0.5);
                    paint.FillRoundedRectangle(&line, &brush(GOLD, 0.16)?);
                }
                Row::Item(label, on, _) => {
                    let room = (WIDTH - EDGE * 2.0 - 50.0, ROW);
                    let at = D2D_POINT_2F {
                        x: EDGE + 13.0,
                        y: top,
                    };
                    let (normal, left) = (DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING);
                    let font = canvas.text_font;
                    let text = canvas.line(font, label, room, 13.5, normal, left, 0.0)?;
                    let clipped = D2D1_DRAW_TEXT_OPTIONS_CLIP;
                    paint.DrawTextLayout(at, &text, &brush(WHITE, 0.94)?, clipped);
                    if *on {
                        let center = DWRITE_TEXT_ALIGNMENT_CENTER;
                        let font = canvas.icon_font;
                        let room = (20.0, ROW);
                        let tick = canvas.line(font, TICK, room, 14.0, normal, center, 0.0)?;
                        let at = D2D_POINT_2F {
                            x: WIDTH - EDGE - 32.0,
                            y: top,
                        };
                        paint.DrawTextLayout(at, &tick, &brush(GOLD, 1.0)?, clipped);
                    }
                }
            }
            top += row.height();
        }
        canvas.end()
    }
}

fn row_at(rows: &[Row], y: f32) -> Option<usize> {
    let mut top = EDGE;
    for (i, row) in rows.iter().enumerate() {
        if (top..top + row.height()).contains(&y) {
            return matches!(row, Row::Item(..)).then_some(i);
        }
        top += row.height();
    }
    None
}

// waits until a city was found or the window is closed
pub fn ask_for_city() -> Option<Place> {
    let mut question = "City to show the weather for:";
    loop {
        let city = ask(question)?;
        if city.trim().is_empty() {
            continue;
        }
        question = match weather::find(&city) {
            Ok(Some(place)) => return Some(place),
            Ok(None) => "Could not find that city. Try another name:",
            Err(_) => "No answer. Is the internet working?",
        };
    }
}

// with the little window tools of gnome or kde
fn ask(question: &str) -> Option<String> {
    const TITLE: &str = "Mochipill weather";
    let text = format!("--text={question}");
    let title = format!("--title={TITLE}");
    let gnome = ["--entry", &title, &text];
    let kde = ["--title", TITLE, "--inputbox", question];
    let run = |program: &str, words: &[&str]| {
        let mut command = Command::new(program);
        command.args(words).stderr(Stdio::null()).output().ok()
    };
    let answer = run("zenity", &gnome).or_else(|| run("kdialog", &kde))?;
    let good = answer.status.success();
    good.then(|| String::from_utf8_lossy(&answer.stdout).trim().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_nothing_to_click() {
        let rows = rows(&Settings::default(), false);
        assert_eq!(row_at(&rows, EDGE + 1.0), Some(0));
        assert_eq!(row_at(&rows, EDGE + ROW + 2.0), None);
        assert_eq!(row_at(&rows, EDGE + ROW + LINE + 2.0), Some(2));
        assert_eq!(row_at(&rows, 0.0), None);
    }

    #[test]
    fn a_switch_turns_around_what_is_set() {
        let settings = Settings {
            place: Some(Place::default()),
            ..Settings::default()
        };
        let rows = rows(&settings, false);
        let changed = rows.iter().find_map(|row| match row {
            Row::Item(label, _, Action::Change(new)) if label == "Fahrenheit" => Some(new),
            _ => None,
        });
        assert!(changed.unwrap().fahrenheit);
    }
}

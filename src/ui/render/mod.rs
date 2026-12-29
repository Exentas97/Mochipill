// one file for each thing that is drawn, they all belong to the renderer below
mod computer;
mod decor;
mod events;
mod glass;
mod newyear;
mod pages;
mod paint;
mod pills;
mod player;
mod services;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use crate::features::calendar;
use crate::features::quotes;
use crate::features::weather::{Sky, Weather};
use crate::model::{
    accent, minutes_text, speed_text, track_time, uptime_text, Art, Battery, Fact, Gauge, Media,
    Model, Note, Service, Sign, View, GAUGES, TIMER_STEPS,
};
use crate::model::{CANCEL, CLEAR, LOCK, RESTART, SLEEP, SURE};
use crate::platform::draw::{
    w, Canvas, ID2D1Bitmap, ID2D1Brush, ID2D1GradientStopCollection, ID2D1LinearGradientBrush,
    ID2D1SolidColorBrush, IDWriteTextLayout, Matrix3x2, Result, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
    D2D1_BITMAP_BRUSH_PROPERTIES, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
    D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, D2D1_BRUSH_PROPERTIES, D2D1_COLOR_F,
    D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_ELLIPSE, D2D1_EXTEND_MODE_CLAMP,
    D2D1_EXTEND_MODE_WRAP, D2D1_GAMMA_2_2, D2D1_GRADIENT_STOP,
    D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES, D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES,
    D2D1_ROUNDED_RECT, D2D_POINT_2F, D2D_RECT_F, D2D_SIZE_F, DWRITE_FONT_WEIGHT,
    DWRITE_FONT_WEIGHT_LIGHT, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD,
    DWRITE_TEXT_ALIGNMENT, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TEXT_METRICS, DWRITE_TEXT_RANGE, PCWSTR,
};
use crate::platform::system;
use crate::season::corner;
use crate::season::event::Event;
use crate::season::fir;
use crate::season::firework;
use crate::season::frost;
use crate::season::moon;
use crate::season::visit;
use crate::season::Season;
use crate::settings::ClockStyle;
use crate::ui::anim::{arrive, ease};
use crate::ui::dots::Dots;
use crate::ui::layout::{self, Control, Rect, CANVAS_H, CANVAS_W};
use crate::ui::light;
use crate::ui::motion::{Shown, CLEARED, HOVERS, PAGE, TABS, UPDATE, VOLUME};
use crate::ui::scene::{random, Scene};
use crate::ui::water::{self, Water};

use glass::*;
use pages::*;
use paint::*;
use pills::*;
use player::*;
use services::*;

type Color = [f32; 4];

const BLACK: Color = [0.0, 0.0, 0.0, 1.0];
const WHITE: Color = [1.0, 1.0, 1.0, 1.0];
const ORANGE: Color = [1.0, 0.62, 0.26, 1.0];
const MOONLIGHT: Color = [0.72, 0.80, 1.0, 1.0];
const SOFT_WHITE: Color = [0.86, 0.86, 0.88, 1.0];
const SUN: Color = [1.0, 0.80, 0.30, 1.0];
const MOON: Color = [0.80, 0.85, 1.0, 1.0];
const RAIN: Color = [0.52, 0.76, 1.0, 1.0];
const GREY: Color = [1.0, 1.0, 1.0, 0.60];
const TRACK: Color = [1.0, 1.0, 1.0, 0.18];
const GREEN: Color = [0.24, 0.86, 0.52, 1.0];
const CHAMPAGNE: Color = [1.0, 0.89, 0.68, 1.0];
const GOLD: Color = [0.80, 0.57, 0.30, 1.0];
const EMBER: Color = [1.0, 0.42, 0.22, 1.0];
const INK: Color = [0.10, 0.07, 0.04, 1.0];
const RED: Color = [1.0, 0.30, 0.27, 1.0];

// share of the opening each part takes: start, end
const TITLE: (f32, f32) = (CLEARED, 0.5);
const SECOND: (f32, f32) = (0.2, 0.62);
const THIRD: (f32, f32) = (0.32, 0.8);
const LAST: (f32, f32) = (0.42, 0.95);

const LEFT: DWRITE_TEXT_ALIGNMENT = DWRITE_TEXT_ALIGNMENT_LEADING;
const CENTER: DWRITE_TEXT_ALIGNMENT = DWRITE_TEXT_ALIGNMENT_CENTER;
const RIGHT: DWRITE_TEXT_ALIGNMENT = DWRITE_TEXT_ALIGNMENT_TRAILING;
const NORMAL: DWRITE_FONT_WEIGHT = DWRITE_FONT_WEIGHT_NORMAL;
const BOLD: DWRITE_FONT_WEIGHT = DWRITE_FONT_WEIGHT_SEMI_BOLD;

mod icon {
    pub const VOLUME: &str = "\u{E767}";
    pub const MUTE: &str = "\u{E74F}";
    pub const MUSIC: &str = "\u{E8D6}";
    pub const OPEN: &str = "\u{E8A7}";
    pub const HOME: &str = "\u{E80F}";
    pub const SYSTEM: &str = "\u{E9D9}";
    pub const LOCK: &str = "\u{E72E}";
    pub const SLEEP: &str = "\u{E708}";
    pub const POWER: &str = "\u{E7E8}";
    pub const CLIPBOARD: &str = "\u{E77F}";
    pub const CLEAR: &str = "\u{E74D}";
    pub const TICK: &str = "\u{E73E}";
    pub const CLOCK: &str = "\u{E823}";
    pub const SUN: &str = "\u{E706}";
    pub const MOON: &str = "\u{E708}";
    pub const ANSWER: &str = "\u{E717}";
    pub const HANG_UP: &str = "\u{E778}";
    pub const STAR: &str = "\u{E735}";
    pub const TIMER: &str = "\u{E916}";
    pub const BELL: &str = "\u{EA8F}";
    pub const RESET: &str = "\u{E72C}";
    pub const CALENDAR: &str = "\u{E787}";
    pub const LEFT: &str = "\u{E76B}";
    pub const RIGHT: &str = "\u{E76C}";
    pub const LOCKED: &str = "\u{E72E}";
    pub const UNLOCKED: &str = "\u{E785}";
    pub const DOWNLOAD: &str = "\u{E896}";
}

const NOTE_ICON: f32 = 15.0;
const NOTE_GAP: f32 = 9.0;
const DISPLAY_SIZE: f32 = 20.0;

#[derive(Clone, Copy)]
pub struct Frame<'a> {
    pub model: &'a Model,
    pub view: View,
    // the last change between small pills
    pub from: View,
    pub to: View,
    // the last big view, and how far open it is
    pub big: View,
    pub open: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
    pub opacity: f32,
    // 0 while the old view is in place, 1 once it is gone
    pub leaving: f32,
    pub cover: Rect,
    pub bars: Rect,
    pub art_opacity: f32,
    pub paused: f32,
    pub volume: f32,
    pub volume_seen: f32,
    // see Gauge
    pub stats: [f32; GAUGES],
    pub known: [f32; GAUGES],
    pub dots: &'a [Dots; 3],
    pub drives: &'a [Shown],
    pub drives_seen: f32,
    // sits between two while the card turns
    pub drives_page: f32,
    pub behind: f32,
    pub muted: f32,
    pub installing: f32,
    pub hover: [f32; HOVERS],
    pub strip: f32,
    // from the middle to the open tab
    pub tab: f32,
    // sits between two while the calendar turns
    pub month: f32,
    // what is left of the timer
    pub timer: f32,
    pub timer_set: f32,
    pub ticking: f32,
    // before a restart
    pub asking: f32,
    pub weather: f32,
    pub quote: f32,
    // 0 is obsidian
    pub glass: f32,
    // how visible the moving edge is
    pub colours: f32,
    pub scene: Option<Scene>,
    pub scene_seen: f32,
    // how far the home page has turned to ice
    pub winter: f32,
    pub season: Option<Season>,
    // the decoration in the top right corner
    pub corner: f32,
    pub corner_size: f32,
    // row of the tick, how visible it is, and rows still on their way down
    pub clip: f32,
    pub clip_seen: f32,
    pub clips_moved: f32,
    pub clips_gone: f32,
    // the big view that just made way for another
    pub last_big: View,
    pub swapped: f32,
    pub title_scroll: f32,
    pub now: f64,
    pub level: f32,
    pub time: &'a str,
    pub date: &'a str,
    pub pointer: Option<(f32, f32)>,
}

impl Frame<'_> {
    fn of(&self, gauge: Gauge) -> f32 {
        self.stats[gauge as usize]
    }

    // how visible it is
    fn seen(&self, gauge: Gauge) -> f32 {
        self.known[gauge as usize]
    }
}

type Face = (PCWSTR, DWRITE_FONT_WEIGHT);

#[derive(Default)]
struct Wording {
    text: String,
    old: String,
    face: Option<Face>,
    old_face: Option<Face>,
    since: f64,
}

struct Splash {
    service: Service,
    since: f64,
    water: Water,
    bitmap: Option<ID2D1Bitmap>,
}

const COVER_FADE: f64 = 0.35;
const WORDING_FADE: f64 = 0.4;

struct Cover {
    id: u64,
    bitmap: Option<ID2D1Bitmap>,
    accent: Option<[f32; 3]>,
}

pub struct Renderer {
    canvas: Canvas,
    cover: Option<Cover>,
    old_cover: Option<Cover>,
    cover_changed: f64,
    splash: Option<Splash>,
    // painted once
    corner: Option<(Season, ID2D1Bitmap)>,
    logo: Option<Cover>,
    old_logo: Option<Cover>,
    logo_changed: f64,
    wording: [Wording; 12],
    now: f64,
    // when the home page opened, so a visitor always starts from the edge
    visit_since: Option<f64>,
    // the snow on the small pill, kept while it is open
    heap: frost::Heap,
    #[cfg(windows)]
    winter: Option<ID2D1Bitmap>,
    newyear: Option<ID2D1Bitmap>,
    title_scroll: Cell<f32>,
    title_overflow: Cell<f32>,
    // instead of the usual font, while drawing the clock
    face: Cell<Option<Face>>,
    // how much the text shines like metal
    metal: Cell<f32>,
    grain: Option<ID2D1Bitmap>,
    // making one is slow, painting with it is not
    gradients: RefCell<HashMap<Vec<u32>, ID2D1GradientStopCollection>>,
    scale: f32,
}

impl Renderer {
    pub fn new(dpi: u32) -> Result<Self> {
        let scale = dpi as f32 / 96.0;
        let canvas = Canvas::new(
            (CANVAS_W * scale).ceil() as i32,
            (CANVAS_H * scale).ceil() as i32,
            dpi as f32,
        )?;
        Ok(Self {
            canvas,
            cover: None,
            old_cover: None,
            logo: None,
            old_logo: None,
            logo_changed: f64::NEG_INFINITY,
            cover_changed: f64::NEG_INFINITY,
            splash: None,
            corner: None,
            wording: Default::default(),
            now: 0.0,
            visit_since: None,
            heap: frost::Heap::default(),
            #[cfg(windows)]
            winter: None,
            newyear: None,
            title_scroll: Cell::new(0.0),
            title_overflow: Cell::new(0.0),
            face: Cell::new(None),
            metal: Cell::new(0.0),
            grain: None,
            gradients: RefCell::default(),
            scale: dpi as f32 / 96.0,
        })
    }

    pub fn title_overflow(&self) -> f32 {
        self.title_overflow.get()
    }

    pub fn canvas(&self) -> &Canvas {
        &self.canvas
    }

    pub fn size(&self) -> (i32, i32) {
        (self.canvas.width, self.canvas.height)
    }

    pub fn pixels(&self) -> &[u8] {
        self.canvas.pixels()
    }

    pub fn draw(&mut self, frame: &Frame) -> Result<()> {
        self.now = frame.now;
        if frame.model.frosty() {
            let pill = layout::pill(frame.top, frame.width, frame.height);
            // the strip above the pill, so sweeping does not open it
            let cursor = frame
                .pointer
                .filter(|&(_, y)| frame.open == 0.0 && y <= pill.y + 1.0 && y >= pill.y - 14.0);
            let along = cursor.map(|(x, _)| (x - pill.x) / pill.w);
            self.heap.step(frame.now, along);
        }
        if frame.view == View::Dashboard {
            self.visit_since.get_or_insert(frame.now);
        } else {
            self.visit_since = None;
        }
        self.update_cover(frame);
        self.update_logo(frame);
        self.update_wording(frame);
        self.update_splash(frame)?;
        self.update_corner(frame)?;
        if self.grain.is_none() {
            self.grain = Some(self.canvas.bitmap(GRAIN, GRAIN, &grain())?);
        }
        if self.newyear.is_none() && frame.model.new_year_picture() {
            self.newyear = Some(self.new_year_banner()?);
        }
        #[cfg(windows)]
        if self.winter.is_none() && frame.model.winter_picture() {
            // a jpeg and its mask are far smaller than one png
            let (colours, mask) = (
                include_bytes!("../../assets/winter.jpg"),
                include_bytes!("../../assets/winter-mask.png"),
            );
            let (w, h, mut pixels) = self.canvas.decode(colours, f32::MAX)?;
            let (_, _, mask) = self.canvas.decode(mask, f32::MAX)?;
            for (pixel, mask) in pixels.chunks_exact_mut(4).zip(mask.chunks_exact(4)) {
                let seen = u16::from(mask[0]);
                for part in pixel {
                    *part = (u16::from(*part) * seen / 255) as u8;
                }
            }
            self.winter = Some(self.canvas.bitmap(w, h, &pixels)?);
        }
        let (left, width) = layout::drawn(frame.width);
        let pixels = |length: f32| (length * self.scale).ceil() as i32;
        self.canvas.begin(pixels(left), pixels(width))?;
        let drawn = self.draw_island(frame);
        self.canvas.end()?;
        drawn
    }

    fn draw_island(&self, f: &Frame) -> Result<()> {
        let pill = layout::pill(f.top, f.width, f.height);
        let radius = layout::corner_radius(pill.h);
        self.halo(f, pill, radius)?;
        self.surface(f, pill, radius)?;
        self.sheen(pill, radius, f.glass)?;
        self.glow(f, pill, radius)?;
        self.corner(f, pill, radius)?;
        self.winter_glass(f, pill, radius)?;
        self.new_year(f, pill, radius)?;
        #[cfg(windows)]
        self.winter(f, pill, radius)?;
        if f.view != View::Connected {
            self.snow_inside(f, pill, radius)?;
        }
        let from = layout::target(f.from, f.model.room());
        let (old, new) = layout::roll(f.from, f.to, f.leaving);
        if f.view == View::Connected {
            self.hairline(pill, radius, f.glass)?;
            self.moving_edge(f, pill, radius)?;
            self.water(0.0);
            return self.contents(f, pill, old, new);
        }
        let draw = || {
            self.water(pill.y - from.y + old);
            let drawn = self.contents(f, pill, old, new);
            self.shift(0.0);
            drawn
        };
        let scenery = f.open > 0.0 && f.scene_seen > 0.0;
        if f.leaving < 1.0 || (f.open > 0.0 && f.open < 1.0) || scenery {
            self.inside(pill, radius, draw)?;
        } else {
            unsafe {
                self.canvas
                    .target
                    .PushAxisAlignedClip(&rect(pill), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            }
            let drawn = draw();
            unsafe { self.canvas.target.PopAxisAlignedClip() };
            drawn?;
        }
        self.hairline(pill, radius, f.glass)?;
        self.moving_edge(f, pill, radius)?;
        self.frost(f, pill, radius)
    }

    fn contents(&self, f: &Frame, pill: Rect, old: f32, new: f32) -> Result<()> {
        let place = |view| layout::target(view, f.model.room());
        let (from, to, big) = (place(f.from), place(f.to), place(f.big));
        let rolling = f.leaving < 1.0;
        let into_big = rolling && !layout::is_small(f.to);
        let shown = if into_big || f.open == 0.0 {
            1.0
        } else {
            1.0 - ease(layout::grown(f.width, to, big) / 0.5)
        };
        if shown > 0.0 {
            let small = Frame {
                opacity: f.opacity * shown,
                ..*f
            };
            if rolling {
                self.shift(pill.y - from.y + old);
                self.view(&small, f.from, from)?;
                self.edge(&small, f.from, from)?;
            }
            self.shift(pill.y - to.y + if rolling { new } else { 0.0 });
            let middle = (to.center_x(), to.y + to.h / 2.0);
            self.scaled(0.88 + 0.12 * shown, middle, || self.view(&small, f.to, to))?;
            self.edge(&small, f.to, to)?;
        }
        let rest = || {
            if f.open > 0.0 && !into_big {
                self.shift(pill.y - big.y);
                if f.swapped < 1.0 {
                    let old = Frame {
                        big: f.last_big,
                        open: 1.0,
                        opacity: 1.0 - ease(f.swapped / 0.5),
                        ..*f
                    };
                    self.view(
                        &old,
                        f.last_big,
                        layout::content_in(f.last_big, f.model.room()),
                    )?;
                }
                self.view(f, f.big, layout::content_in(f.big, f.model.room()))?;
                let seen = f.volume_seen * f.opacity * arrive(f.open, 0.3, 0.9);
                if seen > 0.0 && !layout::is_small(f.view) {
                    let edge = Rect::new(pill.x, big.y, pill.w, pill.h);
                    self.edge_light(edge, f.volume, WHITE, seen)?;
                }
                let grown = ease((f.width / big.w - 0.65) / 0.3);
                let strip = Rect::new(pill.x, big.y, pill.w, pill.h);
                self.tabs(f, strip, f.strip * grown)?;
            }
            self.shift(match () {
                () if !rolling => pill.y - layout::TOP,
                () if layout::cover(f.to).is_some() => pill.y - to.y + new,
                () => pill.y - from.y + old,
            });
            let drawn = self.artwork(f);
            self.shift(0.0);
            drawn
        };
        self.shift(0.0);
        let growing = f.open >= 1.0 && f.height < big.h - 0.5;
        if f.view == View::Connected || growing {
            return self.inside(pill, layout::corner_radius(pill.h), rest);
        }
        rest()
    }

    // true while `small` hands its text over to `big`
    fn carries(&self, f: &Frame, small: View, big: View) -> bool {
        (f.to, f.big) == (small, big) && f.open > 0.0 && f.leaving >= 1.0
    }

    fn view(&self, f: &Frame, view: View, p: Rect) -> Result<()> {
        match view {
            View::Clock => self.clock(f, p),
            View::Media | View::Song => self.media(f),
            View::Volume => self.volume(f, p),
            View::Power => self.power(f, p),
            View::Connected => self.connected(f, p),
            View::Note => self.note(f, p),
            View::Update => self.update(f, p),
            View::Game => self.game(f, p),
            View::Message => self.message(f, p),
            View::Call => self.call(f, p),
            View::Dashboard => self.dashboard(f, p),
            View::Player => self.player(f, p),
            View::System => self.system(f, p),
            View::Calendar => self.calendar(f, p),
            View::Tools => self.tools(f, p),
            View::Clipboard => self.clipboard(f, p),
        }
    }

    fn shift(&self, y: f32) {
        let transform = Matrix3x2 {
            M31: -self.canvas.left(),
            M32: y,
            ..Matrix3x2::identity()
        };
        unsafe { self.canvas.target.SetTransform(&transform) };
    }

    fn scaled(
        &self,
        scale: f32,
        middle: (f32, f32),
        draw: impl FnOnce() -> Result<()>,
    ) -> Result<()> {
        self.stretched((scale, scale), middle, draw)
    }

    fn stretched(
        &self,
        (wide, tall): (f32, f32),
        (x, y): (f32, f32),
        draw: impl FnOnce() -> Result<()>,
    ) -> Result<()> {
        let mut before = Matrix3x2::default();
        unsafe { self.canvas.target.GetTransform(&mut before) };
        let transform = Matrix3x2 {
            M11: before.M11 * wide,
            M22: before.M22 * tall,
            M31: before.M31 + before.M11 * x * (1.0 - wide),
            M32: before.M32 + before.M22 * y * (1.0 - tall),
            ..before
        };
        unsafe { self.canvas.target.SetTransform(&transform) };
        let drawn = draw();
        unsafe { self.canvas.target.SetTransform(&before) };
        drawn
    }

    fn grown(&self, f: &Frame) -> f32 {
        let place = |view| layout::target(view, f.model.room());
        layout::grown(f.width, place(f.to), place(f.big))
    }

    // text on its way from `small` to `r`, t from 0 to 1
    fn carried(
        &self,
        text: &str,
        (small, small_size): (Rect, f32),
        (r, size): (Rect, f32),
        t: f32,
        opacity: f32,
    ) -> Result<()> {
        let mix = |a: f32, b: f32| a + (b - a) * t;
        let x = mix(small.x, r.x);
        let middle = mix(small.y + small.h / 2.0, r.y + r.h / 2.0);
        let tall = mix(small_size, size) / size;
        // the two sizes can use different fonts, so match their widths too
        let shrunk = self.text_width(text, size)? * small_size / size;
        let fit = self.text_width(text, small_size)? / shrunk.max(1.0);
        let wide = tall * mix(fit, 1.0);
        let at = Rect::new(x, middle - r.h / 2.0, mix(small.w, r.w) / wide, r.h);
        self.stretched((wide, tall), (x, middle), || {
            self.text(text, at, size, BOLD, LEFT, WHITE, opacity)
        })
    }

    // moves and grows with the cover
    fn beside_cover(
        &self,
        f: &Frame,
        p: Rect,
        draw: impl FnOnce(&Frame) -> Result<()>,
    ) -> Result<()> {
        let (x, y, w) = (p.x + 20.0, p.y + 20.0, 66.0);
        let scale = f.cover.w / w;
        let frame = Frame {
            opacity: f.opacity * ease((scale - 0.45) / 0.35),
            ..*f
        };
        self.shifted((f.cover.x - x, f.cover.y - y), || {
            self.scaled(scale, (x, y), || draw(&frame))
        })
    }

    fn shifted(&self, (x, y): (f32, f32), draw: impl FnOnce() -> Result<()>) -> Result<()> {
        let mut before = Matrix3x2::default();
        unsafe { self.canvas.target.GetTransform(&mut before) };
        let transform = Matrix3x2 {
            M31: before.M31 + before.M11 * x,
            M32: before.M32 + before.M22 * y,
            ..before
        };
        unsafe { self.canvas.target.SetTransform(&transform) };
        let drawn = draw();
        unsafe { self.canvas.target.SetTransform(&before) };
        drawn
    }

    // shrinks and fades with the pill, so its edge never cuts through anything
    fn fitted(&self, f: &Frame, p: Rect, draw: impl FnOnce(&Frame) -> Result<()>) -> Result<()> {
        // once it is open, a page that gets longer is uncovered instead
        if f.open >= 1.0 && f.swapped >= 1.0 {
            return draw(f);
        }
        let scale = (f.width / p.w)
            .min(f.height / (p.h + layout::STRIP))
            .min(1.0);
        let frame = Frame {
            opacity: f.opacity * ease((scale - 0.45) / 0.35),
            ..*f
        };
        self.scaled(scale, (p.center_x(), p.y - layout::STRIP), || draw(&frame))
    }

    pub fn fading(&self, now: f64) -> bool {
        let logo = now - self.logo_changed < COVER_FADE;
        logo || self.new_cover(now) || self.wording.iter().any(|w| now - w.since < WORDING_FADE)
    }

    fn new_cover(&self, now: f64) -> bool {
        now - self.cover_changed < COVER_FADE
    }

    fn update_wording(&mut self, f: &Frame) {
        let media = f.model.seen_media();
        let note = f.model.note();
        let message = f.model.message.as_ref();
        // counts unseen while the page is closed
        let timer = match f.big {
            View::Tools if f.open > 0.0 => timer_text(f),
            _ => String::new(),
        };
        let words = [
            f.time.to_owned(),
            f.date.to_owned(),
            media.map_or(String::new(), |m| title_of(m).to_owned()),
            media.map_or(String::new(), |m| m.artist.clone()),
            media.map_or(String::new(), |m| track_time(m.duration)),
            f.model
                .battery
                .map_or(String::new(), |b| format!("{}%", b.percent)),
            note.map_or(String::new(), |n| n.text.clone()),
            note.map_or(String::new(), |n| glyph(n.sign).to_owned()),
            timer,
            f.model.weather_text(),
            message.map_or(String::new(), |m| m.title.clone()),
            message.map_or(String::new(), |m| m.text.clone()),
        ];
        let clock = clock_face(f.model.settings.clock_style);
        for (i, (wording, text)) in self.wording.iter_mut().zip(words).enumerate() {
            let face = clock.filter(|_| i == 0);
            if wording.text == text && wording.face == face {
                continue;
            }
            wording.old_face = std::mem::replace(&mut wording.face, face);
            wording.old = std::mem::replace(&mut wording.text, text);
            wording.since = if wording.old.is_empty() {
                f64::NEG_INFINITY
            } else {
                f.now
            };
        }
    }

    // the text this one is taking over from
    fn replaced(&self, text: &str) -> Option<(&Wording, f32)> {
        self.wording
            .iter()
            .find(|w| w.text == text && self.now - w.since < WORDING_FADE)
            .map(|w| (w, ((self.now - w.since) / WORDING_FADE) as f32))
    }

    fn fade(&self, now: f64) -> f32 {
        ease(((now - self.cover_changed) / COVER_FADE) as f32)
    }

    fn inside(&self, pill: Rect, radius: f32, draw: impl FnOnce() -> Result<()>) -> Result<()> {
        self.layer(pill, radius, 1.0, draw)
    }

    // everything drawn in it fades as one
    fn layer(
        &self,
        pill: Rect,
        radius: f32,
        opacity: f32,
        draw: impl FnOnce() -> Result<()>,
    ) -> Result<()> {
        self.canvas.push_layer(&rounded(pill, radius), opacity)?;
        let drawn = draw();
        self.canvas.pop_layer();
        drawn
    }
}

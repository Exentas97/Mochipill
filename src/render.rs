use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::mem::ManuallyDrop;

use windows::core::{w, Interface, Result, HSTRING, PCWSTR};
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Foundation::{BOOL, RECT};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED,
    D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN, D2D1_GRADIENT_STOP,
    D2D1_PIXEL_FORMAT, D2D_POINT_2F, D2D_RECT_F, D2D_SIZE_F, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Bitmap, ID2D1Brush, ID2D1DCRenderTarget, ID2D1Factory,
    ID2D1GradientStopCollection, ID2D1LinearGradientBrush, ID2D1PathGeometry, ID2D1SolidColorBrush,
    ID2D1StrokeStyle, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_BITMAP_BRUSH_PROPERTIES,
    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
    D2D1_BITMAP_PROPERTIES, D2D1_BRUSH_PROPERTIES, D2D1_CAP_STYLE_ROUND,
    D2D1_COMPATIBLE_RENDER_TARGET_OPTIONS_NONE, D2D1_DASH_STYLE_SOLID, D2D1_DRAW_TEXT_OPTIONS_CLIP,
    D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_ELLIPSE, D2D1_EXTEND_MODE_CLAMP, D2D1_EXTEND_MODE_WRAP,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_FEATURE_LEVEL_DEFAULT, D2D1_GAMMA_2_2,
    D2D1_LAYER_OPTIONS_NONE, D2D1_LAYER_PARAMETERS, D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES,
    D2D1_LINE_JOIN_ROUND, D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES, D2D1_RENDER_TARGET_PROPERTIES,
    D2D1_RENDER_TARGET_TYPE_SOFTWARE, D2D1_RENDER_TARGET_USAGE_NONE, D2D1_ROUNDED_RECT,
    D2D1_STROKE_STYLE_PROPERTIES, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteFontCollection, IDWriteTextLayout,
    IDWriteTextLayout1, DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL,
    DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT, DWRITE_FONT_WEIGHT_LIGHT,
    DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TEXT_METRICS, DWRITE_TEXT_RANGE,
    DWRITE_WORD_WRAPPING_NO_WRAP,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GdiFlush, SelectObject,
    BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ,
};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory,
    WICBitmapDitherTypeNone, WICBitmapInterpolationModeFant, WICBitmapPaletteTypeCustom,
    WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};

use crate::anim::{arrive, ease};
use crate::calendar;
use crate::corner;
use crate::fir;
use crate::firework;
use crate::layout::{self, Control, Rect, CANVAS_H, CANVAS_W};
use crate::light;
use crate::model::{
    accent, minutes_text, speed_text, track_time, uptime_text, Art, Battery, Fact, Media, Model,
    Note, Service, Sign, View, FASTEST_FAN, SHARES, TIMER_STEPS,
};
use crate::model::{CANCEL, CLEAR, LOCK, RESTART, SLEEP, SURE};
use crate::moon;
use crate::motion::{CLEARED, HOVERS, PAGE, TABS, UPDATE, VOLUME};
use crate::quotes;
use crate::scene::{random, Scene};
use crate::season::Season;
use crate::settings::ClockStyle;
use crate::system;
use crate::water::{self, Water};
use crate::weather::{Sky, Weather};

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
    // see Stats::shares
    pub stats: [f32; SHARES],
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
    factory: ID2D1Factory,
    d2d_target: ID2D1DCRenderTarget,
    round: ID2D1StrokeStyle,
    dwrite: IDWriteFactory,
    wic: IWICImagingFactory,
    canvas: Canvas,
    icon_font: PCWSTR,
    text_font: PCWSTR,
    display_font: PCWSTR,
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

struct Canvas {
    dc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    bits: *mut u8,
    width: i32,
    height: i32,
}

impl Canvas {
    fn new(width: i32, height: i32) -> Result<Self> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height, // top row first
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        unsafe {
            let dc = CreateCompatibleDC(None);
            let mut bits = std::ptr::null_mut();
            let bitmap = match CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, None, 0) {
                Ok(bitmap) => bitmap,
                Err(e) => {
                    let _ = DeleteDC(dc);
                    return Err(e);
                }
            };
            let previous = SelectObject(dc, bitmap);
            Ok(Self {
                dc,
                bitmap,
                previous,
                bits: bits.cast(),
                width,
                height,
            })
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.previous);
            let _ = DeleteObject(self.bitmap);
            let _ = DeleteDC(self.dc);
        }
    }
}

impl Renderer {
    pub fn new(dpi: u32) -> Result<Self> {
        let scale = dpi as f32 / 96.0;
        let canvas = Canvas::new(
            (CANVAS_W * scale).ceil() as i32,
            (CANVAS_H * scale).ceil() as i32,
        )?;
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let target = factory.CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: pixel_format(),
                dpiX: dpi as f32,
                dpiY: dpi as f32,
                usage: D2D1_RENDER_TARGET_USAGE_NONE,
                minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
            })?;
            target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let icon_font = first_installed(
                &dwrite,
                &[w!("Segoe Fluent Icons"), w!("Segoe MDL2 Assets")],
            )?;
            let text_font =
                first_installed(&dwrite, &[w!("Segoe UI Variable Text"), w!("Segoe UI")])?;
            let display_font =
                first_installed(&dwrite, &[w!("Segoe UI Variable Display"), w!("Segoe UI")])?;
            let round = factory.CreateStrokeStyle(
                &D2D1_STROKE_STYLE_PROPERTIES {
                    startCap: D2D1_CAP_STYLE_ROUND,
                    endCap: D2D1_CAP_STYLE_ROUND,
                    dashCap: D2D1_CAP_STYLE_ROUND,
                    lineJoin: D2D1_LINE_JOIN_ROUND,
                    miterLimit: 1.0,
                    dashStyle: D2D1_DASH_STYLE_SOLID,
                    dashOffset: 0.0,
                },
                None,
            )?;
            Ok(Self {
                factory,
                round,
                d2d_target: target,
                dwrite,
                wic: CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?,
                canvas,
                icon_font,
                text_font,
                display_font,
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
                title_scroll: Cell::new(0.0),
                title_overflow: Cell::new(0.0),
                face: Cell::new(None),
                metal: Cell::new(0.0),
                grain: None,
                gradients: RefCell::default(),
                scale: dpi as f32 / 96.0,
            })
        }
    }

    pub fn title_overflow(&self) -> f32 {
        self.title_overflow.get()
    }

    pub fn dc(&self) -> HDC {
        self.canvas.dc
    }

    pub fn size(&self) -> (i32, i32) {
        (self.canvas.width, self.canvas.height)
    }

    pub fn pixels(&self) -> &[u8] {
        let len = self.canvas.width as usize * self.canvas.height as usize * 4;
        unsafe {
            let _ = GdiFlush();
            std::slice::from_raw_parts(self.canvas.bits, len)
        }
    }

    pub fn draw(&mut self, frame: &Frame) -> Result<()> {
        self.now = frame.now;
        self.update_cover(frame);
        self.update_logo(frame);
        self.update_wording(frame);
        self.update_splash(frame)?;
        self.update_corner(frame)?;
        if self.grain.is_none() {
            self.grain = Some(self.bitmap(GRAIN, GRAIN, &grain())?);
        }
        let bounds = RECT {
            left: 0,
            top: 0,
            right: self.canvas.width,
            bottom: self.canvas.height,
        };
        unsafe {
            self.d2d_target.BindDC(self.canvas.dc, &bounds)?;
            self.d2d_target.BeginDraw();
            self.d2d_target.Clear(Some(&color([0.0; 4], 1.0)));
        }
        let drawn = self.draw_island(frame);
        unsafe { self.d2d_target.EndDraw(None, None) }?;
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
                self.d2d_target
                    .PushAxisAlignedClip(&rect(pill), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            }
            let drawn = draw();
            unsafe { self.d2d_target.PopAxisAlignedClip() };
            drawn?;
        }
        self.hairline(pill, radius, f.glass)?;
        self.moving_edge(f, pill, radius)
    }

    // dark polished glass, lit from inside by the time of day
    fn surface(&self, f: &Frame, pill: Rect, radius: f32) -> Result<()> {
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
            let brush = self.d2d_target.CreateBitmapBrush(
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
            self.d2d_target
                .FillRoundedRectangle(&rounded(pill, radius), &brush);
        }
        Ok(())
    }

    fn fill_with(&self, r: Rect, radius: f32, brush: &ID2D1Brush) {
        unsafe {
            self.d2d_target
                .FillRoundedRectangle(&rounded(r, radius), brush)
        };
    }

    fn stops(&self, shades: &[(f32, Color)]) -> Result<ID2D1GradientStopCollection> {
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
            self.d2d_target.CreateGradientStopCollection(
                &list,
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            )?
        };
        kept.insert(key, stops.clone());
        Ok(stops)
    }

    fn fade_between(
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
            self.d2d_target
                .CreateLinearGradientBrush(&ends, Some(&see_through(opacity)), &stops)?
        };
        Ok(brush.into())
    }

    fn fade_around(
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
            self.d2d_target.CreateRadialGradientBrush(
                &round,
                Some(&see_through(opacity)),
                &stops,
            )?
        };
        Ok(brush.into())
    }

    // a piece of glass on the glass, with its own bright upper edge
    fn pane(&self, r: Rect, radius: f32, light: f32, tint: Color, opacity: f32) -> Result<()> {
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
            self.d2d_target
                .DrawRoundedRectangle(&rounded(edge, radius - 0.5), &rim, 1.0, None);
        }
        Ok(())
    }

    // light falling on the glass from above
    fn sheen(&self, pill: Rect, radius: f32, glass: f32) -> Result<()> {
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
    fn hairline(&self, pill: Rect, radius: f32, glass: f32) -> Result<()> {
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
            self.d2d_target.DrawRoundedRectangle(&edge, &rim, 1.0, None);
            self.d2d_target
                .DrawRoundedRectangle(&edge, &glint, 1.0, None);
        }
        Ok(())
    }

    // colours that slowly go around the pill
    fn moving_edge(&self, f: &Frame, pill: Rect, radius: f32) -> Result<()> {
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
            let stops = self.d2d_target.CreateGradientStopCollection(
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
                .d2d_target
                .CreateLinearGradientBrush(&ends, None, &stops)?;
            self.d2d_target
                .DrawRoundedRectangle(&rounded(edge, radius - 0.7), &brush, 1.4, None);
        }
        Ok(())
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
            M32: y,
            ..Matrix3x2::identity()
        };
        unsafe { self.d2d_target.SetTransform(&transform) };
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
        unsafe { self.d2d_target.GetTransform(&mut before) };
        let transform = Matrix3x2 {
            M11: before.M11 * wide,
            M22: before.M22 * tall,
            M31: before.M31 + before.M11 * x * (1.0 - wide),
            M32: before.M32 + before.M22 * y * (1.0 - tall),
            ..before
        };
        unsafe { self.d2d_target.SetTransform(&transform) };
        let drawn = draw();
        unsafe { self.d2d_target.SetTransform(&before) };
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
        unsafe { self.d2d_target.GetTransform(&mut before) };
        let transform = Matrix3x2 {
            M31: before.M31 + before.M11 * x,
            M32: before.M32 + before.M22 * y,
            ..before
        };
        unsafe { self.d2d_target.SetTransform(&transform) };
        let drawn = draw();
        unsafe { self.d2d_target.SetTransform(&before) };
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

    fn glow(&self, f: &Frame, pill: Rect, radius: f32) -> Result<()> {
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

    fn accent(&self, now: f64, fallback: [f32; 3]) -> [f32; 3] {
        let of = |cover: &Option<Cover>| cover.as_ref().and_then(|c| c.accent).unwrap_or(fallback);
        let new = of(&self.cover);
        if !self.new_cover(now) {
            return new;
        }
        let old = of(&self.old_cover);
        let t = self.fade(now);
        std::array::from_fn(|i| old[i] + (new[i] - old[i]) * t)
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

    fn artwork(&self, f: &Frame) -> Result<()> {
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
            self.d2d_target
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

    fn clock(&self, f: &Frame, p: Rect) -> Result<()> {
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

    fn in_clock_face<T>(&self, f: &Frame, draw: impl FnOnce() -> T) -> T {
        self.face.set(clock_face(f.model.settings.clock_style));
        self.metal.set(1.0);
        let drawn = draw();
        self.metal.set(0.0);
        self.face.set(None);
        drawn
    }

    // where the clock pill draws the time
    fn clock_time(&self, f: &Frame) -> Result<Rect> {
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

    fn media(&self, f: &Frame) -> Result<()> {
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

    fn song_title(&self, text: &str, small: Rect, big: Rect, t: f32, opacity: f32) -> Result<()> {
        self.carried(text, (small, 13.5), (big, 18.0), t, opacity)
    }

    fn volume(&self, f: &Frame, p: Rect) -> Result<()> {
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

    fn speaker(&self, f: &Frame, r: Rect, size: f32, tint: Color, opacity: f32) -> Result<()> {
        let silent = silence(f);
        self.icon(icon::VOLUME, r, size, tint, opacity * (1.0 - silent))?;
        self.icon(icon::MUTE, r, size, tint, opacity * silent)
    }

    fn volume_label(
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

    fn power(&self, f: &Frame, p: Rect) -> Result<()> {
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

    // light on the lower edge of a small pill
    fn edge(&self, f: &Frame, view: View, p: Rect) -> Result<()> {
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

    fn update_corner(&mut self, f: &Frame) -> Result<()> {
        let season = f.season.filter(|_| f.corner > 0.0);
        if season != self.corner.as_ref().map(|(season, _)| *season) {
            self.corner = match season {
                Some(season) => Some((season, self.paint_corner(season)?)),
                None => None,
            };
        }
        Ok(())
    }

    fn paint_corner(&self, season: Season) -> Result<ID2D1Bitmap> {
        let strokes = match season {
            Season::Christmas => fir::strokes(),
            Season::NewYear => firework::strokes(),
            Season::Eid => {
                // twice as fine, because it turns
                let side = 2.0 * moon::REACH * moon::RADIUS * self.scale * 2.0;
                let side = side.ceil() as u32;
                return self.bitmap(side, side, &moon::paint(side as usize));
            }
        };
        let size = D2D_SIZE_F {
            width: corner::WIDE + corner::SPARE,
            height: corner::TALL + corner::SPARE,
        };
        let at = |(x, y): (f32, f32)| point(x + corner::SPARE, y + corner::SPARE);
        unsafe {
            let target = self.d2d_target.CreateCompatibleRenderTarget(
                Some(&size),
                None,
                None,
                D2D1_COMPATIBLE_RENDER_TARGET_OPTIONS_NONE,
            )?;
            target.BeginDraw();
            target.Clear(Some(&color([0.0; 4], 1.0)));
            for s in strokes {
                let brush = target.CreateSolidColorBrush(&color(s.tint, 1.0), None)?;
                target.DrawLine(at(s.from), at(s.to), &brush, s.width, &self.round);
            }
            target.EndDraw(None, None)?;
            target.GetBitmap()
        }
    }

    // grows with the corner of the pill
    fn corner(&self, f: &Frame, pill: Rect, radius: f32) -> Result<()> {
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
                self.d2d_target.GetTransform(&mut before);
                self.d2d_target.SetTransform(&turned);
                self.d2d_target.DrawBitmap(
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
            unsafe { self.d2d_target.SetTransform(&before) };
            drawn
        })
    }

    fn small_light(&self, (x, y): (f32, f32), size: f32, shine: f32) -> Result<()> {
        let stop = |position, tint| D2D1_GRADIENT_STOP {
            position,
            color: color(tint, shine),
        };
        let radius = 11.0 * size;
        unsafe {
            let stops = self.d2d_target.CreateGradientStopCollection(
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
                .d2d_target
                .CreateRadialGradientBrush(&round, None, &stops)?;
            let spot = D2D1_ELLIPSE {
                point: point(x, y),
                radiusX: radius,
                radiusY: radius,
            };
            self.d2d_target.FillEllipse(&spot, &brush);
        }
        Ok(())
    }

    fn edge_light(&self, pill: Rect, value: f32, tint: Color, opacity: f32) -> Result<()> {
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

    fn line_through(
        &self,
        points: &[D2D_POINT_2F],
        width: f32,
        color: Color,
        opacity: f32,
    ) -> Result<()> {
        self.stroke(points, width, &self.brush(color, opacity)?.into())
    }

    fn stroke(&self, points: &[D2D_POINT_2F], width: f32, brush: &ID2D1Brush) -> Result<()> {
        unsafe {
            let path = self.factory.CreatePathGeometry()?;
            let sink = path.Open()?;
            sink.BeginFigure(points[0], D2D1_FIGURE_BEGIN_HOLLOW);
            sink.AddLines(&points[1..]);
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            sink.Close()?;
            self.d2d_target
                .DrawGeometry(&path, brush, width, &self.round);
        }
        Ok(())
    }

    fn connected(&self, f: &Frame, p: Rect) -> Result<()> {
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

    fn logo(&self, service: Service, center: (f32, f32), size: f32, opacity: f32) -> Result<()> {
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

    fn halo(&self, f: &Frame, pill: Rect, radius: f32) -> Result<()> {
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

    fn update_splash(&mut self, f: &Frame) -> Result<()> {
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
            splash.bitmap =
                Some(self.bitmap(picture.width as u32, picture.height as u32, &picture.bgra)?);
        }
        self.splash = Some(splash);
        Ok(())
    }

    fn water(&self, y: f32) {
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
            self.d2d_target.DrawBitmap(
                bitmap,
                Some(&place),
                1.0,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                None,
            );
        }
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
        unsafe {
            let shape = self
                .factory
                .CreateRoundedRectangleGeometry(&rounded(pill, radius))?;
            let layer = D2D1_LAYER_PARAMETERS {
                contentBounds: rect(pill),
                geometricMask: ManuallyDrop::new(Some(shape.cast()?)),
                maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                maskTransform: Matrix3x2::identity(),
                opacity,
                opacityBrush: ManuallyDrop::new(None),
                layerOptions: D2D1_LAYER_OPTIONS_NONE,
            };
            self.d2d_target.PushLayer(&layer, None);
            let drawn = draw();
            self.d2d_target.PopLayer();
            drop(ManuallyDrop::into_inner(layer.geometricMask));
            drawn
        }
    }

    fn bitmap(&self, width: u32, height: u32, bgra: &[u8]) -> Result<ID2D1Bitmap> {
        unsafe {
            self.d2d_target.CreateBitmap(
                D2D_SIZE_U { width, height },
                Some(bgra.as_ptr().cast()),
                width * 4,
                &D2D1_BITMAP_PROPERTIES {
                    pixelFormat: pixel_format(),
                    dpiX: 96.0,
                    dpiY: 96.0,
                },
            )
        }
    }

    pub fn note_width(&self, note: &Note) -> f32 {
        const LONGEST: f32 = 300.0;
        let text = self.text_width(&note.text, 13.5).unwrap_or(0.0);
        (text + NOTE_ICON + NOTE_GAP + 40.0).min(LONGEST).ceil()
    }

    fn call(&self, f: &Frame, p: Rect) -> Result<()> {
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

    fn message(&self, f: &Frame, p: Rect) -> Result<()> {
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

    fn game(&self, f: &Frame, p: Rect) -> Result<()> {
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

    fn note(&self, f: &Frame, p: Rect) -> Result<()> {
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

    fn update(&self, f: &Frame, p: Rect) -> Result<()> {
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
            let stops = self.d2d_target.CreateGradientStopCollection(
                &[
                    stop(0.0, [1.0, 0.30, 0.62]),
                    stop(0.42, [0.62, 0.11, 0.38]),
                    stop(1.0, [0.09, 0.03, 0.08]),
                ],
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            )?;
            let brush = self.d2d_target.CreateLinearGradientBrush(
                &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                    startPoint: point(start, p.y),
                    endPoint: point(start + p.w, p.y + p.h),
                },
                None,
                &stops,
            )?;
            self.d2d_target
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

    fn dashboard(&self, f: &Frame, p: Rect) -> Result<()> {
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

    fn scenery(&self, f: &Frame, place: Rect) -> Result<()> {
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

    fn dashboard_parts(&self, f: &Frame, p: Rect) -> Result<()> {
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
        self.quote(f, p)
    }

    fn quote(&self, f: &Frame, p: Rect) -> Result<()> {
        let (words, by) = quotes::of(f.model.today);
        let t = arrive(f.open, LAST.0, LAST.1);
        let o = f.opacity * t * f.quote;
        let y = p.y + 96.0 + layout::WEATHER * f.weather + 8.0 * (1.0 - t);
        let line = Rect::new(p.x + 25.0, y, p.w - 50.0, 20.0);
        self.text(words, line, 13.0, NORMAL, LEFT, SOFT_WHITE, o)?;
        let line = Rect::new(line.x, y + 18.0, line.w, 17.0);
        self.text(by, line, 11.5, NORMAL, LEFT, GREY, o)
    }

    fn weather_row(&self, f: &Frame, p: Rect) -> Result<()> {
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
    fn sky(&self, weather: Weather, (x, y): (f32, f32), opacity: f32) -> Result<()> {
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

    fn tabs(&self, f: &Frame, pill: Rect, opacity: f32) -> Result<()> {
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

    fn system(&self, f: &Frame, p: Rect) -> Result<()> {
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

    fn calendar(&self, f: &Frame, p: Rect) -> Result<()> {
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

    fn tools(&self, f: &Frame, p: Rect) -> Result<()> {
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

    fn clipboard(&self, f: &Frame, p: Rect) -> Result<()> {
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
    fn power_row(&self, f: &Frame) -> Result<()> {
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

    fn button(&self, label: &str, r: Rect, hover: f32, opacity: f32) -> Result<()> {
        let tint = mixed(WHITE, CHAMPAGNE, hover);
        self.pane(r, r.h / 2.0, 0.13 + 0.14 * hover, tint, opacity)?;
        self.text(label, r, 13.0, BOLD, CENTER, tint, opacity)
    }

    // a round button of polished metal
    fn coin(&self, r: Rect, [light, deep]: [Color; 2], opacity: f32) -> Result<()> {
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

    fn month(&self, f: &Frame, p: Rect, by: i32, first: i32, opacity: f32) -> Result<()> {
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

    fn player(&self, f: &Frame, p: Rect) -> Result<()> {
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

    fn player_controls(&self, f: &Frame, media: &Media, p: Rect) -> Result<()> {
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

    fn control(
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
            self.d2d_target.DrawLine(
                at(x, top),
                at(x, bottom),
                &brush,
                width * scale,
                &self.round,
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

    fn soft_polygon(
        &self,
        points: &[D2D_POINT_2F],
        brush: &ID2D1SolidColorBrush,
        rounding: f32,
    ) -> Result<()> {
        let shape = self.polygon(points)?;
        unsafe {
            self.d2d_target.FillGeometry(&shape, brush, None);
            self.d2d_target
                .DrawGeometry(&shape, brush, rounding, &self.round);
        }
        Ok(())
    }

    fn polygon(&self, points: &[D2D_POINT_2F]) -> Result<ID2D1PathGeometry> {
        unsafe {
            let shape = self.factory.CreatePathGeometry()?;
            let sink = shape.Open()?;
            sink.BeginFigure(points[0], D2D1_FIGURE_BEGIN_FILLED);
            sink.AddLines(&points[1..]);
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            sink.Close()?;
            Ok(shape)
        }
    }

    fn bars(&self, f: &Frame, media: &Media) -> Result<()> {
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

    fn meter(&self, r: Rect, value: f32, tints: [Color; 2], opacity: f32) -> Result<()> {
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
    fn shine(&self, at: D2D_POINT_2F, size: f32, tint: Color, opacity: f32) -> Result<()> {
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
        unsafe { self.d2d_target.FillEllipse(&spot, &brush) };
        Ok(())
    }

    // a share as a glowing ring, warmer when it is nearly full
    fn ring(&self, (x, y): (f32, f32), size: f32, value: f32, opacity: f32) -> Result<()> {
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
            self.d2d_target.DrawEllipse(&around, &track, WIDE, None);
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

    fn cover(&self, cover: &Option<Cover>, r: Rect, radius: f32, opacity: f32) -> Result<()> {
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
            let brush = self.d2d_target.CreateBitmapBrush(
                bitmap,
                Some(&D2D1_BITMAP_BRUSH_PROPERTIES {
                    extendModeX: D2D1_EXTEND_MODE_CLAMP,
                    extendModeY: D2D1_EXTEND_MODE_CLAMP,
                    interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                }),
                Some(&D2D1_BRUSH_PROPERTIES { opacity, transform }),
            )?;
            self.d2d_target
                .FillRoundedRectangle(&rounded(r, radius), &brush);
        }
        Ok(())
    }

    fn update_cover(&mut self, f: &Frame) {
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

    fn update_logo(&mut self, f: &Frame) {
        let logo = f.model.message.as_ref().and_then(|m| m.logo.as_ref());
        if logo.map(|l| l.id) != self.logo.as_ref().map(|l| l.id) {
            let new = logo.map(|logo| self.load_cover(logo));
            self.old_logo = std::mem::replace(&mut self.logo, new);
            self.logo_changed = f.now;
        }
    }

    fn load_cover(&self, art: &Art) -> Cover {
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

    fn decode(&self, bytes: &[u8]) -> Result<(ID2D1Bitmap, Option<[f32; 3]>)> {
        const SHORT_SIDE: f32 = 132.0;
        unsafe {
            let stream = self.wic.CreateStream()?;
            stream.InitializeFromMemory(bytes)?;
            let decoder = self.wic.CreateDecoderFromStream(
                &stream,
                std::ptr::null(),
                WICDecodeMetadataCacheOnDemand,
            )?;
            let source = decoder.GetFrame(0)?;
            let (mut w, mut h) = (0, 0);
            source.GetSize(&mut w, &mut h)?;
            let shrink = (SHORT_SIDE / w.min(h).max(1) as f32).min(1.0);
            let w = ((w as f32 * shrink).round() as u32).max(1);
            let h = ((h as f32 * shrink).round() as u32).max(1);
            let scaler = self.wic.CreateBitmapScaler()?;
            scaler.Initialize(&source, w, h, WICBitmapInterpolationModeFant)?;
            let converter = self.wic.CreateFormatConverter()?;
            converter.Initialize(
                &scaler,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )?;
            let stride = w * 4;
            let mut pixels = vec![0u8; (stride * h) as usize];
            converter.CopyPixels(std::ptr::null(), stride, &mut pixels)?;
            let bitmap = self.bitmap(w, h, &pixels)?;
            Ok((bitmap, accent(&pixels)))
        }
    }

    fn icon(&self, glyph: &str, r: Rect, size: f32, tint: Color, opacity: f32) -> Result<()> {
        self.write(
            self.icon_font,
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
    fn text(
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
    fn write(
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

    fn write_line(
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
                self.d2d_target
                    .PushAxisAlignedClip(&rect(r), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
                self.d2d_target.DrawTextLayout(
                    point(r.x - scrolled, r.y),
                    line,
                    &brush,
                    D2D1_DRAW_TEXT_OPTIONS_NONE,
                );
                self.d2d_target.PopAxisAlignedClip();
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
            self.d2d_target.DrawTextLayout(
                point(r.x, r.y),
                line,
                &brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
            );
        }
        Ok(())
    }

    // see-through at both ends, by these shares of the width
    fn fading_edges(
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
            let stops = self.d2d_target.CreateGradientStopCollection(
                &[
                    stop(0.0, first),
                    stop(left, a),
                    stop(1.0 - right, a),
                    stop(1.0, last),
                ],
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            )?;
            self.d2d_target.CreateLinearGradientBrush(
                &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                    startPoint: point(area.x, 0.0),
                    endPoint: point(area.x + area.w, 0.0),
                },
                None,
                &stops,
            )
        }
    }

    fn font(&self, size: f32) -> PCWSTR {
        if size >= DISPLAY_SIZE {
            self.display_font
        } else {
            self.text_font
        }
    }

    fn text_width(&self, text: &str, size: f32) -> Result<f32> {
        let (font, weight) = self.face.get().unwrap_or((self.font(size), BOLD));
        text_width(&self.line(font, text, 1000.0, 100.0, size, weight, LEFT)?)
    }

    #[allow(clippy::too_many_arguments)]
    fn line(
        &self,
        font: PCWSTR,
        text: &str,
        width: f32,
        height: f32,
        size: f32,
        weight: DWRITE_FONT_WEIGHT,
        align: DWRITE_TEXT_ALIGNMENT,
    ) -> Result<IDWriteTextLayout> {
        unsafe {
            let format = self.dwrite.CreateTextFormat(
                font,
                None::<&IDWriteFontCollection>,
                weight,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                w!(""),
            )?;
            format.SetTextAlignment(align)?;
            format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            let text = HSTRING::from(text);
            let line = self
                .dwrite
                .CreateTextLayout(text.as_wide(), &format, width, height)?;
            if size >= DISPLAY_SIZE {
                let whole = DWRITE_TEXT_RANGE {
                    startPosition: 0,
                    length: text.len() as u32,
                };
                line.cast::<IDWriteTextLayout1>()?.SetCharacterSpacing(
                    0.0,
                    size * -0.02,
                    0.0,
                    whole,
                )?;
            }
            Ok(line)
        }
    }

    fn fill(&self, r: Rect, radius: f32, tint: Color, opacity: f32) -> Result<()> {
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
                self.d2d_target.FillEllipse(&circle, &brush);
            } else {
                self.d2d_target
                    .FillRoundedRectangle(&rounded(r, radius), &brush);
            }
        }
        Ok(())
    }

    fn brush(&self, tint: Color, opacity: f32) -> Result<ID2D1SolidColorBrush> {
        unsafe {
            self.d2d_target
                .CreateSolidColorBrush(&color(tint, opacity), None)
        }
    }
}

fn first_installed(dwrite: &IDWriteFactory, names: &[PCWSTR]) -> Result<PCWSTR> {
    let mut fonts = None;
    unsafe { dwrite.GetSystemFontCollection(&mut fonts, false)? };
    if let Some(fonts) = fonts {
        for name in names {
            let (mut index, mut exists) = (0, BOOL::default());
            unsafe { fonts.FindFamilyName(*name, &mut index, &mut exists)? };
            if exists.as_bool() {
                return Ok(*name);
            }
        }
    }
    Ok(names[names.len() - 1])
}

fn pixel_format() -> D2D1_PIXEL_FORMAT {
    D2D1_PIXEL_FORMAT {
        format: DXGI_FORMAT_B8G8R8A8_UNORM,
        alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
    }
}

fn color([r, g, b, a]: Color, opacity: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r,
        g,
        b,
        a: a * opacity.clamp(0.0, 1.0),
    }
}

fn brand(service: Service) -> [f32; 3] {
    match service {
        Service::Spotify => [0.118, 0.843, 0.376],
        Service::YouTube => [1.0, 0.0, 0.0],
        Service::Netflix => [0.80, 0.03, 0.07],
        Service::Discord => [0.345, 0.396, 0.949],
        Service::Steam => [0.09, 0.40, 0.72],
    }
}

// white is unreadable on spotify green
fn ink(service: Service) -> Color {
    match service {
        Service::Spotify => BLACK,
        _ => WHITE,
    }
}

fn point(x: f32, y: f32) -> D2D_POINT_2F {
    D2D_POINT_2F { x, y }
}

fn rect(r: Rect) -> D2D_RECT_F {
    D2D_RECT_F {
        left: r.x,
        top: r.y,
        right: r.x + r.w,
        bottom: r.y + r.h,
    }
}

fn rounded(r: Rect, radius: f32) -> D2D1_ROUNDED_RECT {
    D2D1_ROUNDED_RECT {
        rect: rect(r),
        radiusX: radius,
        radiusY: radius,
    }
}

fn text_width(line: &IDWriteTextLayout) -> Result<f32> {
    let mut metrics = DWRITE_TEXT_METRICS::default();
    unsafe { line.GetMetrics(&mut metrics)? };
    Ok(metrics.width)
}

fn mixed(a: Color, b: Color, t: f32) -> Color {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

fn edge_points(pill: Rect, width: f32, fraction: f32) -> Vec<D2D_POINT_2F> {
    layout::lower_edge(pill, width / 2.0, fraction)
        .into_iter()
        .map(|(x, y)| point(x, y))
        .collect()
}

fn charge_tint(battery: Battery) -> Color {
    match (battery.plugged_in, battery.is_low()) {
        (true, _) => GREEN,
        (_, true) => RED,
        _ => WHITE,
    }
}

fn clock_face(style: ClockStyle) -> Option<Face> {
    match style {
        ClockStyle::Bold => None,
        ClockStyle::Light => Some((w!("Segoe UI"), DWRITE_FONT_WEIGHT_LIGHT)),
        ClockStyle::Technical => Some((w!("Bahnschrift"), BOLD)),
        ClockStyle::Mono => Some((w!("Consolas"), BOLD)),
        ClockStyle::Serif => Some((w!("Cambria"), BOLD)),
    }
}

fn big_time(f: &Frame) -> f32 {
    let mono = f.model.settings.clock_style == ClockStyle::Mono;
    if f.model.settings.seconds && mono {
        27.0
    } else if f.model.settings.seconds {
        30.0
    } else {
        38.0
    }
}

fn amount(bytes: u64) -> String {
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
fn describe(f: &Frame, cell: Fact) -> (String, String, f32) {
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
            return (format!("{}:", drive.letter), free, [first, second][i]);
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

// the first line with something in it
fn one_line(text: &str) -> &str {
    let line = text.lines().map(str::trim).find(|line| !line.is_empty());
    let line = line.unwrap_or_default();
    let end = line.char_indices().nth(120).map_or(line.len(), |(i, _)| i);
    &line[..end]
}

fn timer_text(f: &Frame) -> String {
    track_time(f.model.timer.left(f.now).ceil())
}

fn glyph(sign: Sign) -> &'static str {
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

fn sign_tint(sign: Sign) -> Color {
    match sign {
        Sign::Busy => ORANGE,
        Sign::Star | Sign::Sun => SUN,
        Sign::Moon => MOONLIGHT,
        Sign::Download => GREEN,
        _ => CHAMPAGNE,
    }
}

fn silence(f: &Frame) -> f32 {
    f.muted.max(1.0 - (f.volume * 100.0).clamp(0.0, 1.0))
}

// letters that stay put when one text takes over from another, like the hour in a clock
fn unchanged(old: &str, new: &str) -> Vec<bool> {
    let (a, b): (Vec<_>, Vec<_>) = (old.encode_utf16().collect(), new.encode_utf16().collect());
    let same: Vec<_> = a.iter().zip(&b).map(|(a, b)| a == b).collect();
    let count = same.iter().filter(|s| **s).count();
    if a.len() == b.len() && count * 2 > a.len() {
        same
    } else {
        vec![false; a.len().max(b.len())]
    }
}

// 0 for the music pill, 1 when it has grown for a new song
fn announced(f: &Frame) -> f32 {
    if f.from == View::Song || f.to == View::Song {
        let place = |view| layout::target(view, layout::USUAL);
        layout::grown(f.width, place(View::Media), place(View::Song))
    } else {
        0.0
    }
}

fn small_title(media: &Media, t: f32) -> Rect {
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

fn media_title(p: Rect) -> Rect {
    Rect::new(p.x + 41.0, p.y, 144.0, p.h)
}

fn player_title(p: Rect) -> Rect {
    Rect::new(p.x + 102.0, p.y + 28.0, 212.0, 26.0)
}

fn title_of(media: &Media) -> &str {
    if media.title.is_empty() {
        "Unknown track"
    } else {
        &media.title
    }
}

fn slid(r: Rect, x: f32) -> Rect {
    Rect { x: r.x + x, ..r }
}

fn inset(r: Rect, dx: f32) -> Rect {
    Rect::new(r.x + dx, r.y, r.w - dx * 2.0, r.h)
}

fn see_through(opacity: f32) -> D2D1_BRUSH_PROPERTIES {
    D2D1_BRUSH_PROPERTIES {
        opacity,
        transform: Matrix3x2::identity(),
    }
}

const GRAIN: u32 = 128;

// keeps the dark gradients from showing steps
fn grain() -> Vec<u8> {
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

//! Draws the island into an in-memory bitmap with Direct2D.
//!
//! Software rendering is deliberate: the picture is tiny, and skipping the GPU
//! driver keeps memory use low.

use std::sync::Arc;

use windows::core::{w, Result, HSTRING, PCWSTR};
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Foundation::{BOOL, RECT};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_POINT_2F, D2D_RECT_F,
    D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Bitmap, ID2D1DCRenderTarget, ID2D1Factory, ID2D1SolidColorBrush,
    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_BITMAP_BRUSH_PROPERTIES,
    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_BITMAP_PROPERTIES, D2D1_BRUSH_PROPERTIES,
    D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ELLIPSE, D2D1_EXTEND_MODE_CLAMP,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_FEATURE_LEVEL_DEFAULT, D2D1_RENDER_TARGET_PROPERTIES,
    D2D1_RENDER_TARGET_TYPE_SOFTWARE, D2D1_RENDER_TARGET_USAGE_NONE, D2D1_ROUNDED_RECT,
    D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteFontCollection, DWRITE_FACTORY_TYPE_SHARED,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
    DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_MEASURING_MODE_NATURAL,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TRIMMING,
    DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP,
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

use crate::layout::{self, Control, Rect, CANVAS_H, CANVAS_W};
use crate::model::{accent, track_time, Art, Media, Model, View};

type Color = [f32; 4];

const BLACK: Color = [0.02, 0.02, 0.025, 1.0];
const WHITE: Color = [1.0, 1.0, 1.0, 1.0];
const GREY: Color = [1.0, 1.0, 1.0, 0.58];
const TRACK: Color = [1.0, 1.0, 1.0, 0.18];
const EDGE: Color = [1.0, 1.0, 1.0, 0.10];
const GREEN: Color = [0.20, 0.84, 0.42, 1.0];
const RED: Color = [1.0, 0.30, 0.27, 1.0];
const BLUE: Color = [0.36, 0.66, 1.0, 1.0];
const ORANGE: Color = [1.0, 0.66, 0.24, 1.0];

const LEFT: DWRITE_TEXT_ALIGNMENT = DWRITE_TEXT_ALIGNMENT_LEADING;
const CENTER: DWRITE_TEXT_ALIGNMENT = DWRITE_TEXT_ALIGNMENT_CENTER;
const RIGHT: DWRITE_TEXT_ALIGNMENT = DWRITE_TEXT_ALIGNMENT_TRAILING;
const NORMAL: DWRITE_FONT_WEIGHT = DWRITE_FONT_WEIGHT_NORMAL;
const BOLD: DWRITE_FONT_WEIGHT = DWRITE_FONT_WEIGHT_SEMI_BOLD;

/// Glyphs shared by Segoe Fluent Icons and Segoe MDL2 Assets.
mod icon {
    pub const PLAY: &str = "\u{E768}";
    pub const PAUSE: &str = "\u{E769}";
    pub const PREVIOUS: &str = "\u{E892}";
    pub const NEXT: &str = "\u{E893}";
    pub const VOLUME: &str = "\u{E767}";
    pub const MUTE: &str = "\u{E74F}";
    pub const MUSIC: &str = "\u{E8D6}";
    pub const BOLT: &str = "\u{E945}";
    pub const BATTERY: &str = "\u{E850}";
}

/// Everything needed to draw one picture.
pub struct Frame<'a> {
    pub model: &'a Model,
    pub view: View,
    pub width: f32,
    pub height: f32,
    /// Opacity of the contents, which fade in after the view changes.
    pub opacity: f32,
    pub now: f64,
    /// Current loudness, 0.0 to 1.0.
    pub level: f32,
    pub time: &'a str,
    pub date: &'a str,
    pub pointer: Option<(f32, f32)>,
}

struct Cover {
    id: u64,
    bitmap: Option<ID2D1Bitmap>,
    accent: Option<[f32; 3]>,
}

pub struct Renderer {
    d2d_target: ID2D1DCRenderTarget,
    dwrite: IDWriteFactory,
    wic: IWICImagingFactory,
    canvas: Canvas,
    icon_font: PCWSTR,
    text_font: PCWSTR,
    cover: Option<Cover>,
}

/// A device context with a 32-bit bitmap selected into it.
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
                biHeight: -height, // negative: first row is the top one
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
    /// COM must already be initialised on this thread.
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
            Ok(Self {
                d2d_target: target,
                dwrite,
                wic: CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?,
                canvas,
                icon_font,
                text_font,
                cover: None,
            })
        }
    }

    pub fn dc(&self) -> HDC {
        self.canvas.dc
    }

    /// Size in physical pixels.
    pub fn size(&self) -> (i32, i32) {
        (self.canvas.width, self.canvas.height)
    }

    /// The last picture as premultiplied BGRA, top row first.
    pub fn pixels(&self) -> &[u8] {
        let len = self.canvas.width as usize * self.canvas.height as usize * 4;
        // SAFETY: the bitmap owns `len` bytes for as long as `self.canvas` lives,
        // and GdiFlush finishes any pending drawing into it.
        unsafe {
            let _ = GdiFlush();
            std::slice::from_raw_parts(self.canvas.bits, len)
        }
    }

    pub fn draw(&mut self, frame: &Frame) -> Result<()> {
        self.load_cover(frame.model.media.as_ref().and_then(|m| m.art.as_ref()));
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
        // EndDraw must run even if drawing failed.
        unsafe { self.d2d_target.EndDraw(None, None) }?;
        drawn
    }

    fn draw_island(&self, f: &Frame) -> Result<()> {
        let pill = layout::pill(f.width, f.height);
        let radius = layout::corner_radius(pill.h);
        self.fill(pill, radius, BLACK, 1.0)?;
        // Half-pixel inset keeps the hairline crisp.
        let edge = Rect::new(pill.x + 0.5, pill.y + 0.5, pill.w - 1.0, pill.h - 1.0);
        unsafe {
            self.d2d_target.DrawRoundedRectangle(
                &rounded(edge, radius - 0.5),
                &self.brush(EDGE, 1.0)?,
                1.0,
                None,
            );
            self.d2d_target
                .PushAxisAlignedClip(&rect(pill), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        }
        let drawn = match f.view {
            View::Clock => self.clock(f, pill),
            View::Media => self.media(f, pill),
            View::Volume => self.volume(f, pill),
            View::Power => self.power(f, pill),
            View::Dashboard => self.dashboard(f, pill),
            View::Player => self.player(f, pill),
        };
        unsafe { self.d2d_target.PopAxisAlignedClip() };
        drawn
    }

    fn clock(&self, f: &Frame, p: Rect) -> Result<()> {
        let Some(battery) = f.model.battery else {
            return self.text(f.time, p, 13.0, BOLD, CENTER, WHITE, f.opacity);
        };
        let inner = inset(p, 16.0);
        self.text(f.time, inner, 13.0, BOLD, LEFT, WHITE, f.opacity)?;
        let tint = match (battery.plugged_in, battery.is_low()) {
            (true, _) => GREEN,
            (_, true) => RED,
            _ => GREY,
        };
        let label = format!("{}%", battery.percent);
        self.text(&label, inner, 12.0, BOLD, RIGHT, tint, f.opacity)
    }

    fn media(&self, f: &Frame, p: Rect) -> Result<()> {
        let Some(media) = &f.model.media else {
            return Ok(());
        };
        self.cover(Rect::new(p.x + 7.0, p.y + 6.0, 20.0, 20.0), 6.0, f.opacity)?;
        let title = Rect::new(p.x + 35.0, p.y, p.w - 35.0 - 44.0, p.h);
        self.text(&media.title, title, 12.5, BOLD, LEFT, WHITE, f.opacity)?;
        self.bars(f, media, p.x + p.w - 24.0, p.y + p.h / 2.0, 14.0)
    }

    fn volume(&self, f: &Frame, p: Rect) -> Result<()> {
        let Some(volume) = f.model.volume else {
            return Ok(());
        };
        let silent = volume.muted || volume.percent() == 0;
        let glyph = if silent { icon::MUTE } else { icon::VOLUME };
        let tint = if silent { GREY } else { WHITE };
        let at = Rect::new(p.x + 12.0, p.y, 22.0, p.h);
        self.icon(glyph, at, 15.0, tint, f.opacity)?;
        let bar = Rect::new(p.x + 44.0, p.y + p.h / 2.0 - 3.0, p.w - 44.0 - 54.0, 6.0);
        self.meter(bar, volume.level, tint, f.opacity)?;
        let label = if volume.muted {
            "Mute".to_owned()
        } else {
            volume.percent().to_string()
        };
        self.text(&label, inset(p, 16.0), 12.5, BOLD, RIGHT, tint, f.opacity)
    }

    fn power(&self, f: &Frame, p: Rect) -> Result<()> {
        let Some(battery) = f.model.battery else {
            return Ok(());
        };
        let (label, glyph, tint) = if battery.plugged_in {
            ("Charging", icon::BOLT, GREEN)
        } else if battery.is_low() {
            ("Low battery", icon::BATTERY, RED)
        } else {
            ("On battery", icon::BATTERY, WHITE)
        };
        let at = Rect::new(p.x + 12.0, p.y, 22.0, p.h);
        self.icon(glyph, at, 15.0, tint, f.opacity)?;
        let text = Rect::new(p.x + 42.0, p.y, p.w - 100.0, p.h);
        self.text(label, text, 13.0, BOLD, LEFT, WHITE, f.opacity)?;
        let percent = format!("{}%", battery.percent);
        self.text(&percent, inset(p, 16.0), 13.0, BOLD, RIGHT, tint, f.opacity)
    }

    fn dashboard(&self, f: &Frame, p: Rect) -> Result<()> {
        let left = p.x + 22.0;
        let time = Rect::new(left, p.y + 18.0, 158.0, 38.0);
        self.text(f.time, time, 30.0, BOLD, LEFT, WHITE, f.opacity)?;
        let date = Rect::new(left, p.y + 58.0, 158.0, 20.0);
        self.text(f.date, date, 12.5, NORMAL, LEFT, GREY, f.opacity)?;

        let stats = f.model.stats;
        let rows = [
            ("CPU", stats.cpu, BLUE, p.y + 24.0),
            ("RAM", stats.memory, ORANGE, p.y + 54.0),
        ];
        for (name, value, tint, y) in rows {
            let row = Rect::new(p.x + p.w - 134.0, y, 112.0, 15.0);
            self.text(name, row, 11.0, BOLD, LEFT, GREY, f.opacity)?;
            let label = format!("{:.0}%", value * 100.0);
            self.text(&label, row, 11.0, BOLD, RIGHT, WHITE, f.opacity)?;
            let bar = Rect::new(row.x, y + 18.0, row.w, 4.0);
            self.meter(bar, value, tint, f.opacity)?;
        }
        Ok(())
    }

    fn player(&self, f: &Frame, p: Rect) -> Result<()> {
        let Some(media) = &f.model.media else {
            return Ok(());
        };
        let o = f.opacity;
        self.cover(Rect::new(p.x + 18.0, p.y + 18.0, 56.0, 56.0), 12.0, o)?;
        let text_x = p.x + 88.0;
        let text_w = p.w - 88.0 - 58.0;
        let title = if media.title.is_empty() {
            "Unknown track"
        } else {
            &media.title
        };
        let at = Rect::new(text_x, p.y + 24.0, text_w, 22.0);
        self.text(title, at, 15.0, BOLD, LEFT, WHITE, o)?;
        let at = Rect::new(text_x, p.y + 47.0, text_w, 18.0);
        self.text(&media.artist, at, 12.5, NORMAL, LEFT, GREY, o)?;
        self.bars(f, media, p.x + p.w - 34.0, p.y + 46.0, 20.0)?;

        if media.duration > 0.0 {
            let bar = layout::progress_bar(p);
            self.meter(bar, media.progress_at(f.now), WHITE, o)?;
            let position = media.position_at(f.now);
            let y = bar.y - 7.0;
            let start = Rect::new(p.x + 12.0, y, 40.0, 18.0);
            let end = Rect::new(p.x + p.w - 52.0, y, 40.0, 18.0);
            self.text(&track_time(position), start, 10.5, BOLD, RIGHT, GREY, o)?;
            self.text(&track_time(media.duration), end, 10.5, BOLD, LEFT, GREY, o)?;
        }

        for (control, r) in layout::buttons(p) {
            if f.pointer.is_some_and(|point| r.contains(point)) {
                self.fill(r, r.w / 2.0, [1.0, 1.0, 1.0, 0.12], o)?;
            }
            let (glyph, size) = match control {
                Control::Previous => (icon::PREVIOUS, 16.0),
                Control::Next => (icon::NEXT, 16.0),
                _ if media.playing => (icon::PAUSE, 21.0),
                _ => (icon::PLAY, 21.0),
            };
            self.icon(glyph, r, size, WHITE, o)?;
        }
        Ok(())
    }

    /// Sound bars that follow the real output level.
    fn bars(&self, f: &Frame, media: &Media, cx: f32, cy: f32, height: f32) -> Result<()> {
        const COUNT: usize = 4;
        const WIDTH: f32 = 2.5;
        const GAP: f32 = 4.5;
        let tint = match self.cover.as_ref().and_then(|c| c.accent) {
            Some([r, g, b]) => [r, g, b, 1.0],
            None => GREEN,
        };
        // Loudness is perceived roughly as the square root of the peak level.
        let level = if media.playing { f.level.sqrt() } else { 0.0 };
        for i in 0..COUNT {
            let phase = f.now as f32 * (7.0 + i as f32 * 1.9) + i as f32 * 1.7;
            let wave = 0.55 + 0.45 * phase.sin();
            let h = (height * level * wave).clamp(WIDTH, height);
            let x = cx + (i as f32 - (COUNT - 1) as f32 / 2.0) * GAP;
            let bar = Rect::new(x - WIDTH / 2.0, cy - h / 2.0, WIDTH, h);
            self.fill(bar, WIDTH / 2.0, tint, f.opacity)?;
        }
        Ok(())
    }

    fn meter(&self, r: Rect, value: f32, tint: Color, opacity: f32) -> Result<()> {
        self.fill(r, r.h / 2.0, TRACK, opacity)?;
        let value = value.clamp(0.0, 1.0);
        if value > 0.0 {
            let filled = Rect::new(r.x, r.y, (r.w * value).max(r.h), r.h);
            self.fill(filled, r.h / 2.0, tint, opacity)?;
        }
        Ok(())
    }

    fn cover(&self, r: Rect, radius: f32, opacity: f32) -> Result<()> {
        let bitmap = self.cover.as_ref().and_then(|c| c.bitmap.as_ref());
        let Some(bitmap) = bitmap else {
            self.fill(r, radius, TRACK, opacity)?;
            return self.icon(icon::MUSIC, r, r.h * 0.5, GREY, opacity);
        };
        unsafe {
            // Scale to cover the square, cropping the longer side evenly.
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

    fn load_cover(&mut self, art: Option<&Arc<Art>>) {
        let Some(art) = art else {
            self.cover = None;
            return;
        };
        if self.cover.as_ref().is_some_and(|c| c.id == art.id) {
            return;
        }
        // A cover that cannot be decoded is remembered, so it is not retried every frame.
        let (bitmap, accent) = match self.decode(&art.bytes) {
            Ok((bitmap, accent)) => (Some(bitmap), accent),
            Err(_) => (None, None),
        };
        self.cover = Some(Cover {
            id: art.id,
            bitmap,
            accent,
        });
    }

    fn decode(&self, bytes: &[u8]) -> Result<(ID2D1Bitmap, Option<[f32; 3]>)> {
        /// Enough for the 56 px cover at 200% scaling.
        const SHORT_SIDE: f32 = 112.0;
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
            let bitmap = self.d2d_target.CreateBitmap(
                D2D_SIZE_U {
                    width: w,
                    height: h,
                },
                Some(pixels.as_ptr().cast()),
                stride,
                &D2D1_BITMAP_PROPERTIES {
                    pixelFormat: pixel_format(),
                    dpiX: 96.0,
                    dpiY: 96.0,
                },
            )?;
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
        self.write(self.text_font, text, r, size, weight, align, tint, opacity)
    }

    /// One line, vertically centred in `r`, shortened with an ellipsis if needed.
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
            let ellipsis = self.dwrite.CreateEllipsisTrimmingSign(&format)?;
            format.SetTrimming(
                &DWRITE_TRIMMING {
                    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                    delimiter: 0,
                    delimiterCount: 0,
                },
                &ellipsis,
            )?;
            self.d2d_target.DrawText(
                HSTRING::from(text).as_wide(),
                &format,
                &rect(r),
                &self.brush(tint, opacity)?,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
        Ok(())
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
    // DirectWrite falls back to a default font if this one is missing too.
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

fn inset(r: Rect, dx: f32) -> Rect {
    Rect::new(r.x + dx, r.y, r.w - dx * 2.0, r.h)
}

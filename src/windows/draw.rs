// what the renderer needs from the system to draw, src/linux/draw.rs is its twin
use std::cell::Cell;
use std::mem::ManuallyDrop;

use windows::core::Interface;
use windows::Win32::Foundation::{BOOL, RECT};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_BEGIN_HOLLOW,
    D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN, D2D1_PIXEL_FORMAT, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1BitmapRenderTarget, ID2D1DCRenderTarget, ID2D1Factory,
    ID2D1RenderTarget, D2D1_BITMAP_PROPERTIES, D2D1_CAP_STYLE_ROUND,
    D2D1_COMPATIBLE_RENDER_TARGET_OPTIONS_NONE, D2D1_DASH_STYLE_SOLID,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_FEATURE_LEVEL_DEFAULT, D2D1_LAYER_OPTIONS_NONE,
    D2D1_LAYER_PARAMETERS, D2D1_LINE_JOIN_ROUND, D2D1_RENDER_TARGET_PROPERTIES,
    D2D1_RENDER_TARGET_TYPE_SOFTWARE, D2D1_RENDER_TARGET_USAGE_NONE, D2D1_STROKE_STYLE_PROPERTIES,
    D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteFactory5, IDWriteFontCollection,
    IDWriteTextLayout1, DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL,
    DWRITE_FONT_STYLE_NORMAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_WORD_WRAPPING_NO_WRAP,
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

pub use windows::core::{w, Result, HSTRING, PCWSTR};
pub use windows::Foundation::Numerics::Matrix3x2;
pub use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_COLOR_F, D2D1_GRADIENT_STOP, D2D_POINT_2F, D2D_RECT_F, D2D_SIZE_F,
};
pub use windows::Win32::Graphics::Direct2D::{
    ID2D1Bitmap, ID2D1Brush, ID2D1GradientStopCollection, ID2D1LinearGradientBrush,
    ID2D1PathGeometry, ID2D1SolidColorBrush, ID2D1StrokeStyle, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
    D2D1_BITMAP_BRUSH_PROPERTIES, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
    D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, D2D1_BRUSH_PROPERTIES,
    D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_ELLIPSE, D2D1_EXTEND_MODE_CLAMP,
    D2D1_EXTEND_MODE_WRAP, D2D1_GAMMA_2_2, D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES,
    D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES, D2D1_ROUNDED_RECT,
};
pub use windows::Win32::Graphics::DirectWrite::{
    IDWriteTextLayout, DWRITE_FONT_WEIGHT, DWRITE_FONT_WEIGHT_LIGHT, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TEXT_METRICS,
    DWRITE_TEXT_RANGE,
};

pub struct Canvas {
    pub target: ID2D1DCRenderTarget,
    // for the ends of lines
    pub round: ID2D1StrokeStyle,
    pub icon_font: PCWSTR,
    pub text_font: PCWSTR,
    pub display_font: PCWSTR,
    pub width: i32,
    pub height: i32,
    dpi: f32,
    part: Cell<(i32, i32)>,
    factory: ID2D1Factory,
    dwrite: IDWriteFactory,
    // our own font, carried inside the program
    own_fonts: Option<IDWriteFontCollection>,
    wic: IWICImagingFactory,
    memory: Memory,
}

struct Memory {
    dc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    bits: *mut u8,
}

impl Memory {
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
            Ok(Self {
                dc,
                bitmap,
                previous: SelectObject(dc, bitmap),
                bits: bits.cast(),
            })
        }
    }
}

impl Drop for Memory {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.previous);
            let _ = DeleteObject(self.bitmap);
            let _ = DeleteDC(self.dc);
        }
    }
}

impl Canvas {
    pub fn new(width: i32, height: i32, dpi: f32) -> Result<Self> {
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let target = factory.CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: pixel_format(),
                dpiX: dpi,
                dpiY: dpi,
                usage: D2D1_RENDER_TARGET_USAGE_NONE,
                minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
            })?;
            target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let icons = [w!("Segoe Fluent Icons"), w!("Segoe MDL2 Assets")];
            let text = [w!("Segoe UI Variable Text"), w!("Segoe UI")];
            let display = [w!("Segoe UI Variable Display"), w!("Segoe UI")];
            // without it the usual windows font is used
            let own_fonts = own_fonts(&dwrite).ok();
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
                target,
                round,
                icon_font: first_installed(&dwrite, &icons)?,
                text_font: match own_fonts {
                    Some(_) => OWN_FONT,
                    None => first_installed(&dwrite, &text)?,
                },
                display_font: match own_fonts {
                    Some(_) => OWN_FONT,
                    None => first_installed(&dwrite, &display)?,
                },
                width,
                height,
                dpi,
                part: Cell::new((0, width)),
                factory,
                dwrite,
                own_fonts,
                wic: CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?,
                memory: Memory::new(width, height)?,
            })
        }
    }

    // only this part is cleared, drawn and shown
    pub fn begin(&self, left: i32, width: i32) -> Result<()> {
        let width = width.min(self.width - left);
        self.part.set((left, width));
        let bounds = RECT {
            left,
            top: 0,
            right: left + width,
            bottom: self.height,
        };
        let moved = Matrix3x2 {
            M31: -self.left(),
            ..Matrix3x2::identity()
        };
        unsafe {
            self.target.BindDC(self.memory.dc, &bounds)?;
            self.target.BeginDraw();
            self.target.SetTransform(&moved);
            self.target.Clear(Some(&D2D1_COLOR_F::default()));
        }
        Ok(())
    }

    // left edge and width of what was drawn, in pixels
    pub fn part(&self) -> (i32, i32) {
        self.part.get()
    }

    // how far the drawing starts from the left, measured like the layout
    pub fn left(&self) -> f32 {
        self.part.get().0 as f32 * 96.0 / self.dpi
    }

    pub fn end(&self) -> Result<()> {
        unsafe { self.target.EndDraw(None, None) }
    }

    pub fn dc(&self) -> HDC {
        self.memory.dc
    }

    pub fn pixels(&self) -> &[u8] {
        let len = self.width as usize * self.height as usize * 4;
        unsafe {
            let _ = GdiFlush();
            std::slice::from_raw_parts(self.memory.bits, len)
        }
    }

    // premultiplied bgra
    pub fn bitmap(&self, width: u32, height: u32, bgra: &[u8]) -> Result<ID2D1Bitmap> {
        assert!(bgra.len() >= (width * height * 4) as usize);
        unsafe {
            self.target.CreateBitmap(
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

    // a picture file as pixels, made smaller if it is large
    pub fn decode(&self, bytes: &[u8], short_side: f32) -> Result<(u32, u32, Vec<u8>)> {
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
            let shrink = (short_side / w.min(h).max(1) as f32).min(1.0);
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
            Ok((w, h, pixels))
        }
    }

    // painted once, then used as a bitmap
    pub fn picture(
        &self,
        size: D2D_SIZE_F,
        paint: impl FnOnce(&ID2D1RenderTarget) -> Result<()>,
    ) -> Result<ID2D1Bitmap> {
        unsafe {
            let target: ID2D1BitmapRenderTarget = self.target.CreateCompatibleRenderTarget(
                Some(&size),
                None,
                None,
                D2D1_COMPATIBLE_RENDER_TARGET_OPTIONS_NONE,
            )?;
            target.BeginDraw();
            target.Clear(Some(&D2D1_COLOR_F::default()));
            let painted = paint(&target);
            target.EndDraw(None, None)?;
            painted?;
            target.GetBitmap()
        }
    }

    // everything drawn until pop_layer is cut to the shape and fades as one
    pub fn push_layer(&self, shape: &D2D1_ROUNDED_RECT, opacity: f32) -> Result<()> {
        unsafe {
            let mask = self.factory.CreateRoundedRectangleGeometry(shape)?;
            let layer = D2D1_LAYER_PARAMETERS {
                contentBounds: shape.rect,
                geometricMask: ManuallyDrop::new(Some(mask.cast()?)),
                maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                maskTransform: Matrix3x2::identity(),
                opacity,
                opacityBrush: ManuallyDrop::new(None),
                layerOptions: D2D1_LAYER_OPTIONS_NONE,
            };
            self.target.PushLayer(&layer, None);
            drop(ManuallyDrop::into_inner(layer.geometricMask));
        }
        Ok(())
    }

    pub fn pop_layer(&self) {
        unsafe { self.target.PopLayer() };
    }

    pub fn path(&self, points: &[D2D_POINT_2F], closed: bool) -> Result<ID2D1PathGeometry> {
        let (begin, end) = if closed {
            (D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_END_CLOSED)
        } else {
            (D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN)
        };
        unsafe {
            let path = self.factory.CreatePathGeometry()?;
            let sink = path.Open()?;
            sink.BeginFigure(points[0], begin);
            sink.AddLines(&points[1..]);
            sink.EndFigure(end);
            sink.Close()?;
            Ok(path)
        }
    }

    // one line of text, in the middle of the height
    #[allow(clippy::too_many_arguments)]
    pub fn line(
        &self,
        font: PCWSTR,
        text: &str,
        (width, height): (f32, f32),
        size: f32,
        weight: DWRITE_FONT_WEIGHT,
        align: DWRITE_TEXT_ALIGNMENT,
        spacing: f32,
    ) -> Result<IDWriteTextLayout> {
        unsafe {
            // only our font is looked up in our own collection. by its name, because
            // the same words can be in two places in memory
            let is_ours = font.as_wide() == OWN_FONT.as_wide();
            let ours = self.own_fonts.as_ref().filter(|_| is_ours);
            let format = self.dwrite.CreateTextFormat(
                font,
                ours,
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
            if spacing != 0.0 {
                let whole = DWRITE_TEXT_RANGE {
                    startPosition: 0,
                    length: text.len() as u32,
                };
                line.cast::<IDWriteTextLayout1>()?
                    .SetCharacterSpacing(0.0, spacing, 0.0, whole)?;
            }
            Ok(line)
        }
    }
}

const OWN_FONT: PCWSTR = w!("Sour Gummy");

fn own_fonts(dwrite: &IDWriteFactory) -> Result<IDWriteFontCollection> {
    let files: [&'static [u8]; 3] = [
        include_bytes!("../fonts/SourGummy-Light.ttf"),
        include_bytes!("../fonts/SourGummy-Regular.ttf"),
        include_bytes!("../fonts/SourGummy-SemiBold.ttf"),
    ];
    unsafe {
        let factory: IDWriteFactory5 = dwrite.cast()?;
        let loader = factory.CreateInMemoryFontFileLoader()?;
        factory.RegisterFontFileLoader(&loader)?;
        let builder = factory.CreateFontSetBuilder()?;
        for bytes in files {
            let file = loader.CreateInMemoryFontFileReference(
                &factory,
                bytes.as_ptr().cast(),
                bytes.len() as u32,
                None::<&windows::core::IUnknown>,
            )?;
            builder.AddFontFile(&file)?;
        }
        let set = builder.CreateFontSet()?;
        factory.CreateFontCollectionFromFontSet(&set)?.cast()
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

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

    #[test]
    fn text_comes_from_our_own_font() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let canvas = Canvas::new(64, 64, 96.0).unwrap();
        let width = |font| {
            let (room, left) = ((400.0, 40.0), DWRITE_TEXT_ALIGNMENT_LEADING);
            let weight = DWRITE_FONT_WEIGHT_NORMAL;
            let line = canvas.line(font, "Mochipill", room, 20.0, weight, left, 0.0);
            let mut size = DWRITE_TEXT_METRICS::default();
            unsafe { line.unwrap().GetMetrics(&mut size).unwrap() };
            size.width
        };
        // another copy of the name, like the one the renderer may get
        let name: Vec<u16> = "Sour Gummy\0".encode_utf16().collect();
        let ours = width(PCWSTR(name.as_ptr()));
        assert_ne!(ours, width(w!("No Such Font")));
        assert_eq!(ours, width(canvas.text_font));
        assert_eq!(ours, width(canvas.display_font));
    }
}

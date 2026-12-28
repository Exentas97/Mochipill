// the same few parts of direct2d that src/draw.rs offers, drawn in software
#![allow(non_camel_case_types, non_snake_case, non_upper_case_globals)]
#![allow(clippy::missing_safety_doc, clippy::too_many_arguments)]

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use tiny_skia::{
    Color, FillRule, FilterQuality, GradientStop, LineCap, LineJoin, LinearGradient, Mask, Paint,
    Path, PathBuilder, Pattern, Pixmap, PixmapPaint, RadialGradient, Shader, SpreadMode, Stroke,
    Transform,
};

use super::text::{self, Shaped};

pub type Error = Box<dyn std::error::Error + Send + Sync>;
pub type Result<T> = std::result::Result<T, Error>;
pub type PCWSTR = &'static str;

macro_rules! w {
    ($text:literal) => {
        $text
    };
}
pub(crate) use w;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Matrix3x2 {
    pub M11: f32,
    pub M12: f32,
    pub M21: f32,
    pub M22: f32,
    pub M31: f32,
    pub M32: f32,
}

impl Matrix3x2 {
    pub const fn identity() -> Self {
        Self {
            M11: 1.0,
            M12: 0.0,
            M21: 0.0,
            M22: 1.0,
            M31: 0.0,
            M32: 0.0,
        }
    }

    fn scaled(self, by: f32) -> Transform {
        let m = self;
        Transform::from_row(m.M11, m.M12, m.M21, m.M22, m.M31, m.M32).post_scale(by, by)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct D2D_POINT_2F {
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct D2D_RECT_F {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct D2D_SIZE_F {
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct D2D1_COLOR_F {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct D2D1_GRADIENT_STOP {
    pub position: f32,
    pub color: D2D1_COLOR_F,
}

#[derive(Clone, Copy, Debug)]
pub struct D2D1_ROUNDED_RECT {
    pub rect: D2D_RECT_F,
    pub radiusX: f32,
    pub radiusY: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct D2D1_ELLIPSE {
    pub point: D2D_POINT_2F,
    pub radiusX: f32,
    pub radiusY: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct D2D1_BRUSH_PROPERTIES {
    pub opacity: f32,
    pub transform: Matrix3x2,
}

#[derive(Clone, Copy, Debug)]
pub struct D2D1_BITMAP_BRUSH_PROPERTIES {
    pub extendModeX: SpreadMode,
    pub extendModeY: SpreadMode,
    pub interpolationMode: FilterQuality,
}

#[derive(Clone, Copy, Debug)]
pub struct D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
    pub startPoint: D2D_POINT_2F,
    pub endPoint: D2D_POINT_2F,
}

#[derive(Clone, Copy, Debug)]
pub struct D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
    pub center: D2D_POINT_2F,
    pub gradientOriginOffset: D2D_POINT_2F,
    pub radiusX: f32,
    pub radiusY: f32,
}

// choices windows has more of
#[derive(Clone, Copy, Debug)]
pub struct Usual;

pub const D2D1_ANTIALIAS_MODE_PER_PRIMITIVE: Usual = Usual;
pub const D2D1_GAMMA_2_2: Usual = Usual;
pub const D2D1_EXTEND_MODE_CLAMP: SpreadMode = SpreadMode::Pad;
pub const D2D1_EXTEND_MODE_WRAP: SpreadMode = SpreadMode::Repeat;
pub const D2D1_BITMAP_INTERPOLATION_MODE_LINEAR: FilterQuality = FilterQuality::Bilinear;
pub const D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR: FilterQuality = FilterQuality::Nearest;
pub const D2D1_DRAW_TEXT_OPTIONS_NONE: bool = false;
pub const D2D1_DRAW_TEXT_OPTIONS_CLIP: bool = true;

pub type DWRITE_FONT_WEIGHT = u16;
pub const DWRITE_FONT_WEIGHT_LIGHT: DWRITE_FONT_WEIGHT = 300;
pub const DWRITE_FONT_WEIGHT_NORMAL: DWRITE_FONT_WEIGHT = 400;
pub const DWRITE_FONT_WEIGHT_SEMI_BOLD: DWRITE_FONT_WEIGHT = 600;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DWRITE_TEXT_ALIGNMENT {
    Leading,
    Center,
    Trailing,
}

pub const DWRITE_TEXT_ALIGNMENT_LEADING: DWRITE_TEXT_ALIGNMENT = DWRITE_TEXT_ALIGNMENT::Leading;
pub const DWRITE_TEXT_ALIGNMENT_CENTER: DWRITE_TEXT_ALIGNMENT = DWRITE_TEXT_ALIGNMENT::Center;
pub const DWRITE_TEXT_ALIGNMENT_TRAILING: DWRITE_TEXT_ALIGNMENT = DWRITE_TEXT_ALIGNMENT::Trailing;

#[derive(Clone, Copy, Debug, Default)]
pub struct DWRITE_TEXT_METRICS {
    pub width: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct DWRITE_TEXT_RANGE {
    pub startPosition: u32,
    pub length: u32,
}

// red and blue trade places everywhere, so the pixels come out as bgra
fn swapped(c: D2D1_COLOR_F, opacity: f32) -> Color {
    let part = |v: f32| v.clamp(0.0, 1.0);
    Color::from_rgba(part(c.b), part(c.g), part(c.r), part(c.a * opacity))
        .unwrap_or(Color::TRANSPARENT)
}

#[derive(Clone)]
pub struct ID2D1Bitmap(Rc<Pixmap>);

impl ID2D1Bitmap {
    pub fn GetSize(&self) -> D2D_SIZE_F {
        D2D_SIZE_F {
            width: self.0.width() as f32,
            height: self.0.height() as f32,
        }
    }
}

pub type ID2D1GradientStopCollection = Rc<Vec<D2D1_GRADIENT_STOP>>;
pub type ID2D1Brush = Brush;
pub type ID2D1SolidColorBrush = Brush;
pub type ID2D1LinearGradientBrush = Brush;
pub type ID2D1PathGeometry = Path;

#[derive(Clone)]
pub struct Brush {
    look: Rc<Look>,
    opacity: Rc<Cell<f32>>,
}

enum Look {
    Solid(D2D1_COLOR_F),
    Linear(D2D_POINT_2F, D2D_POINT_2F, ID2D1GradientStopCollection),
    Radial(
        D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES,
        ID2D1GradientStopCollection,
    ),
    Picture(ID2D1Bitmap, D2D1_BITMAP_BRUSH_PROPERTIES, Matrix3x2),
}

impl Brush {
    fn new(look: Look, opacity: f32) -> Self {
        Self {
            look: Rc::new(look),
            opacity: Rc::new(Cell::new(opacity)),
        }
    }

    pub fn SetOpacity(&self, opacity: f32) {
        self.opacity.set(opacity);
    }

    fn paint(&self) -> Paint<'_> {
        let opacity = self.opacity.get();
        let stops = |list: &[D2D1_GRADIENT_STOP]| -> Vec<GradientStop> {
            let stop =
                |s: &D2D1_GRADIENT_STOP| GradientStop::new(s.position, swapped(s.color, opacity));
            list.iter().map(stop).collect()
        };
        let place = |p: D2D_POINT_2F| tiny_skia::Point::from_xy(p.x, p.y);
        let last = |list: &[D2D1_GRADIENT_STOP]| {
            let color = list.last().map_or(Default::default(), |s| s.color);
            Shader::SolidColor(swapped(color, opacity))
        };
        let shader = match &*self.look {
            Look::Solid(color) => Shader::SolidColor(swapped(*color, opacity)),
            Look::Linear(from, to, list) => LinearGradient::new(
                place(*from),
                place(*to),
                stops(list),
                SpreadMode::Pad,
                Transform::identity(),
            )
            .unwrap_or_else(|| last(list)),
            Look::Radial(round, list) => {
                let middle = tiny_skia::Point::from_xy(0.0, 0.0);
                let size = Transform::from_row(
                    round.radiusX,
                    0.0,
                    0.0,
                    round.radiusY,
                    round.center.x,
                    round.center.y,
                );
                RadialGradient::new(middle, 0.0, middle, 1.0, stops(list), SpreadMode::Pad, size)
                    .unwrap_or_else(|| last(list))
            }
            Look::Picture(bitmap, look, transform) => Pattern::new(
                bitmap.0.as_ref().as_ref(),
                look.extendModeX,
                look.interpolationMode,
                opacity.clamp(0.0, 1.0),
                transform.scaled(1.0),
            ),
        };
        Paint {
            shader,
            ..Paint::default()
        }
    }

    // the colour at a place, for text
    fn at(&self, x: f32, y: f32) -> [f32; 4] {
        let opacity = self.opacity.get();
        let plain = |c: D2D1_COLOR_F| [c.b, c.g, c.r, (c.a * opacity).clamp(0.0, 1.0)];
        let (from, to, list) = match &*self.look {
            Look::Solid(color) => return plain(*color),
            Look::Linear(from, to, list) => (from, to, list),
            Look::Radial(_, list) => return plain(list[0].color),
            Look::Picture(..) => return [0.0; 4],
        };
        let (dx, dy) = (to.x - from.x, to.y - from.y);
        let t = ((x - from.x) * dx + (y - from.y) * dy) / (dx * dx + dy * dy).max(1e-6);
        let next = list.iter().position(|s| s.position > t);
        let next = next.unwrap_or(list.len());
        if next == 0 || next == list.len() {
            return plain(list[next.min(list.len() - 1)].color);
        }
        let (a, b) = (list[next - 1], list[next]);
        let t = (t - a.position) / (b.position - a.position);
        let (a, b) = (plain(a.color), plain(b.color));
        std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
    }

    fn is_plain(&self) -> bool {
        matches!(*self.look, Look::Solid(_))
    }
}

// one line of text, ready to be drawn
pub struct IDWriteTextLayout {
    shaped: Rc<Shaped>,
    width: Cell<f32>,
    height: f32,
    align: DWRITE_TEXT_ALIGNMENT,
    left_out: RefCell<Vec<DWRITE_TEXT_RANGE>>,
}

impl IDWriteTextLayout {
    pub fn GetMetrics(&self, metrics: &mut DWRITE_TEXT_METRICS) -> Result<()> {
        metrics.width = self.shaped.width;
        Ok(())
    }

    pub fn SetMaxWidth(&self, width: f32) -> Result<()> {
        self.width.set(width);
        Ok(())
    }

    // only ever used to leave letters out
    pub fn SetDrawingEffect(&self, _clear: &Brush, range: DWRITE_TEXT_RANGE) -> Result<()> {
        self.left_out.borrow_mut().push(range);
        Ok(())
    }

    fn shows(&self, letter: u32) -> bool {
        let gone =
            |r: &DWRITE_TEXT_RANGE| (r.startPosition..r.startPosition + r.length).contains(&letter);
        !self.left_out.borrow().iter().any(gone)
    }
}

pub struct ID2D1StrokeStyle;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Bounds {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
}

impl Bounds {
    fn has(&self, b: tiny_skia::Rect) -> bool {
        b.left() >= self.left
            && b.right() <= self.right
            && b.top() >= self.top
            && b.bottom() <= self.bottom
    }

    fn both(self, other: Self) -> Self {
        Self {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        }
    }
}

struct Clip {
    bounds: Bounds,
    mask: Option<Mask>,
}

struct Layer {
    pixmap: Pixmap,
    // what it is cut to when it is done, and how see-through it is
    shape: Option<(Path, f32)>,
}

struct State {
    layers: Vec<Layer>,
    spare: Vec<Pixmap>,
    clips: Vec<Clip>,
    transform: Matrix3x2,
}

pub struct Target {
    scale: f32,
    state: RefCell<State>,
}

impl Target {
    fn new(width: u32, height: u32, scale: f32) -> Result<Self> {
        let pixmap = Pixmap::new(width, height).ok_or("no room for the picture")?;
        Ok(Self {
            scale,
            state: RefCell::new(State {
                layers: vec![Layer {
                    pixmap,
                    shape: None,
                }],
                spare: Vec::new(),
                clips: Vec::new(),
                transform: Matrix3x2::identity(),
            }),
        })
    }

    pub fn GetTransform(&self, transform: &mut Matrix3x2) {
        *transform = self.state.borrow().transform;
    }

    pub fn SetTransform(&self, transform: &Matrix3x2) {
        self.state.borrow_mut().transform = *transform;
    }

    // `spread` is how far the paint reaches past the path
    fn paint(
        &self,
        path: &Path,
        spread: f32,
        draw: impl FnOnce(&mut Pixmap, Transform, Option<&Mask>),
    ) {
        let state = &mut *self.state.borrow_mut();
        let transform = state.transform.scaled(self.scale);
        let layer = state.layers.last_mut().expect("there is always one");
        let mut mask = None;
        if let Some(clip) = state.clips.last_mut() {
            let reach = path.bounds().outset(spread, spread);
            let reach = reach.and_then(|r| r.transform(transform));
            if !reach.is_some_and(|r| clip.bounds.has(r)) {
                let size = (layer.pixmap.width(), layer.pixmap.height());
                mask = Some(&*clip.mask.get_or_insert_with(|| mask_of(clip.bounds, size)));
            }
        }
        draw(&mut layer.pixmap, transform, mask);
    }

    fn fill(&self, path: &Path, brush: &Brush) {
        self.paint(path, 0.0, |pixmap, transform, mask| {
            pixmap.fill_path(path, &brush.paint(), FillRule::Winding, transform, mask);
        });
    }

    fn stroke(&self, path: &Path, brush: &Brush, width: f32, round: bool) {
        let stroke = Stroke {
            width,
            line_cap: if round { LineCap::Round } else { LineCap::Butt },
            line_join: if round {
                LineJoin::Round
            } else {
                LineJoin::Miter
            },
            ..Stroke::default()
        };
        self.paint(path, width, |pixmap, transform, mask| {
            pixmap.stroke_path(path, &brush.paint(), &stroke, transform, mask);
        });
    }

    pub fn FillRoundedRectangle(&self, r: &D2D1_ROUNDED_RECT, brush: &Brush) {
        if let Some(path) = rounded(r) {
            self.fill(&path, brush);
        }
    }

    pub fn DrawRoundedRectangle(
        &self,
        r: &D2D1_ROUNDED_RECT,
        brush: &Brush,
        width: f32,
        _style: Option<&ID2D1StrokeStyle>,
    ) {
        if let Some(path) = rounded(r) {
            self.stroke(&path, brush, width, false);
        }
    }

    pub fn FillEllipse(&self, e: &D2D1_ELLIPSE, brush: &Brush) {
        if let Some(path) = oval(e) {
            self.fill(&path, brush);
        }
    }

    pub fn DrawEllipse(
        &self,
        e: &D2D1_ELLIPSE,
        brush: &Brush,
        width: f32,
        _style: Option<&ID2D1StrokeStyle>,
    ) {
        if let Some(path) = oval(e) {
            self.stroke(&path, brush, width, false);
        }
    }

    pub fn DrawLine(
        &self,
        from: D2D_POINT_2F,
        to: D2D_POINT_2F,
        brush: &Brush,
        width: f32,
        _round: &ID2D1StrokeStyle,
    ) {
        if let Some(path) = lines(&[from, to], false) {
            self.stroke(&path, brush, width, true);
        }
    }

    pub fn DrawGeometry(&self, path: &Path, brush: &Brush, width: f32, _round: &ID2D1StrokeStyle) {
        self.stroke(path, brush, width, true);
    }

    pub fn FillGeometry(&self, path: &Path, brush: &Brush, _opacity: Option<&Brush>) {
        self.fill(path, brush);
    }

    pub fn DrawBitmap(
        &self,
        bitmap: &ID2D1Bitmap,
        place: Option<&D2D_RECT_F>,
        opacity: f32,
        look: FilterQuality,
        _from: Option<&D2D_RECT_F>,
    ) {
        let size = bitmap.GetSize();
        let whole = D2D_RECT_F {
            left: 0.0,
            top: 0.0,
            right: size.width,
            bottom: size.height,
        };
        let r = place.copied().unwrap_or(whole);
        let transform = Matrix3x2 {
            M11: (r.right - r.left) / size.width,
            M22: (r.bottom - r.top) / size.height,
            M31: r.left,
            M32: r.top,
            ..Default::default()
        };
        let look = D2D1_BITMAP_BRUSH_PROPERTIES {
            extendModeX: SpreadMode::Pad,
            extendModeY: SpreadMode::Pad,
            interpolationMode: look,
        };
        let brush = Brush::new(Look::Picture(bitmap.clone(), look, transform), opacity);
        if let Some(r) = tiny_skia::Rect::from_ltrb(r.left, r.top, r.right, r.bottom) {
            self.fill(&PathBuilder::from_rect(r), &brush);
        }
    }

    pub fn PushAxisAlignedClip(&self, r: &D2D_RECT_F, _smooth: Usual) {
        let state = &mut *self.state.borrow_mut();
        let m = state.transform;
        let x = |v: f32| (v * m.M11 + m.M31) * self.scale;
        let y = |v: f32| (v * m.M22 + m.M32) * self.scale;
        let mut bounds = Bounds {
            left: x(r.left),
            top: y(r.top),
            right: x(r.right),
            bottom: y(r.bottom),
        };
        if let Some(outer) = state.clips.last() {
            bounds = bounds.both(outer.bounds);
        }
        state.clips.push(Clip { bounds, mask: None });
    }

    pub fn PopAxisAlignedClip(&self) {
        self.state.borrow_mut().clips.pop();
    }

    pub fn CreateSolidColorBrush(
        &self,
        color: &D2D1_COLOR_F,
        _more: Option<&D2D1_BRUSH_PROPERTIES>,
    ) -> Result<Brush> {
        Ok(Brush::new(Look::Solid(*color), 1.0))
    }

    pub fn CreateGradientStopCollection(
        &self,
        stops: &[D2D1_GRADIENT_STOP],
        _gamma: Usual,
        _past: SpreadMode,
    ) -> Result<ID2D1GradientStopCollection> {
        Ok(Rc::new(stops.to_vec()))
    }

    pub fn CreateLinearGradientBrush(
        &self,
        ends: &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES,
        more: Option<&D2D1_BRUSH_PROPERTIES>,
        stops: &ID2D1GradientStopCollection,
    ) -> Result<Brush> {
        let look = Look::Linear(ends.startPoint, ends.endPoint, stops.clone());
        Ok(Brush::new(look, more.map_or(1.0, |m| m.opacity)))
    }

    pub fn CreateRadialGradientBrush(
        &self,
        round: &D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES,
        more: Option<&D2D1_BRUSH_PROPERTIES>,
        stops: &ID2D1GradientStopCollection,
    ) -> Result<Brush> {
        let look = Look::Radial(*round, stops.clone());
        Ok(Brush::new(look, more.map_or(1.0, |m| m.opacity)))
    }

    pub fn CreateBitmapBrush(
        &self,
        bitmap: &ID2D1Bitmap,
        look: Option<&D2D1_BITMAP_BRUSH_PROPERTIES>,
        more: Option<&D2D1_BRUSH_PROPERTIES>,
    ) -> Result<Brush> {
        let look = look.copied().unwrap_or(D2D1_BITMAP_BRUSH_PROPERTIES {
            extendModeX: SpreadMode::Pad,
            extendModeY: SpreadMode::Pad,
            interpolationMode: FilterQuality::Bilinear,
        });
        let more = more.copied().unwrap_or(D2D1_BRUSH_PROPERTIES {
            opacity: 1.0,
            transform: Matrix3x2::identity(),
        });
        let look = Look::Picture(bitmap.clone(), look, more.transform);
        Ok(Brush::new(look, more.opacity))
    }

    pub fn DrawTextLayout(
        &self,
        at: D2D_POINT_2F,
        line: &IDWriteTextLayout,
        brush: &Brush,
        clipped: bool,
    ) {
        let state = &mut *self.state.borrow_mut();
        let m = state.transform;
        let (wide, tall) = (m.M11 * self.scale, m.M22 * self.scale);
        let (left, top) = (m.M31 * self.scale, m.M32 * self.scale);
        let pixmap = &mut state.layers.last_mut().expect("there is always one").pixmap;
        let mut bounds = Bounds {
            left: 0.0,
            top: 0.0,
            right: pixmap.width() as f32,
            bottom: pixmap.height() as f32,
        };
        if let Some(clip) = state.clips.last() {
            bounds = bounds.both(clip.bounds);
        }
        let room = line.width.get();
        if clipped {
            // a little more than the box, letters lean over its edge
            bounds.left = bounds.left.max((at.x - 2.0) * wide + left);
            bounds.right = bounds.right.min((at.x + room + 2.0) * wide + left);
        }
        let start = match line.align {
            DWRITE_TEXT_ALIGNMENT::Leading => 0.0,
            DWRITE_TEXT_ALIGNMENT::Center => (room - line.shaped.width) / 2.0,
            DWRITE_TEXT_ALIGNMENT::Trailing => room - line.shaped.width,
        };
        let base = at.y + line.height / 2.0 + line.shaped.drop;
        let stride = pixmap.width() as usize * 4;
        let pixels = pixmap.data_mut();
        let plain = brush.is_plain().then(|| brush.at(0.0, 0.0));
        text::each_pixel(
            &line.shaped,
            |letter| line.shows(letter),
            (at.x + start, base),
            ((wide, left), (tall, top)),
            |x, y, light| {
                let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                let inside = fx >= bounds.left
                    && fx < bounds.right
                    && fy >= bounds.top
                    && fy < bounds.bottom;
                if !inside {
                    return;
                }
                let tint = plain.unwrap_or_else(|| brush.at((fx - left) / wide, (fy - top) / tall));
                let (color, alpha) = match light {
                    text::Light::Share(share) => ([tint[0], tint[1], tint[2]], tint[3] * share),
                    text::Light::Own([r, g, b], alpha) => ([b, g, r], alpha * tint[3]),
                };
                let i = y as usize * stride + x as usize * 4;
                let pixel = &mut pixels[i..i + 4];
                for (old, new) in pixel.iter_mut().zip([color[0], color[1], color[2], 1.0]) {
                    let mixed = new * alpha + f32::from(*old) / 255.0 * (1.0 - alpha);
                    *old = (mixed * 255.0 + 0.5) as u8;
                }
            },
        );
    }
}

fn mask_of(b: Bounds, (width, height): (u32, u32)) -> Mask {
    let mut mask = Mask::new(width, height).expect("as large as the picture");
    if let Some(r) = tiny_skia::Rect::from_ltrb(b.left, b.top, b.right, b.bottom) {
        let path = PathBuilder::from_rect(r);
        mask.fill_path(&path, FillRule::Winding, true, Transform::identity());
    }
    mask
}

fn lines(points: &[D2D_POINT_2F], closed: bool) -> Option<Path> {
    let mut path = PathBuilder::new();
    path.move_to(points[0].x, points[0].y);
    for p in &points[1..] {
        path.line_to(p.x, p.y);
    }
    if closed {
        path.close();
    }
    path.finish()
}

fn oval(e: &D2D1_ELLIPSE) -> Option<Path> {
    let (x, y) = (e.point.x, e.point.y);
    let r = tiny_skia::Rect::from_ltrb(x - e.radiusX, y - e.radiusY, x + e.radiusX, y + e.radiusY)?;
    PathBuilder::from_oval(r)
}

fn rounded(r: &D2D1_ROUNDED_RECT) -> Option<Path> {
    // how far the handles of a quarter circle reach
    const REACH: f32 = 0.552_284_8;
    let D2D_RECT_F {
        left,
        top,
        right,
        bottom,
    } = r.rect;
    let whole = tiny_skia::Rect::from_ltrb(left, top, right, bottom)?;
    let rx = r.radiusX.min(whole.width() / 2.0);
    let ry = r.radiusY.min(whole.height() / 2.0);
    if rx <= 0.0 || ry <= 0.0 {
        return Some(PathBuilder::from_rect(whole));
    }
    let (cx, cy) = (rx * (1.0 - REACH), ry * (1.0 - REACH));
    let mut p = PathBuilder::new();
    p.move_to(left + rx, top);
    p.line_to(right - rx, top);
    p.cubic_to(right - cx, top, right, top + cy, right, top + ry);
    p.line_to(right, bottom - ry);
    p.cubic_to(right, bottom - cy, right - cx, bottom, right - rx, bottom);
    p.line_to(left + rx, bottom);
    p.cubic_to(left + cx, bottom, left, bottom - cy, left, bottom - ry);
    p.line_to(left, top + ry);
    p.cubic_to(left, top + cy, left + cx, top, left + rx, top);
    p.close();
    p.finish()
}

pub struct Canvas {
    pub target: Target,
    pub round: ID2D1StrokeStyle,
    pub icon_font: PCWSTR,
    pub text_font: PCWSTR,
    pub display_font: PCWSTR,
    pub width: i32,
    pub height: i32,
}

impl Canvas {
    pub fn new(width: i32, height: i32, dpi: f32) -> Result<Self> {
        let font = text::usual_font();
        Ok(Self {
            target: Target::new(width as u32, height as u32, dpi / 96.0)?,
            round: ID2D1StrokeStyle,
            icon_font: text::ICONS,
            text_font: font,
            display_font: font,
            width,
            height,
        })
    }

    // always all of it here, the window sends only the rows that changed
    pub fn begin(&self, _left: i32, _width: i32) -> Result<()> {
        let state = &mut *self.target.state.borrow_mut();
        state.transform = Matrix3x2::identity();
        state.clips.clear();
        state.layers.truncate(1);
        state.layers[0].pixmap.fill(Color::TRANSPARENT);
        Ok(())
    }

    pub fn end(&self) -> Result<()> {
        text::tidy();
        Ok(())
    }

    pub fn left(&self) -> f32 {
        0.0
    }

    pub fn pixels(&self) -> &[u8] {
        // like the memory windows draws into: only looked at between two frames
        let state = unsafe { &*self.target.state.as_ptr() };
        state.layers[0].pixmap.data()
    }

    // premultiplied bgra
    pub fn bitmap(&self, width: u32, height: u32, bgra: &[u8]) -> Result<ID2D1Bitmap> {
        let mut pixmap = Pixmap::new(width, height).ok_or("an empty picture")?;
        let size = pixmap.data().len();
        pixmap.data_mut().copy_from_slice(&bgra[..size]);
        Ok(ID2D1Bitmap(Rc::new(pixmap)))
    }

    // a picture file as pixels, made smaller if it is large
    pub fn decode(&self, bytes: &[u8], short_side: f32) -> Result<(u32, u32, Vec<u8>)> {
        let picture = image::load_from_memory(bytes)?;
        let (w, h) = (picture.width(), picture.height());
        let shrink = (short_side / w.min(h).max(1) as f32).min(1.0);
        let w = ((w as f32 * shrink).round() as u32).max(1);
        let h = ((h as f32 * shrink).round() as u32).max(1);
        let smooth = image::imageops::FilterType::Triangle;
        let picture = picture.resize_exact(w, h, smooth).into_rgba8();
        let pixels = picture.pixels().flat_map(|p| {
            let [r, g, b, a] = p.0;
            let part = |v: u8| ((u32::from(v) * u32::from(a) + 127) / 255) as u8;
            [part(b), part(g), part(r), a]
        });
        Ok((w, h, pixels.collect()))
    }

    // painted once, then used as a bitmap
    pub fn picture(
        &self,
        size: D2D_SIZE_F,
        paint: impl FnOnce(&Target) -> Result<()>,
    ) -> Result<ID2D1Bitmap> {
        let scale = self.target.scale;
        let side = |v: f32| (v * scale).ceil() as u32;
        let target = Target::new(side(size.width), side(size.height), scale)?;
        paint(&target)?;
        let mut state = target.state.into_inner();
        Ok(ID2D1Bitmap(Rc::new(state.layers.remove(0).pixmap)))
    }

    // everything drawn until pop_layer is cut to the shape and fades as one
    pub fn push_layer(&self, shape: &D2D1_ROUNDED_RECT, opacity: f32) -> Result<()> {
        let state = &mut *self.target.state.borrow_mut();
        let transform = state.transform.scaled(self.target.scale);
        let shape = rounded(shape).and_then(|path| path.transform(transform));
        let pixmap = match state.spare.pop() {
            Some(mut pixmap) => {
                pixmap.fill(Color::TRANSPARENT);
                pixmap
            }
            None => Pixmap::new(self.width as u32, self.height as u32).ok_or("no room")?,
        };
        // an empty shape shows nothing
        let shape = shape.map(|path| (path, opacity));
        state.layers.push(Layer { pixmap, shape });
        Ok(())
    }

    pub fn pop_layer(&self) {
        let state = &mut *self.target.state.borrow_mut();
        let Some(top) = state.layers.pop() else {
            return;
        };
        let below = state.layers.last_mut().expect("there is always one");
        if let Some((path, opacity)) = &top.shape {
            let whole = Transform::identity();
            let look = PixmapPaint {
                opacity: opacity.clamp(0.0, 1.0),
                ..PixmapPaint::default()
            };
            let mut mask = Mask::new(top.pixmap.width(), top.pixmap.height());
            if let Some(mask) = &mut mask {
                mask.fill_path(path, FillRule::Winding, true, whole);
            }
            below
                .pixmap
                .draw_pixmap(0, 0, top.pixmap.as_ref(), &look, whole, mask.as_ref());
        }
        state.spare.push(top.pixmap);
    }

    pub fn path(&self, points: &[D2D_POINT_2F], closed: bool) -> Result<Path> {
        lines(points, closed).ok_or_else(|| "an empty path".into())
    }

    // one line of text, in the middle of the height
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
        Ok(IDWriteTextLayout {
            shaped: text::shape(font, text, size, weight, spacing),
            width: Cell::new(width),
            height,
            align,
            left_out: RefCell::default(),
        })
    }
}

// lines of text: which letters go where, and what they look like
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use cosmic_text::{
    fontdb, Attrs, AttrsList, CacheKey, CacheKeyFlags, Family, FeatureTag, FontFeatures,
    FontSystem, Hinting, LayoutGlyph, ShapeLine, Shaping, SwashCache, SwashContent, Weight, Wrap,
};

pub const ICONS: &str = "Mochipill Icons";
// our own font, carried inside the program like on windows
const OWN_FONT: &str = "Sour Gummy";
// lines and letters kept before starting over
const MAX_LINES: usize = 400;
const MAX_LETTERS: usize = 4000;

pub struct Shaped {
    pub width: f32,
    // from the middle of the line down to where the letters stand
    pub drop: f32,
    glyphs: Vec<LayoutGlyph>,
    // where each letter starts, counted like windows does
    places: Vec<u32>,
}

pub enum Light {
    Share(f32),
    // emoji bring their own colours
    Own([f32; 3], f32),
}

type Line = (&'static str, String, u32, u16, u32);

struct Fonts {
    system: FontSystem,
    letters: SwashCache,
    lines: HashMap<Line, Rc<Shaped>>,
}

impl Fonts {
    fn load() -> Self {
        let mut system = FontSystem::new();
        let icons: &[u8] = include_bytes!("icons.ttf");
        system.db_mut().load_font_data(icons.to_vec());
        let own: [&[u8]; 3] = [
            include_bytes!("../fonts/SourGummy-Light.ttf"),
            include_bytes!("../fonts/SourGummy-Regular.ttf"),
            include_bytes!("../fonts/SourGummy-SemiBold.ttf"),
        ];
        for font in own {
            system.db_mut().load_font_data(font.to_vec());
        }
        Self {
            system,
            letters: SwashCache::new(),
            lines: HashMap::new(),
        }
    }

    #[cfg(test)]
    fn has(&self, name: &str) -> bool {
        let named = |face: &fontdb::FaceInfo| face.families.iter().any(|(n, _)| n == name);
        self.system.db().faces().any(named)
    }

    fn shape(&mut self, (font, text, size, weight, spacing): &Line) -> Shaped {
        let (size, spacing) = (f32::from_bits(*size), f32::from_bits(*spacing));
        // these are drawn smaller than the ones of windows
        let size = if *font == ICONS { size * 1.1 } else { size };
        let mut features = FontFeatures::new();
        // digits of one width, so a clock does not wobble
        features.enable(FeatureTag::new(b"tnum"));
        let mut attrs = Attrs::new()
            .family(Family::Name(font))
            .weight(Weight(*weight))
            .font_features(features);
        if spacing != 0.0 {
            attrs = attrs.letter_spacing(spacing / size);
        }
        let list = AttrsList::new(&attrs);
        let line = ShapeLine::new(&mut self.system, text, &list, Shaping::Advanced, 4);
        let lines = line.layout(size, None, Wrap::None, None, None, Hinting::Disabled);
        let line = lines.into_iter().next();
        let (width, glyphs) = line.map_or((0.0, Vec::new()), |line| (line.w, line.glyphs));
        let place = |glyph: &LayoutGlyph| text[..glyph.start].encode_utf16().count() as u32;
        Shaped {
            width,
            drop: size * self.drop_of(font, *weight),
            places: glyphs.iter().map(place).collect(),
            glyphs,
        }
    }

    // measured by its capitals, so every font sits at the same height
    fn drop_of(&mut self, font: &str, weight: u16) -> f32 {
        if font == ICONS {
            return 0.5;
        }
        let found = self.system.db().query(&fontdb::Query {
            families: &[Family::Name(font), Family::SansSerif],
            weight: Weight(weight),
            ..Default::default()
        });
        let font = found.and_then(|id| self.system.get_font(id, Weight(weight)));
        let capital = font.map_or(0.7, |font| {
            let sizes = font.as_swash().metrics(&[]);
            sizes.cap_height / f32::from(sizes.units_per_em.max(1))
        });
        let capital = if capital > 0.3 { capital } else { 0.7 };
        capital / 2.0 + 0.06
    }
}

thread_local! {
    static OPEN: RefCell<Option<Fonts>> = const { RefCell::new(None) };
}

fn with<T>(run: impl FnOnce(&mut Fonts) -> T) -> T {
    OPEN.with_borrow_mut(|fonts| run(fonts.get_or_insert_with(Fonts::load)))
}

pub fn usual_font() -> &'static str {
    OWN_FONT
}

pub fn shape(font: &'static str, text: &str, size: f32, weight: u16, spacing: f32) -> Rc<Shaped> {
    with(|fonts| {
        let line = (
            font,
            text.replace(['\r', '\n'], " "),
            size.to_bits(),
            weight,
            spacing.to_bits(),
        );
        if let Some(shaped) = fonts.lines.get(&line) {
            return shaped.clone();
        }
        let shaped = Rc::new(fonts.shape(&line));
        fonts.lines.insert(line, shaped.clone());
        shaped
    })
}

// between two frames, so memory does not grow for ever
pub fn tidy() {
    with(|fonts| {
        if fonts.lines.len() > MAX_LINES {
            fonts.lines.clear();
        }
        if fonts.letters.image_cache.len() > MAX_LETTERS {
            fonts.letters.image_cache.clear();
        }
    });
}

// goes over every pixel the letters touch, with how much of it they cover
pub fn each_pixel(
    line: &Shaped,
    shows: impl Fn(u32) -> bool,
    (x, base): (f32, f32),
    ((wide, left), (tall, top)): ((f32, f32), (f32, f32)),
    mut put: impl FnMut(i32, i32, Light),
) {
    with(|fonts| {
        for (glyph, place) in line.glyphs.iter().zip(&line.places) {
            if !shows(*place) {
                continue;
            }
            let right = x + glyph.x + glyph.font_size * glyph.x_offset;
            let down = base + glyph.y - glyph.font_size * glyph.y_offset;
            // letters count upwards
            let (key, px, up) = CacheKey::new(
                glyph.font_id,
                glyph.glyph_id,
                glyph.font_size * wide.abs(),
                (right * wide + left, -(down * tall + top)),
                glyph.font_weight,
                glyph.cache_key_flags | CacheKeyFlags::DISABLE_HINTING,
            );
            let Some(image) = fonts.letters.get_image(&mut fonts.system, key) else {
                continue;
            };
            let at = image.placement;
            let (px, py) = (px + at.left, -up - at.top);
            let columns = at.width.max(1) as usize;
            match image.content {
                SwashContent::Mask => {
                    for (i, cover) in image.data.iter().enumerate().filter(|(_, c)| **c > 0) {
                        let (dx, dy) = ((i % columns) as i32, (i / columns) as i32);
                        put(px + dx, py + dy, Light::Share(f32::from(*cover) / 255.0));
                    }
                }
                SwashContent::Color | SwashContent::SubpixelMask => {
                    for (i, p) in image.data.chunks_exact(4).enumerate() {
                        let (dx, dy) = ((i % columns) as i32, (i / columns) as i32);
                        let part = |i: usize| f32::from(p[i]) / 255.0;
                        let color = [part(0), part(1), part(2)];
                        put(px + dx, py + dy, Light::Own(color, part(3)));
                    }
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_comes_from_our_own_font() {
        with(|fonts| {
            for weight in [300, 400, 600] {
                let line = (usual_font(), "Mochi".to_owned(), 20f32.to_bits(), weight, 0);
                let shaped = fonts.shape(&line);
                let used = fonts.system.db().face(shaped.glyphs[0].font_id).unwrap();
                assert_eq!(used.families[0].0, OWN_FONT);
                assert_eq!(used.weight.0, weight);
            }
        });
    }

    #[test]
    fn icons_come_from_our_own_font() {
        with(|fonts| {
            assert!(fonts.has(ICONS));
            let line = (ICONS, "\u{E767}".to_owned(), 20f32.to_bits(), 400, 0);
            let shaped = fonts.shape(&line);
            let used = fonts.system.db().face(shaped.glyphs[0].font_id).unwrap();
            assert_eq!(used.families[0].0, ICONS);
        });
    }
}

//! # Veka Text
//!
//! Fonts and text layout (with [Parley]). The result, [`TextLayout`], gives the size of the text and its
//! placed glyphs; it is added to a [`DrawList`] without rasterizing anything: each renderer draws the glyphs
//! in its own way.
//!
//! Les polices sont fournies en octets (par défaut, LT Flode Neue est embarquée) et restent les
//! principales. The host can also give a way to read the system's fonts
//! ([`TextSystem::set_system_fonts`], which `veka-app` does on Windows and macOS): they only serve for the
//! characters the others lack (Arabic, Hebrew, Chinese, Japanese, Korean, emoji, symbols), are only read at
//! the first text that needs them, and are never picked by name. The core does not look at the system.
//!
//! [Parley]: https://github.com/linebender/parley

use std::sync::Arc;

mod edit;
mod lines;
mod rich;
mod rich_edit;
pub use edit::{EditBuffer, EditOp, EditView};
pub use rich::{LinePattern, OBJECT, Paragraph, SpanStyle, TextAlignment, TextFit, TextLine, Truncation};
pub use rich_edit::{RichEditBuffer, RichView};

use parley::fontique::{Blob, Collection, CollectionOptions, SourceCache};
use parley::{FontContext, FontFamily, FontFamilyName, FontWeight, Language, LayoutContext, StyleProperty};
use veka_foundation::{Color, Point, Rect, Size};
use veka_graphics::{DrawList, FontRef, Glyph};

/// Name of the family embedded by default.
pub const DEFAULT_FAMILY: &str = "LT Flode Neue";

/// Weight, from 1 to 1000 (400 = normal, 700 = bold).
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Weight(pub f32);

#[allow(non_upper_case_globals)]
impl Weight {
    pub const Thin: Weight = Weight(100.0);
    pub const ExtraLight: Weight = Weight(200.0);
    pub const Light: Weight = Weight(300.0);
    pub const Regular: Weight = Weight(400.0);
    pub const Medium: Weight = Weight(500.0);
    pub const SemiBold: Weight = Weight(600.0);
    pub const Bold: Weight = Weight(700.0);
    pub const ExtraBold: Weight = Weight(800.0);
    pub const Black: Weight = Weight(900.0);
}

impl Default for Weight {
    fn default() -> Self {
        Weight::Regular
    }
}

/// Style of a text.
#[derive(Clone, Debug, PartialEq)]
pub struct TextStyle {
    /// Family; `None` = default family of the [`TextSystem`].
    pub family: Option<Arc<str>>,
    /// Size in logical points.
    pub size: f32,
    pub weight: Weight,
    pub color: Color,
    /// The italic of the family, or slanted glyphs when it has none.
    pub italic: bool,
    /// The family set by [`TextSystem::set_monospace_family`] (the default family while there is none).
    pub monospaced: bool,
    /// Extra space after each character, in points (`tracking`, `kerning`).
    pub tracking: f32,
    /// Raises the glyphs (lowers them when negative), in points.
    pub baseline_offset: f32,
    pub underline: Option<TextLine>,
    pub strikethrough: Option<TextLine>,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            family: None,
            size: 17.0,
            weight: Weight::Regular,
            color: Color::Black,
            italic: false,
            monospaced: false,
            tracking: 0.0,
            baseline_offset: 0.0,
            underline: None,
            strikethrough: None,
        }
    }
}

/// A run of glyphs of a font, placed relative to the top left corner of the text.
#[derive(Clone, Debug)]
pub struct TextRun {
    pub font: FontRef,
    pub size: f32,
    pub color: Color,
    pub glyphs: Vec<Glyph>,
    /// Slant of glyphs drawn italic with a family that has no italic, in degrees (0: none).
    pub skew: f32,
    /// The baseline of the run, from the top of the text (the slant turns around it).
    pub baseline: f32,
}

/// A text laid out.
#[derive(Clone, Debug, Default)]
pub struct TextLayout {
    /// Size taken (width of the longest line × height of the lines).
    pub size: Size,
    /// Baseline of the first line, from the top.
    pub first_baseline: f32,
    /// The baseline of the last line, from the top.
    pub last_baseline: f32,
    pub line_count: usize,
    pub runs: Vec<TextRun>,
    /// Underlines and strikethroughs: the rectangles to fill, from the top-left of the text.
    pub decorations: Vec<(Rect, Color)>,
    /// The links: their rectangles (one per piece of line) and their number in the text's links.
    pub links: Vec<(Rect, u32)>,
    /// The inline views (`Text` + a symbol): their rectangles, in the order of the text.
    pub inline_boxes: Vec<Rect>,
    /// The text was shortened with "…" to fit (`line_limit`).
    pub truncated: bool,
    /// The rectangle of each character (its byte index first), only when [`Paragraph::char_boxes`] asks.
    pub char_boxes: Vec<(usize, veka_foundation::Rect)>,
}

impl TextLayout {
    /// Adds the glyphs and the lines of `other`, `dy` lower.
    pub(crate) fn append(&mut self, other: TextLayout, dy: f32) {
        self.runs.extend(other.runs.into_iter().map(|mut r| {
            r.baseline += dy;
            for g in &mut r.glyphs {
                g.y += dy;
            }
            r
        }));
        let moved = |(r, c): (Rect, Color)| (Rect::new(r.x(), r.y() + dy, r.width(), r.height()), c);
        self.decorations.extend(other.decorations.into_iter().map(moved));
    }

    /// Adds the glyphs to the list, the top left corner of the text at `origin`.
    pub fn draw(&self, list: &mut DrawList, origin: Point) {
        for run in &self.runs {
            let font = list.font(run.font.clone());
            if run.skew != 0.0 {
                // Slanted around the baseline: x' = x + k (baseline - y).
                let k = run.skew.to_radians().tan();
                let by = origin.y + run.baseline;
                list.push(veka_graphics::DrawCommand::PushTransform(
                    veka_foundation::Transform2D {
                        a: 1.0,
                        b: 0.0,
                        c: -k,
                        d: 1.0,
                        tx: k * by,
                        ty: 0.0,
                    },
                ));
                list.glyphs(font, run.size, origin, run.glyphs.iter().copied(), run.color);
                list.push(veka_graphics::DrawCommand::PopTransform);
            } else {
                list.glyphs(font, run.size, origin, run.glyphs.iter().copied(), run.color);
            }
        }
        for (r, c) in &self.decorations {
            list.fill(
                veka_graphics::Shape::Rectangle,
                Rect::new(origin.x + r.x(), origin.y + r.y(), r.width(), r.height()),
                *c,
            );
        }
    }

    /// The link under `p` (from the top-left of the text), by its number.
    pub fn link_at(&self, p: Point) -> Option<u32> {
        self.links.iter().find(|(r, _)| r.contains(p)).map(|(_, l)| *l)
    }
}

/// Reads the system's fonts. The host gives it ([`TextSystem::set_system_fonts`]): this crate is part of
/// the core, which does not look at the system.
pub type SystemFonts = fn() -> Collection;

/// Loaded fonts + layout contexts. One per interface thread.
pub struct TextSystem {
    fonts: FontContext,
    layout: LayoutContext<Color>,
    rich: LayoutContext<rich::Ink>,
    monospace_family: Option<Arc<str>>,
    default_family: Arc<str>,
    /// Families tried after the style's own, for the characters it lacks (a symbol font merged in).
    fallbacks: Vec<Arc<str>>,
    /// The fonts given to this system, and the families they hold: the only ones found by name.
    registered: Vec<Blob<u8>>,
    names: Vec<String>,
    /// How to read the system's fonts, and whether they were read (see [`Self::cover`]).
    system_fonts: Option<SystemFonts>,
    system_loaded: bool,
}

impl std::fmt::Debug for TextSystem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TextSystem")
            .field("default_family", &self.default_family)
            .finish()
    }
}

impl Default for TextSystem {
    fn default() -> Self {
        Self::new()
    }
}

impl TextSystem {
    /// With the embedded fonts if the `default-fonts` feature is on, otherwise empty.
    pub fn new() -> Self {
        let mut system = Self::empty();
        #[cfg(feature = "default-fonts")]
        for data in default_fonts::ALL {
            system.register_font(data);
        }
        system
    }

    /// Sans aucune police.
    pub fn empty() -> Self {
        let collection = Collection::new(CollectionOptions {
            shared: false,
            system_fonts: false,
        });
        Self {
            fonts: FontContext {
                collection,
                source_cache: SourceCache::default(),
            },
            layout: LayoutContext::new(),
            rich: LayoutContext::new(),
            monospace_family: None,
            default_family: DEFAULT_FAMILY.into(),
            fallbacks: Vec::new(),
            registered: Vec::new(),
            names: Vec::new(),
            system_fonts: None,
            system_loaded: false,
        }
    }

    /// Adds a font (OpenType / TrueType, collections included); returns the families found.
    pub fn register_font(&mut self, data: &'static [u8]) -> Vec<String> {
        self.register_font_data(Arc::new(data))
    }

    /// As [`register_font`](Self::register_font), for bytes loaded at run time.
    pub fn register_font_data(&mut self, data: Arc<dyn AsRef<[u8]> + Send + Sync>) -> Vec<String> {
        let data = Blob::new(data);
        let families = self.fonts.collection.register_fonts(data.clone(), None);
        let names: Vec<String> = families
            .iter()
            .filter_map(|(id, _)| self.fonts.collection.family_name(*id).map(str::to_owned))
            .collect();
        if !names.is_empty() {
            self.registered.push(data);
            self.names.extend(names.iter().cloned());
        }
        names
    }

    /// The system's fonts, for the characters the registered ones lack: read at the first text holding one.
    pub fn set_system_fonts(&mut self, read: SystemFonts) {
        self.system_fonts = Some(read);
    }

    pub fn set_default_family(&mut self, family: impl Into<Arc<str>>) {
        self.default_family = family.into();
    }

    /// Merges `family` into every text: its glyphs serve for the characters the text's own font lacks
    /// (icons of a symbol font, for example). The first fallback added is tried first.
    pub fn add_fallback_family(&mut self, family: impl Into<Arc<str>>) {
        let f = family.into();
        if !self.fallbacks.contains(&f) {
            self.fallbacks.push(f);
        }
    }

    /// The font family of a text: its own, the merged ones, then the default one. A name that no
    /// registered font has is left out, so that the system's fonts only serve for missing characters.
    pub(crate) fn families<'a>(&'a self, family: &'a str) -> FontFamily<'a> {
        let mut list: Vec<&str> = Vec::new();
        let merged = self.fallbacks.iter().map(|f| &**f);
        for name in [family].into_iter().chain(merged).chain([&*self.default_family]) {
            if self.names.iter().any(|n| n.eq_ignore_ascii_case(name)) && !list.contains(&name) {
                list.push(name);
            }
        }
        match list[..] {
            [] => FontFamily::named(family),
            [one] => FontFamily::named(one),
            _ => FontFamily::List(
                list.into_iter()
                    .map(FontFamilyName::named)
                    .collect::<Vec<_>>()
                    .into(),
            ),
        }
    }

    /// Reads the system's fonts the first time a text holds a character that Veka's font lacks. They
    /// come after the families of the text, so they are only taken for such characters.
    pub(crate) fn cover(&mut self, text: &str) {
        let Some(read) = self.system_fonts else { return };
        if self.system_loaded || text.is_ascii() || self.default_covers(text) {
            return;
        }
        self.system_loaded = true;
        let mut collection = read();
        // The same blobs as before: the fonts keep their keys in the renderers' caches.
        for data in &self.registered {
            collection.register_fonts(data.clone(), None);
        }
        self.fonts.collection = collection;
    }

    /// The default font has a glyph for every visible character of `text`.
    fn default_covers(&mut self, text: &str) -> bool {
        let Some(family) = self.fonts.collection.family_by_name(&self.default_family) else {
            return false;
        };
        let Some(font) = family.default_font() else {
            return false;
        };
        let Some(data) = font.load(Some(&mut self.fonts.source_cache)) else {
            return false;
        };
        let Some(charmap) = font.charmap_index().charmap(data.as_ref()) else {
            return false;
        };
        text.chars()
            .all(|c| c.is_ascii() || is_invisible(c) || charmap.map(c).is_some_and(|g| g != 0))
    }

    /// Lays out `text`. With `max_width`, the text wraps to fit in the width.
    pub fn layout(&mut self, text: &str, style: &TextStyle, max_width: Option<f32>) -> TextLayout {
        self.layout_rich(text, style, &[], &Paragraph::default(), max_width)
    }

    /// The family of monospaced text (`monospaced`, code); without one, the default family.
    pub fn set_monospace_family(&mut self, family: impl Into<Arc<str>>) {
        self.monospace_family = Some(family.into());
    }

    /// As [`layout`](Self::layout), with colors per byte range (code highlighting); words that are too long
    /// are cut anywhere, as in the editor.
    pub fn layout_colored(
        &mut self,
        text: &str,
        style: &TextStyle,
        max_width: Option<f32>,
        colors: &[(std::ops::Range<usize>, Color)],
    ) -> TextLayout {
        self.cover(text);
        let family = self.family_of(style);
        let families = self.families(&family).into_owned();
        let mut builder = self.layout.ranged_builder(&mut self.fonts, text, 1.0, false);
        builder.push_default(StyleProperty::FontFamily(families));
        builder.push_default(StyleProperty::FontSize(style.size));
        builder.push_default(StyleProperty::FontWeight(FontWeight::new(style.weight.0)));
        builder.push_default(StyleProperty::Brush(style.color));
        builder.push_default(StyleProperty::OverflowWrap(parley::OverflowWrap::Anywhere));
        builder.push_default(StyleProperty::Locale(language_of(text)));
        for (range, color) in colors {
            let end = range.end.min(text.len());
            if range.start < end && text.is_char_boundary(range.start) && text.is_char_boundary(end) {
                builder.push(StyleProperty::Brush(*color), range.start..end);
            }
        }
        let mut layout: parley::Layout<Color> = builder.build(text);
        layout.break_all_lines(max_width);
        convert(&layout)
    }

    /// Parley's contexts (for the editor).
    pub(crate) fn contexts(&mut self) -> (&mut FontContext, &mut LayoutContext<Color>) {
        (&mut self.fonts, &mut self.layout)
    }

    /// The family of a style: its own; otherwise the monospaced one for code, or the default one.
    pub(crate) fn family_of(&self, style: &TextStyle) -> Arc<str> {
        match (&style.family, &self.monospace_family) {
            (Some(own), _) => own.clone(),
            (None, Some(mono)) if style.monospaced => mono.clone(),
            _ => self.default_family.clone(),
        }
    }
}

/// Characters that draw nothing: a font without them lacks nothing.
fn is_invisible(c: char) -> bool {
    c.is_whitespace()
        || c.is_control()
        || matches!(c, '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}' | '\u{2060}'..='\u{206F}')
        || matches!(c, '\u{FE00}'..='\u{FE0F}' | '\u{FEFF}' | OBJECT)
}

/// The language a text is surely in, for the system's fonts: kana mean Japanese, whose kanji are not
/// drawn like Chinese characters.
pub(crate) fn language_of(text: &str) -> Option<Language> {
    let kana = text.chars().any(|c| matches!(c, '\u{3040}'..='\u{30FF}'));
    kana.then(|| Language::parse("ja").ok()).flatten()
}

/// The glyphs of a Parley layout.
pub(crate) fn convert(layout: &parley::Layout<Color>) -> TextLayout {
    rich::convert(layout, 0.0)
}

#[cfg(feature = "default-fonts")]
mod default_fonts {
    macro_rules! font {
        ($name:literal) => {
            include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../fonts/LTFlodeNeue/LTFlodeNeue-",
                $name,
                ".otf"
            )) as &'static [u8]
        };
    }

    /// The weights of LT Flode Neue, upright then italic (SIL Open Font License).
    pub const ALL: &[&[u8]] = &[
        font!("Hairline"),
        font!("Thin"),
        font!("ExtraLight"),
        font!("Light"),
        font!("Regular"),
        font!("News"),
        font!("Medium"),
        font!("SemiBold"),
        font!("Bold"),
        font!("ExtraBold"),
        font!("Black"),
        font!("ExtraBlack"),
        font!("HairlineItalic"),
        font!("ThinItalic"),
        font!("ExtraLightItalic"),
        font!("LightItalic"),
        font!("Italic"),
        font!("NewsItalic"),
        font!("MediumItalic"),
        font!("SemiBoldItalic"),
        font!("BoldItalic"),
        font!("ExtraBoldItalic"),
        font!("BlackItalic"),
        font!("ExtraBlackItalic"),
    ];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_family_is_registered() {
        let mut s = TextSystem::empty();
        let fams = s.register_font(default_fonts::ALL[4]);
        assert_eq!(fams, vec![DEFAULT_FAMILY.to_string()]);
    }

    /// Code (`.monospaced()`), in a `Text` as in a `TextEditor`.
    #[test]
    fn monospaced_text_takes_the_monospace_family() {
        let mut s = TextSystem::new();
        s.set_monospace_family("Code");
        let code = TextStyle {
            monospaced: true,
            ..Default::default()
        };
        assert_eq!(&*s.family_of(&code), "Code");
        assert_eq!(&*s.family_of(&TextStyle::default()), DEFAULT_FAMILY);
        let own = TextStyle {
            family: Some("Inter".into()),
            ..code
        };
        assert_eq!(&*s.family_of(&own), "Inter");
    }

    #[test]
    fn measures_a_line() {
        let mut s = TextSystem::new();
        let l = s.layout(
            "Bonjour Veka",
            &TextStyle {
                size: 28.0,
                ..Default::default()
            },
            None,
        );
        assert_eq!(l.line_count, 1);
        assert!(
            l.size.width > 100.0 && l.size.width < 250.0,
            "largeur {}",
            l.size.width
        );
        assert!(
            l.size.height > 28.0 && l.size.height < 45.0,
            "hauteur {}",
            l.size.height
        );
        assert!(l.first_baseline > 0.0 && l.first_baseline < l.size.height);
        let n: usize = l.runs.iter().map(|r| r.glyphs.len()).sum();
        assert_eq!(n, 12);
    }

    #[test]
    fn is_deterministic() {
        let mut a = TextSystem::new();
        let mut b = TextSystem::new();
        let st = TextStyle::default();
        assert_eq!(
            a.layout("Clics : 42", &st, None).size,
            b.layout("Clics : 42", &st, None).size
        );
    }

    #[test]
    fn bold_is_wider() {
        let mut s = TextSystem::new();
        let regular = s.layout("Veka", &TextStyle::default(), None).size.width;
        let bold = s
            .layout(
                "Veka",
                &TextStyle {
                    weight: Weight::Black,
                    ..Default::default()
                },
                None,
            )
            .size
            .width;
        assert!(bold > regular);
    }

    #[test]
    fn wraps_to_max_width() {
        let mut s = TextSystem::new();
        let st = TextStyle::default();
        let one = s.layout("Bonjour tout le monde", &st, None);
        let wrapped = s.layout("Bonjour tout le monde", &st, Some(one.size.width * 0.6));
        assert!(wrapped.line_count >= 2);
        assert!(wrapped.size.width <= one.size.width * 0.6 + 0.5);
        assert!(wrapped.size.height > one.size.height);
    }

    #[test]
    fn accents_have_glyphs() {
        let mut s = TextSystem::new();
        let l = s.layout("éàçôü", &TextStyle::default(), None);
        assert!(
            l.runs.iter().flat_map(|r| &r.glyphs).all(|g| g.id != 0),
            "pas de glyphe manquant"
        );
    }

    #[test]
    fn draws_into_list() {
        let mut s = TextSystem::new();
        let l = s.layout("Hi", &TextStyle::default(), None);
        let mut list = DrawList::new();
        l.draw(&mut list, Point::new(10.0, 20.0));
        assert_eq!(list.fonts.len(), 1);
        assert_eq!(list.glyphs.len(), 2);
        assert!(list.glyphs[0].x >= 10.0 && list.glyphs[0].y > 20.0);
    }

    /// A style naming a family that nobody registered is drawn in Veka's font, not invisible.
    #[test]
    fn an_unknown_family_is_drawn_in_vekas_font() {
        let mut s = TextSystem::new();
        let style = TextStyle {
            family: Some("Nowhere".into()),
            ..Default::default()
        };
        let l = s.layout("Veka", &style, None);
        let glyphs: Vec<_> = l.runs.iter().flat_map(|r| &r.glyphs).collect();
        assert_eq!(glyphs.len(), 4);
        assert!(glyphs.iter().all(|g| g.id != 0));
    }

    thread_local! {
        static HOST_READS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    }

    /// Stands in for the system's fonts: one face of Veka's font, and a count of the reads.
    fn host_fonts() -> Collection {
        HOST_READS.set(HOST_READS.get() + 1);
        let mut fonts = Collection::new(CollectionOptions {
            shared: false,
            system_fonts: false,
        });
        fonts.register_fonts(Blob::new(Arc::new(default_fonts::ALL[4])), None);
        fonts
    }

    fn has_every_glyph(l: &TextLayout) -> bool {
        let mut glyphs = l.runs.iter().flat_map(|r| &r.glyphs).peekable();
        glyphs.peek().is_some() && glyphs.all(|g| g.id != 0)
    }

    /// The host's fonts are only read for a character the given fonts lack, and only once.
    #[test]
    fn the_hosts_fonts_are_read_only_for_a_missing_character() {
        let style = TextStyle::default();
        let mut covered = TextSystem::new();
        covered.set_system_fonts(host_fonts);
        covered.layout("Clics : 42 — « déjà »", &style, None);
        assert_eq!(HOST_READS.get(), 0);

        // Without a font of its own, this system lacks every character.
        let mut bare = TextSystem::empty();
        bare.set_system_fonts(host_fonts);
        bare.layout("abc", &style, None);
        assert_eq!(HOST_READS.get(), 0);
        assert!(has_every_glyph(&bare.layout("é", &style, None)));
        bare.layout("à", &style, None);
        assert_eq!(HOST_READS.get(), 1);
    }

    /// Typed into a text field, not only shown by a `Text`.
    #[test]
    fn a_text_field_reads_the_hosts_fonts_too() {
        let mut s = TextSystem::empty();
        s.set_system_fonts(host_fonts);
        let mut field = EditBuffer::new(TextStyle::default(), false);
        field.apply(&mut s, EditOp::Insert("é"));
        assert!(has_every_glyph(&field.view(&mut s).layout));
    }

    /// An app's own fonts survive the loading of the host's.
    #[test]
    fn a_registered_font_stays_after_the_hosts_fonts_load() {
        fn no_fonts() -> Collection {
            Collection::new(CollectionOptions {
                shared: false,
                system_fonts: false,
            })
        }
        let mut s = TextSystem::empty();
        s.set_system_fonts(no_fonts);
        let family = s.register_font(default_fonts::ALL[4]).remove(0);
        s.set_default_family(family);
        let before = s.layout("Veka", &TextStyle::default(), None);
        s.layout("中文", &TextStyle::default(), None);
        assert!(s.system_loaded);
        let after = s.layout("Veka", &TextStyle::default(), None);
        assert_eq!(before.runs[0].font.key, after.runs[0].font.key);
    }
}

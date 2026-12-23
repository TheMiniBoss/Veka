//! # Veka Text
//!
//! Polices et mise en page du texte (avec [Parley]). Le résultat, [`TextLayout`], donne la taille du
//! texte et ses glyphes placés ; il s'ajoute à une [`DrawList`] sans rien rastériser : chaque renderer
//! dessine les glyphes à sa façon.
//!
//! Aucune police du système n'est lue : les polices sont fournies en octets (par défaut, LT Flode Neue
//! est embarquée). Les polices du système passeront plus tard par la couche Platform.
//!
//! [Parley]: https://github.com/linebender/parley

use std::sync::Arc;

mod edit;
mod rich;
mod rich_edit;
pub use edit::{EditBuffer, EditOp, EditView};
pub use rich::{LinePattern, OBJECT, Paragraph, SpanStyle, TextAlignment, TextFit, TextLine, Truncation};
pub use rich_edit::{RichEditBuffer, RichView};

use parley::fontique::{Blob, Collection, CollectionOptions, SourceCache};
use parley::{FontContext, FontFamily, FontFamilyName, FontWeight, LayoutContext, StyleProperty};
use veka_foundation::{Color, Point, Rect, Size};
use veka_graphics::{DrawList, FontRef, Glyph};

/// Nom de la famille embarquée par défaut.
pub const DEFAULT_FAMILY: &str = "LT Flode Neue";

/// Graisse, de 1 à 1000 (400 = normal, 700 = gras).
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

/// Style d'un texte.
#[derive(Clone, Debug, PartialEq)]
pub struct TextStyle {
    /// Famille ; `None` = famille par défaut du [`TextSystem`].
    pub family: Option<Arc<str>>,
    /// Taille en points logiques.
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

/// Une suite de glyphes d'une police, placés par rapport au coin haut-gauche du texte.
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

/// Un texte mis en page.
#[derive(Clone, Debug, Default)]
pub struct TextLayout {
    /// Taille occupée (largeur de la ligne la plus longue × hauteur des lignes).
    pub size: Size,
    /// Ligne de base de la première ligne, depuis le haut.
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
    /// Ajoute les glyphes à la liste, le coin haut-gauche du texte en `origin`.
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

/// Polices chargées + contextes de mise en page. Un par thread d'interface.
pub struct TextSystem {
    fonts: FontContext,
    layout: LayoutContext<Color>,
    rich: LayoutContext<rich::Ink>,
    monospace_family: Option<Arc<str>>,
    default_family: Arc<str>,
    /// Families tried after the style's own, for the characters it lacks (a symbol font merged in).
    fallbacks: Vec<Arc<str>>,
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
    /// Avec les polices embarquées si la fonctionnalité `default-fonts` est active, sinon vide.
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
        }
    }

    /// Ajoute une police (OpenType / TrueType, collections comprises) ; renvoie les familles trouvées.
    pub fn register_font(&mut self, data: &'static [u8]) -> Vec<String> {
        self.register_font_data(Arc::new(data))
    }

    /// Comme [`register_font`](Self::register_font), pour des octets chargés à l'exécution.
    pub fn register_font_data(&mut self, data: Arc<dyn AsRef<[u8]> + Send + Sync>) -> Vec<String> {
        let families = self.fonts.collection.register_fonts(Blob::new(data), None);
        families
            .iter()
            .filter_map(|(id, _)| self.fonts.collection.family_name(*id).map(str::to_owned))
            .collect()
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

    /// The font family of a text: its own, then the fallbacks.
    pub(crate) fn families<'a>(&'a self, family: &'a str) -> FontFamily<'a> {
        if self.fallbacks.is_empty() {
            return FontFamily::named(family);
        }
        let mut list = vec![FontFamilyName::named(family)];
        list.extend(self.fallbacks.iter().map(|f| FontFamilyName::named(f)));
        FontFamily::List(list.into())
    }

    /// Met en page `text`. Avec `max_width`, le texte revient à la ligne pour tenir dans la largeur.
    pub fn layout(&mut self, text: &str, style: &TextStyle, max_width: Option<f32>) -> TextLayout {
        self.layout_rich(text, style, &[], &Paragraph::default(), max_width)
    }

    /// The family of monospaced text (`monospaced`, code); without one, the default family.
    pub fn set_monospace_family(&mut self, family: impl Into<Arc<str>>) {
        self.monospace_family = Some(family.into());
    }

    /// Comme [`layout`](Self::layout), avec des couleurs par plage d'octets (la coloration du code) ; les
    /// mots trop longs se coupent n'importe où, comme dans l'éditeur.
    pub fn layout_colored(
        &mut self,
        text: &str,
        style: &TextStyle,
        max_width: Option<f32>,
        colors: &[(std::ops::Range<usize>, Color)],
    ) -> TextLayout {
        let family = self.family_of(style);
        let families = self.families(&family).into_owned();
        let mut builder = self.layout.ranged_builder(&mut self.fonts, text, 1.0, false);
        builder.push_default(StyleProperty::FontFamily(families));
        builder.push_default(StyleProperty::FontSize(style.size));
        builder.push_default(StyleProperty::FontWeight(FontWeight::new(style.weight.0)));
        builder.push_default(StyleProperty::Brush(style.color));
        builder.push_default(StyleProperty::OverflowWrap(parley::OverflowWrap::Anywhere));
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

    /// Les contextes de Parley (pour l'éditeur).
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

/// Les glyphes d'une mise en page de Parley.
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

    /// Les graisses de LT Flode Neue, droites puis italiques (licence SIL Open Font License).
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
}

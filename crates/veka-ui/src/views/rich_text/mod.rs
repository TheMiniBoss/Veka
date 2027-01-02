//! Rich text, as in SwiftUI: `Text("a") + Text("b").bold()`, [`AttributedString`] (attributes per
//! range, Markdown), symbols inside a text, the text modifiers (`italic`, `underline`, `tracking`…) and
//! the paragraph modifiers (`line_limit`, `truncation_mode`, `multiline_text_alignment`, `line_spacing`,
//! `minimum_scale_factor`). Links call the `on_open_url` action of the environment.

use std::ops::{Add, Range, RangeInclusive};
use std::rc::Rc;
use std::sync::Arc;

use veka_colora::Paint;
use veka_foundation::Color;
pub use veka_text::{LinePattern, TextAlignment, TextLine, Truncation};
use veka_text::{OBJECT, Paragraph, SpanStyle, TextFit, Weight};

use crate::element::Element;
use crate::env::{Environment, Font};
use crate::primitive::Primitive;

mod edit;
mod markdown;
mod rtf;

use super::modifiers::EnvModifier;
use super::text::TextPrim;

/// Attributes of a range of text; `None` keeps those around.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextAttributes {
    pub font: Option<Font>,
    pub weight: Option<Weight>,
    pub italic: Option<bool>,
    pub monospaced: Option<bool>,
    pub color: Option<Paint>,
    pub tracking: Option<f32>,
    pub baseline_offset: Option<f32>,
    /// `Some(None)` removes an underline set around.
    pub underline: Option<Option<TextLine>>,
    pub strikethrough: Option<Option<TextLine>>,
    /// The range is a link to this URL.
    pub link: Option<Arc<str>>,
}

impl TextAttributes {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn font(mut self, font: Font) -> Self {
        self.font = Some(font);
        self
    }

    pub fn weight(mut self, weight: Weight) -> Self {
        self.weight = Some(weight);
        self
    }

    pub fn bold(self) -> Self {
        self.weight(Weight::Bold)
    }

    pub fn italic(mut self) -> Self {
        self.italic = Some(true);
        self
    }

    pub fn monospaced(mut self) -> Self {
        self.monospaced = Some(true);
        self
    }

    pub fn color(mut self, paint: impl Into<Paint>) -> Self {
        self.color = Some(paint.into());
        self
    }

    pub fn tracking(mut self, points: f32) -> Self {
        self.tracking = Some(points);
        self
    }

    pub fn baseline_offset(mut self, points: f32) -> Self {
        self.baseline_offset = Some(points);
        self
    }

    pub fn underline(mut self) -> Self {
        self.underline = Some(Some(TextLine::default()));
        self
    }

    pub fn underline_styled(mut self, pattern: LinePattern, color: Option<Color>) -> Self {
        self.underline = Some(Some(TextLine { color, pattern }));
        self
    }

    pub fn strikethrough(mut self) -> Self {
        self.strikethrough = Some(Some(TextLine::default()));
        self
    }

    pub fn strikethrough_styled(mut self, pattern: LinePattern, color: Option<Color>) -> Self {
        self.strikethrough = Some(Some(TextLine { color, pattern }));
        self
    }

    pub fn link(mut self, url: impl Into<Arc<str>>) -> Self {
        self.link = Some(url.into());
        self
    }

    /// The attributes for the text layout, with the environment's sizes and colors.
    pub(crate) fn span(&self, env: &Environment, link: Option<u32>) -> SpanStyle {
        SpanStyle {
            family: match self.font {
                Some(Font::Custom { family, .. }) => Some(family.into()),
                _ => None,
            },
            size: self.font.map(|f| f.scaled_size(env.dynamic_type_size)),
            weight: self
                .weight
                .or_else(|| self.font.map(|f| env.font_weight.unwrap_or(f.weight()))),
            italic: self.italic,
            monospaced: self.monospaced,
            // As in SwiftUI, a link takes the accent color unless it has its own.
            color: match (&self.color, &self.link) {
                (Some(p), _) => Some(env.color(p)),
                (Option::None, Some(_)) => Some(env.color(&env.accent)),
                _ => Option::None,
            },
            tracking: self.tracking,
            baseline_offset: self.baseline_offset,
            underline: self.underline,
            strikethrough: self.strikethrough,
            link,
            inline_box: None,
        }
    }
}

/// Text with attributes per range, like SwiftUI's `AttributedString`: `Text(AttributedString::markdown(…))`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AttributedString {
    pub text: String,
    /// Byte ranges of `text` and their attributes; a later range wins over an earlier one.
    pub runs: Vec<(Range<usize>, TextAttributes)>,
}

impl AttributedString {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            runs: Vec::new(),
        }
    }

    /// `text` with `attributes` on all of it.
    pub fn styled(text: impl Into<String>, attributes: TextAttributes) -> Self {
        let mut s = Self::default();
        s.push(text.into(), attributes);
        s
    }

    /// Adds `text` with its attributes at the end.
    pub fn push(&mut self, text: impl AsRef<str>, attributes: TextAttributes) -> &mut Self {
        let start = self.text.len();
        self.text.push_str(text.as_ref());
        if attributes != TextAttributes::default() && start < self.text.len() {
            self.runs.push((start..self.text.len(), attributes));
        }
        self
    }

    /// Sets attributes on a byte range (they win over those already there).
    pub fn set_attributes(&mut self, range: Range<usize>, attributes: TextAttributes) -> &mut Self {
        self.runs.push((range, attributes));
        self
    }

    /// Reads inline Markdown, as SwiftUI does in `Text("…")`: `**bold**`, `*italic*`, `~~struck~~`,
    /// `` `code` `` (monospaced), `[a link](https://…)` and `\` escapes.
    pub fn markdown(source: &str) -> Self {
        let mut out = Self::default();
        markdown_into(source, &TextAttributes::default(), &mut out);
        out
    }
}

impl From<&str> for AttributedString {
    fn from(s: &str) -> Self {
        Self::new(s)
    }
}

impl From<String> for AttributedString {
    fn from(s: String) -> Self {
        Self::new(s)
    }
}

fn markdown_into(src: &str, attrs: &TextAttributes, out: &mut AttributedString) {
    let mut plain = String::new();
    let flush = |plain: &mut String, out: &mut AttributedString| {
        if !plain.is_empty() {
            out.push(std::mem::take(plain), attrs.clone());
        }
    };
    let mut i = 0;
    while i < src.len() {
        let rest = &src[i..];
        let c = rest.chars().next().unwrap_or_default();
        // An escaped punctuation mark stays as it is.
        if c == '\\'
            && let Some(n) = rest[1..].chars().next()
            && n.is_ascii_punctuation()
        {
            plain.push(n);
            i += 1 + n.len_utf8();
            continue;
        }
        if c == '`'
            && let Some(end) = closing(&rest[1..], "`")
        {
            flush(&mut plain, out);
            out.push(&rest[1..1 + end], attrs.clone().monospaced());
            i += end + 2;
            continue;
        }
        let pair = [("**", 0), ("__", 0), ("~~", 1)]
            .into_iter()
            .find(|(d, _)| rest.starts_with(d));
        if let Some((d, kind)) = pair
            && let Some(end) = closing(&rest[2..], d)
        {
            flush(&mut plain, out);
            let inner = if kind == 0 {
                attrs.clone().bold()
            } else {
                attrs.clone().strikethrough()
            };
            markdown_into(&rest[2..2 + end], &inner, out);
            i += end + 4;
            continue;
        }
        if (c == '*' || c == '_')
            && !src[..i].ends_with(|p: char| c == '_' && p.is_alphanumeric())
            && let Some(end) = closing(&rest[1..], if c == '*' { "*" } else { "_" })
        {
            flush(&mut plain, out);
            markdown_into(&rest[1..1 + end], &attrs.clone().italic(), out);
            i += end + 2;
            continue;
        }
        if c == '['
            && let Some(close) = rest.find("](")
            && let Some(end) = rest[close + 2..].find(')')
        {
            flush(&mut plain, out);
            let url = &rest[close + 2..close + 2 + end];
            markdown_into(&rest[1..close], &attrs.clone().link(url), out);
            i += close + 3 + end;
            continue;
        }
        plain.push(c);
        i += c.len_utf8();
    }
    flush(&mut plain, out);
}

/// Where the delimiter `d` closes in `s` (not escaped, not empty, with the single `*` or `_` inside in
/// pairs, so that `**a *b***` closes after the italic).
fn closing(s: &str, d: &str) -> Option<usize> {
    let single = d.len() == 2 && d != "~~";
    let mark = d.chars().next()?;
    let mut singles = 0;
    let mut i = 0;
    while i < s.len() {
        let rest = &s[i..];
        let c = rest.chars().next()?;
        if c == '\\' {
            i += 1 + rest[1..].chars().next().map_or(0, char::len_utf8);
            continue;
        }
        if i > 0 && rest.starts_with(d) && (!single || singles % 2 == 0) {
            return Some(i);
        }
        if single && c == mark {
            singles += 1;
        }
        i += c.len_utf8();
    }
    None
}

/// What a `Text` shows: a string, an [`AttributedString`] or a view in the text (`Text(Image::system(…))`).
#[derive(Clone, Debug, Default)]
pub struct TextContent {
    pub(crate) text: String,
    pub(crate) runs: Vec<(Range<usize>, TextAttributes)>,
    /// The views in the text, one per U+FFFC character, in order.
    pub(crate) inline: Vec<Element>,
}

impl TextContent {
    pub(crate) fn into_element(self) -> Element {
        Element::new(
            TextPrim {
                content: self.text,
                spans: self.runs,
            },
            self.inline,
        )
    }

    fn append(&mut self, other: TextContent) {
        let at = self.text.len();
        self.text.push_str(&other.text);
        self.runs
            .extend(other.runs.into_iter().map(|(r, a)| (r.start + at..r.end + at, a)));
        self.inline.extend(other.inline);
    }

    /// `attrs` under the attributes already there.
    fn under(mut self, attrs: TextAttributes) -> Self {
        if !self.text.is_empty() {
            self.runs.insert(0, (0..self.text.len(), attrs));
        }
        self
    }
}

impl From<&str> for TextContent {
    fn from(s: &str) -> Self {
        String::from(s).into()
    }
}

impl From<&String> for TextContent {
    fn from(s: &String) -> Self {
        s.clone().into()
    }
}

/// Translated by the string catalogs, in the language of the view, when one has `text` (as SwiftUI
/// translates `Text("…")`); `Verbatim(text)` never is.
impl From<String> for TextContent {
    fn from(text: String) -> Self {
        let text = crate::localization::translation(&text).unwrap_or(text);
        Self {
            text,
            ..Default::default()
        }
    }
}

impl<S: Into<String>> From<crate::localization::Verbatim<S>> for TextContent {
    fn from(v: crate::localization::Verbatim<S>) -> Self {
        Self {
            text: v.0.into(),
            ..Default::default()
        }
    }
}

impl From<crate::localization::LocalizedStringKey> for TextContent {
    fn from(key: crate::localization::LocalizedStringKey) -> Self {
        Self {
            text: key.resolve(),
            ..Default::default()
        }
    }
}

impl From<std::borrow::Cow<'_, str>> for TextContent {
    fn from(s: std::borrow::Cow<'_, str>) -> Self {
        s.into_owned().into()
    }
}

impl From<Arc<str>> for TextContent {
    fn from(s: Arc<str>) -> Self {
        s.to_string().into()
    }
}

impl From<char> for TextContent {
    fn from(c: char) -> Self {
        c.to_string().into()
    }
}

impl From<AttributedString> for TextContent {
    fn from(s: AttributedString) -> Self {
        Self {
            text: s.text,
            runs: s.runs,
            inline: Vec::new(),
        }
    }
}

/// A view in the text (a symbol), as SwiftUI's `Text(Image(systemName:))`.
impl From<Element> for TextContent {
    fn from(e: Element) -> Self {
        Self {
            text: OBJECT.to_string(),
            runs: Vec::new(),
            inline: vec![e],
        }
    }
}

/// The text of an element made of `Text` and text modifiers, to join it to another one.
fn text_content(e: &Element) -> Option<TextContent> {
    if let Some(t) = e.primitive::<TextPrim>() {
        return Some(TextContent {
            text: t.content.clone(),
            runs: t.spans.clone(),
            inline: e.children().to_vec(),
        });
    }
    let [child] = e.children() else { return None };
    let attrs = if let Some(m) = e.primitive::<EnvModifier>() {
        match m {
            EnvModifier::Font(f) => TextAttributes::new().font(*f),
            EnvModifier::FontWeight(w) => TextAttributes::new().weight(*w),
            EnvModifier::Foreground(p) => TextAttributes::new().color(p.clone()),
            _ => return None,
        }
    } else {
        e.primitive::<TextModifier>()?.attributes()?
    };
    Some(text_content(child)?.under(attrs))
}

/// `Text("a") + Text("b").bold()`: one text whose pieces keep their attributes, as in SwiftUI. Views other
/// than texts are put side by side instead.
impl Add for Element {
    type Output = Element;

    fn add(self, rhs: Element) -> Element {
        match (text_content(&self), text_content(&rhs)) {
            (Some(mut a), Some(b)) => {
                a.append(b);
                a.into_element()
            }
            _ => super::stack(crate::layout::Axis::Horizontal, Some(0.0), vec![self, rhs]),
        }
    }
}

/// The function of `.on_open_url`: opens the URL of a link.
#[derive(Clone)]
pub struct OpenUrlHandler(pub Rc<dyn Fn(&str)>);

impl std::fmt::Debug for OpenUrlHandler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("OpenUrlHandler")
    }
}

impl PartialEq for OpenUrlHandler {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// The text settings of a subtree (set by the text modifiers).
#[derive(Clone, Debug, PartialEq)]
pub struct TextEnv {
    pub italic: bool,
    pub monospaced: bool,
    pub underline: Option<TextLine>,
    pub strikethrough: Option<TextLine>,
    pub tracking: f32,
    pub baseline_offset: f32,
    /// At most this many lines (`line_limit`).
    pub max_lines: Option<usize>,
    /// At least the height of this many lines (`line_limit(2..=4)`).
    pub min_lines: usize,
    pub truncation: Truncation,
    pub alignment: TextAlignment,
    pub line_spacing: f32,
    pub minimum_scale: f32,
    /// What a click on a link does (`on_open_url`).
    pub open_url: Option<OpenUrlHandler>,
    /// How a text whose characters change shows the change (`content_transition`).
    pub content_transition: TextTransition,
    /// A word longer than the line goes on to the next one (`MarkdownView`'s texts).
    pub break_long_words: bool,
}

impl Default for TextEnv {
    fn default() -> Self {
        Self {
            italic: false,
            monospaced: false,
            underline: None,
            strikethrough: None,
            tracking: 0.0,
            baseline_offset: 0.0,
            max_lines: None,
            min_lines: 0,
            truncation: Truncation::Tail,
            alignment: TextAlignment::Leading,
            line_spacing: 0.0,
            minimum_scale: 1.0,
            open_url: None,
            content_transition: TextTransition::Identity,
            break_long_words: false,
        }
    }
}

impl TextEnv {
    pub fn paragraph(&self) -> Paragraph {
        Paragraph {
            alignment: self.alignment,
            line_spacing: self.line_spacing,
            char_boxes: matches!(self.content_transition, TextTransition::NumericText(_)),
            break_long_words: self.break_long_words,
        }
    }

    pub fn fit(&self) -> TextFit {
        TextFit {
            max_lines: self.max_lines,
            min_lines: self.min_lines,
            truncation: self.truncation,
            minimum_scale: self.minimum_scale,
        }
    }
}

/// A text modifier of the environment.
#[derive(Clone, Debug, PartialEq)]
pub enum TextModifier {
    Italic(bool),
    Monospaced(bool),
    Underline(Option<TextLine>),
    Strikethrough(Option<TextLine>),
    Tracking(f32),
    BaselineOffset(f32),
    LineLimit { max: Option<usize>, min: usize },
    Truncation(Truncation),
    Alignment(TextAlignment),
    LineSpacing(f32),
    MinimumScale(f32),
    OpenUrl(OpenUrlHandler),
    ContentTransition(TextTransition),
    BreakLongWords,
}

impl TextModifier {
    /// The attributes of a modifier that changes characters (not the paragraph).
    fn attributes(&self) -> Option<TextAttributes> {
        let mut a = TextAttributes::new();
        match self {
            TextModifier::Italic(v) => a.italic = Some(*v),
            TextModifier::Monospaced(v) => a.monospaced = Some(*v),
            TextModifier::Underline(l) => a.underline = Some(*l),
            TextModifier::Strikethrough(l) => a.strikethrough = Some(*l),
            TextModifier::Tracking(t) => a.tracking = Some(*t),
            TextModifier::BaselineOffset(b) => a.baseline_offset = Some(*b),
            _ => return None,
        }
        Some(a)
    }
}

impl Primitive for TextModifier {
    fn local_layout(&self) -> bool {
        true
    }

    fn same_layout(&self, new: &dyn Primitive) -> bool {
        crate::primitive::same(self, new)
    }

    fn name(&self) -> &'static str {
        match self {
            TextModifier::Italic(_) => "italic",
            TextModifier::Monospaced(_) => "monospaced",
            TextModifier::Underline(_) => "underline",
            TextModifier::Strikethrough(_) => "strikethrough",
            TextModifier::Tracking(_) => "tracking",
            TextModifier::BaselineOffset(_) => "baselineOffset",
            TextModifier::LineLimit { .. } => "lineLimit",
            TextModifier::Truncation(_) => "truncationMode",
            TextModifier::Alignment(_) => "multilineTextAlignment",
            TextModifier::LineSpacing(_) => "lineSpacing",
            TextModifier::MinimumScale(_) => "minimumScaleFactor",
            TextModifier::OpenUrl(_) => "onOpenUrl",
            TextModifier::ContentTransition(_) => "contentTransition",
            TextModifier::BreakLongWords => "breakLongWords",
        }
    }

    fn update_env(&self, env: &mut crate::env::EnvironmentEdit<'_>) -> bool {
        let t = &mut env.text;
        match self {
            TextModifier::Italic(v) => t.italic = *v,
            TextModifier::Monospaced(v) => t.monospaced = *v,
            TextModifier::Underline(l) => t.underline = *l,
            TextModifier::Strikethrough(l) => t.strikethrough = *l,
            TextModifier::Tracking(v) => t.tracking = *v,
            TextModifier::BaselineOffset(v) => t.baseline_offset = *v,
            TextModifier::LineLimit { max, min } => {
                t.max_lines = *max;
                t.min_lines = *min;
            }
            TextModifier::Truncation(v) => t.truncation = *v,
            TextModifier::Alignment(v) => t.alignment = *v,
            TextModifier::LineSpacing(v) => t.line_spacing = *v,
            TextModifier::MinimumScale(v) => t.minimum_scale = v.clamp(0.01, 1.0),
            TextModifier::OpenUrl(h) => t.open_url = Some(h.clone()),
            TextModifier::ContentTransition(c) => t.content_transition = *c,
            TextModifier::BreakLongWords => t.break_long_words = true,
        }
        true
    }
}

/// Which way the changed characters of a `numericText` transition roll.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NumericDirection {
    /// New characters come up from below (`.numericText()`).
    Up,
    /// New characters come down from above (`.numericText(countsDown: true)`).
    Down,
    /// Up when this value grows, down when it shrinks (`.numericText(value:)`).
    Value(f64),
}

/// How a `Text` whose characters change shows the change, as SwiftUI's `ContentTransition`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum TextTransition {
    /// At once.
    #[default]
    Identity,
    /// The old text fades out while the new one fades in (`.opacity`, `.interpolate`).
    Opacity,
    /// The characters that change roll, the others slide to their new place (`.numericText()`).
    NumericText(NumericDirection),
}

/// What `.content_transition(…)` takes: a transition of text, or of symbols.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ContentTransition {
    Text(TextTransition),
    Symbol(super::ReplaceEffect),
}

impl ContentTransition {
    /// At once, for texts and symbols.
    pub const IDENTITY: ContentTransition = ContentTransition::Text(TextTransition::Identity);
    /// A cross-fade of the text.
    pub const OPACITY: ContentTransition = ContentTransition::Text(TextTransition::Opacity);

    /// Digits that roll up, as `.numericText()`.
    pub fn numeric_text() -> Self {
        ContentTransition::Text(TextTransition::NumericText(NumericDirection::Up))
    }

    /// Digits that roll down when `counts_down`, as `.numericText(countsDown:)`.
    pub fn numeric_text_counts_down(counts_down: bool) -> Self {
        let d = if counts_down {
            NumericDirection::Down
        } else {
            NumericDirection::Up
        };
        ContentTransition::Text(TextTransition::NumericText(d))
    }

    /// Digits that roll up when `value` grows and down when it shrinks, as `.numericText(value:)`.
    pub fn numeric_text_value(value: f64) -> Self {
        ContentTransition::Text(TextTransition::NumericText(NumericDirection::Value(value)))
    }

    /// The transition of a symbol whose name changes, as `.symbolEffect(.replace)`.
    pub fn symbol(effect: super::ReplaceEffect) -> Self {
        ContentTransition::Symbol(effect)
    }

    /// From its name in the `.vk` and the C: `"numericText"`, `"numericText.countsDown"`,
    /// `"numericText.value:12.5"`, `"opacity"`, `"interpolate"`, `"identity"`, or a symbol replacement
    /// (`"replace.magic"`).
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "identity" => Self::IDENTITY,
            "opacity" | "interpolate" => Self::OPACITY,
            "numericText" | "numericText.countsUp" => Self::numeric_text(),
            "numericText.countsDown" => Self::numeric_text_counts_down(true),
            _ => match name.strip_prefix("numericText.value:") {
                Some(v) => Self::numeric_text_value(v.trim().parse().ok()?),
                None => Self::Symbol(super::ReplaceEffect::from_name(name)?),
            },
        })
    }
}

/// A line limit: `3` (at most 3 lines), `2..=4` (between 2 and 4) or `None` (no limit).
pub trait LineLimit {
    /// (max, min).
    fn bounds(self) -> (Option<usize>, usize);
}

impl LineLimit for usize {
    fn bounds(self) -> (Option<usize>, usize) {
        (Some(self), 0)
    }
}

impl LineLimit for i32 {
    fn bounds(self) -> (Option<usize>, usize) {
        (Some(self.max(0) as usize), 0)
    }
}

impl LineLimit for Option<usize> {
    fn bounds(self) -> (Option<usize>, usize) {
        (self, 0)
    }
}

impl LineLimit for RangeInclusive<usize> {
    fn bounds(self) -> (Option<usize>, usize) {
        (Some(*self.end()), *self.start())
    }
}

impl LineLimit for RangeInclusive<i32> {
    fn bounds(self) -> (Option<usize>, usize) {
        (
            Some((*self.end()).max(0) as usize),
            (*self.start()).max(0) as usize,
        )
    }
}

impl Element {
    /// How the content of the subtree shows a change, as `.contentTransition(_:)` of SwiftUI: digits that
    /// roll (`ContentTransition::numeric_text()`), a cross-fade, or how a symbol is replaced. A text plays
    /// its transition each time its characters change (with "reduce motion", a cross-fade).
    pub fn content_transition(self, transition: ContentTransition) -> Element {
        match transition {
            ContentTransition::Text(t) => {
                let e = self.wrap(TextModifier::ContentTransition(t));
                // `.identity` also stops the replacement of symbols.
                if t == TextTransition::Identity {
                    e.wrap(super::SymbolEnv::ContentTransition(None))
                } else {
                    e
                }
            }
            ContentTransition::Symbol(effect) => self.content_transition_symbol(effect),
        }
    }

    /// Bold text (`.font_weight(Weight::Bold)`).
    pub fn bold(self) -> Element {
        self.font_weight(Weight::Bold)
    }

    /// Italic text: the family's italic, or slanted glyphs when it has none.
    pub fn italic(self) -> Element {
        self.wrap(TextModifier::Italic(true))
    }

    /// Text in the monospaced family (`TextSystem::set_monospace_family`).
    pub fn monospaced(self) -> Element {
        self.wrap(TextModifier::Monospaced(true))
    }

    /// Underlined text, in the color of the text.
    pub fn underline(self) -> Element {
        self.wrap(TextModifier::Underline(Some(TextLine::default())))
    }

    /// Underlined text with a pattern and a color (`None`: the text's), like SwiftUI's
    /// `.underline(pattern:color:)`.
    pub fn underline_styled(self, pattern: LinePattern, color: Option<Color>) -> Element {
        self.wrap(TextModifier::Underline(Some(TextLine { color, pattern })))
    }

    /// Struck-through text, in the color of the text.
    pub fn strikethrough(self) -> Element {
        self.wrap(TextModifier::Strikethrough(Some(TextLine::default())))
    }

    pub fn strikethrough_styled(self, pattern: LinePattern, color: Option<Color>) -> Element {
        self.wrap(TextModifier::Strikethrough(Some(TextLine { color, pattern })))
    }

    /// Extra space after each character, in points.
    pub fn tracking(self, points: f32) -> Element {
        self.wrap(TextModifier::Tracking(points))
    }

    /// Like [`tracking`](Self::tracking) (Veka spaces characters the same way).
    pub fn kerning(self, points: f32) -> Element {
        self.tracking(points)
    }

    /// Raises the text (lowers it when negative), in points.
    pub fn baseline_offset(self, points: f32) -> Element {
        self.wrap(TextModifier::BaselineOffset(points))
    }

    /// At most `n` lines (`3`), or a range of lines (`2..=4`): a longer text is shortened with "…".
    pub fn line_limit(self, limit: impl LineLimit) -> Element {
        let (max, min) = limit.bounds();
        self.wrap(TextModifier::LineLimit { max, min })
    }

    /// Where a text too long for its lines loses its characters.
    pub fn truncation_mode(self, mode: Truncation) -> Element {
        self.wrap(TextModifier::Truncation(mode))
    }

    /// How the lines of a text are aligned with each other.
    pub fn multiline_text_alignment(self, alignment: TextAlignment) -> Element {
        self.wrap(TextModifier::Alignment(alignment))
    }

    /// Extra space between the lines of a text, in points.
    pub fn line_spacing(self, points: f32) -> Element {
        self.wrap(TextModifier::LineSpacing(points))
    }

    /// The text may shrink down to this scale (0 to 1) to fit before it is shortened.
    pub fn minimum_scale_factor(self, scale: f32) -> Element {
        self.wrap(TextModifier::MinimumScale(scale))
    }

    /// What a click on a link of the subtree's texts does, like SwiftUI's `OpenURLAction`.
    pub fn on_open_url(self, f: impl Fn(&str) + 'static) -> Element {
        self.wrap(TextModifier::OpenUrl(OpenUrlHandler(Rc::new(f))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn runs(s: &AttributedString) -> Vec<(&str, TextAttributes)> {
        s.runs
            .iter()
            .map(|(r, a)| (&s.text[r.clone()], a.clone()))
            .collect()
    }

    #[test]
    fn markdown_reads_inline_styles() {
        let s = AttributedString::markdown(
            "Un **gras**, un *penché*, ~~barré~~, `code` et [lien](https://veka.dev).",
        );
        assert_eq!(s.text, "Un gras, un penché, barré, code et lien.");
        let r = runs(&s);
        assert_eq!(r[0], ("gras", TextAttributes::new().bold()));
        assert_eq!(r[1], ("penché", TextAttributes::new().italic()));
        assert_eq!(r[2], ("barré", TextAttributes::new().strikethrough()));
        assert_eq!(r[3], ("code", TextAttributes::new().monospaced()));
        assert_eq!(r[4], ("lien", TextAttributes::new().link("https://veka.dev")));
    }

    #[test]
    fn markdown_nests_and_escapes() {
        let s = AttributedString::markdown("**gras *et penché*** \\*pas\\* snake_case_name");
        assert_eq!(s.text, "gras et penché *pas* snake_case_name");
        assert!(runs(&s).contains(&("et penché", TextAttributes::new().bold().italic())));
        let lone = AttributedString::markdown("2 * 3 = 6");
        assert_eq!(lone.text, "2 * 3 = 6");
        assert!(lone.runs.is_empty());
    }

    fn sample() -> AttributedString {
        AttributedString::markdown(
            "Un **gras *et penché*** puis ~~barré~~, `code` et [un lien](https://veka.dev).",
        )
    }

    #[test]
    fn replacing_text_keeps_the_styles_around() {
        let mut s = AttributedString::markdown("un **gros** chat");
        assert_eq!(s.text, "un gros chat");
        s.replace_range(3..7, "petit", &s.typing_attributes(7));
        assert_eq!(s.to_markdown(), "un **petit** chat");
        s.replace_range(0..0, "Voici ", &s.typing_attributes(0));
        assert_eq!(s.to_markdown(), "Voici un **petit** chat");
        s.replace_range(0..s.text.len(), "", &TextAttributes::default());
        assert!(s.text.is_empty() && s.runs.is_empty());
    }

    #[test]
    fn styles_are_added_and_removed_on_a_range() {
        let mut s = AttributedString::new("un gros chat");
        s.update_attributes(3..7, |a| a.italic = Some(true));
        assert!(s.all(3..7, TextAttributes::is_italic));
        assert!(!s.all(0..7, TextAttributes::is_italic));
        s.update_attributes(0..12, |a| a.italic = None);
        assert!(s.runs.is_empty());
    }

    #[test]
    fn markdown_reads_back_what_it_writes() {
        let s = sample();
        let back = AttributedString::markdown(&s.to_markdown());
        assert_eq!(back.text, s.text, "{}", s.to_markdown());
        assert_eq!(back.flattened(), s.flattened(), "{}", s.to_markdown());
        let special = AttributedString::new("2 * 3 = [6] and a_b_c ~~ `x` \\");
        assert_eq!(
            AttributedString::markdown(&special.to_markdown()).text,
            special.text
        );
    }

    #[test]
    fn rtf_reads_back_what_it_writes() {
        let mut s = sample();
        s.push(" é 😀 {x}\n", TextAttributes::new().underline());
        s.push(
            "rouge",
            TextAttributes::new()
                .color(Color::rgb(1.0, 0.0, 0.0))
                .font(Font::System {
                    size: 20.0,
                    weight: Weight::Regular,
                }),
        );
        let back = AttributedString::from_rtf(&s.to_rtf()).expect("rtf");
        assert_eq!(back.text, s.text, "{}", s.to_rtf());
        assert_eq!(back.flattened(), s.flattened(), "{}", s.to_rtf());
        assert_eq!(AttributedString::from_rtf("plain"), None);
    }

    /// What TextEdit and WordPad put around the text.
    #[test]
    fn rtf_of_other_apps_is_read() {
        let rtf = "{\\rtf1\\ansi\\ansicpg1252\\cocoartf2761\n{\\fonttbl\\f0\\fswiss\\fcharset0 Helvetica;}\n{\\colortbl;\\red255\\green255\\blue255;}\n{\\*\\expandedcolortbl;;}\n\\pard\\tx720\\f0\\fs24 \\cf0 Caf\\'e9 \\b gras\\b0 \\\nfin}";
        let s = AttributedString::from_rtf(rtf).expect("rtf");
        assert_eq!(s.text, "Café gras\nfin");
        assert_eq!(s.to_markdown(), "Café **gras**\nfin");
    }
}

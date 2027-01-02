//! Rich text: attributes per range (`AttributedString`), paragraph settings and fitting into a number
//! of lines (`lineLimit`, `truncationMode`, `minimumScaleFactor`).

use std::ops::Range;
use std::sync::Arc;

use parley::{
    Alignment, AlignmentOptions, FontStyle, FontWeight, InlineBox, InlineBoxKind, PositionedLayoutItem,
    StyleProperty, VerticalAlign,
};
use veka_foundation::{Color, Rect, Size};
use veka_graphics::{FontRef, Glyph};

use crate::{TextLayout, TextRun, TextStyle, TextSystem, Weight};
#[cfg(test)]
use veka_graphics::DrawList;

/// The look of an underline or a strikethrough.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LinePattern {
    #[default]
    Solid,
    Dot,
    Dash,
    DashDot,
    DashDotDot,
}

impl LinePattern {
    pub const ALL: [LinePattern; 5] = [
        LinePattern::Solid,
        LinePattern::Dot,
        LinePattern::Dash,
        LinePattern::DashDot,
        LinePattern::DashDotDot,
    ];

    /// The name in `.vk` and C (`solid`, `dot`, `dash`, `dashDot`, `dashDotDot`).
    pub fn name(self) -> &'static str {
        match self {
            LinePattern::Solid => "solid",
            LinePattern::Dot => "dot",
            LinePattern::Dash => "dash",
            LinePattern::DashDot => "dashDot",
            LinePattern::DashDotDot => "dashDotDot",
        }
    }

    pub fn named(name: &str) -> Option<LinePattern> {
        Self::ALL.into_iter().find(|p| p.name() == name)
    }

    /// The pieces drawn then skipped, in line thicknesses (`None`: one solid line).
    fn dashes(self) -> Option<&'static [f32]> {
        match self {
            LinePattern::Solid => None,
            LinePattern::Dot => Some(&[1.0, 2.0]),
            LinePattern::Dash => Some(&[4.0, 2.0]),
            LinePattern::DashDot => Some(&[4.0, 2.0, 1.0, 2.0]),
            LinePattern::DashDotDot => Some(&[4.0, 2.0, 1.0, 2.0, 1.0, 2.0]),
        }
    }
}

/// An underline or a strikethrough: its color (`None`: the text's) and its pattern.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TextLine {
    pub color: Option<Color>,
    pub pattern: LinePattern,
}

/// Attributes of a range of a text; `None` keeps the text's own.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpanStyle {
    pub family: Option<Arc<str>>,
    pub size: Option<f32>,
    pub weight: Option<Weight>,
    pub italic: Option<bool>,
    pub monospaced: Option<bool>,
    pub color: Option<Color>,
    pub tracking: Option<f32>,
    pub baseline_offset: Option<f32>,
    /// `Some(None)` removes the text's underline from the range.
    pub underline: Option<Option<TextLine>>,
    pub strikethrough: Option<Option<TextLine>>,
    /// The range is a link, by its number (see [`TextLayout::link_at`]).
    pub link: Option<u32>,
    /// A view placed in the text (a symbol): the range covers the U+FFFC character that holds its
    /// place ([`OBJECT`]), the size is its box.
    pub inline_box: Option<Size>,
}

/// Where the lines of a text of several lines go (`multilineTextAlignment`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TextAlignment {
    #[default]
    Leading,
    Center,
    Trailing,
}

impl TextAlignment {
    pub const ALL: [TextAlignment; 3] = [
        TextAlignment::Leading,
        TextAlignment::Center,
        TextAlignment::Trailing,
    ];

    pub fn name(self) -> &'static str {
        match self {
            TextAlignment::Leading => "leading",
            TextAlignment::Center => "center",
            TextAlignment::Trailing => "trailing",
        }
    }

    pub fn named(name: &str) -> Option<TextAlignment> {
        Self::ALL.into_iter().find(|a| a.name() == name)
    }
}

/// Settings of a whole text.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Paragraph {
    pub alignment: TextAlignment,
    /// Extra space between lines, in points (`lineSpacing`).
    pub line_spacing: f32,
    /// Fill [`TextLayout::char_boxes`] (the place of each character, for `numericText`).
    pub char_boxes: bool,
    /// A word longer than the line goes on to the next one instead of running past it
    /// (CSS `overflow-wrap: break-word`).
    pub break_long_words: bool,
}

/// Where a text that does not fit loses its characters for "…".
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Truncation {
    Head,
    Middle,
    #[default]
    Tail,
}

impl Truncation {
    pub const ALL: [Truncation; 3] = [Truncation::Head, Truncation::Middle, Truncation::Tail];

    pub fn name(self) -> &'static str {
        match self {
            Truncation::Head => "head",
            Truncation::Middle => "middle",
            Truncation::Tail => "tail",
        }
    }

    pub fn named(name: &str) -> Option<Truncation> {
        Self::ALL.into_iter().find(|t| t.name() == name)
    }
}

/// How a text fits in its lines (`lineLimit`, `truncationMode`, `minimumScaleFactor`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextFit {
    /// At most this many lines (`None`: as many as needed).
    pub max_lines: Option<usize>,
    /// The text takes at least the height of this many lines.
    pub min_lines: usize,
    pub truncation: Truncation,
    /// The text may shrink down to this scale before it is truncated (1: never).
    pub minimum_scale: f32,
}

impl Default for TextFit {
    fn default() -> Self {
        Self {
            max_lines: None,
            min_lines: 0,
            truncation: Truncation::Tail,
            minimum_scale: 1.0,
        }
    }
}

/// The brush of rich text: what Parley carries for each range.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Ink {
    pub color: Color,
    pub baseline_offset: f32,
    pub link: Option<u32>,
    /// For the brush of an underline or a strikethrough.
    pub pattern: LinePattern,
}

pub(crate) trait AsInk: parley::Brush {
    fn ink(&self) -> Ink;
}

impl AsInk for Color {
    fn ink(&self) -> Ink {
        Ink {
            color: *self,
            ..Default::default()
        }
    }
}

impl AsInk for Ink {
    fn ink(&self) -> Ink {
        *self
    }
}

/// The height of the capitals of a font, relative to its size, when nothing better is known.
const CAP_HEIGHT: f32 = 0.7;

/// How far down to move what is on `line` so that its capitals and digits are centered in the line's box:
/// a text then sits in the middle of a button, and level with the symbol beside it. A font may keep all of
/// its line gap under the text (LT Flode Neue does), which draws it 2 points too high at 17 points. The
/// descenders never leave the box.
fn centering<B: parley::Brush>(line: &parley::Line<'_, B>) -> f32 {
    let m = line.metrics();
    let (mut size, mut descent) = (0.0f32, 0.0f32);
    for item in line.items() {
        if let PositionedLayoutItem::GlyphRun(r) = item {
            size = size.max(r.run().font_size());
            descent = descent.max(r.run().font_metrics().descent);
        }
    }
    let middle = (m.block_min_coord + m.block_max_coord) * 0.5;
    let room = m.block_max_coord - (m.baseline + descent);
    (middle - (m.baseline - CAP_HEIGHT * 0.5 * size))
        .min(room)
        .max(0.0)
}

/// The glyphs, lines and boxes of a Parley layout; `line_spacing` is added between lines.
pub(crate) fn convert<B: AsInk>(layout: &parley::Layout<B>, line_spacing: f32) -> TextLayout {
    let lines = layout.len();
    let extra = line_spacing * lines.saturating_sub(1) as f32;
    let mut out = TextLayout {
        size: Size::new(layout.width(), layout.height() + extra),
        line_count: lines,
        ..Default::default()
    };
    for (i, line) in layout.lines().enumerate() {
        let top = line_spacing * i as f32;
        let dy = top + centering(&line);
        out.last_baseline = line.metrics().baseline + dy;
        if i == 0 {
            out.first_baseline = out.last_baseline;
        }
        for item in line.items() {
            match item {
                PositionedLayoutItem::GlyphRun(run) => {
                    let ink = run.style().brush.ink();
                    let font = run.run().font();
                    let (data, key) = font.data.clone().into_raw_parts();
                    let baseline = run.baseline() + dy - ink.baseline_offset;
                    let shift = dy - ink.baseline_offset;
                    out.runs.push(TextRun {
                        font: FontRef {
                            key,
                            data,
                            index: font.index,
                            coords: coords(run.run()),
                        },
                        size: run.run().font_size(),
                        color: ink.color,
                        glyphs: run
                            .positioned_glyphs()
                            .map(|g| Glyph {
                                id: g.id,
                                x: g.x,
                                y: g.y + shift,
                            })
                            .collect(),
                        skew: run.run().synthesis().skew().unwrap_or(0.0),
                        baseline,
                    });
                    let metrics = run.run().font_metrics();
                    let (x, w) = (run.offset(), run.advance());
                    let style = run.style();
                    for (deco, offset, size) in [
                        (&style.underline, metrics.underline_offset, metrics.underline_size),
                        (
                            &style.strikethrough,
                            metrics.strikethrough_offset,
                            metrics.strikethrough_size,
                        ),
                    ] {
                        let Some(deco) = deco else { continue };
                        let d = deco.brush.ink();
                        let thickness = deco.size.unwrap_or(size).max(1.0);
                        let y = baseline - deco.offset.unwrap_or(offset);
                        push_line(&mut out.decorations, x, w, y, thickness, d.color, d.pattern);
                    }
                    if let Some(link) = ink.link {
                        let m = line.metrics();
                        out.links.push((
                            Rect::new(
                                x,
                                m.block_min_coord + top,
                                w,
                                m.block_max_coord - m.block_min_coord,
                            ),
                            link,
                        ));
                    }
                }
                PositionedLayoutItem::InlineBox(b) => {
                    out.inline_boxes.push(Rect::new(b.x, b.y + dy, b.width, b.height));
                }
            }
        }
    }
    out
}

/// The colors of a part of a text, by byte (code highlighting).
pub(crate) struct Palette<'a> {
    colors: &'a [(Range<usize>, Color)],
    start: usize,
    /// An index in `colors` for each byte from `start` (`u32::MAX`: none).
    by_byte: Vec<u32>,
}

impl<'a> Palette<'a> {
    /// The last range wins where they overlap.
    pub fn new(colors: &'a [(Range<usize>, Color)], part: Range<usize>) -> Self {
        let mut by_byte = vec![u32::MAX; if colors.is_empty() { 0 } else { part.len() }];
        for (i, (r, _)) in colors.iter().enumerate() {
            let (a, b) = (r.start.max(part.start), r.end.min(part.end));
            if a < b {
                by_byte[a - part.start..b - part.start].fill(i as u32);
            }
        }
        Self {
            colors,
            start: part.start,
            by_byte,
        }
    }

    fn at(&self, byte: usize, own: Color) -> Color {
        match self.by_byte.get(byte - self.start) {
            Some(&i) if i != u32::MAX => self.colors[i as usize].1,
            _ => own,
        }
    }
}

/// The baselines of the first and last lines.
pub(crate) fn baselines(layout: &parley::Layout<Color>) -> (f32, f32) {
    let of = |i: usize| {
        layout
            .get(i)
            .map_or(0.0, |l| l.metrics().baseline + centering(&l))
    };
    (of(0), of(layout.len().saturating_sub(1)))
}

/// Adds the glyphs of a plain layout (a paragraph of the text editor, one style), `top` from the top of the text,
/// painted with `palette`: code coloring without shaping the text a second time. `start`: its first byte in the
/// text. Only the lines that cross `rows` get glyphs, when given.
pub(crate) fn paint(
    layout: &parley::Layout<Color>,
    palette: &Palette<'_>,
    start: usize,
    top: f32,
    rows: Option<(f32, f32)>,
    out: &mut Vec<TextRun>,
) {
    for line in layout.lines() {
        let m = line.metrics();
        if rows.is_some_and(|(a, b)| m.block_max_coord + top < a || m.block_min_coord + top > b) {
            continue;
        }
        let dy = top + centering(&line);
        for item in line.items() {
            let PositionedLayoutItem::GlyphRun(run) = item else {
                continue;
            };
            let own = run.style().brush;
            let font = run.run().font();
            let (data, key) = font.data.clone().into_raw_parts();
            let font = FontRef {
                key,
                data,
                index: font.index,
                coords: coords(run.run()),
            };
            let size = run.run().font_size();
            let skew = run.run().synthesis().skew().unwrap_or(0.0);
            let baseline = run.baseline() + dy;
            let mut x = run.offset();
            let mut current: Option<TextRun> = None;
            for cluster in run.run().visual_clusters() {
                let color = palette.at(start + cluster.text_range().start, own);
                for g in cluster.glyphs() {
                    let glyph = Glyph {
                        id: g.id,
                        x: x + g.x,
                        y: baseline + g.y,
                    };
                    x += g.advance;
                    match &mut current {
                        Some(r) if r.color == color => r.glyphs.push(glyph),
                        _ => {
                            out.extend(current.take());
                            current = Some(TextRun {
                                font: font.clone(),
                                size,
                                color,
                                glyphs: vec![glyph],
                                skew,
                                baseline,
                            });
                        }
                    }
                }
            }
            out.extend(current);
        }
    }
}

/// Where a run stands on the axes of a variable font (empty for the others).
fn coords<B: parley::Brush>(run: &parley::Run<'_, B>) -> Arc<[i16]> {
    run.normalized_coords().iter().map(|c| c.to_bits()).collect()
}

/// One decoration line, cut in dashes for a pattern.
fn push_line(
    out: &mut Vec<(Rect, Color)>,
    x: f32,
    w: f32,
    y: f32,
    t: f32,
    color: Color,
    pattern: LinePattern,
) {
    let Some(dashes) = pattern.dashes() else {
        out.push((Rect::new(x, y, w, t), color));
        return;
    };
    let (mut at, end, mut k) = (x, x + w, 0);
    while at < end {
        let len = dashes[k % dashes.len()] * t;
        if k % 2 == 0 {
            out.push((Rect::new(at, y, len.min(end - at), t), color));
        }
        at += len;
        k += 1;
    }
}

const ELLIPSIS: &str = "…";

/// The character that holds the place of an inline view in the text.
pub const OBJECT: char = '\u{FFFC}';

impl TextSystem {
    /// Lays out `text` with attributes per byte range and paragraph settings.
    pub fn layout_rich(
        &mut self,
        text: &str,
        style: &TextStyle,
        spans: &[(Range<usize>, SpanStyle)],
        paragraph: &Paragraph,
        max_width: Option<f32>,
    ) -> TextLayout {
        self.layout_scaled(text, style, spans, paragraph, max_width, 1.0)
    }

    /// Like [`layout_rich`](Self::layout_rich), fitted into lines: shrinks the text down to
    /// `fit.minimum_scale`, then shortens it with "…" where `fit.truncation` says.
    pub fn layout_fit(
        &mut self,
        text: &str,
        style: &TextStyle,
        spans: &[(Range<usize>, SpanStyle)],
        paragraph: &Paragraph,
        max_width: Option<f32>,
        fit: &TextFit,
    ) -> TextLayout {
        let mut out = self.fit_lines(text, style, spans, paragraph, max_width, fit);
        if out.line_count < fit.min_lines && out.line_count > 0 {
            let per_line = out.size.height / out.line_count as f32 + paragraph.line_spacing;
            out.size.height += per_line * (fit.min_lines - out.line_count) as f32;
        }
        out
    }

    fn fit_lines(
        &mut self,
        text: &str,
        style: &TextStyle,
        spans: &[(Range<usize>, SpanStyle)],
        paragraph: &Paragraph,
        max_width: Option<f32>,
        fit: &TextFit,
    ) -> TextLayout {
        let full = self.layout_scaled(text, style, spans, paragraph, max_width, 1.0);
        let Some(max) = fit.max_lines.filter(|&m| m > 0) else {
            return full;
        };
        // In its lines, and no line wider than the width (a word too long for it).
        let fits = |l: &TextLayout| l.line_count <= max && max_width.is_none_or(|w| l.size.width <= w + 0.5);
        if fits(&full) {
            return full;
        }
        let mut scale = 1.0;
        let min_scale = fit.minimum_scale.clamp(0.01, 1.0);
        if min_scale < 1.0 {
            let smallest = self.layout_scaled(text, style, spans, paragraph, max_width, min_scale);
            if fits(&smallest) {
                let (mut lo, mut hi) = (min_scale, 1.0);
                for _ in 0..8 {
                    let mid = (lo + hi) / 2.0;
                    if fits(&self.layout_scaled(text, style, spans, paragraph, max_width, mid)) {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                return self.layout_scaled(text, style, spans, paragraph, max_width, lo);
            }
            scale = min_scale;
        }
        // Characters kept: the largest count `n` whose shortened text fits.
        let chars: Vec<usize> = text
            .char_indices()
            .map(|(i, _)| i)
            .chain(std::iter::once(text.len()))
            .collect();
        let total = chars.len() - 1;
        let shortened = |n: usize, sys: &mut Self| {
            let (keep_a, keep_b) = match fit.truncation {
                Truncation::Tail => (0..chars[n], text.len()..text.len()),
                Truncation::Head => (0..0, chars[total - n]..text.len()),
                Truncation::Middle => {
                    let a = n.div_ceil(2);
                    (0..chars[a], chars[total - (n - a)]..text.len())
                }
            };
            let (t, s) = splice(text, spans, keep_a, keep_b);
            sys.layout_scaled(&t, style, &s, paragraph, max_width, scale)
        };
        let (mut lo, mut hi) = (0usize, total);
        while lo < hi {
            let mid = (lo + hi).div_ceil(2);
            if fits(&shortened(mid, self)) {
                lo = mid;
            } else {
                hi = mid - 1;
            }
        }
        let mut out = shortened(lo, self);
        out.truncated = true;
        out
    }

    /// Parley's layout of a text with attributes, its lines broken and aligned.
    pub(crate) fn build_rich(
        &mut self,
        text: &str,
        style: &TextStyle,
        spans: &[(Range<usize>, SpanStyle)],
        paragraph: &Paragraph,
        max_width: Option<f32>,
        scale: f32,
    ) -> parley::Layout<Ink> {
        self.cover(text);
        // The spans that are not code, under a monospaced style, take the proportional family.
        let base = self.family_of(&TextStyle {
            monospaced: false,
            ..style.clone()
        });
        let mono = self.monospace_family.clone().unwrap_or_else(|| base.clone());
        let family = |own: &Option<Arc<str>>, monospaced: bool| match own {
            Some(f) => f.clone(),
            None if monospaced => mono.clone(),
            None => base.clone(),
        };
        let default_family = family(&style.family, style.monospaced);
        let families: Vec<(Range<usize>, Arc<str>)> = spans
            .iter()
            .filter(|(_, s)| s.family.is_some() || s.monospaced.is_some())
            .map(|(r, s)| {
                let f = family(
                    &s.family.clone().or_else(|| style.family.clone()),
                    s.monospaced.unwrap_or(style.monospaced),
                );
                (r.clone(), f)
            })
            .collect();
        let default_stack = self.families(&default_family).into_owned();
        let stacks: Vec<_> = families
            .iter()
            .map(|(r, f)| (r.clone(), self.families(f).into_owned()))
            .collect();
        let ink = Ink {
            color: style.color,
            baseline_offset: style.baseline_offset,
            link: None,
            pattern: LinePattern::Solid,
        };
        let mut builder = self.rich.ranged_builder(&mut self.fonts, text, scale, false);
        builder.push_default(StyleProperty::FontFamily(default_stack));
        builder.push_default(StyleProperty::FontSize(style.size));
        builder.push_default(StyleProperty::FontWeight(FontWeight::new(style.weight.0)));
        builder.push_default(StyleProperty::Brush(ink));
        builder.push_default(StyleProperty::Locale(crate::language_of(text)));
        if paragraph.break_long_words {
            builder.push_default(StyleProperty::OverflowWrap(parley::OverflowWrap::BreakWord));
        }
        if style.italic {
            builder.push_default(StyleProperty::FontStyle(FontStyle::Italic));
        }
        if style.tracking != 0.0 {
            builder.push_default(StyleProperty::LetterSpacing(style.tracking));
        }
        push_lines(
            &mut builder,
            style.underline,
            style.strikethrough,
            style.color,
            None,
        );
        for (range, stack) in stacks {
            if let Some(r) = valid(text, &range) {
                builder.push(StyleProperty::FontFamily(stack), r);
            }
        }
        let mut boxes = 0u64;
        for (range, span) in spans {
            if let Some(size) = span.inline_box {
                let index = range.start.min(text.len());
                if text.is_char_boundary(index) {
                    builder.push_inline_box(InlineBox {
                        id: boxes,
                        kind: InlineBoxKind::InFlow,
                        index,
                        width: size.width,
                        height: size.height,
                        baseline: None,
                        vertical_align: VerticalAlign::BASELINE,
                    });
                    boxes += 1;
                }
                continue;
            }
            let Some(r) = valid(text, range) else { continue };
            if let Some(size) = span.size {
                builder.push(StyleProperty::FontSize(size), r.clone());
            }
            if let Some(w) = span.weight {
                builder.push(StyleProperty::FontWeight(FontWeight::new(w.0)), r.clone());
            }
            if let Some(italic) = span.italic {
                let s = if italic {
                    FontStyle::Italic
                } else {
                    FontStyle::Normal
                };
                builder.push(StyleProperty::FontStyle(s), r.clone());
            }
            if let Some(t) = span.tracking {
                builder.push(StyleProperty::LetterSpacing(t), r.clone());
            }
            let color = span.color.unwrap_or(style.color);
            if span.color.is_some() || span.baseline_offset.is_some() || span.link.is_some() {
                builder.push(
                    StyleProperty::Brush(Ink {
                        color,
                        baseline_offset: span.baseline_offset.unwrap_or(style.baseline_offset),
                        link: span.link,
                        pattern: LinePattern::Solid,
                    }),
                    r.clone(),
                );
            }
            if span.underline.is_some() || span.strikethrough.is_some() || span.color.is_some() {
                let under = span.underline.unwrap_or(style.underline);
                let strike = span.strikethrough.unwrap_or(style.strikethrough);
                push_lines(&mut builder, under, strike, color, Some(r));
            }
        }
        let mut layout: parley::Layout<Ink> = builder.build(text);
        layout.break_all_lines(max_width);
        let alignment = match paragraph.alignment {
            TextAlignment::Leading => Alignment::Start,
            TextAlignment::Center => Alignment::Center,
            TextAlignment::Trailing => Alignment::End,
        };
        if alignment != Alignment::Start && layout.len() > 1 {
            // Aligned within the longest line, the width the text takes.
            let width = layout.width() + 0.01;
            layout.set_alignment(alignment, AlignmentOptions::default());
            layout.break_all_lines(Some(width));
        }
        layout
    }

    fn layout_scaled(
        &mut self,
        text: &str,
        style: &TextStyle,
        spans: &[(Range<usize>, SpanStyle)],
        paragraph: &Paragraph,
        max_width: Option<f32>,
        scale: f32,
    ) -> TextLayout {
        let layout = self.build_rich(text, style, spans, paragraph, max_width, scale);
        let spacing = paragraph.line_spacing * scale;
        let mut out = convert(&layout, spacing);
        if paragraph.char_boxes {
            out.char_boxes = char_boxes(&layout, text, spacing);
        }
        out
    }
}

/// The rectangle of each character of `text` (its byte index first), from the top-left of the text.
fn char_boxes(layout: &parley::Layout<Ink>, text: &str, line_spacing: f32) -> Vec<(usize, Rect)> {
    text.char_indices()
        .filter_map(|(i, c)| {
            let start = parley::Cursor::from_byte_index(layout, i, parley::Affinity::Downstream);
            let end = parley::Cursor::from_byte_index(layout, i + c.len_utf8(), parley::Affinity::Upstream);
            let (b, line) = parley::Selection::new(start, end)
                .geometry(layout)
                .into_iter()
                .next()?;
            let dy = line_spacing * line as f32;
            Some((
                i,
                Rect::new(
                    b.x0 as f32,
                    b.y0 as f32 + dy,
                    (b.x1 - b.x0) as f32,
                    (b.y1 - b.y0) as f32,
                ),
            ))
        })
        .collect()
}

/// The range when it lies on character boundaries of `text`.
fn valid(text: &str, range: &Range<usize>) -> Option<Range<usize>> {
    let end = range.end.min(text.len());
    (range.start < end && text.is_char_boundary(range.start) && text.is_char_boundary(end))
        .then_some(range.start..end)
}

/// The underline and the strikethrough, on the whole text (`range` = `None`) or a range.
fn push_lines(
    builder: &mut parley::RangedBuilder<'_, Ink>,
    under: Option<TextLine>,
    strike: Option<TextLine>,
    color: Color,
    range: Option<Range<usize>>,
) {
    let brush = |l: &TextLine| {
        Some(Ink {
            color: l.color.unwrap_or(color),
            pattern: l.pattern,
            ..Default::default()
        })
    };
    let props = [
        StyleProperty::Underline(under.is_some()),
        StyleProperty::UnderlineBrush(under.as_ref().and_then(brush)),
        StyleProperty::Strikethrough(strike.is_some()),
        StyleProperty::StrikethroughBrush(strike.as_ref().and_then(brush)),
    ];
    for p in props {
        match &range {
            Some(r) => builder.push(p, r.clone()),
            None => builder.push_default(p),
        }
    }
}

/// `text` keeping two byte ranges joined by "…", with the spans moved to match.
fn splice(
    text: &str,
    spans: &[(Range<usize>, SpanStyle)],
    a: Range<usize>,
    b: Range<usize>,
) -> (String, Vec<(Range<usize>, SpanStyle)>) {
    let head = text[a.clone()].trim_end();
    let mut out = String::with_capacity(head.len() + ELLIPSIS.len() + b.len());
    out.push_str(head);
    let dots = out.len();
    out.push_str(ELLIPSIS);
    let tail_at = out.len();
    out.push_str(text[b.clone()].trim_start());
    let tail_skip = b.len() - text[b.clone()].trim_start().len();
    let map = |i: usize| -> usize {
        if i <= a.start + head.len() {
            i - a.start.min(i)
        } else if i < b.start + tail_skip {
            dots
        } else {
            tail_at + (i - b.start - tail_skip)
        }
    };
    let mut moved = Vec::new();
    for (r, s) in spans {
        if s.inline_box.is_some() {
            let inside = (a.start..=a.start + head.len()).contains(&r.start)
                || (b.start + tail_skip..=b.end).contains(&r.start) && !b.is_empty();
            if inside {
                moved.push((map(r.start)..map(r.start), s.clone()));
            }
            continue;
        }
        let (start, mut end) = (map(r.start), map(r.end));
        // A range cut at the "…" keeps its style on it.
        if r.start < a.start + head.len() && r.end > a.start + head.len() {
            end = end.max(tail_at);
        }
        if start < end {
            moved.push((start..end, s.clone()));
        }
    }
    (out, moved)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn system() -> TextSystem {
        TextSystem::new()
    }

    #[test]
    fn italic_uses_the_italic_face() {
        let mut s = system();
        let upright = s.layout("Veka", &TextStyle::default(), None);
        let italic = s.layout(
            "Veka",
            &TextStyle {
                italic: true,
                ..Default::default()
            },
            None,
        );
        assert_ne!(upright.runs[0].font.key, italic.runs[0].font.key);
        assert_eq!(italic.runs[0].skew, 0.0, "a real italic is not slanted");
    }

    #[test]
    fn a_family_without_italic_is_slanted() {
        let mut s = TextSystem::empty();
        let fams = s.register_font(crate::default_fonts::ALL[4]);
        s.set_default_family(fams[0].clone());
        let l = s.layout(
            "Veka",
            &TextStyle {
                italic: true,
                ..Default::default()
            },
            None,
        );
        assert!(l.runs[0].skew > 0.0, "skew {}", l.runs[0].skew);
    }

    #[test]
    fn slanted_glyphs_are_drawn_in_a_transform() {
        let mut s = TextSystem::empty();
        let fams = s.register_font(crate::default_fonts::ALL[4]);
        s.set_default_family(fams[0].clone());
        let st = TextStyle {
            italic: true,
            ..Default::default()
        };
        let mut list = DrawList::new();
        s.layout("Veka", &st, None)
            .draw(&mut list, veka_foundation::Point::new(0.0, 0.0));
        let pushes = list
            .commands
            .iter()
            .filter(|c| matches!(c, veka_graphics::DrawCommand::PushTransform(t) if t.c < 0.0))
            .count();
        assert_eq!(pushes, 1);
    }

    #[test]
    fn underline_and_strikethrough_make_lines() {
        let mut s = system();
        let st = TextStyle {
            underline: Some(TextLine::default()),
            ..Default::default()
        };
        let l = s.layout("Veka", &st, None);
        assert_eq!(l.decorations.len(), 1);
        let (r, c) = l.decorations[0];
        assert!(r.y() > l.first_baseline - 1.0, "under the baseline");
        assert!((r.width() - l.size.width).abs() < 1.0);
        assert_eq!(c, Color::Black);
        let dotted = TextStyle {
            strikethrough: Some(TextLine {
                color: Some(Color::Red),
                pattern: LinePattern::Dot,
            }),
            ..Default::default()
        };
        let l = s.layout("Veka", &dotted, None);
        assert!(l.decorations.len() > 3);
        assert!(
            l.decorations
                .iter()
                .all(|(r, c)| *c == Color::Red && r.y() < l.first_baseline)
        );
    }

    #[test]
    fn spans_change_a_range() {
        let mut s = system();
        let st = TextStyle::default();
        let plain = s.layout("Hello world", &st, None);
        let spans = [(
            6..11,
            SpanStyle {
                weight: Some(Weight::Black),
                color: Some(Color::Red),
                link: Some(3),
                ..Default::default()
            },
        )];
        let l = s.layout_rich("Hello world", &st, &spans, &Paragraph::default(), None);
        assert!(l.size.width > plain.size.width);
        assert!(l.runs.iter().any(|r| r.color == Color::Red));
        assert!(l.runs.iter().any(|r| r.color == Color::Black));
        let (rect, n) = l.links[0];
        assert_eq!(n, 3);
        assert_eq!(l.link_at(rect.center()), Some(3));
        assert_eq!(l.link_at(veka_foundation::Point::new(1.0, rect.center().y)), None);
    }

    #[test]
    fn tail_truncation_fits_the_lines() {
        let mut s = system();
        let st = TextStyle::default();
        let text = "Le petit chat dort au soleil sur le mur du jardin depuis ce matin";
        let fit = TextFit {
            max_lines: Some(1),
            ..Default::default()
        };
        let l = s.layout_fit(text, &st, &[], &Paragraph::default(), Some(150.0), &fit);
        assert_eq!(l.line_count, 1);
        assert!(l.truncated);
        assert!(l.size.width <= 150.5);
        let short = s.layout_fit("Chat", &st, &[], &Paragraph::default(), Some(150.0), &fit);
        assert!(!short.truncated);
    }

    #[test]
    fn head_and_middle_truncation_keep_one_line() {
        let mut s = system();
        let st = TextStyle::default();
        for truncation in [Truncation::Head, Truncation::Middle] {
            let fit = TextFit {
                max_lines: Some(1),
                truncation,
                ..Default::default()
            };
            let l = s.layout_fit(
                "abcdefghijklmnopqrstuvwxyz",
                &st,
                &[],
                &Paragraph::default(),
                Some(80.0),
                &fit,
            );
            assert_eq!(l.line_count, 1, "{truncation:?}");
            assert!(l.truncated);
        }
    }

    #[test]
    fn minimum_scale_shrinks_before_truncating() {
        let mut s = system();
        let st = TextStyle::default();
        let text = "Bonjour tout le monde";
        let width = s.layout(text, &st, None).size.width;
        let fit = TextFit {
            max_lines: Some(1),
            minimum_scale: 0.5,
            ..Default::default()
        };
        let l = s.layout_fit(text, &st, &[], &Paragraph::default(), Some(width * 0.8), &fit);
        assert_eq!(l.line_count, 1);
        assert!(!l.truncated);
        assert!(l.runs[0].size < st.size);
    }

    #[test]
    fn line_spacing_and_min_lines_add_height() {
        let mut s = system();
        let st = TextStyle::default();
        let one = s.layout("a\nb", &st, None);
        let spaced = s.layout_rich(
            "a\nb",
            &st,
            &[],
            &Paragraph {
                line_spacing: 10.0,
                ..Default::default()
            },
            None,
        );
        assert!((spaced.size.height - one.size.height - 10.0).abs() < 0.01);
        let fit = TextFit {
            min_lines: 4,
            ..Default::default()
        };
        let tall = s.layout_fit("a\nb", &st, &[], &Paragraph::default(), None, &fit);
        assert!((tall.size.height - one.size.height * 2.0).abs() < 0.5);
    }

    #[test]
    fn centered_lines_share_a_middle() {
        let mut s = system();
        let st = TextStyle::default();
        let p = Paragraph {
            alignment: TextAlignment::Center,
            ..Default::default()
        };
        let l = s.layout_rich("Une longue ligne\nCourte", &st, &[], &p, Some(1000.0));
        assert!(l.size.width < 400.0);
        let short_x = l.runs.last().unwrap().glyphs[0].x;
        assert!(short_x > 5.0, "the short line is centered ({short_x})");
    }

    /// With `break_long_words`, a word too long for the width goes on to the next line.
    #[test]
    fn long_words_break_when_asked() {
        let mut s = system();
        let st = TextStyle::default();
        let word = "Supercalifragilisticexpialidocious";
        let kept = s.layout_rich(word, &st, &[], &Paragraph::default(), Some(60.0));
        assert!(kept.size.width > 60.0 && kept.line_count == 1, "{:?}", kept.size);
        let p = Paragraph {
            break_long_words: true,
            ..Default::default()
        };
        let broken = s.layout_rich(word, &st, &[], &p, Some(60.0));
        assert!(
            broken.size.width <= 60.0 && broken.line_count > 1,
            "{:?}",
            broken.size
        );
    }

    #[test]
    fn inline_boxes_take_room() {
        let mut s = system();
        let st = TextStyle::default();
        let plain = s.layout("ab", &st, None);
        let spans = [(
            1..4,
            SpanStyle {
                inline_box: Some(Size::new(20.0, 12.0)),
                ..Default::default()
            },
        )];
        let l = s.layout_rich("a\u{FFFC}b", &st, &spans, &Paragraph::default(), None);
        assert_eq!(l.inline_boxes.len(), 1);
        assert!((l.size.width - plain.size.width - 20.0).abs() < 0.5);
        assert!(l.inline_boxes[0].x() > 0.0);
    }

    #[test]
    fn splice_moves_spans() {
        let spans = [(
            0..5,
            SpanStyle {
                link: Some(1),
                ..Default::default()
            },
        )];
        let (t, s) = splice("Hello world", &spans, 0..3, 11..11);
        assert_eq!(t, "Hel…");
        assert_eq!(s[0].0, 0..t.len());
    }
}

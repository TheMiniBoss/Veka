//! The text of an [`EditBuffer`](crate::EditBuffer), laid out paragraph by paragraph: a key lays out again the
//! paragraph it changes, not the document. Positions are bytes of the whole text.

use std::ops::Range;

use parley::editing::{Cursor, Selection};
use parley::layout::{Affinity, Cluster};
use parley::{Alignment, AlignmentOptions, FontWeight, Layout, StyleProperty};
use veka_foundation::{Color, Point, Rect, Size};

use crate::{TextLayout, TextStyle, TextSystem, rich};

/// Part of the height of a line: what a selected line break adds to the selection (as Parley).
const BREAK_WIDTH: f32 = 0.25;

/// A place between two characters. Where a line wraps, `after` is the start of the next line, otherwise the end of
/// the line.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Place {
    pub index: usize,
    pub after: bool,
}

/// The start of the character at the byte `index` (`str::floor_char_boundary`, of a later Rust than ours).
pub(crate) fn char_start(text: &str, index: usize) -> usize {
    let index = index.min(text.len());
    (0..=index).rev().find(|&i| text.is_char_boundary(i)).unwrap_or(0)
}

/// A line of the text, up to its line break.
struct Paragraph {
    start: usize,
    /// Its length without the line break.
    len: usize,
    /// None: to lay out.
    layout: Option<Layout<Color>>,
    y: f32,
    height: f32,
}

impl Paragraph {
    fn layout(&self) -> &Layout<Color> {
        self.layout.as_ref().expect("laid out")
    }

    fn end(&self) -> usize {
        self.start + self.len
    }

    fn cursor(&self, p: Place) -> Cursor {
        let affinity = if p.after {
            Affinity::Downstream
        } else {
            Affinity::Upstream
        };
        let at = p.index.saturating_sub(self.start).min(self.len);
        Cursor::from_byte_index(self.layout(), at, affinity)
    }

    fn place(&self, c: Cursor) -> Place {
        Place {
            index: self.start + c.index().min(self.len),
            after: c.affinity() == Affinity::Downstream,
        }
    }

    /// The line of `c`, counted in the paragraph.
    fn line_of(&self, c: Cursor) -> usize {
        let g = c.geometry(self.layout(), 0.0);
        let middle = ((g.y0 + g.y1) / 2.0) as f32;
        let lines = self.layout().lines();
        lines
            .take_while(|l| l.metrics().block_max_coord <= middle)
            .count()
            .min(self.layout().len().saturating_sub(1))
    }

    /// The place at `x` on the line `line`.
    fn on_line(&self, line: usize, x: f32) -> Place {
        let y = self.layout().get(line).map_or(0.0, |l| {
            (l.metrics().block_min_coord + l.metrics().block_max_coord) / 2.0
        });
        self.place(Cursor::from_point(self.layout(), x, y))
    }

    /// The start of the word before `c`.
    fn word_before(&self, c: Cursor) -> usize {
        match c.logical_clusters(self.layout()) {
            // At the end, Parley skips a last word of one letter.
            [Some(last), None] if last.is_word_boundary() && !last.is_space_or_nbsp() => {
                last.text_range().start
            }
            _ => c.previous_logical_word(self.layout()).index(),
        }
    }

    fn rect(&self, b: parley::BoundingBox) -> Rect {
        Rect::new(
            b.x0 as f32,
            b.y0 as f32 + self.y,
            (b.x1 - b.x0) as f32,
            (b.y1 - b.y0) as f32,
        )
    }
}

/// The paragraphs of a text, which starts as one empty paragraph.
pub(crate) struct Lines {
    text: String,
    paragraphs: Vec<Paragraph>,
    width: Option<f32>,
    /// The width changed: wrap again.
    rewrap: bool,
    /// Underlined: the text being composed.
    pub composed: Option<Range<usize>>,
    /// The width a selected line break takes.
    break_width: f32,
}

impl Lines {
    pub fn new() -> Self {
        let mut lines = Self {
            text: String::new(),
            paragraphs: Vec::new(),
            width: None,
            rewrap: false,
            composed: None,
            break_width: 0.0,
        };
        lines.replace(0..0, "");
        lines
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn set_width(&mut self, width: Option<f32>) {
        self.width = width;
        self.rewrap = true;
    }

    /// Everything is to lay out again (another style).
    pub fn restyle(&mut self) {
        self.invalidate(0..self.text.len());
    }

    /// The paragraphs of `range` are to lay out again.
    pub fn invalidate(&mut self, range: Range<usize>) {
        let (a, b) = (self.at(range.start), self.at(range.end));
        for p in &mut self.paragraphs[a..=b] {
            p.layout = None;
        }
    }

    /// Writes `new` in place of `range`.
    pub fn replace(&mut self, range: Range<usize>, new: &str) {
        let (first, last) = if self.paragraphs.is_empty() {
            (0, 0)
        } else {
            (self.at(range.start), self.at(range.end))
        };
        let from = self.paragraphs.get(first).map_or(0, |p| p.start);
        let after = self.paragraphs.get(last + 1).map(|p| p.start);
        let removed = range.len();
        self.text.replace_range(range, new);
        let moved = |i: usize| i + new.len() - removed;
        let to = after.map_or(self.text.len(), moved);
        let mut made = Vec::new();
        let mut start = from;
        for line in self.text[from..to].split_inclusive('\n') {
            let content = line
                .strip_suffix('\n')
                .map_or(line, |l| l.strip_suffix('\r').unwrap_or(l));
            made.push(Paragraph::to_lay_out(start, content.len()));
            start += line.len();
        }
        // After the last line break, an empty paragraph.
        if after.is_none() && (made.is_empty() || self.text.ends_with('\n')) {
            made.push(Paragraph::to_lay_out(start, 0));
        }
        let end = (last + 1).min(self.paragraphs.len());
        for p in &mut self.paragraphs[end..] {
            p.start = moved(p.start);
        }
        self.paragraphs.splice(first..end, made);
    }

    /// Changes the text to `new`: only what differs is laid out again.
    pub fn set_text(&mut self, new: &str) {
        let old = self.text.as_bytes();
        let same = old.iter().zip(new.as_bytes()).take_while(|(a, b)| a == b).count();
        let start = char_start(new, same).min(char_start(&self.text, same));
        let most = old.len().min(new.len()) - start;
        let tail = (old.iter().rev())
            .zip(new.as_bytes().iter().rev())
            .take(most)
            .take_while(|(a, b)| a == b)
            .count();
        let end = (new.len() - tail..=new.len())
            .find(|&i| new.is_char_boundary(i))
            .unwrap_or(new.len());
        let old_end = old.len() - (new.len() - end);
        self.replace(start..old_end, &new[start..end]);
    }

    /// Lays out what changed. `true`: something did.
    pub fn refresh(&mut self, ts: &mut TextSystem, style: &TextStyle) -> bool {
        if !self.rewrap && self.paragraphs.iter().all(|p| p.layout.is_some()) {
            return false;
        }
        // The same families as the drawn layouts (the fallbacks too), so the lines have the same metrics.
        let family = ts.family_of(style);
        let mut y = 0.0;
        for p in &mut self.paragraphs {
            let composed = self
                .composed
                .as_ref()
                .filter(|c| c.start < p.end() && c.end > p.start);
            let made = p.layout.is_none();
            if made {
                let text = &self.text[p.start..p.end()];
                ts.cover(text);
                let families = ts.families(&family).into_owned();
                let (fonts, context) = ts.contexts();
                // Not rounded: the drawn text has the same coordinates, and rounded heights would drift.
                let mut b = context.ranged_builder(fonts, text, 1.0, false);
                b.push_default(StyleProperty::FontFamily(families));
                b.push_default(StyleProperty::FontSize(style.size));
                b.push_default(StyleProperty::FontWeight(FontWeight::new(style.weight.0)));
                b.push_default(StyleProperty::Brush(style.color));
                // A word longer than the width is cut where needed (otherwise it would go past the edge).
                b.push_default(StyleProperty::OverflowWrap(parley::OverflowWrap::Anywhere));
                if let Some(c) = composed {
                    let local = c.start.saturating_sub(p.start)..(c.end - p.start).min(p.len);
                    b.push(StyleProperty::Underline(true), local);
                }
                let mut layout = b.build(text);
                layout.set_alignment(Alignment::default(), AlignmentOptions::default());
                p.layout = Some(layout);
            }
            if let Some(layout) = p.layout.as_mut().filter(|_| made || self.rewrap) {
                layout.break_all_lines(self.width);
                p.height = layout.height();
            }
            p.y = y;
            y += p.height;
        }
        self.rewrap = false;
        let line = self.paragraphs[0].layout().get(0).map(|l| *l.metrics());
        self.break_width = line.map_or(0.0, |m| {
            (m.content_block_max_coord - m.content_block_min_coord) * BREAK_WIDTH
        });
        true
    }

    /// The paragraph that holds the byte `index`.
    fn at(&self, index: usize) -> usize {
        self.paragraphs.partition_point(|p| p.start <= index).max(1) - 1
    }

    fn paragraph(&self, index: usize) -> &Paragraph {
        &self.paragraphs[self.at(index)]
    }

    pub fn height(&self) -> f32 {
        self.paragraphs.last().map_or(0.0, |p| p.y + p.height)
    }

    // ---------------------------------------------------------------- Places

    /// The place at the byte `index`, brought back to the start of its character.
    pub fn place(&self, index: usize, after: bool) -> Place {
        let p = self.paragraph(index);
        p.place(p.cursor(Place { index, after }))
    }

    pub fn end(&self) -> Place {
        Place {
            index: self.text.len(),
            after: false,
        }
    }

    fn start_of(&self, paragraph: usize) -> Place {
        Place {
            index: self.paragraphs[paragraph].start,
            after: true,
        }
    }

    fn end_of(&self, paragraph: usize) -> Place {
        Place {
            index: self.paragraphs[paragraph].end(),
            after: false,
        }
    }

    /// The paragraph under `y`, and `y` in it.
    fn under(&self, y: f32) -> (&Paragraph, f32) {
        let i = self.paragraphs.partition_point(|p| p.y <= y).max(1) - 1;
        let p = &self.paragraphs[i];
        (p, y - p.y)
    }

    pub fn hit(&self, at: Point) -> Place {
        let (p, y) = self.under(at.y);
        p.place(Cursor::from_point(p.layout(), at.x, y))
    }

    /// The word under `at`.
    pub fn word_at(&self, at: Point) -> [Place; 2] {
        let (p, y) = self.under(at.y);
        let s = Selection::word_from_point(p.layout(), at.x, y);
        [p.place(s.anchor()), p.place(s.focus())]
    }

    /// One character (or one word) to the left or right of `from`, as it shows.
    pub fn beside(&self, from: Place, right: bool, word: bool) -> Place {
        let i = self.at(from.index);
        let p = &self.paragraphs[i];
        let (c, layout) = (p.cursor(from), p.layout());
        let to = match (right, word) {
            (true, false) => c.next_visual(layout),
            (true, true) => c.next_visual_word(layout),
            (false, false) => c.previous_visual(layout),
            (false, true) => c.previous_visual_word(layout),
        };
        // A word further than the spaces at the edge of the paragraph is past its line break.
        let content = &self.text[p.start..p.end()];
        let space = |c: char| matches!(c, ' ' | '\u{a0}');
        let at_edge = if right {
            to.index() == p.len && content.ends_with(space)
        } else {
            to.index() == 0 && content.starts_with(space)
        };
        if word && at_edge && to.index() != c.index() {
            let neighbor = if right { i + 1 } else { i.wrapping_sub(1) };
            return match self.paragraphs.get(neighbor) {
                Some(_) if right => self.start_of(neighbor),
                Some(_) => self.end_of(neighbor),
                None => p.place(to),
            };
        }
        if to.index() != c.index() || (to != c && to.index() > 0 && to.index() < p.len) {
            return p.place(to);
        }
        // At the edge of the paragraph: its end or its start, by the direction of its text.
        let forward = if p.len == 0 { right } else { c.index() > 0 };
        if forward && i + 1 < self.paragraphs.len() {
            self.start_of(i + 1)
        } else if !forward && i > 0 {
            self.end_of(i - 1)
        } else {
            from
        }
    }

    /// The start of the word before or after `from`, over the spaces and the line breaks.
    pub fn word_start(&self, from: Place, next: bool) -> usize {
        let mut i = self.at(from.index);
        let p = &self.paragraphs[i];
        let c = p.cursor(from);
        let (before, after) = self.text[p.start..p.end()].split_at(c.index());
        let blank = |s: &str| s.chars().all(char::is_whitespace);
        if next {
            let to = c.next_logical_word(p.layout()).index();
            if !blank(after) && to < p.len {
                return p.start + to;
            }
            while let Some(p) = self.paragraphs.get(i + 1) {
                let line = &self.text[p.start..p.end()];
                if !blank(line) {
                    return p.end() - line.trim_start().len();
                }
                i += 1;
            }
            return self.text.len();
        }
        if !blank(before) {
            return p.start + p.word_before(c);
        }
        while i > 0 {
            i -= 1;
            let p = &self.paragraphs[i];
            if !blank(&self.text[p.start..p.end()]) {
                return p.start + p.word_before(p.cursor(self.end_of(i)));
            }
        }
        0
    }

    /// What Delete (or Backspace) takes at `from`.
    pub fn character(&self, from: Place, before: bool) -> Range<usize> {
        let i = self.at(from.index);
        let p = &self.paragraphs[i];
        let at = from.index;
        let [upstream, downstream] = p.cursor(from).logical_clusters(p.layout());
        let range = |c: Cluster<'_, Color>| {
            let r = c.text_range();
            p.start + r.start..p.start + r.end
        };
        if !before {
            let next = self.paragraphs.get(i + 1).map_or(at, |n| n.start);
            return downstream.map_or(at..next, range);
        }
        match upstream {
            // The whole of an emoji, otherwise only the last character (an accent written apart).
            Some(c) if c.is_emoji() || c.is_hard_line_break() => range(c),
            Some(c) => {
                let end = range(c).end;
                let last = self.text[..end].chars().next_back().map_or(0, char::len_utf8);
                end - last..end
            }
            None if i > 0 => self.paragraphs[i - 1].end()..at,
            None => at..at,
        }
    }

    /// The start or the end of the line shown.
    pub fn line_edge(&self, from: Place, end: bool) -> Place {
        let p = self.paragraph(from.index);
        let c = p.cursor(from);
        let s = Selection::new(c, c);
        p.place(if end {
            s.line_end(p.layout(), false).focus()
        } else {
            s.line_start(p.layout(), false).focus()
        })
    }

    /// The line above or below, at `x` (otherwise at the same place), and the `x` to keep for the next one.
    /// Above the first line its start, below the last one its end.
    pub fn line_beside(&self, from: Place, down: bool, x: Option<f32>) -> (Place, Option<f32>) {
        let i = self.at(from.index);
        let p = &self.paragraphs[i];
        let c = p.cursor(from);
        let x = x.unwrap_or_else(|| c.geometry(p.layout(), 0.0).x0 as f32);
        let line = p.line_of(c);
        let to = if down {
            if line + 1 < p.layout().len() {
                p.on_line(line + 1, x)
            } else if let Some(p) = self.paragraphs.get(i + 1) {
                p.on_line(0, x)
            } else {
                return (self.line_edge(from, true), None);
            }
        } else if line > 0 {
            p.on_line(line - 1, x)
        } else if i > 0 {
            let p = &self.paragraphs[i - 1];
            p.on_line(p.layout().len().saturating_sub(1), x)
        } else {
            return (self.line_edge(from, false), None);
        };
        (to, Some(x))
    }

    // ---------------------------------------------------------------- Rectangles

    pub fn caret(&self, at: Place, width: f32) -> Rect {
        let p = self.paragraph(at.index);
        p.rect(p.cursor(at).geometry(p.layout(), width))
    }

    /// The rectangles of the bytes of `range`, line by line.
    pub fn rects(&self, range: Range<usize>) -> Vec<Rect> {
        let mut out = Vec::new();
        if range.is_empty() {
            return out;
        }
        let (a, b) = (self.at(range.start), self.at(range.end));
        for p in &self.paragraphs[a..=b] {
            let start = p.cursor(Place {
                index: range.start,
                after: true,
            });
            let end = p.cursor(Place {
                index: range.end,
                after: false,
            });
            let lines = Selection::new(start, end).geometry(p.layout());
            let before = out.len();
            out.extend(lines.into_iter().map(|(b, _)| p.rect(b)));
            // The line break is selected too.
            if range.end > p.end() && p.start + p.len < self.text.len() {
                let edge = self.caret(
                    Place {
                        index: p.end(),
                        after: false,
                    },
                    0.0,
                );
                match out[before..].last_mut() {
                    Some(last) if last.y() == edge.y() => last.size.width += self.break_width,
                    _ => out.push(Rect::new(edge.x(), edge.y(), self.break_width, edge.height())),
                }
            }
        }
        out
    }

    // ---------------------------------------------------------------- Drawing

    /// The glyphs to draw, painted with `colors` (the last one wins); only the lines that cross `rows` get them.
    pub fn draw(&self, colors: &[(Range<usize>, Color)], rows: Option<(f32, f32)>) -> TextLayout {
        let (top, bottom) = rows.unwrap_or((f32::NEG_INFINITY, f32::INFINITY));
        let shown = self.paragraphs.partition_point(|p| p.y + p.height < top)
            ..self.paragraphs.partition_point(|p| p.y <= bottom);
        let shown = shown.start.min(shown.end)..shown.end;
        let mut out = TextLayout::default();
        for p in &self.paragraphs {
            let layout = p.layout();
            out.size = Size::new(out.size.width.max(layout.width()), p.y + p.height);
            out.line_count += layout.len();
        }
        if let (Some(first), Some(last)) = (self.paragraphs.first(), self.paragraphs.last()) {
            out.first_baseline = rich::baselines(first.layout()).0;
            out.last_baseline = last.y + rich::baselines(last.layout()).1;
        }
        let shown = &self.paragraphs[shown];
        let (Some(first), Some(last)) = (shown.first(), shown.last()) else {
            return out;
        };
        let palette = rich::Palette::new(colors, first.start..last.end());
        for p in shown {
            if self.composed.is_some() {
                // With the line under the composed text.
                out.append(rich::convert(p.layout(), 0.0), p.y);
            } else {
                rich::paint(p.layout(), &palette, p.start, p.y, rows, &mut out.runs);
            }
        }
        out
    }
}

impl Paragraph {
    fn to_lay_out(start: usize, len: usize) -> Self {
        Self {
            start,
            len,
            layout: None,
            y: 0.0,
            height: 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use parley::PlainEditor;

    use super::*;
    use crate::{EditBuffer, EditOp};

    const TEXT: &str = "First line\n\nA line that is long enough to wrap twice in the width of this test, easily\n  \
                        indented, éà 日本 👨‍👩‍👧 end\r\nafter\n\n\nlast";

    /// The same operations as Parley's editor, which lays the whole text out.
    struct Whole {
        editor: PlainEditor<Color>,
    }

    impl Whole {
        fn new(ts: &mut TextSystem, style: &TextStyle, width: f32) -> Self {
            let mut editor = PlainEditor::new(style.size);
            editor.set_quantize(false);
            editor.set_width(Some(width));
            let families = ts.families(&ts.family_of(style)).into_owned();
            let styles = editor.edit_styles();
            styles.insert(StyleProperty::FontFamily(families));
            styles.insert(StyleProperty::FontWeight(FontWeight::new(style.weight.0)));
            styles.insert(StyleProperty::Brush(style.color));
            styles.insert(StyleProperty::OverflowWrap(parley::OverflowWrap::Anywhere));
            Self { editor }
        }

        fn apply(&mut self, ts: &mut TextSystem, op: EditOp<'_>) {
            let (fonts, layout) = ts.contexts();
            let mut d = self.editor.driver(fonts, layout);
            match op {
                EditOp::Insert(s) => d.insert_or_replace_selection(s),
                EditOp::Backspace => d.backdelete(),
                EditOp::Delete => d.delete(),
                EditOp::BackspaceWord => d.backdelete_word(),
                EditOp::DeleteWord => d.delete_word(),
                EditOp::Left { select, word } => match (select, word) {
                    (false, false) => d.move_left(),
                    (false, true) => d.move_word_left(),
                    (true, false) => d.select_left(),
                    (true, true) => d.select_word_left(),
                },
                EditOp::Right { select, word } => match (select, word) {
                    (false, false) => d.move_right(),
                    (false, true) => d.move_word_right(),
                    (true, false) => d.select_right(),
                    (true, true) => d.select_word_right(),
                },
                EditOp::Up { select: false } => d.move_up(),
                EditOp::Up { select: true } => d.select_up(),
                EditOp::Down { select: false } => d.move_down(),
                EditOp::Down { select: true } => d.select_down(),
                EditOp::LineStart { .. } => d.move_to_line_start(),
                EditOp::LineEnd { .. } => d.move_to_line_end(),
                EditOp::MoveTo(p) => d.move_to_point(p.x, p.y),
                EditOp::ExtendTo(p) => d.extend_selection_to_point(p.x, p.y),
                EditOp::SelectWordAt(p) => d.select_word_at_point(p.x, p.y),
                _ => unreachable!("not tried"),
            }
        }
    }

    #[test]
    fn paragraph_by_paragraph_is_the_same_as_the_whole_text() {
        let mut ts = TextSystem::new();
        let style = TextStyle::default();
        let mut seed = 7u64;
        let mut random = |n: u64| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (seed >> 33) % n
        };
        for round in 0..200 {
            let mut lines = EditBuffer::new(style.clone(), false);
            lines.set_width(Some(220.0));
            let mut whole = Whole::new(&mut ts, &style, 220.0);
            let mut done = vec![EditOp::Insert(TEXT)];
            lines.apply(&mut ts, done[0]);
            whole.apply(&mut ts, done[0]);
            for _ in 0..40 {
                let (select, word) = (random(3) == 0, random(3) == 0);
                let p = Point::new(random(230) as f32, random(230) as f32);
                let op = match random(16) {
                    0 => EditOp::Insert(["a", "\n", "two\nlines", " ", "é\n"][random(5) as usize]),
                    1 => EditOp::Backspace,
                    2 => EditOp::Delete,
                    3 => EditOp::BackspaceWord,
                    4 => EditOp::DeleteWord,
                    5 | 6 => EditOp::Left { select, word },
                    7 | 8 => EditOp::Right { select, word },
                    9 | 10 => EditOp::Up { select },
                    11 | 12 => EditOp::Down { select },
                    13 => EditOp::LineStart { select: false },
                    14 => EditOp::LineEnd { select: false },
                    _ if word => EditOp::SelectWordAt(p),
                    _ if select => EditOp::ExtendTo(p),
                    _ => EditOp::MoveTo(p),
                };
                done.push(op);
                let before = lines.text();
                lines.apply(&mut ts, op);
                whole.apply(&mut ts, op);
                // Past the end of a line, Parley selects the line break; here it is the last word.
                let taken = whole.editor.selected_text().unwrap_or_default();
                if matches!(op, EditOp::SelectWordAt(_)) && taken.ends_with('\n') {
                    lines.apply(&mut ts, EditOp::MoveTo(p));
                    whole.apply(&mut ts, EditOp::MoveTo(p));
                }
                // At the end of the text, Parley takes a last word of one letter with the word before it.
                if op == EditOp::BackspaceWord && lines.text().len() > whole.editor.raw_text().len() {
                    let taken = &before[lines.text().len()..];
                    assert_eq!(taken.chars().count(), 1, "round {round}: {before:?}");
                    break;
                }
                let last = &done[done.len().saturating_sub(4)..];
                assert_eq!(lines.text(), whole.editor.raw_text(), "round {round}: {last:?}");
                let s = whole.editor.raw_selection();
                assert_eq!(
                    (lines.anchor.index, lines.focus.index),
                    (s.anchor().index(), s.focus().index()),
                    "round {round}: {last:?} in {:?}",
                    lines.text()
                );
                let view = lines.view(&mut ts);
                let near = |a: f64, b: f32| (a - f64::from(b)).abs() < 0.05;
                let same = |a: &parley::BoundingBox, b: &Rect| {
                    near(a.x0, b.x()) && near(a.y0, b.y()) && near(a.y1, b.max_y())
                };
                let caret = whole.editor.cursor_geometry(1.5).expect("a caret");
                let shown = view.cursor.expect("a caret");
                assert!(
                    same(&caret, &shown),
                    "round {round}: {last:?}: {caret:?} {shown:?}"
                );
                let rects = whole.editor.selection_geometry();
                assert_eq!(rects.len(), view.selection.len(), "round {round}: {last:?}");
                for ((a, _), b) in rects.iter().zip(&view.selection) {
                    assert!(same(a, b), "round {round}: {last:?}: {a:?} {b:?}");
                }
                let height = whole.editor.try_layout().expect("laid out").height();
                assert!((lines.height(&mut ts) - height).abs() < 0.05);
            }
        }
    }

    #[test]
    fn a_change_lays_out_its_paragraph_only() {
        let (mut ts, style) = (TextSystem::new(), TextStyle::default());
        let mut lines = Lines::new();
        let text: String = (0..100).map(|i| format!("line {i}\n")).collect();
        lines.set_text(&text);
        lines.refresh(&mut ts, &style);
        let waiting = |l: &Lines| l.paragraphs.iter().filter(|p| p.layout.is_none()).count();
        lines.set_text(&text.replace("line 50\n", "line 50!\n"));
        assert_eq!(waiting(&lines), 1);
        lines.refresh(&mut ts, &style);
        lines.set_text(&text.replace("line 50\n", "line 50!\nanother\n"));
        assert_eq!(waiting(&lines), 2);
        lines.refresh(&mut ts, &style);
        assert_eq!(lines.paragraphs.len(), 102);
        for p in &lines.paragraphs {
            assert_eq!(lines.text[p.start..p.end()].matches('\n').count(), 0);
        }
        lines.set_text("");
        assert_eq!(lines.paragraphs.len(), 1);
    }
}

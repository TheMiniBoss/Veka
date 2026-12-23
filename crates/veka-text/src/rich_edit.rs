//! Editing a text with several styles: the layout, the caret and the selection. The text and its
//! attributes stay with the caller: an edit is given back as a range and what replaces it.

use std::ops::Range;
use std::rc::Rc;

use parley::{Affinity, Cursor, Layout, Selection};
use veka_foundation::{Point, Rect};

use crate::rich::{Ink, convert};
use crate::{EditOp, Paragraph, SpanStyle, TextLayout, TextStyle, TextSystem};

/// A styled text being edited.
#[derive(Default)]
pub struct RichEditBuffer {
    text: String,
    spans: Vec<(Range<usize>, SpanStyle)>,
    style: TextStyle,
    width: Option<f32>,
    layout: Option<Layout<Ink>>,
    shown: Option<Rc<TextLayout>>,
    selection: Option<Selection>,
}

impl std::fmt::Debug for RichEditBuffer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RichEditBuffer")
            .field("text", &self.text)
            .field("selection", &self.selection())
            .finish()
    }
}

/// Where the caret and the selection show, in the coordinates of the text.
#[derive(Clone, Debug, Default)]
pub struct RichView {
    pub layout: Rc<TextLayout>,
    pub caret: Rect,
    pub selection: Vec<Rect>,
    /// The height of the text (at least one line).
    pub height: f32,
}

fn rect(b: parley::BoundingBox) -> Rect {
    Rect::new(
        b.x0 as f32,
        b.y0 as f32,
        (b.x1 - b.x0) as f32,
        (b.y1 - b.y0) as f32,
    )
}

impl RichEditBuffer {
    /// Lays the text out again when it, its styles or its width changed. The selection stays on the
    /// same bytes.
    pub fn set_content(
        &mut self,
        ts: &mut TextSystem,
        text: &str,
        spans: &[(Range<usize>, SpanStyle)],
        style: &TextStyle,
        width: Option<f32>,
    ) {
        if self.layout.is_some()
            && self.text == text
            && self.spans == spans
            && self.style == *style
            && self.width == width
        {
            return;
        }
        let (anchor, focus) = self.ends();
        self.text = text.to_owned();
        self.spans = spans.to_vec();
        self.style = style.clone();
        self.width = width;
        self.layout = Some(ts.build_rich(text, style, spans, &Paragraph::default(), width, 1.0));
        self.shown = None;
        self.set_ends(anchor, focus);
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    fn ends(&self) -> (usize, usize) {
        self.selection
            .map_or((0, 0), |s| (s.anchor().index(), s.focus().index()))
    }

    fn set_ends(&mut self, anchor: usize, focus: usize) {
        let Some(layout) = &self.layout else { return };
        let at = |i: usize| {
            let mut i = i.min(self.text.len());
            while !self.text.is_char_boundary(i) {
                i -= 1;
            }
            Cursor::from_byte_index(layout, i, Affinity::Downstream)
        };
        self.selection = Some(Selection::new(at(anchor), at(focus)));
    }

    /// The selected bytes (empty: the caret).
    pub fn selection(&self) -> Range<usize> {
        self.selection.map_or(0..0, |s| s.text_range())
    }

    /// Selects `start..end` (the caret at `end`).
    pub fn select(&mut self, start: usize, end: usize) {
        self.set_ends(start, end);
    }

    /// What `op` changes in the text: the bytes replaced and what replaces them. `None`: it changes
    /// nothing (the caller then gives it to [`Self::navigate`]).
    pub fn replacement(&self, op: EditOp<'_>) -> Option<(Range<usize>, String)> {
        let layout = self.layout.as_ref()?;
        let selected = self.selection();
        let caret = self.selection.map(|s| s.focus())?;
        let range = match op {
            EditOp::Insert(s) => return Some((selected, s.to_owned())),
            EditOp::Backspace | EditOp::Delete | EditOp::BackspaceWord | EditOp::DeleteWord
                if !selected.is_empty() =>
            {
                selected
            }
            EditOp::Backspace => {
                let cluster = caret.logical_clusters(layout)[0]?;
                let r = cluster.text_range();
                if cluster.is_hard_line_break() || cluster.is_emoji() {
                    r
                } else {
                    let start = self.text.get(..r.end)?.char_indices().next_back()?.0;
                    start..r.end
                }
            }
            EditOp::Delete => caret.logical_clusters(layout)[1].as_ref()?.text_range(),
            EditOp::BackspaceWord => caret.previous_logical_word(layout).index()..caret.index(),
            EditOp::DeleteWord => caret.index()..caret.next_logical_word(layout).index(),
            _ => return None,
        };
        (!range.is_empty()).then(|| (range, String::new()))
    }

    /// Moves the caret or changes the selection.
    pub fn navigate(&mut self, op: EditOp<'_>) {
        let (Some(layout), Some(s)) = (&self.layout, self.selection) else {
            return;
        };
        let to = |index: usize, extend: bool| {
            let c = Cursor::from_byte_index(layout, index, Affinity::Downstream);
            Selection::new(if extend { s.anchor() } else { c }, c)
        };
        let next = match op {
            EditOp::Left { select, word: false } => s.previous_visual(layout, select),
            EditOp::Left { select, word: true } => s.previous_visual_word(layout, select),
            EditOp::Right { select, word: false } => s.next_visual(layout, select),
            EditOp::Right { select, word: true } => to(s.focus().next_logical_word(layout).index(), select),
            EditOp::Home { select } => to(0, select),
            EditOp::End { select } => to(self.text.len(), select),
            EditOp::LineStart { select } => s.line_start(layout, select),
            EditOp::LineEnd { select } => s.line_end(layout, select),
            EditOp::Up { select } => s.previous_line(layout, select),
            EditOp::Down { select } => s.next_line(layout, select),
            EditOp::SelectAll => Selection::new(
                Cursor::from_byte_index(layout, 0, Affinity::Downstream),
                Cursor::from_byte_index(layout, self.text.len(), Affinity::Upstream),
            ),
            EditOp::Select { start, end } => {
                self.set_ends(start, end);
                return;
            }
            EditOp::MoveTo(p) => Selection::from_point(layout, p.x, p.y),
            EditOp::ExtendTo(p) => s.extend_to_point(layout, p.x, p.y),
            EditOp::SelectWordAt(p) => Selection::word_from_point(layout, p.x, p.y),
            _ => return,
        };
        self.selection = Some(next);
    }

    /// The rectangles of the bytes of `range`.
    pub fn range_rects(&self, range: Range<usize>) -> Vec<Rect> {
        let Some(layout) = &self.layout else {
            return Vec::new();
        };
        let start = Cursor::from_byte_index(layout, range.start, Affinity::Downstream);
        let end = Cursor::from_byte_index(layout, range.end, Affinity::Upstream);
        Selection::new(start, end)
            .geometry(layout)
            .into_iter()
            .map(|(b, _)| rect(b))
            .collect()
    }

    /// The byte of the text nearest to `p`.
    pub fn offset_at(&self, p: Point) -> usize {
        self.layout
            .as_ref()
            .map_or(0, |l| Cursor::from_point(l, p.x, p.y).index())
    }

    pub fn view(&mut self) -> RichView {
        let Some(layout) = &self.layout else {
            return RichView::default();
        };
        let shown = self
            .shown
            .get_or_insert_with(|| Rc::new(convert(layout, 0.0)))
            .clone();
        let line = self.style.size * 1.2;
        let mut caret = self
            .selection
            .map_or_else(Rect::default, |s| rect(s.focus().geometry(layout, 1.5)));
        if caret.height() <= 0.0 {
            caret = Rect::new(caret.x(), caret.y(), 1.5, line);
        }
        let selection = self
            .selection
            .filter(|s| !s.is_collapsed())
            .map_or_else(Vec::new, |s| {
                s.geometry(layout).into_iter().map(|(b, _)| rect(b)).collect()
            });
        RichView {
            height: layout.height().max(line),
            layout: shown,
            caret,
            selection,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn buffer(text: &str, width: Option<f32>) -> (TextSystem, RichEditBuffer) {
        let mut ts = TextSystem::new();
        let mut b = RichEditBuffer::default();
        b.set_content(&mut ts, text, &[], &TextStyle::default(), width);
        (ts, b)
    }

    #[test]
    fn edits_are_given_as_replacements() {
        let (mut ts, mut b) = buffer("un chat", None);
        b.select(7, 7);
        assert_eq!(b.replacement(EditOp::Backspace), Some((6..7, String::new())));
        assert_eq!(b.replacement(EditOp::Delete), None);
        assert_eq!(b.replacement(EditOp::BackspaceWord), Some((3..7, String::new())));
        b.select(0, 2);
        assert_eq!(b.replacement(EditOp::Insert("le")), Some((0..2, "le".into())));
        assert_eq!(b.replacement(EditOp::Delete), Some((0..2, String::new())));
        // The selection stays on its bytes when the content changes.
        b.set_content(&mut ts, "le chien", &[], &TextStyle::default(), None);
        assert_eq!(b.selection(), 0..2);
    }

    #[test]
    fn a_bigger_span_moves_the_caret_further() {
        let (mut ts, mut b) = buffer("abc", None);
        b.select(3, 3);
        let plain = b.view().caret;
        let big = SpanStyle {
            size: Some(40.0),
            ..Default::default()
        };
        b.set_content(&mut ts, "abc", &[(0..3, big)], &TextStyle::default(), None);
        let styled = b.view().caret;
        assert!(styled.x() > plain.x() * 1.8, "{plain:?} {styled:?}");
        assert!(styled.height() > plain.height() * 1.8);
    }

    #[test]
    fn the_caret_moves_between_lines() {
        let (_, mut b) = buffer("one\ntwo", Some(300.0));
        b.select(1, 1);
        let top = b.view().caret;
        b.navigate(EditOp::Down { select: false });
        assert!(b.view().caret.y() > top.y());
        b.navigate(EditOp::LineStart { select: false });
        b.navigate(EditOp::LineEnd { select: true });
        assert_eq!(b.selection(), 4..7);
        b.navigate(EditOp::SelectAll);
        assert_eq!(b.selection(), 0..7);
        assert_eq!(b.view().selection.len(), 2);
        let empty = buffer("", None).1.view_of_empty();
        assert!(empty.height > 10.0 && empty.caret.height() > 10.0);
    }

    impl RichEditBuffer {
        fn view_of_empty(mut self) -> RichView {
            self.view()
        }
    }
}

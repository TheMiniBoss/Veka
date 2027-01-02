//! A text being edited (step 9): cursor, selection, IME composition, over the paragraphs of
//! `lines.rs`. The text field of the interface (`TextField`) only sees [`EditBuffer`] and [`EditOp`].

use std::ops::Range;
use std::rc::Rc;

use veka_foundation::{Color, Point, Rect, Size};

use crate::lines::{Lines, Place, char_start};
use crate::{TextLayout, TextStyle, TextSystem};

/// The character that hides the text of a secure field.
const BULLET: char = '•';

/// A change or a move in an [`EditBuffer`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EditOp<'a> {
    /// Writes in place of the selection.
    Insert(&'a str),
    /// Deletes the character before the cursor (or the selection).
    Backspace,
    /// Deletes the character after the cursor (or the selection).
    Delete,
    /// Deletes the word before the cursor.
    BackspaceWord,
    /// Deletes the word after the cursor.
    DeleteWord,
    /// One character (or one word) to the left; `select` extends the selection.
    Left {
        select: bool,
        word: bool,
    },
    Right {
        select: bool,
        word: bool,
    },
    /// Start and end of the text.
    Home {
        select: bool,
    },
    End {
        select: bool,
    },
    /// Start and end of the line shown (text over several lines).
    LineStart {
        select: bool,
    },
    LineEnd {
        select: bool,
    },
    /// The line above or below, at the same place.
    Up {
        select: bool,
    },
    Down {
        select: bool,
    },
    SelectAll,
    /// Selects a byte range of the text (empty: puts the cursor there).
    Select {
        start: usize,
        end: usize,
    },
    /// Puts the cursor at the point (coordinates of the text, from its top left corner).
    MoveTo(Point),
    /// Extends the selection to the point (drag, Shift+click).
    ExtendTo(Point),
    /// Selects the word under the point (double-click).
    SelectWordAt(Point),
    /// Text being composed (IME), with the place of the cursor in it (bytes).
    Compose {
        text: &'a str,
        cursor: Option<(usize, usize)>,
    },
    /// The composition is committed as it is.
    FinishCompose,
    /// The composition is given up.
    ClearCompose,
}

impl EditOp<'_> {
    /// The operation changes the text (a read-only field ignores it).
    pub fn modifies(&self) -> bool {
        matches!(
            self,
            EditOp::Insert(_)
                | EditOp::Backspace
                | EditOp::Delete
                | EditOp::BackspaceWord
                | EditOp::DeleteWord
                | EditOp::Compose { .. }
                | EditOp::FinishCompose
        )
    }
}

/// What it takes to draw an [`EditBuffer`], in coordinates of the text.
#[derive(Clone, Debug, Default)]
pub struct EditView {
    /// Shared with the buffer: kept while the text, its width, style and colors stay the same (moving
    /// the caret lays nothing out again).
    pub layout: Rc<TextLayout>,
    /// There is no text (the layout may have no glyphs although there is: only the lines in view get them).
    pub empty: bool,
    /// The cursor (thin bar), if it is visible.
    pub cursor: Option<Rect>,
    /// The rectangles of the selection.
    pub selection: Vec<Rect>,
    pub warnings: Vec<Rect>,
    /// The words the spell checker does not know, to underline in red.
    pub misspelled: Vec<Rect>,
    /// The text being composed, to underline.
    pub compose: Option<Rect>,
    /// The area to give to the window of the IME.
    pub ime_area: Rect,
}

/// A text being edited.
pub struct EditBuffer {
    lines: Lines,
    /// The selection: where it started, and the cursor.
    pub(crate) anchor: Place,
    pub(crate) focus: Place,
    /// The word selected by a double click: the drag that follows goes word by word.
    word: Option<[Place; 2]>,
    /// Where moves from line to line stay.
    column: Option<f32>,
    /// The IME may hide the cursor while it composes.
    cursor_shown: bool,
    style: TextStyle,
    /// Secure field: each character is drawn as a dot.
    secure: bool,
    /// The colors per range (code highlighting), otherwise the color of the style everywhere.
    colors: Option<Vec<(Range<usize>, Color)>>,
    /// The width where lines wrap.
    width: Option<f32>,
    /// Counts the layouts of the text and the changes of `colors`: what [`Self::shown`] was made from.
    layouts: u64,
    colorings: u64,
    /// The rows of the text to draw (`set_visible`), in blocks of [`ROWS_BLOCK`].
    rows: Option<(i32, i32)>,
    /// The layout drawn (colored when there are colors), and what it was made from.
    shown: Option<(ShownKey, Rc<TextLayout>)>,
}

/// What [`EditBuffer::shown`] was made from: the layout of the text, the colors, the rows.
type ShownKey = (u64, u64, Option<(i32, i32)>);

/// The rows drawn are rounded out to blocks this tall, so that scrolling a little reuses them.
const ROWS_BLOCK: f32 = 1024.0;

impl std::fmt::Debug for EditBuffer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EditBuffer")
            .field("text", &self.text())
            .field("selection", &self.selection())
            .finish()
    }
}

impl EditBuffer {
    pub fn new(style: TextStyle, secure: bool) -> Self {
        Self {
            // A single line: no automatic line wrap.
            lines: Lines::new(),
            anchor: Place::default(),
            focus: Place::default(),
            word: None,
            column: None,
            cursor_shown: true,
            style,
            secure,
            colors: None,
            width: None,
            layouts: 0,
            colorings: 0,
            rows: None,
            shown: None,
        }
    }

    /// The width where lines wrap (`None`: a single line, without automatic wrap).
    pub fn set_width(&mut self, width: Option<f32>) {
        if width != self.width {
            self.width = width;
            self.lines.set_width(width);
        }
    }

    pub fn set_style(&mut self, style: &TextStyle) {
        if *style != self.style {
            self.style = style.clone();
            self.lines.restyle();
        }
    }

    /// The text (without the composition under way).
    pub fn text(&self) -> String {
        let text = self.lines.text();
        match &self.lines.composed {
            Some(c) => [&text[..c.start], &text[c.end..]].concat(),
            None => text.to_string(),
        }
    }

    /// Replaces the text (if it is different); the selection is kept, brought back into the text.
    pub fn set_text(&mut self, text: &str) {
        if self.lines.text() != text && !self.is_composing() {
            self.lines.set_text(text);
            for p in [&mut self.anchor, &mut self.focus] {
                p.index = char_start(text, p.index);
            }
            self.word = None;
        }
    }

    /// The selection, in bytes of the text (empty: the cursor).
    pub fn selection(&self) -> Range<usize> {
        self.anchor.index.min(self.focus.index)..self.anchor.index.max(self.focus.index)
    }

    /// The selected text (never for a secure field).
    pub fn selected_text(&self) -> Option<String> {
        let range = self.selection();
        (!self.secure && !range.is_empty() && !self.is_composing())
            .then(|| self.lines.text()[range].to_owned())
    }

    pub fn is_composing(&self) -> bool {
        self.lines.composed.is_some()
    }

    /// A point of the text shown to a point of the real text (the same one, except for a secure field, where
    /// the position is found by the number of dots).
    fn real_point(&mut self, ts: &mut TextSystem, p: Point) -> Option<usize> {
        if !self.secure {
            return None;
        }
        let bullet = ts
            .layout(&BULLET.to_string(), &self.style, None)
            .size
            .width
            .max(1.0);
        let n = (p.x / bullet).round().max(0.0) as usize;
        let text = self.text();
        Some(text.char_indices().nth(n).map_or(text.len(), |(i, _)| i))
    }

    /// Applies a change or a move.
    pub fn apply(&mut self, ts: &mut TextSystem, op: EditOp<'_>) {
        self.refresh(ts);
        // Secure field: the dots aimed at with the mouse are found again in the real text.
        let secure_point = match op {
            EditOp::MoveTo(p) | EditOp::ExtendTo(p) | EditOp::SelectWordAt(p) => self.real_point(ts, p),
            _ => None,
        };
        let column = self.column.take();
        let selected = self.selection();
        match op {
            EditOp::Insert(s) => self.write(ts, selected, s),
            EditOp::Backspace | EditOp::Delete | EditOp::BackspaceWord | EditOp::DeleteWord => {
                let at = self.focus.index;
                // Delete does not move the cursor: it stays at the end of a line that wraps, and in its column.
                if op == EditOp::Delete && selected.is_empty() {
                    self.column = column;
                }
                let after = selected.is_empty() && (op != EditOp::Delete || self.focus.after);
                let range = match op {
                    _ if !selected.is_empty() => selected,
                    EditOp::Backspace | EditOp::Delete => {
                        self.lines.character(self.focus, op == EditOp::Backspace)
                    }
                    EditOp::BackspaceWord => self.lines.word_start(self.focus, false)..at,
                    _ => at..self.lines.word_start(self.focus, true),
                };
                if !range.is_empty() {
                    self.write(ts, range, "");
                    if after {
                        self.go(self.lines.place(self.focus.index, true), false);
                    }
                }
            }
            EditOp::Left { select, word } | EditOp::Right { select, word } => {
                let right = matches!(op, EditOp::Right { .. });
                let to = if selected.is_empty() || select || word {
                    self.lines.beside(self.focus, right, word)
                } else {
                    // The edge of the selection on that side.
                    let place = |p: Place| {
                        let r = self.lines.caret(p, 0.0);
                        (r.y(), r.x())
                    };
                    let after = place(self.anchor) > place(self.focus);
                    if after == right { self.anchor } else { self.focus }
                };
                self.go(to, select);
            }
            EditOp::Home { select } => self.go(self.lines.place(0, true), select),
            EditOp::End { select } => self.go(self.lines.end(), select),
            EditOp::LineStart { select } => self.go(self.lines.line_edge(self.focus, false), select),
            EditOp::LineEnd { select } => self.go(self.lines.line_edge(self.focus, true), select),
            EditOp::Up { select } | EditOp::Down { select } => {
                let down = matches!(op, EditOp::Down { .. });
                let (to, x) = self.lines.line_beside(self.focus, down, column);
                self.go(to, select);
                self.column = x;
            }
            EditOp::SelectAll => {
                self.go(self.lines.place(0, true), false);
                self.go(self.lines.end(), true);
            }
            EditOp::Select { start, end } => {
                let text = self.lines.text();
                if text.is_char_boundary(start) && text.is_char_boundary(end) {
                    self.go(self.lines.place(start, true), false);
                    self.go(self.lines.place(end, true), true);
                }
            }
            EditOp::MoveTo(p) => self.go(self.aim(p, secure_point), false),
            EditOp::ExtendTo(p) => match self.word.filter(|_| secure_point.is_none()) {
                // Word by word, the first one always selected.
                Some([start, end]) => {
                    let [a, b] = self.lines.word_at(p);
                    let after = a.index >= start.index;
                    let places = [a, b, start, end];
                    let by = |p: &&Place| p.index;
                    let min = *places.iter().min_by_key(by).expect("four places");
                    let max = *places.iter().max_by_key(by).expect("four places");
                    (self.anchor, self.focus) = if after { (min, max) } else { (max, min) };
                }
                None => self.go(self.aim(p, secure_point), true),
            },
            // No words in a secure field: everything is selected.
            EditOp::SelectWordAt(_) if self.secure => {
                self.go(self.lines.place(0, true), false);
                self.go(self.lines.end(), true);
            }
            EditOp::SelectWordAt(p) => {
                let word = self.lines.word_at(p);
                [self.anchor, self.focus] = word;
                self.word = Some(word);
            }
            EditOp::Compose { text, cursor } => {
                let range = self.lines.composed.take().unwrap_or(selected);
                let start = range.start;
                self.write(ts, range, text);
                let composed = start..start + text.len();
                self.lines.invalidate(composed.clone());
                self.lines.composed = Some(composed);
                self.cursor_shown = cursor.is_some();
                self.refresh(ts);
                let (a, b) = cursor.unwrap_or_default();
                self.go(self.lines.place(start + a, true), false);
                self.go(self.lines.place(start + b, true), true);
            }
            EditOp::FinishCompose => {
                if let Some(c) = self.lines.composed.take() {
                    self.lines.invalidate(c);
                    self.cursor_shown = true;
                }
            }
            EditOp::ClearCompose => {
                if let Some(c) = self.lines.composed.take() {
                    self.write(ts, c.clone(), "");
                    self.go(self.lines.place(c.start, true), false);
                    self.cursor_shown = true;
                }
            }
        }
    }

    /// Writes `new` in place of `range`, and puts the cursor after it.
    fn write(&mut self, ts: &mut TextSystem, range: Range<usize>, new: &str) {
        let start = range.start;
        // A composition under way moves with what is before it, and ends when something writes in it.
        if let Some(c) = self.lines.composed.take() {
            self.lines.invalidate(c.clone());
            if c.end <= start {
                self.lines.composed = Some(c);
            } else if c.start >= range.end {
                let moved = |i: usize| i + new.len() - range.len();
                self.lines.composed = Some(moved(c.start)..moved(c.end));
            }
        }
        self.lines.replace(range, new);
        self.refresh(ts);
        let after = new.ends_with(['\n', '\r', '\u{2028}', '\u{2029}']);
        self.go(self.lines.place(start + new.len(), after), false);
    }

    /// Moves the cursor; `select` keeps the start of the selection.
    fn go(&mut self, to: Place, select: bool) {
        self.focus = to;
        if !select {
            self.anchor = to;
        }
        self.word = None;
    }

    fn aim(&self, p: Point, secure: Option<usize>) -> Place {
        match secure {
            Some(i) => self.lines.place(i, true),
            None => self.lines.hit(p),
        }
    }

    /// Colors per byte range of the text (code highlighting), or `None`.
    pub fn set_colors(&mut self, colors: Option<Vec<(Range<usize>, Color)>>) {
        if colors != self.colors {
            self.colors = colors;
            self.colorings += 1;
        }
    }

    /// Only the lines between `top` and `bottom` (in the text's coordinates, a scrolled part) get glyphs in
    /// the next views; `None`: all of them. A long text that changes lays out only what is in view.
    pub fn set_visible(&mut self, rows: Option<(f32, f32)>) {
        self.rows = rows.map(|(top, bottom)| {
            let block = |y: f32| (y / ROWS_BLOCK).floor().clamp(-1e6, 1e6) as i32;
            (block(top - ROWS_BLOCK / 2.0), block(bottom + ROWS_BLOCK / 2.0))
        });
    }

    /// Lays out again the paragraphs that changed.
    fn refresh(&mut self, ts: &mut TextSystem) {
        if self.lines.refresh(ts, &self.style) {
            self.layouts += 1;
        }
    }

    /// The height of the text laid out at the buffer's width (at least one line).
    pub fn height(&mut self, ts: &mut TextSystem) -> f32 {
        self.refresh(ts);
        self.lines.height().max(self.style.size * 1.2)
    }

    /// The layout, the cursor and the selection, in coordinates of the text.
    pub fn view(&mut self, ts: &mut TextSystem) -> EditView {
        self.view_with_warnings(ts, &[])
    }

    /// Map UTF-8 byte ranges to visible fragments using the same wrapped layout as the caret.
    pub fn view_with_warnings(&mut self, ts: &mut TextSystem, ranges: &[Range<usize>]) -> EditView {
        self.view_with_marks(ts, ranges, &[])
    }

    /// The byte of the text nearest to `p` (in the coordinates of the text).
    pub fn offset_at(&mut self, ts: &mut TextSystem, p: Point) -> usize {
        if let Some(i) = self.real_point(ts, p) {
            return i;
        }
        self.refresh(ts);
        self.lines.hit(p).index
    }

    /// [`EditBuffer::view_with_warnings`], with the misspelled words (`misspelled`, byte ranges) too.
    pub fn view_with_marks(
        &mut self,
        ts: &mut TextSystem,
        ranges: &[Range<usize>],
        misspelled: &[Range<usize>],
    ) -> EditView {
        let height = self.height(ts);
        if self.secure {
            return self.secure_view(ts, height);
        }
        let text = self.lines.text();
        let composed = self.lines.composed.clone();
        let compose = composed.as_ref().map(|c| {
            let rects = self.lines.rects(c.clone()).into_iter();
            rects.reduce(|a, b| a.union(&b)).unwrap_or_default()
        });
        let marks = |ranges: &[Range<usize>]| -> Vec<Rect> {
            if composed.is_some() {
                return Vec::new();
            }
            let valid = ranges.iter().filter(|r| text.get((*r).clone()).is_some());
            valid.flat_map(|r| self.lines.rects(r.clone())).collect()
        };
        let (warnings, misspelled) = (marks(ranges), marks(misspelled));
        let selection = self.lines.rects(self.selection());
        let ime_area = self.ime_area(compose, &selection);
        let cursor = self.cursor_shown.then(|| self.lines.caret(self.focus, 1.5));
        // While composing, all of it, without colors (the composed text is not in the colored one).
        let colors = self.colors.as_ref().filter(|_| composed.is_none());
        let rows = self.rows.filter(|_| composed.is_none());
        let key = (self.layouts, colors.map_or(u64::MAX, |_| self.colorings), rows);
        let layout = match &self.shown {
            Some((k, l)) if *k == key => l.clone(),
            _ => {
                let rows = rows.map(|(a, b)| (a as f32 * ROWS_BLOCK, (b + 1) as f32 * ROWS_BLOCK));
                let mut shown = self.lines.draw(colors.map_or(&[], Vec::as_slice), rows);
                shown.size.height = height;
                let shown = Rc::new(shown);
                self.shown = Some((key, shown.clone()));
                shown
            }
        };
        EditView {
            layout,
            empty: self.lines.text().is_empty(),
            cursor,
            selection,
            warnings,
            misspelled,
            compose,
            ime_area,
        }
    }

    /// Around the composed text, otherwise around what is selected on the line of the cursor: a little wider, so
    /// that the window of the IME does not jump as the text grows.
    fn ime_area(&self, compose: Option<Rect>, selection: &[Rect]) -> Rect {
        let caret = self.lines.caret(self.focus, 0.0);
        let on_line = selection.iter().filter(|r| r.y() == caret.y());
        let area = compose
            .filter(|c| c.height() > 0.0)
            .unwrap_or_else(|| on_line.fold(caret, |a, r| a.union(r)));
        // Three characters, 0.6 being their usual width.
        let around = 3.0 * 0.6 * self.style.size;
        let left = (area.x() - around).max(0.0);
        let right = (area.max_x() + around).min(self.width.unwrap_or(f32::INFINITY));
        Rect::new(left, area.y(), right - left, area.height())
    }

    /// A secure field: dots, one per character; cursor and selection found again by their rank.
    fn secure_view(&mut self, ts: &mut TextSystem, height: f32) -> EditView {
        let text = self.text();
        let count = text.chars().count();
        let shown: String = std::iter::repeat_n(BULLET, count).collect();
        let mut layout = ts.layout(&shown, &self.style, None);
        let bullet = ts.layout(&BULLET.to_string(), &self.style, None).size.width;
        let rank = |byte: usize| text[..byte.min(text.len())].chars().count() as f32;
        let sel = self.selection();
        let x0 = rank(sel.start) * bullet;
        let x1 = rank(sel.end) * bullet;
        let focus = self.focus.index;
        let cursor = Rect::new(rank(focus) * bullet, 0.0, 1.5, height);
        layout.size = Size::new(layout.size.width, height);
        EditView {
            layout: Rc::new(layout),
            empty: count == 0,
            cursor: self.cursor_shown.then_some(cursor),
            selection: if sel.is_empty() {
                Vec::new()
            } else {
                vec![Rect::new(x0, 0.0, x1 - x0, height)]
            },
            compose: None,
            ime_area: cursor,
            warnings: vec![],
            misspelled: vec![],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn buffer(secure: bool) -> (TextSystem, EditBuffer) {
        (TextSystem::new(), EditBuffer::new(TextStyle::default(), secure))
    }

    #[test]
    fn write_erase_and_move() {
        let (mut ts, mut b) = buffer(false);
        b.apply(&mut ts, EditOp::Insert("bonjour monde"));
        assert_eq!(b.text(), "bonjour monde");
        b.apply(&mut ts, EditOp::Backspace);
        assert_eq!(b.text(), "bonjour mond");
        b.apply(
            &mut ts,
            EditOp::Left {
                select: false,
                word: true,
            },
        );
        b.apply(&mut ts, EditOp::Insert("le "));
        assert_eq!(b.text(), "bonjour le mond");
        b.apply(&mut ts, EditOp::Home { select: false });
        b.apply(
            &mut ts,
            EditOp::Right {
                select: true,
                word: true,
            },
        );
        assert_eq!(b.selected_text().as_deref(), Some("bonjour"));
        b.apply(&mut ts, EditOp::Insert("salut"));
        assert_eq!(b.text(), "salut le mond");
        b.apply(&mut ts, EditOp::SelectAll);
        b.apply(&mut ts, EditOp::Delete);
        assert_eq!(b.text(), "");
    }

    #[test]
    fn composition() {
        let (mut ts, mut b) = buffer(false);
        b.apply(&mut ts, EditOp::Insert("a"));
        b.apply(
            &mut ts,
            EditOp::Compose {
                text: "に",
                cursor: None,
            },
        );
        assert!(b.is_composing());
        // The composition is not in the text yet.
        assert_eq!(b.text(), "a");
        assert!(b.view(&mut ts).compose.is_some());
        b.apply(&mut ts, EditOp::FinishCompose);
        assert_eq!(b.text(), "aに");
    }

    #[test]
    fn the_view_follows_the_cursor() {
        let (mut ts, mut b) = buffer(false);
        b.apply(&mut ts, EditOp::Insert("abc"));
        let v = b.view(&mut ts);
        let fin = v.cursor.expect("curseur").x();
        b.apply(&mut ts, EditOp::Home { select: false });
        let debut = b.view(&mut ts).cursor.expect("curseur").x();
        assert!(fin > debut + 10.0, "{debut} {fin}");
        assert!(!v.layout.runs.is_empty());
    }

    #[test]
    fn several_lines() {
        let (mut ts, mut b) = buffer(false);
        b.set_width(Some(120.0));
        b.apply(
            &mut ts,
            EditOp::Insert("une\ndeux trois quatre cinq six sept huit"),
        );
        let v = b.view(&mut ts);
        // The line break and the width cut the text into several lines.
        assert!(v.layout.line_count >= 3, "{} lignes", v.layout.line_count);
        let bas = v.cursor.expect("curseur").y();
        b.apply(&mut ts, EditOp::Up { select: false });
        let haut = b.view(&mut ts).cursor.expect("curseur").y();
        assert!(haut < bas, "{haut} {bas}");
        b.apply(&mut ts, EditOp::Home { select: false });
        b.apply(&mut ts, EditOp::LineEnd { select: true });
        assert_eq!(b.selected_text().as_deref(), Some("une"));
        b.apply(&mut ts, EditOp::Down { select: false });
        b.apply(&mut ts, EditOp::LineStart { select: false });
        b.apply(&mut ts, EditOp::Insert("> "));
        assert!(b.text().starts_with("une\n> deux"), "{:?}", b.text());
    }

    #[test]
    fn a_word_too_long_is_broken() {
        let (mut ts, mut b) = buffer(false);
        b.set_width(Some(120.0));
        b.apply(&mut ts, EditOp::Insert(&"abcdefghij".repeat(7)));
        let v = b.view(&mut ts);
        assert!(v.layout.line_count >= 3, "{} lignes", v.layout.line_count);
        assert!(v.layout.size.width <= 121.0, "{}", v.layout.size.width);
    }

    #[test]
    fn colored_text_stays_under_its_selection() {
        // A code editor: the text drawn is the colored layout, the selection comes from the editor's own
        // layout. Both must put every line at the same place, however many lines there are.
        let mut ts = TextSystem::new();
        let style = TextStyle {
            size: 13.0,
            ..TextStyle::default()
        };
        let mut b = EditBuffer::new(style, false);
        b.set_width(Some(600.0));
        let text: String = (0..80).map(|i| format!("    clics += {i} // line\n")).collect();
        b.apply(&mut ts, EditOp::Insert(&text));
        b.set_colors(Some(vec![(0..text.len(), Color::Black)]));
        let last = text.trim_end().rfind('\n').expect("lines") + 1;
        let start = last + 4;
        b.apply(
            &mut ts,
            EditOp::Select {
                start,
                end: text.trim_end().len(),
            },
        );
        let v = b.view(&mut ts);
        let sel = v.selection.first().copied().expect("selection");
        // The last glyph drawn is on the last line, in its selected part.
        let g = v
            .layout
            .runs
            .iter()
            .flat_map(|r| r.glyphs.iter())
            .max_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)))
            .copied()
            .expect("glyphs");
        assert!(
            g.y > sel.y() && g.y <= sel.max_y(),
            "baseline {} outside the selection {}..{}",
            g.y,
            sel.y(),
            sel.max_y()
        );
        // The selection starts on a glyph of that line (the first selected character).
        let starts = v
            .layout
            .runs
            .iter()
            .flat_map(|r| r.glyphs.iter())
            .filter(|q| (q.y - g.y).abs() < 0.5)
            .any(|q| (q.x - sel.x()).abs() < 0.5);
        assert!(starts, "no glyph where the selection starts ({})", sel.x());
    }

    #[test]
    fn moving_the_caret_lays_nothing_out_again() {
        let (mut ts, mut b) = buffer(false);
        b.set_width(Some(300.0));
        let text: String = (0..200).map(|i| format!("let x{i} = {i}\n")).collect();
        b.apply(&mut ts, EditOp::Insert(&text));
        b.set_colors(Some(vec![(0..3, Color::Black)]));
        let first = b.view(&mut ts);
        let layouts = b.layouts;
        // The same width again, the caret moved: the same layout, shared.
        b.set_width(Some(300.0));
        b.apply(&mut ts, EditOp::Home { select: false });
        let second = b.view(&mut ts);
        assert_eq!(b.layouts, layouts);
        assert!(Rc::ptr_eq(&first.layout, &second.layout));
        assert_ne!(first.cursor, second.cursor);
        // A change of the text lays it out again.
        b.apply(&mut ts, EditOp::Insert("a"));
        let third = b.view(&mut ts);
        assert!(b.layouts > layouts);
        assert!(!Rc::ptr_eq(&second.layout, &third.layout));
    }

    #[test]
    fn colored_glyphs_are_the_plain_glyphs() {
        let (mut ts, mut b) = buffer(false);
        b.set_width(Some(200.0));
        b.apply(
            &mut ts,
            EditOp::Insert("Text(\"Hello\")\n    .padding()  // a long comment that wraps"),
        );
        let plain = b.view(&mut ts).layout;
        let red = Color::rgb(1.0, 0.0, 0.0);
        b.set_colors(Some(vec![(0..4, red), (5..12, Color::Black)]));
        let colored = b.view(&mut ts).layout;
        let glyphs = |l: &TextLayout| {
            l.runs
                .iter()
                .flat_map(|r| r.glyphs.iter().map(|g| (g.id, g.x, g.y)))
                .collect::<Vec<_>>()
        };
        assert_eq!(glyphs(&plain), glyphs(&colored));
        assert_eq!(colored.runs[0].color, red);
        assert!(colored.runs.len() > plain.runs.len());
        assert_eq!(plain.size, colored.size);
    }

    #[test]
    fn only_the_rows_in_view_get_glyphs() {
        let (mut ts, mut b) = buffer(false);
        b.set_width(Some(400.0));
        let text: String = (0..2000).map(|i| format!("line {i}\n")).collect();
        b.apply(&mut ts, EditOp::Insert(&text));
        let all = b.view(&mut ts);
        b.set_visible(Some((5000.0, 5600.0)));
        let some = b.view(&mut ts);
        let count = |v: &EditView| v.layout.runs.iter().map(|r| r.glyphs.len()).sum::<usize>();
        assert!(
            count(&some) > 0 && count(&some) < count(&all) / 4,
            "{} of {}",
            count(&some),
            count(&all)
        );
        // The rows in view have their glyphs, at the same places; the size is the whole text's.
        let ys: Vec<f32> = some.layout.runs.iter().map(|r| r.baseline).collect();
        assert!(ys.iter().any(|&y| y > 5000.0 && y < 5600.0));
        assert_eq!(all.layout.size, some.layout.size);
        assert!(!some.empty);
        // Scrolling a little keeps them.
        b.set_visible(Some((5010.0, 5610.0)));
        assert!(Rc::ptr_eq(&some.layout, &b.view(&mut ts).layout));
    }

    #[test]
    fn a_secure_field() {
        let (mut ts, mut b) = buffer(true);
        b.apply(&mut ts, EditOp::Insert("mot2passe"));
        assert_eq!(b.text(), "mot2passe");
        assert_eq!(b.selected_text(), None);
        let v = b.view(&mut ts);
        assert!(v.cursor.expect("curseur").x() > 0.0);
        // A click at the start puts the cursor at the start of the real text.
        b.apply(&mut ts, EditOp::MoveTo(Point::new(0.0, 5.0)));
        assert_eq!(b.selection(), 0..0);
    }
}

//! Changing an [`AttributedString`]: reading the attributes of a range, replacing text, adding styles.

use std::ops::Range;

use super::{AttributedString, TextAttributes};

impl TextAttributes {
    /// The attributes of `over` on top of these.
    pub fn merged(&self, over: &TextAttributes) -> TextAttributes {
        TextAttributes {
            font: over.font.or(self.font),
            weight: over.weight.or(self.weight),
            italic: over.italic.or(self.italic),
            monospaced: over.monospaced.or(self.monospaced),
            color: over.color.clone().or_else(|| self.color.clone()),
            tracking: over.tracking.or(self.tracking),
            baseline_offset: over.baseline_offset.or(self.baseline_offset),
            underline: over.underline.or(self.underline),
            strikethrough: over.strikethrough.or(self.strikethrough),
            link: over.link.clone().or_else(|| self.link.clone()),
        }
    }

    /// A weight of bold or more.
    pub fn is_bold(&self) -> bool {
        self.weight.is_some_and(|w| w.0 >= veka_text::Weight::Bold.0)
    }

    pub fn is_italic(&self) -> bool {
        self.italic == Some(true)
    }

    pub fn is_underlined(&self) -> bool {
        matches!(self.underline, Some(Some(_)))
    }

    pub fn is_struck(&self) -> bool {
        matches!(self.strikethrough, Some(Some(_)))
    }
}

impl AttributedString {
    /// The runs without overlaps, in order, neighbors with the same attributes joined; the text without
    /// attributes is left out.
    pub fn flattened(&self) -> Vec<(Range<usize>, TextAttributes)> {
        let len = self.text.len();
        let valid = |i: usize| {
            let mut i = i.min(len);
            while !self.text.is_char_boundary(i) {
                i -= 1;
            }
            i
        };
        let mut bounds: Vec<usize> = self
            .runs
            .iter()
            .flat_map(|(r, _)| [valid(r.start), valid(r.end)])
            .collect();
        bounds.sort_unstable();
        bounds.dedup();
        let mut out: Vec<(Range<usize>, TextAttributes)> = Vec::new();
        for w in bounds.windows(2) {
            let (start, end) = (w[0], w[1]);
            let attributes = self
                .runs
                .iter()
                .filter(|(r, _)| r.start <= start && r.end >= end)
                .fold(TextAttributes::default(), |all, (_, a)| all.merged(a));
            if attributes == TextAttributes::default() {
                continue;
            }
            match out.last_mut() {
                Some((r, a)) if r.end == start && *a == attributes => r.end = end,
                _ => out.push((start..end, attributes)),
            }
        }
        out
    }

    /// The attributes of the character at byte `index`.
    pub fn attributes_at(&self, index: usize) -> TextAttributes {
        self.runs
            .iter()
            .filter(|(r, _)| r.contains(&index))
            .fold(TextAttributes::default(), |all, (_, a)| all.merged(a))
    }

    /// The attributes that typing at `index` takes: those of the character before (of the one after at
    /// the start of the text). A link does not grow when one types after it.
    pub fn typing_attributes(&self, index: usize) -> TextAttributes {
        let before = self.text.get(..index).and_then(|t| t.char_indices().last());
        let Some((i, _)) = before else {
            let mut a = self.attributes_at(0);
            a.link = None;
            return a;
        };
        let mut a = self.attributes_at(i);
        if a.link.is_some() && self.attributes_at(index).link != a.link {
            a.link = None;
        }
        a
    }

    /// Replaces the bytes of `range` by `with`, which takes `attributes`.
    pub fn replace_range(&mut self, range: Range<usize>, with: &str, attributes: &TextAttributes) {
        let (start, end) = (range.start.min(self.text.len()), range.end.min(self.text.len()));
        if !self.text.is_char_boundary(start) || !self.text.is_char_boundary(end) || start > end {
            return;
        }
        let mut runs = Vec::new();
        for (r, a) in self.flattened() {
            if r.start < start {
                runs.push((r.start..r.end.min(start), a.clone()));
            }
            if r.end > end {
                let from = r.start.max(end);
                runs.push((
                    from - end + start + with.len()..r.end - end + start + with.len(),
                    a,
                ));
            }
        }
        if !with.is_empty() && *attributes != TextAttributes::default() {
            runs.push((start..start + with.len(), attributes.clone()));
        }
        runs.sort_by_key(|(r, _)| r.start);
        self.text.replace_range(start..end, with);
        self.runs = runs;
        self.runs = self.flattened();
    }

    /// The text of `range` with its attributes.
    pub fn substring(&self, range: Range<usize>) -> AttributedString {
        let Some(text) = self.text.get(range.clone()) else {
            return AttributedString::default();
        };
        let runs = self
            .flattened()
            .into_iter()
            .filter(|(r, _)| r.start < range.end && r.end > range.start)
            .map(|(r, a)| {
                (
                    r.start.max(range.start) - range.start..r.end.min(range.end) - range.start,
                    a,
                )
            })
            .collect();
        AttributedString {
            text: text.to_owned(),
            runs,
        }
    }

    /// Replaces the bytes of `range` by `other`, with its attributes.
    pub fn replace_with(&mut self, range: Range<usize>, other: &AttributedString) {
        let start = range.start.min(self.text.len());
        self.replace_range(range, &other.text, &TextAttributes::default());
        for (r, a) in &other.runs {
            self.runs.push((r.start + start..r.end + start, a.clone()));
        }
        self.runs = self.flattened();
    }

    /// Changes the attributes of every character of `range` with `change`.
    pub fn update_attributes(&mut self, range: Range<usize>, change: impl Fn(&mut TextAttributes)) {
        let mut piece = self.substring(range.clone());
        if piece.text.is_empty() {
            return;
        }
        // The stretches without attributes are changed too.
        let mut runs = Vec::new();
        let mut at = 0;
        for (r, mut a) in piece.runs.clone() {
            if r.start > at {
                let mut plain = TextAttributes::default();
                change(&mut plain);
                runs.push((at..r.start, plain));
            }
            at = r.end;
            change(&mut a);
            runs.push((r, a));
        }
        if at < piece.text.len() {
            let mut plain = TextAttributes::default();
            change(&mut plain);
            runs.push((at..piece.text.len(), plain));
        }
        piece.runs = runs;
        self.replace_with(range, &piece);
    }

    /// Whether every character of `range` has attributes that pass `test` (false when empty).
    pub fn all(&self, range: Range<usize>, test: impl Fn(&TextAttributes) -> bool) -> bool {
        let Some(text) = self.text.get(range.clone()) else {
            return false;
        };
        !text.is_empty()
            && text
                .char_indices()
                .all(|(i, _)| test(&self.attributes_at(range.start + i)))
    }
}

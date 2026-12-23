//! Rich Text Format, what other apps understand on the clipboard: bold, italic, underline,
//! strikethrough, color, size, monospace and links.

use std::fmt::Write;
use std::sync::Arc;

use veka_colora::Paint;
use veka_foundation::Color;

use super::{AttributedString, TextAttributes};
use crate::env::Font;

/// The size RTF is read and written around: a text of this size takes no font of its own.
const BODY_SIZE: f32 = 12.0;

fn solid(paint: &Option<Paint>) -> Option<Color> {
    match paint {
        Some(Paint::Solid(c)) => Some(*c),
        _ => None,
    }
}

fn byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn escape(text: &str, out: &mut String) {
    for c in text.chars() {
        match c {
            '\\' | '{' | '}' => {
                out.push('\\');
                out.push(c);
            }
            '\n' => out.push_str("\\par\n"),
            '\t' => out.push_str("\\tab "),
            c if c.is_ascii() => out.push(c),
            c => {
                let mut units = [0u16; 2];
                for u in c.encode_utf16(&mut units) {
                    let _ = write!(out, "\\u{}?", *u as i16);
                }
            }
        }
    }
}

impl AttributedString {
    /// The text as an RTF document.
    pub fn to_rtf(&self) -> String {
        let mut colors: Vec<[u8; 3]> = Vec::new();
        let mut body = String::new();
        let mut at = 0;
        for (r, a) in self.flattened() {
            escape(&self.text[at..r.start], &mut body);
            at = r.end;
            let mut words = String::new();
            if a.is_bold() {
                words.push_str("\\b");
            }
            if a.is_italic() {
                words.push_str("\\i");
            }
            if a.is_underlined() {
                words.push_str("\\ul");
            }
            if a.is_struck() {
                words.push_str("\\strike");
            }
            if a.monospaced == Some(true) {
                words.push_str("\\f1");
            }
            if let Some(Font::System { size, .. } | Font::Custom { size, .. }) = a.font {
                let _ = write!(words, "\\fs{}", (size * 2.0).round() as u32);
            }
            if let Some(c) = solid(&a.color) {
                let rgb = [byte(c.r), byte(c.g), byte(c.b)];
                let i = colors.iter().position(|x| *x == rgb).unwrap_or_else(|| {
                    colors.push(rgb);
                    colors.len() - 1
                });
                let _ = write!(words, "\\cf{}", i + 1);
            }
            let mut piece = String::new();
            escape(&self.text[r], &mut piece);
            let styled = if words.is_empty() {
                piece
            } else {
                format!("{{{words} {piece}}}")
            };
            match &a.link {
                Some(url) => {
                    let mut address = String::new();
                    escape(url, &mut address);
                    let _ = write!(
                        body,
                        "{{\\field{{\\*\\fldinst HYPERLINK \"{address}\"}}{{\\fldrslt {styled}}}}}"
                    );
                }
                None => body.push_str(&styled),
            }
        }
        escape(&self.text[at..], &mut body);
        let mut table = String::from("{\\colortbl;");
        for [r, g, b] in colors {
            let _ = write!(table, "\\red{r}\\green{g}\\blue{b};");
        }
        table.push('}');
        format!(
            "{{\\rtf1\\ansi\\uc1{{\\fonttbl{{\\f0\\fswiss Helvetica;}}{{\\f1\\fmodern Courier;}}}}{table}\\fs{} {body}}}",
            (BODY_SIZE * 2.0) as u32
        )
    }

    /// Reads an RTF document; `None` when it is not one. Styles the editor has no use for are skipped.
    pub fn from_rtf(rtf: &str) -> Option<AttributedString> {
        rtf.starts_with("{\\rtf").then(|| Reader::default().read(rtf))
    }
}

/// What a group of the document is.
#[derive(Clone, Copy, Default, PartialEq)]
enum Destination {
    #[default]
    Text,
    Skipped,
    Colors,
    Fonts,
    /// The instruction of a field (the address of a link).
    Instruction,
}

#[derive(Clone, Default)]
struct State {
    attributes: TextAttributes,
    destination: Destination,
    /// Characters that stand for a `\u` in readers without Unicode.
    skip: usize,
    link: Option<Arc<str>>,
}

#[derive(Default)]
struct Reader {
    out: AttributedString,
    colors: Vec<Option<Color>>,
    color: [Option<u8>; 3],
    /// The numbers of the fixed-width fonts.
    fixed: Vec<i32>,
    font: i32,
    instruction: String,
    link: Option<Arc<str>>,
    /// Halves of a surrogate pair.
    high: Option<u16>,
}

impl Reader {
    fn read(mut self, rtf: &str) -> AttributedString {
        let mut stack: Vec<State> = Vec::new();
        let mut state = State {
            skip: 1,
            ..Default::default()
        };
        let mut pending_skip = 0;
        let mut chars = rtf.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '{' => stack.push(state.clone()),
                '}' => {
                    if state.destination == Destination::Instruction {
                        let url = self.instruction.split('"').nth(1).map(Arc::from);
                        if url.is_some() {
                            self.link = url;
                        }
                        self.instruction.clear();
                    }
                    let had = state.link.clone();
                    state = stack.pop().unwrap_or_default();
                    // The field is over: so is its link.
                    if had.is_some() && state.link.is_none() {
                        self.link = None;
                    }
                }
                '\\' => {
                    let Some(&next) = chars.peek() else { break };
                    if !next.is_ascii_alphabetic() {
                        chars.next();
                        match next {
                            '*' => {
                                if state.destination == Destination::Text {
                                    state.destination = Destination::Skipped;
                                }
                            }
                            '\'' => {
                                let hex: String =
                                    [chars.next(), chars.next()].into_iter().flatten().collect();
                                if pending_skip > 0 {
                                    pending_skip -= 1;
                                } else if let Ok(b) = u8::from_str_radix(&hex, 16) {
                                    self.text(&mut state, cp1252(b));
                                }
                            }
                            '~' => self.text(&mut state, '\u{a0}'),
                            '\n' | '\r' => self.text(&mut state, '\n'),
                            other => self.text(&mut state, other),
                        }
                        continue;
                    }
                    let mut word = String::new();
                    while let Some(&l) = chars.peek().filter(|l| l.is_ascii_alphabetic()) {
                        word.push(l);
                        chars.next();
                    }
                    let mut number = String::new();
                    while let Some(&d) = chars
                        .peek()
                        .filter(|d| d.is_ascii_digit() || (**d == '-' && number.is_empty()))
                    {
                        number.push(d);
                        chars.next();
                    }
                    let n: Option<i32> = number.parse().ok();
                    if chars.peek() == Some(&' ') {
                        chars.next();
                    }
                    if word == "u" {
                        self.unicode(&mut state, n.unwrap_or(0) as u16);
                        pending_skip = state.skip;
                        continue;
                    }
                    self.word(&mut state, &word, n);
                }
                '\r' | '\n' => {}
                other => {
                    if pending_skip > 0 {
                        pending_skip -= 1;
                    } else {
                        self.text(&mut state, other);
                    }
                }
            }
        }
        self.out.runs = self.out.flattened();
        self.out
    }

    fn word(&mut self, state: &mut State, word: &str, n: Option<i32>) {
        let on = n != Some(0);
        let a = &mut state.attributes;
        match word {
            "fonttbl" => state.destination = Destination::Fonts,
            "colortbl" => state.destination = Destination::Colors,
            "fldinst" => state.destination = Destination::Instruction,
            "stylesheet" | "info" | "pict" | "header" | "footer" | "object" => {
                state.destination = Destination::Skipped;
            }
            // The result of a field is text, even after the `\*` of its instruction.
            "fldrslt" => {
                state.destination = Destination::Text;
                state.link = self.link.clone();
            }
            "b" => a.weight = on.then_some(veka_text::Weight::Bold),
            "i" => a.italic = on.then_some(true),
            "ul" => a.underline = on.then_some(Some(Default::default())),
            "ulnone" => a.underline = None,
            "strike" => a.strikethrough = on.then_some(Some(Default::default())),
            "plain" => *a = TextAttributes::default(),
            "f" => {
                let f = n.unwrap_or(0);
                if state.destination == Destination::Fonts {
                    self.font = f;
                } else {
                    a.monospaced = self.fixed.contains(&f).then_some(true);
                }
            }
            "fmodern" if state.destination == Destination::Fonts => self.fixed.push(self.font),
            "fs" => {
                let size = n.map_or(BODY_SIZE, |v| v as f32 / 2.0);
                a.font = (size != BODY_SIZE).then_some(Font::System {
                    size,
                    weight: veka_text::Weight::Regular,
                });
            }
            "cf" => {
                a.color = self
                    .colors
                    .get(n.unwrap_or(0).max(0) as usize)
                    .copied()
                    .flatten()
                    // Black is the text's own color (dark mode must still work).
                    .filter(|c| byte(c.r) != 0 || byte(c.g) != 0 || byte(c.b) != 0)
                    .map(Paint::Solid);
            }
            "red" => self.color[0] = n.map(|v| v as u8),
            "green" => self.color[1] = n.map(|v| v as u8),
            "blue" => self.color[2] = n.map(|v| v as u8),
            "par" | "line" => self.text(state, '\n'),
            "tab" => self.text(state, '\t'),
            "uc" => state.skip = n.unwrap_or(1).max(0) as usize,
            "emdash" => self.text(state, '—'),
            "endash" => self.text(state, '–'),
            "lquote" => self.text(state, '‘'),
            "rquote" => self.text(state, '’'),
            "ldblquote" => self.text(state, '“'),
            "rdblquote" => self.text(state, '”'),
            "bullet" => self.text(state, '•'),
            _ => {}
        }
    }

    fn unicode(&mut self, state: &mut State, unit: u16) {
        if (0xD800..0xDC00).contains(&unit) {
            self.high = Some(unit);
            return;
        }
        let units = match self.high.take() {
            Some(h) => vec![h, unit],
            None => vec![unit],
        };
        for c in char::decode_utf16(units).flatten() {
            self.text(state, c);
        }
    }

    fn text(&mut self, state: &mut State, c: char) {
        match state.destination {
            Destination::Text => {
                let mut a = state.attributes.clone();
                a.link = state.link.clone();
                let mut buf = [0; 4];
                self.out.push(c.encode_utf8(&mut buf), a);
            }
            Destination::Colors if c == ';' => {
                let [r, g, b] = std::mem::take(&mut self.color);
                self.colors
                    .push((r.is_some() || g.is_some() || b.is_some()).then(|| {
                        let f = |v: Option<u8>| f32::from(v.unwrap_or(0)) / 255.0;
                        Color::rgb(f(r), f(g), f(b))
                    }));
            }
            Destination::Instruction => self.instruction.push(c),
            _ => {}
        }
    }
}

/// The characters of Windows-1252, what `\'hh` writes.
fn cp1252(b: u8) -> char {
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}',
        '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
    ];
    match b {
        0x80..=0x9F => HIGH[usize::from(b - 0x80)],
        _ => char::from(b),
    }
}

//! Writing an [`AttributedString`] as Markdown, which [`AttributedString::markdown`] reads back.

use super::{AttributedString, TextAttributes};

/// The styles Markdown knows, outermost first.
#[derive(Clone, PartialEq)]
enum Mark {
    Link(std::sync::Arc<str>),
    Bold,
    Italic,
    Strike,
}

impl Mark {
    fn open(&self) -> &'static str {
        match self {
            Mark::Link(_) => "[",
            Mark::Bold => "**",
            Mark::Italic => "_",
            Mark::Strike => "~~",
        }
    }

    fn close(&self) -> String {
        match self {
            Mark::Link(url) => format!("]({url})"),
            other => other.open().to_owned(),
        }
    }
}

fn marks(a: &TextAttributes) -> Vec<Mark> {
    let mut m = Vec::new();
    if let Some(url) = &a.link {
        m.push(Mark::Link(url.clone()));
    }
    if a.is_bold() {
        m.push(Mark::Bold);
    }
    if a.is_italic() {
        m.push(Mark::Italic);
    }
    if a.is_struck() {
        m.push(Mark::Strike);
    }
    m
}

fn escape(text: &str, out: &mut String) {
    for c in text.chars() {
        if matches!(c, '\\' | '*' | '_' | '~' | '`' | '[' | ']') {
            out.push('\\');
        }
        out.push(c);
    }
}

impl AttributedString {
    /// The text as inline Markdown: bold, italic, strikethrough, code and links. What Markdown cannot say
    /// (colors, sizes, fonts, underlines) is left out.
    pub fn to_markdown(&self) -> String {
        // Every stretch of the text, styled or not.
        let mut pieces = Vec::new();
        let mut at = 0;
        for (r, a) in self.flattened() {
            if r.start > at {
                pieces.push((&self.text[at..r.start], TextAttributes::default()));
            }
            at = r.end;
            pieces.push((&self.text[r], a));
        }
        if at < self.text.len() {
            pieces.push((&self.text[at..], TextAttributes::default()));
        }
        let mut out = String::new();
        let mut open: Vec<Mark> = Vec::new();
        let mut spaces = "";
        for (text, a) in pieces {
            // Delimiters must touch the words: the spaces around stay outside.
            let inner = text.trim_start();
            let lead = &text[..text.len() - inner.len()];
            let core = inner.trim_end();
            let trail = &inner[core.len()..];
            if core.is_empty() {
                // Only spaces: they wait for the next word.
                out.push_str("");
                if spaces.is_empty() {
                    spaces = text;
                } else {
                    let joined = out.len();
                    out.insert_str(joined, spaces);
                    spaces = text;
                }
                continue;
            }
            let wanted = marks(&a);
            let kept = open.iter().zip(&wanted).take_while(|(x, y)| x == y).count();
            while open.len() > kept {
                if let Some(m) = open.pop() {
                    out.push_str(&m.close());
                }
            }
            out.push_str(spaces);
            out.push_str(lead);
            for m in &wanted[kept..] {
                out.push_str(m.open());
                open.push(m.clone());
            }
            if a.monospaced == Some(true) && !core.contains('`') {
                out.push('`');
                out.push_str(core);
                out.push('`');
            } else {
                escape(core, &mut out);
            }
            spaces = trail;
        }
        while let Some(m) = open.pop() {
            out.push_str(&m.close());
        }
        out.push_str(spaces);
        out
    }
}

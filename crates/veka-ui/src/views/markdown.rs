//! `MarkdownView`: a page of Markdown, for documentation, release notes or a help screen: headings,
//! paragraphs, lists and task lists, code blocks with a Copy button (adjacent ```` ```lang tab ````
//! blocks become tabs), tables, callouts (`> [!NOTE]`) and rules. Links in the text call
//! [`on_open_url`](crate::Element::on_open_url), so that an app can open its own pages.
//!
//! ```
//! # use veka_ui::prelude::*;
//! # fn page() -> impl View {
//! ScrollView![MarkdownView("# Title\n\nA **bold** word.").padding(24)]
//! # }
//! ```

use std::iter::Peekable;
use std::rc::Rc;

use pulldown_cmark::{BlockQuoteKind, CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};
use veka_colora::{Paint, Token};

use crate::element::{Element, View};
use crate::env::Font;
use crate::{Alignment, Axis, State, Weight, component};

use super::layout_modifiers::Alignment2D;
use super::rich_text::{AttributedString, TextAttributes};
use super::{AccessibilityHeadingLevel, ButtonStyle, CodeSyntax, PickerStyle, ScrollAxes};

/// A block of a page.
#[derive(Clone, Debug, PartialEq)]
enum Block {
    Heading(u8, AttributedString),
    Paragraph(AttributedString),
    /// `tabbed`: written with `tab`, so that the next such block joins it.
    Code {
        samples: Vec<Sample>,
        tabbed: bool,
    },
    List {
        start: Option<u64>,
        items: Vec<Item>,
    },
    Quote {
        callout: Option<Callout>,
        blocks: Vec<Block>,
    },
    Table {
        head: Vec<AttributedString>,
        rows: Vec<Vec<AttributedString>>,
    },
    Rule,
}

#[derive(Clone, Debug, PartialEq)]
struct Item {
    /// `- [ ]` and `- [x]`.
    task: Option<bool>,
    blocks: Vec<Block>,
}

#[derive(Clone, Debug, PartialEq)]
struct Sample {
    language: String,
    code: String,
}

/// `> [!NOTE]` and the others, as on GitHub.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Callout {
    Note,
    Tip,
    Important,
    Warning,
    Caution,
}

impl Callout {
    fn title(self) -> &'static str {
        match self {
            Callout::Note => "Note",
            Callout::Tip => "Tip",
            Callout::Important => "Important",
            Callout::Warning => "Warning",
            Callout::Caution => "Caution",
        }
    }

    fn symbol(self) -> &'static str {
        match self {
            Callout::Note => "info.circle",
            Callout::Tip => "lightbulb",
            Callout::Important => "exclamationmark.bubble",
            Callout::Warning => "exclamationmark.triangle",
            Callout::Caution => "exclamationmark.octagon",
        }
    }

    fn color(self) -> Token {
        match self {
            Callout::Note => Token::Tint,
            Callout::Tip => Token::Success,
            Callout::Important => Token::Purple,
            Callout::Warning => Token::Warning,
            Callout::Caution => Token::Danger,
        }
    }
}

struct Reader<'a> {
    events: Peekable<std::vec::IntoIter<Event<'a>>>,
}

fn is_inline(event: &Event<'_>) -> bool {
    matches!(
        event,
        Event::Text(_)
            | Event::Code(_)
            | Event::SoftBreak
            | Event::HardBreak
            | Event::InlineHtml(_)
            | Event::Start(
                Tag::Emphasis | Tag::Strong | Tag::Strikethrough | Tag::Link { .. } | Tag::Image { .. }
            )
    )
}

fn parse(source: &str) -> Vec<Block> {
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_GFM;
    let events: Vec<Event<'_>> = Parser::new_ext(source, options).collect();
    let mut reader = Reader {
        events: events.into_iter().peekable(),
    };
    reader.blocks()
}

impl Reader<'_> {
    /// The blocks of a container, up to (and past) its end.
    fn blocks(&mut self) -> Vec<Block> {
        let mut blocks = Vec::new();
        loop {
            // The text of a tight list item comes without a paragraph around it.
            if self.events.peek().is_some_and(is_inline) {
                let text = self.inline_run();
                blocks.push(Block::Paragraph(text));
                continue;
            }
            let Some(event) = self.events.next() else {
                break;
            };
            match event {
                Event::End(_) => break,
                Event::Rule => blocks.push(Block::Rule),
                Event::Start(tag) => self.block(tag, &mut blocks),
                _ => {}
            }
        }
        blocks
    }

    fn block(&mut self, tag: Tag<'_>, blocks: &mut Vec<Block>) {
        match tag {
            Tag::Paragraph => {
                let text = self.inline_run();
                self.events.next();
                blocks.push(Block::Paragraph(text));
            }
            Tag::Heading { level, .. } => {
                let text = self.inline_run();
                self.events.next();
                let level = match level {
                    HeadingLevel::H1 => 1,
                    HeadingLevel::H2 => 2,
                    HeadingLevel::H3 => 3,
                    _ => 4,
                };
                blocks.push(Block::Heading(level, text));
            }
            Tag::CodeBlock(kind) => {
                let info = match &kind {
                    CodeBlockKind::Fenced(info) => info.to_string(),
                    CodeBlockKind::Indented => String::new(),
                };
                let mut words = info.split_whitespace();
                let language = words.next().unwrap_or_default().to_string();
                let tabbed = words.any(|w| w == "tab");
                let mut code = String::new();
                for event in self.events.by_ref() {
                    match event {
                        Event::Text(t) => code.push_str(&t),
                        Event::End(_) => break,
                        _ => {}
                    }
                }
                code.truncate(code.trim_end_matches('\n').len());
                let sample = Sample { language, code };
                match blocks.last_mut() {
                    Some(Block::Code {
                        samples,
                        tabbed: true,
                    }) if tabbed => samples.push(sample),
                    _ => blocks.push(Block::Code {
                        samples: vec![sample],
                        tabbed,
                    }),
                }
            }
            Tag::List(start) => {
                let mut items = Vec::new();
                while let Some(Event::Start(Tag::Item)) = self.events.peek() {
                    self.events.next();
                    // A task marker is inside the paragraph of a loose list.
                    let loose = matches!(self.events.peek(), Some(Event::Start(Tag::Paragraph)));
                    let mut task = None;
                    if let Some(Event::TaskListMarker(done)) = self.events.peek() {
                        task = Some(*done);
                        self.events.next();
                    }
                    let mut blocks = Vec::new();
                    if loose {
                        self.events.next();
                        if let Some(Event::TaskListMarker(done)) = self.events.peek() {
                            task = Some(*done);
                            self.events.next();
                        }
                        blocks.push(Block::Paragraph(self.inline_run()));
                        self.events.next();
                    }
                    blocks.extend(self.blocks());
                    items.push(Item { task, blocks });
                }
                // The end of the list.
                self.events.next();
                blocks.push(Block::List { start, items });
            }
            Tag::BlockQuote(kind) => {
                let callout = kind.map(|k| match k {
                    BlockQuoteKind::Note => Callout::Note,
                    BlockQuoteKind::Tip => Callout::Tip,
                    BlockQuoteKind::Important => Callout::Important,
                    BlockQuoteKind::Warning => Callout::Warning,
                    BlockQuoteKind::Caution => Callout::Caution,
                });
                let inner = self.blocks();
                blocks.push(Block::Quote {
                    callout,
                    blocks: inner,
                });
            }
            Tag::Table(_) => {
                let mut head = Vec::new();
                let mut rows = Vec::new();
                while let Some(event) = self.events.next() {
                    match event {
                        Event::Start(Tag::TableHead) => head = self.cells(),
                        Event::Start(Tag::TableRow) => rows.push(self.cells()),
                        Event::End(TagEnd::Table) => break,
                        _ => {}
                    }
                }
                blocks.push(Block::Table { head, rows });
            }
            // HTML and anything else: left out, with what is inside.
            _ => {
                let mut depth = 1;
                for event in self.events.by_ref() {
                    match event {
                        Event::Start(_) => depth += 1,
                        Event::End(_) => depth -= 1,
                        _ => {}
                    }
                    if depth == 0 {
                        break;
                    }
                }
            }
        }
    }

    /// The cells of a row of a table, up to (and past) its end.
    fn cells(&mut self) -> Vec<AttributedString> {
        let mut cells = Vec::new();
        while let Some(Event::Start(Tag::TableCell)) = self.events.next() {
            cells.push(self.inline_run());
            self.events.next();
        }
        cells
    }

    /// Text with its styles, up to the first event that is not inline (left to be read).
    fn inline_run(&mut self) -> AttributedString {
        let mut out = AttributedString::default();
        // The styles open around the text, the innermost last.
        let mut styles: Vec<TextAttributes> = Vec::new();
        loop {
            let ends_style = !styles.is_empty()
                && matches!(
                    self.events.peek(),
                    Some(Event::End(
                        TagEnd::Emphasis
                            | TagEnd::Strong
                            | TagEnd::Strikethrough
                            | TagEnd::Link
                            | TagEnd::Image
                    ))
                );
            if ends_style {
                styles.pop();
                self.events.next();
                continue;
            }
            if !self.events.peek().is_some_and(is_inline) {
                return out;
            }
            let style = styles.last().cloned().unwrap_or_default();
            match self.events.next() {
                Some(Event::Text(t)) => {
                    out.push(&*t, style);
                }
                Some(Event::Code(t)) => {
                    out.push(&*t, style.monospaced());
                }
                Some(Event::SoftBreak) => {
                    out.push(" ", style);
                }
                Some(Event::HardBreak) => {
                    out.push("\n", style);
                }
                Some(Event::InlineHtml(t)) if t.starts_with("<br") => {
                    out.push("\n", style);
                }
                Some(Event::Start(tag)) => styles.push(match tag {
                    Tag::Emphasis => style.italic(),
                    Tag::Strong => style.bold(),
                    Tag::Strikethrough => TextAttributes {
                        strikethrough: Some(Some(Default::default())),
                        ..style
                    },
                    Tag::Link { dest_url, .. } => style.link(&*dest_url),
                    // An image: its description.
                    _ => style,
                }),
                _ => {}
            }
        }
    }
}

/// The name of a language over its code.
fn language_name(language: &str) -> String {
    match language {
        "rust" => "Rust".into(),
        "vk" => ".vk".into(),
        "c" => "C".into(),
        "cpp" => "C++".into(),
        "csharp" => "C#".into(),
        "swift" => "Swift".into(),
        "sh" => "Terminal".into(),
        "powershell" => "PowerShell".into(),
        "json" => "JSON".into(),
        "toml" => "TOML".into(),
        "" | "text" => "Code".into(),
        other => other.into(),
    }
}

fn column(spacing: f32, children: Vec<Element>) -> Element {
    super::stack_aligned(Axis::Vertical, Alignment::Leading, spacing, children)
}

/// A row aligned at the top.
fn row(spacing: f32, children: Vec<Element>) -> Element {
    super::stack_aligned(Axis::Horizontal, Alignment::Leading, spacing, children)
}

/// The text of a page: a word longer than its line (a long name, code) goes on to the next line instead of
/// running over what is beside it, as in web pages of Markdown.
fn text(s: AttributedString) -> Element {
    super::Text(s).wrap(super::TextModifier::BreakLongWords)
}

fn views(blocks: &[Block]) -> Vec<Element> {
    blocks.iter().map(view).collect()
}

fn view(block: &Block) -> Element {
    match block {
        Block::Heading(level, s) => {
            let (font, accessibility) = match level {
                1 => (Font::LargeTitle, AccessibilityHeadingLevel::H1),
                2 => (Font::Title2, AccessibilityHeadingLevel::H2),
                3 => (Font::Title3, AccessibilityHeadingLevel::H3),
                _ => (Font::Headline, AccessibilityHeadingLevel::H4),
            };
            let heading = text(s.clone())
                .font(font)
                .font_weight(Weight::Bold)
                .accessibility_heading(accessibility);
            // Room above a section.
            if *level == 1 {
                heading
            } else {
                heading.padding_insets(crate::Insets::new(8.0, 0.0, 0.0, 0.0))
            }
        }
        Block::Paragraph(s) => text(s.clone()),
        Block::Code { samples, .. } => code(Rc::new(samples.clone())),
        Block::List { start, items } => {
            let lines = items
                .iter()
                .enumerate()
                .map(|(i, item)| {
                    let marker = match (item.task, start) {
                        (Some(done), _) => {
                            super::SymbolImage(if done { "checkmark.square" } else { "square" })
                                .accessibility_label(if done { "Done" } else { "To do" })
                        }
                        (None, Some(n)) => super::Text(format!("{}.", n + i as u64)),
                        (None, None) => super::Text("•"),
                    };
                    row(
                        6.0,
                        vec![
                            marker.frame_width(22).frame_alignment(Alignment2D::TOP_TRAILING),
                            column(6.0, views(&item.blocks)),
                        ],
                    )
                })
                .collect();
            column(6.0, lines)
        }
        Block::Quote {
            callout: Some(kind),
            blocks,
        } => {
            let title = row(
                6.0,
                vec![
                    super::SymbolImage(kind.symbol()),
                    super::Text(kind.title()).font(Font::Headline),
                ],
            )
            .foreground(kind.color());
            let mut inside = vec![title];
            inside.extend(views(blocks));
            column(8.0, inside)
                .frame_flex(crate::Flex::new().max(f32::INFINITY), crate::Flex::new())
                .frame_alignment(Alignment2D::LEADING)
                .padding(12)
                .background(Token::Fill)
                .corner_radius(super::corners::SMALL)
        }
        Block::Quote {
            callout: None,
            blocks,
        } => row(10.0, vec![column(8.0, views(blocks))])
            .padding_insets(crate::Insets::new(0.0, 0.0, 0.0, 14.0))
            .foreground(Paint::Token(Token::Foreground, crate::Hierarchy::Secondary)),
        Block::Table { head, rows } => {
            let mut lines = vec![super::GridRow(
                head.iter()
                    .map(|s| text(s.clone()).font(Font::Headline))
                    .collect(),
            )];
            lines.push(super::Divider());
            lines.extend(
                rows.iter()
                    .map(|cells| super::GridRow(cells.iter().map(|s| text(s.clone())).collect())),
            );
            super::GridWith(Alignment2D::TOP_LEADING, 16.0, 8.0, lines)
        }
        Block::Rule => super::Divider(),
    }
}

/// A code block: its language (tabs when there are several), Copy, and the code, which scrolls sideways.
fn code(samples: Rc<Vec<Sample>>) -> Element {
    component(move || {
        let tab = State::new(0usize);
        let copied = State::new(String::new());
        let shown = tab.get().min(samples.len().saturating_sub(1));
        let sample = samples[shown].clone();
        let language = if samples.len() > 1 {
            super::Picker(
                "",
                tab,
                samples
                    .iter()
                    .enumerate()
                    .map(|(i, s)| (i, language_name(&s.language))),
            )
            .picker_style(PickerStyle::Segmented)
            .accessibility_label("Language")
        } else {
            super::Text(language_name(&sample.language))
                .font(Font::Caption)
                .foreground(Paint::Token(Token::Foreground, crate::Hierarchy::Secondary))
        };
        let code = sample.code.clone();
        let done = copied.get() == sample.code;
        let copy = super::Button(if done { "Copied" } else { "Copy" }, move || {
            crate::set_clipboard_text(&code);
            copied.set(code.clone());
        })
        .button_style(ButtonStyle::Plain)
        .font(Font::Caption);
        let mut shown_code = super::Text(sample.code.clone()).font(Font::Callout).monospaced();
        if matches!(sample.language.as_str(), "vk" | "swift") {
            shown_code = shown_code.code_highlighting(CodeSyntax::Vk);
        }
        column(
            8.0,
            vec![
                super::stack(Axis::Horizontal, 8.0, vec![language, super::Spacer(), copy]),
                super::scroll_view(ScrollAxes::HORIZONTAL, shown_code),
            ],
        )
        .padding(12)
        .background(Token::Fill)
        .corner_radius(super::corners::SMALL)
    })
}

/// A page of Markdown, as wide as the room it gets: put it in a `ScrollView`.
#[allow(non_snake_case)]
pub fn MarkdownView(source: impl Into<String>) -> Element {
    let source: Rc<str> = Rc::from(source.into());
    component(move || {
        column(12.0, views(&parse(&source)))
            .frame_flex(crate::Flex::new().max(f32::INFINITY), crate::Flex::new())
            .frame_alignment(Alignment2D::TOP_LEADING)
            .into_element()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(s: &str) -> Block {
        Block::Paragraph(AttributedString::new(s))
    }

    #[test]
    fn tab_blocks_are_grouped_and_others_are_not() {
        let blocks = parse("```rust tab\na\n```\n\n```vk tab\nb\n```\n\n```sh\nc\n```\n");
        let sizes: Vec<usize> = blocks
            .iter()
            .map(|b| match b {
                Block::Code { samples, .. } => samples.len(),
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(sizes, [2, 1]);
    }

    #[test]
    fn lists_keep_their_items_nesting_and_tasks() {
        let blocks = parse("- one\n- two\n    - three\n\n3. [x] done\n");
        let Block::List { start: None, items } = &blocks[0] else {
            panic!("{blocks:?}")
        };
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].blocks, [plain("one")]);
        assert!(matches!(items[1].blocks[1], Block::List { .. }));
        let Block::List {
            start: Some(3),
            items,
        } = &blocks[1]
        else {
            panic!("{blocks:?}")
        };
        assert_eq!(items[0].task, Some(true));
    }

    #[test]
    fn callouts_tables_and_links_are_read() {
        let blocks = parse("> [!TIP]\n> Read [this](page.md).\n\n| A | B |\n| - | - |\n| `c` | d |\n");
        let Block::Quote {
            callout: Some(Callout::Tip),
            blocks: inside,
        } = &blocks[0]
        else {
            panic!("{blocks:?}")
        };
        let Block::Paragraph(s) = &inside[0] else {
            panic!("{inside:?}")
        };
        assert_eq!(s.text, "Read this.");
        assert_eq!(s.runs[0].1.link.as_deref(), Some("page.md"));
        let Block::Table { head, rows } = &blocks[1] else {
            panic!("{blocks:?}")
        };
        assert_eq!(head.len(), 2);
        assert_eq!(rows[0][0].text, "c");
    }
}

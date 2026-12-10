//! Markdown to HTML for the website: headings with anchors, code blocks with tabs, callouts, checked links.

use std::collections::HashMap;

use pulldown_cmark::{BlockQuoteKind, CodeBlockKind, CowStr, Event, Options, Parser, Tag, TagEnd};

use super::highlight::highlight;
use super::{esc, rel_url};

/// A heading of a page, for the table of contents.
#[derive(Clone, Debug)]
pub struct Heading {
    pub level: u8,
    pub id: String,
    pub text: String,
}

/// The result of rendering one page.
pub struct Rendered {
    pub html: String,
    /// The text of the page without code, for the search index.
    pub text: String,
    pub headings: Vec<Heading>,
}

/// What the renderer needs to know about the page and the site.
pub struct Context<'a> {
    /// The page being rendered, for error messages.
    pub page: &'a str,
    /// Output path of the page (`fr/docs/start/install.html`), links are relative to it.
    pub out: &'a str,
    /// Output path of every page of this language, by reference (`docs/start/install`).
    pub pages: &'a HashMap<String, String>,
    /// UI strings of the language.
    pub i18n: &'a HashMap<String, String>,
}

struct Block {
    lang: String,
    file: Option<String>,
    code: String,
}

fn tr(ctx: &Context, key: &str) -> String {
    ctx.i18n.get(key).cloned().unwrap_or_else(|| key.to_string())
}

pub fn slug(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars().flat_map(char::to_lowercase) {
        let c = match c {
            'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            c => c,
        };
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    out.trim_end_matches('-').to_string()
}

fn tab_label(lang: &str) -> String {
    match lang {
        "rust" | "rs" => "Rust".into(),
        "vk" => ".vk".into(),
        "c" => "C".into(),
        "cpp" | "c++" => "C++".into(),
        "csharp" | "cs" | "c#" => "C#".into(),
        "sh" | "bash" | "shell" => "Terminal".into(),
        "powershell" | "ps1" => "PowerShell".into(),
        other => other.to_uppercase(),
    }
}

fn parse_info(info: &str) -> (String, Option<String>, bool) {
    let mut words = info.split_whitespace();
    let lang = words.next().unwrap_or("").to_string();
    let mut file = None;
    let mut tab = false;
    for word in words {
        if word == "tab" {
            tab = true;
        } else if let Some(name) = word.strip_prefix("file=") {
            file = Some(name.trim_matches('"').to_string());
        }
    }
    (lang, file, tab)
}

fn code_figure(ctx: &Context, block: &Block) -> String {
    let label = block.file.clone().unwrap_or_else(|| {
        if block.lang.is_empty() || block.lang == "text" {
            String::new()
        } else {
            tab_label(&block.lang)
        }
    });
    format!(
        "<figure class=\"code\"><figcaption><span>{}</span><button type=\"button\" class=\"copy\" data-veka-control=\"button\" data-copy data-copied=\"{}\" data-copy-failed=\"{}\"><span>{}</span></button><span class=\"visually-hidden\" role=\"status\"></span></figcaption><pre><code>{}</code></pre></figure>",
        esc(&label),
        esc(&tr(ctx, "ui.copied")),
        esc(&tr(ctx, "ui.copy.failed")),
        esc(&tr(ctx, "ui.copy")),
        highlight(&block.lang, block.code.trim_end_matches('\n')),
    )
}

fn tabs_html(ctx: &Context, group: &[Block], serial: usize) -> String {
    if group.len() == 1 {
        return code_figure(ctx, &group[0]);
    }
    let mut buttons = String::new();
    let mut panels = String::new();
    for (i, block) in group.iter().enumerate() {
        let id = format!("tab-{serial}-{i}");
        let selected = i == 0;
        buttons.push_str(&format!(
            "<button type=\"button\" role=\"tab\" id=\"{id}-t\" aria-controls=\"{id}\" aria-selected=\"{selected}\" tabindex=\"{}\">{}</button>",
            if selected { 0 } else { -1 },
            esc(&tab_label(&block.lang)),
        ));
        panels.push_str(&format!(
            "<div class=\"tab-panel\" role=\"tabpanel\" id=\"{id}\" aria-labelledby=\"{id}-t\"{}>{}</div>",
            if selected { "" } else { " hidden" },
            code_figure(ctx, block),
        ));
    }
    format!(
        "<div class=\"tabs\" data-tabs><div class=\"tab-list segments\" data-veka-control=\"segmented\" role=\"tablist\" aria-label=\"{}\">{buttons}</div>{panels}</div>",
        esc(&tr(ctx, "ui.code.language")),
    )
}

/// Resolves `@/docs/start/install.md#anchor` to a relative URL; fails on a page that does not exist.
fn resolve_link(ctx: &Context, dest: &str) -> Result<String, String> {
    let Some(target) = dest.strip_prefix("@/") else {
        if let Some(path) = dest.strip_prefix('/') {
            // Site-absolute (`/assets/…`): relative to the site root, which is one level above the language.
            let depth = ctx.out.matches('/').count();
            return Ok(format!("{}{}", "../".repeat(depth), path));
        }
        return Ok(dest.to_string());
    };
    let (path, anchor) = match target.split_once('#') {
        Some((p, a)) => (p, Some(a)),
        None => (target, None),
    };
    let reference = reference_of(path);
    let Some(out) = ctx.pages.get(&reference) else {
        return Err(format!(
            "{}: link to a page that does not exist: {dest}",
            ctx.page
        ));
    };
    let mut url = rel_url(ctx.out, out);
    if let Some(anchor) = anchor {
        url.push('#');
        url.push_str(anchor);
    }
    Ok(url)
}

/// `docs/start/install.md` and `docs/start/_index.md` to the reference of the page.
pub fn reference_of(path: &str) -> String {
    let path = path.strip_suffix(".md").unwrap_or(path);
    if path == "_index" || path == "index" {
        return "index".into();
    }
    if let Some(dir) = path
        .strip_suffix("/_index")
        .or_else(|| path.strip_suffix("/index"))
    {
        return format!("{dir}/index");
    }
    path.to_string()
}

pub fn render(md: &str, ctx: &Context) -> Result<Rendered, String> {
    let options = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_GFM;
    let events: Vec<Event> = Parser::new_ext(md, options).collect();
    let mut out: Vec<Event> = Vec::with_capacity(events.len());
    let mut headings = Vec::new();
    let mut used_ids: HashMap<String, usize> = HashMap::new();
    let mut text = String::new();
    let mut group: Vec<Block> = Vec::new();
    let mut serial = 0;
    let mut i = 0;
    while i < events.len() {
        match &events[i] {
            Event::Start(Tag::Heading { level, .. }) => {
                let mut end = i + 1;
                let mut title = String::new();
                while !matches!(events[end], Event::End(TagEnd::Heading(_))) {
                    if let Event::Text(t) | Event::Code(t) = &events[end] {
                        title.push_str(t);
                    }
                    end += 1;
                }
                let base = slug(&title);
                let count = used_ids.entry(base.clone()).or_insert(0);
                let id = if *count == 0 {
                    base.clone()
                } else {
                    format!("{base}-{count}")
                };
                *count += 1;
                let n = *level as u8;
                if (2..=3).contains(&n) {
                    headings.push(Heading {
                        level: n,
                        id: id.clone(),
                        text: title.clone(),
                    });
                }
                text.push_str(&title);
                text.push('\n');
                out.push(Event::Html(
                    format!("<h{n} id=\"{id}\"><a class=\"anchor\" href=\"#{id}\">").into(),
                ));
                out.extend(events[i + 1..end].iter().cloned());
                out.push(Event::Html(format!("</a></h{n}>").into()));
                i = end;
            }
            Event::Start(Tag::CodeBlock(kind)) => {
                let info = match kind {
                    CodeBlockKind::Fenced(info) => info.to_string(),
                    CodeBlockKind::Indented => String::new(),
                };
                let (lang, file, tab) = parse_info(&info);
                let mut code = String::new();
                i += 1;
                while let Event::Text(t) = &events[i] {
                    code.push_str(t);
                    i += 1;
                }
                // `i` is now at the end of the code block.
                group.push(Block { lang, file, code });
                let next_is_tab = tab
                    && matches!(
                        events.get(i + 1),
                        Some(Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(next)))) if parse_info(next).2
                    );
                if !next_is_tab {
                    serial += 1;
                    out.push(Event::Html(tabs_html(ctx, &group, serial).into()));
                    group.clear();
                }
            }
            Event::Start(Tag::Link { dest_url, .. }) => {
                let href = resolve_link(ctx, dest_url)?;
                let extra = if href.starts_with("http") {
                    " class=\"ext\" target=\"_blank\" rel=\"noopener\""
                } else {
                    ""
                };
                out.push(Event::Html(format!("<a href=\"{}\"{extra}>", esc(&href)).into()));
            }
            Event::End(TagEnd::Link) => out.push(Event::Html("</a>".into())),
            Event::Start(Tag::Image { dest_url, title, .. }) => {
                let mut end = i + 1;
                let mut alt = String::new();
                while !matches!(events[end], Event::End(TagEnd::Image)) {
                    if let Event::Text(t) = &events[end] {
                        alt.push_str(t);
                    }
                    end += 1;
                }
                let src = resolve_link(ctx, dest_url)?;
                let title = if title.is_empty() {
                    String::new()
                } else {
                    format!(" title=\"{}\"", esc(title))
                };
                out.push(Event::Html(
                    format!(
                        "<img src=\"{}\" alt=\"{}\"{title} loading=\"lazy\">",
                        esc(&src),
                        esc(&alt)
                    )
                    .into(),
                ));
                i = end;
            }
            Event::Start(Tag::BlockQuote(Some(kind))) => {
                let (class, key) = match kind {
                    BlockQuoteKind::Note => ("note", "callout.note"),
                    BlockQuoteKind::Tip => ("tip", "callout.tip"),
                    BlockQuoteKind::Important => ("important", "callout.important"),
                    BlockQuoteKind::Warning => ("warning", "callout.warning"),
                    BlockQuoteKind::Caution => ("caution", "callout.caution"),
                };
                out.push(Event::Html(
                    format!(
                        "<aside class=\"callout {class}\"><p class=\"callout-title\">{}</p>",
                        esc(&tr(ctx, key))
                    )
                    .into(),
                ));
            }
            Event::End(TagEnd::BlockQuote(Some(_))) => out.push(Event::Html("</aside>".into())),
            Event::Start(Tag::Table(_)) => {
                out.push(Event::Html("<div class=\"table-wrap\">".into()));
                out.push(events[i].clone());
            }
            Event::End(TagEnd::Table) => {
                out.push(events[i].clone());
                out.push(Event::Html("</div>".into()));
            }
            Event::Text(t) => {
                text.push_str(t);
                out.push(Event::Text(CowStr::from(t.to_string())));
            }
            Event::Code(t) => {
                text.push_str(t);
                out.push(events[i].clone());
            }
            Event::SoftBreak | Event::HardBreak => {
                text.push(' ');
                out.push(events[i].clone());
            }
            Event::End(TagEnd::Paragraph | TagEnd::Item) => {
                text.push('\n');
                out.push(events[i].clone());
            }
            other => out.push(other.clone()),
        }
        i += 1;
    }
    let mut html = String::new();
    pulldown_cmark::html::push_html(&mut html, out.into_iter());
    Ok(Rendered { html, text, headings })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx<'a>(pages: &'a HashMap<String, String>, i18n: &'a HashMap<String, String>) -> Context<'a> {
        Context {
            page: "test",
            out: "fr/docs/a.html",
            pages,
            i18n,
        }
    }

    #[test]
    fn slugs_are_ascii() {
        assert_eq!(slug("Première fenêtre !"), "premiere-fenetre");
    }

    #[test]
    fn references() {
        assert_eq!(reference_of("docs/start/_index.md"), "docs/start/index");
        assert_eq!(reference_of("docs/start/install.md"), "docs/start/install");
        assert_eq!(reference_of("_index.md"), "index");
    }

    #[test]
    fn links_are_checked_and_relative() {
        let mut pages = HashMap::new();
        pages.insert("docs/b".to_string(), "fr/docs/b.html".to_string());
        let i18n = HashMap::new();
        let ok = render("[b](@/docs/b.md#x)", &ctx(&pages, &i18n)).unwrap();
        assert!(ok.html.contains("href=\"b.html#x\""));
        assert!(render("[c](@/docs/c.md)", &ctx(&pages, &i18n)).is_err());
    }

    #[test]
    fn adjacent_tab_blocks_form_one_group() {
        let pages = HashMap::new();
        let i18n = HashMap::new();
        let md = "```rust tab\nlet a = 1;\n```\n```vk tab\nvar a = 1\n```\n";
        let out = render(md, &ctx(&pages, &i18n)).unwrap();
        assert_eq!(out.html.matches("data-tabs").count(), 1);
        assert_eq!(out.html.matches("role=\"tab\"").count(), 2);
    }
}

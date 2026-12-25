//! `cargo xtask site`: builds the website (`site/`) into `target/site`.
//!
//! The site is static. Pages are Markdown files under `site/content/<language>/`, with a few lines of front
//! matter. Templates are in `site/templates/`, UI strings in `site/i18n/<language>.txt`, and everything under
//! `site/assets/` is copied as is. A language is published once it has its home page,
//! `site/content/<language>/_index.md`; a page that is missing in a language is simply not published in it (the
//! language switcher then goes to that language's home).
//!
//! Links between pages are written `@/docs/start/install.md` and checked at build time: a broken link fails the
//! build. Every URL in the output is relative, so the result works under any base path (and from `file://`).
//!
//! `cargo xtask site` builds the site; `--web-controls` includes the WebAssembly controls.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

mod changelog;
mod highlight;
mod library;
mod llms;
mod markdown;
mod rules;

use markdown::{Context, Heading};

/// Public address of the site, for the canonical links and the sitemap.
pub const BASE_URL: &str = "https://theminiboss.github.io/Veka/";
/// Path of the site on the server, for the pages whose address is not known in advance (the 404 page).
const BASE_PATH: &str = "/Veka/";
/// Sections of the top navigation, in order. Each one is `content/<lang>/<section>/_index.md`.
const SECTIONS: &[&str] = &[
    "platforms",
    "technologies",
    "design",
    "library",
    "downloads",
    "docs",
];
/// The language used when the browser's language is unknown, and the one listed first.
const DEFAULT_LANG: &str = "fr";
/// The `.vk` sample shown in the hero of the home page.
const HERO_SAMPLE: &str = "view Counter {\n    @State var count = 0\n\n    HStack(spacing: 16) {\n        Text(\"\\(count)\").font(.title)\n        Button(\"+1\") { count += 1 }\n    }\n    .padding(24)\n}";

pub fn esc(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Relative URL from the page `from` to the file `to` (both output paths such as `fr/docs/a.html`).
pub fn rel_url(from: &str, to: &str) -> String {
    let from_dirs: Vec<&str> = {
        let mut parts: Vec<&str> = from.split('/').collect();
        parts.pop();
        parts
    };
    let to_parts: Vec<&str> = to.split('/').collect();
    let common = from_dirs
        .iter()
        .zip(&to_parts)
        .take_while(|(a, b)| a == b)
        .count();
    let mut url = "../".repeat(from_dirs.len() - common);
    url.push_str(&to_parts[common..].join("/"));
    if url.is_empty() { "./".into() } else { url }
}

type Strings = HashMap<String, String>;

/// A page as written: front matter and Markdown.
struct Source {
    /// `docs/start/install`, or `docs/start/index` for `_index.md`.
    reference: String,
    /// Path of the file relative to the repository, for the "edit this page" link.
    file: String,
    meta: BTreeMap<String, String>,
    body: String,
}

/// A page once rendered.
struct Page {
    reference: String,
    out: String,
    file: String,
    meta: BTreeMap<String, String>,
    html: String,
    text: String,
    headings: Vec<Heading>,
}

impl Page {
    fn title(&self) -> &str {
        self.meta.get("title").map_or("", String::as_str)
    }
    fn summary(&self) -> &str {
        self.meta.get("summary").map_or("", String::as_str)
    }
    fn order(&self) -> i32 {
        self.meta
            .get("order")
            .and_then(|o| o.parse().ok())
            .unwrap_or(1000)
    }
    fn meta(&self, key: &str) -> Option<&str> {
        self.meta.get(key).map(String::as_str)
    }
    /// First component of the reference: `docs` for `docs/start/install`; empty for the home page.
    fn section(&self) -> &str {
        self.reference.split_once('/').map_or("", |(s, _)| s)
    }
    fn is_index(&self) -> bool {
        self.reference == "index" || self.reference.ends_with("/index")
    }
}

struct Language {
    code: String,
    strings: Strings,
    pages: Vec<Page>,
}

impl Language {
    fn page(&self, reference: &str) -> Option<&Page> {
        self.pages.iter().find(|p| p.reference == reference)
    }
    fn t(&self, key: &str) -> String {
        self.strings
            .get(key)
            .cloned()
            .unwrap_or_else(|| format!("[{key}]"))
    }
}

fn read_strings(path: &Path) -> Result<Strings, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut strings = Strings::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            return Err(format!("{}:{}: expected `key = value`", path.display(), n + 1));
        };
        strings.insert(key.trim().to_string(), value.trim().to_string());
    }
    Ok(strings)
}

fn parse_source(text: &str, reference: String, file: String) -> Result<Source, String> {
    // A Windows checkout may end its lines with `\r\n`.
    let text = &text.replace("\r\n", "\n");
    let mut meta = BTreeMap::new();
    let mut body = text.as_str();
    if let Some(rest) = text.strip_prefix("---\n") {
        let Some((front, after)) = rest.split_once("\n---\n") else {
            return Err(format!("{file}: front matter is not closed by `---`"));
        };
        for line in front.lines().filter(|l| !l.trim().is_empty()) {
            let Some((key, value)) = line.split_once(':') else {
                return Err(format!("{file}: front matter line without `:`: {line}"));
            };
            meta.insert(key.trim().to_string(), value.trim().trim_matches('"').to_string());
        }
        body = after;
    }
    Ok(Source {
        reference,
        file,
        meta,
        body: body.to_string(),
    })
}

fn collect_sources(dir: &Path, lang_dir: &Path, repo: &Path, out: &mut Vec<Source>) -> Result<(), String> {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .flatten()
        .collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let path = entry.path();
        if path.is_dir() {
            collect_sources(&path, lang_dir, repo, out)?;
        } else if path.extension().is_some_and(|e| e == "md") {
            let relative = path
                .strip_prefix(lang_dir)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            let file = path
                .strip_prefix(repo)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            out.push(parse_source(&text, markdown::reference_of(&relative), file)?);
        }
    }
    Ok(())
}

/// Replaces `{{name}}`, `{{t:key}}` (UI string) and `{{m:key}}` (front matter of the page) in a template.
struct Template<'a> {
    strings: &'a Strings,
    meta: &'a BTreeMap<String, String>,
    vars: &'a HashMap<&'static str, String>,
}

impl Template<'_> {
    fn fill(&self, template: &str, name: &str) -> Result<String, String> {
        let mut out = String::with_capacity(template.len() * 2);
        let mut rest = template;
        while let Some(start) = rest.find("{{") {
            out.push_str(&rest[..start]);
            let after = &rest[start + 2..];
            let Some(end) = after.find("}}") else {
                return Err(format!("template {name}: `{{{{` is not closed"));
            };
            let key = after[..end].trim();
            if let Some(k) = key.strip_prefix("t:") {
                let Some(v) = self.strings.get(k) else {
                    return Err(format!("template {name}: missing UI string `{k}`"));
                };
                out.push_str(v);
            } else if let Some(k) = key.strip_prefix("m:") {
                out.push_str(&esc(self.meta.get(k).map_or("", String::as_str)));
            } else {
                let Some(v) = self.vars.get(key) else {
                    return Err(format!("template {name}: unknown variable `{key}`"));
                };
                out.push_str(v);
            }
            rest = &after[end + 2..];
        }
        out.push_str(rest);
        Ok(out)
    }
}

struct Site {
    root: PathBuf,
    languages: Vec<Language>,
    /// The packages of the Library.
    packages: Vec<crate::registry::Package>,
}

fn load(root: &Path) -> Result<Site, String> {
    let site_dir = root.join("site");
    let content = site_dir.join("content");
    let mut codes: Vec<String> = fs::read_dir(&content)
        .map_err(|e| format!("{}: {e}", content.display()))?
        .flatten()
        // Without a home page, a language is not published: `en` only has the guides of the documentation
        // window (`crates/veka-docs`).
        .filter(|e| e.path().join("_index.md").is_file())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    codes.sort_by_key(|c| (c != DEFAULT_LANG, c.clone()));
    let guidelines = rules::Guidelines::load(root)?;
    let mut packages = crate::registry::load(root, BASE_URL)?;
    packages.extend(crate::registry::bundled(root)?);
    packages.sort_by_key(|p| p.entry.name.to_lowercase());
    let mut languages = Vec::new();
    for code in codes {
        let strings = read_strings(&site_dir.join("i18n").join(format!("{code}.txt")))?;
        let lang_dir = content.join(&code);
        let rule_text = guidelines.translations(root, &code)?;
        let mut sources = Vec::new();
        collect_sources(&lang_dir, &lang_dir, root, &mut sources)?;
        if sources.iter().any(|s| s.reference == "library/index") {
            sources.extend(library::sources(&packages));
        }
        // Output paths of every page, to resolve and check the links.
        let outs: HashMap<String, String> = sources
            .iter()
            .map(|s| (s.reference.clone(), format!("{code}/{}.html", s.reference)))
            .collect();
        let mut pages = Vec::new();
        for source in sources {
            if !source.meta.contains_key("title") {
                return Err(format!("{}: `title` is missing in the front matter", source.file));
            }
            let out = outs[&source.reference].clone();
            let ctx = Context {
                page: &source.file,
                out: &out,
                pages: &outs,
                i18n: &strings,
            };
            let body = guidelines.expand(
                &source.body,
                source.meta.get("guidelines").map(String::as_str),
                rule_text.as_ref(),
                &strings,
                &source.file,
            )?;
            let rendered = markdown::render(&body, &ctx)?;
            pages.push(Page {
                reference: source.reference,
                out,
                file: source.file,
                meta: source.meta,
                html: rendered.html,
                text: rendered.text,
                headings: rendered.headings,
            });
        }
        pages.sort_by(|a, b| (a.order(), a.title()).cmp(&(b.order(), b.title())));
        languages.push(Language { code, strings, pages });
    }
    if languages.is_empty() {
        return Err("site/content/ has no language".into());
    }
    Ok(Site {
        root: root.to_path_buf(),
        languages,
        packages,
    })
}

fn read_template(root: &Path, name: &str) -> Result<String, String> {
    let path = root.join("site/templates").join(name);
    fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))
}

fn card(from: &str, page: &Page) -> String {
    let status = match page.meta("status") {
        Some(s) => format!("<span class=\"badge {}\">{}</span>", esc(s), "{status}"),
        None => String::new(),
    };
    format!(
        "<a class=\"card panel\" href=\"{}\"><h3>{}</h3><p>{}</p>{}</a>",
        esc(&rel_url(from, &page.out)),
        esc(page.title()),
        esc(page.summary()),
        status,
    )
}

fn cards(lang: &Language, from: &str, pages: &[&Page]) -> String {
    let mut html = String::from("<div class=\"cards\">");
    for page in pages {
        let mut c = card(from, page);
        if let Some(s) = page.meta("status") {
            c = c.replace("{status}", &esc(&lang.t(&format!("status.{s}"))));
        }
        html.push_str(&c);
    }
    html.push_str("</div>");
    html
}

/// The pages directly under `section/` (not its index), in order.
fn children<'a>(lang: &'a Language, dir: &str) -> Vec<&'a Page> {
    lang.pages
        .iter()
        .filter(|p| {
            p.reference
                .strip_prefix(dir)
                .and_then(|r| r.strip_prefix('/'))
                .is_some_and(|r| !r.contains('/'))
                && !p.is_index()
        })
        .collect()
}

/// The groups of the documentation: their index page, then their pages.
fn doc_groups(lang: &Language) -> Vec<(&Page, Vec<&Page>)> {
    let mut groups: Vec<(&Page, Vec<&Page>)> = lang
        .pages
        .iter()
        .filter(|p| p.is_index() && p.reference.matches('/').count() == 2 && p.section() == "docs")
        .map(|index| {
            let dir = index.reference.trim_end_matches("/index");
            (index, children(lang, dir))
        })
        .collect();
    groups.sort_by(|a, b| (a.0.order(), a.0.title()).cmp(&(b.0.order(), b.0.title())));
    groups
}

fn nav_html(lang: &Language, page: &Page) -> String {
    let mut html = String::new();
    for section in SECTIONS {
        let Some(index) = lang.page(&format!("{section}/index")) else {
            continue;
        };
        let current = page.section() == *section;
        html.push_str(&format!(
            "<a href=\"{}\"{}>{}</a>",
            esc(&rel_url(&page.out, &index.out)),
            if current { " aria-current=\"page\"" } else { "" },
            esc(index.meta("nav").unwrap_or(index.title())),
        ));
    }
    html
}

fn lang_switch(site: &Site, lang: &Language, page: &Page) -> String {
    if site.languages.len() < 2 {
        return String::new();
    }
    let mut html = String::from("<div class=\"lang-switch\" role=\"group\" aria-label=\"Language\">");
    for other in &site.languages {
        let name = other
            .strings
            .get("lang.name")
            .cloned()
            .unwrap_or_else(|| other.code.clone());
        if other.code == lang.code {
            html.push_str(&format!("<span aria-current=\"true\">{}</span>", esc(&name)));
        } else {
            // The same page in the other language, or its home page when it is not translated yet.
            let target = other
                .page(&page.reference)
                .or_else(|| other.page("index"))
                .map_or("", |p| p.out.as_str());
            html.push_str(&format!(
                "<a href=\"{}\" hreflang=\"{}\" lang=\"{}\" data-lang=\"{}\">{}</a>",
                esc(&rel_url(&page.out, target)),
                other.code,
                other.code,
                other.code,
                esc(&name)
            ));
        }
    }
    html.push_str("</div>");
    html
}

fn alternates(site: &Site, page: &Page) -> String {
    let mut html = String::new();
    for lang in &site.languages {
        if let Some(p) = lang.page(&page.reference) {
            html.push_str(&format!(
                "<link rel=\"alternate\" hreflang=\"{}\" href=\"{}{}\">\n",
                lang.code, BASE_URL, p.out
            ));
        }
    }
    html
}

fn toc_html(lang: &Language, page: &Page, inline: bool) -> String {
    if page.headings.len() < 2 {
        return String::new();
    }
    let title = esc(&lang.t("doc.toc"));
    let mut html = if inline {
        format!("<details class=\"toc toc-inline\"><summary>{title}</summary><ul>")
    } else {
        format!("<nav class=\"toc\" aria-label=\"{title}\"><p class=\"toc-title\">{title}</p><ul>")
    };
    for h in &page.headings {
        html.push_str(&format!(
            "<li class=\"l{}\"><a href=\"#{}\">{}</a></li>",
            h.level,
            h.id,
            esc(&h.text)
        ));
    }
    html.push_str(if inline { "</ul></details>" } else { "</ul></nav>" });
    html
}

fn design_sidebar(lang: &Language, page: &Page) -> String {
    let mut html = format!(
        "<nav class=\"sidebar\" aria-label=\"{}\">",
        esc(&lang.t("design.chapters"))
    );
    if let Some(hub) = lang.page("design/index") {
        html.push_str(&format!(
            "<a class=\"side-home\" href=\"{}\">{}</a>",
            esc(&rel_url(&page.out, &hub.out)),
            esc(hub.title())
        ));
    }
    for (group, pages) in section_groups(lang, "design") {
        html.push_str(&format!(
            "<div><p class=\"design-sidebar-label\">{}</p><ul class=\"side-flat\">",
            esc(&lang.t(&format!("group.{group}")))
        ));
        for p in pages {
            html.push_str(&format!(
                "<li><a href=\"{}\"{}>{}</a></li>",
                esc(&rel_url(&page.out, &p.out)),
                if p.reference == page.reference {
                    " aria-current=\"page\""
                } else {
                    ""
                },
                esc(p.title())
            ));
        }
        html.push_str("</ul></div>");
    }
    html.push_str("</nav>");
    html
}

fn sidebar_html(lang: &Language, page: &Page) -> String {
    if page.section() == "design" {
        return design_sidebar(lang, page);
    }
    let mut html = format!(
        "<nav class=\"sidebar\" aria-label=\"{}\">",
        esc(&lang.t("doc.nav"))
    );
    if let Some(hub) = lang.page("docs/index") {
        html.push_str(&format!(
            "<a class=\"side-home\"{} href=\"{}\">{}</a>",
            if page.reference == "docs/index" {
                " aria-current=\"page\""
            } else {
                ""
            },
            esc(&rel_url(&page.out, &hub.out)),
            esc(hub.title())
        ));
    }
    for (index, pages) in doc_groups(lang) {
        let dir = index.reference.trim_end_matches("/index");
        let open = page.reference.starts_with(dir);
        html.push_str(&format!(
            "<details class=\"side-group\"{}><summary>{}</summary><ul>",
            if open { " open" } else { "" },
            esc(index.title())
        ));
        for p in std::iter::once(index).chain(pages) {
            let label = if p.reference == index.reference {
                lang.t("doc.overview")
            } else {
                p.title().to_string()
            };
            html.push_str(&format!(
                "<li><a href=\"{}\"{}>{}</a></li>",
                esc(&rel_url(&page.out, &p.out)),
                if p.reference == page.reference {
                    " aria-current=\"page\""
                } else {
                    ""
                },
                esc(&label)
            ));
        }
        html.push_str("</ul></details>");
    }
    html.push_str("</nav>");
    html
}

fn breadcrumbs(lang: &Language, page: &Page) -> String {
    let mut crumbs = Vec::new();
    let mut dir = String::new();
    let parts: Vec<&str> = page.reference.split('/').collect();
    for part in &parts[..parts.len().saturating_sub(1)] {
        if !dir.is_empty() {
            dir.push('/');
        }
        dir.push_str(part);
        if let Some(p) = lang.page(&format!("{dir}/index"))
            && p.reference != page.reference
        {
            crumbs.push(format!(
                "<li><a href=\"{}\">{}</a></li>",
                esc(&rel_url(&page.out, &p.out)),
                esc(p.title())
            ));
        }
    }
    if crumbs.is_empty() {
        return String::new();
    }
    format!(
        "<nav class=\"crumbs\" aria-label=\"{}\"><ol>{}</ol></nav>",
        esc(&lang.t("doc.crumbs")),
        crumbs.join("")
    )
}

fn prev_next(lang: &Language, page: &Page) -> String {
    let mut flat: Vec<&Page> = Vec::new();
    if page.section() == "design" {
        flat.extend(lang.page("design/index"));
        flat.extend(children(lang, "design"));
    } else {
        flat.extend(lang.page("docs/index"));
        for (index, pages) in doc_groups(lang) {
            flat.push(index);
            flat.extend(pages);
        }
    }
    let Some(position) = flat.iter().position(|p| p.reference == page.reference) else {
        return String::new();
    };
    let link = |p: &Page, class: &str, label: String| {
        format!(
            "<a class=\"{class}\" href=\"{}\"><span>{}</span><strong>{}</strong></a>",
            esc(&rel_url(&page.out, &p.out)),
            esc(&label),
            esc(p.title())
        )
    };
    let mut html = String::from("<nav class=\"prevnext\">");
    if position > 0 {
        html.push_str(&link(flat[position - 1], "prev", lang.t("doc.prev")));
    }
    if let Some(next) = flat.get(position + 1) {
        html.push_str(&link(next, "next", lang.t("doc.next")));
    }
    html.push_str("</nav>");
    html
}

fn section_groups<'a>(lang: &'a Language, dir: &str) -> Vec<(&'a str, Vec<&'a Page>)> {
    let mut groups: Vec<(&str, Vec<&Page>)> = Vec::new();
    for item in children(lang, dir) {
        let group = item.meta("group").unwrap_or("");
        match groups.iter_mut().find(|(name, _)| *name == group) {
            Some((_, list)) => list.push(item),
            None => groups.push((group, vec![item])),
        }
    }
    groups
}

/// The cards of a section landing page, grouped by the `group` of each page when there is one.
fn section_cards(lang: &Language, page: &Page) -> String {
    let mut html = String::new();
    for (group, list) in section_groups(lang, page.reference.trim_end_matches("/index")) {
        if !group.is_empty() {
            html.push_str(&format!(
                "<h2 class=\"group-title\">{}</h2>",
                esc(&lang.t(&format!("group.{group}")))
            ));
        }
        html.push_str(&cards(lang, &page.out, &list));
    }
    html
}

fn design_directory(lang: &Language, page: &Page) -> String {
    let mut html = String::new();
    for (group, items) in section_groups(lang, "design") {
        let id = esc(group);
        let title = esc(&lang.t(&format!("group.{group}")));
        html.push_str(&format!(
            "<section class=\"design-topic\" data-design-group id=\"{id}\" aria-labelledby=\"{id}-title\"><h3 id=\"{id}-title\">{title}</h3>"
        ));
        for item in items {
            html.push_str(&format!(
                "<a class=\"design-entry\" href=\"{}\"><h4>{}</h4><p>{}</p></a>",
                esc(&rel_url(&page.out, &item.out)),
                esc(item.title()),
                esc(item.summary()),
            ));
        }
        html.push_str("</section>");
    }
    html
}

/// The hub of the documentation: one block per group, with its pages as a list.
fn docs_hub(lang: &Language, page: &Page) -> String {
    let mut html = String::from("<div class=\"hub\">");
    for (index, pages) in doc_groups(lang) {
        html.push_str(&format!(
            "<section class=\"hub-group panel\"><h2><a href=\"{}\">{}</a></h2><p>{}</p><ul>",
            esc(&rel_url(&page.out, &index.out)),
            esc(index.title()),
            esc(index.summary())
        ));
        for p in pages {
            html.push_str(&format!(
                "<li><a href=\"{}\">{}</a></li>",
                esc(&rel_url(&page.out, &p.out)),
                esc(p.title())
            ));
        }
        html.push_str("</ul></section>");
    }
    html.push_str("</div>");
    html
}

fn json_string(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' | '\t' => out.push(' '),
            c if (c as u32) < 0x20 => {}
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn search_index(lang: &Language) -> String {
    let mut entries = Vec::new();
    for page in lang.pages.iter().filter(|p| !p.section().is_empty()) {
        let section = lang
            .page(&format!("{}/index", page.section()))
            .map_or("", |s| s.meta("nav").unwrap_or(s.title()));
        let text: String = page.text.split_whitespace().collect::<Vec<_>>().join(" ");
        let headings = page
            .headings
            .iter()
            .map(|h| {
                format!(
                    "{{\"id\":{},\"text\":{}}}",
                    json_string(&h.id),
                    json_string(&h.text)
                )
            })
            .collect::<Vec<_>>()
            .join(",");
        // `u` is relative to the language folder (where `search.json` lives).
        entries.push(format!(
            "{{\"t\":{},\"s\":{},\"u\":{},\"x\":{},\"summary\":{},\"section\":{},\"headings\":[{headings}]}}",
            json_string(page.title()),
            json_string(section),
            json_string(page.out.split_once('/').map_or(&page.out, |(_, r)| r)),
            json_string(&text),
            json_string(page.summary()),
            json_string(page.section())
        ));
    }
    format!("[{}]", entries.join(",\n"))
}

fn copy_dir(from: &Path, to: &Path) -> Result<(), String> {
    fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    for entry in fs::read_dir(from)
        .map_err(|e| format!("{}: {e}", from.display()))?
        .flatten()
    {
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), &target).map_err(|e| format!("{}: {e}", target.display()))?;
        }
    }
    Ok(())
}

fn write(path: &Path, content: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    fs::write(path, content).map_err(|e| format!("{}: {e}", path.display()))
}

fn render_page(site: &Site, lang: &Language, page: &Page, web_controls: bool) -> Result<String, String> {
    let layout = page.meta("layout").unwrap_or_else(|| {
        if page.reference.starts_with("docs/") || (page.section() == "design" && !page.is_index()) {
            "doc"
        } else if page.is_index() && page.reference != "index" {
            "section"
        } else {
            "page"
        }
    });
    let template_name = format!("{layout}.html");
    let root_prefix = "../".repeat(page.out.matches('/').count());
    let home = lang
        .page("index")
        .ok_or_else(|| format!("{}: no home page (content/{0}/_index.md)", lang.code))?;

    let mut vars: HashMap<&'static str, String> = HashMap::new();
    vars.insert("lang", lang.code.clone());
    vars.insert("root", root_prefix.clone());
    vars.insert(
        "web_controls_script",
        if web_controls {
            format!("<script type=\"module\" src=\"{root_prefix}assets/js/controls.js\"></script>")
        } else {
            String::new()
        },
    );
    vars.insert("title", esc(page.title()));
    vars.insert("summary", esc(page.summary()));
    vars.insert("content", page.html.clone());
    vars.insert("home_href", esc(&rel_url(&page.out, &home.out)));
    vars.insert("hero_code", highlight::highlight("vk", HERO_SAMPLE));
    if layout == "design" {
        let materials = lang
            .page("design/materials")
            .ok_or_else(|| format!("{} requires design/materials", page.file))?;
        vars.insert("design_materials", esc(&rel_url(&page.out, &materials.out)));
        vars.insert("design_directory", design_directory(lang, page));
    }
    vars.insert(
        "section_cards",
        if layout == "section" {
            section_cards(lang, page)
        } else {
            String::new()
        },
    );
    vars.insert(
        "docs_hub",
        if layout == "hub" {
            docs_hub(lang, page)
        } else {
            String::new()
        },
    );
    vars.insert(
        "sidebar",
        if layout == "doc" {
            sidebar_html(lang, page)
        } else {
            String::new()
        },
    );
    vars.insert(
        "sidebar_label",
        esc(&lang.t(if page.section() == "design" {
            "design.chapters"
        } else {
            "doc.nav"
        })),
    );
    vars.insert(
        "library",
        if layout == "library" {
            library::cards(lang, &page.out, &site.packages)
        } else {
            String::new()
        },
    );
    if layout == "package" {
        let id = page.meta("package").unwrap_or_default();
        let package = site
            .packages
            .iter()
            .find(|p| p.entry.id == id)
            .ok_or_else(|| format!("{}: unknown package `{id}`", page.file))?;
        vars.insert("package", library::details(lang, &page.out, package));
    }
    vars.insert("toc", toc_html(lang, page, false));
    vars.insert("toc_inline", toc_html(lang, page, true));
    vars.insert("crumbs", breadcrumbs(lang, page));
    vars.insert(
        "prev_next",
        if layout == "doc" {
            prev_next(lang, page)
        } else {
            String::new()
        },
    );
    vars.insert(
        "edit_url",
        format!("https://github.com/TheMiniBoss/Veka/edit/main/{}", page.file),
    );
    vars.insert(
        "search_url",
        rel_url(&page.out, &format!("{}/search.json", lang.code)),
    );
    for (key, reference) in [
        ("href_downloads", "downloads/index"),
        ("href_docs", "docs/index"),
        ("href_design", "design/index"),
        ("href_technologies", "technologies/index"),
        ("href_platforms", "platforms/index"),
        ("href_start", "docs/start/index"),
        ("href_first_window", "docs/start/first-window"),
    ] {
        let href = lang
            .page(reference)
            .map(|p| esc(&rel_url(&page.out, &p.out)))
            .unwrap_or_default();
        vars.insert(key, href);
    }
    // Technologies and platforms shown on the home page.
    vars.insert(
        "home_technologies",
        cards(lang, &page.out, &children(lang, "technologies")),
    );
    vars.insert(
        "home_platforms",
        cards(lang, &page.out, &children(lang, "platforms")),
    );

    let body = Template {
        strings: &lang.strings,
        meta: &page.meta,
        vars: &vars,
    }
    .fill(&read_template(&site.root, &template_name)?, &template_name)?;

    let mut vars2 = vars;
    vars2.insert("body", body);
    vars2.insert("nav", nav_html(lang, page));
    vars2.insert("lang_switch", lang_switch(site, lang, page));
    vars2.insert("alternates", alternates(site, page));
    vars2.insert("canonical", format!("{}{}", BASE_URL, page.out));
    vars2.insert(
        "page_title",
        if page.reference == "index" {
            esc(page.title())
        } else {
            format!("{} · Veka", esc(page.title()))
        },
    );
    vars2.insert("body_class", format!("layout-{layout}"));
    vars2.insert(
        "description",
        esc(if page.summary().is_empty() {
            page.meta("hero_lead").unwrap_or("")
        } else {
            page.summary()
        }),
    );
    Template {
        strings: &lang.strings,
        meta: &page.meta,
        vars: &vars2,
    }
    .fill(&read_template(&site.root, "base.html")?, "base.html")
}

fn build(root: &Path, out: &Path, web_controls: bool) -> Result<(), String> {
    let site = load(root)?;
    if out.exists() {
        fs::remove_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    }
    let mut count = 0;
    for lang in &site.languages {
        for page in &lang.pages {
            write(
                &out.join(&page.out),
                &render_page(&site, lang, page, web_controls)?,
            )?;
            count += 1;
        }
        write(&out.join(&lang.code).join("search.json"), &search_index(lang))?;
    }
    copy_dir(&root.join("site/assets"), &out.join("assets"))?;
    if web_controls {
        build_web_controls(root, out)?;
    }
    write(&out.join(".nojekyll"), "")?;

    // Root: sends the visitor to the language of the browser (JS), or to the default language.
    let codes: Vec<String> = site.languages.iter().map(|l| format!("\"{}\"", l.code)).collect();
    write(
        &out.join("index.html"),
        &Template {
            strings: &Strings::new(),
            meta: &BTreeMap::new(),
            vars: &HashMap::from([
                ("default", DEFAULT_LANG.to_string()),
                ("languages", codes.join(",")),
            ]),
        }
        .fill(&read_template(root, "root.html")?, "root.html")?,
    )?;

    // 404: its address is unknown (any depth), so it uses absolute paths.
    let default = &site.languages[0];
    let not_found = Page {
        reference: "404".into(),
        out: "404.html".into(),
        file: String::new(),
        meta: BTreeMap::from([
            ("title".into(), default.t("notfound.title")),
            ("summary".into(), default.t("notfound.text")),
        ]),
        html: String::new(),
        text: String::new(),
        headings: Vec::new(),
    };
    let html = render_page(
        &site,
        default,
        &Page {
            meta: BTreeMap::from([
                ("layout".into(), "notfound".into()),
                ("title".into(), not_found.meta["title"].clone()),
                ("summary".into(), not_found.meta["summary"].clone()),
            ]),
            ..not_found
        },
        web_controls,
    )?;
    // Every relative URL of the page is made absolute by a <base> tag.
    write(
        &out.join("404.html"),
        &html.replacen("<head>", &format!("<head>\n<base href=\"{BASE_PATH}\">"), 1),
    )?;

    let mut sitemap = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n",
    );
    sitemap.push_str(&format!("<url><loc>{BASE_URL}</loc></url>\n"));
    for lang in &site.languages {
        for page in &lang.pages {
            sitemap.push_str(&format!("<url><loc>{}{}</loc></url>\n", BASE_URL, page.out));
        }
    }
    sitemap.push_str("</urlset>\n");
    write(&out.join("sitemap.xml"), &sitemap)?;
    library::publish(out, &site.packages)?;
    llms::build(root, out)?;
    let changelog =
        fs::read_to_string(root.join("Docs/CHANGELOG.md")).map_err(|e| format!("Docs/CHANGELOG.md: {e}"))?;
    write(&out.join("changelog.json"), &changelog::build(&changelog))?;
    write(
        &out.join("robots.txt"),
        &format!("User-agent: *\nAllow: /\nSitemap: {BASE_URL}sitemap.xml\n"),
    )?;

    println!(
        "✓ site: {count} pages, {} language(s) in {}",
        site.languages.len(),
        out.display()
    );
    Ok(())
}

fn serve(out: &Path, port: u16) -> Result<(), String> {
    use std::io::{Read, Write};
    let listener =
        std::net::TcpListener::bind(("127.0.0.1", port)).map_err(|e| format!("port {port}: {e}"))?;
    println!("http://localhost:{port}/  (Ctrl+C to stop)");
    for stream in listener.incoming().flatten() {
        let mut stream = stream;
        let mut buffer = [0u8; 4096];
        let n = stream.read(&mut buffer).unwrap_or(0);
        let request = String::from_utf8_lossy(&buffer[..n]);
        let path = request
            .split_whitespace()
            .nth(1)
            .unwrap_or("/")
            .split(['?', '#'])
            .next()
            .unwrap_or("/");
        let mut file = out.join(path.trim_start_matches('/'));
        if path.contains("..") {
            continue;
        }
        if file.is_dir() {
            file = file.join("index.html");
        }
        let (status, body) = match fs::read(&file) {
            Ok(body) => ("200 OK", body),
            Err(_) => (
                "404 Not Found",
                fs::read(out.join("404.html")).unwrap_or_default(),
            ),
        };
        let kind = match file.extension().and_then(|e| e.to_str()) {
            Some("html") => "text/html; charset=utf-8",
            Some("css") => "text/css",
            Some("js") => "text/javascript",
            Some("wasm") => "application/wasm",
            Some("json") => "application/json",
            Some("svg") => "image/svg+xml",
            Some("png") => "image/png",
            Some("webp") => "image/webp",
            Some("frag" | "vert") => "text/plain",
            _ => "application/octet-stream",
        };
        let head = format!(
            "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\n\r\n",
            body.len()
        );
        let _ = stream.write_all(head.as_bytes());
        let _ = stream.write_all(&body);
    }
    Ok(())
}

fn build_web_controls(root: &Path, out: &Path) -> Result<(), String> {
    let target = root.join("target");
    let status = super::cargo()
        .current_dir(root)
        .args([
            "build",
            "--locked",
            "--profile",
            "web-controls",
            "--target",
            "wasm32-unknown-unknown",
            "-p",
            "veka-site-controls",
        ])
        .arg("--target-dir")
        .arg(&target)
        .status()
        .map_err(|e| format!("building the web controls: {e}"))?;
    if !status.success() {
        return Err("WebAssembly build of the controls failed".into());
    }
    let status = Command::new("wasm-bindgen")
        .args([
            "--target",
            "web",
            "--no-typescript",
            "--remove-name-section",
            "--out-name",
            "veka_controls",
            "--out-dir",
        ])
        .arg(out.join("assets/js/veka-controls"))
        .arg(target.join("wasm32-unknown-unknown/web-controls/veka_site_controls.wasm"))
        .status()
        .map_err(|e| format!("wasm-bindgen (see site/README.md): {e}"))?;
    if !status.success() {
        return Err("wasm-bindgen failed to generate the web controls".into());
    }
    Ok(())
}

/// `cargo xtask site [--out DIR] [--web-controls] [--serve [PORT]]`
pub fn site(args: &[String]) -> ExitCode {
    let root = super::root();
    let mut out = root.join("target/site");
    let mut serve_port = None;
    let mut web_controls = false;
    let mut iter = args.iter().peekable();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--out" => match iter.next() {
                Some(dir) => out = PathBuf::from(dir),
                None => {
                    eprintln!("--out needs a folder");
                    return ExitCode::FAILURE;
                }
            },
            "--web-controls" => web_controls = true,
            "--serve" => {
                serve_port = Some(
                    iter.next_if(|p| p.parse::<u16>().is_ok())
                        .and_then(|p| p.parse().ok())
                        .unwrap_or(8000),
                );
            }
            other => {
                eprintln!(
                    "unknown option `{other}` (usage: cargo xtask site [--out DIR] [--web-controls] [--serve [PORT]])"
                );
                return ExitCode::FAILURE;
            }
        }
    }
    if let Err(error) = build(&root, &out, web_controls) {
        eprintln!("✗ {error}");
        return ExitCode::FAILURE;
    }
    if let Some(port) = serve_port
        && let Err(error) = serve(&out, port)
    {
        eprintln!("✗ {error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_urls() {
        assert_eq!(rel_url("fr/docs/a.html", "fr/docs/b.html"), "b.html");
        assert_eq!(rel_url("fr/docs/start/a.html", "fr/docs/b.html"), "../b.html");
        assert_eq!(rel_url("fr/index.html", "fr/docs/b.html"), "docs/b.html");
        assert_eq!(rel_url("fr/docs/a.html", "en/index.html"), "../../en/index.html");
    }

    #[test]
    fn front_matter() {
        let source = parse_source(
            "---\ntitle: \"A: b\"\norder: 2\n---\nBody",
            "a".into(),
            "f.md".into(),
        )
        .unwrap();
        assert_eq!(source.meta["title"], "A: b");
        assert_eq!(source.meta["order"], "2");
        assert_eq!(source.body, "Body");
        assert!(parse_source("---\ntitle: x\n", "a".into(), "f.md".into()).is_err());
        // A Windows checkout ends its lines with `\r\n`.
        let crlf = parse_source("---\r\ntitle: x\r\n---\r\nBody", "a".into(), "f.md".into()).unwrap();
        assert_eq!(crlf.meta["title"], "x");
        assert_eq!(crlf.body, "Body");
    }

    /// The English guides feed the documentation window; the website waits for the rest of it.
    #[test]
    fn a_language_is_published_once_it_has_a_home_page() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        assert!(root.join("site/content/en/docs/_index.md").is_file());
        let codes: Vec<String> = load(&root)
            .unwrap()
            .languages
            .into_iter()
            .map(|l| l.code)
            .collect();
        assert_eq!(codes, ["fr"]);
    }

    #[test]
    fn json_escapes() {
        assert_eq!(json_string("a\"b\\c\nd"), "\"a\\\"b\\\\c\\nd\"");
    }
}

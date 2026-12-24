//! The pages of the documentation: the welcome page, the guides of the website (`guides.rs`), the Veka
//! Guidelines and the reference made from the schema of the `.vk` language. All of it is built into the
//! binary; the wiki of the open project is in `wiki.rs`.

use std::sync::OnceLock;

use veka_tooling::{ChildrenInfo, ComponentInfo, ComponentKind, ParamInfo};

/// The group of a page in the sidebar, in the order of the sidebar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Section {
    Start,
    /// The wiki of the open project (not part of [`pages`]).
    Wiki,
    GetStarted,
    Concepts,
    Guides,
    Reference,
    Examples,
    Troubleshooting,
    Guidelines,
    Views,
    Modifiers,
}

impl Section {
    /// The sections of the pages built into the binary.
    pub const ALL: [Section; 10] = [
        Section::Start,
        Section::GetStarted,
        Section::Concepts,
        Section::Guides,
        Section::Reference,
        Section::Examples,
        Section::Troubleshooting,
        Section::Guidelines,
        Section::Views,
        Section::Modifiers,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Section::Start => "Documentation",
            Section::Wiki => "Project Wiki",
            Section::GetStarted => "Get Started",
            Section::Concepts => "Concepts",
            Section::Guides => "Guides",
            Section::Reference => "Reference",
            Section::Examples => "Examples",
            Section::Troubleshooting => "Troubleshooting",
            Section::Guidelines => "Veka Guidelines",
            Section::Views => "Views",
            Section::Modifiers => "Modifiers",
        }
    }
}

/// A page of the documentation.
#[derive(Clone, Debug)]
pub struct Page {
    /// `welcome`, `docs/guides/alerts`, `guide/layout`, `view/Button`, `modifier/padding`.
    pub id: String,
    pub title: String,
    pub section: Section,
    pub markdown: String,
    /// Its file in the repository, when it has one: its relative links are read from there.
    pub source: Option<String>,
}

/// The page the window opens on.
pub const WELCOME: &str = "welcome";

/// The first page of a project's wiki: how to start one, or the list of its pages.
pub const WIKI: &str = "wiki";

/// Where the links that lead outside the documentation go.
const REPOSITORY: &str = "https://github.com/TheMiniBoss/Veka/blob/main/";

/// The website, in the only language it is published in.
const WEBSITE: &str = "https://theminiboss.github.io/Veka/fr/";

const DESIGN_CHECK: &str = include_str!("../../../Docs/DESIGN_CHECK.md");

const WELCOME_PAGE: &str = "# Veka Documentation

Everything you need to build a Veka app, without leaving your work.

| Section | What you find |
| --- | --- |
| [Project Wiki](wiki) | The notes of your project, saved with its code |
| [Get Started](docs/start) | Install Veka and open your first window |
| [Guides](docs/guides) | Forms, lists, navigation, animation and more, in Rust, `.vk` and C |
| [Reference](docs/reference) | The language, the Rust and C APIs, the `veka` command and the MCP server |
| [Troubleshooting](docs/troubleshooting) | When something does not work |
| [Veka Guidelines](guide/README) | How an app should look and behave on Windows and macOS |
| [Views](view/Button) | Every view of the `.vk` language, with its parameters |
| [Modifiers](modifier/padding) | Every modifier, with its values |

> [!TIP]
> Press Command-F (Ctrl+F on Windows) to search all the pages.
";

/// Every page, in the order of the sidebar.
pub fn pages() -> &'static [Page] {
    static PAGES: OnceLock<Vec<Page>> = OnceLock::new();
    PAGES.get_or_init(build)
}

pub fn page(id: &str) -> Option<&'static Page> {
    pages().iter().find(|p| p.id == id)
}

fn build() -> Vec<Page> {
    let mut all = vec![Page {
        id: WELCOME.into(),
        title: "Welcome".into(),
        section: Section::Start,
        markdown: WELCOME_PAGE.into(),
        source: None,
    }];
    all.extend(crate::guides::pages());
    for g in veka_tooling::guidelines::pages() {
        all.push(Page {
            id: format!("guide/{}", g.slug),
            title: if g.slug == "README" {
                "Overview".into()
            } else {
                g.title.into()
            },
            section: Section::Guidelines,
            markdown: g.markdown.into(),
            source: Some(format!("Docs/guidelines/{}.md", g.slug)),
        });
    }
    all.push(Page {
        id: "guide/design-check".into(),
        title: "Veka Design Check".into(),
        section: Section::Guidelines,
        markdown: DESIGN_CHECK.into(),
        source: Some("Docs/DESIGN_CHECK.md".into()),
    });
    let components = veka_tooling::components();
    for (kind, section, prefix) in [
        (ComponentKind::View, Section::Views, "view"),
        (ComponentKind::Modifier, Section::Modifiers, "modifier"),
    ] {
        for c in components.iter().filter(|c| c.kind == kind) {
            all.push(Page {
                id: format!("{prefix}/{}", c.name),
                title: c.name.clone(),
                section,
                markdown: reference(c),
                source: None,
            });
        }
    }
    all
}

/// The page of a view or a modifier.
fn reference(c: &ComponentInfo) -> String {
    let name = &c.name;
    let mut md = format!("# {}\n\n", words(name));
    match c.kind {
        ComponentKind::View => md.push_str("**View**"),
        ComponentKind::Modifier => md.push_str(&format!("**Modifier**, written after a view: `view.{name}`")),
    }
    md.push_str("\n\n");
    md.push_str(&breakable(&sentence(&c.doc)));
    md.push('\n');
    if !c.params.is_empty() {
        // One paragraph per parameter, not a table: four columns do not fit a narrow window.
        md.push_str("\n## Parameters\n");
        for p in &c.params {
            md.push_str(&format!(
                "\n**`{}`** · {} · {}\\\n{}\n",
                p.name,
                kind_of(p),
                if p.required { "Required" } else { "Optional" },
                breakable(&sentence(&p.doc)),
            ));
        }
    }
    if c.kind == ComponentKind::View {
        let content = match c.children {
            ChildrenInfo::None => None,
            ChildrenInfo::One => Some("Takes one child view."),
            ChildrenInfo::Many => Some("Takes any number of child views, in braces."),
        };
        if let Some(content) = content {
            md.push_str(&format!("\n## Content\n\n{content}\n"));
        }
    }
    md
}

fn kind_of(p: &ParamInfo) -> String {
    match p.ty.as_str() {
        "enum" if p.values.len() <= 6 => p
            .values
            .iter()
            .map(|v| format!("`.{v}`"))
            .collect::<Vec<_>>()
            .join(&format!(", {BREAK}")),
        "enum" => "option".into(),
        ty => ty.into(),
    }
}

/// A doc string of the schema as a sentence: a capital letter and a period.
pub(crate) fn sentence(doc: &str) -> String {
    let doc = doc.trim();
    let mut chars = doc.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let mut out: String = first.to_uppercase().chain(chars).collect();
    if !out.ends_with(['.', '!', '?', '…']) {
        out.push('.');
    }
    out
}

/// A zero-width space: a line may break there.
const BREAK: char = '\u{200B}';

/// A line never breaks before a period, even after a space, so "`.none`, `.cancel`" is one long word that
/// runs out of its line. A break is allowed there.
fn breakable(text: &str) -> String {
    text.replace(" .", &format!(" {BREAK}."))
        .replace(" `.", &format!(" {BREAK}`."))
        .replace("|.", &format!("|{BREAK}."))
}

/// A long name may break where a word of it starts, as in "Content|Unavailable|View".
fn words(name: &str) -> String {
    let mut out = String::new();
    let mut lower = false;
    for c in name.chars() {
        if lower && c.is_uppercase() {
            out.push(BREAK);
        }
        lower = c.is_lowercase();
        out.push(c);
    }
    out
}

/// Where a link of a page leads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Link {
    /// Another page of the documentation, by its id.
    Page(String),
    /// An address for the browser.
    Web(String),
    /// A place in the same page: nothing to do.
    Nowhere,
}

/// Follows the link `url` written in the page `from`.
pub fn resolve(from: &str, url: &str) -> Link {
    let target = url.split('#').next().unwrap_or_default();
    if target.is_empty() {
        return Link::Nowhere;
    }
    if let Some(reference) = target.strip_prefix("@/") {
        return website_link(reference, &url[target.len()..]);
    }
    if target.contains("://") || target.starts_with("mailto:") {
        return Link::Web(url.into());
    }
    if target == WIKI || page(target).is_some() {
        return Link::Page(target.into());
    }
    let Some(source) = page(from).and_then(|p| p.source.as_deref()) else {
        return Link::Nowhere;
    };
    let mut path: Vec<&str> = source.split('/').collect();
    path.pop();
    for part in target.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                path.pop();
            }
            part => path.push(part),
        }
    }
    let path = path.join("/");
    match pages()
        .iter()
        .find(|p| p.source.as_deref() == Some(path.as_str()))
    {
        Some(p) => Link::Page(p.id.clone()),
        None => Link::Web(format!("{REPOSITORY}{path}")),
    }
}

/// A link as the website writes it, `@/docs/start/install.md`: a guide is a page here, the rest is on the web.
fn website_link(reference: &str, anchor: &str) -> Link {
    let reference = reference.strip_suffix(".md").unwrap_or(reference);
    let folder = reference.strip_suffix("/_index");
    if reference.starts_with("docs/") {
        let id = folder.unwrap_or(reference);
        return match page(id) {
            Some(p) => Link::Page(p.id.clone()),
            None => Link::Nowhere,
        };
    }
    let file = match folder {
        Some(folder) => format!("{folder}/index.html"),
        None => format!("{reference}.html"),
    };
    Link::Web(format!("{WEBSITE}{file}{anchor}"))
}

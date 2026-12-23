//! The guides of the website, in English: a page of the window per Markdown file of `site/content/en/docs`.
//! Each folder is a section of the sidebar; its `_index.md` is its overview.

use crate::pages::{Page, Section};

include!(concat!(env!("OUT_DIR"), "/guides.rs"));

/// The folders of the guides and their section in the sidebar.
const FOLDERS: [(&str, Section); 6] = [
    ("start", Section::GetStarted),
    ("concepts", Section::Concepts),
    ("guides", Section::Guides),
    ("reference", Section::Reference),
    ("examples", Section::Examples),
    ("troubleshooting", Section::Troubleshooting),
];

/// Every guide, in the order of the sidebar: the overview of each folder, then its pages in the order of the
/// website. The website's own `docs/_index.md` is left out: the welcome page takes its place.
pub(crate) fn pages() -> Vec<Page> {
    let mut found: Vec<(Section, bool, i32, Page)> = SOURCES
        .iter()
        .filter_map(|(name, source)| {
            let (folder, file) = name.split_once('/')?;
            let &(_, section) = FOLDERS.iter().find(|f| f.0 == folder)?;
            let overview = file == "_index";
            // A Windows checkout may end its lines with `\r\n`.
            let source = source.replace("\r\n", "\n");
            let (front, body) = source.strip_prefix("---\n")?.split_once("\n---\n")?;
            let value = |key: &str| {
                front
                    .lines()
                    .filter_map(|l| l.split_once(':'))
                    .find(|(k, _)| k.trim() == key)
                    .map(|(_, v)| v.trim().trim_matches('"'))
                    .unwrap_or_default()
            };
            let title = value("title");
            let page = Page {
                id: if overview {
                    format!("docs/{folder}")
                } else {
                    format!("docs/{name}")
                },
                title: if overview { "Overview" } else { title }.into(),
                section,
                markdown: format!("# {title}\n\n{}\n\n{body}", value("summary")),
                source: Some(format!("site/content/en/docs/{name}.md")),
            };
            Some((section, !overview, value("order").parse().unwrap_or(1000), page))
        })
        .collect();
    found.sort_by(|a, b| (a.0, a.1, a.2, &a.3.title).cmp(&(b.0, b.1, b.2, &b.3.title)));
    found.into_iter().map(|(_, _, _, page)| page).collect()
}

//! Searching the pages: by name first (as typed, then letters in order, as Xcode's Open Quickly), then in
//! the text.

use crate::pages::{Page, pages};

/// The pages that answer `query`, the best first. Nothing for an empty query.
pub fn search(query: &str) -> Vec<&'static Page> {
    search_in(pages().iter(), query)
}

/// [`search`] among `all`: the built-in pages and those of the project's wiki.
pub(crate) fn search_in<'a>(all: impl Iterator<Item = &'a Page>, query: &str) -> Vec<&'a Page> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Vec::new();
    }
    let words: Vec<&str> = query.split_whitespace().collect();
    let mut hits: Vec<(u8, usize, &Page)> = all
        .filter_map(|p| score(p, &query, &words).map(|s| (s, p.title.len(), p)))
        .collect();
    hits.sort_by_key(|&(score, len, p)| (score, len, p.section));
    hits.into_iter().map(|(_, _, p)| p).collect()
}

/// Lower is better.
fn score(page: &Page, query: &str, words: &[&str]) -> Option<u8> {
    let title = page.title.to_lowercase();
    if title == query {
        Some(0)
    } else if title.starts_with(query) {
        Some(1)
    } else if title.contains(query) {
        Some(2)
    } else if query.len() >= 3 && in_order(&title, query) {
        Some(3)
    } else {
        let text = page.markdown.to_lowercase();
        words.iter().all(|w| text.contains(w)).then_some(4)
    }
}

/// Whether the letters of `query` appear in `title` in this order (`navsplit`: NavigationSplitView).
fn in_order(title: &str, query: &str) -> bool {
    let mut letters = title.chars();
    query
        .chars()
        .filter(|c| !c.is_whitespace())
        .all(|c| letters.any(|l| l == c))
}

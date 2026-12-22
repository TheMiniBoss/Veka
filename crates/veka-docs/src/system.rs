//! The system functions that `documentation.vk` calls.

use veka::lang::{System, Val};

use crate::pages::{Link, Section, WELCOME, page, pages, resolve};

/// `docsSections()`, `docsPage(id)`, `docsSearch(query)` and `docsResolve(from, url)`.
pub(crate) struct DocsSystem;

impl System for DocsSystem {
    fn call(&self, name: &str, args: &[Val]) -> Option<Result<Val, String>> {
        let text = |i: usize| match args.get(i) {
            Some(Val::Str(s)) => Ok(s.to_string()),
            _ => Err(format!("`{name}`: a text is expected")),
        };
        Some(match name {
            "docsSections" => Ok(groups(&pages().iter().collect::<Vec<_>>())),
            "docsSearch" => text(0).map(|q| groups(&crate::search(&q))),
            "docsPage" => text(0).map(|id| {
                let p = page(&id).or_else(|| page(WELCOME)).expect("the welcome page");
                Val::record([
                    ("id", Val::from(p.id.as_str())),
                    ("title", Val::from(p.title.as_str())),
                    ("markdown", Val::from(p.markdown.as_str())),
                ])
            }),
            "docsResolve" => text(0).and_then(|from| {
                let url = text(1)?;
                let (id, web) = match resolve(&from, &url) {
                    Link::Page(id) => (id.to_string(), String::new()),
                    Link::Web(web) => (String::new(), web),
                    Link::Nowhere => (String::new(), String::new()),
                };
                Ok(Val::record([("page", Val::from(id)), ("url", Val::from(web))]))
            }),
            _ => return None,
        })
    }
}

/// `[{ title, pages: [{ id, title }] }]`: the pages under their sections, the section of the first page first.
fn groups(found: &[&'static crate::pages::Page]) -> Val {
    let mut order: Vec<Section> = Vec::new();
    for p in found {
        if !order.contains(&p.section) {
            order.push(p.section);
        }
    }
    let groups: Vec<Val> = order
        .into_iter()
        .map(|section| {
            let rows: Vec<Val> = found
                .iter()
                .filter(|p| p.section == section)
                .map(|p| {
                    Val::record([
                        ("id", Val::from(p.id.as_str())),
                        ("title", Val::from(p.title.as_str())),
                    ])
                })
                .collect();
            Val::record([("title", Val::from(section.title())), ("pages", Val::from(rows))])
        })
        .collect();
    Val::from(groups)
}

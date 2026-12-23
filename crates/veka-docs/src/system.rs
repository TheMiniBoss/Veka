//! The system functions that `documentation.vk` calls.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use veka::lang::{System, Val};

use crate::pages::{Link, Page, Section, WELCOME, WIKI, page, pages, resolve};
use crate::wiki::{WikiPage, delete_wiki_page, new_wiki_page, save_wiki_page, wiki_pages};

/// `docsSections()`, `docsPage(id)`, `docsSearch(query)`, `docsResolve(from, url)` and, for the wiki,
/// `docsProject()`, `docsNewPage(title)`, `docsSave(path, markdown)` and `docsDelete(path)`; and, for the page
/// the app asks to show, `docsRequestSerial()` and `docsTakeRequest()`.
pub(crate) struct DocsSystem {
    /// The root of the open project.
    pub project: Rc<RefCell<Option<PathBuf>>>,
    pub request: Rc<Request>,
}

/// The page the app asks the window to show.
pub(crate) struct Request {
    /// Its id, until the window takes it.
    pub page: RefCell<String>,
    /// Counts the requests, so that the window sees a new one.
    pub serial: Cell<i64>,
}

impl DocsSystem {
    fn wiki(&self) -> Vec<WikiPage> {
        self.project
            .borrow()
            .as_deref()
            .map(wiki_pages)
            .unwrap_or_default()
    }

    /// The wiki's pages as pages of the window; an open project without any has the page to start one.
    fn wiki_as_pages(&self) -> Vec<Page> {
        let mut found: Vec<Page> = self.wiki().into_iter().map(as_page).collect();
        if found.is_empty() && self.project.borrow().is_some() {
            found.push(Page {
                title: "Start a wiki".into(),
                ..self.wiki_start(&[])
            });
        }
        found
    }

    /// The page `wiki`.
    fn wiki_start(&self, wiki: &[WikiPage]) -> Page {
        // The window writes these pages itself: they follow its language, unlike the guides.
        let tr = |key: &str| veka::ui::localized_format(key, &[]);
        let heading = |title: &str| format!("# {}\n\n", tr(title));
        let markdown = if self.project.borrow().is_none() {
            heading("Project Wiki")
                + &tr(
                    "Open a project to write its wiki. Its pages are Markdown files in the project's `Wiki` \
                       folder, so they go with its code.",
                )
        } else if wiki.is_empty() {
            heading("Start a wiki")
                + &tr(
                    "Keep the notes of this project here: its ideas, how it works, what to do next. Each page \
                       is a Markdown file in its `Wiki` folder, so it goes with the code.",
                )
                + "\n\n"
                + &tr("Choose the **+** button in the toolbar.")
        } else {
            let mut list = heading("Project Wiki");
            for p in wiki {
                let title = p.title.replace('[', "\\[").replace(']', "\\]");
                let file = p.path.file_name().unwrap_or_default().to_string_lossy();
                list.push_str(&format!("- [{title}](<{file}>)\n"));
            }
            list
        };
        Page {
            id: WIKI.into(),
            title: "Project Wiki".into(),
            section: Section::Wiki,
            markdown,
            source: None,
        }
    }

    /// The page `id` and, for a page of the wiki, its file. A page that is gone gives the welcome page.
    fn page(&self, id: &str) -> (Page, String) {
        if id == WIKI {
            return (self.wiki_start(&self.wiki()), String::new());
        }
        if id.starts_with("wiki/")
            && let Some(p) = self.wiki().into_iter().find(|p| p.id == id)
        {
            let path = p.path.to_string_lossy().into_owned();
            return (as_page(p), path);
        }
        let p = page(id).or_else(|| page(WELCOME)).expect("the welcome page");
        (p.clone(), String::new())
    }

    fn resolve(&self, from: &str, url: &str) -> Link {
        // A link of the wiki to another of its pages: `[Levels](Levels.md)`.
        if from == WIKI || from.starts_with("wiki/") {
            let target = url.split('#').next().unwrap_or_default();
            let target = target.strip_prefix("./").unwrap_or(target).replace("%20", " ");
            if let Some(stem) = target.strip_suffix(".md") {
                let id = format!("wiki/{stem}");
                if self.wiki().iter().any(|p| p.id == id) {
                    return Link::Page(id);
                }
            }
        }
        resolve(from, url)
    }

    /// `[{ title, pages: [{ id, title }] }]` of every page, in the order of the sidebar.
    fn sections(&self) -> Val {
        let wiki = self.wiki_as_pages();
        let mut all: Vec<&Page> = pages().iter().chain(&wiki).collect();
        all.sort_by_key(|p| p.section);
        groups(&all)
    }

    fn search(&self, query: &str) -> Val {
        let wiki: Vec<Page> = self.wiki().into_iter().map(as_page).collect();
        groups(&crate::search::search_in(pages().iter().chain(&wiki), query))
    }
}

fn as_page(p: WikiPage) -> Page {
    Page {
        id: p.id,
        title: p.title,
        section: Section::Wiki,
        markdown: p.markdown,
        source: None,
    }
}

impl System for DocsSystem {
    fn call(&self, name: &str, args: &[Val]) -> Option<Result<Val, String>> {
        let text = |i: usize| match args.get(i) {
            Some(Val::Str(s)) => Ok(s.to_string()),
            _ => Err(format!("`{name}`: a text is expected")),
        };
        // What went wrong, or nothing: the window shows it.
        let outcome = |r: Result<(), String>| Val::from(r.err().unwrap_or_default());
        Some(match name {
            "docsSections" => Ok(self.sections()),
            "docsRequestSerial" => Ok(Val::Int(self.request.serial.get())),
            "docsTakeRequest" => Ok(Val::from(self.request.page.take())),
            "docsSearch" => text(0).map(|q| self.search(&q)),
            "docsPage" => text(0).map(|id| {
                let (p, path) = self.page(&id);
                Val::record([
                    ("id", Val::from(p.id)),
                    ("title", Val::from(p.title)),
                    ("markdown", Val::from(p.markdown)),
                    ("path", Val::from(path)),
                ])
            }),
            "docsResolve" => text(0).and_then(|from| {
                let url = text(1)?;
                let (id, web) = match self.resolve(&from, &url) {
                    Link::Page(id) => (id, String::new()),
                    Link::Web(web) => (String::new(), web),
                    Link::Nowhere => (String::new(), String::new()),
                };
                Ok(Val::record([("page", Val::from(id)), ("url", Val::from(web))]))
            }),
            "docsProject" => Ok(Val::from(
                self.project
                    .borrow()
                    .as_deref()
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_default(),
            )),
            "docsNewPage" => text(0).map(|title| {
                let made = match self.project.borrow().as_deref() {
                    Some(root) => new_wiki_page(root, &title),
                    None => Err("Open a project first.".into()),
                };
                let (id, path, markdown, error) = match made {
                    Ok(p) => (
                        p.id,
                        p.path.to_string_lossy().into_owned(),
                        p.markdown,
                        String::new(),
                    ),
                    Err(e) => (String::new(), String::new(), String::new(), e),
                };
                Val::record([
                    ("id", Val::from(id)),
                    ("path", Val::from(path)),
                    ("markdown", Val::from(markdown)),
                    ("error", Val::from(error)),
                ])
            }),
            "docsSave" => text(0).and_then(|path| {
                let markdown = text(1)?;
                Ok(outcome(save_wiki_page(Path::new(&path), &markdown)))
            }),
            "docsDelete" => text(0).map(|path| outcome(delete_wiki_page(Path::new(&path)))),
            _ => return None,
        })
    }
}

/// `[{ title, pages: [{ id, title }] }]`: the pages under their sections, the section of the first page first.
fn groups(found: &[&Page]) -> Val {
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

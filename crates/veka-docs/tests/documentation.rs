use std::collections::HashSet;
use std::path::{Path, PathBuf};

use veka::lang::Program;
use veka::ui::prelude::*;
use veka::ui::{InputEvent, PointerButton};
use veka_docs::{
    Link, Section, WELCOME, delete_wiki_page, new_wiki_page, page, pages, resolve, save_wiki_page, search,
    wiki_pages,
};

#[test]
fn every_page_has_its_own_id_and_a_title() {
    let mut ids = HashSet::new();
    for p in pages() {
        assert!(ids.insert(&p.id), "{} twice", p.id);
        assert!(!p.title.is_empty(), "{}", p.id);
        assert!(p.markdown.starts_with("# "), "{}", p.id);
    }
    for section in Section::ALL {
        assert!(pages().iter().any(|p| p.section == section), "{section:?}");
    }
    assert_eq!(pages()[0].id, WELCOME);
}

/// The reference comes from the doc strings of the schema, shown as they are.
#[test]
fn the_reference_has_the_parameters_of_each_view() {
    let button = &page("view/Button").expect("Button").markdown;
    assert!(button.contains("## Parameters"), "{button}");
    // One paragraph per parameter: a table does not fit a narrow window.
    assert!(
        button.contains("\n**`title`** · string · Optional\\\nLabel.\n"),
        "{button}"
    );
    assert!(button.contains("**`action`** · action · Required"), "{button}");
    let title = &page("view/ContentUnavailableView")
        .expect("ContentUnavailableView")
        .markdown;
    assert!(
        title.starts_with("# Content\u{200B}Unavailable\u{200B}View\n"),
        "{title}"
    );
    assert!(
        page("modifier/padding")
            .expect("padding")
            .markdown
            .contains("**Modifier**")
    );
}

/// The reference is in English (the schema's doc strings).
#[test]
fn the_reference_has_no_french() {
    for p in pages()
        .iter()
        .filter(|p| matches!(p.section, Section::Views | Section::Modifiers))
    {
        let accented = p.markdown.chars().find(|c| "éèêàçùûîïô".contains(*c));
        assert_eq!(accented, None, "{}: {}", p.id, p.markdown);
    }
}

/// Every link written in a page leads to a page or to the web.
#[test]
fn no_link_leads_nowhere() {
    use pulldown_cmark::{Event, Parser, Tag};
    for p in pages() {
        for event in Parser::new(&p.markdown) {
            if let Event::Start(Tag::Link { dest_url, .. } | Tag::Image { dest_url, .. }) = event
                && !dest_url.starts_with('#')
            {
                assert_ne!(resolve(&p.id, &dest_url), Link::Nowhere, "{}: {dest_url}", p.id);
            }
        }
    }
}

/// No page has raw HTML, which `MarkdownView` leaves out.
#[test]
fn no_text_is_lost_as_html() {
    use pulldown_cmark::{Event, Options, Parser};
    for p in pages() {
        for event in Parser::new_ext(&p.markdown, Options::ENABLE_TABLES) {
            assert!(
                !matches!(event, Event::Html(_) | Event::InlineHtml(_)),
                "{}: {event:?}",
                p.id
            );
        }
    }
}

#[test]
fn links_are_followed_from_the_file_of_the_page() {
    assert_eq!(
        resolve("guide/README", "layout.md"),
        Link::Page("guide/layout".into())
    );
    assert_eq!(
        resolve("guide/layout", "components.md#buttons"),
        Link::Page("guide/components".into())
    );
    assert_eq!(
        resolve("guide/README", "../DESIGN_CHECK.md"),
        Link::Page("guide/design-check".into())
    );
    assert_eq!(
        resolve("guide/design-check", "guidelines/README.md"),
        Link::Page("guide/README".into())
    );
    assert_eq!(resolve(WELCOME, "view/Button"), Link::Page("view/Button".into()));
    assert_eq!(resolve(WELCOME, "wiki"), Link::Page("wiki".into()));
    assert_eq!(
        resolve("guide/README", "../../site/assets/img/mark-color.png"),
        Link::Web("https://github.com/TheMiniBoss/Veka/blob/main/site/assets/img/mark-color.png".into())
    );
    assert_eq!(
        resolve("guide/layout", "https://veka.dev/a#b"),
        Link::Web("https://veka.dev/a#b".into())
    );
    assert_eq!(resolve("guide/layout", "#spacing"), Link::Nowhere);
}

/// Every page of `site/content/en/docs` but the site's hub is a page of the window.
#[test]
fn the_guides_of_the_website_are_pages() {
    fn markdown_files(dir: &Path, found: &mut Vec<String>, prefix: &str) {
        for entry in std::fs::read_dir(dir).expect("the guides").flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if entry.path().is_dir() {
                markdown_files(&entry.path(), found, &format!("{prefix}{name}/"));
            } else if let Some(stem) = name.strip_suffix(".md") {
                found.push(format!("{prefix}{stem}"));
            }
        }
    }
    let mut files = Vec::new();
    markdown_files(&site().join("en/docs"), &mut files, "docs/");
    files.retain(|f| f != "docs/_index");
    assert!(files.len() > 50, "{files:?}");
    for file in &files {
        let id = file.strip_suffix("/_index").unwrap_or(file);
        let p = page(id).unwrap_or_else(|| panic!("{file} is not a page"));
        assert!(p.markdown.starts_with("# "), "{id}");
        assert!(!p.markdown.contains("\n---\n"), "{id} shows its front matter");
    }
    let guides = pages().iter().filter(|p| p.id.starts_with("docs/")).count();
    assert_eq!(guides, files.len());
    // Each folder starts with its overview, then its pages in the order of the website.
    let start: Vec<(&str, &str)> = pages()
        .iter()
        .filter(|p| p.section == Section::GetStarted)
        .map(|p| (p.id.as_str(), p.title.as_str()))
        .collect();
    assert_eq!(
        start,
        [
            ("docs/start", "Overview"),
            ("docs/start/install", "Install Veka"),
            ("docs/start/first-window", "Your first window"),
        ]
    );
    let install = &page("docs/start/install").expect("install").markdown;
    assert!(
        install.starts_with("# Install Veka\n\nWith the installer, or by building from source.\n"),
        "{install}"
    );
}

fn site() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../site/content")
}

/// The guides link to each other as the website does, `@/docs/…`; the rest of the website is on the web.
#[test]
fn links_of_the_website_are_followed() {
    let from = "docs/start";
    assert_eq!(
        resolve(from, "@/docs/start/install.md"),
        Link::Page("docs/start/install".into())
    );
    assert_eq!(
        resolve(from, "@/docs/guides/_index.md"),
        Link::Page("docs/guides".into())
    );
    assert_eq!(
        resolve(from, "@/design/abstract-waves-controls.md#essayer"),
        Link::Web("https://theminiboss.github.io/Veka/fr/design/abstract-waves-controls.html#essayer".into())
    );
    assert_eq!(
        resolve(from, "@/downloads/_index.md"),
        Link::Web("https://theminiboss.github.io/Veka/fr/downloads/index.html".into())
    );
    assert_eq!(resolve(from, "@/docs/no-such-page.md"), Link::Nowhere);
}

/// The website is in French outside the guides: each link of a guide there has its page.
#[test]
fn the_guides_link_to_pages_the_website_has() {
    use pulldown_cmark::{Event, Parser, Tag};
    for p in pages().iter().filter(|p| p.id.starts_with("docs/")) {
        for event in Parser::new(&p.markdown) {
            if let Event::Start(Tag::Link { dest_url, .. }) = event
                && let Some(target) = dest_url.strip_prefix("@/")
            {
                let file = site()
                    .join("fr")
                    .join(target.split('#').next().unwrap_or_default());
                assert!(file.is_file(), "{}: {dest_url}", p.id);
            }
        }
    }
}

#[test]
fn search_finds_names_first_then_text() {
    let ids = |q| search(q).iter().map(|p| p.id.as_str()).collect::<Vec<_>>();
    assert_eq!(ids("button")[0], "view/Button");
    assert_eq!(ids("navsplit")[0], "view/NavigationSplitView");
    assert!(ids("VG-ALERT-02").iter().any(|id| id.starts_with("guide/")));
    assert!(ids("  ").is_empty());
    assert!(ids("zzzzqqq").is_empty());
}

/// The texts of the page shown, right of the list of pages.
fn page_texts(surface: &Surface) -> Vec<(String, Rect)> {
    surface
        .texts()
        .into_iter()
        .zip(surface.rects_of("Text"))
        .filter(|(_, r)| r.x() >= 240.0)
        .collect()
}

/// No text of a reference page, or of a table of a guide, is drawn over another or runs past the right edge
/// of the window: at the smallest and the default size of the window, and on the Learn page of the hub. The
/// rest of a guide has code blocks, which scroll sideways.
#[test]
fn pages_fit_their_window() {
    veka::app::install_monospace_font();
    let mut broken = Vec::new();
    for (view, width, height) in [
        ("Documentation", 640.0, 420.0),
        ("Documentation", 1040.0, 720.0),
        ("Embedded", 549.0, 480.0),
        ("Embedded", 829.0, 680.0),
    ] {
        let docs = veka_docs::Documentation::new();
        let mut surface = Surface::new(docs.program().view(view));
        surface.resize(Size::new(width, height), 1.0);
        for p in pages() {
            docs.show(&p.id);
            frames(&mut surface);
            let mut texts = page_texts(&surface);
            if !matches!(p.section, Section::Views | Section::Modifiers) {
                let tables = surface.rects_of("Grid");
                texts.retain(|(_, r)| tables.iter().any(|t| t.contains(r.origin)));
            }
            for (i, (a, ra)) in texts.iter().enumerate() {
                if ra.max_x() > width + 0.5 {
                    broken.push(format!("{view} {width} {}: {a:?} cut at {}", p.id, ra.max_x()));
                }
                for (b, rb) in &texts[i + 1..] {
                    let x = ra.max_x().min(rb.max_x()) - ra.x().max(rb.x());
                    let y = ra.max_y().min(rb.max_y()) - ra.y().max(rb.y());
                    if x > 1.0 && y > 1.0 {
                        broken.push(format!("{view} {width} {}: {a:?} over {b:?}", p.id));
                    }
                }
            }
        }
    }
    assert!(
        broken.is_empty(),
        "{} problems, first: {:#?}",
        broken.len(),
        &broken[..broken.len().min(12)]
    );
}

fn window(program: &Program) -> Surface {
    let mut surface = Surface::new(program.view("Documentation"));
    surface.resize(Size::new(1040.0, 720.0), 1.0);
    frames(&mut surface);
    surface
}

fn frames(surface: &mut Surface) {
    surface.frame();
    surface.frame();
    assert_eq!(Program::take_runtime_error(), None);
}

/// Clicks the first text `label` of the window.
fn click(surface: &mut Surface, label: &str) {
    let texts = surface.texts();
    let i = texts
        .iter()
        .position(|t| t == label)
        .unwrap_or_else(|| panic!("{label} in {texts:?}"));
    let position = surface.rects_of("Text")[i].center();
    for event in [
        InputEvent::PointerDown {
            position,
            button: PointerButton::Primary,
        },
        InputEvent::PointerUp {
            position,
            button: PointerButton::Primary,
        },
    ] {
        surface.handle(event);
    }
    frames(surface);
}

fn shows(surface: &Surface, text: &str) -> bool {
    surface.texts().iter().any(|t| t.contains(text))
}

#[test]
fn the_window_shows_the_page_picked_and_goes_back() {
    let program = veka_docs::Documentation::new().program().clone();
    assert!(program.errors().is_empty(), "{:?}", program.errors());
    let mut s = window(&program);
    assert!(
        shows(&s, "Everything you need to build a Veka app"),
        "{:?}",
        s.texts()
    );
    click(&mut s, "Install Veka");
    assert!(shows(&s, "The simplest way, without Rust"), "{:?}", s.texts());
    let command_bracket = |s: &mut Surface, key| {
        for pressed in [true, false] {
            s.handle(InputEvent::Key {
                key: KeyEquivalent::Character(key),
                modifiers: Modifiers::COMMAND,
                pressed,
                repeat: false,
            });
        }
        frames(s);
    };
    command_bracket(&mut s, '[');
    assert!(
        shows(&s, "Everything you need to build a Veka app"),
        "{:?}",
        s.texts()
    );
    command_bracket(&mut s, ']');
    assert!(shows(&s, "The simplest way, without Rust"), "{:?}", s.texts());
    command(&mut s, KeyEquivalent::ArrowLeft);
    assert!(
        shows(&s, "Everything you need to build a Veka app"),
        "{:?}",
        s.texts()
    );
    command(&mut s, KeyEquivalent::ArrowRight);
    assert!(shows(&s, "The simplest way, without Rust"), "{:?}", s.texts());
}

/// Command and `key` (Ctrl on Windows).
fn command(surface: &mut Surface, key: KeyEquivalent) {
    for pressed in [true, false] {
        surface.handle(InputEvent::Key {
            key,
            modifiers: Modifiers::COMMAND,
            pressed,
            repeat: false,
        });
    }
    frames(surface);
}

/// A project folder of its own, removed at the end.
struct Folder(std::path::PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("veka-docs-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("a folder");
        Folder(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn wiki_pages_are_the_markdown_files_of_the_project() {
    let project = Folder::new("files");
    assert!(wiki_pages(&project.0).is_empty());
    let levels = new_wiki_page(&project.0, "  Levels:  one / two ").expect("made");
    assert_eq!(levels.id, "wiki/Levels-one-two");
    assert_eq!(levels.title, "Levels: one / two");
    assert_eq!(levels.path, project.0.join("Wiki").join("Levels-one-two.md"));
    let home = new_wiki_page(&project.0, "Home").expect("made");
    assert_eq!(
        new_wiki_page(&project.0, "Home"),
        Err("A page with this name already exists.".into())
    );
    assert!(new_wiki_page(&project.0, " ../ ").is_err());
    assert_eq!(
        new_wiki_page(&project.0, "con").expect("made").id,
        "wiki/Page-con"
    );
    save_wiki_page(&home.path, "# Start here\n").expect("saved");
    std::fs::write(project.0.join("Wiki/notes.txt"), "not a page").expect("written");
    let titles: Vec<String> = wiki_pages(&project.0).into_iter().map(|p| p.title).collect();
    assert_eq!(titles, ["Start here", "con", "Levels: one / two"]);
    delete_wiki_page(&levels.path).expect("deleted");
    assert_eq!(wiki_pages(&project.0).len(), 2);
    // A page deleted meanwhile is not made again, and nothing outside the wiki is touched.
    assert!(save_wiki_page(&levels.path, "back").is_err());
    let manifest = project.0.join("Game.veka");
    std::fs::write(&manifest, "manifest").expect("written");
    assert!(save_wiki_page(&manifest, "overwritten").is_err());
    assert!(delete_wiki_page(&manifest).is_err());
    assert_eq!(std::fs::read_to_string(&manifest).expect("kept"), "manifest");
}

#[test]
fn the_window_writes_the_wiki_of_the_project() {
    let project = Folder::new("window");
    let documentation = veka_docs::Documentation::new();
    let program = documentation.program().clone();
    assert!(program.errors().is_empty(), "{:?}", program.errors());
    let mut s = window(&program);
    assert!(!s.texts().iter().any(|t| t == "Start a wiki"));
    documentation.set_project(Some(&project.0));
    frames(&mut s);
    click(&mut s, "Start a wiki");
    assert!(
        shows(&s, "Keep the notes of this project here"),
        "{:?}",
        s.texts()
    );
    new_wiki_page(&project.0, "Home").expect("made");
    documentation.set_project(None);
    documentation.set_project(Some(&project.0));
    frames(&mut s);
    click(&mut s, "Home");
    // ⌘E edits the page; what one types is saved.
    for pressed in [true, false] {
        s.handle(InputEvent::Key {
            key: KeyEquivalent::Character('e'),
            modifiers: Modifiers::COMMAND,
            pressed,
            repeat: false,
        });
    }
    frames(&mut s);
    let editor = s.rects_of("TextEditorFrame")[0].center();
    for event in [
        InputEvent::PointerDown {
            position: editor,
            button: PointerButton::Primary,
        },
        InputEvent::PointerUp {
            position: editor,
            button: PointerButton::Primary,
        },
    ] {
        s.handle(event);
    }
    frames(&mut s);
    for c in "Zz".chars() {
        s.handle(InputEvent::Char(c));
        frames(&mut s);
    }
    let saved = std::fs::read_to_string(project.0.join("Wiki/Home.md")).expect("the page");
    assert!(saved.contains("Zz") && saved.contains("# Home"), "{saved:?}");
    // Leaving the page ends the edit: nothing more is written to it.
    click(&mut s, "Welcome");
    assert!(s.rects_of("TextEditorFrame").is_empty());
    assert_eq!(
        std::fs::read_to_string(project.0.join("Wiki/Home.md")).expect("the page"),
        saved
    );
}

#[test]
fn a_link_of_the_preview_opens_its_page() {
    let project = Folder::new("preview");
    std::fs::create_dir_all(project.0.join("Wiki")).expect("the wiki");
    std::fs::write(
        project.0.join("Wiki/Home.md"),
        "# Home\n\n[Go to the levels](Levels.md)\n",
    )
    .expect("written");
    std::fs::write(project.0.join("Wiki/Levels.md"), "# Levels\n\nMind the traps.\n").expect("written");
    let documentation = veka_docs::Documentation::new();
    documentation.set_project(Some(&project.0));
    let mut s = window(documentation.program());
    click(&mut s, "Home");
    command(&mut s, KeyEquivalent::Character('e'));
    assert!(!s.rects_of("TextEditorFrame").is_empty());
    click(&mut s, "Go to the levels");
    assert!(shows(&s, "Mind the traps."), "{:?}", s.texts());
    assert!(s.rects_of("TextEditorFrame").is_empty());
}

/// The field of the New Page dialog takes the typing as soon as the dialog opens.
#[test]
fn the_new_page_dialog_takes_the_typing() {
    let project = Folder::new("dialog");
    let documentation = veka_docs::Documentation::new();
    documentation.set_project(Some(&project.0));
    let mut s = window(documentation.program());
    click_button(&mut s, "New Page");
    for c in "Levels".chars() {
        s.handle(InputEvent::Char(c));
        frames(&mut s);
    }
    press(&mut s, KeyEquivalent::Enter);
    assert!(project.0.join("Wiki/Levels.md").is_file(), "{:?}", s.texts());
}

/// Clicks the button read out as `label`: the toolbar's buttons show only their icon.
fn click_button(surface: &mut Surface, label: &str) {
    let bounds = surface
        .accessibility_update()
        .nodes
        .iter()
        // The buttons of a closed sheet wait outside the window.
        .find(|(_, n)| n.label() == Some(label) && n.bounds().is_some_and(|b| b.x0 >= 0.0))
        .and_then(|(_, n)| n.bounds())
        .unwrap_or_else(|| panic!("the {label} button"));
    let position = Point::new(
        ((bounds.x0 + bounds.x1) / 2.0) as f32,
        ((bounds.y0 + bounds.y1) / 2.0) as f32,
    );
    for event in [
        InputEvent::PointerDown {
            position,
            button: PointerButton::Primary,
        },
        InputEvent::PointerUp {
            position,
            button: PointerButton::Primary,
        },
    ] {
        surface.handle(event);
    }
    frames(surface);
}

/// A key on its own.
fn press(surface: &mut Surface, key: KeyEquivalent) {
    for pressed in [true, false] {
        surface.handle(InputEvent::Key {
            key,
            modifiers: Modifiers::NONE,
            pressed,
            repeat: false,
        });
    }
    frames(surface);
}

/// The window's own words follow the language; the pages stay in English.
#[test]
fn the_window_speaks_french() {
    let program = veka_docs::Documentation::new().program().clone();
    let mut s = Surface::new(program.view("Documentation").locale(Locale::new("fr")));
    s.resize(Size::new(1040.0, 720.0), 1.0);
    frames(&mut s);
    // The search field's prompt is not a text of the window: a screen reader reads it.
    let nodes = s.accessibility_update().nodes;
    assert!(nodes.iter().any(|(_, n)| n.placeholder() == Some("Rechercher")));
    for word in ["Bienvenue", "Commencer", "Vue d’ensemble"] {
        assert!(s.texts().iter().any(|t| t == word), "{word} in {:?}", s.texts());
    }
    assert!(s.texts().iter().any(|t| t == "Install Veka"));
}

/// The kind of a reference page is named as on the Quick Help card, in the window's language.
#[test]
fn reference_pages_name_their_kind_in_french() {
    for (page, kind) in [
        ("view/Text", "Vue"),
        ("modifier/padding", "Modificateur, écrit après une vue"),
    ] {
        let docs = veka_docs::Documentation::new();
        docs.show(page);
        let program = docs.program().clone();
        let mut s = Surface::new(program.view("Documentation").locale(Locale::new("fr")));
        s.resize(Size::new(1040.0, 720.0), 1.0);
        frames(&mut s);
        assert!(
            s.texts()
                .iter()
                .any(|t| t == kind || t.starts_with(&format!("{kind} :"))),
            "{page}: {:?}",
            s.texts()
        );
    }
}

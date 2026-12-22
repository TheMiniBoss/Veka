use std::collections::HashSet;

use veka::lang::Program;
use veka::ui::prelude::*;
use veka::ui::{InputEvent, PointerButton};
use veka_docs::{Link, Section, WELCOME, page, pages, resolve, search};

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
    assert!(button.contains("| `title` |"), "{button}");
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
    assert_eq!(resolve("guide/README", "layout.md"), Link::Page("guide/layout"));
    assert_eq!(
        resolve("guide/layout", "components.md#buttons"),
        Link::Page("guide/components")
    );
    assert_eq!(
        resolve("guide/README", "../DESIGN_CHECK.md"),
        Link::Page("guide/design-check")
    );
    assert_eq!(
        resolve("guide/design-check", "guidelines/README.md"),
        Link::Page("guide/README")
    );
    assert_eq!(resolve(WELCOME, "view/Button"), Link::Page("view/Button"));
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

#[test]
fn search_finds_names_first_then_text() {
    let ids = |q| search(q).iter().map(|p| p.id.as_str()).collect::<Vec<_>>();
    assert_eq!(ids("button")[0], "view/Button");
    assert_eq!(ids("navsplit")[0], "view/NavigationSplitView");
    assert!(ids("VG-ALERT-02").iter().any(|id| id.starts_with("guide/")));
    assert!(ids("  ").is_empty());
    assert!(ids("zzzzqqq").is_empty());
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
    let program = veka_docs::program();
    assert!(program.errors().is_empty(), "{:?}", program.errors());
    let mut s = window(&program);
    assert!(
        shows(&s, "Everything you need to build a Veka app"),
        "{:?}",
        s.texts()
    );
    click(&mut s, "Overview");
    assert!(shows(&s, "Use these guidelines"), "{:?}", s.texts());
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
    assert!(shows(&s, "Use these guidelines"), "{:?}", s.texts());
}

//! `WebView` and `WebBrowser`, without an engine: what they ask of it, the hole they leave, who gets the click.

use std::cell::RefCell;
use std::rc::Rc;

use veka_graphics::{BlendMode, DrawCommand};
use veka_ui::prelude::*;
use veka_ui::web::{ProfileCommand, set_web_engine};
use veka_ui::{InputEvent, PointerButton};

const SIZE: Size = Size::new(800.0, 600.0);

fn surface(view: impl View) -> Surface {
    set_web_engine(true);
    let mut s = Surface::new(view);
    s.resize(SIZE, 1.0);
    s.frame();
    s
}

fn click(s: &mut Surface, p: Point) {
    let button = PointerButton::Primary;
    s.handle(InputEvent::PointerMoved { position: p });
    s.handle(InputEvent::PointerDown { position: p, button });
    s.handle(InputEvent::PointerUp { position: p, button });
    s.frame();
}

fn ready(page: &WebPage, url: &str) {
    page.update_info(|i| {
        i.url = url.into();
        i.is_ready = true;
        i.is_loading = false;
    });
}

/// Three seconds: what opens is open.
fn settle(s: &mut Surface) {
    for n in 1..=60 {
        s.frame_at(veka_foundation::Instant::from_nanos(n * 50_000_000));
    }
}

fn asked(page: &WebPage) -> Vec<String> {
    page.take_commands().iter().map(|c| format!("{c:?}")).collect()
}

/// The buttons of the bar.
fn buttons(s: &Surface) -> Vec<Rect> {
    let mut all = s.rects_of("Button");
    all.retain(|r| r.y() >= 0.0 && r.max_y() < 50.0);
    all
}

fn holes(s: &Surface) -> usize {
    let hole = |c: &&DrawCommand| matches!(c, DrawCommand::PushGroup { blend, .. } if *blend == BlendMode::DestinationOut);
    s.draw_list().commands.iter().filter(hole).count()
}

#[test]
fn the_page_shows_through_a_hole_once_ready() {
    let page = WebPage::with_url("https://veka.dev");
    let mut s = surface(VStack![Text("Title").frame_height(50.0), WebView(&page)].padding(10.0));
    let places = s.web_pages();
    assert_eq!(places.len(), 1);
    let rect = places[0].rect;
    assert_eq!(rect.width(), 780.0);
    assert_eq!(holes(&s), 0, "painted until the engine shows the page");
    assert!(s.web_page_at(rect.center()).is_none());
    ready(&page, "https://veka.dev/");
    s.frame();
    assert_eq!(
        holes(&s),
        2,
        "in the content, and in the background of the window under it"
    );
    assert_eq!(s.web_page_at(rect.center()), Some(page));
    assert!(s.web_page_at(Point::new(20.0, 20.0)).is_none());
}

#[test]
fn a_view_over_the_page_keeps_its_clicks() {
    let page = WebPage::new();
    ready(&page, "");
    let clicks = Rc::new(RefCell::new(0));
    let (p, c) = (page.clone(), clicks.clone());
    let mut s = surface(component(move || {
        let c = c.clone();
        ZStack![WebView(&p), Button("Over", move || *c.borrow_mut() += 1)]
    }));
    let b = s.rects_of("Button")[0].center();
    assert!(s.web_page_at(b).is_none());
    assert!(s.web_page_at(Point::new(5.0, 5.0)).is_some());
    click(&mut s, b);
    assert_eq!(*clicks.borrow(), 1);
}

#[test]
fn an_open_sheet_keeps_the_pointer_and_its_own_page() {
    let (page, inner) = (WebPage::new(), WebPage::new());
    ready(&page, "");
    ready(&inner, "");
    let (p, i) = (page.clone(), inner.clone());
    let mut s = surface(component(move || {
        let open = State::new(true);
        WebView(&p).sheet(open, WebView(&i).frame(300.0, 200.0))
    }));
    settle(&mut s);
    let pages: Vec<WebPage> = s.web_pages().into_iter().map(|w| w.page).collect();
    assert_eq!(pages, [page, inner.clone()], "the sheet's page is in front");
    let center = Point::new(SIZE.width / 2.0, SIZE.height / 2.0);
    assert_eq!(s.web_page_at(center), Some(inner));
    assert!(
        s.web_page_at(Point::new(5.0, 5.0)).is_none(),
        "the click closes the sheet"
    );
}

#[test]
fn a_failed_page_says_why_and_tries_again() {
    let page = WebPage::with_url("https://nowhere.example");
    let mut s = surface(WebView(&page));
    page.take_commands();
    page.update_info(|i| i.error = Some("No such site".into()));
    s.frame();
    assert!(s.texts().iter().any(|t| t == "No such site"), "{:?}", s.texts());
    assert!(s.web_pages().is_empty());
    let b = s.rects_of("Button")[0].center();
    click(&mut s, b);
    assert_eq!(asked(&page), ["Reload"]);
}

#[test]
fn a_bound_address_goes_both_ways() {
    let seen = Rc::new(RefCell::new(None));
    let keep = seen.clone();
    let mut s = surface(component(move || {
        let url = State::new("https://a.example/".to_string());
        keep.replace(Some(url));
        WebViewAt(url, WebProfile::default())
    }));
    let url = seen.borrow().unwrap();
    let page = s.web_pages()[0].page.clone();
    assert_eq!(asked(&page), ["Load(\"https://a.example/\")"]);
    // A link clicked in the page.
    ready(&page, "https://a.example/next");
    s.frame();
    s.frame();
    assert_eq!(url.get(), "https://a.example/next");
    assert_eq!(asked(&page), [""; 0], "what the page said is not asked back");
    url.set("https://b.example/".into());
    s.frame();
    assert_eq!(asked(&page), ["Load(\"https://b.example/\")"]);
    assert_eq!(s.web_pages()[0].page, page, "the same page");
}

#[test]
fn a_fixed_address_is_opened_once() {
    let url = || Bind::new(|| "https://a.example/".to_string(), |_| {});
    let tick = Rc::new(RefCell::new(None));
    let keep = tick.clone();
    let mut s = surface(component(move || {
        let n = State::new(0);
        keep.replace(Some(n));
        let id = n.get().to_string();
        VStack![
            Text(id),
            WebBrowserAt(url(), WebProfile::default(), |b| b.extensions(false))
        ]
    }));
    let page = s.web_pages()[0].page.clone();
    assert_eq!(asked(&page), ["Load(\"https://a.example/\")"]);
    ready(&page, "https://a.example/next");
    s.frame();
    tick.borrow().unwrap().set(1);
    s.frame();
    s.frame();
    assert_eq!(asked(&page), [""; 0], "a link clicked stays open");
}

#[test]
fn the_bar_goes_to_an_address_or_searches() {
    let page = WebPage::new();
    ready(&page, "https://veka.dev/");
    let mut s = surface(WebBrowser(&page).search_engine("https://s.example/?q=%s"));
    let field = s.rects_of("TextField")[0].center();
    for (typed, url) in [
        ("lyoka.dev", "https://lyoka.dev"),
        ("two words", "https://s.example/?q=two%20words"),
    ] {
        click(&mut s, field);
        key(&mut s, veka_foundation::Key::Character('a'), Modifiers::COMMAND);
        typed.chars().for_each(|c| {
            s.handle(InputEvent::Char(c));
        });
        key(&mut s, veka_foundation::Key::Enter, Modifiers::NONE);
        s.frame();
        assert_eq!(asked(&page), [format!("Load({url:?})")]);
    }
}

fn key(s: &mut Surface, key: veka_foundation::Key, modifiers: Modifiers) {
    for pressed in [true, false] {
        s.handle(InputEvent::Key {
            key,
            modifiers,
            pressed,
            repeat: false,
        });
    }
}

#[test]
fn the_extensions_are_listed_and_turned_off() {
    let profile = WebProfile::named("extensions-test");
    let page = WebPage::with_profile(profile.clone());
    ready(&page, "https://veka.dev/");
    profile.update_info(|i| {
        i.extensions.push(WebExtension {
            id: "blocker".into(),
            name: "Ad Blocker".into(),
            version: "1.0".into(),
            enabled: true,
            settings_url: None,
            error: None,
        })
    });
    let mut s = surface(WebBrowser(&page));
    let button = *buttons(&s).last().unwrap();
    click(&mut s, button.center());
    settle(&mut s);
    assert!(s.texts().iter().any(|t| t == "Ad Blocker"), "{:?}", s.texts());
    let toggle = s.rects_of("Toggle")[0];
    click(&mut s, Point::new(toggle.max_x() - 12.0, toggle.center().y));
    assert_eq!(
        profile.take_commands(),
        [ProfileCommand::EnableExtension("blocker".into(), false)]
    );
    assert!(!profile.extensions()[0].enabled);
}

#[test]
fn a_private_browser_has_no_extensions_button() {
    let count = |p: WebProfile| buttons(&surface(WebBrowser(&WebPage::with_profile(p)))).len();
    assert_eq!(count(WebProfile::default()), count(WebProfile::private()) + 1);
}

#[test]
fn without_an_engine_the_view_says_so() {
    let page = WebPage::new();
    let mut s = surface(Text(""));
    set_web_engine(false);
    s.set_root(WebView(&page));
    s.frame();
    assert!(s.texts().iter().any(|t| t == "Web pages do not show here"));
}

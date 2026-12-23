//! Navigation: the toolbar and its placements, `NavigationStack`, `NavigationSplitView` and `.searchable`.

use std::cell::RefCell;
use std::rc::Rc;

use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

fn surface(view: impl View + 'static) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(700.0, 500.0), 1.0);
    settle(&mut s);
    s
}

thread_local! {
    /// The time of the frames: a second goes by in each `settle`, so that the slides end.
    static CLOCK: std::cell::Cell<u64> = const { std::cell::Cell::new(1_000_000_000) };
}

fn settle(s: &mut Surface) {
    for _ in 0..60 {
        let t = CLOCK.with(|c| {
            c.set(c.get() + 16_666_667);
            c.get()
        });
        s.frame_at(veka_foundation::Instant::from_nanos(t));
    }
}

/// The rect of a text on screen (not one of a hidden page).
fn shown(s: &Surface, t: &str) -> Option<Rect> {
    let texts = s.texts();
    let rects = s.rects_of("Text");
    texts
        .iter()
        .zip(rects)
        .find(|(x, r)| *x == t && r.width() > 0.0 && r.height() > 0.0 && r.x() >= 0.0 && r.max_x() <= 700.0)
        .map(|(_, r)| r)
}

fn click_at(s: &mut Surface, p: Point) {
    s.handle(InputEvent::PointerDown {
        position: p,
        button: PointerButton::Primary,
    });
    s.handle(InputEvent::PointerUp {
        position: p,
        button: PointerButton::Primary,
    });
    settle(s);
}

fn click(s: &mut Surface, t: &str) {
    let r = shown(s, t).unwrap_or_else(|| panic!("{t} in {:?}", s.texts()));
    click_at(s, r.center());
}

fn key(s: &mut Surface, key: KeyEquivalent, modifiers: Modifiers) {
    for pressed in [true, false] {
        s.handle(InputEvent::Key {
            key,
            modifiers,
            pressed,
            repeat: false,
        });
    }
    settle(s);
}

#[test]
fn les_elements_vont_a_leur_place_dans_la_barre() {
    let v = Text("Page").toolbar(vec![
        Button("Middle", || {}),
        ToolbarItem(ToolbarItemPlacement::PrimaryAction, Button("Main", || {})),
        ToolbarItem(ToolbarItemPlacement::Navigation, Button("Back", || {})),
    ]);
    let s = surface(v);
    let (back, middle, main) = (
        shown(&s, "Back").unwrap(),
        shown(&s, "Middle").unwrap(),
        shown(&s, "Main").unwrap(),
    );
    assert!(
        back.max_x() < middle.x() && middle.max_x() < main.x(),
        "{back:?} {middle:?} {main:?}"
    );
    assert!(main.max_x() > 600.0, "the main action at the end: {main:?}");
    assert!(back.y() < 40.0);
}

#[test]
fn une_barre_dans_une_barre_n_en_fait_qu_une() {
    let v = VStack![
        Text("Body")
            .toolbar(vec![Button("Inner", || {})])
            .navigation_title("Notes"),
    ]
    .toolbar(vec![Button("Outer", || {})]);
    let s = surface(v);
    let bars: Vec<Rect> = s
        .rects_of("ToolbarBar")
        .into_iter()
        .filter(|r| r.height() > 0.0)
        .collect();
    assert_eq!(bars.len(), 1, "{bars:?}");
    for t in ["Inner", "Outer", "Notes"] {
        let r = shown(&s, t).unwrap_or_else(|| panic!("{t}"));
        assert!(r.max_y() <= bars[0].max_y(), "{t} in the bar: {r:?}");
    }
}

fn files() -> Element {
    VStack![
        NavigationLink("Waves", "Waves".to_string()),
        NavigationLink("Notes", "Notes".to_string()),
    ]
    .navigation_title("Files")
    .navigation_destination(|name: String| {
        VStack![Text(format!("The file {name}")), NavigationLink("Versions", 3i64),].navigation_title(name)
    })
    .navigation_destination(|n: i64| Text(format!("{n} versions")).navigation_title("Versions"))
}

#[test]
fn une_pile_de_pages_avec_ses_liens_et_le_retour() {
    let mut s = surface(NavigationStack(files()));
    assert!(shown(&s, "Files").is_some(), "the title: {:?}", s.texts());
    click(&mut s, "Notes");
    assert!(shown(&s, "The file Notes").is_some(), "{:?}", s.texts());
    assert!(shown(&s, "Waves").is_none(), "the first page is hidden");
    assert!(shown(&s, "Notes").is_some(), "the title of the page");
    // A destination of another type, declared on the first page.
    click(&mut s, "Versions");
    assert!(shown(&s, "3 versions").is_some(), "{:?}", s.texts());
    // ⌘[ goes back, then Alt+←, then ⌘← (⌘[ is out of reach on an AZERTY keyboard).
    key(&mut s, KeyEquivalent::Character('['), Modifiers::COMMAND);
    assert!(shown(&s, "The file Notes").is_some());
    key(&mut s, KeyEquivalent::ArrowLeft, Modifiers::ALT);
    assert!(shown(&s, "Waves").is_some());
    assert!(shown(&s, "Files").is_some());
    click(&mut s, "Notes");
    assert!(shown(&s, "The file Notes").is_some());
    key(&mut s, KeyEquivalent::ArrowLeft, Modifiers::COMMAND);
    assert!(shown(&s, "Waves").is_some(), "{:?}", s.texts());
}

#[test]
fn le_chemin_type_garde_par_l_app() {
    let path: Rc<RefCell<Option<State<Vec<String>>>>> = Rc::default();
    let p = path.clone();
    let mut s = surface(component(move || {
        let state = State::new(vec!["Waves".to_string()]);
        *p.borrow_mut() = Some(state);
        NavigationStackPath(state, files())
    }));
    assert!(shown(&s, "The file Waves").is_some(), "{:?}", s.texts());
    let state = path.borrow().unwrap();
    state.set(vec!["Waves".into(), "Notes".into()]);
    settle(&mut s);
    assert!(shown(&s, "The file Notes").is_some());
    // The back button of the toolbar.
    let back = s.rects_of("Button")[0];
    click_at(&mut s, back.center());
    assert_eq!(state.get(), vec!["Waves".to_string()]);
}

#[test]
fn une_barre_laterale_qui_se_replie() {
    let mut s = surface(
        NavigationSplitView(
            List![Text("Inbox"), Text("Sent")],
            NavigationStack(Text("Message").navigation_title("Inbox")),
        )
        .into_element(),
    );
    let inbox = shown(&s, "Inbox").unwrap();
    let message = shown(&s, "Message").unwrap();
    assert!(inbox.x() < message.x());
    // The title of the detail goes into the bar of the split view.
    let bars: Vec<Rect> = s
        .rects_of("ToolbarBar")
        .into_iter()
        .filter(|r| r.height() > 0.0)
        .collect();
    assert_eq!(bars.len(), 1);
    // The button of the sidebar hides it.
    let toggle = s.rects_of("Button")[0];
    click_at(&mut s, toggle.center());
    assert!(shown(&s, "Sent").is_none(), "{:?}", s.texts());
    click_at(&mut s, toggle.center());
    assert!(shown(&s, "Sent").is_some());
}

#[test]
fn une_recherche_dans_la_barre_et_ses_suggestions() {
    let query: Rc<RefCell<Option<State<String>>>> = Rc::default();
    let q = query.clone();
    let mut s = surface(component(move || {
        let text = State::new(String::new());
        *q.borrow_mut() = Some(text);
        let all = ["Waves", "Notes", "Plan"];
        let found: Vec<Element> = all
            .iter()
            .filter(|f| text.get().is_empty() || f.to_lowercase().contains(&text.get().to_lowercase()))
            .map(|f| Text(*f))
            .collect();
        stack(Axis::Vertical, Some(4.0), found)
            .search_suggestions(vec![Text("Waves.vk").search_completion("Waves")])
            .searchable(text, SearchFieldPlacement::Automatic, "Search files")
    }));
    let text = query.borrow().unwrap();
    assert!(s.rects_of("ToolbarBar")[0].height() > 0.0);
    // ⌘F goes to the field, and what one types filters.
    key(&mut s, KeyEquivalent::Character('f'), Modifiers::COMMAND);
    for c in "no".chars() {
        s.handle(InputEvent::Char(c));
    }
    settle(&mut s);
    assert_eq!(text.get(), "no");
    assert!(shown(&s, "Notes").is_some() && shown(&s, "Plan").is_none());
    // The suggestion puts its text in the field.
    click(&mut s, "Waves.vk");
    assert_eq!(text.get(), "Waves");
    assert!(shown(&s, "Waves.vk").is_none(), "closed");
}

#[test]
fn a_sidebar_search_field_stays_in_the_sidebar() {
    let s = surface(component(|| {
        let text = State::new(String::new());
        NavigationSplitView(
            List![Text("Inbox"), Text("Sent")].searchable(text, SearchFieldPlacement::Sidebar, "Search"),
            Text("Message"),
        )
        .into_element()
        .toolbar(vec![Button("New", || {})])
    }));
    let fields: Vec<Rect> = s
        .rects_of("TextField")
        .into_iter()
        .filter(|r| r.width() > 0.0 && r.height() > 0.0)
        .collect();
    assert_eq!(fields.len(), 1, "{fields:?}");
}

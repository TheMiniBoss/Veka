//! Step 14, PR 3: full menus (submenus, toggles, pickers, sections, shortcuts shown and working), the
//! right click that chooses a row (#16) and the context menu of a list's background.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use veka_ui::prelude::*;
use veka_ui::views::ContextMenuTarget;
use veka_ui::{InputEvent, PointerButton};

type Handed = Rc<Cell<Option<(State<bool>, State<usize>)>>>;

fn surface(view: impl View + 'static) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(500.0, 400.0), 1.0);
    s.frame();
    s
}

fn moved(s: &mut Surface, p: Point) {
    s.handle(InputEvent::PointerMoved { position: p });
    s.frame();
}

fn click_with(s: &mut Surface, p: Point, button: PointerButton) {
    s.handle(InputEvent::PointerMoved { position: p });
    s.handle(InputEvent::PointerDown { position: p, button });
    s.handle(InputEvent::PointerUp { position: p, button });
    s.frame();
}

fn click(s: &mut Surface, p: Point) {
    click_with(s, p, PointerButton::Primary);
}

/// The rect of the text `t` that is shown (the lines of closed menus have no size).
fn text_rect(s: &Surface, t: &str) -> Rect {
    let texts = s.texts();
    let rects = s.rects_of("Text");
    texts
        .iter()
        .zip(rects)
        .find(|(x, r)| *x == t && r.width() > 0.0)
        .map(|(_, r)| r)
        .unwrap_or_else(|| panic!("no {t:?} shown in {texts:?}"))
}

fn open_widths(s: &Surface) -> Vec<f32> {
    s.rects_of("Menu").iter().map(|r| r.width()).collect()
}

#[test]
fn un_menu_complet() {
    let log: Rc<RefCell<Vec<String>>> = Rc::default();
    let handed: Handed = Rc::default();
    let (l, h) = (log.clone(), handed.clone());
    let mut s = surface(component(move || {
        let grille = State::new(false);
        let zoom = State::new(1usize);
        h.set(Some((grille, zoom)));
        let (l1, l2, l3) = (l.clone(), l.clone(), l.clone());
        VStack![
            Menu(
                "Affichage",
                vec![
                    Button("Enregistrer", move || l1.borrow_mut().push("enregistrer".into()))
                        .keyboard_shortcut(KeyEquivalent::Character('s'), Modifiers::COMMAND),
                    Toggle("Grille", grille),
                    Picker("Zoom", zoom, [(0usize, "50 %"), (1, "100 %"), (2, "200 %")]),
                    Menu(
                        "Exporter",
                        vec![
                            Button("PNG", move || l2.borrow_mut().push("png".into())),
                            Button("SVG", move || l3.borrow_mut().push("svg".into())),
                        ],
                    ),
                    Button("Rien", || {}).disabled(true),
                    Section!["Récents"; Text("a.vk")].into_element(),
                ],
            ),
            Spacer()
        ]
        .padding(20)
    }));
    let (grille, zoom) = handed.get().unwrap();
    // The shortcut works with the menu closed.
    s.handle(InputEvent::Key {
        key: KeyEquivalent::Character('s'),
        modifiers: Modifiers::COMMAND,
        pressed: true,
        repeat: false,
    });
    s.frame();
    assert_eq!(*log.borrow(), ["enregistrer"]);

    let p = s.rects_of("Picker")[0].center();
    click(&mut s, p);
    let label = veka_foundation::shortcut_label(
        KeyEquivalent::Character('s'),
        Modifiers::COMMAND,
        cfg!(target_os = "macos"),
    );
    assert!(
        s.texts().contains(&label),
        "the shortcut on the right: {:?}",
        s.texts()
    );
    assert!(s.texts().contains(&"Récents".to_string()), "a section title");

    // The toggle: its line flips it, and the menu closes.
    let p = text_rect(&s, "Grille").center();
    click(&mut s, p);
    assert!(grille.get());
    assert_eq!(open_widths(&s)[0], 0.0);

    // The picker is a submenu of its choices.
    let p = s.rects_of("Picker")[0].center();
    click(&mut s, p);
    let p = text_rect(&s, "Zoom").center();
    moved(&mut s, p);
    assert!(
        open_widths(&s).iter().filter(|w| **w > 0.0).count() >= 2,
        "{:?}",
        open_widths(&s)
    );
    let p = text_rect(&s, "200 %").center();
    moved(&mut s, p);
    click(&mut s, p);
    assert_eq!(zoom.get(), 2);
    assert!(open_widths(&s).iter().all(|w| *w == 0.0), "everything closes");

    // A menu in a menu.
    let p = s.rects_of("Picker")[0].center();
    click(&mut s, p);
    let p = text_rect(&s, "Exporter").center();
    moved(&mut s, p);
    let p = text_rect(&s, "SVG").center();
    moved(&mut s, p);
    click(&mut s, p);
    assert_eq!(*log.borrow(), ["enregistrer", "svg"]);

    // A disabled line does nothing.
    let p = s.rects_of("Picker")[0].center();
    click(&mut s, p);
    let p = text_rect(&s, "Rien").center();
    click(&mut s, p);
    assert!(open_widths(&s)[0] > 0.0, "still open");
}

#[test]
fn le_clic_droit_choisit_la_ligne_et_ouvre_son_menu() {
    let handed: Rc<Cell<Option<State<Option<Key>>>>> = Rc::default();
    let log: Rc<RefCell<Vec<String>>> = Rc::default();
    let (h, l) = (handed.clone(), log.clone());
    let mut s = surface(component(move || {
        let choix = State::new(None::<Key>);
        h.set(Some(choix));
        let (l1, l2) = (l.clone(), l.clone());
        List![selection: choix; ForEach(0..3i64, move |&i| {
            let l1 = l1.clone();
            Text(format!("Ligne {i}"))
                .id(i)
                .context_menu(vec![Button("Renommer", move || l1.borrow_mut().push(format!("renommer {i}")))])
        })]
        .context_menu_on(
            ContextMenuTarget::Background,
            vec![Button("Nouveau", move || l2.borrow_mut().push("nouveau".into()))],
        )
    }));
    let choix = handed.get().unwrap();
    let p = text_rect(&s, "Ligne 1").center();
    click_with(&mut s, p, PointerButton::Secondary);
    assert_eq!(choix.get(), Some(Key::Int(1)), "the row is chosen");
    assert!(s.texts().contains(&"Renommer".to_string()));
    assert!(
        s.rects_of("Menu").iter().filter(|r| r.width() > 0.0).count() == 1,
        "only the row's menu: {:?}",
        s.rects_of("Menu")
    );
    let p = text_rect(&s, "Renommer").center();
    click(&mut s, p);
    assert_eq!(*log.borrow(), ["renommer 1"]);

    // Below the rows: the background's menu.
    click_with(&mut s, Point::new(200.0, 380.0), PointerButton::Secondary);
    let p = text_rect(&s, "Nouveau").center();
    click(&mut s, p);
    assert_eq!(*log.borrow(), ["renommer 1", "nouveau"]);
}

#[test]
fn le_catalogue_des_touches() {
    use veka_foundation::{Key as K, shortcut_label};
    assert_eq!(K::catalog().count(), 15 + 24);
    for k in K::catalog().chain([K::Character('a'), K::Character('1')]) {
        assert_eq!(K::from_name(&k.id()), Some(k), "{k:?}");
    }
    assert_eq!(
        shortcut_label(K::Character('s'), Modifiers::SHIFT | Modifiers::META, true),
        "⇧⌘S"
    );
    assert_eq!(
        shortcut_label(K::Character('s'), Modifiers::SHIFT | Modifiers::CONTROL, false),
        "Ctrl+Shift+S"
    );
    assert_eq!(K::Enter.label(true), "↩");
    assert_eq!(K::F(5).label(false), "F5");
}

fn press(s: &mut Surface, k: KeyEquivalent, m: Modifiers) {
    s.handle(InputEvent::Key {
        key: k,
        modifiers: m,
        pressed: true,
        repeat: false,
    });
    s.frame();
}

#[test]
fn un_raccourci_se_saisit() {
    let handed: Rc<Cell<Option<State<veka_ui::views::Shortcut>>>> = Rc::default();
    let h = handed.clone();
    let mut s = surface(component(move || {
        let r = State::new(None);
        h.set(Some(r));
        VStack![ShortcutRecorder(r), Spacer()]
    }));
    let r = handed.get().unwrap();
    assert!(s.texts().contains(&"Aucun raccourci".to_string()));
    // Not focused: keys pass.
    press(&mut s, KeyEquivalent::Character('k'), Modifiers::COMMAND);
    assert_eq!(r.get(), None);
    let p = text_rect(&s, "Aucun raccourci").center();
    click(&mut s, p);
    assert!(
        s.texts().contains(&"Tapez le raccourci…".to_string()),
        "{:?}",
        s.texts()
    );
    // A key alone is not a shortcut.
    press(&mut s, KeyEquivalent::Character('k'), Modifiers::NONE);
    assert_eq!(r.get(), None);
    press(
        &mut s,
        KeyEquivalent::Character('k'),
        Modifiers::SHIFT | Modifiers::CONTROL,
    );
    assert_eq!(
        r.get(),
        Some((
            KeyEquivalent::Character('k'),
            Modifiers::SHIFT | Modifiers::CONTROL
        ))
    );
    let label = veka_foundation::shortcut_label(
        KeyEquivalent::Character('k'),
        Modifiers::SHIFT | Modifiers::CONTROL,
        cfg!(target_os = "macos"),
    );
    assert!(s.texts().contains(&label), "{:?}", s.texts());
    // Again, then ⌫ clears.
    let p = text_rect(&s, &label).center();
    click(&mut s, p);
    press(&mut s, KeyEquivalent::Backspace, Modifiers::NONE);
    assert_eq!(r.get(), None);

    use veka_foundation::{parse_shortcut_id, shortcut_id};
    let id = shortcut_id(KeyEquivalent::F(5), Modifiers::SHIFT | Modifiers::META);
    assert_eq!(id, "shift+meta+f5");
    assert_eq!(
        parse_shortcut_id(&id),
        Some((KeyEquivalent::F(5), Modifiers::SHIFT | Modifiers::META))
    );
    assert_eq!(
        parse_shortcut_id("ctrl++"),
        Some((KeyEquivalent::Character('+'), Modifiers::CONTROL))
    );
    assert_eq!(parse_shortcut_id("hyper+x"), None);
}

/// The shortcuts and the arrows of a menu end on one line, at its trailing edge, whatever the titles.
#[test]
fn shortcuts_and_arrows_stay_at_the_trailing_edge() {
    let mut s = surface(component(|| {
        let grid = State::new(true);
        VStack![
            Menu(
                "File",
                vec![
                    Button("New", || {}).keyboard_shortcut(KeyEquivalent::Character('n'), Modifiers::COMMAND),
                    Button("A much longer title than the others", || {}),
                    Toggle("Grid", grid).keyboard_shortcut(KeyEquivalent::Character('g'), Modifiers::COMMAND),
                    Button("Save as", || {})
                        .keyboard_shortcut(KeyEquivalent::Character('s'), Modifiers::COMMAND)
                        .disabled(true),
                    Menu("Export", vec![Button("PNG", || {})]),
                ],
            ),
            Spacer()
        ]
        .padding(20)
    }));
    let p = s.rects_of("Picker")[0].center();
    click(&mut s, p);
    let menu = s.rects_of("Menu").into_iter().find(|r| r.width() > 0.0).unwrap();
    let long = text_rect(&s, "A much longer title than the others");
    let shortcut = |c| {
        veka_foundation::shortcut_label(
            KeyEquivalent::Character(c),
            Modifiers::COMMAND,
            cfg!(target_os = "macos"),
        )
    };
    for t in [shortcut('n'), shortcut('g'), shortcut('s'), "›".to_string()] {
        let r = text_rect(&s, &t);
        assert!(
            (r.max_x() - long.max_x()).abs() < 0.6,
            "{t:?} at {r:?}, menu {menu:?}"
        );
    }
    // The titles stay on the leading side.
    for t in ["New", "Save as", "Export"] {
        assert!((text_rect(&s, t).x() - long.x()).abs() < 0.6, "{t}");
    }
}

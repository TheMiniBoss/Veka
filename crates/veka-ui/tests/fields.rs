//! Text fields (step 9), without a window: typing, moves, selection, copy and paste, undo, Return, secure
//! field, IME composition.

use std::cell::Cell;
use std::rc::Rc;

use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton, TextInput};

type Etat = Rc<Cell<Option<State<String>>>>;

fn form(secret: bool, valide: Rc<Cell<u32>>) -> (Surface, Etat) {
    let etat: Etat = Rc::new(Cell::new(None));
    let e = etat.clone();
    let mut s = Surface::new(component(move || {
        let nom = State::new(String::new());
        e.set(Some(nom));
        let v = valide.clone();
        let field = if secret {
            SecureField("Mot de passe", nom)
        } else {
            TextField("Nom", nom)
        };
        VStack![spacing: 10;
            field.frame_width(200),
            Text(format!("[{}]", nom.get())),
        ]
        .on_submit(move || v.set(v.get() + 1))
    }));
    s.resize(Size::new(400.0, 200.0), 1.0);
    s.frame();
    (s, etat)
}

fn key(s: &mut Surface, key: KeyEquivalent, modifiers: Modifiers) {
    s.handle(InputEvent::Key {
        key,
        modifiers,
        pressed: true,
        repeat: false,
    });
    s.frame();
}

fn type_text(s: &mut Surface, t: &str) {
    for c in t.chars() {
        s.handle(InputEvent::Char(c));
    }
    s.frame();
}

fn click(s: &mut Surface, p: Point) {
    s.handle(InputEvent::PointerDown {
        position: p,
        button: PointerButton::Primary,
    });
    s.handle(InputEvent::PointerUp {
        position: p,
        button: PointerButton::Primary,
    });
    s.frame();
}

fn field(s: &Surface, nom: &str) -> Rect {
    s.rects_of(nom)[0]
}

#[test]
fn typing_in_a_field() {
    let (mut s, etat) = form(false, Rc::default());
    let c = field(&s, "TextField");
    // Without the focus, typing goes nowhere.
    type_text(&mut s, "x");
    assert_eq!(etat.get().unwrap().get(), "");
    click(&mut s, c.center());
    assert!(s.text_input_area().is_some());
    type_text(&mut s, "Bonjour");
    assert_eq!(etat.get().unwrap().get(), "Bonjour");
    assert!(s.texts().contains(&"[Bonjour]".to_string()), "{:?}", s.texts());
    // The field draws its text, its cursor and the focus ring.
    let d = s.draw_list().to_string();
    assert!(d.contains("glyphs"), "{d}");
    key(&mut s, KeyEquivalent::Backspace, Modifiers::NONE);
    key(&mut s, KeyEquivalent::Home, Modifiers::NONE);
    type_text(&mut s, "« ");
    assert_eq!(etat.get().unwrap().get(), "« Bonjou");
}

#[test]
fn select_copy_paste_and_undo() {
    let (mut s, etat) = form(false, Rc::default());
    let r = field(&s, "TextField");
    click(&mut s, r.center());
    type_text(&mut s, "un deux");
    key(&mut s, KeyEquivalent::Character('a'), Modifiers::COMMAND);
    key(&mut s, KeyEquivalent::Character('c'), Modifiers::COMMAND);
    assert_eq!(veka_ui::clipboard_text().as_deref(), Some("un deux"));
    key(&mut s, KeyEquivalent::End, Modifiers::NONE);
    key(&mut s, KeyEquivalent::Character('v'), Modifiers::COMMAND);
    assert_eq!(etat.get().unwrap().get(), "un deuxun deux");
    // Undo goes back before the paste, redo puts it back.
    key(&mut s, KeyEquivalent::Character('z'), Modifiers::COMMAND);
    assert_eq!(etat.get().unwrap().get(), "un deux");
    key(
        &mut s,
        KeyEquivalent::Character('z'),
        Modifiers::COMMAND | Modifiers::SHIFT,
    );
    assert_eq!(etat.get().unwrap().get(), "un deuxun deux");
    // Typing is undone as a whole.
    key(&mut s, KeyEquivalent::Character('z'), Modifiers::COMMAND);
    key(&mut s, KeyEquivalent::Character('z'), Modifiers::COMMAND);
    assert_eq!(etat.get().unwrap().get(), "");
    // Shift+arrow selects, cut removes.
    type_text(&mut s, "abc");
    key(&mut s, KeyEquivalent::ArrowLeft, Modifiers::SHIFT);
    key(&mut s, KeyEquivalent::Character('x'), Modifiers::COMMAND);
    assert_eq!(etat.get().unwrap().get(), "ab");
    assert_eq!(veka_ui::clipboard_text().as_deref(), Some("c"));
}

#[test]
fn enter_submits_and_a_lone_key_is_no_shortcut() {
    let valide = Rc::new(Cell::new(0));
    let (mut s, etat) = form(false, valide.clone());
    let r = field(&s, "TextField");
    click(&mut s, r.center());
    key(&mut s, KeyEquivalent::Character('r'), Modifiers::NONE);
    type_text(&mut s, "r");
    key(&mut s, KeyEquivalent::Enter, Modifiers::NONE);
    assert_eq!(valide.get(), 1);
    assert_eq!(etat.get().unwrap().get(), "r");
}

#[test]
fn a_text_changed_by_the_code_shows() {
    let (mut s, etat) = form(false, Rc::default());
    etat.get().unwrap().set("du code".into());
    s.frame();
    let r = field(&s, "TextField");
    click(&mut s, r.center());
    key(&mut s, KeyEquivalent::End, Modifiers::NONE);
    type_text(&mut s, " !");
    assert_eq!(etat.get().unwrap().get(), "du code !");
}

#[test]
fn a_secure_field() {
    let (mut s, etat) = form(true, Rc::default());
    let r = field(&s, "SecureField");
    click(&mut s, r.center());
    type_text(&mut s, "secret");
    assert_eq!(etat.get().unwrap().get(), "secret");
    // Nothing is copied from a secure field.
    veka_ui::set_clipboard_text("avant");
    key(&mut s, KeyEquivalent::Character('a'), Modifiers::COMMAND);
    key(&mut s, KeyEquivalent::Character('c'), Modifiers::COMMAND);
    assert_eq!(veka_ui::clipboard_text().as_deref(), Some("avant"));
}

#[test]
fn composition_ime() {
    let (mut s, etat) = form(false, Rc::default());
    let r = field(&s, "TextField");
    click(&mut s, r.center());
    s.text_input(TextInput::Compose {
        text: "にほ".into(),
        cursor: None,
    });
    s.frame();
    // The composition is not in the state yet.
    assert_eq!(etat.get().unwrap().get(), "");
    s.text_input(TextInput::Commit("日本".into()));
    s.frame();
    assert_eq!(etat.get().unwrap().get(), "日本");
}

#[test]
fn a_double_click_selects_the_word() {
    let (mut s, etat) = form(false, Rc::default());
    let r = field(&s, "TextField");
    click(&mut s, r.center());
    type_text(&mut s, "un deux");
    // The word "un", at the start of the field.
    let p = Point::new(r.x() + 10.0, r.center().y);
    s.frame_at(veka_foundation::Instant::from_nanos(5_000_000_000));
    click(&mut s, p);
    s.frame_at(veka_foundation::Instant::from_nanos(5_200_000_000));
    click(&mut s, p);
    type_text(&mut s, "trois");
    assert_eq!(etat.get().unwrap().get(), "trois deux");
    // Two clicks too far apart in time: only the cursor.
    s.frame_at(veka_foundation::Instant::from_nanos(9_000_000_000));
    click(&mut s, p);
    s.frame_at(veka_foundation::Instant::from_nanos(10_000_000_000));
    click(&mut s, p);
    type_text(&mut s, "x");
    assert_ne!(etat.get().unwrap().get(), "x deux");
}

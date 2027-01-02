//! Step 14, editing: `.disabled`, number fields, end of editing, text selection, numeric colors, sheets that
//! refuse to close. Without a window.

use std::cell::Cell;
use std::rc::Rc;

use veka_foundation::Instant;
use veka_graphics::DrawCommand;
use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

fn surface(view: impl View + 'static) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    s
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

fn key(s: &mut Surface, key: KeyEquivalent, modifiers: Modifiers) {
    s.handle(InputEvent::Key {
        key,
        modifiers,
        pressed: true,
        repeat: false,
    });
    s.frame();
}

/// A state made in the view, handed out to the test.
fn handed<T: Clone + 'static>(cell: &Rc<Cell<Option<State<T>>>>, init: T) -> State<T> {
    let st = State::new(init);
    cell.set(Some(st));
    st
}

fn glyphs(s: &Surface) -> usize {
    s.draw_list()
        .commands
        .iter()
        .filter(|c| matches!(c, DrawCommand::Glyphs(_)))
        .count()
}

#[test]
fn une_vue_desactivee_ne_prend_rien_mais_garde_son_infobulle() {
    let n = Rc::new(Cell::new(0));
    let cell = Rc::new(Cell::new(None));
    let (n2, c2) = (n.clone(), cell.clone());
    let mut s = surface(component(move || {
        let off = handed(&c2, true);
        let n3 = n2.clone();
        let n4 = n2.clone();
        VStack![spacing: 10;
            Button("Enregistrer", move || n3.set(n3.get() + 1))
                .keyboard_shortcut(KeyEquivalent::Character('s'), Modifiers::COMMAND)
                .help("Ctrl+S")
                .disabled(off.get()),
            Button("Autre", move || n4.set(n4.get() + 10)),
        ]
    }));
    let b = s.rects_of("disabled")[0].center();
    click(&mut s, b);
    key(&mut s, KeyEquivalent::Character('s'), Modifiers::COMMAND);
    assert_eq!(n.get(), 0, "no click, no shortcut");
    // Drawn lighter.
    assert!(s.draw_list().commands.iter().any(|c| matches!(
        c,
        DrawCommand::PushLayer { opacity } if (*opacity - DISABLED_OPACITY).abs() < 1e-6
    )));
    // Its tooltip still shows.
    s.handle(InputEvent::PointerLeft);
    s.set_now(Instant::from_nanos(1_000_000_000));
    s.handle(InputEvent::PointerMoved { position: b });
    s.frame();
    let before = glyphs(&s);
    s.frame_at(Instant::from_nanos(2_000_000_000));
    assert_eq!(glyphs(&s), before + 1, "the tooltip");
    // Enabled again: it works.
    cell.get().unwrap().set(false);
    s.frame();
    click(&mut s, b);
    key(&mut s, KeyEquivalent::Character('s'), Modifiers::COMMAND);
    assert_eq!(n.get(), 2);
}

#[test]
fn un_champ_desactive_perd_le_focus_et_ne_recoit_plus_de_texte() {
    let (c_off, c_texte) = (Rc::new(Cell::new(None)), Rc::new(Cell::new(None)));
    let (a, b) = (c_off.clone(), c_texte.clone());
    let mut s = surface(component(move || {
        let off = handed(&a, false);
        let texte = handed(&b, String::new());
        VStack![spacing: 10;
            TextField("Nom", texte).frame_width(200).disabled(off.get()),
            TextField("Autre", State::new(String::new())).frame_width(200),
        ]
    }));
    let r = s.rects_of("disabled")[0].center();
    click(&mut s, r);
    s.handle(InputEvent::Char('a'));
    s.frame();
    let (off, texte) = (c_off.get().unwrap(), c_texte.get().unwrap());
    assert_eq!(texte.get(), "a");
    off.set(true);
    s.frame();
    s.handle(InputEvent::Char('b'));
    s.frame();
    assert_eq!(texte.get(), "a");
    assert_eq!(s.focused_rect(), None);
    // Tab skips it.
    key(&mut s, KeyEquivalent::Tab, Modifiers::NONE);
    key(&mut s, KeyEquivalent::Tab, Modifiers::NONE);
    assert!(
        s.focused_rect().is_some_and(|f| f.y() > r.y),
        "{:?}",
        s.focused_rect()
    );
}

fn type_text(s: &mut Surface, t: &str) {
    for c in t.chars() {
        s.handle(InputEvent::Char(c));
    }
    s.frame();
}

#[test]
fn un_champ_nombre_ecrit_a_la_fin_de_l_edition() {
    let log = Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
    let (c_x, c_p) = (Rc::new(Cell::new(None)), Rc::new(Cell::new(None)));
    let (a, b, l) = (c_x.clone(), c_p.clone(), log.clone());
    let mut s = surface(component(move || {
        let x = handed(&a, 2.0f64);
        let p = handed(&b, 0.25f32);
        let l = l.clone();
        VStack![spacing: 10;
            TextFieldValue("X", x, NumberFormat::number().range(0.0..=100.0)).frame_width(120),
            TextFieldValue("P", p, NumberFormat::percent()).frame_width(120),
            Text(format!("x {}", x.get())),
        ]
        .on_editing_changed(move |e| l.borrow_mut().push(format!("editing {e}")))
    }));
    let (x, p) = (c_x.get().unwrap(), c_p.get().unwrap());
    let fields = s.rects_of("TextField");
    assert!(s.texts().contains(&"x 2".to_string()));
    click(&mut s, fields[0].center());
    key(&mut s, KeyEquivalent::Character('a'), Modifiers::COMMAND);
    type_text(&mut s, "12,5");
    assert_eq!(x.get(), 2.0, "not written while typing");
    key(&mut s, KeyEquivalent::Enter, Modifiers::NONE);
    assert_eq!(x.get(), 12.5);
    // Not a number: the last value comes back.
    key(&mut s, KeyEquivalent::Character('a'), Modifiers::COMMAND);
    type_text(&mut s, "abc");
    key(&mut s, KeyEquivalent::Enter, Modifiers::NONE);
    assert_eq!(x.get(), 12.5);
    // Escape gives the value back; out of range is clamped when another field takes the focus.
    type_text(&mut s, "9");
    key(&mut s, KeyEquivalent::Escape, Modifiers::NONE);
    key(&mut s, KeyEquivalent::Character('a'), Modifiers::COMMAND);
    type_text(&mut s, "500");
    click(&mut s, fields[1].center());
    assert_eq!(x.get(), 100.0);
    // A percent.
    key(&mut s, KeyEquivalent::Character('a'), Modifiers::COMMAND);
    type_text(&mut s, "40 %");
    key(&mut s, KeyEquivalent::Enter, Modifiers::NONE);
    assert!((p.get() - 0.4).abs() < 1e-6);
    assert_eq!(
        *log.borrow(),
        ["editing true", "editing false", "editing true"],
        "one begin and one end per field"
    );
}

#[test]
fn les_formats_de_nombre() {
    assert_eq!(NumberFormat::number().format(0.1 + 0.2), "0.3");
    assert_eq!(NumberFormat::number().precision(2).format(1.0), "1.00");
    assert_eq!(NumberFormat::percent().format(0.5), "50%");
    assert_eq!(NumberFormat::integer().format(2.6), "3");
    assert_eq!(NumberFormat::number().parse(" 1 234,5 "), Some(1234.5));
    assert_eq!(NumberFormat::integer().parse("2.4"), Some(2.0));
    assert_eq!(NumberFormat::number().parse("x"), None);
}

#[test]
fn la_selection_d_un_champ_se_lit_et_se_change_par_le_code() {
    let (c_t, c_s) = (Rc::new(Cell::new(None)), Rc::new(Cell::new(None)));
    let (a, b) = (c_t.clone(), c_s.clone());
    let mut s = surface(component(move || {
        let t = handed(&a, String::from("bonjour"));
        let sel = handed(&b, None::<std::ops::Range<usize>>);
        VStack![TextField("T", t).frame_width(200).text_selection(sel)]
    }));
    let (t, sel) = (c_t.get().unwrap(), c_s.get().unwrap());
    let f = s.rects_of("TextField")[0].center();
    click(&mut s, f);
    key(&mut s, KeyEquivalent::End, Modifiers::NONE);
    assert_eq!(sel.get(), Some(7..7));
    key(&mut s, KeyEquivalent::ArrowLeft, Modifiers::SHIFT);
    assert_eq!(sel.get(), Some(6..7));
    // The code selects "bon": typing replaces it.
    sel.set(Some(0..3));
    s.frame();
    type_text(&mut s, "B");
    assert_eq!(t.get(), "Bjour");
    assert_eq!(sel.get(), Some(1..1));
}

#[test]
fn une_feuille_ou_une_bulle_qui_refuse_de_se_fermer() {
    for kind in ["sheet", "popover"] {
        let cell = Rc::new(Cell::new(None));
        let c = cell.clone();
        let mut s = surface(component(move || {
            let open = handed(&c, true);
            let content = VStack![Text("Contenu")]
                .padding(10)
                .interactive_dismiss_disabled(true);
            let base = VStack![Text("Base"), Spacer()];
            if kind == "sheet" {
                base.sheet(open, content)
            } else {
                base.popover(open, content)
            }
        }));
        let open = cell.get().unwrap();
        key(&mut s, KeyEquivalent::Escape, Modifiers::NONE);
        assert!(open.get(), "{kind}: Escape does not close it");
        click(&mut s, Point::new(390.0, 290.0));
        assert!(open.get(), "{kind}: a click beside does not close it");
        open.set(false);
        s.frame();
        assert!(!s.texts().is_empty());
    }
}

/// The words that a search field finds: shown by the text, in gray, without taking the focus.
#[test]
fn what_the_app_selects_in_a_text_shows_without_the_focus() {
    for rich in [false, true] {
        let cell = Rc::new(Cell::new(None));
        let c = cell.clone();
        let mut s = surface(component(move || {
            let found = handed(&c, None::<std::ops::Range<usize>>);
            let lines: String = (0..200).map(|i| format!("line {i:03}\n")).collect();
            let editor = if rich {
                TextEditor(State::new(AttributedString::new(&lines)))
            } else {
                TextEditor(State::new(lines))
            };
            VStack![
                TextField("Search", State::new(String::new())),
                editor.text_selection(found).frame_height(150)
            ]
        }));
        let found = cell.get().unwrap();
        let p = s.rects_of("TextField")[0].center();
        click(&mut s, p);
        // The gray rectangles in the editor that are as high as a line.
        let gray = |s: &Surface| {
            let area = s.rects_of("ScrollView")[0];
            let fill = Environment::default().color(&veka_colora::Token::Fill.into());
            let hits = s.draw_list().commands.iter().filter(|c| {
                matches!(c, veka_graphics::DrawCommand::FillShape { rect, paint, .. }
                    if area.contains(rect.center()) && paint.clone() == fill.into())
            });
            hits.count()
        };
        assert_eq!(gray(&s), 0, "rich: {rich}");
        for line in [150, 3, 199] {
            found.set(Some(line * 9..line * 9 + 8));
            s.frame();
            s.frame();
            assert_eq!(gray(&s), 1, "rich: {rich}, line {line}");
        }
        // The keyboard stays in the search field.
        type_text(&mut s, "x");
        assert_eq!(found.get(), Some(199 * 9..199 * 9 + 8));
    }
}

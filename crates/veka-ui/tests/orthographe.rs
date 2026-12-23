//! `.spell_checking(true)`: misspelled words are underlined in red, and a right click on one offers its
//! corrections, Learn Spelling and Ignore Spelling.

use std::cell::Cell;
use std::rc::Rc;

use veka_graphics::DrawCommand;
use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton, WordListChecker, set_spell_checker};

fn surface(view: impl View + 'static) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    s
}

fn click(s: &mut Surface, button: PointerButton, p: Point) {
    s.handle(InputEvent::PointerDown { position: p, button });
    s.frame();
    s.handle(InputEvent::PointerUp { position: p, button });
    s.frame();
}

/// The squiggles drawn: one stroked path per misspelled word.
fn squiggles(s: &Surface) -> usize {
    s.draw_list()
        .commands
        .iter()
        .filter(|c| matches!(c, DrawCommand::StrokePath { .. }))
        .count()
}

/// The rectangle of the shown text `t`.
fn text_rect(s: &Surface, t: &str) -> Option<Rect> {
    s.rects_of("Text")
        .into_iter()
        .zip(s.texts())
        .find(|(r, text)| text == t && r.width() > 0.0)
        .map(|(r, _)| r)
}

/// A field showing `initial`, with spell checking `on`, and its state.
fn field(initial: &str, on: bool) -> (Surface, State<String>) {
    let cell: Rc<Cell<Option<State<String>>>> = Rc::new(Cell::new(None));
    let c = cell.clone();
    let initial = initial.to_owned();
    let s = surface(component(move || {
        let text = State::new(initial.clone());
        c.set(Some(text));
        TextField("", text).spell_checking(on).frame(300, 30)
    }));
    (s, cell.get().unwrap())
}

fn checker() {
    set_spell_checker(Some(Rc::new(WordListChecker::new([
        "hello", "world", "help", "words",
    ]))));
}

#[test]
fn misspelled_words_are_underlined_and_corrected() {
    checker();
    let (mut s, text) = field("hello wrold", true);
    assert_eq!(squiggles(&s), 1);

    // A right click on « wrold » (the end of the field) opens its corrections.
    let field = s.rects_of("TextField")[0];
    let on_word = Point::new(field.x() + 60.0, field.y() + field.height() / 2.0);
    click(&mut s, PointerButton::Secondary, on_word);
    let fix = text_rect(&s, "world").expect("the correction is offered");
    assert!(text_rect(&s, "Learn Spelling").is_some());
    click(&mut s, PointerButton::Primary, fix.center());
    assert_eq!(text.get(), "hello world");
    assert_eq!(squiggles(&s), 0);
}

#[test]
fn a_right_click_elsewhere_opens_no_menu_and_ignored_words_stay_quiet() {
    checker();
    let (mut s, text) = field("hello zzyzx", true);
    let field = s.rects_of("TextField")[0];
    // On « hello »: known, no menu.
    click(
        &mut s,
        PointerButton::Secondary,
        Point::new(field.x() + 12.0, field.center().y),
    );
    assert!(text_rect(&s, "Learn Spelling").is_none());
    // On « zzyzx »: no guesses, then ignored.
    click(
        &mut s,
        PointerButton::Secondary,
        Point::new(field.x() + 60.0, field.center().y),
    );
    assert!(text_rect(&s, "No Guesses Found").is_some());
    let ignore = text_rect(&s, "Ignore Spelling").unwrap();
    click(&mut s, PointerButton::Primary, ignore.center());
    assert_eq!(squiggles(&s), 0);
    assert_eq!(text.get(), "hello zzyzx");
}

#[test]
fn without_the_modifier_nothing_is_checked() {
    checker();
    let (s, _) = field("wrold", false);
    assert_eq!(squiggles(&s), 0);
}

#[test]
fn the_field_keeps_the_focus_after_a_correction() {
    checker();
    let (mut s, text) = field("hello wrold", true);
    let field = s.rects_of("TextField")[0];
    let on_word = Point::new(field.x() + 60.0, field.y() + field.height() / 2.0);
    click(&mut s, PointerButton::Primary, on_word);
    click(&mut s, PointerButton::Secondary, on_word);
    let fix = text_rect(&s, "world").expect("the correction is offered");
    click(&mut s, PointerButton::Primary, fix.center());
    s.handle(InputEvent::Char('!'));
    s.frame();
    assert!(text.get().contains('!'), "{:?}", text.get());
}

#[test]
fn the_menu_speaks_french_in_a_french_app() {
    checker();
    // A French app: the framework's own texts follow its catalogs.
    veka_ui::add_string_catalog(
        veka_ui::StringCatalog::parse(
            r#"{"sourceLanguage":"en","strings":{"Hello":{"localizations":{"fr":{"stringUnit":{"state":"translated","value":"Bonjour"}}}}}}"#,
        )
        .unwrap(),
    );
    let mut s = surface(component(|| {
        let text = State::new(String::from("zzyzx"));
        TextField("", text)
            .spell_checking(true)
            .frame(300, 30)
            .locale(Locale::new("fr_FR"))
    }));
    let field = s.rects_of("TextField")[0];
    click(
        &mut s,
        PointerButton::Secondary,
        Point::new(field.x() + 12.0, field.center().y),
    );
    assert!(text_rect(&s, "Ignorer l’orthographe").is_some());
}

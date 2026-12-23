//! `TextEditor` on an `AttributedString`: typing keeps the styles, the shortcuts change them, the
//! clipboard carries them, and Undo takes them back.

use std::cell::RefCell;
use std::rc::Rc;

use veka_ui::prelude::*;
use veka_ui::views::{TextFormat, TextFormattingDefinition, toggle_text_format};
use veka_ui::{InputEvent, PointerButton, TextInput};

type Value = Rc<RefCell<AttributedString>>;

fn editor(start: &str, definition: TextFormattingDefinition) -> (Surface, Value) {
    let value: Value = Rc::new(RefCell::new(AttributedString::markdown(start)));
    let (get, set) = (value.clone(), value.clone());
    let bind = Bind::new(move || get.borrow().clone(), move |v| *set.borrow_mut() = v);
    let mut s = Surface::new(component(move || {
        TextEditor(bind.clone()).attributed_text_formatting_definition(definition)
    }));
    s.resize(Size::new(400.0, 200.0), 1.0);
    s.frame();
    // A click in the empty space below the text: the focus, the caret at the end.
    let at = Point::new(390.0, 12.0);
    let button = PointerButton::Primary;
    s.handle(InputEvent::PointerDown { position: at, button });
    s.handle(InputEvent::PointerUp { position: at, button });
    s.frame();
    (s, value)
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
    s.frame();
}

fn command(s: &mut Surface, c: char) {
    key(s, KeyEquivalent::Character(c), Modifiers::COMMAND);
}

fn type_text(s: &mut Surface, t: &str) {
    for c in t.chars() {
        s.handle(InputEvent::Char(c));
    }
    s.frame();
}

fn markdown(v: &Value) -> String {
    v.borrow().to_markdown()
}

#[test]
fn typing_takes_the_style_before_the_caret() {
    let (mut s, v) = editor("a **bold**", Default::default());
    type_text(&mut s, "er");
    assert_eq!(markdown(&v), "a **bolder**");
    // ⌘B with nothing selected: what comes next is not bold.
    command(&mut s, 'b');
    type_text(&mut s, " end");
    assert_eq!(markdown(&v), "a **bolder** end");
}

#[test]
fn shortcuts_style_the_selection_and_undo_takes_it_back() {
    let (mut s, v) = editor("one two", Default::default());
    command(&mut s, 'a');
    command(&mut s, 'i');
    assert_eq!(markdown(&v), "_one two_");
    command(&mut s, 'b');
    assert_eq!(markdown(&v), "**_one two_**");
    command(&mut s, 'b');
    assert_eq!(markdown(&v), "_one two_");
    command(&mut s, 'z');
    assert_eq!(markdown(&v), "**_one two_**");
    command(&mut s, 'z');
    command(&mut s, 'z');
    assert_eq!(markdown(&v), "one two");
}

#[test]
fn delete_and_enter() {
    let (mut s, v) = editor("**ab**", Default::default());
    key(&mut s, KeyEquivalent::Delete, Modifiers::NONE);
    key(&mut s, KeyEquivalent::Backspace, Modifiers::NONE);
    assert_eq!(markdown(&v), "**a**");
    key(&mut s, KeyEquivalent::Enter, Modifiers::NONE);
    type_text(&mut s, "c");
    assert_eq!(v.borrow().text, "a\nc");
}

#[test]
fn copy_and_paste_keep_the_styles() {
    let (mut s, v) = editor("**ab** c", Default::default());
    command(&mut s, 'a');
    command(&mut s, 'c');
    assert_eq!(veka_ui::clipboard_text().as_deref(), Some("ab c"));
    key(&mut s, KeyEquivalent::ArrowRight, Modifiers::NONE);
    command(&mut s, 'v');
    assert_eq!(markdown(&v), "**ab** c**ab** c");
    // A plain text from another app takes the style where it lands.
    veka_ui::set_clipboard_text("!");
    command(&mut s, 'v');
    assert_eq!(v.borrow().text, "ab cab c!");
}

#[test]
fn a_definition_limits_the_styles() {
    let plain = TextFormattingDefinition {
        italic: false,
        ..Default::default()
    };
    let (mut s, v) = editor("x", plain);
    command(&mut s, 'a');
    command(&mut s, 'i');
    assert_eq!(markdown(&v), "x");
    command(&mut s, 'b');
    assert_eq!(markdown(&v), "**x**");
}

#[test]
fn the_format_menu_acts_on_the_focused_editor() {
    let (mut s, v) = editor("x", Default::default());
    command(&mut s, 'a');
    toggle_text_format(TextFormat::Strikethrough);
    // The request runs after the next event.
    s.handle(InputEvent::PointerMoved {
        position: Point::new(1.0, 1.0),
    });
    s.frame();
    assert_eq!(markdown(&v), "~~x~~");
}

#[test]
fn composing_shows_and_commits_with_the_style() {
    let (mut s, v) = editor("**a**", Default::default());
    s.text_input(TextInput::Compose {
        text: "ni".into(),
        cursor: None,
    });
    s.frame();
    assert_eq!(v.borrow().text, "a", "not in the text while composed");
    s.text_input(TextInput::Commit("に".into()));
    s.frame();
    assert_eq!(markdown(&v), "**aに**");
}

#[test]
fn a_markdown_editor_writes_markdown_and_keeps_a_bold_space() {
    let value = Rc::new(RefCell::new(String::from("a ")));
    let (get, set) = (value.clone(), value.clone());
    let bind = Bind::new(move || get.borrow().clone(), move |v| *set.borrow_mut() = v);
    let mut s = Surface::new(component(move || veka_ui::views::MarkdownEditor(bind.clone())));
    s.resize(Size::new(400.0, 200.0), 1.0);
    s.frame();
    let at = Point::new(390.0, 12.0);
    let button = PointerButton::Primary;
    s.handle(InputEvent::PointerDown { position: at, button });
    s.handle(InputEvent::PointerUp { position: at, button });
    s.frame();
    command(&mut s, 'b');
    for c in "two words".chars() {
        s.handle(InputEvent::Char(c));
        s.frame();
    }
    assert_eq!(*value.borrow(), "a **two words**");
}

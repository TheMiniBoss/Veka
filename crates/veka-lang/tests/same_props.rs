//! A view of a file made again from the same values is not evaluated again: it must still show and do what it
//! would if it were.

use std::cell::Cell;
use std::rc::Rc;

use veka_lang::{Program, System, Val};
use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

fn surface(p: &Program) -> Surface {
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let mut s = Surface::new(p.view("Main"));
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    s
}

fn click(s: &mut Surface, t: &str) {
    let i = s.texts().iter().position(|x| x == t).unwrap();
    let position = s.rects_of("Text")[i].center();
    let button = PointerButton::Primary;
    s.handle(InputEvent::PointerDown { position, button });
    s.handle(InputEvent::PointerUp { position, button });
    s.frame();
}

fn shows(s: &Surface, t: &str) {
    assert!(s.texts().iter().any(|x| x == t), "{t} in {:?}", s.texts());
}

/// The callback of a row that stays as it is sees the values of the last evaluation of its parent.
#[test]
fn a_callback_follows_its_caller() {
    let p = Program::new(
        "view Row {
    @Param var title = \"\"
    @Event pick
    Button(title) { emit pick }
}
view Main {
    @State var n = 0
    @State var last = \"none\"
    let now = \"n is \\(n)\"
    VStack {
        Button(\"Add\") { n += 1 }
        Row(title: \"Pick\").on(pick) { last = now }
        ViewThatFits { Row(title: \"Other\").on(pick) { last = \"other \\(now)\" } }
        Text(last)
    }
}",
    );
    let mut s = surface(&p);
    for i in 1..4 {
        click(&mut s, "Add");
        click(&mut s, "Pick");
        shows(&s, &format!("n is {i}"));
        click(&mut s, "Other");
        shows(&s, &format!("other n is {i}"));
    }
}

/// A binding, a slot and a timeline are read through: their value may have changed.
#[test]
fn what_is_read_through_a_value_is_followed() {
    let p = Program::new(
        "view Field {
    @Param var text
    TextField(\"Name\", text: text)
}
view Box {
    @Slot content
    VStack { Slot(content) }
}
view Main {
    @State var name = \"a\"
    VStack {
        Button(\"Change\") { name = name + \"b\" }
        Field(text: $name)
        Box { Text(\"slot \\(name)\") }
    }
}",
    );
    let mut s = surface(&p);
    click(&mut s, "Change");
    click(&mut s, "Change");
    shows(&s, "slot abb");
    assert!(
        format!("{:?}", s.accessibility_update()).contains("\"abb\""),
        "the field"
    );
}

/// `1` and `1.0` are equal, but not written the same way.
#[test]
fn an_equal_number_of_another_type_is_shown() {
    let p = Program::new(
        "view Show {
    @Param var v
    Text(\"v \\(v)\")
}
view Main {
    @State var whole = true
    VStack {
        Button(\"Change\") { whole = false }
        Show(v: whole ? 1 : 1.0)
    }
}",
    );
    let mut s = surface(&p);
    shows(&s, "v 1");
    click(&mut s, "Change");
    shows(&s, "v 1.0");
}

/// What a function of the system returns changes without Veka knowing.
#[test]
fn a_view_that_asks_the_system_is_evaluated_again() {
    struct Files(Cell<i64>);
    impl System for Files {
        fn call(&self, _: &str, _: &[Val]) -> Option<Result<Val, String>> {
            self.0.set(self.0.get() + 1);
            Some(Ok(Val::Str(format!("read {}", self.0.get()).into())))
        }
    }
    let p = Program::new(
        "view File { Text(readFile(\"a.txt\")) }
view Panel { VStack { File() } }
view Main {
    @State var n = 0
    VStack {
        Button(\"Again\") { n += 1 }
        Text(\"\\(n)\")
        Panel()
    }
}",
    );
    p.set_system(Rc::new(Files(Cell::new(0))));
    let mut s = surface(&p);
    shows(&s, "read 1");
    click(&mut s, "Again");
    shows(&s, "read 2");
}

/// A model put in the environment, then another one.
#[test]
fn another_model_reaches_the_views_inside() {
    let p = Program::new(
        "@Observable class Doc { var title = \"one\" }
view Title {
    @Environment(Doc.self) var doc
    Text(doc.title)
}
view Panel { VStack { Title() } }
view Main {
    @State var doc = Doc()
    @State var other = Doc(title: \"two\")
    @State var second = false
    VStack {
        Button(\"Rename\") { doc.title = \"new\" }
        Button(\"Switch\") { second = true }
        Panel().environment(second ? other : doc)
    }
}",
    );
    let mut s = surface(&p);
    shows(&s, "one");
    click(&mut s, "Rename");
    shows(&s, "new");
    click(&mut s, "Switch");
    shows(&s, "two");
}

//! Step 14, editing, in `.vk`: `.disabled`, number fields, `.onEditingChanged`, `.textSelection`,
//! `ColorPicker(channelRange:)` and `.interactiveDismissDisabled`.

use veka_lang::Program;
use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

fn surface(src: &str) -> (Program, Surface) {
    let p = Program::new(src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let mut s = Surface::new(p.view("Vue"));
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    (p, s)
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

fn type_text(s: &mut Surface, t: &str) {
    for c in t.chars() {
        s.handle(InputEvent::Char(c));
    }
    s.frame();
}

#[test]
fn edition_en_vk() {
    let (_p, mut s) = surface(
        "view Vue {
    @State var largeur = 10
    @State var opacite = 0.5
    @State var log = \"\"
    @State var sel = []
    @State var nom = \"bonjour\"
    @State var n = 0
    @State var ouvert = false
    VStack {
        Text(\"l \\(largeur) o \\(opacite) log \\(log) sel \\(sel) n \\(n)\")
        TextField(\"L\", value: $largeur, in: 0...100)
            .onEditingChanged { editing in log = log + (editing ? \"+\" : \"-\") }
        TextField(\"O\", value: $opacite, format: .percent)
        TextField(\"Nom\", text: $nom).textSelection($sel)
        Button(\"Plus\") { n += 1 }.disabled(true)
        ColorPicker(\"C\", selection: $c, channelRange: .unit)
        Text(\"x\").sheet(isPresented: $ouvert) { Text(\"Feuille\").interactiveDismissDisabled() }
    }
}
"
        .replace("$c", "$couleur")
        .replace(
            "@State var n = 0",
            "@State var n = 0\n    @State var couleur = rgb(1, 0, 0)",
        )
        .as_str(),
    );
    let fields = s.rects_of("TextField");
    click(&mut s, fields[0].center());
    key(&mut s, KeyEquivalent::Character('a'), Modifiers::COMMAND);
    type_text(&mut s, "250");
    click(&mut s, fields[1].center());
    key(&mut s, KeyEquivalent::Character('a'), Modifiers::COMMAND);
    type_text(&mut s, "25");
    key(&mut s, KeyEquivalent::Enter, Modifiers::NONE);
    click(&mut s, fields[2].center());
    key(&mut s, KeyEquivalent::End, Modifiers::NONE);
    let b = s.rects_of("disabled")[0].center();
    click(&mut s, b);
    assert_eq!(
        s.texts()[0],
        "l 100 o 0.25 log +- sel [7, 7] n 0",
        "{:?}",
        s.texts()
    );
}

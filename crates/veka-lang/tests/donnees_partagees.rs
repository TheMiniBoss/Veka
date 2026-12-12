//! `@Observable class`, `@Environment(Type.self)` and preferences in `.vk`.

use veka_lang::Program;
use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

fn surface(src: &str) -> Surface {
    let p = Program::new(src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let mut s = Surface::new(p.view("Vue"));
    s.resize(Size::new(300.0, 400.0), 1.0);
    s.frame();
    s
}

fn click(s: &mut Surface, i: usize) {
    let r = s.rects_of("Button")[i];
    for e in [
        InputEvent::PointerDown {
            position: r.center(),
            button: PointerButton::Primary,
        },
        InputEvent::PointerUp {
            position: r.center(),
            button: PointerButton::Primary,
        },
    ] {
        s.handle(e);
    }
    s.frame();
}

const SRC: &str = r#"@Observable class Document {
    var title = "Notes"
    var pages = 1
}

view Titre {
    @Environment(Document.self) var doc

    Text(doc.title)
}

view Pages {
    @Environment(Document.self) var doc

    Text("\(doc.pages) pages")
}

view Vue {
    @State var doc = Document(title: "Plan")

    VStack {
        Titre()
        Pages()
        Button("Page") {
            doc.pages += 1
        }
        Button("Titre") {
            doc.title = "Projet"
        }
    }
    .environment(doc)
}
"#;

#[test]
fn un_modele_partage_dans_l_environnement() {
    let mut s = surface(SRC);
    assert_eq!(s.texts()[..2], ["Plan".to_string(), "1 pages".to_string()]);
    let before = s.nodes_created();
    click(&mut s, 0);
    assert_eq!(s.texts()[..2], ["Plan".to_string(), "2 pages".to_string()]);
    click(&mut s, 1);
    assert_eq!(s.texts()[..2], ["Projet".to_string(), "2 pages".to_string()]);
    assert!(s.nodes_created() >= before);
}

#[test]
fn le_texte_imprime_se_relit() {
    let (m, e) = veka_lang::parse(SRC);
    assert!(e.is_empty(), "{e:?}");
    let printed = veka_lang::print(&m);
    let (again, e) = veka_lang::parse(&printed);
    assert!(e.is_empty(), "{e:?}");
    assert_eq!(m, again);
    assert!(printed.contains("@Observable class Document {"));
    assert!(printed.contains("@Environment(Document.self) var doc"));
}

#[test]
fn erreurs_des_objets() {
    let p = Program::new(
        r#"@Observable class D {
            var n = 1
        }
        view Vue {
            @Environment(D.self) var d
            Text("\(d.n)")
        }"#,
    );
    let mut s = Surface::new(p.view("Vue"));
    s.resize(Size::new(300.0, 100.0), 1.0);
    s.frame();
    assert!(s.texts()[0].contains("aucun `D`"), "{:?}", s.texts());
}

#[test]
fn les_preferences_en_vk() {
    let s = surface(
        r#"view Vue {
            @State var titre = ""
            VStack {
                Text("Page").preference("titre", "Réglages")
                Text(titre)
            }
            .onPreferenceChange("titre") { t in
                titre = t
            }
            .overlayPreferenceValue("titre") { t in
                Text("[\(t)]")
            }
        }"#,
    );
    let mut s = s;
    s.frame();
    let t = s.texts();
    assert!(t.contains(&"Réglages".to_string()), "{t:?}");
    assert!(t.contains(&"[Réglages]".to_string()), "{t:?}");
}

/// The `.vk` example of the site's guide, read from the page itself.
#[test]
fn l_exemple_du_guide() {
    let page = include_str!("../../../site/content/fr/docs/guides/shared-data.md").replace("\r\n", "\n");
    let start = page.find("```vk tab\n").expect("a .vk example") + "```vk tab\n".len();
    let src = &page[start..start + page[start..].find("```").unwrap()];
    let p = Program::new(src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let mut s = Surface::new(p.view("Editeur"));
    s.resize(Size::new(300.0, 300.0), 1.0);
    s.frame();
    assert_eq!(s.texts()[..2], ["Notes".to_string(), "1 pages".to_string()]);
    click(&mut s, 0);
    assert_eq!(s.texts()[1], "2 pages");
}

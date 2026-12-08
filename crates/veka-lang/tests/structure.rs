//! Step 14, structure, in `.vk`: `Table` with sortable columns, a selection and custom cells.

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

fn text_rect(s: &Surface, start: &str) -> Rect {
    let texts = s.texts();
    let i = texts
        .iter()
        .position(|t| t.starts_with(start))
        .unwrap_or_else(|| panic!("no {start:?} in {texts:?}"));
    s.rects_of("Text")[i]
}

fn noms(s: &Surface) -> Vec<String> {
    s.texts().into_iter().filter(|t| t.ends_with(".png")).collect()
}

#[test]
fn table_en_vk() {
    let (_p, mut s) = surface(
        "view Vue {
    @State var choix = \"\"
    let fichiers = [{ nom: \"b.png\", taille: 30 }, { nom: \"a.png\", taille: 12 }, { nom: \"c.png\", taille: 7 }]
    VStack {
        Text(\"choix \\(choix)\")
        Table(fichiers, selection: $choix, id: .nom) {
            TableColumn(\"Nom\", value: .nom)
            TableColumn(\"Taille\", value: .taille) { f in Text(\"\\(f.taille) o\") }.width(80)
        }
    }
}",
    );
    assert_eq!(noms(&s), ["b.png", "a.png", "c.png"]);
    assert!(s.texts().contains(&"30 o".to_string()));

    let p = text_rect(&s, "Taille").center();
    click(&mut s, p);
    assert_eq!(noms(&s), ["c.png", "a.png", "b.png"]);
    let p = text_rect(&s, "Nom").center();
    click(&mut s, p);
    assert_eq!(noms(&s), ["a.png", "b.png", "c.png"]);

    let p = text_rect(&s, "b.png").center();
    click(&mut s, p);
    assert!(s.texts().contains(&"choix b.png".to_string()), "{:?}", s.texts());
    // "Nom" can be resized; "Taille", the last and fixed, has no handle.
    assert_eq!(s.rects_of("TableColumnHandle").len(), 1);
}

#[test]
fn une_table_sans_colonne_dit_ce_qui_manque() {
    let p = Program::new(
        "view Vue {
    Table([1, 2]) {
        Text(\"x\")
    }
}",
    );
    let mut s = Surface::new(p.view("Vue"));
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    assert!(
        s.texts().iter().any(|t| t.contains("TableColumn")),
        "{:?}",
        s.texts()
    );
}

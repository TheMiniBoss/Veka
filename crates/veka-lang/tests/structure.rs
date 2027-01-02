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

fn names(s: &Surface) -> Vec<String> {
    s.texts().into_iter().filter(|t| t.ends_with(".png")).collect()
}

#[test]
fn table_in_vk() {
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
    assert_eq!(names(&s), ["b.png", "a.png", "c.png"]);
    assert!(s.texts().contains(&"30 o".to_string()));

    let p = text_rect(&s, "Taille").center();
    click(&mut s, p);
    assert_eq!(names(&s), ["c.png", "a.png", "b.png"]);
    let p = text_rect(&s, "Nom").center();
    click(&mut s, p);
    assert_eq!(names(&s), ["a.png", "b.png", "c.png"]);

    let p = text_rect(&s, "b.png").center();
    click(&mut s, p);
    assert!(s.texts().contains(&"choix b.png".to_string()), "{:?}", s.texts());
    // "Nom" can be resized; "Taille", the last and fixed, has no handle.
    assert_eq!(s.rects_of("TableColumnHandle").len(), 1);
}

#[test]
fn a_table_without_a_column_says_what_is_missing() {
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

#[test]
fn a_tree_in_vk() {
    let (_p, mut s) = surface(
        "view Vue {
    @State var choix = \"\"
    @State var ouverts = [\"src\"]
    @State var cible = \"\"
    let arbre = [
        { nom: \"src\", enfants: [{ nom: \"main.vk\", enfants: [] }, { nom: \"util\", enfants: [{ nom: \"fs.vk\", enfants: [] }] }] },
        { nom: \"doc\", enfants: [{ nom: \"guide.md\", enfants: [] }] }
    ]
    VStack {
        Text(\"choix \\(choix) ouverts \\(ouverts)\")
        Button(\"Voir\") { cible = \"guide.md\" }
        OutlineGroup(arbre, children: .enfants, id: .nom, expanded: $ouverts, selection: $choix, reveal: $cible) { n in
            Text(n.nom)
        }
    }
}",
    );
    assert!(
        s.texts().iter().any(|t| t == "main.vk"),
        "src opens from the state: {:?}",
        s.texts()
    );
    assert!(!s.texts().iter().any(|t| t == "guide.md"));
    let p = text_rect(&s, "main.vk").center();
    click(&mut s, p);
    assert!(
        s.texts().iter().any(|t| t.starts_with("choix main.vk")),
        "{:?}",
        s.texts()
    );

    let p = text_rect(&s, "Voir").center();
    click(&mut s, p);
    s.frame();
    assert!(s.texts().iter().any(|t| t == "guide.md"), "{:?}", s.texts());
    assert!(
        s.texts()
            .iter()
            .any(|t| t.contains("ouverts [\"doc\", \"src\"]") || t.contains("ouverts [doc, src]")),
        "{:?}",
        s.texts()
    );
}

#[test]
fn scrolling_in_vk() {
    let (_p, mut s) = surface(
        "view Vue {
    @State var n = 30
    @State var bas = false
    @State var hauteur = 0
    VStack {
        Text(\"bas \\(bas) hauteur \\(hauteur)\")
        Button(\"Plus\") { n = n + 1 }
        List {
            ForEach(0..<n) { i in Text(\"Ligne \\(i)\") }
        }
        .onScrollGeometryChange { g in
            bas = g.atBottom
            hauteur = g.contentHeight
        }
        .defaultScrollAnchor(.bottom)
    }
}",
    );
    for _ in 0..4 {
        s.frame();
    }
    assert!(s.texts().contains(&"Ligne 29".to_string()), "{:?}", s.texts());
    assert!(!s.texts().contains(&"Ligne 0".to_string()));
    assert!(
        s.texts().iter().any(|t| t.starts_with("bas true")),
        "{:?}",
        s.texts()
    );
    let p = text_rect(&s, "Plus").center();
    click(&mut s, p);
    for _ in 0..4 {
        s.frame();
    }
    assert!(s.texts().contains(&"Ligne 30".to_string()), "{:?}", s.texts());
    assert!(
        s.texts().iter().any(|t| t.starts_with("bas true")),
        "{:?}",
        s.texts()
    );
}

/// #2 of the KrampusEngine audit: `.weight(…)` shares the width between columns.
#[test]
fn columns_by_weight_in_vk() {
    let (_p, s) = surface(
        "view Vue {
    let fichiers = [{ nom: \"b.png\", taille: 30, sorte: \"png\" }]
    Table(fichiers, id: .nom) {
        TableColumn(\"Nom\", value: .nom).weight(3)
        TableColumn(\"Taille\", value: .taille).weight(1)
        TableColumn(\"Sorte\", value: .sorte).width(50)
    }
}",
    );
    let (nom, taille, sorte) = (
        text_rect(&s, "Nom").x(),
        text_rect(&s, "Taille").x(),
        text_rect(&s, "Sorte").x(),
    );
    let (a, b) = (taille - nom - 16.0, sorte - taille - 16.0);
    assert!((a / b - 3.0).abs() < 0.05, "{a} {b}");
}

//! Les panneaux en `.vk` : `.frame(minWidth:…)`, `HSplitView`, `DisclosureGroup` et `OutlineGroup`.

use veka_lang::{Program, Val, parse, print};
use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

fn surface(view: Element, w: f32, h: f32) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(w, h), 1.0);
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

fn ok(src: &str) -> Program {
    let p = Program::new(src);
    let e: Vec<String> = p.errors().iter().map(ToString::to_string).collect();
    assert!(e.is_empty(), "{e:?}");
    p
}

fn arbre() -> Val {
    let n = |nom: &str, id: i64, enfants: Vec<Val>| {
        Val::record([
            ("nom", Val::from(nom)),
            ("id", Val::Int(id)),
            ("children", Val::Array(std::rc::Rc::new(enfants))),
        ])
    };
    Val::Array(std::rc::Rc::new(vec![
        n(
            "src",
            1,
            vec![n("main.vk", 2, vec![]), n("util", 3, vec![n("fs.vk", 4, vec![])])],
        ),
        n("LISEZMOI", 5, vec![]),
    ]))
}

#[test]
fn frame_souple_et_split_en_vk() {
    let p = ok(r#"
view Panneaux {
    HSplitView {
        Rectangle()
            .fill(.blue)
            .frame(minWidth: 100, idealWidth: 200, maxWidth: 300, maxHeight: .infinity)
        Rectangle()
            .fill(.red)
            .frame(minWidth: 100, maxWidth: .infinity, maxHeight: .infinity)
    }
}
"#);
    let s = surface(p.view("Panneaux"), 600.0, 200.0);
    let w: Vec<f32> = s.rects_of("frame").iter().map(|r| r.width()).collect();
    assert!((w[0] - 200.0).abs() < 1.0 && (w[1] - 399.0).abs() < 1.0, "{w:?}");
    assert_eq!(s.rects_of("HSplitView").len(), 1);
}

#[test]
fn le_split_et_les_bornes_se_relisent() {
    let src = r#"
view Panneaux {
    VSplitView {
        Text("haut")
            .frame(minHeight: 40, maxWidth: .infinity)
        Text("bas")
    }
}
"#;
    let (m, e) = parse(src);
    assert!(e.is_empty(), "{e:?}");
    let text = print(&m);
    let (m2, e) = parse(&text);
    assert!(e.is_empty(), "{e:?}\n{text}");
    assert_eq!(m, m2, "{text}");
}

#[test]
fn disclosure_group_en_vk_avec_et_sans_etat() {
    let p = ok(r#"
view Groupes {
    @State var ouvert = true

    VStack(alignment: .leading) {
        DisclosureGroup("Libre") {
            Text("contenu libre")
        }
        DisclosureGroup("Relié", isExpanded: $ouvert) {
            Text("contenu relié")
        }
    }
}
"#);
    let mut s = surface(p.view("Groupes"), 300.0, 300.0);
    // Le groupe libre est replié, le groupe relié est ouvert (son état vaut `true`).
    assert_eq!(s.texts(), vec!["›", "Libre", "›", "Relié", "contenu relié"]);
    let libre = s.rects_of("Text")[1].center();
    click(&mut s, libre);
    assert!(s.texts().contains(&"contenu libre".to_string()));
    // Un clic sur « Relié » ferme le groupe en changeant `ouvert`.
    let relie = s
        .rects_of("Text")
        .into_iter()
        .zip(s.texts())
        .find(|(_, t)| t == "Relié")
        .map(|(r, _)| r.center())
        .expect("l'en-tête");
    click(&mut s, relie);
    assert!(!s.texts().contains(&"contenu relié".to_string()));
}

#[test]
fn outline_group_en_vk() {
    let p = ok(r#"
view Fichiers {
    OutlineGroup(model.fichiers, children: .children) { f in
        Text(f.nom)
    }
}
"#);
    p.set_model(Val::record([("fichiers", arbre())]));
    let mut s = surface(p.view("Fichiers"), 300.0, 300.0);
    assert_eq!(s.texts(), vec!["›", "src", "LISEZMOI"]);
    let chevron = s.rects_of("Text")[0].center();
    click(&mut s, chevron);
    assert_eq!(s.texts(), vec!["›", "src", "main.vk", "›", "util", "LISEZMOI"]);
    // Les données changent (un fichier de plus) : l'état de « src » reste ouvert, retrouvé par son `id`.
    p.set_model(Val::record([("fichiers", {
        let Val::Array(a) = arbre() else { unreachable!() };
        let mut v = a.to_vec();
        v.push(Val::record([
            ("nom", Val::from("Cargo.toml")),
            ("id", Val::Int(9)),
            ("children", Val::Array(std::rc::Rc::new(vec![]))),
        ]));
        Val::Array(std::rc::Rc::new(v))
    })]));
    s.frame();
    assert!(s.texts().contains(&"main.vk".to_string()));
    assert!(s.texts().contains(&"Cargo.toml".to_string()));
}

#[test]
fn outline_group_signale_les_fautes() {
    let p = ok(r#"
view Fichiers {
    OutlineGroup(model.fichiers, enfants: .children) { f in
        Text(f.nom)
    }
}
"#);
    p.set_model(Val::record([("fichiers", arbre())]));
    let mut s = surface(p.view("Fichiers"), 300.0, 300.0);
    let _ = Program::take_runtime_error();
    // L'erreur est écrite dans la vue (un `OutlineGroup` n'a pas de paramètre `enfants`).
    let t = s.texts().join(" ");
    assert!(t.contains("OutlineGroup") && t.contains("enfants"), "{t}");
    s.frame();
}

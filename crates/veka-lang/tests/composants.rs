//! PR K : composants, données de l'hôte, fonctions, maths, horloge, imports.

use std::cell::RefCell;
use std::rc::Rc;

use veka_lang::{Program, Val, parse, print};
use veka_ui::prelude::*;
use veka_ui::schema::Schema;
use veka_ui::{InputEvent, PointerButton};

fn surface(view: Element) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(600.0, 400.0), 1.0);
    s.frame();
    s
}

fn click_button(s: &mut Surface, i: usize) {
    let p = s.rects_of("Button")[i].center();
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

const BOUTIQUE: &str = r#"
view Article {
    @Param var titre: String = "Article"
    @Param var prix: Int = 10
    @Slot badge
    @Event acheter(Int)

    HStack(spacing: 10) {
        Text(titre)
        Slot(badge)
        Button("Acheter \(prix) or") {
            emit acheter(prix)
        }
    }
}

view Boutique {
    @State var dernier: String = ""
    @State var total = 0

    VStack(spacing: 8) {
        ForEach(model.articles) { a in
            Article(titre: a.nom, prix: a.prix) {
                if a.nouveau {
                    Text("NOUVEAU")
                }
            }
            .on(acheter) { prix in
                dernier = a.nom
                total += prix
            }
            .id(a.id)
        }
        Article()
        Text("Dernier achat : \(dernier), total \(total)")
    }
}
"#;

fn articles() -> Val {
    let a = |id: i64, nom: &str, prix: i64, nouveau: bool| {
        Val::record([
            ("id", Val::from(id)),
            ("nom", Val::from(nom)),
            ("prix", Val::from(prix)),
            ("nouveau", Val::from(nouveau)),
        ])
    };
    Val::record([(
        "articles",
        Val::from(vec![a(1, "Épée", 12, false), a(2, "Bouclier", 8, true)]),
    )])
}

#[test]
fn parametres_slots_et_evenements() {
    let p = ok(BOUTIQUE);
    p.set_model(articles());
    let recu = Rc::new(RefCell::new(Vec::new()));
    let r = recu.clone();
    p.on_event(move |vue, ev, v| r.borrow_mut().push(format!("{vue}.{ev}({v})")));
    let mut s = surface(p.view("Boutique"));
    assert_eq!(
        s.texts(),
        [
            "Épée",
            "Acheter 12 or",
            "Bouclier",
            "NOUVEAU",
            "Acheter 8 or",
            "Article",
            "Acheter 10 or",
            "Dernier achat : , total 0"
        ]
    );
    click_button(&mut s, 1);
    click_button(&mut s, 0);
    assert_eq!(s.texts().last().unwrap(), "Dernier achat : Épée, total 20");
    // L'article sans `.on` : l'événement va à l'hôte.
    click_button(&mut s, 2);
    assert_eq!(*recu.borrow(), ["Article.acheter(10)"]);
    // L'hôte change ses données : la vue suit, les états restent.
    p.set_model(Val::record([("articles", Val::from(Vec::<Val>::new()))]));
    s.frame();
    assert_eq!(
        s.texts(),
        ["Article", "Acheter 10 or", "Dernier achat : Épée, total 20"]
    );
}

#[test]
fn erreurs_de_composant() {
    let p =
        Program::new("view A {\n    @Param var n: Int\n    Text(\"\\(n)\")\n}\nview B {\n    A(m: 1)\n}\n");
    let s = surface(p.view("B"));
    assert!(
        s.texts()[0].contains("`A` n'a pas de paramètre `m`"),
        "{:?}",
        s.texts()
    );
    let p = Program::new(
        "view A {\n    @Param var n: Int\n    Text(\"\\(n)\")\n}\nview B {\n    A(n: \"x\")\n}\n",
    );
    let s = surface(p.view("B"));
    assert!(s.texts()[0].contains("`Int` attendu"), "{:?}", s.texts());
    let p = Program::new(
        "view A {\n    @Event ok\n    Text(\"a\")\n}\nview B {\n    A()\n        .on(ko) {\n        }\n}\n",
    );
    let s = surface(p.view("B"));
    assert!(s.texts()[0].contains("vouliez-vous dire `ok`"), "{:?}", s.texts());
}

#[test]
fn fonctions_maths_enregistrements() {
    let src = r#"
func carre(x: Float) -> Float {
    x * x
}

func hypot(a: Float, b: Float) -> Float {
    let s = carre(a) + carre(b)
    sqrt(s)
}

view A {
    @State var point = { x: 3, y: 4 }
    @State var liste = [10, 20, 30]

    VStack {
        Text(format("%.1f", hypot(point.x, point.y)))
        Text("\(liste[1]) \(len(liste)) \(clamp(15, 0, 10)) \(round(pi * 100))")
        Text(format("%d%% %s", 42, "ok"))
        Text("\(random(7) == random(7)) \(random(7) != random(8)) \(random(1, 5, 6) >= 5)")
        Text("\(lerp(0, 10, 0.25)) \(floor(-1.5)) \(atan2(1, 1) * 4 == pi)")
    }
}
"#;
    let p = ok(src);
    let s = surface(p.view("A"));
    assert_eq!(
        s.texts(),
        ["5.0", "20 3 10 314", "42% ok", "true true true", "2.5 -2 true"]
    );
}

#[test]
fn recursion_sans_fin_arretee() {
    let p = Program::new("func f(x: Int) -> Int {\n    f(x + 1)\n}\nview A {\n    Text(\"\\(f(0))\")\n}\n");
    let s = surface(p.view("A"));
    assert!(s.texts()[0].contains("récursion"), "{:?}", s.texts());
}

#[test]
fn horloge() {
    let p = ok("view A {\n    @Clock var t\n    Text(format(\"%.1f\", t))\n}\n");
    let mut s = Surface::new(p.view("A"));
    s.resize(Size::new(200.0, 100.0), 1.0);
    let at = |s: &mut Surface, t: f64| {
        s.frame_at(veka_foundation::Instant::from_nanos((t * 1e9) as u64));
    };
    at(&mut s, 10.0);
    at(&mut s, 10.0);
    assert_eq!(s.texts(), ["0.0"]);
    at(&mut s, 11.5);
    at(&mut s, 11.5);
    assert_eq!(s.texts(), ["1.5"]);
}

#[test]
fn timeline_controlee_par_une_action() {
    let src = r#"
timeline Va(length: 1) {
    track x { 0: 0 ; 1: 100 .linear }
}

view A {
    @Timeline var v = Va()

    VStack {
        Button("go") {
            v.seek(0.5)
        }
        Text("\(round(v.x)) \(v.isPlaying)")
    }
}
"#;
    let p = ok(src);
    let mut s = surface(p.view("A"));
    assert_eq!(s.texts()[1], "0 false");
    click_button(&mut s, 0);
    assert_eq!(s.texts()[1], "50 false");
}

#[test]
fn import_et_rechargement() {
    let fichiers = Rc::new(RefCell::new(std::collections::HashMap::from([(
        "boutons.vk".to_string(),
        "view Gros {\n    @Param var t: String = \"?\"\n    Text(t)\n        .font(.largeTitle)\n}\n"
            .to_string(),
    )])));
    let f = fichiers.clone();
    let p = Program::with_loader(
        "import \"boutons.vk\"\nview A {\n    Gros(t: \"salut\")\n}\n",
        Schema::builtin(),
        move |path| f.borrow().get(path).cloned().ok_or_else(|| "absent".to_string()),
    );
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    assert_eq!(p.imports(), ["boutons.vk"]);
    let mut s = surface(p.view("A"));
    assert_eq!(s.texts(), ["salut"]);
    fichiers.borrow_mut().insert(
        "boutons.vk".into(),
        "view Gros {\n    @Param var t: String = \"?\"\n    Text(\"[\\(t)]\")\n}\n".into(),
    );
    p.reload("import \"boutons.vk\"\nview A {\n    Gros(t: \"salut\")\n}\n")
        .unwrap();
    s.frame();
    assert_eq!(s.texts(), ["[salut]"]);
    let p = Program::new("import \"x.vk\"\nview A {\n    Text(\"a\")\n}\n");
    assert!(p.errors()[0].message.contains("ne lit pas de fichiers"));
}

#[test]
fn aller_retour_des_nouvelles_formes() {
    let src = r#"
import "a.vk"
import "b.vk" as B

func f(x: Int, y) -> Int {
    let z = x + 1
    z * 2
}

timeline T(loop: true, length: 0.9) {
    track échelle { 0: 1 .easeOut ; 0.15: 1.35 ; 0.5: 1 }
    event 0.15 battement
}

view V {
    @Param var titre: String = "x"
    @Param var n: Int
    @Slot badge
    @Event acheter(Int)
    @Event fini
    @State var r = { a: 1, b: [1, 2][0] }
    @Timeline var p = T(autoplay: true)
    @Clock var t

    Button("x") {
        emit acheter(n)
        emit fini
    }
}
"#;
    let (m, e) = parse(src);
    assert!(e.is_empty(), "{e:?}");
    let text = print(&m);
    let (m2, e) = parse(&text);
    assert!(e.is_empty(), "{e:?}\n{text}");
    assert_eq!(m, m2, "{text}");
    assert_eq!(print(&m2), text);
}

#[test]
fn import_nomme() {
    let fichiers = std::collections::HashMap::from([
        (
            "ui.vk".to_string(),
            r#"
import "petit.vk" as P

func double(x: Int) -> Int {
    x * 2
}

view Titre {
    @Param var t: String = "?"
    Text("[\(t) \(double(x: 2))]")
}

view Carte {
    VStack {
        Titre(t: "carte")
        P.Puce()
        Bas
    }
}

view Bas {
    Text("bas")
}
"#
            .to_string(),
        ),
        (
            "petit.vk".to_string(),
            "view Puce {\n    Text(\"•\")\n}\n".to_string(),
        ),
    ]);
    let src = r#"
import "ui.vk" as UI

view Titre {
    Text("le mien")
}

view A {
    VStack {
        Titre
        UI.Titre(t: "x")
            .padding(4)
        UI.Carte
    }
}
"#;
    let p = Program::with_loader(src, Schema::builtin(), move |path| {
        fichiers.get(path).cloned().ok_or_else(|| "absent".to_string())
    });
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let s = surface(p.view("A"));
    assert_eq!(s.texts(), ["le mien", "[x 4]", "[carte 4]", "•", "bas"]);

    // Un nom inconnu derrière le préfixe est une erreur.
    let p = Program::with_loader(
        "import \"ui.vk\" as UI\nview A {\n    UI.Rien()\n}\n",
        Schema::builtin(),
        |_| Ok("view Titre {\n    Text(\"t\")\n}\n".to_string()),
    );
    assert!(
        p.errors().iter().any(|e| e.message.contains("UI.Rien")),
        "{:?}",
        p.errors()
    );
}

#[test]
fn source_lit_un_fichier() {
    let fichiers = Rc::new(RefCell::new(std::collections::HashMap::from([(
        "verre.vk".to_string(),
        "view Verre {}\n".to_string(),
    )])));
    let f = fichiers.clone();
    let src = r#"
view A {
    @State var nom = "verre.vk"
    VStack {
        Text(source(nom).trimmed())
        Text("\(source("verre.vk").count) car.")
    }
}
"#;
    let p = Program::with_loader(src, Schema::builtin(), move |path| {
        f.borrow().get(path).cloned().ok_or_else(|| "absent".to_string())
    });
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let mut s = surface(p.view("A"));
    assert_eq!(s.texts(), ["view Verre {}", "14 car."]);
    assert_eq!(p.imports(), ["verre.vk"]);

    // Le texte est relu au rechargement.
    fichiers
        .borrow_mut()
        .insert("verre.vk".into(), "view Verre { }\n".into());
    p.reload(src).unwrap();
    s.frame();
    assert_eq!(s.texts(), ["view Verre { }", "15 car."]);

    // Un fichier absent : l'erreur le dit.
    let p = Program::with_loader(
        "view A {\n    Text(source(\"rien.vk\"))\n}\n",
        Schema::builtin(),
        |_| Err("absent".to_string()),
    );
    let s = surface(p.view("A"));
    assert!(s.texts().iter().any(|t| t.contains("rien.vk")), "{:?}", s.texts());
}

#[test]
fn le_code_d_un_fichier_en_lecture_seule() {
    let src = r#"
view Code {
    @State var code = source("verre.vk")
    TextEditor(text: $code)
        .readOnly()
        .frame(300, 200)
}
"#;
    let p = Program::with_loader(src, Schema::builtin(), |_| Ok("view Verre {}\n".to_string()));
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let mut s = surface(p.view("Code"));
    let r = s.rects_of("TextEditor")[0];
    s.handle(InputEvent::PointerDown {
        position: r.center(),
        button: PointerButton::Primary,
    });
    s.handle(InputEvent::PointerUp {
        position: r.center(),
        button: PointerButton::Primary,
    });
    s.handle(InputEvent::Char('x'));
    s.frame();
    let editor = s.rects_of("TextEditor").len();
    assert_eq!(editor, 1);
    let p2 = ok("view A {\n    Text(\"a\").readOnly(false)\n}\n");
    drop(p2);
    // Le texte n'a pas changé : la vue se redessine pareil.
    let again = surface(p.view("Code"));
    assert_eq!(s.rects_of("TextEditor"), again.rects_of("TextEditor"));
}

#[test]
fn vk_preview_suit_le_texte_et_garde_le_dernier_apercu_valide() {
    let src = r#"
view Hub {
    @State var code = "view Verre {\n    @Param var titre: String = \"?\"\n    @State var n = 0\n    Button(\"\\(titre) \\(n)\") {\n        n += 1\n    }\n}\n"
    VStack {
        TextEditor(text: $code)
            .frame(300, 120)
        VkPreview(source: code, view: "Verre", params: { titre: "Verre" })
    }
}
"#;
    let p = ok(src);
    let mut s = surface(p.view("Hub"));
    assert!(s.texts().contains(&"Verre 0".to_string()), "{:?}", s.texts());
    click_button(&mut s, 0);
    assert!(s.texts().contains(&"Verre 1".to_string()), "{:?}", s.texts());

    // Le code change (au clavier dans le hub) : l'aperçu suit et garde son état.
    let r = s.rects_of("TextEditor")[0];
    s.handle(InputEvent::PointerDown {
        position: r.origin,
        button: PointerButton::Primary,
    });
    s.handle(InputEvent::PointerUp {
        position: r.origin,
        button: PointerButton::Primary,
    });
    for c in "// note\n".chars() {
        if c == '\n' {
            s.handle(InputEvent::Key {
                key: KeyEquivalent::Enter,
                modifiers: Modifiers::NONE,
                pressed: true,
                repeat: false,
            });
        } else {
            s.handle(InputEvent::Char(c));
        }
    }
    s.frame();
    s.frame();
    assert!(s.texts().contains(&"Verre 1".to_string()), "{:?}", s.texts());

    // Un code faux : un bandeau d'erreur, et le dernier aperçu reste.
    s.handle(InputEvent::Char('}'));
    s.frame();
    s.frame();
    let t = s.texts();
    assert!(t.contains(&"Verre 1".to_string()), "{t:?}");
    assert!(t.iter().any(|x| x.contains("attendu")), "{t:?}");
}

/// A closure is copied each time its view is evaluated: the preview compiled inside it stays.
#[test]
fn a_preview_inside_a_closure_keeps_its_state_when_the_host_is_rebuilt() {
    let src = r#"
view Hub {
    @State var code = "view Verre {\n    @State var n = 0\n    Button(\"Verre \\(n)\") {\n        n += 1\n    }\n}\n"
    @State var title = "a"
    VStack {
        Button("Rename") { title = title + "a" }
        GeometryReader { area in
            VStack {
                Text(title)
                VkPreview(source: code, view: "Verre")
            }
        }
    }
}
"#;
    let p = ok(src);
    let mut s = surface(p.view("Hub"));
    click_button(&mut s, 1);
    assert!(s.texts().contains(&"Verre 1".to_string()), "{:?}", s.texts());

    // The host changes its own state, then the window changes size.
    click_button(&mut s, 0);
    s.frame();
    let t = s.texts();
    assert!(
        t.contains(&"aa".to_string()) && t.contains(&"Verre 1".to_string()),
        "{t:?}"
    );
    s.resize(Size::new(500.0, 360.0), 1.0);
    s.frame();
    s.frame();
    assert!(s.texts().contains(&"Verre 1".to_string()), "{:?}", s.texts());
}

#[test]
fn a_click_in_a_preview_picks_the_view_declared_under_it() {
    let src = r#"
view Hub {
    @State var code = "view P {\n    VStack {\n        Text(\"a\").frame(width: 100, height: 40)\n        Button(\"b\") {\n            n += 1\n        }\n    }\n    @State var n = 0\n}\n"
    @State var picking = true
    @State var picked = "none"
    @State var place = { line: 0, column: 0 }
    VStack {
        VkPreview(source: code, view: "P")
            .sourcePicker(picking: picking, selected: place) { p in
                let d = vkDeclarationAt(code, p.line, p.column)
                picked = "\(d.name) \(p.line):\(p.column) \(d.start)"
                place = p
            }
        Text(picked)
        Text(vkDeclarationAt(code, 60).name)
    }
}
"#;
    let p = ok(src);
    let mut s = surface(p.view("Hub"));
    let click = |s: &mut Surface, at: Point| {
        s.handle(InputEvent::PointerDown {
            position: at,
            button: PointerButton::Primary,
        });
        s.handle(InputEvent::PointerUp {
            position: at,
            button: PointerButton::Primary,
        });
        s.frame();
    };
    // The text of the preview: its declaration, and its place in the code.
    let a = s
        .rects_of("Text")
        .into_iter()
        .zip(s.texts())
        .find(|(_, t)| t == "a")
        .map(|(r, _)| r)
        .expect("the text of the preview");
    click(&mut s, a.center());
    let code = "view P {\n    VStack {\n        Text(\"a\")";
    let start = code.len() - "Text(\"a\")".len();
    assert!(
        s.texts().contains(&format!("Text 3:9 {start}")),
        "{:?}",
        s.texts()
    );
    // While picking, the button of the preview does not run: it is picked.
    let b = s.rects_of("Button")[0];
    click(&mut s, b.center());
    assert!(
        s.texts().iter().any(|t| t.starts_with("Button 4:9")),
        "{:?}",
        s.texts()
    );
    assert!(s.texts().contains(&"b".to_string()));
    // The outline of the picked view is drawn in the accent of the theme, its token already resolved.
    let outline = s.draw_list().commands.iter().find_map(|c| match c {
        veka_graphics::DrawCommand::StrokeShape { paint, width, .. } if *width == 2.0 => Some(paint.clone()),
        _ => None,
    });
    assert!(matches!(outline, Some(veka_ui::Paint::Solid(_))), "{outline:?}");
    // The declaration under a byte of the code.
    assert!(s.texts().contains(&"Text".to_string()), "{:?}", s.texts());
}

#[test]
fn a_pick_gives_the_chain_of_declarations_and_reaches_views_with_no_area() {
    // Line 2: the VStack; line 3: the Text; line 4: an empty HStack (no area); line 5: a Spacer.
    let src = r#"
view Hub {
    @State var code = "view P {\n    VStack(spacing: 0) {\n        Text(\"a\").frame(width: 100, height: 40)\n        HStack { }\n        Spacer()\n    }\n}\n"
    @State var picked = "none"
    VStack(spacing: 0) {
        VkPreview(source: code, view: "P")
            .frame(width: 300, height: 200)
            .sourcePicker(picking: true) { p in
                picked = "\(p.line):\(p.column) | \(p.chain[0].line):\(p.chain[0].column) \(p.chain[1].line):\(p.chain[1].column)"
            }
        Text(picked)
    }
}
"#;
    let p = ok(src);
    let mut s = surface(p.view("Hub"));
    let click = |s: &mut Surface, at: Point| {
        for e in [
            InputEvent::PointerDown {
                position: at,
                button: PointerButton::Primary,
            },
            InputEvent::PointerUp {
                position: at,
                button: PointerButton::Primary,
            },
        ] {
            s.handle(e);
        }
        s.frame();
    };
    let a = s
        .rects_of("Text")
        .into_iter()
        .zip(s.texts())
        .find(|(_, t)| t == "a")
        .map(|(r, _)| r)
        .expect("the text of the preview");
    // The text, then the stack that contains it.
    click(&mut s, a.center());
    assert!(
        s.texts().iter().any(|t| t.starts_with("3:9 | 3:9 2:5")),
        "{:?}",
        s.texts()
    );
    // Just under the text's frame: the empty HStack (no area), inside the VStack.
    let empty = s.rects_of("HStack")[0];
    assert!(empty.height() < 1.0, "{empty:?}");
    click(&mut s, Point::new(a.center().x, empty.y() + 2.0));
    assert!(
        s.texts().iter().any(|t| t.starts_with("4:9 | 4:9 2:5")),
        "{:?}",
        s.texts()
    );
    // Lower: the Spacer, which has room.
    click(&mut s, Point::new(a.center().x, empty.y() + 60.0));
    assert!(
        s.texts().iter().any(|t| t.starts_with("5:9 | 5:9 2:5")),
        "{:?}",
        s.texts()
    );
}

#[test]
fn vk_functions_rewrite_the_declarations_of_a_text() {
    let src = r#"
view Hub {
    @State var code = "view P {\n    VStack {\n        Text(\"a\")\n        Button(\"b\") {\n        }\n    }\n}\n"
    @State var broken = "view A {\n    Text(\"a\"\n}\n"
    VStack {
        let red = vkSetModifier(code, "0.0", "foregroundStyle", ".red")
        Text(red.ok ? "set \(red.id)" : "refused")
        Text(vkModifiers(red.code, "0.0")[0].name)
        let added = vkInsertChild(code, "0", 9, "Toggle(\"c\", isOn: $on)")
        Text("inserted \(added.id)")
        let copy = vkDuplicate(code, "0.1")
        Text("copy \(copy.id) \(vkDeclarations(copy.code).count)")
        let moved = vkMove(code, "0.0", "0.1", 0)
        Text("moved \(moved.id)")
        let gone = vkRemove(code, "0.0")
        Text("left \(vkDeclarations(gone.code).count)")
        let state = vkAddState(code, "P", "on", "false")
        Text("state \(state.ok)")
        Text("again \(vkAddState(state.code, "P", "on", "true").ok)")
        Text("label \(vkArgument(vkSetArgument(code, "0.1", "role", ".destructive").code, "0.1", "role"))")
        Text("place \(vkDeclarations(code)[2].parent) \(vkDeclarations(code)[2].index)")
        Text("errors \(vkErrors(code).count) \(vkErrors(broken).first.line)")
    }
}
"#;
    let p = ok(src);
    let mut s = surface(p.view("Hub"));
    s.frame();
    let t = s.texts();
    for want in [
        "set 0.0",
        "foregroundStyle",
        "inserted 0.2",
        "copy 0.2 4",
        "moved 0.0.0",
        "left 2",
        "state true",
        "again false",
        "label .destructive",
        "place 0 1",
        "errors 0 3",
    ] {
        assert!(t.contains(&want.to_string()), "{want}: {t:?}");
    }
}

#[test]
fn vk_functions_describe_components_and_values() {
    let src = r##"
view Hub {
    VStack {
        let button = vkComponent("Button")
        Text("button \(button.kind) \(button.params[0].name) \(button.params[0].title) \(button.params[0].type)")
        Text("role \(button.params[1].type) \(button.params[1].values.contains("destructive"))")
        Text("image \(vkComponent("Image").params[0].title)")
        Text("padding \(vkComponent("padding").kind)")
        Text("unknown [\(vkComponent("Nope").kind)]")
        Text("literal \(vkLiteral("\"Hi\"").kind) \(vkLiteral("\"Hi\"").value)")
        Text("literal \(vkLiteral("-2.5").kind) \(vkLiteral(".medium").value) \(vkLiteral("true").kind)")
        Text("literal \(vkLiteral("count + 1").kind) \(vkLiteral("\"n \\(n)\"").kind) \(vkLiteral("\"n \\(n)\"").value) \(vkLiteral("").kind)")
        Text("template \(vkTemplate("{n} {m} \"x\"", ["n"]))")
        Text("quote \(vkQuote("Say \"hi\""))")
        Text("color \(vkColorCode(rgb(1, 0.5, 0))) \(vkColorCode(rgba(0, 0, 1, 0.25))) \(vkColorCode(vkColorOf("rgb(0.2, 0.4, 1)"))) \(vkColorCode(vkColorOf(".Tint")))")
        Text("code \(vkNumberCode(28.0)) \(vkNumberCode(-0.25))")
        Text("hex \(vkColorCode(vkColorOf("#FF0000")))")
        Text("part \(vkPart("width: 20, height: 8", "height")) \(vkWithPart("20", "", "")) \(vkWithPart("", "width", "4"))")
        Text("number \(vkNumberOf("-2", "")) \(vkNumberOf(".medium", "spacing")) \(vkNumberOf(".title", "font")) \(vkNumberOf(".bold", "weight")) \(vkNumberOf("a + 1", "font"))")
        Text("paint \(vkPaint("").kind) \(vkPaint(".Foreground.secondary").kind) \(vkPaint("rgb(1, 0, 0)").kind) \(vkPaint("f(1)").kind)")
        let across = vkGradientCode(rgb(1, 0, 0), rgb(0, 0, 1), 90)
        Text("gradient \(across) \(vkPaint(across).kind) \(vkPaint(across).angle)")
        Text("turned \(vkPaint(vkGradientCode(rgb(1, 0, 0), rgb(0, 0, 1), 215)).angle)")
        Text("named \(vkPaint("LinearGradient(colors: [rgb(1, 0, 0), #0000FF], from: .top, to: .bottom)").angle)")
        Text("Free").font(size: 40).background(LinearGradient(colors: [rgb(1, 0, 0), rgb(0, 0, 1)], from: [0, 0.5], to: [1, 0.5]))
        Text("modifiers \(vkModifierNames("linel", 0)) \(vkModifierNames("", 2).count) \(vkModifierNames("", 0).count > 50)")
        Text("first \(vkArgument("view P {\n    Text(\"a\")\n}\n", "0", ""))")
    }
}
"##;
    let p = ok(src);
    let mut s = surface(p.view("Hub"));
    s.frame();
    let t = s.texts();
    for want in [
        "button view title Title string",
        "role enum true",
        "image System name",
        "padding modifier",
        "unknown []",
        "literal string Hi",
        "literal number medium bool",
        "literal expression string n {n} none",
        "template \"\\(n) {m} \\\"x\\\"\"",
        "quote \"Say \\\"hi\\\"\"",
        "color rgb(1, 0.5, 0) rgba(0, 0, 1, 0.25) rgb(0.2, 0.4, 1) rgb(0, 0, 0)",
        "code 28 -0.25",
        "hex rgb(1, 0, 0)",
        "part 8  width: 4",
        "number -2.0 12.0 28.0 700.0 0.0",
        "paint none token color other",
        "gradient LinearGradient(colors: [rgb(1, 0, 0), rgb(0, 0, 1)], from: [0, 0.5], to: [1, 0.5]) gradient 90.0",
        "turned 215.0",
        "named 180.0",
        "modifiers [lineLimit] 2 true",
        "first \"a\"",
    ] {
        assert!(t.contains(&want.to_string()), "{want}: {t:?}");
    }
}

#[test]
fn vk_functions_read_and_write_data_and_actions() {
    let src = r#"
view Hub {
    @State var code = "view P {\n    @State var count = 0\n    Button(\"b\") {\n        count += 1\n    }\n}\n"
    VStack {
        Text("states \(vkStates(code, "P").count) \(vkStates(code, "P")[0].name) \(vkStates(code, "P")[0].kind)")
        let a = vkAction(code, "0")
        Text("steps \(a.ok) \(a.steps[0].kind) \(a.steps[0].target) \(a.steps[0].value) \(a.steps[0].index)")
        let set = vkSetAction(code, "0", ["count = 0", "openURL(\"https://veka.dev\")"])
        Text("set \(set.ok) \(vkAction(set.code, "0").steps[1].kind)")
        Text("step \(vkStep("on = !on").kind)")
    }
}
"#;
    let p = ok(src);
    let mut s = surface(p.view("Hub"));
    s.frame();
    let t = s.texts();
    for want in [
        "states 1 count number",
        "steps true add count 1 0",
        "set true link",
        "step toggle",
    ] {
        assert!(t.contains(&want.to_string()), "{want}: {t:?}");
    }
}

#[test]
fn an_option_click_uses_the_preview_instead_of_picking() {
    let src = r#"
view Hub {
    @State var code = "view P {\n    @State var n = 0\n    Button(\"n \\(n)\") {\n        n += 1\n    }\n}\n"
    @State var picked = "none"
    VStack {
        VkPreview(source: code, view: "P")
            .sourcePicker(picking: true) { p in
                picked = "\(p.line):\(p.column)"
            }
        Text(picked)
    }
}
"#;
    let p = ok(src);
    let mut s = surface(p.view("Hub"));
    let click = |s: &mut Surface, at: Point| {
        for e in [
            InputEvent::PointerDown {
                position: at,
                button: PointerButton::Primary,
            },
            InputEvent::PointerUp {
                position: at,
                button: PointerButton::Primary,
            },
        ] {
            s.handle(e);
        }
        s.frame();
    };
    let b = s.rects_of("Button")[0].center();
    click(&mut s, b);
    assert!(s.texts().contains(&"3:5".to_string()), "picked: {:?}", s.texts());
    assert!(s.texts().contains(&"n 0".to_string()), "{:?}", s.texts());
    // ⌥ (Alt) held: the button runs, nothing is picked.
    s.handle(InputEvent::Modifiers(veka_foundation::Modifiers::ALT));
    s.handle(InputEvent::PointerMoved { position: b });
    click(&mut s, b);
    assert!(s.texts().contains(&"n 1".to_string()), "{:?}", s.texts());
    s.handle(InputEvent::Modifiers(veka_foundation::Modifiers::NONE));
    click(&mut s, b);
    assert!(
        s.texts().contains(&"n 1".to_string()),
        "picking again: {:?}",
        s.texts()
    );
}

const WINDOWED: &str = r#"
view Hub {
    @State var code = "window Main(title: \"Notes\", width: 300, height: 200, minWidth: 200, minHeight: 150) {\n    Text(\"body\")\n}\nview P {\n    Text(\"p\")\n}\n"
    @State var size = [300, 200]
    @State var picked = "none"
    VStack(spacing: 0) {
        VkPreview(source: code, window: "Main", platform: .macos, size: $size)
            .frame(width: 600, height: 340)
            .sourcePicker(picking: true) { p in picked = "\(p.line)" }
        Text("size \(size[0]) \(size[1]) \(picked)")
    }
}
"#;

#[test]
fn a_preview_shows_the_view_in_its_window_and_resizes_it() {
    let p = ok(WINDOWED);
    let mut s = surface(p.view("Hub"));
    s.frame();
    let texts = s.texts();
    assert!(
        texts.contains(&"Notes".to_string()),
        "the title of the system bar: {texts:?}"
    );
    assert!(
        texts.contains(&"body".to_string()),
        "the window's content: {texts:?}"
    );
    // The title bar and its buttons do not act on the window that shows the preview.
    assert!(s.regions().is_empty(), "{:?}", s.regions());
    let lights = s.rects_of("WindowControls")[0];
    let at = Point::new(lights.x() + 6.0, lights.center().y);
    for e in [
        InputEvent::PointerMoved { position: at },
        InputEvent::PointerDown {
            position: at,
            button: PointerButton::Primary,
        },
        InputEvent::PointerUp {
            position: at,
            button: PointerButton::Primary,
        },
    ] {
        s.handle(e);
    }
    s.frame();
    assert!(s.take_window_actions().is_empty());
    // The content is 300 × 200 under a 28-point bar.
    let frame = s.rects_of("windowPreview")[0];
    assert_eq!((frame.width(), frame.height()), (300.0, 228.0), "{frame:?}");
    // The handle at the bottom right corner: the size follows, within the minimum, and comes back.
    let corner = Point::new(frame.max_x() - 4.0, frame.max_y() - 4.0);
    let to = |dx: f32, dy: f32| Point::new(corner.x + dx, corner.y + dy);
    s.handle(InputEvent::PointerDown {
        position: corner,
        button: PointerButton::Primary,
    });
    for (dx, dy) in [(10.0, 10.0), (40.0, 20.0)] {
        s.handle(InputEvent::PointerMoved { position: to(dx, dy) });
        s.frame();
    }
    let frame = s.rects_of("windowPreview")[0];
    // Centered, it grows on both sides: twice the move, so its corner stays under the pointer.
    assert_eq!((frame.width(), frame.height()), (380.0, 268.0), "live: {frame:?}");
    assert!((frame.max_x() - 4.0 - to(40.0, 20.0).x).abs() < 0.5, "{frame:?}");
    s.handle(InputEvent::PointerMoved {
        position: to(-500.0, -500.0),
    });
    s.handle(InputEvent::PointerUp {
        position: to(-500.0, -500.0),
        button: PointerButton::Primary,
    });
    s.frame();
    s.frame();
    assert!(
        s.texts().iter().any(|t| t.starts_with("size 200 150")),
        "{:?}",
        s.texts()
    );
    // Picking still finds the declarations inside the window.
    let body = s
        .rects_of("Text")
        .into_iter()
        .zip(s.texts())
        .find(|(_, t)| t == "body")
        .map(|(r, _)| r)
        .expect("the content");
    s.handle(InputEvent::PointerDown {
        position: body.center(),
        button: PointerButton::Primary,
    });
    s.handle(InputEvent::PointerUp {
        position: body.center(),
        button: PointerButton::Primary,
    });
    s.frame();
    assert!(s.texts().iter().any(|t| t.ends_with(" 2")), "{:?}", s.texts());
}

#[test]
fn a_preview_window_follows_its_chrome() {
    let custom = r#"
view Hub {
    @State var code = "window Main(chrome: .custom, width: 200, height: 100) {\n    Text(\"body\")\n}\n"
    VkPreview(source: code, window: true, platform: .windows)
}
"#;
    let p = ok(custom);
    let mut s = surface(p.view("Hub"));
    s.frame();
    assert!(
        s.rects_of("WindowControls").is_empty(),
        "the app draws its own bar"
    );
    let frame = s.rects_of("windowPreview")[0];
    assert_eq!((frame.width(), frame.height()), (200.0, 100.0));
    // No window declared: a default window around the view.
    let plain = r#"
view Hub {
    @State var code = "view P {\n    Text(\"p\")\n}\n"
    VkPreview(source: code, view: "P", window: true, platform: .windows)
}
"#;
    let p = ok(plain);
    let mut s = surface(p.view("Hub"));
    s.frame();
    assert!(s.texts().contains(&"P".to_string()), "{:?}", s.texts());
    assert_eq!(s.rects_of("WindowControls").len(), 1);
}

#[test]
fn a_preview_window_cuts_content_taller_than_it() {
    let tall = r#"
view Hub {
    @State var code = "view P {\n    @State var tapped = false\n    Text(tapped ? \"tapped\" : \"fresh\")\n        .frame(width: 200, height: 400)\n        .onTapGesture { tapped = true }\n}\nwindow Main(width: 200, height: 100) {\n    P()\n}\n"
    VkPreview(source: code, window: true, platform: .macos)
}
"#;
    let p = ok(tall);
    let mut s = surface(p.view("Hub"));
    s.frame();
    let frame = s.rects_of("windowPreview")[0];
    let tap = |s: &mut Surface, y: f32| {
        let position = Point::new(frame.center().x, y);
        let button = PointerButton::Primary;
        s.handle(InputEvent::PointerDown { position, button });
        s.handle(InputEvent::PointerUp { position, button });
        s.frame();
        s.texts().contains(&"tapped".to_string())
    };
    // The content runs past both edges of the window, centered: over the title bar it isn't there.
    assert!(!tap(&mut s, frame.origin.y + 10.0), "{:?}", s.texts());
    assert!(tap(&mut s, frame.center().y), "{:?}", s.texts());
}

#[test]
fn a_sheet_above_a_picking_preview_keeps_its_clicks() {
    let src = r#"
view Hub {
    @State var code = "view P {\n    Text(\"a\").frame(maxWidth: .infinity, maxHeight: .infinity)\n}\n"
    @State var shown = true
    @State var picked = "none"
    VStack {
        VkPreview(source: code, view: "P")
            .sourcePicker(picking: true) { p in picked = "\(p.line)" }
        Text(picked)
    }
    .sheet(isPresented: $shown) {
        Button("Cancel") { shown = false }
    }
}
"#;
    let p = ok(src);
    let mut s = surface(p.view("Hub"));
    for _ in 0..40 {
        s.frame();
    }
    let click = |s: &mut Surface, at: Point| {
        s.handle(InputEvent::PointerDown {
            position: at,
            button: PointerButton::Primary,
        });
        s.handle(InputEvent::PointerUp {
            position: at,
            button: PointerButton::Primary,
        });
        for _ in 0..40 {
            s.frame();
        }
    };
    // Beside the sheet, over the preview: the sheet's backdrop takes the click, nothing is picked.
    click(&mut s, Point::new(10.0, 10.0));
    assert!(s.texts().contains(&"none".to_string()), "{:?}", s.texts());
    // The sheet's button works while the preview below picks.
    let cancel = s.rects_of("Button")[0];
    click(&mut s, cancel.center());
    let closed = s.rects_of("Button").iter().all(|r| r.size.width == 0.0);
    assert!(closed, "the sheet stays open: {:?}", s.rects_of("Button"));
    // Without the sheet, a click on the preview picks again.
    let a = s.rects_of("Text")[0];
    click(&mut s, a.center());
    assert!(s.texts().contains(&"2".to_string()), "{:?}", s.texts());
}

#[test]
fn a_preview_that_switches_to_another_view_starts_it_fresh() {
    let src = r#"
view Hub {
    @State var second = false
    VStack {
        Button("switch") { second = true }
        VkPreview(source: second ? "view B {\n    @State var items = [1]\n    Text(\"b\")\n}\n" : "view A {\n    Text(\"a\")\n}\n", view: "")
    }
}
"#;
    let p = ok(src);
    let mut s = surface(p.view("Hub"));
    assert!(s.texts().contains(&"a".to_string()), "{:?}", s.texts());
    click_button(&mut s, 0);
    s.frame();
    assert!(s.texts().contains(&"b".to_string()), "{:?}", s.texts());
}

#[test]
fn a_preview_keeps_its_state_while_its_view_is_edited() {
    let src = r#"
view Hub {
    @State var label = "n"
    VStack {
        Button("edit") { label = "count" }
        VkPreview(source: "view A {\n    @State var n = 0\n    Button(\"\(label) \\(n)\") { n += 1 }\n}\n", view: "")
    }
}
"#;
    let p = ok(src);
    let mut s = surface(p.view("Hub"));
    click_button(&mut s, 1);
    s.frame();
    assert!(s.texts().contains(&"n 1".to_string()), "{:?}", s.texts());
    click_button(&mut s, 0);
    s.frame();
    assert!(s.texts().contains(&"count 1".to_string()), "{:?}", s.texts());
}

/// `prefix` cuts a text between characters, and keeps a short one whole.
#[test]
fn a_text_gives_its_first_characters() {
    let p = Program::new("view App { Text(\"été\".prefix(2) + \"|\" + \"ab\".prefix(9)) }");
    let mut s = Surface::new(p.view("App"));
    s.resize(Size::new(200.0, 100.0), 1.0);
    s.frame();
    assert_eq!(Program::take_runtime_error(), None);
    assert_eq!(s.texts(), ["ét|ab"]);
}

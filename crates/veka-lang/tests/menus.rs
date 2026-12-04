//! `Menu`, `.contextMenu`, `.toolbar` et `TabView` en `.vk`.

use veka_lang::{Program, parse, print};
use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

fn surface(view: Element, w: f32, h: f32) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(w, h), 1.0);
    s.frame();
    s
}

fn click_with(s: &mut Surface, p: Point, button: PointerButton) {
    s.handle(InputEvent::PointerMoved { position: p });
    s.handle(InputEvent::PointerDown { position: p, button });
    s.handle(InputEvent::PointerUp { position: p, button });
    s.frame();
}

fn click(s: &mut Surface, p: Point) {
    click_with(s, p, PointerButton::Primary);
}

fn ok(src: &str) -> Program {
    let p = Program::new(src);
    let e: Vec<String> = p.errors().iter().map(ToString::to_string).collect();
    assert!(e.is_empty(), "{e:?}");
    p
}

#[test]
fn menu_en_vk_lance_les_actions() {
    let p = ok(r#"
view Barre {
    @State var dernier = "rien"

    VStack {
        Menu("Fichier") {
            Button("Ouvrir") {
                dernier = "ouvrir"
            }
            Divider()
            Button("Quitter") {
                dernier = "quitter"
            }
        }
        Text(dernier)
    }
    .padding(20)
}
"#);
    let mut s = surface(p.view("Barre"), 300.0, 200.0);
    assert!(s.texts().contains(&"rien".to_string()));
    let bouton = s.rects_of("Picker")[0].center();
    click(&mut s, bouton);
    let items = s.rects_of("MenuItem");
    assert_eq!(items.len(), 2);
    click(&mut s, items[1].center());
    assert!(s.texts().contains(&"quitter".to_string()), "{:?}", s.texts());
}

#[test]
fn context_menu_et_toolbar_en_vk() {
    let p = ok(r#"
view Zone {
    @State var dernier = "rien"

    Text("zone")
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .contextMenu {
            Button("Renommer") {
                dernier = "renommer"
            }
            Button("Supprimer") {
                dernier = "supprimer"
            }
        }
        .toolbar {
            Text(dernier)
            Spacer()
            Button("Aide") {
                dernier = "aide"
            }
        }
}
"#);
    let mut s = surface(p.view("Zone"), 400.0, 300.0);
    // La barre d'outils est en haut, avec l'état.
    assert_eq!(s.texts()[0], "rien");
    let aide = s.rects_of("Button")[0];
    assert!(aide.max_y() < 60.0 && aide.max_x() > 350.0, "{aide:?}");
    click(&mut s, aide.center());
    assert_eq!(s.texts()[0], "aide");
    // Clic droit au milieu de la zone.
    click_with(&mut s, Point::new(200.0, 150.0), PointerButton::Secondary);
    let items = s.rects_of("MenuItem");
    assert_eq!(items.len(), 2, "le menu est ouvert");
    click(&mut s, items[0].center());
    assert_eq!(s.texts()[0], "renommer");
}

#[test]
fn tab_view_en_vk() {
    let p = ok(r#"
view Onglets {
    @State var onglet = "b"

    TabView(selection: $onglet) {
        Text("contenu A")
            .tabItem("Alpha")
            .tag("a")
        Text("contenu B")
            .tabItem("Beta")
            .tag("b")
    }
}
"#);
    let mut s = surface(p.view("Onglets"), 400.0, 300.0);
    assert!(
        s.texts().contains(&"contenu B".to_string()),
        "l'état choisit Beta"
    );
    assert!(!s.texts().contains(&"contenu A".to_string()));
    let i = s.texts().iter().position(|t| t == "Alpha").unwrap();
    let alpha = s.rects_of("Text")[i].center();
    click(&mut s, alpha);
    assert!(s.texts().contains(&"contenu A".to_string()), "{:?}", s.texts());
}

#[test]
fn les_blocs_se_relisent() {
    let src = r#"
view Vue {
    Text("x")
        .contextMenu {
            Button("A") {
            }
            Divider()
        }
        .toolbar {
            Spacer()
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

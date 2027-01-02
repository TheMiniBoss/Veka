//! `Menu`, `.contextMenu`, `.toolbar` and `TabView` in `.vk`.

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
fn a_menu_in_vk_runs_its_actions() {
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
fn context_menu_and_toolbar_in_vk() {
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
    // The toolbar is at the top, with the state.
    assert_eq!(s.texts()[0], "rien");
    let aide = s.rects_of("Button")[0];
    assert!(aide.max_y() < 60.0 && aide.max_x() > 350.0, "{aide:?}");
    click(&mut s, aide.center());
    assert_eq!(s.texts()[0], "aide");
    // Right click in the middle of the area.
    click_with(&mut s, Point::new(200.0, 150.0), PointerButton::Secondary);
    let items = s.rects_of("MenuItem");
    assert_eq!(items.len(), 2, "le menu est ouvert");
    click(&mut s, items[0].center());
    assert_eq!(s.texts()[0], "renommer");
}

#[test]
fn tab_view_in_vk() {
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
fn the_blocks_read_back() {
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

#[test]
fn sheet_and_popover_in_vk() {
    let p = ok(r#"
view Fenetre {
    @State var reglages = false
    @State var aide = false

    VStack {
        Button("Réglages") {
            reglages = true
        }
        Button("Aide") {
            aide = true
        }
    }
    .sheet(isPresented: $reglages) {
        VStack {
            Text("Titre de la feuille")
            Button("Fermer") {
                reglages = false
            }
        }
        .padding(20)
    }
    .popover(isPresented: $aide) {
        Text("Un conseil")
    }
}
"#);
    let mut s = surface(p.view("Fenetre"), 400.0, 300.0);
    assert!(!s.texts().contains(&"Titre de la feuille".to_string()) || s.rects_of("Sheet")[0].width() == 0.0);
    let i = s.texts().iter().position(|t| t == "Réglages").unwrap();
    let bouton = s.rects_of("Text")[i].center();
    click(&mut s, bouton);
    assert!(s.rects_of("Sheet")[0].width() > 0.0);
    let i = s.texts().iter().position(|t| t == "Fermer").unwrap();
    let fermer = s.rects_of("Text")[i].center();
    click(&mut s, fermer);
    assert_eq!(
        s.rects_of("Sheet")[0].width(),
        0.0,
        "la feuille s'est fermée par son état"
    );
    let i = s.texts().iter().position(|t| t == "Aide").unwrap();
    let aide = s.rects_of("Text")[i].center();
    click(&mut s, aide);
    assert!(s.rects_of("Popover")[0].width() > 0.0);
}

#[test]
fn on_cursor_change_in_vk() {
    let p = ok(r#"
view Editeur {
    @State var code = ""
    @State var position = "—"

    VStack {
        TextEditor(text: $code)
            .frame(width: 300, height: 100)
            .onCursorChange { c in
                position = "ligne \(c.line), colonne \(c.column)"
            }
        Text(position)
    }
}
"#);
    let mut s = surface(p.view("Editeur"), 400.0, 300.0);
    let zone = s.rects_of("TextEditor")[0];
    click(&mut s, Point::new(zone.x() + 10.0, zone.y() + 10.0));
    for c in "ab".chars() {
        s.handle(InputEvent::Char(c));
    }
    s.frame();
    assert!(
        s.texts().contains(&"ligne 1, colonne 3".to_string()),
        "{:?}",
        s.texts()
    );
}

#[test]
fn on_option_click_in_vk() {
    let p = ok(r#"
view Editor {
    @State var code = "Text"
    @State var told = "-"

    VStack {
        TextEditor(text: $code)
            .frame(width: 300, height: 100)
            .onOptionClick { c in
                told = "line \(c.line)"
            }
        Text(told)
    }
}
"#);
    let mut s = surface(p.view("Editor"), 400.0, 300.0);
    let zone = s.rects_of("TextEditor")[0];
    s.handle(InputEvent::Modifiers(veka_foundation::Modifiers::ALT));
    click(&mut s, Point::new(zone.x() + 10.0, zone.y() + 10.0));
    s.frame();
    assert!(s.texts().contains(&"line 1".to_string()), "{:?}", s.texts());
}

#[test]
fn on_appear_and_on_change_in_vk() {
    let p = ok(r#"
view Vue {
    @State var n = 0
    @State var journal = "début"

    VStack {
        Button("Plus") {
            n += 1
        }
        Text(journal)
            .onAppear {
                journal = "apparu"
            }
            .onChange(of: n) { nouveau in
                journal = "n vaut \(nouveau)"
            }
    }
}
"#);
    let mut s = surface(p.view("Vue"), 300.0, 200.0);
    s.frame();
    assert!(s.texts().contains(&"apparu".to_string()), "{:?}", s.texts());
    let i = s.texts().iter().position(|t| t == "Plus").unwrap();
    let plus = s.rects_of("Text")[i].center();
    click(&mut s, plus);
    s.frame();
    assert!(s.texts().contains(&"n vaut 1".to_string()), "{:?}", s.texts());
}

#[test]
fn color_picker_in_vk() {
    let p = ok(r#"
view Couleurs {
    @State var fond = rgb(0, 0, 1)

    VStack {
        ColorPicker("Fond", selection: $fond, supportsOpacity: false)
        Rectangle()
            .fill(fond)
            .frame(width: 50, height: 20)
    }
    .padding(20)
}
"#);
    let mut s = surface(p.view("Couleurs"), 400.0, 500.0);
    let pastille = s.rects_of("frame")[0];
    click(&mut s, pastille.center());
    // Three channels with their number fields, and the hexadecimal field.
    assert_eq!(
        s.rects_of("TextField").iter().filter(|r| r.width() > 0.0).count(),
        4
    );
    assert_eq!(s.rects_of("Slider").iter().filter(|r| r.width() > 0.0).count(), 3);
    let cases: Vec<_> = s
        .rects_of("RoundedRectangle")
        .into_iter()
        .filter(|r| (r.width() - 24.0).abs() < 0.5)
        .collect();
    click(&mut s, cases[0].center());
    assert!(!s.texts().contains(&"#0000FF".to_string()), "{:?}", s.texts());
}

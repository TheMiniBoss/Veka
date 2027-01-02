//! `Menu`, `.contextMenu`, `.toolbar` and `TabView`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use veka_graphics::DrawCommand;
use veka_ui::prelude::*;
use veka_ui::views::ButtonRole;
use veka_ui::{InputEvent, PointerButton};

fn surface(view: impl View + 'static, w: f32, h: f32) -> Surface {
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

fn right_click(s: &mut Surface, p: Point) {
    click_with(s, p, PointerButton::Secondary);
}

fn key(s: &mut Surface, k: KeyEquivalent) {
    s.handle(InputEvent::Key {
        key: k,
        modifiers: Modifiers::NONE,
        pressed: true,
        repeat: false,
    });
    s.frame();
}

fn fichier(log: Rc<RefCell<Vec<&'static str>>>) -> Element {
    let (a, b) = (log.clone(), log);
    Menu(
        "Fichier",
        vec![
            Button("Ouvrir", move || a.borrow_mut().push("ouvrir")),
            Divider(),
            Button("Quitter", move || b.borrow_mut().push("quitter")),
        ],
    )
}

#[test]
fn menu_s_ouvre_et_lance_l_action_choisie() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let mut s = surface(
        VStack![fichier(log.clone()), Text("dessous")].padding(20),
        300.0,
        200.0,
    );
    let bouton = s.rects_of("Picker")[0];
    assert_eq!(s.rects_of("Menu")[0].width(), 0.0, "fermé");
    assert!(
        s.texts().contains(&"Fichier".to_string()),
        "le titre est sur le bouton"
    );
    click(&mut s, bouton.center());
    assert!(s.rects_of("Menu")[0].width() > 0.0, "ouvert");
    // Two rows to choose from; the thin line is not one.
    let items = s.rects_of("MenuItem");
    assert_eq!(items.len(), 2);
    assert!(
        s.rects_of("Checkmark").is_empty() && s.rects_of("CheckmarkOff").is_empty(),
        "pas de coche dans un menu d'actions"
    );
    click(&mut s, items[1].center());
    assert_eq!(*log.borrow(), ["quitter"]);
    assert_eq!(s.rects_of("Menu")[0].width(), 0.0, "refermé");
}

#[test]
fn le_clavier_saute_le_filet() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let mut s = surface(fichier(log.clone()).padding(20), 300.0, 200.0);
    let bouton = s.rects_of("Picker")[0];
    click(&mut s, bouton.center());
    for k in [
        KeyEquivalent::ArrowDown,
        KeyEquivalent::ArrowDown,
        KeyEquivalent::Enter,
    ] {
        key(&mut s, k);
    }
    assert_eq!(*log.borrow(), ["quitter"], "↓ ↓ passe par-dessus le filet");
    click(&mut s, bouton.center());
    for k in [
        KeyEquivalent::ArrowDown,
        KeyEquivalent::ArrowDown,
        KeyEquivalent::ArrowUp,
        KeyEquivalent::Enter,
    ] {
        key(&mut s, k);
    }
    assert_eq!(*log.borrow(), ["quitter", "ouvrir"], "↑ saute aussi le filet");
}

#[test]
fn un_clic_a_cote_ferme_le_menu_sans_rien_lancer() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let mut s = surface(fichier(log.clone()).padding(20), 300.0, 200.0);
    let bouton = s.rects_of("Picker")[0];
    click(&mut s, bouton.center());
    click(&mut s, Point::new(280.0, 190.0));
    assert_eq!(s.rects_of("Menu")[0].width(), 0.0);
    assert!(log.borrow().is_empty());
}

#[test]
fn a_destructive_line_runs_its_action_and_closes_the_menu() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let a = log.clone();
    let mut s = surface(
        Menu(
            "More",
            vec![Button("Remove", move || a.borrow_mut().push("remove")).role(ButtonRole::Destructive)],
        )
        .padding(20),
        300.0,
        200.0,
    );
    let button = s.rects_of("Picker")[0].center();
    click(&mut s, button);
    let items = s.rects_of("MenuItem");
    assert_eq!(items.len(), 1);
    click(&mut s, items[0].center());
    assert_eq!(*log.borrow(), ["remove"]);
    assert_eq!(s.rects_of("Menu")[0].width(), 0.0, "closed");
    // The arrows reach it too.
    click(&mut s, button);
    key(&mut s, KeyEquivalent::ArrowDown);
    key(&mut s, KeyEquivalent::Enter);
    assert_eq!(*log.borrow(), ["remove", "remove"]);
}

/// As on macOS, a highlighted destructive line is written like any highlighted line: red on the highlight
/// reads badly.
#[test]
fn a_highlighted_destructive_line_takes_the_color_of_the_other_lines() {
    let mut s = surface(
        Menu(
            "More",
            vec![
                Button("Open", || {}),
                Button("Remove", || {}).role(ButtonRole::Destructive),
            ],
        )
        .padding(20),
        300.0,
        200.0,
    );
    let button = s.rects_of("Picker")[0].center();
    click(&mut s, button);
    let items = s.rects_of("MenuItem");
    // The paint of the text written in a line, once the menu has grown and settled.
    let mut ms = 0;
    let mut paint = |s: &mut Surface, line: Rect| {
        for _ in 0..60 {
            ms += 16;
            s.frame_at(veka_foundation::Instant::from_nanos(ms * 1_000_000));
        }
        let list = s.draw_list();
        let found = list.commands.iter().find_map(|c| match c {
            DrawCommand::Glyphs(run) => {
                let g = &list.glyphs[run.glyphs.start as usize];
                line.contains(Point::new(g.x, g.y)).then(|| run.paint.clone())
            }
            _ => None,
        });
        found.expect("a text in the line")
    };
    let plain = paint(&mut s, items[0]);
    let red = paint(&mut s, items[1]);
    assert_ne!(red, plain);
    s.handle(InputEvent::PointerMoved {
        position: items[1].center(),
    });
    assert_eq!(paint(&mut s, items[1]), plain);
    // The highlight gone, it is red again.
    key(&mut s, KeyEquivalent::ArrowUp);
    assert_eq!(paint(&mut s, items[1]), red);
}

#[test]
fn le_texte_d_un_menu_ne_se_choisit_pas() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let a = log.clone();
    let mut s = surface(
        Menu(
            "Vue",
            vec![Text("Titre"), Button("Zoom", move || a.borrow_mut().push("zoom"))],
        )
        .padding(20),
        300.0,
        200.0,
    );
    let bouton = s.rects_of("Picker")[0].center();
    click(&mut s, bouton);
    let items = s.rects_of("MenuItem");
    click(&mut s, items[0].center());
    assert!(log.borrow().is_empty());
    assert!(s.rects_of("Menu")[0].width() > 0.0, "reste ouvert");
    click(&mut s, items[1].center());
    assert_eq!(*log.borrow(), ["zoom"]);
}

#[test]
fn le_menu_contextuel_s_ouvre_au_clic_droit() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let (a, b) = (log.clone(), log.clone());
    let v = VStack![
        Text("Fichier.vk").padding(30).context_menu(vec![
            Button("Renommer", move || a.borrow_mut().push("renommer")),
            Divider(),
            Button("Supprimer", move || b.borrow_mut().push("supprimer")),
        ]),
        Text("ailleurs"),
    ];
    let mut s = surface(v, 300.0, 300.0);
    assert_eq!(s.rects_of("Menu")[0].width(), 0.0);
    // A left click opens nothing.
    let cible = s.rects_of("contextMenu")[0];
    click(&mut s, cible.center());
    assert_eq!(s.rects_of("Menu")[0].width(), 0.0);
    // The right click opens it, at the point of the click.
    let p = Point::new(cible.x() + 10.0, cible.y() + 10.0);
    right_click(&mut s, p);
    let menu = s.rects_of("Menu")[0];
    assert!(menu.width() > 0.0, "ouvert");
    assert!(
        (menu.x() - p.x).abs() < 1.0 && (menu.y() - p.y).abs() < 1.0,
        "{menu:?} au point {p:?}"
    );
    let items = s.rects_of("MenuItem");
    assert_eq!(items.len(), 2);
    click(&mut s, items[1].center());
    assert_eq!(*log.borrow(), ["supprimer"]);
    assert_eq!(s.rects_of("Menu")[0].width(), 0.0);
    // A click outside closes without running anything.
    right_click(&mut s, p);
    click(&mut s, Point::new(290.0, 290.0));
    assert_eq!(s.rects_of("Menu")[0].width(), 0.0);
    assert_eq!(log.borrow().len(), 1);
}

#[test]
fn le_menu_contextuel_reste_dans_la_fenetre() {
    let mut s = surface(
        Text("zone")
            .frame_flex(Flex::new().max(f32::INFINITY), Flex::new().max(f32::INFINITY))
            .context_menu(vec![Button("Un", || {}), Button("Deux", || {})]),
        200.0,
        200.0,
    );
    right_click(&mut s, Point::new(198.0, 198.0));
    let menu = s.rects_of("Menu")[0];
    assert!(menu.max_x() <= 200.0 && menu.max_y() <= 200.0, "{menu:?}");
}

#[test]
fn la_barre_d_outils_est_au_dessus_de_la_vue() {
    let n = Rc::new(Cell::new(0));
    let c = n.clone();
    let v = Text("contenu").toolbar(vec![
        Text("gauche"),
        Spacer(),
        Button("Droite", move || c.set(c.get() + 1)),
    ]);
    let mut s = surface(v, 400.0, 300.0);
    let t = s.texts();
    assert_eq!(t, ["gauche", "Droite", "contenu"]);
    let bouton = s.rects_of("Button")[0];
    assert!(
        bouton.max_x() > 360.0,
        "le Spacer pousse le bouton à droite : {bouton:?}"
    );
    assert!(bouton.max_y() < 60.0, "en haut");
    click(&mut s, bouton.center());
    assert_eq!(n.get(), 1);
}

#[test]
fn les_onglets_montrent_celui_qui_est_choisi() {
    let cell = Rc::new(Cell::new(None));
    let c = cell.clone();
    let v = component(move || {
        let t = State::new(0);
        c.set(Some(t));
        TabView(
            t,
            [
                (0, "Fichiers", Text("liste des fichiers")),
                (1, "Console", Text("sortie")),
                (2, "Réglages", Text("options")),
            ],
        )
    });
    let mut s = surface(v, 400.0, 300.0);
    let t = cell.get().unwrap();
    let texts = s.texts();
    assert!(texts.contains(&"liste des fichiers".to_string()));
    assert!(
        !texts.contains(&"sortie".to_string()),
        "seul l'onglet choisi est construit"
    );
    // A click on the title "Console".
    let titre = |s: &Surface, nom: &str| {
        let i = s.texts().iter().position(|x| x == nom).unwrap();
        s.rects_of("Text")[i].center()
    };
    let p = titre(&s, "Console");
    click(&mut s, p);
    assert_eq!(t.get(), 1);
    let texts = s.texts();
    assert!(texts.contains(&"sortie".to_string()) && !texts.contains(&"liste des fichiers".to_string()));
    // Changing the state from the code also changes the tab.
    t.set(2);
    s.frame();
    assert!(s.texts().contains(&"options".to_string()));
}

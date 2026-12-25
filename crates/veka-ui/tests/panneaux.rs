//! Les panneaux : `.frame(min/ideal/max)`, `HSplitView`, `VSplitView`, `DisclosureGroup` et `OutlineGroup`.

use std::cell::Cell;
use std::rc::Rc;

use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

fn surface(view: impl View + 'static, w: f32, h: f32) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(w, h), 1.0);
    s.frame();
    s
}

fn down(s: &mut Surface, p: Point) {
    s.handle(InputEvent::PointerDown {
        position: p,
        button: PointerButton::Primary,
    });
}

fn up(s: &mut Surface, p: Point) {
    s.handle(InputEvent::PointerUp {
        position: p,
        button: PointerButton::Primary,
    });
}

fn click(s: &mut Surface, p: Point) {
    down(s, p);
    up(s, p);
    s.frame();
}

fn moved(s: &mut Surface, p: Point) {
    s.handle(InputEvent::PointerMoved { position: p });
    s.frame();
}

/// Glisse de `from` à `to`.
fn drag(s: &mut Surface, from: Point, to: Point) {
    moved(s, from);
    down(s, from);
    moved(s, Point::new((from.x + to.x) * 0.5, (from.y + to.y) * 0.5));
    moved(s, to);
    up(s, to);
    s.frame();
}

/// Un panneau qui remplit sa place, avec des bornes.
fn pane(flex: Flex) -> Element {
    Rectangle()
        .fill(Color::Blue)
        .frame_flex(flex, Flex::new().max(f32::INFINITY))
}

fn widths(s: &Surface) -> Vec<f32> {
    s.rects_of("frame").iter().map(|r| r.width()).collect()
}

fn heights(s: &Surface) -> Vec<f32> {
    s.rects_of("frame").iter().map(|r| r.height()).collect()
}

#[test]
fn frame_souple_borne_et_remplit() {
    // `maxWidth: .infinity` : toute la place proposée.
    let s = surface(
        VStack![Text("x").frame_flex(Flex::new().max(f32::INFINITY), Flex::new())],
        300.0,
        100.0,
    );
    assert!((s.rects_of("frame")[0].width() - 300.0).abs() < 0.5);
    // Un minimum : jamais en dessous, même quand le contenu est plus petit.
    let s = surface(
        VStack![Text("x").frame_flex(Flex::new().min(120), Flex::new())],
        300.0,
        100.0,
    );
    assert!((s.rects_of("frame")[0].width() - 120.0).abs() < 0.5);
    // Un maximum : jamais au-dessus.
    let s = surface(
        VStack![
            Rectangle()
                .fill(Color::Red)
                .frame_flex(Flex::new().max(80), Flex::new().max(40))
        ],
        300.0,
        100.0,
    );
    let r = s.rects_of("frame")[0];
    assert!(
        (r.width() - 80.0).abs() < 0.5 && (r.height() - 40.0).abs() < 0.5,
        "{r:?}"
    );
}

#[test]
fn hsplit_partage_la_place_et_respecte_les_bornes() {
    let s = surface(
        HSplitView![
            pane(Flex::new().min(100).ideal(200).max(300)),
            pane(Flex::new().min(100))
        ],
        600.0,
        200.0,
    );
    let w = widths(&s);
    // Le premier garde sa taille idéale, le second prend le reste (moins le filet).
    assert!((w[0] - 200.0).abs() < 1.0, "{w:?}");
    assert!((w[1] - 399.0).abs() < 1.0, "{w:?}");
    assert_eq!(s.rects_of("HSplitView").len(), 1);
    assert!(heights(&s).iter().all(|h| (h - 200.0).abs() < 0.5));
}

#[test]
fn hsplit_la_poignee_se_glisse_et_les_bornes_tiennent() {
    let mut s = surface(
        HSplitView![
            pane(Flex::new().min(100).ideal(200).max(300)),
            pane(Flex::new().min(150))
        ],
        600.0,
        200.0,
    );
    let handle = Point::new(200.5, 100.0);
    drag(&mut s, handle, Point::new(250.5, 100.0));
    let w = widths(&s);
    assert!((w[0] - 250.0).abs() < 1.0, "{w:?}");
    assert!((w[0] + w[1] - 599.0).abs() < 1.0, "{w:?}");
    // Au-delà du maximum du premier panneau.
    drag(&mut s, Point::new(250.5, 100.0), Point::new(500.0, 100.0));
    let w = widths(&s);
    assert!((w[0] - 300.0).abs() < 1.0, "{w:?}");
    // Sous son minimum.
    drag(&mut s, Point::new(300.5, 100.0), Point::new(10.0, 100.0));
    let w = widths(&s);
    assert!((w[0] - 100.0).abs() < 1.0, "{w:?}");
}

#[test]
fn hsplit_garde_les_proportions_quand_la_fenetre_change() {
    let mut s = surface(
        HSplitView![
            pane(Flex::new().min(50).ideal(150)),
            pane(Flex::new().min(50).ideal(150))
        ],
        301.0,
        100.0,
    );
    let before = widths(&s);
    assert!((before[0] - 150.0).abs() < 1.0, "{before:?}");
    s.resize(Size::new(601.0, 100.0), 1.0);
    s.frame();
    let after = widths(&s);
    assert!(
        (after[0] - 300.0).abs() < 1.5 && (after[1] - 300.0).abs() < 1.5,
        "{after:?}"
    );
}

#[test]
fn hsplit_la_barre_laterale_garde_sa_largeur_quand_la_fenetre_grandit() {
    let mut s = surface(
        HSplitView![
            pane(Flex::new().min(100).ideal(200).max(300)),
            pane(Flex::new().min(100))
        ],
        600.0,
        200.0,
    );
    assert!((widths(&s)[0] - 200.0).abs() < 1.0);
    s.resize(Size::new(1000.0, 200.0), 1.0);
    s.frame();
    let w = widths(&s);
    assert!((w[0] - 200.0).abs() < 1.0 && (w[1] - 799.0).abs() < 1.0, "{w:?}");
    // Et quand elle rétrécit : le panneau sans limite rend la place, jusqu'à son minimum.
    s.resize(Size::new(250.0, 200.0), 1.0);
    s.frame();
    let w = widths(&s);
    assert!(
        (w[1] - 100.0).abs() < 1.0 && w[0] < 200.0 && w[0] >= 100.0 - 0.5,
        "{w:?}"
    );
}

#[test]
fn hsplit_retrouve_ses_tailles_apres_une_fenetre_trop_petite() {
    let mut s = surface(
        HSplitView![
            pane(Flex::new().min(140).ideal(300).max(360)),
            pane(Flex::new().min(200)),
            pane(Flex::new().min(140).ideal(160).max(300))
        ],
        980.0,
        200.0,
    );
    let avant = widths(&s);
    // Sous la somme des minimums, puis de nouveau grande : rien n'est resté écrasé.
    for w in [680.0, 380.0, 980.0] {
        s.resize(Size::new(w, 200.0), 1.0);
        s.frame();
    }
    let apres = widths(&s);
    for (a, b) in avant.iter().zip(&apres) {
        assert!((a - b).abs() < 1.0, "{avant:?} puis {apres:?}");
    }
}

#[test]
fn le_contenu_d_un_panneau_reste_cliquable() {
    let hits = Rc::new(Cell::new(0));
    let h = hits.clone();
    let mut s = surface(
        HSplitView![
            Button("A", move || h.set(h.get() + 1)).frame_flex(Flex::new(), Flex::new()),
            pane(Flex::new())
        ],
        400.0,
        100.0,
    );
    let p = s.rects_of("Button")[0].center();
    click(&mut s, p);
    assert_eq!(hits.get(), 1);
}

#[test]
fn vsplit_empile_et_se_glisse() {
    let mut s = surface(
        VSplitView![
            Rectangle().fill(Color::Blue).frame_flex(
                Flex::new().max(f32::INFINITY),
                Flex::new().min(40).ideal(100).max(300)
            ),
            Rectangle().fill(Color::Red).frame_flex(
                Flex::new().max(f32::INFINITY),
                Flex::new().min(40).max(f32::INFINITY)
            )
        ],
        300.0,
        400.0,
    );
    let h = heights(&s);
    assert!((h[0] - 100.0).abs() < 1.0, "{h:?}");
    drag(&mut s, Point::new(150.0, 100.5), Point::new(150.0, 180.5));
    let h = heights(&s);
    assert!((h[0] - 180.0).abs() < 1.0, "{h:?}");
}

#[test]
fn disclosure_group_replie_et_deplie() {
    let mut s = surface(
        VStack![DisclosureGroup("Fichiers", vec![Text("a.vk"), Text("b.vk")])].padding(10),
        300.0,
        300.0,
    );
    assert_eq!(s.texts(), vec!["›", "Fichiers"]);
    let header = s.rects_of("Text")[1].center();
    click(&mut s, header);
    assert_eq!(s.texts(), vec!["›", "Fichiers", "a.vk", "b.vk"]);
    // Le bloc est centré dans la fenêtre : l'en-tête a bougé.
    let header = s.rects_of("Text")[1].center();
    click(&mut s, header);
    assert_eq!(s.texts(), vec!["›", "Fichiers"]);
}

#[test]
fn disclosure_group_relie_a_un_etat() {
    let cell: Rc<Cell<Option<State<bool>>>> = Rc::new(Cell::new(None));
    let c = cell.clone();
    let v = component(move || {
        let open = State::new(true);
        c.set(Some(open));
        VStack![DisclosureGroup("Dossier", vec![Text("dedans")]).is_expanded(open)]
    });
    let mut s = surface(v, 300.0, 300.0);
    let open = cell.get().unwrap();
    assert_eq!(s.texts(), vec!["›", "Dossier", "dedans"]);
    let p = s.rects_of("Text")[1].center();
    click(&mut s, p);
    assert!(!open.get());
    assert_eq!(s.texts(), vec!["›", "Dossier"]);
    open.set(true);
    s.frame();
    assert_eq!(s.texts(), vec!["›", "Dossier", "dedans"]);
}

#[derive(Clone)]
struct Noeud {
    nom: &'static str,
    enfants: Vec<Noeud>,
}

fn arbre() -> Vec<Noeud> {
    let n = |nom, enfants| Noeud { nom, enfants };
    vec![
        n(
            "src",
            vec![n("main.vk", vec![]), n("util", vec![n("fs.vk", vec![])])],
        ),
        n("LISEZMOI", vec![]),
    ]
}

#[test]
fn outline_group_deplie_noeud_par_noeud() {
    let mut s = surface(
        OutlineGroup(arbre(), |n: &Noeud| n.enfants.clone(), |n: &Noeud| Text(n.nom)),
        300.0,
        300.0,
    );
    assert_eq!(s.texts(), vec!["›", "src", "LISEZMOI"]);
    // Le chevron de `src`.
    let chevron = s.rects_of("Text")[0].center();
    click(&mut s, chevron);
    assert_eq!(s.texts(), vec!["›", "src", "main.vk", "›", "util", "LISEZMOI"]);
    // `util` est le deuxième chevron visible (le premier est celui de `src`, tourné).
    let util = s.rects_of("Text")[3].center();
    click(&mut s, util);
    assert!(s.texts().contains(&"fs.vk".to_string()));
    // Replier `src` cache tout son contenu, y compris `fs.vk`.
    click(&mut s, chevron);
    assert_eq!(s.texts(), vec!["›", "src", "LISEZMOI"]);
}

#[test]
fn outline_group_retient_l_etat_par_identite() {
    // L'ordre des racines dépend d'un état : avec une identité par nom, « src » reste déplié
    // quand il change de place (avec la place pour identité, c'est l'autre racine qui s'ouvrirait).
    let flip: Rc<Cell<Option<State<bool>>>> = Rc::new(Cell::new(None));
    let f = flip.clone();
    let v = component(move || {
        let reversed = State::new(false);
        f.set(Some(reversed));
        let mut tree = arbre();
        tree.push(Noeud {
            nom: "docs",
            enfants: vec![Noeud {
                nom: "guide.md",
                enfants: vec![],
            }],
        });
        if reversed.get() {
            tree.reverse();
        }
        OutlineGroup(tree, |n: &Noeud| n.enfants.clone(), |n: &Noeud| Text(n.nom))
            .id(|n: &Noeud| Some(Key::from(n.nom)))
    });
    let mut s = surface(v, 300.0, 300.0);
    // Déplie « src » (la première racine).
    let p = s.rects_of("Text")[0].center();
    click(&mut s, p);
    assert!(s.texts().contains(&"main.vk".to_string()));
    assert!(!s.texts().contains(&"guide.md".to_string()));
    flip.get().unwrap().set(true);
    s.frame();
    let t = s.texts();
    assert!(t.contains(&"main.vk".to_string()), "{t:?}");
    assert!(!t.contains(&"guide.md".to_string()), "{t:?}");
}

#[test]
fn outline_group_expanded_deplie_tout_au_depart() {
    let s = surface(
        OutlineGroup(arbre(), |n: &Noeud| n.enfants.clone(), |n: &Noeud| Text(n.nom)).expanded(true),
        300.0,
        300.0,
    );
    let t = s.texts();
    assert!(
        t.contains(&"fs.vk".to_string()) && t.contains(&"main.vk".to_string()),
        "{t:?}"
    );
}

#[test]
fn a_panel_without_room_hides_with_its_handle_and_comes_back() {
    let shown = Rc::new(Cell::new(true));
    let open = shown.clone();
    let mut s = surface(
        component(move || {
            let most = if open.get() { f32::INFINITY } else { 0.0 };
            HSplitView![
                pane(Flex::new().min(100).max(f32::INFINITY)),
                pane(Flex::new().max(most)),
            ]
        }),
        401.0,
        100.0,
    );
    drag(&mut s, Point::new(250.5, 50.0), Point::new(300.5, 50.0));
    let before = widths(&s);
    assert!(before[0] > 290.0, "{before:?}");
    shown.set(false);
    s.refresh();
    s.frame();
    // All the room, handle included.
    assert_eq!(widths(&s), [401.0, 0.0]);
    shown.set(true);
    s.refresh();
    s.frame();
    let after = widths(&s);
    assert!((after[0] - before[0]).abs() < 1.0, "{before:?} {after:?}");
}

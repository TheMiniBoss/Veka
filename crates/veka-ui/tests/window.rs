//! Fenêtres dessinées par Veka : régions, actions, état de la fenêtre.

use std::cell::Cell;
use std::rc::Rc;

use veka_ui::prelude::*;
use veka_ui::window::TitleBarStyle;
use veka_ui::{InputEvent, PointerButton, RegionKind, WindowRegion};

fn clic(s: &mut Surface, p: Point) {
    s.handle(InputEvent::PointerDown {
        position: p,
        button: PointerButton::Primary,
    });
    s.handle(InputEvent::PointerUp {
        position: p,
        button: PointerButton::Primary,
    });
}

fn fenetre() -> impl View {
    VStack![spacing: 0;
        TitleBarWith("Veka", TitleBarStyle::Windows),
        Text("Contenu").padding(24),
        Spacer(),
    ]
}

fn surface(view: fn() -> Element) -> Surface {
    let mut s = Surface::new(component(view));
    s.resize(Size::new(480.0, 320.0), 1.0);
    s.frame();
    s
}

#[test]
fn barre_windows_regions() {
    let mut s = surface(|| fenetre().into_element());
    let regions = s.take_regions_if_changed().expect("premières régions");
    let kinds: Vec<RegionKind> = regions.iter().map(|r| r.kind).collect();
    assert_eq!(
        kinds,
        vec![
            RegionKind::Drag,
            RegionKind::Control(WindowControl::Minimize),
            RegionKind::Control(WindowControl::Maximize),
            RegionKind::Control(WindowControl::Close),
        ]
    );
    // La barre fait toute la largeur, 32 points de haut, en haut de la fenêtre.
    assert_eq!(regions[0].rect, Rect::new(0.0, 0.0, 480.0, 32.0));
    // Les trois boutons de 46 × 32 sont collés à droite.
    assert_eq!(regions[3].rect, Rect::new(480.0 - 46.0, 0.0, 46.0, 32.0));
    assert_eq!(regions[2].rect, Rect::new(480.0 - 92.0, 0.0, 46.0, 32.0));
    // Pas de changement : rien à renvoyer.
    s.frame();
    assert!(s.take_regions_if_changed().is_none());
    // Nouvelle taille : les régions suivent.
    s.resize(Size::new(600.0, 320.0), 1.0);
    s.frame();
    let regions = s.take_regions_if_changed().expect("nouvelles régions");
    assert_eq!(regions[3].rect.origin.x, 600.0 - 46.0);
}

#[test]
fn boutons_de_fenetre_et_actions() {
    let mut s = surface(|| fenetre().into_element());
    let regions: Vec<WindowRegion> = s.regions().to_vec();
    let centre = |c: WindowControl| {
        regions
            .iter()
            .find(|r| r.kind == RegionKind::Control(c))
            .unwrap()
            .rect
            .center()
    };
    clic(&mut s, centre(WindowControl::Maximize));
    clic(&mut s, centre(WindowControl::Close));
    assert_eq!(
        s.take_window_actions(),
        vec![WindowAction::ToggleMaximize, WindowAction::Close]
    );
    assert!(s.take_window_actions().is_empty());

    // Un clic sur la barre elle-même ne demande rien (c'est le système qui déplace la fenêtre).
    clic(&mut s, Point::new(100.0, 16.0));
    assert!(s.take_window_actions().is_empty());
}

#[test]
fn etat_de_la_fenetre() {
    let mut s = surface(|| fenetre().into_element());
    let normale = s.draw_list().to_string();
    s.set_window_info(WindowInfo {
        maximized: true,
        ..WindowInfo::default()
    });
    assert!(s.needs_frame());
    let agrandie = s.frame().to_string();
    assert_ne!(normale, agrandie, "l'icône agrandir devient « restaurer »");

    s.set_window_info(WindowInfo {
        maximized: true,
        active: false,
        fullscreen: false,
        resizable: true,
    });
    let inactive = s.frame().to_string();
    assert_ne!(agrandie, inactive, "le titre est atténué");

    // Même état : rien à refaire.
    s.set_window_info(WindowInfo {
        maximized: true,
        active: false,
        fullscreen: false,
        resizable: true,
    });
    assert!(!s.needs_frame());
}

#[test]
fn zone_de_deplacement_avec_bouton() {
    thread_local!(static CLICS: Rc<Cell<u32>> = Rc::new(Cell::new(0)));
    fn vue() -> Element {
        HStack![
            Text("Titre"),
            Spacer(),
            Button("Menu", || CLICS.with(|c| c.set(c.get() + 1))),
        ]
        .frame_height(40)
        .window_drag_area()
        .into_element()
    }
    let mut s = surface(vue);
    let kinds: Vec<RegionKind> = s.regions().iter().map(|r| r.kind).collect();
    assert_eq!(kinds, vec![RegionKind::Drag, RegionKind::Client]);
    let bouton = s.regions()[1].rect.center();
    clic(&mut s, bouton);
    assert_eq!(
        CLICS.with(|c| c.get()),
        1,
        "le bouton dans la barre reste cliquable"
    );
}

#[test]
fn window_control_sur_une_vue() {
    thread_local!(static CLICS: Rc<Cell<u32>> = Rc::new(Cell::new(0)));
    fn vue() -> Element {
        Button("Fermer", || CLICS.with(|c| c.set(c.get() + 1)))
            .window_control(WindowControl::Close)
            .into_element()
    }
    let mut s = surface(vue);
    assert_eq!(s.regions()[0].kind, RegionKind::Control(WindowControl::Close));
    let centre = s.regions()[0].rect.center();
    clic(&mut s, centre);
    assert_eq!(s.take_window_actions(), vec![WindowAction::Close]);
    assert_eq!(
        CLICS.with(|c| c.get()),
        0,
        "la vue entière est le bouton de fenêtre"
    );
}

#[test]
fn barre_mac() {
    fn vue() -> Element {
        TitleBarWith("Veka", TitleBarStyle::Mac).into_element()
    }
    let s = surface(vue);
    let kinds: Vec<RegionKind> = s.regions().iter().map(|r| r.kind).collect();
    assert_eq!(
        kinds,
        vec![
            RegionKind::Drag,
            RegionKind::Control(WindowControl::Close),
            RegionKind::Control(WindowControl::Minimize),
            RegionKind::Control(WindowControl::Fullscreen),
        ]
    );
    // Feux à gauche, 12 points.
    assert_eq!(s.regions()[1].rect.size, Size::new(12.0, 12.0));
    assert!(s.regions()[1].rect.origin.x < 20.0);
}

#[test]
fn schema_construit_la_barre() {
    use veka_ui::schema::{Params, Schema, Value};
    let schema = Schema::builtin();
    let p = Params::new()
        .with("title", Value::String("Veka".into()))
        .with("style", Value::Enum("windows".into()));
    let barre = schema.build("TitleBar", p, vec![]).unwrap();
    let mut s = Surface::new(barre);
    s.resize(Size::new(300.0, 100.0), 1.0);
    s.frame();
    assert_eq!(s.regions().len(), 4);

    let p = Params::new().with("control", Value::Enum("minimize".into()));
    let e = schema.build(
        "windowControl",
        p,
        vec![schema.build("Rectangle", Params::new(), vec![]).unwrap()],
    );
    assert!(e.is_ok());
}

#[test]
fn barre_maison_deplace_par_le_vide() {
    // Comme `fenetre_transparente` : l'espace libre entre le titre et ✕ déplace la fenêtre.
    fn vue() -> Element {
        VStack![spacing: 16;
            HStack![
                Text("Veka — fenêtre transparente").font(Font::Headline),
                Spacer(),
                WindowButtonWith(WindowControl::Close, TitleBarStyle::Windows),
            ]
            .window_drag_area(),
            Text("Tout autour, c'est le bureau."),
        ]
        .padding(24)
        .padding(16)
    }
    let mut s = Surface::new(component(vue));
    s.resize(Size::new(440.0, 240.0), 1.0);
    s.frame();
    let regions = s.take_regions_if_changed().expect("régions");
    let barre = regions
        .iter()
        .find(|r| r.kind == RegionKind::Drag)
        .expect("zone")
        .rect;
    // Entre le titre et le bouton, au milieu de la barre.
    let p = Point::new(300.0, barre.y() + barre.height() / 2.0);
    let kind = regions.iter().rev().find(|r| r.rect.contains(p)).map(|r| r.kind);
    assert_eq!(kind, Some(RegionKind::Drag));
}

fn feux() -> Element {
    VStack![spacing: 0;
        HStack![spacing: 0; WindowControlsWith(TitleBarStyle::Mac), Spacer()].padding(20),
        Spacer(),
    ]
    .window_drag_area()
}

thread_local! {
    static HEURE: Cell<f64> = const { Cell::new(1.0) };
}

/// Two seconds of frames: the animations of Abstract Waves end.
fn images(s: &mut Surface) -> String {
    for _ in 0..120 {
        let t = HEURE.with(|h| {
            h.set(h.get() + 1.0 / 60.0);
            h.get()
        });
        s.frame_at(veka_foundation::Instant::from_nanos((t * 1e9) as u64));
    }
    s.frame().to_string()
}

fn survol(s: &mut Surface, p: Point) {
    s.handle(InputEvent::PointerMoved { position: p });
}

#[test]
fn feux_regions_et_ordre() {
    let s = surface(feux);
    let kinds: Vec<RegionKind> = s.regions().iter().map(|r| r.kind).collect();
    assert_eq!(
        kinds,
        vec![
            RegionKind::Drag,
            RegionKind::Control(WindowControl::Close),
            RegionKind::Control(WindowControl::Minimize),
            RegionKind::Control(WindowControl::Fullscreen),
        ],
        "les écarts entre les feux déplacent la fenêtre"
    );
    let r = s.regions();
    assert_eq!(r[1].rect, Rect::new(20.0, 20.0, 12.0, 12.0));
    assert_eq!(r[2].rect.origin.x, 40.0);
    assert_eq!(r[3].rect.origin.x, 60.0);
}

#[test]
fn feux_survol_de_groupe() {
    let mut s = surface(feux);
    let repos = images(&mut s);
    // Sur le feu rouge : les symboles des trois feux apparaissent.
    survol(&mut s, Point::new(26.0, 26.0));
    let rouge = images(&mut s);
    assert_ne!(repos, rouge);
    // Sur le feu vert : même dessin, le groupe entier réagit.
    survol(&mut s, Point::new(66.0, 26.0));
    let vert = images(&mut s);
    assert_eq!(rouge, vert, "les trois symboles restent affichés");
}

#[test]
fn feu_vert_option_agrandit() {
    let mut s = surface(feux);
    let vert = Point::new(66.0, 26.0);
    survol(&mut s, vert);
    clic(&mut s, vert);
    assert_eq!(s.take_window_actions(), vec![WindowAction::ToggleFullscreen]);
    let plein = images(&mut s);
    s.handle(InputEvent::Modifiers(Modifiers::ALT));
    assert_ne!(plein, images(&mut s), "⌥ change le symbole du feu vert");
    clic(&mut s, vert);
    assert_eq!(s.take_window_actions(), vec![WindowAction::ToggleMaximize]);
}

#[test]
fn feu_vert_desactive_sans_redimension() {
    let mut s = surface(feux);
    s.set_window_info(WindowInfo {
        resizable: false,
        ..WindowInfo::default()
    });
    s.frame();
    clic(&mut s, Point::new(66.0, 26.0));
    assert!(s.take_window_actions().is_empty());
    clic(&mut s, Point::new(46.0, 26.0));
    assert_eq!(s.take_window_actions(), vec![WindowAction::Minimize]);
}

#[test]
fn groupe_windows_et_sous_ensemble() {
    fn vue() -> Element {
        VStack![spacing: 0;
            HStack![spacing: 0;
                Spacer(),
                WindowControlsOf(TitleBarStyle::Windows, [WindowControl::Close, WindowControl::Fullscreen]),
            ]
            .window_drag_area(),
            Spacer(),
        ]
    }
    let mut s = surface(vue);
    let kinds: Vec<RegionKind> = s.regions().iter().map(|r| r.kind).collect();
    assert_eq!(
        kinds,
        vec![
            RegionKind::Drag,
            RegionKind::Control(WindowControl::Maximize),
            RegionKind::Control(WindowControl::Close),
        ]
    );
    let fermer = s.regions()[2].rect;
    assert_eq!(fermer, Rect::new(480.0 - 46.0, 0.0, 46.0, 32.0));
    clic(&mut s, fermer.center());
    assert_eq!(s.take_window_actions(), vec![WindowAction::Close]);
}

#[test]
fn groupe_desactive() {
    fn vue() -> Element {
        feux().disabled(true)
    }
    let mut s = surface(vue);
    clic(&mut s, Point::new(26.0, 26.0));
    assert!(s.take_window_actions().is_empty());
}

#[test]
fn feux_classiques_et_abstract_waves() {
    fn classique() -> Element {
        feux().control_style(ControlStyle::Classic)
    }
    let mut a = surface(feux);
    let mut b = surface(classique);
    assert_ne!(a.frame().to_string(), b.frame().to_string());
}

#[test]
fn appui_qui_glisse_sur_un_autre_bouton() {
    fn vue() -> Element {
        VStack![spacing: 0;
            HStack![spacing: 0; Spacer(), WindowControlsWith(TitleBarStyle::Windows)].window_drag_area(),
            Spacer(),
        ]
    }
    let mut s = surface(vue);
    let repos = images(&mut s);
    let r: Vec<Rect> = s.regions()[1..].iter().map(|r| r.rect).collect();
    survol(&mut s, r[0].center());
    s.handle(InputEvent::PointerDown {
        position: r[0].center(),
        button: PointerButton::Primary,
    });
    images(&mut s);
    // Held, the pointer slides to « maximize », then out of the buttons, and is released there.
    survol(&mut s, r[1].center());
    let sur_agrandir = images(&mut s);
    assert_eq!(
        sur_agrandir.matches("Capsule").count(),
        0,
        "no capsule while the press belongs to another button:\n{sur_agrandir}"
    );
    survol(&mut s, Point::new(10.0, 200.0));
    s.handle(InputEvent::PointerUp {
        position: Point::new(10.0, 200.0),
        button: PointerButton::Primary,
    });
    assert_eq!(images(&mut s), repos, "everything back at rest");
    assert!(s.take_window_actions().is_empty());
}

/// Seen on a real Mac: a root view smaller than its window left bare bands above and below it.
#[test]
fn the_ambient_background_of_a_window_reaches_its_edges() {
    let mut s = Surface::new(Text("Short").window_ambient_background());
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    let whole = s.rects_of("ambientBackground")[0];
    assert_eq!(whole.size, Size::new(400.0, 300.0), "{whole:?}");
    let text = s.rects_of("Text")[0];
    assert!(
        (text.center().y - 150.0).abs() < 1.0,
        "still in the middle: {text:?}"
    );
}

#[test]
fn what_is_behind_the_window_stays_in_place() {
    let image = ImageData::from_rgba(1, 1, vec![255; 4]).unwrap();
    let screen = Rect::new(0.0, 0.0, 1000.0, 800.0);
    let behind = |s: &mut Surface| s.frame().behind.as_ref().map(|b| b.rect);
    let mut s = Surface::new(Text("Dock").padding(8.0).behind_window(&image, screen));
    s.resize(Size::new(200.0, 100.0), 1.0);
    assert!(!s.set_window_origin(Point::new(100.0, 50.0)));
    assert_eq!(behind(&mut s), Some(Rect::new(-100.0, -50.0, 1000.0, 800.0)));
    // The window moves: drawn again, and the picture does not follow it.
    assert!(!s.set_window_origin(Point::new(100.0, 50.0)));
    assert!(s.set_window_origin(Point::new(300.0, 50.0)));
    assert!(s.needs_frame());
    assert_eq!(behind(&mut s), Some(Rect::new(-300.0, -50.0, 1000.0, 800.0)));
    // A window without such a picture is not drawn again for a move.
    let mut s = Surface::new(Text("Window"));
    s.resize(Size::new(200.0, 100.0), 1.0);
    assert_eq!(behind(&mut s), None);
    assert!(!s.set_window_origin(Point::new(10.0, 10.0)));
}

#[test]
fn a_capture_is_behind_the_window_unless_a_view_gives_a_picture() {
    let image = || ImageData::from_rgba(1, 1, vec![255; 4]).unwrap();
    let (captured, given) = (image(), image());
    let screen = Rect::new(0.0, 0.0, 1000.0, 800.0);
    let mut s = Surface::new(Text("Dock"));
    s.resize(Size::new(200.0, 100.0), 1.0);
    s.set_window_origin(Point::new(100.0, 50.0));
    s.frame();
    assert!(s.set_behind_window(Some((captured.clone(), screen))));
    assert!(!s.set_behind_window(Some((captured.clone(), screen))));
    let behind = s.frame().behind.clone().unwrap();
    assert_eq!(behind.image, captured);
    assert_eq!(behind.rect, Rect::new(-100.0, -50.0, 1000.0, 800.0));
    assert!(s.set_window_origin(Point::new(0.0, 50.0)));
    assert!(s.set_behind_window(None));
    assert_eq!(s.frame().behind, None);

    let mut s = Surface::new(Text("Dock").behind_window(&given, screen));
    s.resize(Size::new(200.0, 100.0), 1.0);
    s.set_behind_window(Some((captured, screen)));
    assert_eq!(s.frame().behind.as_ref().unwrap().image, given);
}

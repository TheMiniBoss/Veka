//! Le langage `.vk` : un fichier donne le même dessin que la même vue écrite en Rust.

use veka::lang::{Program, parse, print};
use veka::prelude::*;
use veka::ui::{InputEvent, PointerButton};

const COMPTEUR: &str = include_str!("../examples/vk/compteur.vk");

fn surface(view: Element) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(480.0, 320.0), 2.0);
    s.frame();
    s
}

fn click(s: &mut Surface, p: Point) {
    s.handle(InputEvent::PointerMoved { position: p });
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

fn compteur_rust() -> impl View {
    let mut clics = State::new(0);
    VStack![spacing: 16;
        Text("Bonjour Veka").font(Font::Title),
        HStack![spacing: 12;
            RoundedRectangle(12).fill(Color::Blue).frame(80, 48),
            Capsule().fill(Color::Orange).frame(96, 48),
            Circle().fill(Color::Green).frame(48, 48),
        ],
        Button(format!("Clics : {clics}"), move || clics += 1),
    ]
    .padding(24)
}

fn program(source: &str) -> Program {
    let p = Program::new(source);
    let errors = p.errors();
    assert!(
        errors.is_empty(),
        "{}",
        errors
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n")
    );
    p
}

#[test]
fn aller_retour_texte() {
    let (m, errors) = parse(COMPTEUR);
    assert!(errors.is_empty(), "{errors:?}");
    let text = print(&m);
    let (m2, errors) = parse(&text);
    assert!(errors.is_empty(), "{errors:?}\n{text}");
    assert_eq!(m, m2);
    assert_eq!(print(&m2), text, "l'impression est stable");
}

#[test]
fn compteur_meme_dessin_que_rust() {
    let p = program(COMPTEUR);
    let mut vk = surface(p.view("Compteur"));
    let mut rs = surface(component(compteur_rust));
    assert_eq!(vk.draw_list().to_string(), rs.draw_list().to_string());
    let bouton = rs.rects_of("Button")[0].center();
    assert_eq!(vk.rects_of("Button")[0].center(), bouton);
    click(&mut vk, bouton);
    click(&mut rs, bouton);
    assert!(vk.texts().contains(&"Clics : 1".to_string()), "{:?}", vk.texts());
    assert_eq!(vk.draw_list().to_string(), rs.draw_list().to_string());
}

const COLORA: &str = include_str!("../examples/vk/colora.vk");

#[path = "../examples/colora.rs"]
#[allow(dead_code)]
mod colora_rs;

fn same(vk: &Surface, rs: &Surface) {
    let (a, b) = (vk.draw_list().to_string(), rs.draw_list().to_string());
    if a != b {
        let line = a.lines().zip(b.lines()).position(|(x, y)| x != y);
        panic!("dessins différents (ligne {line:?})\n.vk :\n{a}\nRust :\n{b}");
    }
}

#[test]
fn colora_meme_dessin_que_rust() {
    let p = program(COLORA);
    let mut vk = surface(p.view("Colora"));
    let mut rs = surface(component(colora_rs::vue));
    same(&vk, &rs);
    let mut t = 0.0;
    // Les deux boutons du bas : mode, puis gris.
    for i in [1, 1, 2, 2, 1] {
        let b = rs.rects_of("Button")[i].center();
        // Rust recrée le contenu quand `grayscale` apparaît (le survol est perdu) ; le .vk garde
        // le même arbre : on compare pointeur sorti.
        for s in [&mut vk, &mut rs] {
            click(s, b);
            s.handle(InputEvent::PointerMoved {
                position: Point::new(1.0, 1.0),
            });
            // Once the highlight of the button has faded out.
            for _ in 0..60 {
                t += 1.0 / 60.0;
                at(s, t);
            }
        }
        same(&vk, &rs);
    }
}

const ANIMA: &str = include_str!("../examples/vk/anima.vk");

#[path = "../examples/anima.rs"]
#[allow(dead_code)]
mod anima_rs;

fn at(s: &mut Surface, t: f64) {
    s.frame_at(veka::foundation::Instant::from_nanos((t * 1e9) as u64));
}

#[test]
fn anima_meme_dessin_que_rust() {
    let p = program(ANIMA);
    let mut vk = Surface::new(p.view("Anima"));
    let mut rs = Surface::new(component(anima_rs::vue));
    for s in [&mut vk, &mut rs] {
        s.resize(Size::new(860.0, 720.0), 1.0);
        at(s, 0.0);
    }
    same(&vk, &rs);
    // Chaque bouton, puis la carte ; on compare pendant et après l'animation.
    let mut t = 0.0;
    let boutons = rs.rects_of("Button").len();
    let mut cibles: Vec<Point> = (0..boutons).map(|i| rs.rects_of("Button")[i].center()).collect();
    cibles.push(rs.rects_of("RoundedRectangle")[0].center());
    cibles.push(cibles[cibles.len() - 1]);
    for c in cibles {
        for s in [&mut vk, &mut rs] {
            s.handle(InputEvent::PointerMoved { position: c });
            s.handle(InputEvent::PointerDown {
                position: c,
                button: PointerButton::Primary,
            });
            s.handle(InputEvent::PointerUp {
                position: c,
                button: PointerButton::Primary,
            });
            s.handle(InputEvent::PointerMoved {
                position: Point::new(1.0, 1.0),
            });
        }
        for dt in [0.0, 0.1, 0.3, 2.0] {
            for s in [&mut vk, &mut rs] {
                at(s, t + dt);
            }
            same(&vk, &rs);
        }
        t += 2.0;
    }
    let textes = vk.texts();
    for attendu in ["Froid", "Élément 4", "Lecture"] {
        assert!(textes.iter().any(|x| x == attendu), "{textes:?}");
    }
    let battements = textes
        .iter()
        .find(|x| x.starts_with("Battements"))
        .expect("le cœur");
    assert_ne!(battements, "Battements : 0");
}

#[test]
fn feux_d_artifice() {
    let source = include_str!("../examples/vk/feux.vk");
    let images = |instants: &[f64]| {
        let p = program(source);
        let mut s = Surface::new(p.view("Feux"));
        s.resize(Size::new(640.0, 200.0), 1.0);
        let mut listes = Vec::new();
        for &t in instants {
            at(&mut s, t);
            at(&mut s, t);
            listes.push((
                s.draw_list().to_string(),
                s.rects_of("Circle").len(),
                s.rects_of("Capsule").len(),
            ));
        }
        assert!(s.needs_frame(), "l'horloge avance à chaque image");
        listes
    };
    let a = images(&[0.0, 0.5, 2.0, 2.9]);
    // Au début, des fusées (traînées) ; ensuite, des gerbes de 180 étincelles.
    assert!(a.iter().any(|(_, _, fusees)| *fusees > 0));
    assert!(
        a.iter().any(|(_, cercles, _)| *cercles >= 180),
        "{:?}",
        a.iter().map(|x| x.1).collect::<Vec<_>>()
    );
    // Déterministe : mêmes instants, même dessin.
    assert_eq!(a, images(&[0.0, 0.5, 2.0, 2.9]));
    // Une image ne prend pas trop de temps (évaluation de ~1000 étincelles).
    let p = program(source);
    let mut s = Surface::new(p.view("Feux"));
    s.resize(Size::new(640.0, 200.0), 1.0);
    at(&mut s, 0.0);
    let debut = std::time::Instant::now();
    for i in 1..=10 {
        at(&mut s, 1.0 + i as f64 * 0.016);
    }
    eprintln!("feux : {:.1} ms par image", debut.elapsed().as_secs_f64() * 100.0);
}

#[test]
fn boutique_c_se_charge() {
    let p = program(include_str!("../../../examples/c/boutique.vk"));
    p.set_model(veka::lang::Val::record([(
        "articles",
        veka::lang::Val::from(vec![veka::lang::Val::record([
            ("nom", veka::lang::Val::from("Épée")),
            ("prix", veka::lang::Val::from(12)),
            ("nouveau", veka::lang::Val::from(true)),
        ])]),
    )]));
    let s = surface(p.view("Boutique"));
    assert_eq!(
        s.texts(),
        [
            "Boutique",
            "Épée",
            "NOUVEAU",
            "Acheter 12 or",
            "Dernier achat : rien, 0 or dépensés"
        ]
    );
}

#[test]
fn flou_d_arriere_plan_en_vk() {
    let p = program(
        r#"
view Verre {
    VStack(spacing: 12) {
        Text("Dépoli")
            .padding(20)
            .frostedGlass()
        Text("Barre")
            .padding(12)
            .backdropBlur(radius: 16, shape: .capsule, tint: .Blue, tintAmount: 0.3)
        Text("Coins")
            .backdropBlur(8, cornerRadius: 10)
    }
}
"#,
    );
    let vk = surface(p.view("Verre"));
    let rs = surface(VStack![spacing: 12;
        Text("Dépoli").padding(20).frosted_glass(),
        Text("Barre").padding(12).backdrop(
            BackdropBlur::default()
                .radius(16.0)
                .shape(Shape::Capsule)
                .tint(Token::Blue, 0.3)
        ),
        Text("Coins").backdrop(
            BackdropBlur::default()
                .radius(8.0)
                .shape(Shape::RoundedRectangle(CornerRadii::all(10.0)))
        ),
    ]);
    same(&vk, &rs);
    assert_eq!(rs.draw_list().to_string().matches("backdrop").count(), 3);
}

const VERRE: &str = include_str!("../examples/vk/verre.vk");

#[path = "../examples/verre.rs"]
#[allow(dead_code)]
mod verre_rs;

#[test]
fn verre_meme_dessin_que_rust() {
    let p = program(VERRE);
    let mut vk = Surface::new(p.view("Verre"));
    let mut rs = Surface::new(component(verre_rs::vue));
    for s in [&mut vk, &mut rs] {
        s.resize(Size::new(900.0, 560.0), 2.0);
        at(s, 0.0);
        at(s, 1.5);
    }
    same(&vk, &rs);
    let d = rs.draw_list().to_string();
    assert_eq!(d.matches("Glass(").count(), 3, "{d}");
    assert!(!d.contains("GlassMember"), "{d}");
}

#[test]
fn les_caches_suivent_model_et_le_rechargement() {
    // `double` est pure (mémorisée) ; `prix` lit `model` : elle ne l'est pas.
    let source = r#"
func double(x: Int) -> Int {
    x * 2
}

func prix(i: Int) -> Int {
    model.base + i
}

view Caches {
    @State var n = 1

    VStack {
        Text("\(double(n)) \(prix(1)) \(2 * 3)")
        Button("Plus") {
            n += 1
        }
    }
}
"#;
    let p = program(source);
    p.set_model(veka::lang::Val::record([("base", veka::lang::Val::from(10))]));
    let mut s = surface(p.view("Caches"));
    assert_eq!(s.texts()[0], "2 11 6");
    p.set_model(veka::lang::Val::record([("base", veka::lang::Val::from(20))]));
    s.frame();
    assert_eq!(
        s.texts()[0],
        "2 21 6",
        "une fonction qui lit model n'est pas mémorisée"
    );
    let bouton = s.rects_of("Button")[0].center();
    click(&mut s, bouton);
    assert_eq!(s.texts()[0], "4 21 6");
    // Rechargé : nouvel arbre, caches vides (la constante change).
    p.reload(&source.replace("2 * 3", "2 * 4")).expect("rechargement");
    s.frame();
    assert_eq!(s.texts()[0], "4 21 8");
}

const FUSION: &str = include_str!("../examples/vk/fusion.vk");

#[path = "../examples/fusion.rs"]
#[allow(dead_code)]
mod fusion_rs;

#[test]
fn fusion_meme_dessin_que_rust() {
    let p = program(FUSION);
    let mut vk = Surface::new(p.view("Fusion"));
    let mut rs = Surface::new(component(fusion_rs::vue));
    for s in [&mut vk, &mut rs] {
        s.resize(Size::new(980.0, 600.0), 2.0);
        at(s, 0.0);
    }
    same(&vk, &rs);
    let d = rs.draw_list().to_string();
    // 21 cases : un groupe pour la case, et son mode sur chacun des deux cercles (`normal` : un seul
    // groupe), et un groupe pour l'opacité. Every blend stays in the group of its cell: the content needs no
    // layer over the background of the window.
    assert_eq!(d.matches("group ").count(), 21 + 20 * 2 + 1 + 1, "{d}");
    assert!(d.contains("group multiply"), "{d}");
    assert!(d.contains("group plusLighter"), "{d}");
}

const CLAVIER: &str = include_str!("../examples/vk/clavier.vk");

#[path = "../examples/clavier.rs"]
#[allow(dead_code)]
mod clavier_rs;

fn touche(s: &mut Surface, key: KeyEquivalent, modifiers: Modifiers) {
    s.handle(InputEvent::Key {
        key,
        modifiers,
        pressed: true,
        repeat: false,
    });
    s.frame();
}

/// L'exemple `clavier` : le `.vk` dessine comme le Rust, au départ et après les mêmes touches (Tab,
/// Entrée sur la case, ⌘R / Ctrl+R, Échap), et `$focus` suit le focus.
#[test]
fn clavier_meme_dessin_que_rust() {
    let p = program(CLAVIER);
    let mut vk = Surface::new(p.view("Clavier"));
    let mut rs = Surface::new(component(clavier_rs::vue));
    for s in [&mut vk, &mut rs] {
        s.resize(Size::new(560.0, 360.0), 2.0);
        s.frame();
    }
    same(&vk, &rs);
    for s in [&mut vk, &mut rs] {
        touche(s, KeyEquivalent::Tab, Modifiers::NONE);
        touche(s, KeyEquivalent::Tab, Modifiers::NONE);
        touche(s, KeyEquivalent::Enter, Modifiers::NONE);
        touche(s, KeyEquivalent::Character('r'), Modifiers::COMMAND);
    }
    same(&vk, &rs);
    for s in [&vk, &rs] {
        let t = s.texts();
        assert!(t.contains(&"Focus : Vert".to_string()), "{t:?}");
        assert!(t.contains(&"Compteur : 11".to_string()), "{t:?}");
    }
    for s in [&mut vk, &mut rs] {
        touche(s, KeyEquivalent::Escape, Modifiers::NONE);
    }
    same(&vk, &rs);
    assert!(vk.texts().contains(&"Compteur : 0".to_string()));
}

const FORMULAIRE: &str = include_str!("../examples/vk/formulaire.vk");

#[path = "../examples/formulaire.rs"]
#[allow(dead_code)]
mod formulaire_rs;

fn taper(s: &mut Surface, texte: &str) {
    for ch in texte.chars() {
        s.handle(InputEvent::Char(ch));
    }
    s.frame();
}

/// L'exemple `formulaire` : le `.vk` dessine comme le Rust, au départ, après la frappe dans les champs (Tab
/// pour passer de l'un à l'autre), à la validation par Entrée et après Échap.
#[test]
fn formulaire_meme_dessin_que_rust() {
    let p = program(FORMULAIRE);
    let mut vk = Surface::new(p.view("Formulaire"));
    let mut rs = Surface::new(component(formulaire_rs::vue));
    for s in [&mut vk, &mut rs] {
        s.resize(Size::new(420.0, 520.0), 2.0);
        s.frame();
    }
    same(&vk, &rs);
    for s in [&mut vk, &mut rs] {
        touche(s, KeyEquivalent::Enter, Modifiers::NONE);
    }
    same(&vk, &rs);
    for s in [&mut vk, &mut rs] {
        touche(s, KeyEquivalent::Tab, Modifiers::NONE);
        taper(s, "Ana");
        touche(s, KeyEquivalent::Tab, Modifiers::NONE);
        taper(s, "ana@exemple.fr");
        touche(s, KeyEquivalent::Tab, Modifiers::NONE);
        taper(s, "secret");
    }
    same(&vk, &rs);
    for s in [&mut vk, &mut rs] {
        touche(s, KeyEquivalent::Enter, Modifiers::NONE);
    }
    same(&vk, &rs);
    for s in [&vk, &rs] {
        let t = s.texts();
        assert!(
            t.contains(&"Bienvenue, Ana (ana@exemple.fr) !".to_string()),
            "{t:?}"
        );
        assert!(!t.iter().any(|x| x.contains("secret")), "{t:?}");
    }
    for s in [&mut vk, &mut rs] {
        touche(s, KeyEquivalent::Escape, Modifiers::NONE);
    }
    same(&vk, &rs);
    assert!(vk.texts().contains(&"Formulaire effacé.".to_string()));
    assert!(!vk.texts().iter().any(|x| x.contains("Ana")), "{:?}", vk.texts());
}

const LISTE: &str = include_str!("../examples/vk/liste.vk");

#[path = "../examples/liste.rs"]
#[allow(dead_code)]
mod liste_rs;

/// L'exemple `liste` : le `.vk` dessine comme le Rust, au départ, après la molette, et après les boutons
/// qui vont à une ligne (`proxy.scrollTo`).
#[test]
fn liste_meme_dessin_que_rust() {
    use veka_foundation::Instant;
    let p = program(LISTE);
    let mut vk = Surface::new(p.view("Liste"));
    let mut rs = Surface::new(component(liste_rs::vue));
    let mut t = 1.0f64;
    let at = |t: f64| Instant::from_nanos((t * 1e9) as u64);
    for s in [&mut vk, &mut rs] {
        s.resize(Size::new(520.0, 640.0), 2.0);
        s.frame_at(at(t));
    }
    same(&vk, &rs);
    let haut = vk.rects_of("Circle")[0].y();
    let centre = |s: &Surface| s.rects_of("ScrollView")[0].center();
    for _ in 0..3 {
        t += 0.02;
        for s in [&mut vk, &mut rs] {
            s.set_now(at(t));
            let c = centre(s);
            s.handle(InputEvent::Scroll {
                position: Point::new(c.x, c.y + 100.0),
                delta: Vector::new(0.0, 60.0),
                phase: ScrollPhase::Wheel,
            });
            s.frame_at(at(t));
        }
    }
    for _ in 0..40 {
        t += 1.0 / 60.0;
        for s in [&mut vk, &mut rs] {
            s.frame_at(at(t));
        }
    }
    same(&vk, &rs);
    let apres = vk.rects_of("Circle")[0].y();
    assert!(
        (haut - apres - 180.0).abs() < 1.0,
        "trois crans de 60 : {haut} → {apres}"
    );
    // « Ligne 50 » : sans animation, la ligne 50 au milieu tout de suite.
    for s in [&mut vk, &mut rs] {
        let b = s.rects_of("Button")[1].center();
        click(s, b);
        s.frame_at(at(t));
    }
    same(&vk, &rs);
    let sv = vk.rects_of("ScrollView")[0];
    let c50 = vk.rects_of("Circle")[50].center();
    assert!((c50.y - sv.center().y).abs() < 2.0, "{c50:?} {sv:?}");
    // Les notes : plusieurs lignes dans le `TextEditor`.
    for s in [&mut vk, &mut rs] {
        let e = s.rects_of("TextEditorFrame")[0].center();
        click(s, e);
        for c in "Bonjour".chars() {
            s.handle(InputEvent::Char(c));
        }
        s.handle(InputEvent::Key {
            key: veka_foundation::Key::Enter,
            modifiers: veka_foundation::Modifiers::NONE,
            pressed: true,
            repeat: false,
        });
        for c in "monde".chars() {
            s.handle(InputEvent::Char(c));
        }
        s.frame_at(at(t));
    }
    same(&vk, &rs);
    let e = vk.rects_of("TextEditor")[0];
    assert!(e.height() >= 40.0, "deux lignes : {e:?}");
}

/// `LazyVStack` en `.vk` : le `ForEach` n'est pas déroulé, seules les lignes visibles sont évaluées.
#[test]
fn lazy_vstack_en_vk() {
    let p = program(
        r#"
view Longue {
    ScrollView {
        LazyVStack(spacing: 0) {
            Text("En-tête")
                .frame(280, 40)
            ForEach(0..<100000) { i in
                Text("Ligne \(i)")
                    .frame(280, 40)
            }
        }
    }
}
"#,
    );
    let mut vk = Surface::new(p.view("Longue"));
    let mut rs = Surface::new(component(|| {
        ScrollView![LazyVStack![spacing: 0;
            Text("En-tête").frame(280, 40),
            ForEach(0..100_000, |&i| Text(format!("Ligne {i}")).frame(280, 40)),
        ]]
    }));
    for s in [&mut vk, &mut rs] {
        s.resize(Size::new(300.0, 200.0), 1.0);
        s.frame();
    }
    same(&vk, &rs);
    assert!(vk.nodes_created() < 300, "{} nœuds", vk.nodes_created());
    for s in [&mut vk, &mut rs] {
        s.handle(InputEvent::Key {
            key: veka_foundation::Key::End,
            modifiers: veka_foundation::Modifiers::NONE,
            pressed: true,
            repeat: false,
        });
        let mut t = 1.0;
        for _ in 0..90 {
            t += 1.0 / 60.0;
            s.frame_at(veka_foundation::Instant::from_nanos((t * 1e9) as u64));
        }
    }
    same(&vk, &rs);
    assert!(vk.texts().contains(&"Ligne 99999".to_string()));
}

const MILLIERS: &str = include_str!("../examples/vk/milliers.vk");

#[path = "../examples/milliers.rs"]
#[allow(dead_code)]
mod milliers_rs;

/// L'exemple `milliers` : le `.vk` dessine comme le Rust, au départ et après « Ligne 50 000 ».
#[test]
fn milliers_meme_dessin_que_rust() {
    let p = program(MILLIERS);
    let mut vk = Surface::new(p.view("Milliers"));
    let mut rs = Surface::new(component(milliers_rs::vue));
    for s in [&mut vk, &mut rs] {
        s.resize(Size::new(480.0, 640.0), 2.0);
        s.frame();
    }
    same(&vk, &rs);
    assert!(vk.nodes_created() < 1000, "{} nœuds", vk.nodes_created());
    for s in [&mut vk, &mut rs] {
        let b = s.rects_of("Button")[1].center();
        click(s, b);
        s.frame();
        s.frame();
    }
    same(&vk, &rs);
    assert!(
        vk.texts().contains(&"Ligne 50000".to_string()),
        "{:?}",
        vk.texts()
    );
}

#[test]
fn list_en_vk() {
    let p = program(
        r#"
view Fruits {
    @State var fruits = [{ id: "pomme", nom: "Pomme" }, { id: "poire", nom: "Poire" }, { id: "kiwi", nom: "Kiwi" }]
    @State var choix = []
    VStack(spacing: 0) {
        Text("\(choix.count) choisis")
        List(selection: $choix) {
            Section("Fruits", footer: "\(fruits.count) fruits") {
                ForEach(fruits) { f in
                    Text(f.nom)
                }
            }
        }
        .listStyle(.inset)
        .onDelete { ids in
            fruits.remove(ids: ids)
        }
    }
}
"#,
    );
    let mut vk = Surface::new(p.view("Fruits"));
    let mut rs = Surface::new(component(|| {
        let fruits = ["Pomme", "Poire", "Kiwi"];
        VStack![spacing: 0;
            Text("0 choisis"),
            List![Section!["Fruits"; ForEach(fruits, |&f| Text(f).id(f.to_lowercase()))].footer("3 fruits")]
                .list_style(ListStyle::Inset),
        ]
    }));
    for s in [&mut vk, &mut rs] {
        s.resize(Size::new(300.0, 300.0), 1.0);
        s.frame();
    }
    same(&vk, &rs);
    // Clic sur Poire, puis Maj + clic sur Kiwi : deux choisis.
    let rows = vk.rects_of("ListRow");
    click(&mut vk, rows[1].center());
    vk.handle(InputEvent::Key {
        key: veka_foundation::Key::Character('x'),
        modifiers: veka_foundation::Modifiers::SHIFT,
        pressed: false,
        repeat: false,
    });
    click(&mut vk, rows[2].center());
    assert!(vk.texts().contains(&"2 choisis".to_string()), "{:?}", vk.texts());
    // Suppr les efface.
    vk.handle(InputEvent::Key {
        key: veka_foundation::Key::Delete,
        modifiers: veka_foundation::Modifiers::NONE,
        pressed: true,
        repeat: false,
    });
    vk.frame();
    let t = vk.texts();
    assert!(
        t.contains(&"Pomme".to_string()) && !t.contains(&"Kiwi".to_string()),
        "{t:?}"
    );
    assert!(
        t.contains(&"1 fruits".to_string()) && t.contains(&"0 choisis".to_string()),
        "{t:?}"
    );
}

const CONTACTS: &str = include_str!("../examples/vk/contacts.vk");

#[path = "../examples/contacts.rs"]
#[allow(dead_code)]
mod contacts_rs;

/// L'exemple `contacts` : le `.vk` dessine comme le Rust, au départ, après une sélection, Suppr et une
/// recherche.
#[test]
fn contacts_meme_dessin_que_rust() {
    let p = program(CONTACTS);
    let mut vk = Surface::new(p.view("Contacts"));
    let mut rs = Surface::new(component(contacts_rs::vue));
    for s in [&mut vk, &mut rs] {
        s.resize(Size::new(420.0, 640.0), 2.0);
        s.frame();
    }
    same(&vk, &rs);
    assert!(
        vk.texts().contains(&"100000 contacts, 0 choisis".to_string()),
        "{:?}",
        vk.texts()
    );
    assert!(vk.nodes_created() < 1500, "{} nœuds", vk.nodes_created());
    let t0 = std::time::Instant::now();
    for s in [&mut vk, &mut rs] {
        let rows = s.rects_of("ListRow");
        click(s, rows[1].center());
        s.handle(InputEvent::Key {
            key: veka_foundation::Key::Character('x'),
            modifiers: veka_foundation::Modifiers::SHIFT,
            pressed: false,
            repeat: false,
        });
        click(s, rows[3].center());
        s.handle(InputEvent::Key {
            key: veka_foundation::Key::Character('x'),
            modifiers: veka_foundation::Modifiers::NONE,
            pressed: false,
            repeat: false,
        });
    }
    same(&vk, &rs);
    assert!(
        vk.texts().contains(&"100000 contacts, 3 choisis".to_string()),
        "{:?}",
        vk.texts()
    );
    for s in [&mut vk, &mut rs] {
        s.handle(InputEvent::Key {
            key: veka_foundation::Key::Delete,
            modifiers: veka_foundation::Modifiers::NONE,
            pressed: true,
            repeat: false,
        });
        s.frame();
    }
    same(&vk, &rs);
    assert!(
        vk.texts().contains(&"99997 contacts, 0 choisis".to_string()),
        "{:?}",
        vk.texts()
    );
    for s in [&mut vk, &mut rs] {
        let champ = s.rects_of("TextField")[0].center();
        click(s, champ);
        for c in "mar".chars() {
            s.handle(InputEvent::Char(c));
        }
        s.frame();
    }
    same(&vk, &rs);
    let t = vk.texts();
    // Marchand, Martin (et rien d'autre) : 2 000 contacts.
    assert!(t.contains(&"2000 contacts, 0 choisis".to_string()), "{t:?}");
    assert!(
        t.contains(&"M".to_string()) && !t.contains(&"A".to_string()),
        "{t:?}"
    );
    // Une recherche sans résultat : plus aucune section, sans planter.
    for s in [&mut vk, &mut rs] {
        for c in "zz".chars() {
            s.handle(InputEvent::Char(c));
        }
        s.frame();
    }
    same(&vk, &rs);
    assert!(
        vk.texts().contains(&"0 contacts, 0 choisis".to_string()),
        "{:?}",
        vk.texts()
    );
    eprintln!("contacts : {:?} pour les deux", t0.elapsed());
}

const CONTROLES: &str = include_str!("../examples/vk/controles.vk");

#[path = "../examples/controles.rs"]
#[allow(dead_code)]
mod controles_rs;

/// L'exemple `controles` : le `.vk` dessine comme le Rust, au départ et après avoir touché chaque contrôle.
#[test]
fn controles_meme_dessin_que_rust() {
    let p = program(CONTROLES);
    let mut vk = Surface::new(p.view("Controles"));
    let mut rs = Surface::new(component(controles_rs::vue));
    for s in [&mut vk, &mut rs] {
        s.resize(Size::new(520.0, 520.0), 2.0);
        s.frame();
    }
    same(&vk, &rs);
    for s in [&mut vk, &mut rs] {
        // Stepper + (4 formes), segment « Capsule », menu « Vert », glissière au bout, interrupteur.
        let st = s.rects_of("Stepper")[0];
        click(s, Point::new(st.max_x() - 14.0, st.center().y));
        let pk = s.rects_of("Picker")[0];
        click(s, Point::new(pk.max_x() - 10.0, pk.center().y));
        let menu = s.rects_of("Picker")[1];
        click(s, Point::new(menu.max_x() - 10.0, menu.center().y));
        let item = s.rects_of("MenuItem")[1];
        click(s, item.center());
        let sl = s.rects_of("Slider")[0];
        click(s, Point::new(sl.max_x() - 2.0, sl.center().y));
        s.frame();
    }
    same(&vk, &rs);
    let t = vk.texts();
    assert!(
        t.contains(&"Nombre : 4".to_string()) && t.contains(&"Vert".to_string()),
        "{t:?}"
    );
    assert_eq!(vk.rects_of("Capsule").len(), 4);
    for s in [&mut vk, &mut rs] {
        let tg = s.rects_of("Toggle")[0];
        click(s, tg.center());
        s.frame();
    }
    same(&vk, &rs);
    assert_eq!(vk.rects_of("Capsule").len(), 0);
    // Au plus grand (4 capsules au bout de la glissière, « + » ne va pas plus loin) : la rangée tient
    // dans la fenêtre, et les contrôles ne bougent pas.
    let avant = vk.rects_of("Toggle")[0];
    for s in [&mut vk, &mut rs] {
        let tg = s.rects_of("Toggle")[0];
        click(s, tg.center());
        let st = s.rects_of("Stepper")[0];
        click(s, Point::new(st.max_x() - 14.0, st.center().y));
        s.frame();
    }
    same(&vk, &rs);
    assert_eq!(vk.rects_of("Capsule").len(), 4);
    assert_eq!(vk.rects_of("Toggle")[0], avant);
    for s in [&vk, &rs] {
        for c in s.rects_of("Capsule") {
            assert!(c.x() >= 0.0 && c.max_x() <= 520.0, "{c:?}");
        }
    }
}

#[test]
fn atelier_apercu_import_nomme_et_source() {
    let dir = format!("{}/examples/vk", env!("CARGO_MANIFEST_DIR"));
    let src = std::fs::read_to_string(format!("{dir}/atelier.vk")).unwrap();
    let (m, e) = parse(&src);
    assert!(e.is_empty(), "{e:?}");
    assert_eq!(parse(&print(&m)).0, m);
    let p = Program::with_loader(&src, veka::ui::schema::Schema::builtin(), move |f| {
        std::fs::read_to_string(format!("{dir}/{f}")).map_err(|e| e.to_string())
    });
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let mut s = Surface::new(p.view("Atelier"));
    s.resize(Size::new(980.0, 640.0), 1.0);
    s.frame();
    let t = s.texts();
    // L'aperçu et l'import : deux compteurs.
    assert_eq!(t.iter().filter(|x| *x == "Bonjour Veka").count(), 2, "{t:?}");
    assert_eq!(p.imports(), ["compteur.vk"]);
    // Le bouton de l'aperçu compte, celui de l'import aussi, chacun pour soi.
    let boutons = s.rects_of("Button");
    click(&mut s, boutons[1].center());
    let t = s.texts();
    assert!(
        t.contains(&"Clics : 1".to_string()) && t.contains(&"Clics : 0".to_string()),
        "{t:?}"
    );
}

/// Une vue d'exemple avec des réglages (`@Param`), comme le hub la montre.
fn avec(source: &str, vue: &str, params: Vec<(&str, veka::lang::Val)>, taille: Size) -> Surface {
    let p = program(source);
    let mut s = Surface::new(p.view_with_params(vue, params));
    s.resize(taille, 1.0);
    s.frame();
    s
}

#[test]
fn les_reglages_des_exemples() {
    use veka::lang::Val;
    // Compteur : le titre, et le pas de chaque clic.
    let mut s = avec(
        COMPTEUR,
        "Compteur",
        vec![("titre", Val::from("Salut")), ("pas", Val::Int(5))],
        Size::new(480.0, 320.0),
    );
    let b = s.rects_of("Button")[0];
    click(&mut s, b.center());
    let t = s.texts();
    assert!(
        t.contains(&"Salut".to_string()) && t.contains(&"Clics : 5".to_string()),
        "{t:?}"
    );
    // Colora : le mode sombre et les gris d'emblée ; le bouton reprend la main.
    let mut s = avec(
        COLORA,
        "Colora",
        vec![("schema", Val::Int(2)), ("gris", Val::Bool(true))],
        Size::new(680.0, 520.0),
    );
    let t = s.texts();
    assert!(
        t.contains(&"Mode : sombre".to_string()) && t.contains(&"Couleurs".to_string()),
        "{t:?}"
    );
    let b = s.rects_of("Button")[1];
    click(&mut s, b.center());
    assert!(
        s.texts().contains(&"Mode : système".to_string()),
        "{:?}",
        s.texts()
    );
    // Fusion : un seul mode ; l'opacité du bas.
    let s = avec(
        FUSION,
        "Fusion",
        vec![("mode", Val::from("multiply")), ("opacite", Val::Float(0.25))],
        Size::new(980.0, 600.0),
    );
    let t = s.texts();
    assert!(
        t.contains(&"multiply".to_string()) && !t.contains(&"screen".to_string()),
        "{t:?}"
    );
    assert!(t.contains(&"opacity(0.25)".to_string()), "{t:?}");
    // Listes : le nombre de lignes.
    let s = avec(
        LISTE,
        "Liste",
        vec![("lignes", Val::Int(10))],
        Size::new(520.0, 640.0),
    );
    assert!(s.texts().contains(&"Ligne 5".to_string()), "{:?}", s.texts());
    let s = avec(
        MILLIERS,
        "Milliers",
        vec![("nombre", Val::Int(1234))],
        Size::new(480.0, 640.0),
    );
    assert!(s.texts().contains(&"1 234 lignes".to_string()), "{:?}", s.texts());
    let s = avec(
        CONTACTS,
        "Contacts",
        vec![("nombre", Val::Int(1000))],
        Size::new(420.0, 640.0),
    );
    assert!(
        s.texts().contains(&"1000 contacts, 0 choisis".to_string()),
        "{:?}",
        s.texts()
    );
    // Formulaire : la largeur des champs.
    let s = avec(
        FORMULAIRE,
        "Formulaire",
        vec![("largeur", Val::Float(200.0))],
        Size::new(420.0, 520.0),
    );
    assert_eq!(s.rects_of("TextField")[0].width(), 200.0);
    // Anima et verre : les réglages sont acceptés et la vue se dessine.
    for (src, vue, params, taille) in [
        (
            ANIMA,
            "Anima",
            vec![("vitesse", Val::Float(2.0)), ("rebond", Val::Float(1.0))],
            Size::new(860.0, 720.0),
        ),
        (
            VERRE,
            "Verre",
            vec![
                ("flou", Val::Float(12.0)),
                ("fusion", Val::Bool(true)),
                ("clarte", Val::Float(0.5)),
                ("fondAnime", Val::Bool(false)),
            ],
            Size::new(900.0, 560.0),
        ),
    ] {
        let s = avec(src, vue, params, taille);
        assert!(!s.texts().iter().any(|t| is_error_text(t)), "{:?}", s.texts());
        assert!(!s.texts().is_empty());
    }
    let s = avec(
        VERRE,
        "Verre",
        vec![("fusion", Val::Bool(true))],
        Size::new(900.0, 560.0),
    );
    assert!(s.texts().contains(&"Écarter".to_string()), "{:?}", s.texts());
}

#[test]
fn l_exemple_panneaux_se_charge_et_se_glisse() {
    let src = include_str!("../examples/vk/panneaux.vk");
    let mut s = Surface::new(program(src).view("Panneaux"));
    s.resize(Size::new(980.0, 600.0), 1.0);
    s.frame();
    // Trois panneaux : l'arbre de fichiers, l'éditeur au milieu et les détails.
    let w: Vec<f32> = s.rects_of("frame").iter().map(|r| r.width()).take(3).collect();
    assert_eq!(s.rects_of("HSplitView").len(), 1);
    assert_eq!(s.rects_of("VSplitView").len(), 1);
    let t = s.texts();
    assert!(
        t.contains(&"src".to_string()) && !t.contains(&"main.vk".to_string()),
        "{t:?}"
    );
    // Le premier panneau garde sa taille idéale ; l'éditeur prend le surplus.
    assert!((w[0] - 220.0).abs() < 1.0, "{w:?}");
    // Déplier `src` montre ses fichiers ; en choisir un met à jour la console.
    let chevron = s.rects_of("SystemImage")[0].center();
    click(&mut s, chevron);
    assert!(s.texts().contains(&"main.vk".to_string()));
}

#[test]
fn l_exemple_menus_se_charge_et_se_manipule() {
    let src = include_str!("../examples/vk/menus.vk");
    let mut s = Surface::new(program(src).view("Menus"));
    s.resize(Size::new(560.0, 360.0), 1.0);
    s.frame();
    let t = s.texts();
    assert!(
        t.contains(&"Aucune action".to_string()) && t.contains(&"main.vk".to_string()),
        "{t:?}"
    );
    // Le menu « Fichier » de la barre d'outils.
    let bouton = s.rects_of("Picker")[0].center();
    click(&mut s, bouton);
    let lignes: Vec<_> = s
        .rects_of("MenuItem")
        .into_iter()
        .filter(|r| r.width() > 0.0)
        .collect();
    assert_eq!(lignes.len(), 3);
    click(&mut s, lignes[1].center());
    assert!(s.texts().contains(&"Ouvrir".to_string()), "{:?}", s.texts());
    // Le clic sur l'onglet « Réglages » change le contenu.
    let i = s.texts().iter().position(|t| t == "Réglages").unwrap();
    let onglet = s.rects_of("Text")[i].center();
    click(&mut s, onglet);
    assert!(s.texts().contains(&"Rien à voir ici".to_string()));
}

#[test]
fn l_exemple_feuilles_se_charge_et_se_manipule() {
    let src = include_str!("../examples/vk/feuilles.vk");
    let mut s = Surface::new(program(src).view("Feuilles"));
    s.resize(Size::new(640.0, 420.0), 1.0);
    s.frame();
    assert!(
        s.texts().contains(&"Ligne 1, colonne 1".to_string()),
        "{:?}",
        s.texts()
    );
    let i = s.texts().iter().position(|t| t == "Réglages").unwrap();
    let bouton = s.rects_of("Text")[i].center();
    click(&mut s, bouton);
    assert!(s.rects_of("Sheet")[0].width() > 0.0);
    let i = s.texts().iter().position(|t| t == "Terminé").unwrap();
    let ok = s.rects_of("Text")[i].center();
    click(&mut s, ok);
    assert_eq!(s.rects_of("Sheet")[0].width(), 0.0);
    // Un clic dans l'éditeur donne la position du curseur.
    let zone = s.rects_of("TextEditor")[0];
    click(&mut s, Point::new(zone.x() + 8.0, zone.y() + 40.0));
    assert!(
        s.texts().iter().any(|t| t.starts_with("Ligne 2")),
        "{:?}",
        s.texts()
    );
}

#[test]
fn l_exemple_images_se_charge() {
    use std::rc::Rc;
    use veka::lang::Val;
    let src = include_str!("../examples/vk/images.vk");
    let p = program(src);
    // Les chemins de l'exemple partent de la racine du dépôt.
    let racine = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let png = std::fs::read(format!("{racine}/crates/veka/examples/vk/logo.png")).unwrap();
    struct Disque(ImageData);
    impl veka::lang::System for Disque {
        fn call(&self, name: &str, _: &[Val]) -> Option<Result<Val, String>> {
            (name == "loadImage").then(|| Ok(Val::Image(self.0.clone())))
        }
    }
    p.set_system(Rc::new(Disque(ImageData::decode(&png).unwrap())));
    let mut s = Surface::new(p.view("Images"));
    s.resize(Size::new(760.0, 360.0), 1.0);
    let n = s
        .frame()
        .commands
        .iter()
        .filter(|c| matches!(c, veka::graphics::DrawCommand::Image { .. }))
        .count();
    assert_eq!(n, 4, "quatre images");
}

#[test]
fn the_abstract_waves_example_loads_and_draws_its_materials() {
    use veka::graphics::{BackdropEffect, DrawCommand};
    let src = include_str!("../examples/vk/abstract_waves.vk");
    let mut s = Surface::new(program(src).view("AbstractWaves"));
    s.resize(Size::new(760.0, 565.0), 1.0);
    let materials = |s: &mut Surface| {
        s.frame()
            .commands
            .iter()
            .filter(|c| {
                matches!(
                    c,
                    DrawCommand::Backdrop {
                        effect: BackdropEffect::Material(_),
                        ..
                    }
                )
            })
            .count()
    };
    s.frame();
    // No error banner: every setting is accepted.
    assert!(!s.texts().iter().any(|t| is_error_text(t)), "{:?}", s.texts());
    // The bell, the active sidebar item, and one surface for the panel fused with its orb.
    assert_eq!(materials(&mut s), 3);
    // The field moves: the host keeps drawing frames.
    assert!(s.is_animating());
    let texts = s.texts();
    assert!(texts.iter().any(|t| t.starts_with("Controls")), "{texts:?}");
}

#[test]
fn abstract_waves_reads_its_spectrum_chroma_and_interaction() {
    use veka::graphics::{BackdropEffect, DrawCommand, MaterialKind};
    let src = r#"
view Waves {
    VStack(spacing: 10) {
        Text("a").frame(80, 40).material(.abstractWaves(speed: 0, palette: .ocean, chroma: .focus))
        Text("b").frame(80, 40).material(.abstractWaves(speed: 0, spectrum: LinearGradient(colors: [.red, .blue]), chroma: .monochrome, interactive: false))
        Text("c").frame(80, 40).material(.abstractWaves(speed: 0, bezelHeight: 8.9, pulseWidth: 12, tint: 3, clarity: 0.5))
    }
}
"#;
    let mut s = surface(program(src).view("Waves"));
    assert!(!s.texts().iter().any(|t| is_error_text(t)), "{:?}", s.texts());
    let waves: Vec<_> = s
        .frame()
        .commands
        .iter()
        .filter_map(|c| match c {
            DrawCommand::Backdrop {
                effect: BackdropEffect::Material(m),
                ..
            } => match &m.kind {
                MaterialKind::AbstractWaves(w) => Some(*w),
                _ => None,
            },
            _ => None,
        })
        .collect();
    assert_eq!(waves.len(), 3);
    assert_eq!(waves[0].spectrum, veka::ui::views::WavesPalette::Ocean.colors());
    assert_eq!(waves[0].chroma, 0.0);
    assert!(waves[0].focus.is_some());
    assert_eq!(waves[1].chroma, 0.0);
    assert!(waves[1].focus.is_none());
    assert!(!waves[1].interactive);
    assert!(waves[2].interactive);
    // The finer constants (the Flow studio's): set ones change, the others keep the defaults.
    let t = waves[2].tuning;
    assert_eq!(
        (t.bezel_height, t.pulse_width, t.tint, t.clarity),
        (8.9, 12.0, 3.0, 0.5)
    );
    assert_eq!(t.shininess, veka::ui::WavesTuning::default().shininess);
    assert_eq!(waves[0].tuning, veka::ui::WavesTuning::default());
    // A frozen field is still: no frames, until a press sends a pulse through it.
    assert!(!s.is_animating());
    press(&mut s, "down", Point::new(40.0, 20.0));
    press(&mut s, "up", Point::new(40.0, 20.0));
    assert!(s.is_animating());
    assert_eq!(s.frame().waves.pulse_origin, Point::new(40.0, 20.0));
    // Bad values are reported.
    let bad =
        Program::new("view V { Text(\"x\").material(.abstractWaves(palette: .neon, chroma: .sometimes)) }");
    let mut s = surface(bad.view("V"));
    s.frame();
    let texts = s.texts().join(" ");
    assert!(texts.contains("unknown palette `.neon`"), "{texts}");
}

#[test]
fn abstract_waves_stretch_while_resized_and_nest_in_groups() {
    use veka::graphics::{BackdropEffect, DrawCommand, MaterialKind};
    let src = r#"
view Panel {
    @State var tall = false
    VStack {
        VStack {
            Text("grow")
                .onTapGesture {
                    withAnimation(.spring(0.5, 0.8)) {
                        tall.toggle()
                    }
                }
            Text("").frame(120, 9).material(.abstractWaves(shape: .capsule))
        }
        .frame(200, tall ? 260 : 60)
        .material(.abstractWaves(speed: 0, cornerRadius: 20))
        Text("+").frame(40, 40).material(.abstractWaves(shape: .circle))
    }
    .materialGroup(.abstractWaves(speed: 0), smoothness: 18)
}
"#;
    let mut s = surface(program(src).view("Panel"));
    let waves = |s: &mut Surface| -> Vec<(u8, f32)> {
        s.frame()
            .commands
            .iter()
            .filter_map(|c| match c {
                DrawCommand::Backdrop {
                    effect: BackdropEffect::Material(m),
                    ..
                } => match &m.kind {
                    MaterialKind::AbstractWaves(w) => Some((m.count, w.strain)),
                    _ => None,
                },
                _ => None,
            })
            .collect()
    };
    // The panel and the orb fuse; the track inside the panel is drawn on its own, over them.
    let w = waves(&mut s);
    assert_eq!(w.iter().map(|w| w.0).collect::<Vec<_>>(), [2, 0], "{w:?}");
    assert_eq!(w[0].1, 0.0);
    let p = s.rects_of("Text")[0].center();
    press(&mut s, "down", p);
    press(&mut s, "up", p);
    let mut peak: f32 = 0.0;
    for k in 1..=90u64 {
        s.frame_at(veka_foundation::Instant::from_nanos(k * 1_000_000_000 / 60));
        peak = peak.max(waves(&mut s)[0].1);
    }
    // Growing: the waves stretch (up to 1), then relax once the panel is still.
    assert!(peak > 0.3, "{peak}");
    assert!(waves(&mut s)[0].1 < peak * 0.2, "{:?}", waves(&mut s));
}

#[test]
fn canvas_en_vk() {
    let p = program(include_str!("../examples/vk/canvas.vk"));
    let mut s = surface(p.view("Courbe"));
    let c = s.frame().commands.clone();
    let strokes = c
        .iter()
        .filter(|c| matches!(c, veka_graphics::DrawCommand::StrokePath { .. }))
        .count();
    let fills = c
        .iter()
        .filter(|c| matches!(c, veka_graphics::DrawCommand::FillPath { .. }))
        .count();
    assert!(Program::take_runtime_error().is_none());
    assert!(strokes > 5 && fills >= 3, "{strokes} {fills}");
}

#[test]
fn le_canvas_suit_la_largeur_de_la_fenetre() {
    let p = program(include_str!("../examples/vk/canvas.vk"));
    let mut s = surface(p.view("Courbe"));
    let etroit = s.rects_of("Canvas")[0].width();
    s.resize(Size::new(800.0, 320.0), 2.0);
    s.frame();
    let large = s.rects_of("Canvas")[0].width();
    assert!(large > etroit + 300.0, "{etroit} {large}");
}

fn press(s: &mut Surface, kind: &str, p: Point) {
    let button = PointerButton::Primary;
    s.handle(match kind {
        "down" => InputEvent::PointerDown { position: p, button },
        "up" => InputEvent::PointerUp { position: p, button },
        _ => InputEvent::PointerMoved { position: p },
    });
    s.frame();
}

#[path = "../examples/editeur_courbes.rs"]
#[allow(dead_code)]
mod editeur_courbes_rs;

/// The curve editor: a handle, a point from the palette, a file, a row moved, the wheel. Gives the texts.
fn essai_editeur(mut s: Surface) -> Vec<String> {
    s.resize(Size::new(900.0, 600.0), 1.0);
    s.frame();
    assert!(Program::take_runtime_error().is_none());
    let canvas = s.rects_of("Canvas")[0];
    let fills = |s: &mut Surface| {
        s.frame()
            .commands
            .iter()
            .filter(|c| matches!(c, veka_graphics::DrawCommand::FillPath { .. }))
            .count()
    };
    let avant = fills(&mut s);
    // A handle follows the pointer: point #1 at (40, 160).
    let h = Point::new(canvas.x() + 40.0, canvas.y() + 160.0);
    press(&mut s, "move", h);
    press(&mut s, "down", h);
    press(&mut s, "move", Point::new(h.x + 20.0, h.y + 10.0));
    press(&mut s, "up", Point::new(h.x + 20.0, h.y + 10.0));
    assert!(
        s.texts().iter().any(|t| t.contains("#1  60, 170")),
        "{:?}",
        s.texts()
    );
    // A point from the palette, dropped on the grid.
    let src = s.rects_of("draggable")[0].center();
    let to = Point::new(canvas.x() + 200.0, canvas.y() + 250.0);
    press(&mut s, "down", src);
    press(&mut s, "move", Point::new(src.x + 10.0, src.y));
    press(&mut s, "move", to);
    press(&mut s, "up", to);
    assert!(
        s.texts().iter().any(|t| t.contains("#5  200, 250")),
        "{:?}",
        s.texts()
    );
    assert!(fills(&mut s) > avant);
    // A file from another app.
    assert!(s.external_drag(veka::ui::ExternalDrag::Dropped {
        position: to,
        payload: veka::ui::views::Payload::files(["/tmp/courbe.txt"]),
    }));
    s.frame();
    assert!(
        s.texts().iter().any(|t| t == "Dropped: /tmp/courbe.txt"),
        "{:?}",
        s.texts()
    );
    // The first row goes after the last.
    let rows = s.rects_of("ListRow");
    let (a, z) = (rows[0].center(), rows[rows.len() - 1]);
    press(&mut s, "down", a);
    press(&mut s, "move", Point::new(a.x, a.y + 10.0));
    press(&mut s, "move", Point::new(a.x, z.max_y() - 3.0));
    press(&mut s, "up", Point::new(a.x, z.max_y() - 3.0));
    let rows: Vec<_> = s.texts().into_iter().filter(|t| t.starts_with('#')).collect();
    assert!(rows.last().is_some_and(|t| t.starts_with("#1 ")), "{rows:?}");
    // The wheel zooms.
    s.handle(InputEvent::Scroll {
        position: to,
        delta: veka_foundation::Vector::new(0.0, -100.0),
        phase: veka_foundation::ScrollPhase::Wheel,
    });
    s.frame();
    assert!(s.texts().iter().any(|t| t == "Zoom 150 %"), "{:?}", s.texts());
    s.texts()
}

#[test]
fn editeur_de_courbes_en_vk_et_en_rust() {
    let p = program(include_str!("../examples/vk/editeur_courbes.vk"));
    let vk = essai_editeur(Surface::new(p.view("EditeurCourbes")));
    assert!(Program::take_runtime_error().is_none());
    let rs = essai_editeur(Surface::new(component(editeur_courbes_rs::vue)));
    assert_eq!(vk, rs);
}

const INSPECTEUR: &str = include_str!("../examples/vk/inspecteur.vk");

#[path = "../examples/inspecteur.rs"]
#[allow(dead_code)]
mod inspecteur_rs;

fn glisser(s: &mut Surface, from: Point, to: Point) {
    s.handle(InputEvent::PointerMoved { position: from });
    s.handle(InputEvent::PointerDown {
        position: from,
        button: PointerButton::Primary,
    });
    s.frame();
    s.handle(InputEvent::PointerMoved {
        position: Point::new(from.x + 10.0, from.y),
    });
    s.frame();
    s.handle(InputEvent::PointerMoved { position: to });
    s.frame();
}

/// L'exemple `inspecteur` : le `.vk` dessine comme le Rust, au départ, avec le point survolé de la
/// courbe, pendant un dépôt (étiquette et refus), après le dépôt et après ⌘D.
#[test]
fn inspecteur_meme_dessin_que_rust() {
    use veka::ui::views::DropHint;
    let p = program(INSPECTEUR);
    let mut vk = Surface::new(p.view("Inspecteur"));
    let mut rs = Surface::new(component(inspecteur_rs::vue));
    for s in [&mut vk, &mut rs] {
        s.resize(Size::new(560.0, 640.0), 2.0);
        s.frame();
    }
    same(&vk, &rs);

    let courbe = rs
        .rects_of("Canvas")
        .into_iter()
        .find(|r| (r.height() - 90.0).abs() < 1.0)
        .unwrap();
    for s in [&mut vk, &mut rs] {
        s.handle(InputEvent::PointerMoved {
            position: Point::new(courbe.max_x() - 2.0, courbe.center().y),
        });
        s.frame();
        assert!(s.texts().contains(&"Image 7".to_string()), "{:?}", s.texts());
    }
    same(&vk, &rs);

    let objet = rs.rects_of("draggable")[0].center();
    let cibles = rs.rects_of("dropDestination");
    for s in [&mut vk, &mut rs] {
        glisser(s, objet, cibles[1].center());
        assert_eq!(
            s.drop_hint_shown(),
            Some(DropHint::Refused("Ce groupe est verrouillé".into()))
        );
        s.handle(InputEvent::PointerMoved {
            position: cibles[0].center(),
        });
        s.frame();
        assert_eq!(
            s.drop_hint_shown(),
            Some(DropHint::Label("Attacher Lampe à Pièce".into()))
        );
    }
    same(&vk, &rs);
    for s in [&mut vk, &mut rs] {
        s.handle(InputEvent::PointerUp {
            position: cibles[0].center(),
            button: PointerButton::Primary,
        });
        s.frame();
        touche(s, KeyEquivalent::Character('d'), Modifiers::COMMAND);
        let t = s.texts();
        assert!(t.contains(&"Lampe attaché à Pièce".to_string()), "{t:?}");
        assert!(t.contains(&"Dupliquer Lampe".to_string()), "{t:?}");
    }
    same(&vk, &rs);
}

#[test]
fn symboles_en_vk() {
    let p = program(include_str!("../examples/vk/symboles.vk"));
    let mut s = Surface::new(p.view("Symboles"));
    s.resize(Size::new(640.0, 600.0), 1.0);
    s.frame();
    assert!(Program::take_runtime_error().is_none());
    // 7 + 4 + 5 symbols, and the label's.
    assert_eq!(s.rects_of("SystemImage").len(), 17);
    assert!(s.texts().iter().any(|t| t == "Favorites"), "{:?}", s.texts());
    assert!(s.texts().iter().any(|t| t == "Weight 400"), "{:?}", s.texts());
}

#[test]
fn a_weight_can_be_a_number_in_vk() {
    let stroke = |weight: &str| {
        let src =
            format!("view Vue {{\n    Image(systemName: \"gearshape\")\n        .fontWeight({weight})\n}}\n");
        let p = program(&src);
        let mut s = Surface::new(p.view("Vue"));
        s.resize(Size::new(200.0, 200.0), 1.0);
        s.frame()
            .commands
            .iter()
            .find_map(|c| match c {
                veka::graphics::DrawCommand::StrokePath { style, .. } => Some(style.width),
                _ => None,
            })
            .unwrap()
    };
    let (light, mid, bold) = (stroke("300"), stroke("550"), stroke(".bold"));
    assert!(light < mid && mid < bold + 0.2, "{light} {mid} {bold}");
    assert_eq!(stroke("400"), stroke(".regular"));
    let p = Program::new("view Vue {\n    Text(\"a\")\n        .fontWeight(.wide)\n}\n");
    assert!(!p.errors().is_empty());
}

#[test]
fn effets_symboles_en_vk() {
    let p = program(include_str!("../examples/vk/effets_symboles.vk"));
    let mut s = Surface::new(p.view("EffetsSymboles"));
    s.resize(Size::new(560.0, 460.0), 1.0);
    s.frame_at(veka::foundation::Instant::from_nanos(1_000_000_000));
    assert!(Program::take_runtime_error().is_none());
    // The star is shown while not active.
    assert_eq!(s.rects_of("SystemImage").len(), 13);
    assert!(!s.is_animating(), "nothing plays at first");
}

#[test]
fn the_overflow_example_folds_its_toolbar() {
    let src = include_str!("../examples/vk/overflow.vk");
    let mut s = Surface::new(program(src).view("Overflow"));
    s.resize(Size::new(900.0, 420.0), 1.0);
    s.frame();
    let more = |s: &Surface| {
        s.rects_of("OverflowMenu")
            .iter()
            .filter(|r| r.width() > 0.0)
            .count()
    };
    let wide = more(&s);
    s.resize(Size::new(360.0, 420.0), 1.0);
    s.frame();
    assert!(more(&s) > wide, "narrow, more « … » menus: {wide} → {}", more(&s));
    let t = s.texts();
    assert!(t.contains(&"No action".to_string()), "{t:?}");
}

#[test]
fn the_custom_views_example_fuses_unites_and_morphs() {
    use veka::foundation::Instant;
    use veka::graphics::{BackdropEffect, DrawCommand};
    use veka::ui::{InputEvent, PointerButton};
    let src = include_str!("../examples/vk/abstract_waves_custom.vk");
    let mut s = Surface::new(program(src).view("AbstractWavesCustom"));
    s.resize(Size::new(720.0, 600.0), 1.0);
    let at = |s: &mut Surface, t: f64| {
        s.frame_at(Instant::from_nanos((t * 1e9) as u64));
    };
    // The shapes of each material group: their sizes.
    let groups = |s: &Surface| -> Vec<Vec<f32>> {
        s.draw_list()
            .commands
            .iter()
            .filter_map(|c| match c {
                DrawCommand::Backdrop {
                    effect: BackdropEffect::Material(m),
                    ..
                } if m.count > 0 => Some(
                    m.shapes[..m.count as usize]
                        .iter()
                        .map(|s| s.rect.width())
                        .collect(),
                ),
                _ => None,
            })
            .collect()
    };
    at(&mut s, 1.0);
    at(&mut s, 1.0);
    // No error banner: every setting and modifier is accepted.
    assert!(!s.texts().iter().any(|t| is_error_text(t)), "{:?}", s.texts());
    // The container's two shapes, the two unions (two views each), the pencil.
    let rest = groups(&s);
    assert_eq!(
        rest.iter().map(Vec::len).collect::<Vec<_>>(),
        [2, 2, 1],
        "{rest:?}"
    );
    assert!(rest[1].iter().all(|&w| w > 170.0), "{rest:?}");

    let p = s.rects_of("Button")[0].center();
    s.handle(InputEvent::PointerDown {
        position: p,
        button: PointerButton::Primary,
    });
    s.handle(InputEvent::PointerUp {
        position: p,
        button: PointerButton::Primary,
    });
    at(&mut s, 1.0);
    at(&mut s, 1.05);
    let start = groups(&s);
    assert!(
        start[2].len() == 2 && start[2][1] < 40.0,
        "the eraser grows out of the pencil: {start:?}"
    );
    for k in 1..=120 {
        at(&mut s, 1.05 + f64::from(k) / 60.0);
    }
    let end = groups(&s);
    assert!(end[2].len() == 2 && (end[2][1] - 80.0).abs() < 0.5, "{end:?}");
}

/// An error of a view, written in its place: `12:3: …`.
fn is_error_text(t: &str) -> bool {
    let mut parts = t.splitn(3, ':');
    let number = |p: Option<&str>| p.is_some_and(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()));
    number(parts.next()) && number(parts.next()) && parts.next().is_some_and(|m| m.starts_with(' '))
}

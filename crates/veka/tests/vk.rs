//! The `.vk` language: a file gives the same drawing as the same view written in Rust.

use veka::lang::{Program, parse, print};
use veka::prelude::*;
use veka::ui::{InputEvent, PointerButton};

const COUNTER: &str = include_str!("../examples/vk/counter.vk");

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
    let mut clicks = State::new(0);
    VStack![spacing: 16;
        Text("Hello Veka").font(Font::Title),
        HStack![spacing: 12;
            RoundedRectangle(12).fill(Color::Blue).frame(80, 48),
            Capsule().fill(Color::Orange).frame(96, 48),
            Circle().fill(Color::Green).frame(48, 48),
        ],
        Button(format!("Clicks: {clicks}"), move || clicks += 1),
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
fn text_round_trip() {
    let (m, errors) = parse(COUNTER);
    assert!(errors.is_empty(), "{errors:?}");
    let text = print(&m);
    let (m2, errors) = parse(&text);
    assert!(errors.is_empty(), "{errors:?}\n{text}");
    assert_eq!(m, m2);
    assert_eq!(print(&m2), text, "printing is stable");
}

#[test]
fn the_counter_draws_as_rust() {
    let p = program(COUNTER);
    let mut vk = surface(p.view("Counter"));
    let mut rs = surface(component(compteur_rust));
    assert_eq!(vk.draw_list().to_string(), rs.draw_list().to_string());
    let button = rs.rects_of("Button")[0].center();
    assert_eq!(vk.rects_of("Button")[0].center(), button);
    click(&mut vk, button);
    click(&mut rs, button);
    assert!(vk.texts().contains(&"Clicks: 1".to_string()), "{:?}", vk.texts());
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
        panic!("different drawings (line {line:?})\n.vk:\n{a}\nRust:\n{b}");
    }
}

#[test]
fn colora_draws_as_rust() {
    let p = program(COLORA);
    let mut vk = surface(p.view("Colora"));
    let mut rs = surface(component(colora_rs::view));
    same(&vk, &rs);
    let mut t = 0.0;
    // The two buttons at the bottom: mode, then gray.
    for i in [1, 1, 2, 2, 1] {
        let b = rs.rects_of("Button")[i].center();
        // Rust creates the content again when `grayscale` appears (the hover is lost); the .vk keeps the same
        // tree: compared with the pointer out.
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
fn anima_draws_as_rust() {
    let p = program(ANIMA);
    let mut vk = Surface::new(p.view("Anima"));
    let mut rs = Surface::new(component(anima_rs::view));
    for s in [&mut vk, &mut rs] {
        s.resize(Size::new(860.0, 720.0), 1.0);
        at(s, 0.0);
    }
    same(&vk, &rs);
    // Each button, then the card; compared during and after the animation.
    let mut t = 0.0;
    let buttons = rs.rects_of("Button").len();
    let mut targets: Vec<Point> = (0..buttons).map(|i| rs.rects_of("Button")[i].center()).collect();
    targets.push(rs.rects_of("RoundedRectangle")[0].center());
    targets.push(targets[targets.len() - 1]);
    for c in targets {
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
    let texts = vk.texts();
    for expected in ["Cold", "Item 4", "Play"] {
        assert!(texts.iter().any(|x| x == expected), "{texts:?}");
    }
    let beats = texts.iter().find(|x| x.starts_with("Beats")).expect("the heart");
    assert_ne!(beats, "Beats: 0");
}

#[test]
fn fireworks_play() {
    let source = include_str!("../examples/vk/fireworks.vk");
    let images = |instants: &[f64]| {
        let p = program(source);
        let mut s = Surface::new(p.view("Fireworks"));
        s.resize(Size::new(640.0, 200.0), 1.0);
        let mut lists = Vec::new();
        for &t in instants {
            at(&mut s, t);
            at(&mut s, t);
            lists.push((
                s.draw_list().to_string(),
                s.rects_of("Circle").len(),
                s.rects_of("Capsule").len(),
            ));
        }
        assert!(s.needs_frame(), "the clock advances at each frame");
        lists
    };
    let a = images(&[0.0, 0.5, 2.0, 2.9]);
    // At the start, rockets (trails); then, bursts of 180 sparks.
    assert!(a.iter().any(|(_, _, rockets)| *rockets > 0));
    assert!(
        a.iter().any(|(_, circles, _)| *circles >= 180),
        "{:?}",
        a.iter().map(|x| x.1).collect::<Vec<_>>()
    );
    // Deterministic: same moments, same drawing.
    assert_eq!(a, images(&[0.0, 0.5, 2.0, 2.9]));
    // A frame does not take too long (evaluation of ~1000 sparks).
    let p = program(source);
    let mut s = Surface::new(p.view("Fireworks"));
    s.resize(Size::new(640.0, 200.0), 1.0);
    at(&mut s, 0.0);
    let start = std::time::Instant::now();
    for i in 1..=10 {
        at(&mut s, 1.0 + i as f64 * 0.016);
    }
    eprintln!(
        "fireworks: {:.1} ms per frame",
        start.elapsed().as_secs_f64() * 100.0
    );
}

#[test]
fn the_c_shop_loads() {
    let p = program(include_str!("../../../examples/c/shop.vk"));
    p.set_model(veka::lang::Val::record([(
        "items",
        veka::lang::Val::from(vec![veka::lang::Val::record([
            ("name", veka::lang::Val::from("Sword")),
            ("price", veka::lang::Val::from(12)),
            ("fresh", veka::lang::Val::from(true)),
        ])]),
    )]));
    let s = surface(p.view("Shop"));
    assert_eq!(
        s.texts(),
        [
            "Shop",
            "Sword",
            "NEW",
            "Buy for 12 gold",
            "Last purchase: nothing, 0 gold spent"
        ]
    );
}

#[test]
fn backdrop_blur_in_vk() {
    let p = program(
        r#"
view Frost {
    VStack(spacing: 12) {
        Text("Frosted")
            .padding(20)
            .backdropBlur()
        Text("Bar")
            .padding(12)
            .backdropBlur(radius: 16, shape: .capsule, tint: .Blue, tintAmount: 0.3)
        Text("Corners")
            .backdropBlur(8, cornerRadius: 10)
    }
}
"#,
    );
    let vk = surface(p.view("Frost"));
    let rs = surface(VStack![spacing: 12;
        Text("Frosted").padding(20).backdrop(BackdropBlur::default()),
        Text("Bar").padding(12).backdrop(
            BackdropBlur::default()
                .radius(16.0)
                .shape(Shape::Capsule)
                .tint(Token::Blue, 0.3)
        ),
        Text("Corners").backdrop(
            BackdropBlur::default()
                .radius(8.0)
                .shape(Shape::RoundedRectangle(CornerRadii::all(10.0)))
        ),
    ]);
    same(&vk, &rs);
    assert_eq!(rs.draw_list().to_string().matches("backdrop").count(), 3);
}

#[path = "../examples/backdrop.rs"]
#[allow(dead_code)]
mod backdrop_rs;

#[test]
fn backdrop_draws_like_rust() {
    let p = Program::with_loader(
        include_str!("../examples/vk/backdrop.vk"),
        veka::charts::schema::schema(),
        |path| match path {
            "lens.wgsl" => Ok(include_str!("../examples/vk/lens.wgsl").into()),
            _ => Err(format!("{path}: not found")),
        },
    );
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let mut vk = Surface::new(p.view("Backdrop"));
    let mut rs = Surface::new(component(backdrop_rs::view));
    for s in [&mut vk, &mut rs] {
        s.resize(Size::new(720.0, 420.0), 2.0);
        at(s, 0.0);
    }
    same(&vk, &rs);
    let d = rs.draw_list().to_string();
    assert_eq!(d.matches("Shader(").count(), 1, "{d}");
}

#[test]
fn the_caches_follow_model_and_the_reload() {
    // `double` is pure (memoized); `price` reads `model`: it is not.
    let source = r#"
func double(x: Int) -> Int {
    x * 2
}

func price(i: Int) -> Int {
    model.base + i
}

view Caches {
    @State var n = 1

    VStack {
        Text("\(double(n)) \(price(1)) \(2 * 3)")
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
        "a function that reads model is not remembered"
    );
    let button = s.rects_of("Button")[0].center();
    click(&mut s, button);
    assert_eq!(s.texts()[0], "4 21 6");
    // Reloaded: new tree, empty caches (the constant changes).
    p.reload(&source.replace("2 * 3", "2 * 4")).expect("reload");
    s.frame();
    assert_eq!(s.texts()[0], "4 21 8");
}

const BLEND_MODES: &str = include_str!("../examples/vk/blend_modes.vk");

#[path = "../examples/blend_modes.rs"]
#[allow(dead_code)]
mod blend_modes_rs;

#[test]
fn blend_modes_draw_as_rust() {
    let p = program(BLEND_MODES);
    let mut vk = Surface::new(p.view("BlendModes"));
    let mut rs = Surface::new(component(blend_modes_rs::view));
    for s in [&mut vk, &mut rs] {
        s.resize(Size::new(980.0, 600.0), 2.0);
        at(s, 0.0);
    }
    same(&vk, &rs);
    let d = rs.draw_list().to_string();
    // 21 cells: a group for the cell, and its mode on each of the two circles (`normal`: a single group), and
    // a group for the opacity. Every blend stays in the group of its cell: the content needs no layer over
    // the background of the window.
    assert_eq!(d.matches("group ").count(), 21 + 20 * 2 + 1 + 1, "{d}");
    assert!(d.contains("group multiply"), "{d}");
    assert!(d.contains("group plusLighter"), "{d}");
}

const KEYBOARD: &str = include_str!("../examples/vk/keyboard.vk");

#[path = "../examples/keyboard.rs"]
#[allow(dead_code)]
mod keyboard_rs;

fn touched(s: &mut Surface, key: KeyEquivalent, modifiers: Modifiers) {
    s.handle(InputEvent::Key {
        key,
        modifiers,
        pressed: true,
        repeat: false,
    });
    s.frame();
}

/// The `keyboard` example: the `.vk` draws as the Rust, at the start and after the same keys (Tab, Return on
/// the cell, ⌘R / Ctrl+R, Escape), and `$focus` follows the focus.
#[test]
fn the_keyboard_draws_as_rust() {
    let p = program(KEYBOARD);
    let mut vk = Surface::new(p.view("KeyboardDemo"));
    let mut rs = Surface::new(component(keyboard_rs::view));
    for s in [&mut vk, &mut rs] {
        s.resize(Size::new(560.0, 360.0), 2.0);
        s.frame();
    }
    same(&vk, &rs);
    for s in [&mut vk, &mut rs] {
        touched(s, KeyEquivalent::Tab, Modifiers::NONE);
        touched(s, KeyEquivalent::Tab, Modifiers::NONE);
        touched(s, KeyEquivalent::Enter, Modifiers::NONE);
        touched(s, KeyEquivalent::Character('r'), Modifiers::COMMAND);
    }
    same(&vk, &rs);
    for s in [&vk, &rs] {
        let t = s.texts();
        assert!(t.contains(&"Focus: Green".to_string()), "{t:?}");
        assert!(t.contains(&"Counter: 11".to_string()), "{t:?}");
    }
    for s in [&mut vk, &mut rs] {
        touched(s, KeyEquivalent::Escape, Modifiers::NONE);
    }
    same(&vk, &rs);
    assert!(vk.texts().contains(&"Counter: 0".to_string()));
}

const SIGN_UP: &str = include_str!("../examples/vk/sign_up_form.vk");

#[path = "../examples/sign_up_form.rs"]
#[allow(dead_code)]
mod sign_up_form_rs;

fn taper(s: &mut Surface, text: &str) {
    for ch in text.chars() {
        s.handle(InputEvent::Char(ch));
    }
    s.frame();
}

/// The `sign_up_form` example: the `.vk` draws as the Rust, at the start, after typing in the fields (Tab to go
/// from one to the other), when submitted with Return and after Escape.
#[test]
fn the_form_draws_as_rust() {
    let p = program(SIGN_UP);
    let mut vk = Surface::new(p.view("SignUpForm"));
    let mut rs = Surface::new(component(sign_up_form_rs::view));
    for s in [&mut vk, &mut rs] {
        s.resize(Size::new(420.0, 520.0), 2.0);
        s.frame();
    }
    same(&vk, &rs);
    for s in [&mut vk, &mut rs] {
        touched(s, KeyEquivalent::Enter, Modifiers::NONE);
    }
    same(&vk, &rs);
    for s in [&mut vk, &mut rs] {
        touched(s, KeyEquivalent::Tab, Modifiers::NONE);
        taper(s, "Ana");
        touched(s, KeyEquivalent::Tab, Modifiers::NONE);
        taper(s, "ana@example.com");
        touched(s, KeyEquivalent::Tab, Modifiers::NONE);
        taper(s, "secret");
    }
    same(&vk, &rs);
    for s in [&mut vk, &mut rs] {
        touched(s, KeyEquivalent::Enter, Modifiers::NONE);
    }
    same(&vk, &rs);
    for s in [&vk, &rs] {
        let t = s.texts();
        assert!(
            t.contains(&"Welcome, Ana (ana@example.com)!".to_string()),
            "{t:?}"
        );
        assert!(!t.iter().any(|x| x.contains("secret")), "{t:?}");
    }
    for s in [&mut vk, &mut rs] {
        touched(s, KeyEquivalent::Escape, Modifiers::NONE);
    }
    same(&vk, &rs);
    assert!(vk.texts().contains(&"Form cleared.".to_string()));
    assert!(!vk.texts().iter().any(|x| x.contains("Ana")), "{:?}", vk.texts());
}

/// `LazyVStack` in `.vk`: the `ForEach` is not unrolled, only the visible rows are evaluated.
#[test]
fn lazy_vstack_in_vk() {
    let p = program(
        r#"
view LongList {
    ScrollView {
        LazyVStack(spacing: 0) {
            Text("Header")
                .frame(280, 40)
            ForEach(0..<100000) { i in
                Text("Row \(i)")
                    .frame(280, 40)
            }
        }
    }
}
"#,
    );
    let mut vk = Surface::new(p.view("LongList"));
    let mut rs = Surface::new(component(|| {
        ScrollView![LazyVStack![spacing: 0;
            Text("Header").frame(280, 40),
            ForEach(0..100_000, |&i| Text(format!("Row {i}")).frame(280, 40)),
        ]]
    }));
    for s in [&mut vk, &mut rs] {
        s.resize(Size::new(300.0, 200.0), 1.0);
        s.frame();
    }
    same(&vk, &rs);
    assert!(vk.nodes_created() < 300, "{} nodes", vk.nodes_created());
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
    assert!(vk.texts().contains(&"Row 99999".to_string()));
}

/// `proxy.scrollTo` in a long lazy list: the row comes to the top, and only the rows near the view are made.
#[test]
fn scroll_to_a_far_row_in_vk() {
    let p = program(
        r#"
view Long {
    ScrollViewReader { proxy in
        VStack(spacing: 0) {
            Button("Middle") { proxy.scrollTo(50000, anchor: .top) }
            ScrollView {
                LazyVStack(spacing: 0) {
                    ForEach(0..<100000) { i in
                        Text("Row \(i)")
                            .padding(i % 3 == 0 ? 12 : 8)
                            .id(i)
                    }
                }
            }
        }
    }
}
"#,
    );
    let mut s = Surface::new(p.view("Long"));
    s.resize(Size::new(480.0, 640.0), 2.0);
    s.frame();
    assert!(s.nodes_created() < 1000, "{} nodes", s.nodes_created());
    let b = s.rects_of("Button")[0].center();
    click(&mut s, b);
    s.frame();
    s.frame();
    assert!(s.texts().contains(&"Row 50000".to_string()), "{:?}", s.texts());
}

#[test]
fn list_in_vk() {
    let p = program(
        r#"
view Fruits {
    @State var fruits = [{ id: "apple", name: "Apple" }, { id: "pear", name: "Pear" }, { id: "kiwi", name: "Kiwi" }]
    @State var choice = []
    VStack(spacing: 0) {
        Text("\(choice.count) selected")
        List(selection: $choice) {
            Section("Fruits", footer: "\(fruits.count) fruits") {
                ForEach(fruits) { f in
                    Text(f.name)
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
        let fruits = ["Apple", "Pear", "Kiwi"];
        VStack![spacing: 0;
            Text("0 selected"),
            List![Section!["Fruits"; ForEach(fruits, |&f| Text(f).id(f.to_lowercase()))].footer("3 fruits")]
                .list_style(ListStyle::Inset),
        ]
    }));
    for s in [&mut vk, &mut rs] {
        s.resize(Size::new(300.0, 300.0), 1.0);
        s.frame();
    }
    same(&vk, &rs);
    // Click on Pear, then Shift + click on Kiwi: two selected.
    let rows = vk.rects_of("ListRow");
    click(&mut vk, rows[1].center());
    vk.handle(InputEvent::Key {
        key: veka_foundation::Key::Character('x'),
        modifiers: veka_foundation::Modifiers::SHIFT,
        pressed: false,
        repeat: false,
    });
    click(&mut vk, rows[2].center());
    assert!(vk.texts().contains(&"2 selected".to_string()), "{:?}", vk.texts());
    // Delete removes them.
    vk.handle(InputEvent::Key {
        key: veka_foundation::Key::Delete,
        modifiers: veka_foundation::Modifiers::NONE,
        pressed: true,
        repeat: false,
    });
    vk.frame();
    let t = vk.texts();
    assert!(
        t.contains(&"Apple".to_string()) && !t.contains(&"Kiwi".to_string()),
        "{t:?}"
    );
    assert!(
        t.contains(&"1 fruits".to_string()) && t.contains(&"0 selected".to_string()),
        "{t:?}"
    );
}

const CONTACTS: &str = include_str!("../examples/vk/contacts.vk");

#[path = "../examples/contacts.rs"]
#[allow(dead_code)]
mod contacts_rs;

/// The `contacts` example: the `.vk` draws as the Rust, at the start, after a selection, Delete and a search.
#[test]
fn contacts_draw_as_rust() {
    let p = program(CONTACTS);
    let mut vk = Surface::new(p.view("Contacts"));
    let mut rs = Surface::new(component(contacts_rs::view));
    for s in [&mut vk, &mut rs] {
        s.resize(Size::new(420.0, 640.0), 2.0);
        s.frame();
    }
    same(&vk, &rs);
    assert!(
        vk.texts().contains(&"100000 contacts, 0 selected".to_string()),
        "{:?}",
        vk.texts()
    );
    assert!(vk.nodes_created() < 1500, "{} nodes", vk.nodes_created());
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
        vk.texts().contains(&"100000 contacts, 3 selected".to_string()),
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
        vk.texts().contains(&"99997 contacts, 0 selected".to_string()),
        "{:?}",
        vk.texts()
    );
    for s in [&mut vk, &mut rs] {
        let field = s.rects_of("TextField")[0].center();
        click(s, field);
        for c in "mar".chars() {
            s.handle(InputEvent::Char(c));
        }
        s.frame();
    }
    same(&vk, &rs);
    let t = vk.texts();
    // Marchand, Martin (and nothing else): 2,000 contacts.
    assert!(t.contains(&"2000 contacts, 0 selected".to_string()), "{t:?}");
    assert!(
        t.contains(&"M".to_string()) && !t.contains(&"A".to_string()),
        "{t:?}"
    );
    // A search without a result: no section any more, without crashing.
    for s in [&mut vk, &mut rs] {
        for c in "zz".chars() {
            s.handle(InputEvent::Char(c));
        }
        s.frame();
    }
    same(&vk, &rs);
    assert!(
        vk.texts().contains(&"0 contacts, 0 selected".to_string()),
        "{:?}",
        vk.texts()
    );
    eprintln!("contacts: {:?} for both", t0.elapsed());
}

const CONTROLS: &str = include_str!("../examples/vk/controls.vk");

#[path = "../examples/controls.rs"]
#[allow(dead_code)]
mod controls_rs;

/// The `controls` example: the `.vk` draws as the Rust, at the start and after touching each control.
#[test]
fn the_controls_draw_as_rust() {
    let p = program(CONTROLS);
    let mut vk = Surface::new(p.view("Controls"));
    let mut rs = Surface::new(component(controls_rs::view));
    for s in [&mut vk, &mut rs] {
        s.resize(Size::new(520.0, 520.0), 2.0);
        s.frame();
    }
    same(&vk, &rs);
    for s in [&mut vk, &mut rs] {
        // Stepper + (4 shapes), segment "Capsule", menu "Green", slider at the end, switch.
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
        t.contains(&"Count: 4".to_string()) && t.contains(&"Green".to_string()),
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
    // At the largest (4 capsules at the end of the slider, "+" goes no further): the row fits in the window,
    // and the controls do not move.
    let before = vk.rects_of("Toggle")[0];
    for s in [&mut vk, &mut rs] {
        let tg = s.rects_of("Toggle")[0];
        click(s, tg.center());
        let st = s.rects_of("Stepper")[0];
        click(s, Point::new(st.max_x() - 14.0, st.center().y));
        s.frame();
    }
    same(&vk, &rs);
    assert_eq!(vk.rects_of("Capsule").len(), 4);
    assert_eq!(vk.rects_of("Toggle")[0], before);
    for s in [&vk, &rs] {
        for c in s.rects_of("Capsule") {
            assert!(c.x() >= 0.0 && c.max_x() <= 520.0, "{c:?}");
        }
    }
}

#[test]
fn preview_named_import_and_source() {
    let src = include_str!("vk_sources/preview_and_import.vk");
    let dir = format!("{}/examples/vk", env!("CARGO_MANIFEST_DIR"));
    let (m, e) = parse(src);
    assert!(e.is_empty(), "{e:?}");
    assert_eq!(parse(&print(&m)).0, m);
    let p = Program::with_loader(src, veka::ui::schema::Schema::builtin(), move |f| {
        std::fs::read_to_string(format!("{dir}/{f}")).map_err(|e| e.to_string())
    });
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let mut s = Surface::new(p.view("Studio"));
    s.resize(Size::new(980.0, 640.0), 1.0);
    s.frame();
    let t = s.texts();
    // The preview and the import: two counters.
    assert_eq!(t.iter().filter(|x| *x == "Hello Veka").count(), 2, "{t:?}");
    assert_eq!(p.imports(), ["counter.vk"]);
    // The button of the preview counts, so does that of the import, each on its own.
    let buttons = s.rects_of("Button");
    click(&mut s, buttons[1].center());
    let t = s.texts();
    assert!(
        t.contains(&"Clicks: 1".to_string()) && t.contains(&"Clicks: 0".to_string()),
        "{t:?}"
    );
}

/// An example view with settings (`@Param`), as the hub shows it.
fn with(source: &str, view: &str, params: Vec<(&str, veka::lang::Val)>, size: Size) -> Surface {
    let p = program(source);
    let mut s = Surface::new(p.view_with_params(view, params));
    s.resize(size, 1.0);
    s.frame();
    s
}

#[test]
fn the_settings_of_the_examples() {
    use veka::lang::Val;
    // Counter: the title, and the step of each click.
    let mut s = with(
        COUNTER,
        "Counter",
        vec![("title", Val::from("Hi")), ("step", Val::Int(5))],
        Size::new(480.0, 320.0),
    );
    let b = s.rects_of("Button")[0];
    click(&mut s, b.center());
    let t = s.texts();
    assert!(
        t.contains(&"Hi".to_string()) && t.contains(&"Clicks: 5".to_string()),
        "{t:?}"
    );
    // Colora: dark mode and grays from the start; the button takes over again.
    let mut s = with(
        COLORA,
        "Colora",
        vec![("schema", Val::Int(2)), ("gray", Val::Bool(true))],
        Size::new(680.0, 520.0),
    );
    let t = s.texts();
    assert!(
        t.contains(&"Mode: dark".to_string()) && t.contains(&"Colors".to_string()),
        "{t:?}"
    );
    let b = s.rects_of("Button")[1];
    click(&mut s, b.center());
    assert!(s.texts().contains(&"Mode: system".to_string()), "{:?}", s.texts());
    // Fusion: a single mode; the opacity at the bottom.
    let s = with(
        BLEND_MODES,
        "BlendModes",
        vec![("mode", Val::from("multiply")), ("opacity", Val::Float(0.25))],
        Size::new(980.0, 600.0),
    );
    let t = s.texts();
    assert!(
        t.contains(&"multiply".to_string()) && !t.contains(&"screen".to_string()),
        "{t:?}"
    );
    assert!(t.contains(&"opacity(0.25)".to_string()), "{t:?}");
    // Contacts: how many there are.
    let s = with(
        CONTACTS,
        "Contacts",
        vec![("count", Val::Int(1000))],
        Size::new(420.0, 640.0),
    );
    assert!(
        s.texts().contains(&"1000 contacts, 0 selected".to_string()),
        "{:?}",
        s.texts()
    );
    // Form: the width of the fields.
    let s = with(
        SIGN_UP,
        "SignUpForm",
        vec![("width", Val::Float(200.0))],
        Size::new(420.0, 520.0),
    );
    assert_eq!(s.rects_of("TextField")[0].width(), 200.0);
    // Anima: the settings are accepted and the view draws.
    let s = with(
        ANIMA,
        "Anima",
        vec![("speed", Val::Float(2.0)), ("bounce", Val::Float(1.0))],
        Size::new(860.0, 720.0),
    );
    assert!(!s.texts().iter().any(|t| is_error_text(t)), "{:?}", s.texts());
    assert!(!s.texts().is_empty());
}

#[test]
fn the_panels_example_loads_and_drags() {
    let src = include_str!("../examples/vk/panels.vk");
    let mut s = Surface::new(program(src).view("Panels"));
    s.resize(Size::new(980.0, 600.0), 1.0);
    s.frame();
    // Three panels: the file tree, the editor in the middle and the details.
    let w: Vec<f32> = s.rects_of("frame").iter().map(|r| r.width()).take(3).collect();
    assert_eq!(s.rects_of("HSplitView").len(), 1);
    assert_eq!(s.rects_of("VSplitView").len(), 1);
    let t = s.texts();
    assert!(
        t.contains(&"src".to_string()) && !t.contains(&"main.vk".to_string()),
        "{t:?}"
    );
    // The first panel keeps its ideal size; the editor takes the surplus.
    assert!((w[0] - 220.0).abs() < 1.0, "{w:?}");
    // Unfolding `src` shows its files; choosing one updates the console.
    let chevron = s.rects_of("SystemImage")[0].center();
    click(&mut s, chevron);
    assert!(s.texts().contains(&"main.vk".to_string()));
}

#[test]
fn the_menus_example_loads_and_works() {
    let src = include_str!("../examples/vk/menus.vk");
    let mut s = Surface::new(program(src).view("Menus"));
    s.resize(Size::new(560.0, 360.0), 1.0);
    s.frame();
    let t = s.texts();
    assert!(
        t.contains(&"No action".to_string()) && t.contains(&"main.vk".to_string()),
        "{t:?}"
    );
    // The "File" menu of the toolbar.
    let button = s.rects_of("Picker")[0].center();
    click(&mut s, button);
    let rows: Vec<_> = s
        .rects_of("MenuItem")
        .into_iter()
        .filter(|r| r.width() > 0.0)
        .collect();
    assert_eq!(rows.len(), 3);
    click(&mut s, rows[1].center());
    assert!(s.texts().contains(&"Open".to_string()), "{:?}", s.texts());
    // The click on the "Settings" tab changes the content.
    let i = s.texts().iter().position(|t| t == "Settings").unwrap();
    let tab = s.rects_of("Text")[i].center();
    click(&mut s, tab);
    assert!(s.texts().contains(&"Nothing to see here".to_string()));
}

#[test]
fn the_sheets_example_loads_and_works() {
    let src = include_str!("../examples/vk/sheets.vk");
    let mut s = Surface::new(program(src).view("Sheets"));
    s.resize(Size::new(640.0, 420.0), 1.0);
    s.frame();
    assert!(
        s.texts().contains(&"Row 1, column 1".to_string()),
        "{:?}",
        s.texts()
    );
    let i = s.texts().iter().position(|t| t == "Settings").unwrap();
    let button = s.rects_of("Text")[i].center();
    click(&mut s, button);
    assert!(s.rects_of("Sheet")[0].width() > 0.0);
    let i = s.texts().iter().position(|t| t == "Done").unwrap();
    let ok = s.rects_of("Text")[i].center();
    click(&mut s, ok);
    assert_eq!(s.rects_of("Sheet")[0].width(), 0.0);
    // A click in the editor gives the position of the cursor.
    let zone = s.rects_of("TextEditor")[0];
    click(&mut s, Point::new(zone.x() + 8.0, zone.y() + 40.0));
    assert!(
        s.texts().iter().any(|t| t.starts_with("Row 2")),
        "{:?}",
        s.texts()
    );
}

#[test]
fn the_images_example_loads() {
    use std::rc::Rc;
    use veka::lang::Val;
    let src = include_str!("../examples/vk/images.vk");
    let p = program(src);
    // The paths of the example start from the root of the repository.
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let png = std::fs::read(format!("{root}/crates/veka/examples/vk/logo.png")).unwrap();
    struct Disc(ImageData);
    impl veka::lang::System for Disc {
        fn call(&self, name: &str, _: &[Val]) -> Option<Result<Val, String>> {
            (name == "loadImage").then(|| Ok(Val::Image(self.0.clone())))
        }
    }
    p.set_system(Rc::new(Disc(ImageData::decode(&png).unwrap())));
    let mut s = Surface::new(p.view("Images"));
    s.resize(Size::new(760.0, 360.0), 1.0);
    let n = s
        .frame()
        .commands
        .iter()
        .filter(|c| matches!(c, veka::graphics::DrawCommand::Image { .. }))
        .count();
    assert_eq!(n, 4, "four frames");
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
fn canvas_in_vk() {
    let p = program(include_str!("../examples/vk/canvas.vk"));
    let mut s = surface(p.view("CurveSample"));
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
fn the_canvas_follows_the_width_of_the_window() {
    let p = program(include_str!("../examples/vk/canvas.vk"));
    let mut s = surface(p.view("CurveSample"));
    let narrow = s.rects_of("Canvas")[0].width();
    s.resize(Size::new(800.0, 320.0), 2.0);
    s.frame();
    let large = s.rects_of("Canvas")[0].width();
    assert!(large > narrow + 300.0, "{narrow} {large}");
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

#[path = "../examples/curve_editor.rs"]
#[allow(dead_code)]
mod curve_editor_rs;

/// The curve editor: a handle, a point from the palette, a file, a row moved, the wheel. Gives the texts.
fn editor_trial(mut s: Surface) -> Vec<String> {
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
    let before = fills(&mut s);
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
    assert!(fills(&mut s) > before);
    // A file from another app.
    assert!(s.external_drag(veka::ui::ExternalDrag::Dropped {
        position: to,
        payload: veka::ui::views::Payload::files(["/tmp/curve.txt"]),
    }));
    s.frame();
    assert!(
        s.texts().iter().any(|t| t == "Dropped: /tmp/curve.txt"),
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
fn a_curve_editor_in_vk_and_in_rust() {
    let p = program(include_str!("../examples/vk/curve_editor.vk"));
    let vk = editor_trial(Surface::new(p.view("CurveEditor")));
    assert!(Program::take_runtime_error().is_none());
    let rs = editor_trial(Surface::new(component(curve_editor_rs::view)));
    assert_eq!(vk, rs);
}

const INSPECTOR: &str = include_str!("../examples/vk/inspector.vk");

#[path = "../examples/inspector.rs"]
#[allow(dead_code)]
mod inspector_rs;

fn drag(s: &mut Surface, from: Point, to: Point) {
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

/// The `inspector` example: the `.vk` draws as the Rust, at the start, with the hovered point of the curve,
/// during a drop (hint and refusal), after the drop and after ⌘D.
#[test]
fn the_inspector_draws_as_rust() {
    use veka::ui::views::DropHint;
    let p = program(INSPECTOR);
    let mut vk = Surface::new(p.view("Inspector"));
    let mut rs = Surface::new(component(inspector_rs::view));
    for s in [&mut vk, &mut rs] {
        s.resize(Size::new(560.0, 640.0), 2.0);
        s.frame();
    }
    same(&vk, &rs);

    let curve = rs
        .rects_of("Chart")
        .into_iter()
        .find(|r| (r.height() - 90.0).abs() < 1.0)
        .unwrap();
    for s in [&mut vk, &mut rs] {
        s.handle(InputEvent::PointerMoved {
            position: Point::new(curve.max_x() - 2.0, curve.center().y),
        });
        s.frame();
        assert!(s.texts().contains(&"Frame 7".to_string()), "{:?}", s.texts());
    }
    same(&vk, &rs);

    let object = rs.rects_of("draggable")[0].center();
    let targets = rs.rects_of("dropDestination");
    for s in [&mut vk, &mut rs] {
        drag(s, object, targets[1].center());
        assert_eq!(
            s.drop_hint_shown(),
            Some(DropHint::Refused("This group is locked".into()))
        );
        s.handle(InputEvent::PointerMoved {
            position: targets[0].center(),
        });
        s.frame();
        assert_eq!(
            s.drop_hint_shown(),
            Some(DropHint::Label("Attach Lamp to Room".into()))
        );
    }
    same(&vk, &rs);
    for s in [&mut vk, &mut rs] {
        s.handle(InputEvent::PointerUp {
            position: targets[0].center(),
            button: PointerButton::Primary,
        });
        s.frame();
        touched(s, KeyEquivalent::Character('d'), Modifiers::COMMAND);
        let t = s.texts();
        assert!(t.contains(&"Lamp attached to Room".to_string()), "{t:?}");
        assert!(t.contains(&"Duplicate Lamp".to_string()), "{t:?}");
    }
    same(&vk, &rs);
}

#[test]
fn symbols_in_vk() {
    let p = program(include_str!("../examples/vk/symbols.vk"));
    let mut s = Surface::new(p.view("Symbols"));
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
        let src = format!(
            "view Page {{\n    Image(systemName: \"gearshape\")\n        .fontWeight({weight})\n}}\n"
        );
        let p = program(&src);
        let mut s = Surface::new(p.view("Page"));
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
    let p = Program::new("view Page {\n    Text(\"a\")\n        .fontWeight(.wide)\n}\n");
    assert!(!p.errors().is_empty());
}

#[test]
fn symbol_effects_in_vk() {
    let p = program(include_str!("../examples/vk/symbol_effects.vk"));
    let mut s = Surface::new(p.view("SymbolEffects"));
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

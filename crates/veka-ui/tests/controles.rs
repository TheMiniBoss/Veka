//! The controls (missing in the hub): Toggle, Slider, Stepper, segmented Picker and Divider, without a
//! window.

use std::cell::Cell;
use std::rc::Rc;

use veka_foundation::Instant;
use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

fn surface(view: impl View + 'static) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(320.0, 400.0), 1.0);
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

fn glyph_runs(s: &Surface) -> usize {
    s.draw_list()
        .commands
        .iter()
        .filter(|c| matches!(c, veka_graphics::DrawCommand::Glyphs(_)))
        .count()
}

fn run(s: &mut Surface, from: f64, secs: f64) {
    let mut t = from;
    while t < from + secs {
        t += 1.0 / 60.0;
        s.frame_at(Instant::from_nanos((t * 1e9) as u64));
    }
}

/// A view that gives its states to the test.
fn with_states<T: Copy + 'static>(
    make: impl Fn() -> T + 'static,
    view: impl Fn(T) -> Element + 'static,
) -> (Rc<Cell<Option<T>>>, Element) {
    let cell = Rc::new(Cell::new(None));
    let c = cell.clone();
    let e = component(move || {
        let st = make();
        c.set(Some(st));
        view(st)
    });
    (cell, e)
}

#[test]
fn toggle_bascule_au_clic_et_prend_la_largeur() {
    let (cell, v) = with_states(
        || State::new(false),
        |on| VStack![Toggle("Wi-Fi", on)].padding(20),
    );
    let mut s = surface(v);
    let on = cell.get().unwrap();
    let r = s.rects_of("Toggle")[0];
    assert!((r.width() - 280.0).abs() < 0.5, "{r:?}");
    assert!(s.texts().contains(&"Wi-Fi".to_string()));
    click(&mut s, r.center());
    assert!(on.get());
    run(&mut s, 1.0, 0.5);
    click(&mut s, r.center());
    assert!(!on.get());
}

fn dashes(s: &Surface) -> usize {
    s.draw_list()
        .commands
        .iter()
        .filter(|c| {
            matches!(c, veka_graphics::DrawCommand::FillShape { rect, .. }
                if (rect.width() - 10.0).abs() < 0.01 && (rect.height() - 2.0).abs() < 0.01)
        })
        .count()
}

#[test]
fn toggle_mixte_montre_un_tiret_et_bascule_au_clic() {
    let (cell, v) = with_states(
        || (State::new(false), State::new(true)),
        |(on, mixed)| VStack![Toggle("Sélection", on).toggle_mixed(mixed.get())].padding(20),
    );
    let mut s = surface(v);
    let (on, mixed) = cell.get().unwrap();
    assert_eq!(dashes(&s), 1, "le tiret du milieu");
    let r = s.rects_of("Toggle")[0];
    // A click gives the opposite of the bound value, as usual.
    click(&mut s, r.center());
    assert!(on.get());
    // The host removes the mixed state: no more dash.
    mixed.set(false);
    run(&mut s, 1.0, 0.5);
    assert_eq!(dashes(&s), 0);
    click(&mut s, r.center());
    assert!(!on.get());
}

#[test]
fn slider_suit_le_glisser_avec_pas() {
    let (cell, v) = with_states(
        || State::new(0.0f64),
        |x| Slider(x, 0.0..=100.0).step(10.0).padding(20),
    );
    let mut s = surface(v);
    let x = cell.get().unwrap();
    let r = s.rects_of("Slider")[0];
    assert!((r.width() - 280.0).abs() < 0.5 && r.height() == 22.0, "{r:?}");
    // Au milieu : 50.
    down(&mut s, r.center());
    s.frame();
    assert_eq!(x.get(), 50.0);
    // Dragged all the way to the right (and beyond): 100, on the step.
    s.handle(InputEvent::PointerMoved {
        position: Point::new(r.max_x() + 40.0, r.center().y),
    });
    s.frame();
    assert_eq!(x.get(), 100.0);
    s.handle(InputEvent::PointerMoved {
        position: Point::new(r.x() + 10.0 + 0.33 * (r.width() - 20.0), r.center().y),
    });
    up(
        &mut s,
        Point::new(r.x() + 10.0 + 0.33 * (r.width() - 20.0), r.center().y),
    );
    s.frame();
    assert_eq!(x.get(), 30.0);
}

#[test]
fn stepper_borne_et_repete() {
    let (cell, v) = with_states(
        || State::new(9i64),
        |n| VStack![Stepper(format!("Quantité : {}", n.get()), n, 0..=10)].padding(20),
    );
    let mut s = surface(v);
    let n = cell.get().unwrap();
    let r = s.rects_of("Stepper")[0];
    let plus = Point::new(r.max_x() - 14.0, r.center().y);
    let moins = Point::new(r.max_x() - 42.0, r.center().y);
    click(&mut s, plus);
    assert_eq!(n.get(), 10);
    click(&mut s, plus);
    assert_eq!(n.get(), 10, "borné à 10");
    assert!(s.texts().contains(&"Quantité : 10".to_string()));
    // Holding − down: the step repeats.
    s.set_now(Instant::from_nanos(2_000_000_000));
    down(&mut s, moins);
    run(&mut s, 2.0, 1.0);
    up(&mut s, moins);
    s.frame();
    assert!(n.get() <= 3, "{}", n.get());
}

#[test]
fn picker_segmente_choisit_au_clic() {
    let (cell, v) = with_states(
        || State::new("M"),
        |t| {
            VStack![Picker(
                "Taille",
                t,
                [("S", "Petit"), ("M", "Moyen"), ("L", "Grand")]
            )]
            .padding(20)
        },
    );
    let mut s = surface(v);
    let t = cell.get().unwrap();
    for l in ["Taille", "Petit", "Moyen", "Grand"] {
        assert!(s.texts().contains(&l.to_string()), "{l}");
    }
    let texts = s.rects_of("Text");
    // The label on the left, the segments on the right, of the same width.
    let (petit, grand) = (texts[1], texts[3]);
    click(&mut s, grand.center());
    assert_eq!(t.get(), "L");
    run(&mut s, 1.0, 0.5);
    click(&mut s, petit.center());
    assert_eq!(t.get(), "S");
}

#[test]
fn divider_suit_l_axe_de_sa_pile() {
    let mut s = surface(component(|| {
        VStack![spacing: 0;
            Text("Haut"),
            Divider(),
            HStack![spacing: 0; Text("Gauche"), Divider(), Text("Droite")],
        ]
        .frame(300, 200)
    }));
    let d = s.rects_of("Divider");
    assert_eq!(d.len(), 2);
    // Horizontal in the VStack: the whole width, 1 point high.
    assert_eq!(d[0].height(), 1.0);
    assert!(d[0].width() >= 100.0, "{:?}", d[0]);
    // Vertical in the HStack: 1 point wide, its whole height.
    assert_eq!(d[1].width(), 1.0);
    assert!(d[1].height() > 10.0, "{:?}", d[1]);
    s.frame();
}

#[test]
fn picker_en_menu_s_ouvre_au_dessus_et_se_ferme() {
    let (cell, v) = with_states(
        || State::new(1i64),
        |t| {
            VStack![spacing: 12;
            Picker("Taille", t, [(0, "Petit"), (1, "Moyen"), (2, "Grand")]).picker_style(PickerStyle::Menu),
            Button("Dessous", || {}),
        ]
        .padding(20)
        },
    );
    let mut s = surface(v);
    let t = cell.get().unwrap();
    let picker = s.rects_of("Picker")[0];
    let bouton = Point::new(picker.max_x() - 20.0, picker.center().y);
    assert_eq!(s.rects_of("Menu")[0].width(), 0.0, "fermé");
    // Closed: the label, the current choice and the chevron, without the other choices over them. Abstract
    // Waves draws the chevron (a path, not a glyph).
    assert_eq!(glyph_runs(&s), 3, "Taille, Moyen et le bouton");
    click(&mut s, bouton);
    let menu = s.rects_of("Menu")[0];
    // The menu opens over its button: the line of the current choice is where the button shows it.
    let items = s.rects_of("MenuItem");
    assert!(
        menu.width() > 0.0 && (items[1].center().y - picker.center().y).abs() < 0.5,
        "{menu:?} sur {picker:?}"
    );
    assert_eq!(items.len(), 3);
    // The menu comes in front of the button below: a click on it chooses "Grand".
    click(&mut s, items[2].center());
    assert_eq!(t.get(), 2);
    assert_eq!(s.rects_of("Menu")[0].width(), 0.0, "refermé");
    // Keyboard: ↑ then Return chooses "Moyen".
    click(&mut s, bouton);
    for k in [KeyEquivalent::ArrowUp, KeyEquivalent::Enter] {
        s.handle(InputEvent::Key {
            key: k,
            modifiers: Modifiers::NONE,
            pressed: true,
            repeat: false,
        });
        s.frame();
    }
    assert_eq!(t.get(), 1);
    // A click outside closes without choosing.
    click(&mut s, bouton);
    click(&mut s, Point::new(5.0, 390.0));
    assert_eq!(s.rects_of("Menu")[0].width(), 0.0);
    assert_eq!(t.get(), 1);
    // Échap aussi.
    click(&mut s, bouton);
    s.handle(InputEvent::Key {
        key: KeyEquivalent::Escape,
        modifiers: Modifiers::NONE,
        pressed: true,
        repeat: false,
    });
    s.frame();
    assert_eq!(s.rects_of("Menu")[0].width(), 0.0);
}

fn drag(s: &mut Surface, from: Point, to: Point) {
    s.handle(InputEvent::PointerMoved { position: from });
    down(s, from);
    let steps = 8;
    for i in 1..=steps {
        let k = i as f32 / steps as f32;
        s.handle(InputEvent::PointerMoved {
            position: Point::new(from.x + (to.x - from.x) * k, from.y + (to.y - from.y) * k),
        });
    }
    s.frame();
}

#[test]
fn toggle_knob_is_dragged_and_lands_on_the_nearer_side() {
    for style in [ControlStyle::AbstractWaves, ControlStyle::Classic] {
        let (cell, v) = with_states(
            || State::new(false),
            move |on| VStack![Toggle("Wi-Fi", on)].padding(20).control_style(style),
        );
        let mut s = surface(v);
        let on = cell.get().unwrap();
        let r = s.rects_of("Toggle")[0];
        // The knob on the left (off), dragged most of the way right: on.
        let knob = Point::new(r.max_x() - 30.0, r.center().y);
        drag(&mut s, knob, Point::new(knob.x + 14.0, knob.y));
        up(&mut s, Point::new(knob.x + 14.0, knob.y));
        assert!(on.get(), "{style:?}");
        run(&mut s, 1.0, 0.5);
        // Dragged a little to the left only: stays on.
        let knob = Point::new(r.max_x() - 12.0, r.center().y);
        drag(&mut s, knob, Point::new(knob.x - 5.0, knob.y));
        up(&mut s, Point::new(knob.x - 5.0, knob.y));
        assert!(on.get(), "a short drag back keeps it on ({style:?})");
        run(&mut s, 2.0, 0.5);
        // Dragged past the middle and beyond the control: off.
        drag(&mut s, knob, Point::new(knob.x - 80.0, knob.y + 30.0));
        up(&mut s, Point::new(knob.x - 80.0, knob.y + 30.0));
        assert!(!on.get(), "{style:?}");
    }
}

#[test]
fn segmented_selection_is_dragged_to_the_nearest_segment() {
    for style in [ControlStyle::AbstractWaves, ControlStyle::Classic] {
        let (cell, v) = with_states(
            || State::new("S"),
            move |t| {
                VStack![Picker(
                    "Size",
                    t,
                    [("S", "Small"), ("M", "Medium"), ("L", "Large")]
                )]
                .padding(20)
                .control_style(style)
            },
        );
        let mut s = surface(v);
        let t = cell.get().unwrap();
        let texts = s.rects_of("Text");
        let (small, medium, large) = (texts[1], texts[2], texts[3]);
        // The selection (Small) is dragged near Large, released there.
        drag(
            &mut s,
            small.center(),
            Point::new(large.center().x - 6.0, small.center().y + 12.0),
        );
        assert_eq!(t.get(), "S", "chosen only when released");
        up(
            &mut s,
            Point::new(large.center().x - 6.0, small.center().y + 12.0),
        );
        assert_eq!(t.get(), "L", "{style:?}");
        run(&mut s, 1.0, 0.5);
        // A press on another segment that slides to a third chooses the third.
        drag(&mut s, small.center(), medium.center());
        assert_eq!(t.get(), "L", "chosen only when released");
        up(&mut s, medium.center());
        assert_eq!(t.get(), "M", "{style:?}");
    }
}

/// A plain button draws no background, so its margin gives way to a smaller frame: buttons side by side
/// don't take each other's clicks, as `.buttonStyle(.plain)` of SwiftUI has no margin at all.
#[test]
fn plain_buttons_side_by_side_in_small_frames_each_answer_their_own_clicks() {
    let clicked = Rc::new(Cell::new(0));
    let (a, b) = (clicked.clone(), clicked.clone());
    let mut s = surface(HStack![spacing: 0.0;
        ButtonWith(SystemImage("arrow.up"), move || a.set(1))
            .button_style(ButtonStyle::Plain)
            .frame(24.0, 24.0),
        ButtonWith(SystemImage("arrow.down"), move || b.set(2))
            .button_style(ButtonStyle::Plain)
            .frame(24.0, 24.0),
    ]);
    let buttons = s.rects_of("Button");
    for (i, r) in buttons.iter().enumerate() {
        assert_eq!((r.width(), r.height()), (24.0, 24.0), "{buttons:?}");
        for p in [
            r.center(),
            Point::new(r.x() + 1.0, r.center().y),
            Point::new(r.x() + r.width() - 1.0, r.center().y),
        ] {
            clicked.set(0);
            click(&mut s, p);
            assert_eq!(clicked.get(), i + 1, "{p:?} in {r:?}");
        }
    }
}

#[test]
fn a_plain_button_keeps_its_margin_where_there_is_room() {
    let s = surface(Button("Help", || {}).button_style(ButtonStyle::Plain));
    let (button, text) = (s.rects_of("Button")[0], s.rects_of("Text")[0]);
    assert_eq!(button.width(), text.width() + 28.0);
    assert_eq!(button.height(), ControlSize::Regular.height());
}

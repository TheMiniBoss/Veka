//! Panels: `.frame(min/ideal/max)`, `HSplitView`, `VSplitView`, `DisclosureGroup` and `OutlineGroup`.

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

/// Drags from `from` to `to`.
fn drag(s: &mut Surface, from: Point, to: Point) {
    moved(s, from);
    down(s, from);
    moved(s, Point::new((from.x + to.x) * 0.5, (from.y + to.y) * 0.5));
    moved(s, to);
    up(s, to);
    s.frame();
}

/// A panel that fills its place, with bounds.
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
fn a_flexible_frame_bounds_and_fills() {
    // `maxWidth: .infinity`: all the room proposed.
    let s = surface(
        VStack![Text("x").frame_flex(Flex::new().max(f32::INFINITY), Flex::new())],
        300.0,
        100.0,
    );
    assert!((s.rects_of("frame")[0].width() - 300.0).abs() < 0.5);
    // A minimum: never under it, even when the content is smaller.
    let s = surface(
        VStack![Text("x").frame_flex(Flex::new().min(120), Flex::new())],
        300.0,
        100.0,
    );
    assert!((s.rects_of("frame")[0].width() - 120.0).abs() < 0.5);
    // A maximum: never above it.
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
fn hsplit_shares_the_space_and_respects_the_bounds() {
    let s = surface(
        HSplitView![
            pane(Flex::new().min(100).ideal(200).max(300)),
            pane(Flex::new().min(100))
        ],
        600.0,
        200.0,
    );
    let w = widths(&s);
    // The first one keeps its ideal size, the second takes the rest (minus the thin line).
    assert!((w[0] - 200.0).abs() < 1.0, "{w:?}");
    assert!((w[1] - 399.0).abs() < 1.0, "{w:?}");
    assert_eq!(s.rects_of("HSplitView").len(), 1);
    assert!(heights(&s).iter().all(|h| (h - 200.0).abs() < 0.5));
}

#[test]
fn hsplit_the_handle_drags_and_the_bounds_hold() {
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
    // Past the maximum of the first panel.
    drag(&mut s, Point::new(250.5, 100.0), Point::new(500.0, 100.0));
    let w = widths(&s);
    assert!((w[0] - 300.0).abs() < 1.0, "{w:?}");
    // Under its minimum.
    drag(&mut s, Point::new(300.5, 100.0), Point::new(10.0, 100.0));
    let w = widths(&s);
    assert!((w[0] - 100.0).abs() < 1.0, "{w:?}");
}

#[test]
fn hsplit_keeps_the_proportions_when_the_window_changes() {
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
fn hsplit_the_sidebar_keeps_its_width_when_the_window_grows() {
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
    // And when it shrinks: the panel without a limit gives the room back, down to its minimum.
    s.resize(Size::new(250.0, 200.0), 1.0);
    s.frame();
    let w = widths(&s);
    assert!(
        (w[1] - 100.0).abs() < 1.0 && w[0] < 200.0 && w[0] >= 100.0 - 0.5,
        "{w:?}"
    );
}

#[test]
fn hsplit_finds_its_sizes_again_after_a_window_too_small() {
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
    // Under the sum of the minimums, then large again: nothing stayed squashed.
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
fn the_content_of_a_panel_stays_clickable() {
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
fn vsplit_stacks_and_drags() {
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
fn disclosure_group_folds_and_unfolds() {
    let mut s = surface(
        VStack![DisclosureGroup("Fichiers", vec![Text("a.vk"), Text("b.vk")])].padding(10),
        300.0,
        300.0,
    );
    assert_eq!(s.texts(), vec!["Fichiers"]);
    let header = s.rects_of("Text")[0].center();
    click(&mut s, header);
    assert_eq!(s.texts(), vec!["Fichiers", "a.vk", "b.vk"]);
    // The block is centered in the window: the header moved.
    let header = s.rects_of("Text")[0].center();
    click(&mut s, header);
    assert_eq!(s.texts(), vec!["Fichiers"]);
}

#[test]
fn disclosure_group_bound_to_a_state() {
    let cell: Rc<Cell<Option<State<bool>>>> = Rc::new(Cell::new(None));
    let c = cell.clone();
    let v = component(move || {
        let open = State::new(true);
        c.set(Some(open));
        VStack![DisclosureGroup("Dossier", vec![Text("dedans")]).is_expanded(open)]
    });
    let mut s = surface(v, 300.0, 300.0);
    let open = cell.get().unwrap();
    assert_eq!(s.texts(), vec!["Dossier", "dedans"]);
    let p = s.rects_of("Text")[0].center();
    click(&mut s, p);
    assert!(!open.get());
    assert_eq!(s.texts(), vec!["Dossier"]);
    open.set(true);
    s.frame();
    assert_eq!(s.texts(), vec!["Dossier", "dedans"]);
}

#[derive(Clone)]
struct Node {
    nom: &'static str,
    enfants: Vec<Node>,
}

fn outline_data() -> Vec<Node> {
    let n = |nom, enfants| Node { nom, enfants };
    vec![
        n(
            "src",
            vec![n("main.vk", vec![]), n("util", vec![n("fs.vk", vec![])])],
        ),
        n("LISEZMOI", vec![]),
    ]
}

#[test]
fn outline_group_unfolds_node_by_node() {
    let mut s = surface(
        OutlineGroup(
            outline_data(),
            |n: &Node| n.enfants.clone(),
            |n: &Node| Text(n.nom),
        ),
        300.0,
        300.0,
    );
    assert_eq!(s.texts(), vec!["src", "LISEZMOI"]);
    // The chevron of `src`.
    let chevron = s.rects_of("SystemImage")[0].center();
    click(&mut s, chevron);
    assert_eq!(s.texts(), vec!["src", "main.vk", "util", "LISEZMOI"]);
    // `util` is the second visible chevron (the first is that of `src`, turned).
    let util = s.rects_of("SystemImage")[1].center();
    click(&mut s, util);
    assert!(s.texts().contains(&"fs.vk".to_string()));
    // Folding `src` hides all its content, `fs.vk` included.
    click(&mut s, chevron);
    assert_eq!(s.texts(), vec!["src", "LISEZMOI"]);
}

#[test]
fn outline_group_remembers_the_state_by_identity() {
    // The order of the roots depends on a state: with an identity by name, "src" stays unfolded when it
    // changes place (with the place as its identity, the other root would open).
    let flip: Rc<Cell<Option<State<bool>>>> = Rc::new(Cell::new(None));
    let f = flip.clone();
    let v = component(move || {
        let reversed = State::new(false);
        f.set(Some(reversed));
        let mut tree = outline_data();
        tree.push(Node {
            nom: "docs",
            enfants: vec![Node {
                nom: "guide.md",
                enfants: vec![],
            }],
        });
        if reversed.get() {
            tree.reverse();
        }
        OutlineGroup(tree, |n: &Node| n.enfants.clone(), |n: &Node| Text(n.nom))
            .id(|n: &Node| Some(Key::from(n.nom)))
    });
    let mut s = surface(v, 300.0, 300.0);
    // Unfolds "src" (the first root).
    let p = s.rects_of("SystemImage")[0].center();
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
fn outline_group_expanded_unfolds_everything_at_first() {
    let s = surface(
        OutlineGroup(
            outline_data(),
            |n: &Node| n.enfants.clone(),
            |n: &Node| Text(n.nom),
        )
        .expanded(true),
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

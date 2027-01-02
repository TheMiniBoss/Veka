//! `.alert` and `.confirmation_dialog`: buttons with a role, Enter and Escape.

use std::cell::RefCell;
use std::rc::Rc;

use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

type Log = Rc<RefCell<Vec<&'static str>>>;

fn surface(view: impl View + 'static) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(600.0, 500.0), 1.0);
    s.frame();
    s
}

fn click(s: &mut Surface, p: Point) {
    s.handle(InputEvent::PointerDown {
        position: p,
        button: PointerButton::Primary,
    });
    s.handle(InputEvent::PointerUp {
        position: p,
        button: PointerButton::Primary,
    });
    for _ in 0..40 {
        s.frame();
    }
}

fn press(s: &mut Surface, key: KeyEquivalent) {
    for pressed in [true, false] {
        s.handle(InputEvent::Key {
            key,
            modifiers: Modifiers::NONE,
            pressed,
            repeat: false,
        });
    }
    for _ in 0..40 {
        s.frame();
    }
}

fn button(s: &Surface, title: &str) -> Point {
    let texts = s.texts();
    let i = texts
        .iter()
        .position(|t| t == title)
        .unwrap_or_else(|| panic!("{title} in {texts:?}"));
    s.rects_of("Text")[i].center()
}

/// A button that opens an alert; `open` is shared to set it from the test.
fn scene(log: Log, open: Rc<RefCell<Option<State<bool>>>>, confirm: bool) -> impl View {
    component(move || {
        let asking = State::new(false);
        *open.borrow_mut() = Some(asking);
        let (l1, l2) = (log.clone(), log.clone());
        let actions = vec![
            AlertAction::cancel("Cancel"),
            AlertAction::destructive("Delete", move || l1.borrow_mut().push("delete")),
            AlertAction::new("Keep", move || l2.borrow_mut().push("keep")),
        ];
        let b = Button("Open", move || asking.set(true));
        if confirm {
            b.confirmation_dialog("Delete?", true, asking, actions, Some("Cannot be undone."))
        } else {
            b.alert("Delete?", asking, actions, Some("Cannot be undone."))
        }
    })
}

#[test]
fn un_bouton_ferme_l_alerte_puis_lance_son_action() {
    let log: Log = Rc::default();
    let open = Rc::default();
    let mut s = surface(scene(log.clone(), open, false));
    // Closed: Enter does nothing.
    press(&mut s, KeyEquivalent::Enter);
    assert!(log.borrow().is_empty());
    let at = button(&s, "Open");
    click(&mut s, at);
    assert!(s.texts().contains(&"Cannot be undone.".to_owned()));
    let at = button(&s, "Delete");
    click(&mut s, at);
    assert_eq!(*log.borrow(), vec!["delete"]);
    assert_eq!(s.rects_of("Sheet")[0].width(), 0.0, "closed");
}

#[test]
fn entree_lance_le_bouton_par_defaut_et_echap_annule() {
    let log: Log = Rc::default();
    let open: Rc<RefCell<Option<State<bool>>>> = Rc::default();
    let mut s = surface(scene(log.clone(), open.clone(), false));
    let state = || open.borrow().unwrap();
    state().set(true);
    s.frame();
    press(&mut s, KeyEquivalent::Enter);
    assert_eq!(*log.borrow(), vec!["keep"], "the first button without a role");
    assert!(!state().get());
    state().set(true);
    s.frame();
    press(&mut s, KeyEquivalent::Escape);
    assert_eq!(*log.borrow(), vec!["keep"]);
    assert!(!state().get());
}

#[test]
fn le_dialogue_de_confirmation_met_annuler_en_dernier() {
    let log: Log = Rc::default();
    let open: Rc<RefCell<Option<State<bool>>>> = Rc::default();
    let mut s = surface(scene(log, open.clone(), true));
    open.borrow().unwrap().set(true);
    s.frame();
    let (d, k, c) = (button(&s, "Delete"), button(&s, "Keep"), button(&s, "Cancel"));
    assert!(d.y < k.y && k.y < c.y, "{d:?} {k:?} {c:?}");
    assert!((d.x - c.x).abs() < 1.0);
}

#[test]
fn une_alerte_sans_bouton_a_un_ok() {
    let s = surface(component(|| {
        let shown = State::new(true);
        Text("Behind").alert("Saved", shown, vec![], None)
    }));
    assert!(s.texts().contains(&"OK".to_owned()));
    assert!(s.texts().contains(&"Saved".to_owned()));
}

/// Two buttons, given in the « wrong » order: the Veka order puts Cancel on the left and the main
/// action on the right, on every platform, and Enter chooses the main action.
#[test]
fn deux_boutons_suivent_l_ordre_veka() {
    let log: Log = Rc::default();
    let open: Rc<RefCell<Option<State<bool>>>> = Rc::default();
    let (l, o) = (log.clone(), open.clone());
    let mut s = surface(component(move || {
        let asking = State::new(false);
        *o.borrow_mut() = Some(asking);
        let l = l.clone();
        let actions = vec![
            AlertAction::primary("Save", move || l.borrow_mut().push("save")),
            AlertAction::cancel("Cancel"),
        ];
        Text("x").alert("Save changes?", asking, actions, None)
    }));
    open.borrow().unwrap().set(true);
    s.frame();
    let (save, cancel) = (button(&s, "Save"), button(&s, "Cancel"));
    assert!(cancel.x < save.x, "{cancel:?} {save:?}");
    assert!((cancel.y - save.y).abs() < 1.0);
    press(&mut s, KeyEquivalent::Enter);
    assert_eq!(*log.borrow(), vec!["save"]);
}

#[test]
fn action_row_range_les_boutons_et_les_pousse_a_droite() {
    let s = surface(component(|| {
        VStack![
            ActionRow(vec![
                Button("Save", || {}).role(ButtonRole::Primary),
                Button("Delete", || {}).role(ButtonRole::Destructive),
                Button("Cancel", || {}).role(ButtonRole::Cancel),
                Button("Help", || {}),
            ]),
            Spacer(),
        ]
    }));
    let xs: Vec<f32> = ["Cancel", "Help", "Delete", "Save"]
        .iter()
        .map(|t| button(&s, t).x)
        .collect();
    assert!(xs.windows(2).all(|w| w[0] < w[1]), "{xs:?}");
    assert!(xs[3] > 450.0, "trailing: {xs:?}");
}

#[test]
fn content_unavailable_et_inspector() {
    let open: Rc<RefCell<Option<State<bool>>>> = Rc::default();
    let o = open.clone();
    let mut s = surface(component(move || {
        let shown = State::new(false);
        *o.borrow_mut() = Some(shown);
        ContentUnavailableView::search("veka")
            .into_element()
            .inspector(shown, Text("Details"))
    }));
    assert!(
        s.texts().iter().any(|t| t.contains("No Results for")),
        "{:?}",
        s.texts()
    );
    assert!(!s.texts().contains(&"Details".to_owned()));
    open.borrow().unwrap().set(true);
    s.frame();
    let details = button(&s, "Details");
    assert!(details.x > 600.0 - INSPECTOR_WIDTH, "{details:?}");
}

/// Seen on a real Mac, in a document's window of 480×352: the alert's title touched the top of its panel.
#[test]
fn a_tall_alert_keeps_its_padding_in_a_small_window() {
    let shown = Bind::new(|| true, |_| {});
    let title = "Do you want to save the changes made to the document “Untitled”?";
    let view = Text("x").alert(
        title,
        shown,
        vec![
            AlertAction::primary("Save", || {}),
            AlertAction::destructive("Don't Save", || {}),
            AlertAction::cancel("Cancel"),
        ],
        Some("Your changes will be lost if you don't save them."),
    );
    let mut s = Surface::new(view);
    s.resize(Size::new(480.0, 352.0), 1.0);
    for i in 1..=120 {
        s.frame_at(veka_foundation::Instant::from_nanos(i * 16_000_000));
    }
    let i = s.texts().iter().position(|t| t == title).expect("the title");
    let text_top = s.rects_of("Text")[i].y();
    // The panel: the widest of the rounded rectangles that are 280 points wide.
    let panel = s
        .draw_list()
        .commands
        .iter()
        .filter_map(|c| match c {
            veka_graphics::DrawCommand::FillShape { rect, .. } if rect.width() == 280.0 => {
                Some(rect.to_owned())
            }
            _ => None,
        })
        .next_back()
        .unwrap_or_else(|| panic!("the panel:\n{}", s.draw_list()));
    assert!((text_top - panel.y() - 20.0).abs() < 0.5, "{text_top} {panel:?}");
    assert!(panel.y() >= 12.0 && panel.max_y() <= 340.0, "{panel:?}");
}

/// A button turns into the sheet it opens, but an alert asks about it: the button stays drawn.
#[test]
fn a_button_stays_behind_its_alert() {
    let drawn = |alert: bool| {
        let mut s = surface(component(move || {
            let shown = State::new(true);
            let button = Button("Behind", || {});
            let button = if alert {
                button.alert("Delete?", shown, vec![], None)
            } else {
                button.sheet(shown, Text("Sheet").frame(280, 100))
            };
            VStack![button, Spacer()]
        }));
        for i in 1..120 {
            s.frame_at(veka_foundation::Instant::from_nanos(i * 16_666_667));
        }
        let i = s.texts().iter().position(|t| t == "Behind").unwrap();
        let place = s.rects_of("Text")[i];
        let list = s.draw_list();
        list.commands.iter().any(|c| {
            let veka_graphics::DrawCommand::Glyphs(run) = c else {
                return false;
            };
            list.glyphs[run.glyphs.start as usize..run.glyphs.end as usize]
                .iter()
                .any(|g| place.contains(Point::new(g.x, g.y)))
        })
    };
    assert!(drawn(true));
    assert!(!drawn(false));
}

/// The title of a button never wraps while there is a way not to: the buttons share the width by what they need,
/// then go one under the other, the main one first.
#[test]
fn the_buttons_of_an_alert_keep_their_titles_on_one_line() {
    let places = |cancel: &'static str, delete: &'static str| {
        let mut s = surface(component(move || {
            Text("page").alert(
                "Delete?",
                State::new(true),
                vec![
                    AlertAction::destructive(delete, || {}),
                    AlertAction::cancel(cancel),
                ],
                None,
            )
        }));
        for _ in 0..40 {
            s.frame();
        }
        let line = s.rects_of("Text")[s.texts().iter().position(|t| t == "Delete?").unwrap()].height();
        let rect = |t: &str| s.rects_of("Text")[s.texts().iter().position(|x| x == t).unwrap()];
        let (c, d) = (rect(cancel), rect(delete));
        assert!(c.height() < 1.5 * line && d.height() < 1.5 * line, "{c:?} {d:?}");
        (c, d)
    };
    let (c, d) = places("No", "Yes");
    assert_eq!(c.y(), d.y());
    let (c, d) = places("Annuler", "Tout supprimer");
    assert_eq!(c.y(), d.y());
    assert!(c.max_x() < d.x());
    let (c, d) = places("Annuler", "Supprimer le fichier");
    assert!(d.max_y() < c.y());
}

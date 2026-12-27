//! The tree given to screen readers (AccessKit): the roles each view says without code, the modifiers that
//! change them, and what a screen reader asks (click, increment, set a text, named actions).

use std::cell::Cell;
use std::rc::Rc;

use veka_ui::access::accesskit::{Action, ActionData, ActionRequest, Node, NodeId, Role, Toggled, TreeId};
use veka_ui::prelude::*;

fn surface(view: impl View) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(500.0, 400.0), 1.0);
    s.frame();
    s
}

fn nodes(s: &Surface) -> Vec<(NodeId, Node)> {
    s.accessibility_update().nodes
}

/// The node named `name` (its label, or the value of a text).
fn find(s: &Surface, name: &str) -> (NodeId, Node) {
    nodes(s)
        .into_iter()
        .find(|(_, n)| n.label() == Some(name) || (n.role() == Role::Label && n.value() == Some(name)))
        .unwrap_or_else(|| {
            let all: Vec<_> = nodes(s)
                .iter()
                .map(|(_, n)| format!("{:?} {:?} {:?}", n.role(), n.label(), n.value()))
                .collect();
            panic!("{name} in {all:?}")
        })
}

fn ask(s: &mut Surface, id: NodeId, action: Action, data: Option<ActionData>) {
    s.perform_accessibility_action(ActionRequest {
        action,
        target_tree: TreeId::ROOT,
        target_node: id,
        data,
    });
    s.frame();
}

#[test]
fn every_view_says_what_it_is() {
    let s = surface(component(|| {
        let on = State::new(true);
        let volume = State::new(0.5);
        let name = State::new(String::from("Ada"));
        VStack![
            Text("Settings"),
            Button("Save", || {}),
            Toggle("Wi-Fi", on),
            Slider(volume, 0.0..=1.0),
            TextField("Name", name),
        ]
    }));
    let u = s.accessibility_update();
    let root = u.tree.as_ref().unwrap().root;
    assert_eq!(u.focus, root);
    let (_, text) = find(&s, "Settings");
    assert_eq!(text.role(), Role::Label);
    let (_, save) = find(&s, "Save");
    assert_eq!(save.role(), Role::Button);
    assert!(save.supports_action(Action::Click));
    let (_, wifi) = find(&s, "Wi-Fi");
    assert_eq!(wifi.role(), Role::Switch);
    assert_eq!(wifi.toggled(), Some(Toggled::True));
    let slider = nodes(&s)
        .into_iter()
        .find(|(_, n)| n.role() == Role::Slider)
        .unwrap()
        .1;
    assert_eq!(slider.numeric_value(), Some(0.5));
    assert_eq!(slider.max_numeric_value(), Some(1.0));
    let field = nodes(&s)
        .into_iter()
        .find(|(_, n)| n.role() == Role::TextInput)
        .unwrap()
        .1;
    assert_eq!(field.value(), Some("Ada"));
    assert_eq!(field.placeholder(), Some("Name"));
    // The button's text is its label, not an element of its own.
    assert_eq!(
        nodes(&s)
            .iter()
            .filter(|(_, n)| n.value() == Some("Save"))
            .count(),
        0
    );
}

#[test]
fn modifiers_change_what_is_said() {
    let s = surface(VStack![
        Text("Inbox").accessibility_add_traits(AccessibilityTraits::IS_HEADER),
        ButtonWith(SystemImage("trash"), || {})
            .accessibility_label("Delete")
            .accessibility_hint("Moves the mail to the Trash")
            .accessibility_identifier("delete"),
        Text("decoration").accessibility_hidden(true),
        HStack![Text("Ada"), Text("10:30")].accessibility_element(AccessibilityChildBehavior::Combine),
        Text("42")
            .accessibility_value("42 messages")
            .accessibility_label("Unread"),
    ]);
    let (_, inbox) = find(&s, "Inbox");
    assert_eq!(inbox.role(), Role::Heading);
    let (_, delete) = find(&s, "Delete");
    assert_eq!(delete.role(), Role::Button);
    assert_eq!(delete.description(), Some("Moves the mail to the Trash"));
    assert_eq!(delete.author_id(), Some("delete"));
    assert!(!nodes(&s).iter().any(|(_, n)| n.value() == Some("decoration")));
    let (_, row) = find(&s, "Ada 10:30");
    assert_eq!(row.children().len(), 0);
    let unread = nodes(&s)
        .into_iter()
        .find(|(_, n)| n.value() == Some("Unread, 42 messages"))
        .unwrap()
        .1;
    assert_eq!(unread.role(), Role::Label);
    // Images without a label are decorations.
    assert!(!nodes(&s).iter().any(|(_, n)| n.role() == Role::Image));
}

#[test]
fn a_screen_reader_uses_the_controls() {
    let clicks = Rc::new(Cell::new(0));
    let c = clicks.clone();
    type Values = Option<(State<f64>, State<String>)>;
    let values: Rc<Cell<Values>> = Rc::default();
    let v = values.clone();
    let deleted = Rc::new(Cell::new(false));
    let d = deleted.clone();
    let mut s = surface(component(move || {
        let volume = State::new(0.5);
        let name = State::new(String::new());
        v.set(Some((volume, name)));
        let c = c.clone();
        let d = d.clone();
        VStack![
            Button("Save", move || c.set(c.get() + 1)),
            Slider(volume, 0.0..=1.0),
            TextField("Name", name),
            Text("Mail").accessibility_action("Delete", move || d.set(true)),
        ]
    }));
    let (save, _) = find(&s, "Save");
    ask(&mut s, save, Action::Click, None);
    assert_eq!(clicks.get(), 1);
    let (slider, _) = nodes(&s)
        .into_iter()
        .find(|(_, n)| n.role() == Role::Slider)
        .unwrap();
    ask(&mut s, slider, Action::Increment, None);
    let (volume, name) = values.get().unwrap();
    assert!((volume.get() - 0.6).abs() < 1e-9, "{}", volume.get());
    let (field, _) = nodes(&s)
        .into_iter()
        .find(|(_, n)| n.role() == Role::TextInput)
        .unwrap();
    ask(
        &mut s,
        field,
        Action::SetValue,
        Some(ActionData::Value("Grace".into())),
    );
    assert_eq!(name.get(), "Grace");
    ask(&mut s, field, Action::Focus, None);
    assert_eq!(s.accessibility_update().focus, field);
    let (mail, node) = find(&s, "Mail");
    assert_eq!(node.custom_actions()[0].description, "Delete");
    ask(
        &mut s,
        mail,
        Action::CustomAction,
        Some(ActionData::CustomAction(0)),
    );
    assert!(deleted.get());
}

#[test]
fn sort_priority_orders_the_children() {
    let s = surface(VStack![
        Text("Second"),
        Text("First").accessibility_sort_priority(1.0),
    ]);
    let u = s.accessibility_update();
    let root = u.tree.as_ref().unwrap().root;
    let root = &u.nodes.iter().find(|(id, _)| *id == root).unwrap().1;
    let first = root.children()[0];
    let n = &u.nodes.iter().find(|(id, _)| *id == first).unwrap().1;
    assert_eq!(n.value(), Some("First"));
}

/// A whole window makes a tree AccessKit takes (every node is the root or a child of another), and the
/// next update applies over it.
#[test]
fn the_tree_is_valid_for_accesskit() {
    let mut s = surface(component(|| {
        let open = State::new(true);
        let items = State::new(vec![1, 2, 3]);
        let page = State::new(1i64);
        VStack![
            List![ForEach(items.get(), |&i| Text(format!("Row {i}")).id(i as i64))],
            Stepper("Page", page, 1..=10),
            ProgressView(),
            Link("Site", "https://veka.dev"),
            Button("Open", move || open.set(true)),
        ]
        .sheet(open, VStack![Text("Sheet"), Button("Close", || {})])
    }));
    let tree = accesskit_consumer::Tree::new(s.accessibility_update(), true);
    assert!(tree.state().root().children().count() > 0);
    let (_, sheet) = find(&s, "Sheet");
    assert_eq!(sheet.role(), Role::Label);
    s.frame();
    let mut tree = tree;
    tree.update_and_process_changes(s.accessibility_update(), &mut NoChanges);
}

struct NoChanges;

impl accesskit_consumer::TreeChangeHandler for NoChanges {
    fn node_added(&mut self, _: &accesskit_consumer::NodeRef) {}
    fn node_updated(&mut self, _: &accesskit_consumer::NodeRef, _: &accesskit_consumer::NodeRef) {}
    fn focus_moved(
        &mut self,
        _: Option<&accesskit_consumer::NodeRef>,
        _: Option<&accesskit_consumer::NodeRef>,
    ) {
    }
    fn node_removed(&mut self, _: &accesskit_consumer::NodeRef) {}
}

/// The Rust example of the site's guide.
#[test]
fn the_example_of_the_guide() {
    use veka_ui::access::accesskit::Role;
    fn avis() -> impl View {
        component(|| {
            let etoiles = State::new(3);
            VStack![spacing: 12;
                Text("Votre avis").accessibility_add_traits(AccessibilityTraits::IS_HEADER),
                Text(format!("{} étoiles", etoiles.get()))
                    .accessibility_label("Note")
                    .accessibility_value(format!("{} sur 5", etoiles.get()))
                    .accessibility_adjustable_action(move |sens| match sens {
                        AccessibilityAdjustmentDirection::Increment => etoiles.set((etoiles.get() + 1).min(5)),
                        AccessibilityAdjustmentDirection::Decrement => etoiles.set((etoiles.get() - 1).max(0)),
                    }),
                Button("×", move || etoiles.set(0)).accessibility_label("Effacer la note"),
            ]
            .padding(16)
        })
    }
    let mut s = Surface::new(avis());
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    let nodes = s.accessibility_update().nodes;
    assert!(
        nodes
            .iter()
            .any(|(_, n)| n.role() == Role::Heading && n.value() == Some("Votre avis")),
        "{nodes:?}"
    );
    assert!(
        nodes
            .iter()
            .any(|(_, n)| n.role() == Role::Button && n.label() == Some("Effacer la note"))
    );
}

/// Seen on a real Mac: the segments were plain texts and the menu picker had no name.
#[test]
fn pickers_say_their_name_and_choice() {
    let mut s = surface(component(|| {
        let shape = State::new(0);
        let color = State::new(1);
        VStack![
            Picker("Shape", shape, [(0, "Circle"), (1, "Square")]).picker_style(PickerStyle::Segmented),
            Picker("Color", color, [(0, "Red"), (1, "Blue")]).picker_style(PickerStyle::Menu),
        ]
    }));
    let (_, group) = find(&s, "Shape");
    assert_eq!(group.role(), Role::RadioGroup);
    let (square, node) = find(&s, "Square");
    assert_eq!(
        (node.role(), node.toggled()),
        (Role::RadioButton, Some(Toggled::False))
    );
    ask(&mut s, square, Action::Click, None);
    assert_eq!(find(&s, "Square").1.toggled(), Some(Toggled::True));
    let (_, menu) = find(&s, "Color");
    assert_eq!((menu.role(), menu.value()), (Role::ComboBox, Some("Blue")));
}

#[test]
fn a_date_field_is_one_field_named_by_its_picker() {
    let s = surface(component(|| {
        let date = State::new(Date::new(2026, 3, 4).unwrap());
        VStack![DatePicker("Birthday", date)].date_picker_style(DatePickerStyle::Field)
    }));
    let (_, field) = find(&s, "Birthday");
    let all: Vec<_> = nodes(&s)
        .iter()
        .map(|(_, n)| format!("{:?} {:?} {:?}", n.role(), n.label(), n.value()))
        .collect();
    assert!(
        nodes(&s).iter().any(|(_, n)| n.role() == Role::DateInput
            && n.label() == Some("Birthday")
            && n.value().is_some()),
        "{field:?} {all:?}"
    );
    assert!(!all.iter().any(|n| n.contains("\"-\"")), "{all:?}");
}

#[test]
fn only_the_variant_that_view_that_fits_shows_is_read_and_focused() {
    let pressed = Rc::new(Cell::new(0));
    let count = pressed.clone();
    let mut s = surface(component(move || {
        let text = State::new(String::new());
        let count = count.clone();
        let button = move || {
            let count = count.clone();
            Button("Import", move || count.set(count.get() + 1))
        };
        ViewThatFits(
            Axis::Horizontal,
            vec![
                HStack![TextField("Search", text).frame(200.0, 30.0), button()].into_element(),
                VStack![TextField("Search", text).frame(200.0, 30.0), button()].into_element(),
            ],
        )
    }));
    let roles = |s: &Surface, role: Role| nodes(s).into_iter().filter(|(_, n)| n.role() == role).count();
    assert_eq!(roles(&s, Role::Button), 1);
    assert_eq!(roles(&s, Role::TextInput), 1);
    // Tab goes round the two controls shown, never to the hidden ones.
    let mut seen = Vec::new();
    for _ in 0..4 {
        for pressed in [true, false] {
            s.handle(veka_ui::InputEvent::Key {
                key: KeyEquivalent::Tab,
                modifiers: Modifiers::NONE,
                pressed,
                repeat: false,
            });
        }
        s.frame();
        let focused = s.focused_rect().unwrap();
        assert!(focused.width() > 0.0, "{focused:?}");
        seen.push(focused);
    }
    assert_eq!(seen[0], seen[2]);
    assert_eq!(seen[1], seen[3]);
}

#[test]
fn a_screen_reader_chooses_a_row_of_a_selectable_list() {
    let page = Rc::new(Cell::new(0));
    let seen = page.clone();
    let mut s = surface(component(move || {
        let chosen = State::new(Some(Key::Int(1)));
        seen.set(i32::from(chosen.with(|c| *c == Some(Key::Int(2)))));
        VStack![
            List![selection: chosen; Text("Projects").id(1), Text("Installs").id(2)],
            List![Text("Plain")],
        ]
    }));
    // The row that holds the text `name`.
    let row = |s: &Surface, name: &str| {
        let (text, _) = find(s, name);
        nodes(s)
            .into_iter()
            .find(|(_, n)| n.role() == Role::ListItem && n.children().contains(&text))
            .expect("a row")
    };
    let (installs, node) = row(&s, "Installs");
    assert!(node.supports_action(Action::Click));
    // A list without a selection has nothing to choose.
    assert!(!row(&s, "Plain").1.supports_action(Action::Click));
    ask(&mut s, installs, Action::Click, None);
    assert_eq!(page.get(), 1, "Installs is chosen");
    assert_eq!(row(&s, "Installs").1.is_selected(), Some(true));
}

/// A picker of symbols, as the tabs of a toolbar: each one is named by its `Label`, the whole segment is its
/// button, wider than high: the selection keeps clear space on both sides of the symbol.
#[test]
fn a_picker_of_symbols_names_its_choices() {
    let mut s = surface(component(|| {
        let mode = State::new(Some(0usize));
        let choices = vec![
            Label("Design", "pencil").help("The canvas"),
            Label("Code", "terminal").help("The text"),
        ];
        VStack![picker_of(String::new(), choices, mode.into()).label_style(LabelStyle::IconOnly)]
    }));
    let (code, node) = find(&s, "Code");
    assert_eq!(
        (node.role(), node.toggled()),
        (Role::RadioButton, Some(Toggled::False))
    );
    let b = node.bounds().unwrap();
    assert_eq!((b.x1 - b.x0, b.y1 - b.y0), (46.0, 32.0));
    ask(&mut s, code, Action::Click, None);
    assert_eq!(find(&s, "Code").1.toggled(), Some(Toggled::True));
}

/// A label given after a shortcut, a size or a tint is the one of the button, not of a group around it that
/// a screen reader would read too.
#[test]
fn a_label_reaches_its_control_through_plain_modifiers() {
    let s = surface(component(|| {
        VStack![
            ButtonWith(SystemImage("trash"), || {})
                .keyboard_shortcut(KeyEquivalent::Delete, Modifiers::COMMAND)
                .padding(4)
                .accessibility_label("Delete"),
            HStack![Text("One"), Text("Two")]
                .padding(4)
                .accessibility_label("Pair"),
        ]
    }));
    let named: Vec<Role> = nodes(&s)
        .iter()
        .filter(|(_, n)| n.label() == Some("Delete"))
        .map(|(_, n)| n.role())
        .collect();
    assert_eq!(named, [Role::Button]);
    // Several views keep a group.
    assert_eq!(find(&s, "Pair").1.role(), Role::GenericContainer);
    assert_eq!(find(&s, "Pair").1.children().len(), 2);
}

/// The buttons that the framework adds have a name, for screen readers and as a tooltip.
#[test]
fn the_sidebar_button_has_a_name() {
    let s = surface(component(|| NavigationSplitView(Text("Sidebar"), Text("Detail"))));
    assert_eq!(find(&s, "Hide Sidebar").1.role(), Role::Button);
    assert!(s.design_check(&[]).is_empty(), "{:?}", s.design_check(&[]));
}

/// `.on_tap` on an element is what a screen reader presses, inside or outside the accessibility modifiers,
/// and whatever is drawn in front.
#[test]
fn a_screen_reader_presses_a_view_with_a_tap() {
    let taps = Rc::new(Cell::new(0));
    let (a, b, c) = (taps.clone(), taps.clone(), taps.clone());
    let mut s = surface(VStack![
        ZStack![
            Capsule()
                .fill(Color::Clear)
                .frame(80, 40)
                .on_tap(move || a.set(a.get() + 1))
                .focusable()
                .accessibility_element(AccessibilityChildBehavior::Ignore)
                .accessibility_label("Night")
                .accessibility_add_traits(AccessibilityTraits::IS_TOGGLE),
            Rectangle().fill(Color::Blue).frame(80, 40).on_tap(|| {}),
        ],
        Text("Show").on_tap(move || b.set(b.get() + 10)),
        Text("Off").on_tap(move || c.set(c.get() + 100)).disabled(true),
        Text("Still"),
    ]);
    for (name, total) in [("Night", 1), ("Show", 11)] {
        let (id, node) = find(&s, name);
        assert!(node.supports_action(Action::Click), "{name}");
        ask(&mut s, id, Action::Click, None);
        assert_eq!(taps.get(), total, "{name}");
    }
    for name in ["Off", "Still"] {
        let (id, node) = find(&s, name);
        assert!(!node.supports_action(Action::Click), "{name}");
        ask(&mut s, id, Action::Click, None);
        assert_eq!(taps.get(), 11, "{name}");
    }
}

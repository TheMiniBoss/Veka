//! Veka Design Check on the views shown (`Surface::design_check`), for apps written in Rust.

use veka_ui::prelude::*;

fn warnings(view: impl View + 'static) -> Vec<(&'static str, String)> {
    let mut s = Surface::new(view);
    s.resize(Size::new(900.0, 1400.0), 1.0);
    for _ in 0..5 {
        s.frame();
    }
    s.design_check(&[])
        .into_iter()
        .map(|w| (w.rule, w.message))
        .collect()
}

/// Veka's own controls never warn: their numbers are chosen on purpose.
#[test]
fn les_controles_de_veka_ne_signalent_rien() {
    let view = component(|| {
        let on = State::new(true);
        let t = State::new(String::new());
        let sel = State::new(0i64);
        let n = State::new(1i64);
        VStack![
            Form(vec![FormSection(
                "General",
                vec![
                    Toggle("Enabled", on),
                    TextField("Name", t),
                    LabeledContent("Version", Text("0.40")),
                ]
            ),]),
            Picker("Mode", sel, [(0, "A"), (1, "B")]),
            Picker("Size", sel, [(0, "A"), (1, "B")]).picker_style(PickerStyle::Menu),
            ContentUnavailableView::search("x").into_element(),
            ActionRow(vec![
                Button("Cancel", || {}).role(ButtonRole::Cancel),
                Button("Save", || {}).role(ButtonRole::Primary)
            ]),
            ProgressView(),
            Stepper("Count", n, 0..=4),
            Text("x").alert(
                "Delete?",
                State::new(true),
                vec![
                    AlertAction::destructive("Delete", || {}),
                    AlertAction::cancel("Cancel")
                ],
                Some("msg")
            ),
        ]
    });
    assert_eq!(warnings(view), vec![]);
}

#[test]
fn les_nombres_de_l_app_et_ses_boutons() {
    let w = warnings(component(|| {
        VStack![spacing: 13.0;
            Text("Title").padding(Spacing::Medium),
            Text("Body").padding(20),
            Button("Save", || {}).button_style(ButtonStyle::Prominent),
            Button("Export", || {}).button_style(ButtonStyle::Prominent),
            ButtonWith(SystemImage("trash"), || {}),
            ButtonWith(SystemImage("star"), || {}).help("Favorite"),
        ]
    }));
    let rules: Vec<&str> = w.iter().map(|w| w.0).collect();
    assert_eq!(
        rules,
        ["VG-SPACING-01", "VG-SPACING-01", "VG-BUTTON-02", "VG-BUTTON-01"],
        "{w:#?}"
    );
    assert!(
        w[0].1.contains("VStack spacing of 13") && w[0].1.contains("Spacing::Medium"),
        "{}",
        w[0].1
    );
    assert!(w[1].1.contains("padding of 20"));
    assert!(w[3].1.contains("“Save”, “Export”"));
}

#[test]
fn une_feuille_destructive_sans_annuler() {
    let w = warnings(component(|| {
        let open = State::new(true);
        Text("x").sheet(
            open,
            VStack![
                Text("Delete all?"),
                Button("Delete", || {}).role(ButtonRole::Destructive)
            ],
        )
    }));
    assert!(w.iter().any(|w| w.0 == "VG-ALERT-02"), "{w:#?}");
    let mut s = Surface::new(component(|| VStack![spacing: 13.0; Text("a")]));
    s.resize(Size::new(300.0, 300.0), 1.0);
    s.frame();
    assert!(s.design_check(&["VG-SPACING-01".into()]).is_empty());
}

#[test]
fn a_dated_screen() {
    let row = |name: &str| {
        HStack![
            Text(name.to_string()),
            Button("Edit", || {}),
            Button("Delete", || {})
        ]
    };
    let w = warnings(component(move || {
        VStack![
            HStack![
                Button("Add", || {}).padding(Spacing::Small),
                Button("Refresh", || {}),
                Button("Export", || {}),
                Button("Settings", || {}),
            ],
            Divider(),
            row("A"),
            Divider(),
            row("B"),
            Divider(),
            row("C"),
        ]
    }));
    let rules: Vec<_> = w.iter().map(|w| w.0).collect();
    assert_eq!(rules, ["VG-MODERN-05", "VG-MODERN-04", "VG-MODERN-03"], "{w:?}");

    // The keys of a calculator, and a few rows with one action.
    let w = warnings(component(|| {
        let key = |t: &str| Button(t.to_string(), || {});
        VStack![
            HStack![key("7"), key("8"), key("9"), key("÷")],
            HStack![key("4"), key("5"), key("6"), key("×")],
            Divider(),
            Button("Open", || {}),
            Button("Open", || {}),
            Button("Open", || {}),
        ]
    }));
    assert_eq!(w, vec![]);
}

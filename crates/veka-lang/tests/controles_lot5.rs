//! ProgressView, Gauge, Link, Label styles, Form and DatePicker in `.vk`.

use veka_lang::Program;
use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

fn surface(src: &str) -> Surface {
    let p = Program::new(src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let mut s = Surface::new(p.view("Vue"));
    s.resize(Size::new(500.0, 500.0), 1.0);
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
    s.frame();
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
    s.frame();
}

fn text_rect(s: &Surface, t: &str) -> Rect {
    let i = s
        .texts()
        .iter()
        .position(|x| x == t)
        .unwrap_or_else(|| panic!("{t} in {:?}", s.texts()));
    s.rects_of("Text")[i]
}

#[test]
fn progression_jauge_lien_et_label() {
    let s = surface(
        r#"view Vue {
            VStack {
                ProgressView()
                ProgressView("Copying", value: 3, total: 10)
                ProgressView(value: 0.5).progressViewStyle(.circular)
                Gauge(value: 40, in: 0...100, label: "CPU", currentValueLabel: "40%")
                    .gaugeStyle(.accessoryCircular)
                Link("Veka", destination: "https://veka.dev")
                Label("Wi-Fi", systemImage: "wifi").labelStyle(.iconOnly)
            }
        }"#,
    );
    assert_eq!(s.rects_of("ProgressView").len(), 3);
    assert_eq!(s.rects_of("Gauge").len(), 1);
    assert_eq!(s.rects_of("Link").len(), 1);
    assert!(s.texts().contains(&"Copying".to_owned()));
    let label = s.rects_of("Label")[0];
    assert!((label.width() - s.rects_of("SystemImage")[0].width()).abs() < 0.5);
}

#[test]
fn un_form_avec_section_en_vk() {
    let s = surface(
        r#"view Vue {
            @State var wifi = true
            @State var copies = 2
            Form {
                Toggle("Wi-Fi", isOn: $wifi)
                Section(header: "Printing") {
                    Stepper("Copies", value: $copies, in: 1...9)
                    LabeledContent("Version", value: "0.40")
                }
            }
        }"#,
    );
    let (a, b, c) = (
        text_rect(&s, "Wi-Fi"),
        text_rect(&s, "Copies"),
        text_rect(&s, "Version"),
    );
    assert!((a.max_x() - b.max_x()).abs() < 0.5 && (a.max_x() - c.max_x()).abs() < 0.5);
    assert!(s.texts().contains(&"Printing".to_owned()));
    assert_eq!(s.rects_of("FormSection").len(), 1);
}

#[test]
fn un_date_picker_relie_a_un_texte() {
    let mut s = surface(
        r#"view Vue {
            @State var day = "2026-12-30"
            VStack {
                DatePicker("Day", selection: $day, through: "2026-12-31")
                Text("Chosen: \(day)")
            }
        }"#,
    );
    assert!(s.texts().contains(&"Chosen: 2026-12-30".to_owned()));
    let at = text_rect(&s, "30").center();
    click(&mut s, at);
    press(&mut s, KeyEquivalent::ArrowUp);
    assert!(
        s.texts().contains(&"Chosen: 2026-12-31".to_owned()),
        "{:?}",
        s.texts()
    );
    // One year later would be past the last date allowed: it stays there.
    press(&mut s, KeyEquivalent::ArrowLeft);
    press(&mut s, KeyEquivalent::ArrowLeft);
    press(&mut s, KeyEquivalent::ArrowUp);
    assert!(
        s.texts().contains(&"Chosen: 2026-12-31".to_owned()),
        "{:?}",
        s.texts()
    );
}

#[test]
fn un_calendrier_en_vk() {
    let mut s = surface(
        r#"view Vue {
            @State var start = "2026-12-12 09:30"
            VStack {
                DatePicker("Start", selection: $start)
                Text(start)
            }
            .datePickerStyle(.graphical)
        }"#,
    );
    assert!(s.texts().contains(&"Dec 12, 2026".to_owned()), "{:?}", s.texts());
    let b = s.rects_of("Button")[0];
    click(&mut s, b.center());
    let at = text_rect(&s, "25").center();
    click(&mut s, at);
    assert!(
        s.texts().contains(&"2026-12-25 09:30".to_owned()),
        "{:?}",
        s.texts()
    );
}

/// The `.vk` example of the site's guide, read from the page itself.
#[test]
fn l_exemple_du_guide() {
    let page =
        include_str!("../../../site/content/fr/docs/guides/controls-and-forms.md").replace("\r\n", "\n");
    let start = page.find("```vk tab\n").expect("a .vk example") + "```vk tab\n".len();
    let src = &page[start..start + page[start..].find("```").unwrap()];
    let p = Program::new(src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let mut s = Surface::new(p.view("Reglages"));
    s.resize(Size::new(500.0, 500.0), 1.0);
    s.frame();
    let t = s.texts();
    for w in [
        "Recto verso",
        "Impression",
        "Copies",
        "Début",
        "Version",
        "0.40",
        "Envoi",
        "Aide en ligne",
        "09",
    ] {
        assert!(t.contains(&w.to_owned()), "{w} in {t:?}");
    }
    // The labels of the form end at the same x.
    let (a, b) = (text_rect(&s, "Recto verso"), text_rect(&s, "Début"));
    assert!((a.max_x() - b.max_x()).abs() < 0.5);
}

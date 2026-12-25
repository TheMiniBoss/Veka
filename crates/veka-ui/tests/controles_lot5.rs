//! The controls of SwiftUI's lot 5: ProgressView, Gauge, Link, Label styles, Form, DatePicker.

use std::cell::RefCell;
use std::rc::Rc;

use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

fn surface(view: impl View + 'static) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(500.0, 400.0), 1.0);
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

fn center(r: Rect) -> Point {
    Point::new(r.x() + r.width() * 0.5, r.y() + r.height() * 0.5)
}

#[test]
fn progress_view_roue_et_barre() {
    // A wheel by default, a bar for a known value; `.progress_view_style` changes it.
    let s = surface(VStack![
        ProgressView(),
        ProgressViewValue(0.5, 1.0),
        ProgressViewValue(0.5, 1.0).progress_view_style(ProgressViewStyle::Circular),
    ]);
    let r = s.rects_of("ProgressView");
    assert_eq!(r.len(), 3);
    assert!((r[0].width() - r[0].height()).abs() < 0.5, "wheel: {:?}", r[0]);
    assert!(r[1].width() > 3.0 * r[1].height(), "bar: {:?}", r[1]);
    assert!((r[2].width() - r[2].height()).abs() < 0.5, "ring: {:?}", r[2]);
}

#[test]
fn la_roue_tourne_sauf_si_on_reduit_les_animations() {
    let mut s = surface(ProgressView());
    assert!(s.is_animating());
    s.set_reduce_motion(true);
    s.frame();
    s.frame();
    assert!(!s.is_animating());
}

#[test]
fn gauge_avec_ses_libelles() {
    let s = surface(VStack![
        GaugeWith(
            0.4,
            0.0..=1.0,
            Some(Text("CPU")),
            Some(Text("40%")),
            Some(Text("0")),
            Some(Text("100")),
        )
        .frame_width(200),
        Gauge(20.0, 0.0..=50.0).gauge_style(GaugeStyle::AccessoryCircular),
    ]);
    assert_eq!(s.texts(), vec!["CPU", "40%", "0", "100"]);
    let g = s.rects_of("Gauge");
    assert_eq!(g.len(), 2);
    assert_eq!(g[0].width(), 200.0);
    assert!((g[1].width() - 58.0).abs() < 0.5);
}

#[test]
fn un_lien_ouvre_son_adresse() {
    veka_ui::set_open_url(None);
    veka_ui::take_opened_urls();
    let mut s = surface(Link("Veka", "https://veka.dev"));
    let r = s.rects_of("Link")[0];
    click(&mut s, center(r));
    assert_eq!(veka_ui::take_opened_urls(), vec!["https://veka.dev".to_owned()]);
    // `.on_open_url` around it decides instead.
    let seen = Rc::new(RefCell::new(Vec::new()));
    let o = seen.clone();
    let mut s = surface(
        Link("Docs", "https://veka.dev/docs").on_open_url(move |u| o.borrow_mut().push(u.to_owned())),
    );
    let r = s.rects_of("Link")[0];
    click(&mut s, center(r));
    assert_eq!(*seen.borrow(), vec!["https://veka.dev/docs".to_owned()]);
    assert!(veka_ui::take_opened_urls().is_empty());
}

#[test]
fn les_styles_de_label() {
    let both = surface(Label("Wi-Fi", "wifi"));
    let title = surface(Label("Wi-Fi", "wifi").label_style(LabelStyle::TitleOnly));
    let icon = surface(Label("Wi-Fi", "wifi").label_style(LabelStyle::IconOnly));
    let w = |s: &Surface| s.rects_of("Label")[0].width();
    assert!(
        w(&both) > w(&title) && w(&title) > w(&icon),
        "{} {} {}",
        w(&both),
        w(&title),
        w(&icon)
    );
    // The icon only: as wide as the symbol.
    assert!((w(&icon) - icon.rects_of("SystemImage")[0].width()).abs() < 0.5);
}

#[test]
fn un_form_en_colonnes_aligne_les_libelles() {
    let s = surface(component(|| {
        let on = State::new(true);
        let n = State::new(3i64);
        Form(vec![
            Toggle("Notifications", on),
            Stepper("Copies", n, 1..=9),
            LabeledContent("Version", Text("0.40")),
            Text("A note"),
        ])
    }));
    let label_of = |t: &str| {
        let texts = s.texts();
        let i = texts.iter().position(|x| x == t).unwrap();
        s.rects_of("Text")[i]
    };
    // The labels end at the same x (right-aligned in the column).
    let (a, b, c) = (label_of("Notifications"), label_of("Copies"), label_of("Version"));
    assert!((a.max_x() - b.max_x()).abs() < 0.5 && (a.max_x() - c.max_x()).abs() < 0.5);
    // The controls start after the column, at the same x; a row without a label too.
    let toggle = s.rects_of("Toggle")[0];
    let value = label_of("0.40");
    let note = label_of("A note");
    assert!(toggle.x() > a.max_x());
    assert!((value.x() - toggle.x()).abs() < 0.5, "{value:?} {toggle:?}");
    assert!((note.x() - toggle.x()).abs() < 0.5);
}

#[test]
fn un_form_groupe_met_le_controle_a_droite() {
    let s = surface(
        component(|| {
            let on = State::new(true);
            Form(vec![FormSection(
                "General",
                vec![
                    Toggle("Notifications", on),
                    LabeledContent("Version", Text("0.40")),
                ],
            )])
        })
        .form_style(FormStyle::Grouped)
        .frame_width(320),
    );
    let form = s.rects_of("Form")[0];
    let toggle = s.rects_of("Toggle")[0];
    assert_eq!(form.width(), 320.0);
    // The switch at the right of the row, the label at its left.
    let texts = s.texts();
    let i = texts.iter().position(|x| x == "Notifications").unwrap();
    let label = s.rects_of("Text")[i];
    assert!(label.x() < form.x() + 20.0);
    assert!(toggle.max_x() > form.max_x() - 20.0);
}

#[test]
fn le_champ_de_date_au_clavier() {
    let date = Rc::new(RefCell::new(None::<State<DateTime>>));
    let d = date.clone();
    let mut s = surface(component(move || {
        let value = State::new(DateTime::parse("2026-01-31 09:05").unwrap());
        *d.borrow_mut() = Some(value);
        DatePicker("Start", value)
    }));
    let get = || date.borrow().unwrap().get();
    assert!(s.texts().contains(&"2026".to_owned()));
    // A click on the month, then ↑: February, the day brought to the 28th.
    let texts = s.texts();
    let month = texts.iter().position(|t| t == "01").unwrap();
    let at = center(s.rects_of("Text")[month]);
    click(&mut s, at);
    press(&mut s, KeyEquivalent::ArrowUp);
    assert_eq!(get().to_string(), "2026-02-28 09:05");
    // → to the day, then typing 1 then 5.
    press(&mut s, KeyEquivalent::ArrowRight);
    press(&mut s, KeyEquivalent::Character('1'));
    press(&mut s, KeyEquivalent::Character('5'));
    assert_eq!(get().date.day, 15);
    // Typed in full, the next segment is the hour: 2 then 3.
    press(&mut s, KeyEquivalent::Character('2'));
    press(&mut s, KeyEquivalent::Character('3'));
    assert_eq!(get().to_string(), "2026-02-15 23:05");
    // ↓ on the minute goes round.
    press(&mut s, KeyEquivalent::ArrowRight);
    for _ in 0..6 {
        press(&mut s, KeyEquivalent::ArrowDown);
    }
    assert_eq!(get().time.minute, 59);
}

#[test]
fn le_champ_respecte_les_bornes() {
    let date = Rc::new(RefCell::new(None::<State<Date>>));
    let d = date.clone();
    let mut s = surface(component(move || {
        let value = State::new(Date::new(2026, 12, 30).unwrap());
        *d.borrow_mut() = Some(value);
        DatePicker("Day", value).range(Date::new(2026, 1, 1).unwrap()..=Date::new(2026, 12, 31).unwrap())
    }));
    let texts = s.texts();
    let year = texts.iter().position(|t| t == "2026").unwrap();
    let at = center(s.rects_of("Text")[year]);
    click(&mut s, at);
    press(&mut s, KeyEquivalent::ArrowUp);
    assert_eq!(date.borrow().unwrap().get(), Date::new(2026, 12, 31).unwrap());
}

#[test]
fn le_calendrier_dans_un_popover() {
    let date = Rc::new(RefCell::new(None::<State<Date>>));
    let d = date.clone();
    let mut s = surface(
        component(move || {
            let value = State::new(Date::new(2026, 12, 12).unwrap());
            *d.borrow_mut() = Some(value);
            DatePicker("Day", value)
        })
        .date_picker_style(DatePickerStyle::Graphical),
    );
    assert!(s.texts().contains(&"Dec 12, 2026".to_owned()));
    let b = s.rects_of("Button")[0];
    click(&mut s, center(b));
    let texts = s.texts();
    assert!(texts.contains(&"December 2026".to_owned()), "{texts:?}");
    // The first day of the week of the locale (en-US: Sunday): the header starts with Su.
    let su = texts.iter().position(|t| t == "Su").unwrap();
    assert_eq!(texts[su + 6], "Sa");
    // A click on the 24th picks it; the calendar stays open, as Apple's.
    let i = texts.iter().position(|t| t == "24").unwrap();
    let at = center(s.rects_of("Text")[i]);
    click(&mut s, at);
    for _ in 0..30 {
        s.frame();
    }
    assert_eq!(date.borrow().unwrap().get(), Date::new(2026, 12, 24).unwrap());
    assert!(s.texts().contains(&"Dec 24, 2026".to_owned()));
    let open = |s: &Surface| s.rects_of("Calendar")[0].width() > 0.0;
    assert!(open(&s));
    // The arrows move the day, across months; Page Up goes back a month.
    let day = || date.borrow().unwrap().get();
    let key = |s: &mut Surface, key| {
        s.handle(InputEvent::Key {
            key,
            modifiers: Modifiers::NONE,
            pressed: true,
            repeat: false,
        });
        s.frame();
    };
    key(&mut s, KeyEquivalent::ArrowRight);
    assert_eq!(day(), Date::new(2026, 12, 25).unwrap());
    key(&mut s, KeyEquivalent::ArrowDown);
    assert_eq!(day(), Date::new(2027, 1, 1).unwrap());
    assert!(s.texts().contains(&"January 2027".to_owned()));
    key(&mut s, KeyEquivalent::PageUp);
    assert_eq!(day(), Date::new(2026, 12, 1).unwrap());
    // Return closes it; then the arrows no longer change the date.
    key(&mut s, KeyEquivalent::Enter);
    assert!(!open(&s));
    key(&mut s, KeyEquivalent::ArrowRight);
    assert_eq!(day(), Date::new(2026, 12, 1).unwrap());
}

#[test]
fn the_arrows_work_as_soon_as_the_calendar_opens() {
    let date = Rc::new(RefCell::new(None::<State<Date>>));
    let d = date.clone();
    let mut s = surface(
        component(move || {
            let value = State::new(Date::new(2026, 12, 12).unwrap());
            *d.borrow_mut() = Some(value);
            // Another view that would take the keys.
            VStack![
                TextField("Name", State::new(String::new())),
                DatePicker("Day", value)
            ]
        })
        .date_picker_style(DatePickerStyle::Graphical),
    );
    let field = s.rects_of("TextField")[0];
    click(&mut s, center(field));
    let b = s.rects_of("Button")[0];
    click(&mut s, center(b));
    s.handle(InputEvent::Key {
        key: KeyEquivalent::ArrowLeft,
        modifiers: Modifiers::NONE,
        pressed: true,
        repeat: false,
    });
    assert_eq!(date.borrow().unwrap().get(), Date::new(2026, 12, 11).unwrap());
}

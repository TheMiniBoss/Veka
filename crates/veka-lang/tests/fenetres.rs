//! Declared windows: `window Name(…) { … }`, `openWindow(id:)` and `dismissWindow()`.

use veka_lang::{Program, Val, parse, print};
use veka_ui::prelude::*;
use veka_ui::window::{WindowRequest, take_window_requests};
use veka_ui::{InputEvent, PointerButton};

fn surface(view: Element) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(600.0, 400.0), 1.0);
    s.frame();
    s
}

fn click_button(s: &mut Surface, i: usize) {
    let p = s.rects_of("Button")[i].center();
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

fn ok(src: &str) -> Program {
    let p = Program::new(src);
    let e: Vec<String> = p.errors().iter().map(ToString::to_string).collect();
    assert!(e.is_empty(), "{e:?}");
    p
}

const APP: &str = r#"
window Reglages(title: "Réglages", width: 420, height: 300, chrome: .hidden) {
    Reglages()
}

view Accueil {
    VStack {
        Button("Réglages") {
            openWindow(id: "Reglages")
        }
        Button("Fermer les réglages") {
            dismissWindow(id: "Reglages")
        }
    }
}

view Reglages {
    @State var n = 0

    VStack {
        Text("Réglages \(n)")
        Button("Fermer") {
            dismissWindow()
        }
    }
}
"#;

#[test]
fn une_fenetre_se_declare_et_se_relit() {
    let (m, e) = parse(APP);
    assert!(e.is_empty(), "{e:?}");
    let text = print(&m);
    assert!(
        text.contains("window Reglages(title: \"Réglages\", width: 420, height: 300, chrome: .hidden) {"),
        "{text}"
    );
    let (m2, e) = parse(&text);
    assert!(e.is_empty(), "{e:?}\n{text}");
    assert_eq!(m, m2, "{text}");
}

#[test]
fn les_reglages_et_le_contenu_d_une_fenetre() {
    let p = ok(APP);
    assert_eq!(p.window_names(), vec!["Reglages"]);
    // The content of windows is not a view of the file.
    assert_eq!(p.view_names(), vec!["Accueil", "Reglages"]);
    let args = p.window_args("Reglages").expect("déclarée").expect("sans erreur");
    assert_eq!(args[0], (Some("title".into()), Val::Str("Réglages".into())));
    assert_eq!(args[1].1.as_f64(), Some(420.0));
    assert!(matches!(&args[3].1, Val::Sym(s) if s.name == "hidden"));
    assert!(p.window_args("Autre").is_none());
    let mut s = surface(p.window_view("Reglages"));
    assert_eq!(s.texts(), vec!["Réglages 0", "Fermer"]);
    // `dismissWindow()` closes the window of the view.
    click_button(&mut s, 0);
    assert!(s.take_window_actions().is_empty());
    assert!(s.take_force_close());
}

const FERMETURE: &str = r#"
view Editeur {
    @State var modifie = true
    @State var texte = "Bonjour le monde"

    VStack {
        Text(texte.replacing("monde", with: "Veka"))
        Button("Quitter") {
            dismissWindow()
        }
    }
    .onCloseRequest {
        if modifie {
            texte = "Enregistrer ?"
        } else {
            dismissWindow()
        }
    }
}
"#;

#[test]
fn on_close_request_garde_la_fenetre_et_dismiss_window_la_ferme() {
    let p = ok(FERMETURE);
    let mut s = surface(p.view("Editeur"));
    assert_eq!(s.texts(), vec!["Bonjour le Veka", "Quitter"]);
    // The close button: the callback runs, the window stays.
    assert!(s.request_close());
    s.frame();
    assert_eq!(s.texts(), vec!["Enregistrer ?", "Quitter"]);
    assert!(!s.take_force_close());
    // A `dismissWindow()` closes without asking again.
    click_button(&mut s, 0);
    assert!(s.take_force_close());
}

#[test]
fn sans_on_close_request_l_hote_ferme() {
    let p = ok(APP);
    let mut s = surface(p.view("Accueil"));
    assert!(!s.request_close());
}

#[test]
fn replacing_remplace_comme_swift() {
    let p = ok("view V {\n    Text(\"banane\".replacing(\"an\", with: \"AN\"))\n}\n");
    let s = surface(p.view("V"));
    assert_eq!(s.texts(), vec!["bANANe"]);
}

#[test]
fn a_dock_is_moved_hidden_and_shown_by_its_name() {
    let p = ok(r#"
        view Main {
            Button("Go") {
                setWindowFrame(id: "Dock", x: 10, y: 20.5, width: 400, height: 80)
                hideWindow(id: "Dock")
                showWindow(id: "Dock")
            }
        }
        window Dock(level: .floating, activates: false, inTaskSwitcher: false, visible: false, captureBehind: true, restoresFrame: true, x: 5, y: 6) {
            Text("Dock")
        }
        window Half(x: 5) { Text("Half") }
        "#);
    let args = p.window_args("Dock").unwrap().unwrap();
    let w = veka_lang::window_settings("Dock", &args).unwrap();
    assert_eq!(w.level, veka_ui::WindowLevel::Floating);
    assert!(!w.activates && !w.in_task_switcher && !w.visible && w.capture_behind);
    assert_eq!(w.restores_frame, Some(true));
    assert_eq!(w.position, Some(veka_ui::Point::new(5.0, 6.0)));
    let half = p.window_args("Half").unwrap().unwrap();
    assert!(veka_lang::window_settings("Half", &half).is_err());

    let _ = take_window_requests();
    let mut s = surface(p.view("Main"));
    click_button(&mut s, 0);
    assert_eq!(
        take_window_requests(),
        vec![
            WindowRequest::SetFrame("Dock".into(), veka_ui::Rect::new(10.0, 20.5, 400.0, 80.0)),
            WindowRequest::Hide("Dock".into()),
            WindowRequest::Show("Dock".into()),
        ]
    );
}

#[test]
fn open_window_et_dismiss_window_demandent_a_l_hote() {
    let p = ok(APP);
    let _ = take_window_requests();
    let mut s = surface(p.view("Accueil"));
    click_button(&mut s, 0);
    click_button(&mut s, 1);
    assert_eq!(
        take_window_requests(),
        vec![
            WindowRequest::Open("Reglages".into()),
            WindowRequest::Dismiss("Reglages".into())
        ]
    );
    assert!(s.take_window_actions().is_empty());
}

#[test]
fn une_faute_dans_le_nom_est_signalee() {
    let p = ok(&APP.replace("openWindow(id: \"Reglages\")", "openWindow(id: \"Reglage\")"));
    let _ = take_window_requests();
    let _ = Program::take_runtime_error();
    let mut s = surface(p.view("Accueil"));
    click_button(&mut s, 0);
    let e = Program::take_runtime_error().expect("erreur").to_string();
    assert!(e.contains("did you mean `Reglages`"), "{e}");
    assert!(take_window_requests().is_empty());
    // An unrelated name: perhaps a window of the host.
    let p = ok(&APP.replace("openWindow(id: \"Reglages\")", "openWindow(id: \"Aide\")"));
    let mut s = surface(p.view("Accueil"));
    click_button(&mut s, 0);
    assert_eq!(take_window_requests(), vec![WindowRequest::Open("Aide".into())]);
}

#[test]
fn une_fenetre_importee_garde_son_nom() {
    let lib = r#"
window Aide(title: "Aide") {
    Page()
}

view Page {
    Text("Page d'aide")
}
"#;
    let main = r#"
import "aide.vk" as A

view Accueil {
    Text("Accueil")
}
"#;
    let p = Program::with_loader(main, veka_ui::schema::Schema::builtin(), move |_| {
        Ok(lib.to_string())
    });
    let e: Vec<String> = p.errors().iter().map(ToString::to_string).collect();
    assert!(e.is_empty(), "{e:?}");
    assert_eq!(p.window_names(), vec!["Aide"]);
    let s = surface(p.window_view("Aide"));
    assert_eq!(s.texts(), vec!["Page d'aide"]);
}

#[test]
fn l_exemple_fenetres_se_charge() {
    let p = ok(include_str!("../../veka/examples/vk/windows.vk"));
    assert_eq!(p.window_names(), vec!["Settings", "Bubble", "Studio"]);
    for w in p.window_names() {
        let args = p.window_args(&w).expect("déclarée");
        assert!(args.is_ok(), "{w} : {args:?}");
        let s = surface(p.window_view(&w));
        assert!(!s.texts().is_empty(), "{w}");
    }
    let s = surface(p.view("Windows"));
    assert_eq!(s.rects_of("Button").len(), 4);
}

#[test]
fn a_dock_goes_to_a_screen_and_follows_the_screens() {
    let screen = |id: &str, x: f32, primary: bool| veka_ui::Screen {
        id: id.into(),
        name: format!("Screen {id}"),
        frame: Rect::new(x, 0.0, 1920.0, 1080.0),
        work_area: Rect::new(x, 0.0, 1920.0, 1032.0),
        scale: 1.5,
        primary,
    };
    veka_ui::window::set_screens(vec![screen("a", 0.0, true)]);
    let p = ok(r#"
        view Main {
            VStack {
                ForEach(screens()) { s in
                    Text("\(s.name) \(s.workArea.height) \(s.primary)")
                }
                Button("Go") {
                    let s = screens()[screens().count - 1]
                    setWindowFrame(id: "Dock", x: s.frame.x, y: s.frame.height - 60, width: s.frame.width, height: 60, screen: s.id)
                }
            }
        }
        "#);
    let _ = take_window_requests();
    let mut s = surface(p.view("Main"));
    assert_eq!(s.texts()[0], "Screen a 1032.0 true");
    // The view is evaluated again by itself.
    assert!(veka_ui::window::set_screens(vec![
        screen("a", 0.0, true),
        screen("b", 1920.0, false)
    ]));
    s.frame();
    assert_eq!(s.texts()[1], "Screen b 1032.0 false");
    click_button(&mut s, 0);
    assert_eq!(
        take_window_requests(),
        vec![WindowRequest::SetFrameOn(
            "Dock".into(),
            "b".into(),
            Rect::new(1920.0, 1020.0, 1920.0, 60.0)
        )]
    );
}

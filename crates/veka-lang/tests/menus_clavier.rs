//! Step 14, PR 3, in `.vk`: full menus, the context menu of a list's background, any key and the shortcut
//! recorder.

use veka_lang::Program;
use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

fn surface(src: &str) -> (Program, Surface) {
    let p = Program::new(src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let mut s = Surface::new(p.view("Vue"));
    s.resize(Size::new(500.0, 400.0), 1.0);
    s.frame();
    (p, s)
}

fn click_with(s: &mut Surface, p: Point, button: PointerButton) {
    s.handle(InputEvent::PointerMoved { position: p });
    s.handle(InputEvent::PointerDown { position: p, button });
    s.handle(InputEvent::PointerUp { position: p, button });
    s.frame();
}

fn click(s: &mut Surface, p: Point) {
    click_with(s, p, PointerButton::Primary);
}

fn moved(s: &mut Surface, p: Point) {
    s.handle(InputEvent::PointerMoved { position: p });
    s.frame();
}

fn press(s: &mut Surface, k: KeyEquivalent, m: Modifiers) {
    s.handle(InputEvent::Key {
        key: k,
        modifiers: m,
        pressed: true,
        repeat: false,
    });
    s.frame();
}

fn shown(s: &Surface, t: &str) -> Rect {
    let texts = s.texts();
    texts
        .iter()
        .zip(s.rects_of("Text"))
        .find(|(x, r)| *x == t && r.width() > 0.0)
        .map(|(_, r)| r)
        .unwrap_or_else(|| panic!("no {t:?} shown in {texts:?}"))
}

fn has(s: &Surface, start: &str) -> bool {
    s.texts().iter().any(|t| t.starts_with(start))
}

#[test]
fn menus_en_vk() {
    let (_p, mut s) = surface(
        "view Vue {
    @State var log = \"\"
    @State var grille = false
    @State var zoom = 1
    @State var choix = -1
    VStack {
        Text(\"log \\(log) grille \\(grille) zoom \\(zoom)\")
        Menu(\"Affichage\") {
            Button(\"Enregistrer\") { log = log + \"e\" }.keyboardShortcut(\"s\", modifiers: .command)
            Toggle(\"Grille\", isOn: $grille)
            Picker(\"Zoom\", selection: $zoom) {
                Text(\"50 %\").tag(0)
                Text(\"100 %\").tag(1)
            }
            Menu(\"Exporter\") {
                Button(\"PNG\") { log = log + \"p\" }
            }
            Section(\"Récents\") {
                Text(\"a.vk\")
            }
        }
        List(selection: $choix) {
            ForEach(0..<3) { i in
                Text(\"Ligne \\(i)\").contextMenu { Button(\"Renommer\") { log = log + \"r\\(i)\" } }
            }
        }
        .contextMenu(on: .background) { Button(\"Nouveau\") { log = log + \"n\" } }
    }
}",
    );
    press(&mut s, KeyEquivalent::Character('s'), Modifiers::COMMAND);
    assert!(has(&s, "log e "), "{:?}", s.texts());

    let menu = s.rects_of("Picker")[0].center();
    click(&mut s, menu);
    let p = shown(&s, "Grille").center();
    click(&mut s, p);
    assert!(has(&s, "log e grille true"), "{:?}", s.texts());

    click(&mut s, menu);
    let p = shown(&s, "Exporter").center();
    moved(&mut s, p);
    let p = shown(&s, "PNG").center();
    moved(&mut s, p);
    click(&mut s, p);
    assert!(has(&s, "log ep "), "{:?}", s.texts());

    click(&mut s, menu);
    let p = shown(&s, "Zoom").center();
    moved(&mut s, p);
    let p = shown(&s, "50 %").center();
    moved(&mut s, p);
    click(&mut s, p);
    assert!(has(&s, "log ep grille true zoom 0"), "{:?}", s.texts());

    let p = shown(&s, "Ligne 2").center();
    click_with(&mut s, p, PointerButton::Secondary);
    let p = shown(&s, "Renommer").center();
    click(&mut s, p);
    assert!(has(&s, "log epr2 "), "{:?}", s.texts());

    click_with(&mut s, Point::new(250.0, 390.0), PointerButton::Secondary);
    let p = shown(&s, "Nouveau").center();
    click(&mut s, p);
    assert!(has(&s, "log epr2n "), "{:?}", s.texts());
}

#[test]
fn touches_en_vk() {
    let (_p, mut s) = surface(
        "view Vue {
    @State var derniere = \"\"
    @State var raccourci = \"ctrl+k\"
    VStack {
        Text(\"derniere \\(derniere) raccourci \\(raccourci)\")
        ShortcutRecorder($raccourci)
        Text(\"zone\").onKeyPress { press in derniere = press.shortcut }
    }
}",
    );
    press(&mut s, KeyEquivalent::F(5), Modifiers::SHIFT);
    assert!(has(&s, "derniere shift+f5 "), "{:?}", s.texts());

    let label = veka_foundation::shortcut_label(
        KeyEquivalent::Character('k'),
        Modifiers::CONTROL,
        cfg!(target_os = "macos"),
    );
    let p = shown(&s, &label).center();
    click(&mut s, p);
    press(
        &mut s,
        KeyEquivalent::Character('j'),
        Modifiers::ALT | Modifiers::SHIFT,
    );
    assert!(
        has(&s, "derniere shift+f5 raccourci alt+shift+j"),
        "{:?}",
        s.texts()
    );
}

#[test]
fn presse_papiers_en_vk() {
    let (_p, mut s) = surface(
        "view Vue {
    @State var lu = \"\"
    VStack {
        Text(\"lu \\(lu)\")
        Button(\"Copier\") { setClipboard(text: \"Lampe\", kind: \"krampus/actor\", data: \"7\") }
        Button(\"Coller\") { lu = clipboardHas(\"krampus/actor\") ? clipboardData(\"krampus/actor\") + \" \" + clipboardText() : \"rien\" }
    }
}",
    );
    let p = shown(&s, "Copier").center();
    click(&mut s, p);
    let p = shown(&s, "Coller").center();
    click(&mut s, p);
    assert!(has(&s, "lu 7 Lampe"), "{:?}", s.texts());
}

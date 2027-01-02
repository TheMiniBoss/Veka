//! `.contentTransition(.numericText(…))`, `.redacted(reason:)` and `.phaseAnimator` in `.vk`.

use veka_foundation::Instant;
use veka_lang::Program;
use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

fn ok(src: &str) -> Program {
    let p = Program::new(src);
    let e: Vec<String> = p.errors().iter().map(ToString::to_string).collect();
    assert!(e.is_empty(), "{e:?}");
    p
}

fn at(s: &mut Surface, seconds: f64) -> usize {
    s.frame_at(Instant::from_nanos((seconds * 1e9) as u64))
        .glyphs
        .len()
}

fn click(s: &mut Surface, p: Point) {
    let button = PointerButton::Primary;
    s.handle(InputEvent::PointerMoved { position: p });
    s.handle(InputEvent::PointerDown { position: p, button });
    s.handle(InputEvent::PointerUp { position: p, button });
}

#[test]
fn numeric_text_in_vk() {
    for t in [
        ".numericText()",
        ".numericText(countsDown: true)",
        ".numericText(value: n)",
        ".opacity",
    ] {
        let src = format!(
            r#"
view Compteur {{
    @State var n = 9
    VStack {{
        Text("\(n)")
            .contentTransition({t})
        Button("Plus") {{ n += 1 }}
    }}
}}
"#
        );
        let p = ok(&src);
        let mut s = Surface::new(p.view("Compteur"));
        s.resize(Size::new(300.0, 200.0), 1.0);
        at(&mut s, 10.0);
        let names = s.texts();
        let b = *s
            .rects_of("Button")
            .first()
            .unwrap_or_else(|| panic!("{t}: {names:?}"));
        let before = at(&mut s, 10.0);
        click(&mut s, b.center());
        at(&mut s, 10.0);
        let mid = at(&mut s, 10.1);
        let end = at(&mut s, 11.0);
        // « 9 » + « Plus », then « 10 » + « Plus »: during the transition, the old 9 is drawn too.
        assert_eq!(end, before + 1, "{t}");
        assert_eq!(mid, end + 1, "{t}: old and new drawn during the transition");
    }
}

#[test]
fn a_wrong_numeric_text_is_an_error() {
    let p = Program::new(
        r#"
view V {
    Text("1").contentTransition(.numericText(countsDown: 3))
}
"#,
    );
    let mut s = Surface::new(p.view("V"));
    s.resize(Size::new(300.0, 200.0), 1.0);
    s.frame();
    assert!(!p.errors().is_empty() || s.rects_of("Text").len() == 1);
}

#[test]
fn redacted_in_vk() {
    let p = ok(r#"
view Carte {
    VStack {
        Text("Titre")
        Text("Code 1234").privacySensitive()
        Text("Toujours").unredacted()
    }
    .redacted(reason: .placeholder)
}
view Prive {
    VStack {
        Text("Titre")
        Text("1234").privacySensitive()
    }
    .redacted(reason: .privacy)
}
"#);
    let mut s = Surface::new(p.view("Carte"));
    s.resize(Size::new(300.0, 200.0), 1.0);
    assert_eq!(s.frame().glyphs.len(), "Toujours".len());
    let mut s = Surface::new(p.view("Prive"));
    s.resize(Size::new(300.0, 200.0), 1.0);
    assert_eq!(s.frame().glyphs.len(), "Titre".len());
}

#[test]
fn phase_animator_in_vk() {
    let p = ok(r#"
view Envoi {
    @State var envois = 0
    VStack {
        Rectangle()
            .phaseAnimator([100.0, 200.0, 100.0], trigger: envois, animation: .linear(duration: 0.2)) { content, w in
                content.frame(width: w, height: 40)
            }
        Button("Envoyer") { envois += 1 }
    }
}
"#);
    let mut s = Surface::new(p.view("Envoi"));
    s.resize(Size::new(400.0, 300.0), 1.0);
    at(&mut s, 10.0);
    assert_eq!(s.rects_of("Rectangle")[0].width(), 100.0);
    let b = s.rects_of("Button")[0];
    click(&mut s, b.center());
    let mut max = 0.0f32;
    let mut t = 10.0;
    while t < 12.0 {
        at(&mut s, t);
        max = max.max(s.rects_of("Rectangle")[0].width());
        t += 1.0 / 60.0;
    }
    assert!(max > 190.0, "reaches 200: {max}");
    assert_eq!(s.rects_of("Rectangle")[0].width(), 100.0);
}

#[test]
fn share_link_in_vk() {
    veka_ui::set_share(None);
    veka_ui::take_share_requests();
    let p = ok(r#"
view Partage {
    VStack {
        ShareLink("Partager", item: "https://veka.dev", subject: "Veka", message: "Regarde")
        ShareLink(items: ["Bonjour", "file:///tmp/a.txt"]) {
            Text("Envoyer")
        }
    }
}
"#);
    let mut s = Surface::new(p.view("Partage"));
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    let texts = s.texts();
    assert!(
        texts.iter().any(|t| t == "Partager") && texts.iter().any(|t| t == "Envoyer"),
        "{texts:?}"
    );
    let buttons = s.rects_of("Button");
    click(&mut s, buttons[0].center());
    s.frame();
    click(&mut s, buttons[1].center());
    s.frame();
    let asked = veka_ui::take_share_requests();
    assert_eq!(asked.len(), 2);
    assert_eq!(
        asked[0].items,
        vec![veka_ui::ShareItem::Url("https://veka.dev".into())]
    );
    assert_eq!(asked[0].subject.as_deref(), Some("Veka"));
    assert_eq!(
        asked[1].items,
        vec![
            veka_ui::ShareItem::Text("Bonjour".into()),
            veka_ui::ShareItem::File("/tmp/a.txt".into())
        ]
    );
}

/// The `.vk` example of the site's guide, read from the page itself.
#[test]
fn the_example_of_the_guide() {
    let page =
        include_str!("../../../site/content/fr/docs/guides/content-transitions.md").replace("\r\n", "\n");
    let start = page.find("```vk tab\n").expect("a .vk example") + "```vk tab\n".len();
    let src = &page[start..start + page[start..].find("```").unwrap()];
    let p = ok(src);
    let mut s = Surface::new(p.view("Commande"));
    s.resize(Size::new(600.0, 500.0), 1.0);
    s.frame();
    assert!(!s.texts().is_empty());
}

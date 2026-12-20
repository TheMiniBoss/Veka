//! `openURL("…")` in an action of a `.vk`.

use veka_lang::Program;
use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

fn surface(src: &str) -> Surface {
    let p = Program::new(src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let mut s = Surface::new(p.view("Vue"));
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    s
}

fn click_text(s: &mut Surface, t: &str) {
    let texts = s.texts();
    let i = texts
        .iter()
        .position(|x| x == t)
        .unwrap_or_else(|| panic!("{t} in {texts:?}"));
    let p = s.rects_of("Text")[i].center();
    for down in [true, false] {
        let button = PointerButton::Primary;
        s.handle(if down {
            InputEvent::PointerDown { position: p, button }
        } else {
            InputEvent::PointerUp { position: p, button }
        });
    }
    s.frame();
}

#[test]
fn an_action_opens_a_web_address() {
    veka_ui::set_open_url(None);
    veka_ui::take_opened_urls();
    let mut s = surface(
        "view Vue {
    @State var n = 0
    VStack {
        Button(\"Docs\") { openURL(\"https://veka.dev/docs\") }
        Text(\"Mail\").onTapGesture {
            n += 1
            openURL(\"mailto:hello@veka.dev\")
        }
    }
}",
    );
    click_text(&mut s, "Docs");
    click_text(&mut s, "Mail");
    assert_eq!(
        veka_ui::take_opened_urls(),
        ["https://veka.dev/docs", "mailto:hello@veka.dev"]
    );
}

#[test]
fn only_http_https_and_mailto_open() {
    veka_ui::set_open_url(None);
    veka_ui::take_opened_urls();
    let mut s = surface(
        "view Vue {
    VStack {
        Button(\"File\") { openURL(\"file:///etc/passwd\") }
        Button(\"Script\") { openURL(\"javascript:alert(1)\") }
        Button(\"Web\") { openURL(\"HTTP://veka.dev\") }
    }
}",
    );
    click_text(&mut s, "File");
    click_text(&mut s, "Script");
    click_text(&mut s, "Web");
    assert_eq!(veka_ui::take_opened_urls(), ["HTTP://veka.dev"]);
}

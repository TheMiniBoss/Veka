//! `ShareLink`: a click asks the share function for its items, pointing at the button.

use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

fn click(s: &mut Surface, p: Point) {
    let button = PointerButton::Primary;
    s.handle(InputEvent::PointerMoved { position: p });
    s.handle(InputEvent::PointerDown { position: p, button });
    s.handle(InputEvent::PointerUp { position: p, button });
    s.frame();
}

#[test]
fn a_click_shares_the_items() {
    veka_ui::set_share(None);
    veka_ui::take_share_requests();
    let mut s = Surface::new(
        ShareLink("https://veka.dev")
            .subject("Veka")
            .message("Regarde")
            .into_element(),
    );
    s.resize(Size::new(300.0, 200.0), 1.0);
    s.frame();
    assert!(s.texts().iter().any(|t| t == "Share"), "{:?}", s.texts());
    let b = s.rects_of("Button")[0];
    click(&mut s, b.center());
    let asked = veka_ui::take_share_requests();
    assert_eq!(asked.len(), 1);
    let r = &asked[0];
    assert_eq!(r.items, vec![ShareItem::Url("https://veka.dev".into())]);
    assert_eq!(r.subject.as_deref(), Some("Veka"));
    assert_eq!(r.message.as_deref(), Some("Regarde"));
    assert_eq!(r.anchor, b, "the sheet points at the button");
}

#[test]
fn text_files_and_labels() {
    assert_eq!(ShareItem::from("Bonjour"), ShareItem::Text("Bonjour".into()));
    veka_ui::set_share(None);
    veka_ui::take_share_requests();
    let mut s = Surface::new(
        ShareLinkItems(vec![
            "Bonjour".into(),
            std::path::PathBuf::from("/tmp/a.txt").into(),
        ])
        .title("Partager")
        .into_element(),
    );
    s.resize(Size::new(300.0, 200.0), 1.0);
    s.frame();
    assert!(s.texts().iter().any(|t| t == "Partager"));
    let b = s.rects_of("Button")[0];
    click(&mut s, b.center());
    assert_eq!(veka_ui::take_share_requests()[0].items.len(), 2);
}

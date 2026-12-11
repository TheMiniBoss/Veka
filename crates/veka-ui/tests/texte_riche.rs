//! Rich text: `Text + Text`, Markdown, links, symbols in the text, `line_limit`.

use std::cell::RefCell;
use std::rc::Rc;

use veka_foundation::Cursor;
use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

fn surface(root: Element, size: Size) -> Surface {
    let mut s = Surface::new(root);
    s.resize(size, 1.0);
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

fn moved(s: &mut Surface, p: Point) -> Cursor {
    s.handle(InputEvent::PointerMoved { position: p });
    s.frame();
    s.cursor()
}

fn text_width(root: Element) -> f32 {
    let s = surface(VStack![root, Spacer()], Size::new(600.0, 200.0));
    s.rects_of("Text")[0].width()
}

#[test]
fn deux_textes_joints_font_un_seul_texte() {
    let joined = Text("Bonjour ") + Text("Veka").bold().foreground(Color::Red) + Text(" !").italic();
    assert_eq!(joined.primitive_names(), vec!["Text"]);
    let s = surface(VStack![joined.clone(), Spacer()], Size::new(600.0, 200.0));
    assert_eq!(s.texts(), vec!["Bonjour Veka !"]);
    assert!(text_width(joined) > text_width(Text("Bonjour Veka !")));
}

#[test]
fn une_vue_autre_qu_un_texte_se_place_a_cote() {
    let e = Text("a") + Rectangle().frame(10, 10);
    assert!(e.primitive_names().contains(&"Rectangle"));
    assert!(e.primitive_names().len() > 2);
}

#[test]
fn un_symbole_dans_le_texte_prend_sa_place() {
    let e = Text("Note ") + Text(Rectangle().fill(Color::Blue).frame(12, 12)) + Text(" fin");
    let s = surface(VStack![e, Spacer()].padding(10), Size::new(600.0, 200.0));
    let text = s.rects_of("Text")[0];
    let square = s.rects_of("Rectangle")[0];
    assert_eq!((square.width(), square.height()), (12.0, 12.0));
    assert!(square.x() > text.x() + 20.0 && square.max_x() < text.max_x() - 10.0);
    assert!(square.y() >= text.y() - 0.5 && square.max_y() <= text.max_y() + 0.5);
}

#[test]
fn line_limit_coupe_avec_des_points() {
    let long = "Le petit chat dort au soleil sur le mur du jardin depuis ce matin, sans bouger";
    let one = surface(VStack![Text("Chat"), Spacer()], Size::new(150.0, 400.0)).rects_of("Text")[0];
    let all = surface(VStack![Text(long), Spacer()], Size::new(150.0, 400.0)).rects_of("Text")[0];
    let cut = surface(
        VStack![Text(long).line_limit(2), Spacer()],
        Size::new(150.0, 400.0),
    )
    .rects_of("Text")[0];
    assert!(all.height() > one.height() * 3.0);
    assert!(
        (cut.height() - one.height() * 2.0).abs() < 1.0,
        "{} vs {}",
        cut.height(),
        one.height()
    );
    let reserved = surface(
        VStack![Text("Chat").line_limit(3..=5), Spacer()],
        Size::new(150.0, 400.0),
    )
    .rects_of("Text")[0];
    assert!((reserved.height() - one.height() * 3.0).abs() < 1.0);
}

#[test]
fn un_lien_s_ouvre_au_clic() {
    let opened = Rc::new(RefCell::new(Vec::<String>::new()));
    let o = opened.clone();
    let e = Text(AttributedString::markdown("Voir [le site](https://veka.dev)"))
        .on_open_url(move |url| o.borrow_mut().push(url.to_owned()));
    let mut s = surface(VStack![e, Spacer()].padding(20), Size::new(600.0, 200.0));
    let r = s.rects_of("Text")[0];
    let on_link = Point::new(r.max_x() - 10.0, r.center().y);
    let before = Point::new(r.x() + 5.0, r.center().y);
    assert_eq!(moved(&mut s, on_link), Cursor::PointingHand);
    assert_eq!(moved(&mut s, before), Cursor::Arrow);
    click(&mut s, before);
    assert!(opened.borrow().is_empty());
    click(&mut s, on_link);
    assert_eq!(*opened.borrow(), vec!["https://veka.dev".to_string()]);
}

#[test]
fn les_modifiers_de_texte_passent_aux_textes_du_dessous() {
    let plain = text_width(Text("Bonjour"));
    let spaced = {
        let s = surface(
            VStack![Text("Bonjour"), Spacer()].tracking(4.0),
            Size::new(600.0, 200.0),
        );
        s.rects_of("Text")[0].width()
    };
    assert!((spaced - plain - 7.0 * 4.0).abs() < 1.0, "{spaced} vs {plain}");
}

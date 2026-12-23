//! `GeometryReader`: built during the layout at its size, with its frame in named spaces.

use std::cell::RefCell;
use std::rc::Rc;

use veka_ui::prelude::*;

#[test]
fn le_contenu_connait_sa_taille_des_la_premiere_image() {
    let seen = Rc::new(RefCell::new(Vec::<Size>::new()));
    let s2 = seen.clone();
    let view = VStack![spacing: 0;
        Rectangle().frame_height(50.0),
        GeometryReader(move |p| {
            s2.borrow_mut().push(p.size());
            Text(format!("{} × {}", p.size().width, p.size().height))
        }),
    ]
    .padding(10)
    .coordinate_space("carte");
    let mut s = Surface::new(view);
    s.resize(Size::new(300.0, 200.0), 1.0);
    s.frame();
    assert_eq!(s.texts(), vec!["280 × 130"]);
    assert_eq!(*seen.borrow().last().unwrap(), Size::new(280.0, 130.0));
    let text = s.rects_of("Text")[0];
    assert_eq!((text.x(), text.y()), (10.0, 60.0), "at the top leading corner");
    s.resize(Size::new(200.0, 200.0), 1.0);
    s.frame();
    assert_eq!(s.texts(), vec!["180 × 130"]);
}

#[test]
fn le_cadre_dans_un_espace_nomme() {
    let frames = Rc::new(RefCell::new(Vec::<Rect>::new()));
    let f = frames.clone();
    let view = VStack![
        Spacer().frame_height(40.0),
        HStack![
            Spacer().frame_width(30.0),
            GeometryReader(move |p| {
                let mut v = f.borrow_mut();
                v.clear();
                v.push(p.frame(CoordinateSpace::Local));
                v.push(p.frame(CoordinateSpace::Global));
                v.push(p.frame(CoordinateSpace::named("zone")));
                Rectangle()
            })
            .frame(50, 20),
        ]
        .padding(5)
        .coordinate_space("zone"),
        Spacer(),
    ];
    let mut s = Surface::new(view);
    s.resize(Size::new(300.0, 300.0), 1.0);
    s.frame();
    let v = frames.borrow();
    let reader = s.rects_of("GeometryReader")[0];
    assert_eq!(v[0], Rect::new(0.0, 0.0, 50.0, 20.0));
    assert_eq!(v[1], reader);
    let zone = s.rects_of("coordinateSpace")[0];
    assert_eq!(v[2].x(), reader.x() - zone.x());
    assert_eq!(v[2].y(), reader.y() - zone.y());
}

/// The content may become another kind of view from one size to the next: the old one goes.
#[test]
fn a_content_of_another_kind_takes_the_place_of_the_last() {
    let mut s = Surface::new(GeometryReader(|p| {
        if p.size().width > 250.0 {
            Text("wide").padding(4)
        } else {
            Text("narrow")
        }
    }));
    s.resize(Size::new(300.0, 200.0), 1.0);
    s.frame();
    assert_eq!(s.texts(), vec!["wide"]);
    s.resize(Size::new(200.0, 200.0), 1.0);
    s.frame();
    assert_eq!(s.texts(), vec!["narrow"]);
    s.resize(Size::new(300.0, 200.0), 1.0);
    s.frame();
    assert_eq!(s.texts(), vec!["wide"]);
}

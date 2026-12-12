//! The `Layout` trait: a flow of labels, a `.layout_value` key, and `AnyLayout` from a row to a column.

use veka_ui::prelude::*;

/// Labels side by side, going to the next line when the width runs out.
struct Flow {
    spacing: f32,
}

impl Flow {
    fn rows(&self, s: &mut LayoutSubviews, width: f32) -> Vec<(usize, Point)> {
        let (mut x, mut y, mut line) = (0.0f32, 0.0f32, 0.0f32);
        let mut out = Vec::new();
        for i in 0..s.len() {
            let v = s.size_that_fits(i, Proposal::new(None, None));
            if x > 0.0 && x + v.width > width {
                (x, y, line) = (0.0, y + line + self.spacing, 0.0);
            }
            out.push((i, Point::new(x, y)));
            x += v.width + self.spacing;
            line = line.max(v.height);
        }
        out
    }
}

impl Layout for Flow {
    type Cache = u32;

    fn name(&self) -> &'static str {
        "Flow"
    }

    fn size_that_fits(&self, p: Proposal, s: &mut LayoutSubviews, calls: &mut u32) -> Size {
        *calls += 1;
        let width = p.width.unwrap_or(f32::INFINITY);
        let mut size = Size::ZERO;
        for (i, at) in self.rows(s, width) {
            let v = s.size_that_fits(i, Proposal::new(None, None));
            size = Size::new(size.width.max(at.x + v.width), size.height.max(at.y + v.height));
        }
        size
    }

    fn place_subviews(&self, b: Rect, _: Proposal, s: &mut LayoutSubviews, _: &mut u32) {
        for (i, at) in self.rows(s, b.width()) {
            s.place(
                i,
                Point::new(b.x() + at.x, b.y() + at.y),
                Alignment2D::TOP_LEADING,
                Proposal::new(None, None),
            );
        }
    }
}

fn tag(w: f32) -> Element {
    Rectangle().frame(w, 20)
}

fn surface(view: Element, w: f32) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(w, 300.0), 1.0);
    s.frame();
    s
}

#[test]
fn les_etiquettes_passent_a_la_ligne() {
    let view = || {
        VStack![
            Flow { spacing: 10.0 }.view(vec![tag(60.0), tag(60.0), tag(60.0), tag(60.0)]),
            Spacer()
        ]
    };
    let wide = surface(view(), 400.0);
    let r = wide.rects_of("Rectangle");
    assert!(r.iter().all(|x| x.y() == r[0].y()), "one line when it fits");
    let narrow = surface(view(), 150.0);
    let r = narrow.rects_of("Rectangle");
    assert_eq!(r[1].x() - r[0].x(), 70.0);
    assert_eq!(r[2].y() - r[0].y(), 30.0, "the third goes to the next line");
    assert_eq!(r[2].x(), r[0].x());
    let flow = narrow.rects_of("Flow")[0];
    assert_eq!((flow.width(), flow.height()), (130.0, 50.0));
}

struct Weight;

impl LayoutValueKey for Weight {
    type Value = f32;
    fn default_value() -> f32 {
        1.0
    }
}

/// Columns as wide as their weight.
struct Weighted;

impl Layout for Weighted {
    type Cache = ();

    fn size_that_fits(&self, p: Proposal, _: &mut LayoutSubviews, _: &mut ()) -> Size {
        Size::new(p.width.unwrap_or(100.0), p.height.unwrap_or(20.0))
    }

    fn place_subviews(&self, b: Rect, _: Proposal, s: &mut LayoutSubviews, _: &mut ()) {
        let weights: Vec<f32> = (0..s.len()).map(|i| s.value::<Weight>(i)).collect();
        let total: f32 = weights.iter().sum();
        let mut x = b.x();
        for (i, w) in weights.into_iter().enumerate() {
            let width = b.width() * w / total;
            s.place(
                i,
                Point::new(x, b.y()),
                Alignment2D::TOP_LEADING,
                Proposal::new(Some(width), Some(b.height())),
            );
            x += width;
        }
    }
}

#[test]
fn une_cle_de_layout_par_vue() {
    let view = Weighted
        .view(vec![
            Rectangle(),
            Rectangle().layout_value::<Weight>(3.0).padding(0),
        ])
        .frame(400, 20);
    let s = surface(view, 400.0);
    let r = s.rects_of("Rectangle");
    assert_eq!((r[0].width(), r[1].width()), (100.0, 300.0));
}

#[test]
fn any_layout_passe_d_une_ligne_a_une_colonne() {
    let view = component(move || {
        let vertical = State::new(false);
        let layout = if vertical.get() {
            AnyLayout::vstack(Alignment::Leading, Some(0.0))
        } else {
            AnyLayout::hstack(Alignment::Center, Some(0.0))
        };
        VStack![
            Button("Basculer", move || vertical.set(!vertical.get())),
            layout.view(vec![tag(40.0), tag(40.0)]),
            Spacer(),
        ]
    });
    let mut s = surface(view, 300.0);
    let r = s.rects_of("Rectangle");
    assert_eq!(r[1].x() - r[0].x(), 40.0);
    let b = s.rects_of("Button")[0].center();
    s.handle(veka_ui::InputEvent::PointerDown {
        position: b,
        button: veka_ui::PointerButton::Primary,
    });
    s.handle(veka_ui::InputEvent::PointerUp {
        position: b,
        button: veka_ui::PointerButton::Primary,
    });
    s.frame();
    let r = s.rects_of("Rectangle");
    assert_eq!((r[1].x(), r[1].y() - r[0].y()), (r[0].x(), 20.0));
    assert_eq!(s.rects_of("VStackLayout").len(), 1);
}

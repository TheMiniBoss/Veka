//! `HStack` aligned on the first or last text baseline.

use veka_ui::prelude::*;

fn surface(view: Element) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(600.0, 400.0), 1.0);
    s.frame();
    s
}

/// The share of a text's height above its baseline, from two texts sharing a baseline.
fn ratio(small: Rect, big: Rect) -> f32 {
    (small.y() - big.y()) / (big.height() - small.height())
}

#[test]
fn les_textes_partagent_leur_premiere_ligne_de_base() {
    let s = surface(VStack![
        HStack![alignment: Alignment::FirstTextBaseline, spacing: 8;
            Text("Grand").font(Font::System { size: 40.0, weight: Weight::Regular }),
            Text("petit").font(Font::System { size: 14.0, weight: Weight::Regular }),
            Rectangle().frame(10, 10),
        ],
        Spacer(),
    ]);
    let t = s.rects_of("Text");
    let r = ratio(t[1], t[0]);
    assert!(r > 0.6 && r < 0.95, "baselines shared: {r}");
    let square = s.rects_of("Rectangle")[0];
    let baseline = t[0].y() + r * t[0].height();
    assert!(
        (square.max_y() - baseline).abs() < 0.5,
        "a view without text sits on the baseline"
    );
}

#[test]
fn la_derniere_ligne_de_base() {
    let s = surface(VStack![
        HStack![alignment: Alignment::LastTextBaseline, spacing: 8;
            Text("Une\ndeux\ntrois").font(Font::System { size: 30.0, weight: Weight::Regular }),
            Text("fin").font(Font::System { size: 14.0, weight: Weight::Regular }).padding(4),
        ],
        Spacer(),
    ]);
    let t = s.rects_of("Text");
    // The last line of the big text is its bottom third.
    let line = t[0].height() / 3.0;
    let r = (t[1].y() - (t[0].max_y() - line)) / (line - t[1].height());
    assert!(r > 0.6 && r < 0.95, "last baselines shared: {r}");
}

#[test]
fn un_guide_deplace_le_point_d_alignement() {
    let s = surface(VStack![
        VStack![alignment: Alignment::Leading, spacing: 4;
            Rectangle().frame(100, 10),
            Rectangle().frame(40, 10).horizontal_alignment_guide(Alignment::Leading, |d| d.width / 2.0),
        ],
        HStack![alignment: Alignment::Center, spacing: 0;
            Rectangle().frame(10, 40),
            Rectangle().frame(10, 10).vertical_alignment_guide(Alignment::Center, |_| 0.0),
        ],
        Spacer(),
    ]);
    let r = s.rects_of("Rectangle");
    // The second view's middle sits on the first one's leading edge.
    assert_eq!(r[1].x() + 20.0, r[0].x());
    // Its top sits on the center of the tall one.
    assert_eq!(r[3].y(), r[2].y() + 20.0);
}

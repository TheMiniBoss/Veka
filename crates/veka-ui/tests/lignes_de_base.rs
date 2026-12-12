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
    assert!((square.max_y() - baseline).abs() < 0.5, "a view without text sits on the baseline");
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

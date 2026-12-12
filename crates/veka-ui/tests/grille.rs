//! Step 14, PR 4: `LazyVGrid`, with fixed, flexible and adaptive columns, built lazily.

use veka_ui::prelude::*;

fn surface(view: Element, w: f32, h: f32) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(w, h), 1.0);
    s.frame();
    s
}

fn case(i: usize) -> Element {
    Text(format!("c{i}")).frame(40, 40).id(i as i64)
}

#[test]
fn les_largeurs_des_colonnes() {
    let w = grid_column_widths(&[GridItem::fixed(100.0), GridItem::flexible()], 310.0, 10.0);
    assert_eq!(w, [100.0, 200.0]);
    let w = grid_column_widths(&[GridItem::adaptive(80.0)], 350.0, 10.0);
    // (350 + 10) / (80 + 10): 4 columns of 80.
    assert_eq!(w, [80.0; 4]);
    let w = grid_column_widths(&[GridItem::adaptive(80.0)], 340.0, 10.0);
    assert_eq!(w.len(), 3, "{w:?}");
    assert!((w[0] - 106.666).abs() < 0.01);
    let w = grid_column_widths(
        &[GridItem::flexible_range(10.0, 50.0), GridItem::flexible()],
        310.0,
        10.0,
    );
    assert_eq!(w, [50.0, 250.0]);
}

#[test]
fn une_grille_adaptative_range_ses_cases_et_reste_paresseuse() {
    let s = surface(
        ScrollView![
            LazyVGrid(vec![GridItem::adaptive(80.0)], ForEach(0..10_000, |i| case(*i)))
                .spacing(10.0)
                .column_spacing(10.0)
        ],
        350.0,
        300.0,
    );
    let texts = s.texts();
    // 4 columns of 80: c0 to c3 on the first row, c4 under c0.
    let r = |t: &str| {
        let i = texts
            .iter()
            .position(|x| x == t)
            .unwrap_or_else(|| panic!("{t} in {texts:?}"));
        s.rects_of("Text")[i]
    };
    assert!(
        (r("c1").x() - r("c0").x() - 90.0).abs() < 0.5,
        "{:?} {:?}",
        r("c0"),
        r("c1")
    );
    assert!((r("c4").y() - r("c0").y() - 50.0).abs() < 0.5);
    assert!((r("c4").x() - r("c0").x()).abs() < 0.5);
    // Only the rows near the view are built.
    assert!(texts.len() < 100, "{}", texts.len());
    assert_eq!(s.rects_of("LazyVGrid").len(), 1);
}

#[test]
fn la_grille_suit_la_largeur() {
    let view = || {
        ScrollView![
            LazyVGrid(vec![GridItem::adaptive(80.0)], ForEach(0..30, |i| case(*i)))
                .spacing(0.0)
                .column_spacing(0.0)
        ]
    };
    let mut s = surface(view(), 400.0, 300.0);
    let first_row = |s: &Surface| {
        let y = s.rects_of("Text")[0].y();
        s.rects_of("Text")
            .iter()
            .filter(|r| (r.y() - y).abs() < 0.5)
            .count()
    };
    assert_eq!(first_row(&s), 5);
    s.resize(Size::new(170.0, 300.0), 1.0);
    s.frame();
    assert_eq!(first_row(&s), 2);
}

#[test]
fn an_adaptive_grid_measured_without_a_width_has_one_column() {
    // Measured for its ideal size (a flexible frame in a stack): not as many columns as infinity holds.
    let w = grid_column_widths(&[GridItem::adaptive(80.0)], f32::INFINITY, 10.0);
    assert_eq!(w.len(), 1);
}

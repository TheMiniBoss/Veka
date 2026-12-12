//! `Grid` and `GridRow`: columns as wide as their widest cell, spans, alignments, a line across.

use veka_ui::prelude::*;

fn surface(view: Element, w: f32, h: f32) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(w, h), 1.0);
    s.frame();
    s
}

fn block(w: f32, h: f32) -> Element {
    Rectangle().frame(w, h)
}

fn rects(s: &Surface) -> Vec<Rect> {
    s.rects_of("Rectangle")
}

#[test]
fn les_colonnes_prennent_la_plus_grande_cellule() {
    let g = Grid(vec![
        GridRow(vec![block(30.0, 10.0), block(50.0, 10.0)]),
        GridRow(vec![block(80.0, 20.0), block(20.0, 30.0)]),
    ]);
    let s = surface(VStack![g, Spacer()], 400.0, 300.0);
    let r = rects(&s);
    let grid = s.rects_of("Grid")[0];
    // Columns of 80 and 50, rows of 10 and 30, spaced by 8.
    assert_eq!(
        (grid.width(), grid.height()),
        (80.0 + 8.0 + 50.0, 10.0 + 8.0 + 30.0)
    );
    // Centered in their cell by default.
    assert_eq!(r[0].x() - grid.x(), 25.0);
    assert_eq!(r[1].x() - grid.x(), 88.0);
    assert_eq!(r[3].x() - grid.x(), 88.0 + 15.0);
    assert_eq!(r[3].y() - grid.y(), 18.0);
    assert_eq!(r[2].y() - grid.y(), 18.0 + 5.0);
}

#[test]
fn une_cellule_sur_plusieurs_colonnes_et_une_ligne_entiere() {
    let g = GridWith(
        Alignment2D::TOP_LEADING,
        10.0,
        4.0,
        vec![
            GridRow(vec![block(40.0, 10.0), block(40.0, 10.0), block(40.0, 10.0)]),
            Rectangle().fill(Color::Red).frame_height(2.0),
            GridRow(vec![block(20.0, 10.0).grid_cell_columns(2), block(40.0, 10.0)]),
        ],
    );
    let s = surface(VStack![g, Spacer()], 400.0, 300.0);
    let grid = s.rects_of("Grid")[0];
    assert_eq!(grid.width(), 140.0, "the line across does not widen the grid");
    let r = rects(&s);
    assert_eq!(r[3].width(), 140.0, "the line spans every column");
    assert_eq!(r[5].x() - grid.x(), 100.0, "after two columns");
    assert_eq!(r[4].x(), grid.x());
}

#[test]
fn alignement_de_colonne_et_ancre_de_cellule() {
    let g = Grid(vec![
        GridRow(vec![block(80.0, 30.0), block(80.0, 30.0)]),
        GridRow(vec![
            block(20.0, 10.0).grid_column_alignment(Alignment::Trailing),
            block(20.0, 10.0).grid_cell_anchor(Alignment2D::TOP_LEADING),
        ]),
        GridRow_aligned_bottom(),
    ]);
    let s = surface(VStack![g, Spacer()], 400.0, 300.0);
    let grid = s.rects_of("Grid")[0];
    let r = rects(&s);
    assert_eq!(r[2].max_x(), grid.x() + 80.0, "column aligned trailing");
    assert_eq!(
        (r[3].x(), r[3].y()),
        (grid.x() + 88.0, r[2].y()),
        "anchored top leading"
    );
    assert_eq!(
        r[4].max_x(),
        grid.x() + 80.0,
        "the column alignment holds for the next rows"
    );
    assert_eq!(r[4].max_y(), r[5].max_y(), "a row aligned at the bottom");
}

#[allow(non_snake_case)]
fn GridRow_aligned_bottom() -> Element {
    GridRowWith(Alignment::Trailing, vec![block(20.0, 10.0), block(20.0, 40.0)])
}

#[test]
fn une_cellule_flexible_prend_le_reste() {
    let g = Grid(vec![GridRow(vec![
        block(50.0, 10.0),
        Rectangle().frame_height(10.0),
    ])]);
    let s = surface(g, 300.0, 100.0);
    let r = rects(&s);
    assert_eq!(r[1].width(), 300.0 - 50.0 - 8.0);
}

#[test]
fn hors_d_une_grille_une_ligne_est_une_pile() {
    let s = surface(
        VStack![GridRow(vec![block(30.0, 10.0), block(30.0, 10.0)]), Spacer()],
        200.0,
        100.0,
    );
    let r = rects(&s);
    assert_eq!(r[1].x() - r[0].x(), 38.0);
}

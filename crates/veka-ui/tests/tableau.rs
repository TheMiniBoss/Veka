//! `Table` (step 14, PR 2), without a window: header, sort by a click on a title, a column resized by
//! dragging its edge, selection and alternating rows.

use std::cell::Cell;
use std::rc::Rc;

use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

#[derive(Clone)]
struct Fichier {
    nom: String,
    taille: u64,
}

fn fichiers() -> Vec<Fichier> {
    [("b.png", 30), ("a.png", 12), ("c.png", 7)]
        .into_iter()
        .map(|(n, t)| Fichier {
            nom: n.into(),
            taille: t,
        })
        .collect()
}

fn surface(view: impl View + 'static) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    s
}

fn down(s: &mut Surface, p: Point) {
    s.handle(InputEvent::PointerDown {
        position: p,
        button: PointerButton::Primary,
    });
}

fn up(s: &mut Surface, p: Point) {
    s.handle(InputEvent::PointerUp {
        position: p,
        button: PointerButton::Primary,
    });
    s.frame();
}

fn moved(s: &mut Surface, p: Point) {
    s.handle(InputEvent::PointerMoved { position: p });
    s.frame();
}

fn drag(s: &mut Surface, from: Point, to: Point) {
    moved(s, from);
    down(s, from);
    moved(s, Point::new((from.x + to.x) * 0.5, from.y));
    moved(s, to);
    up(s, to);
}

fn click(s: &mut Surface, p: Point) {
    down(s, p);
    up(s, p);
}

/// The rect of the first text that starts with `start`.
fn text_rect(s: &Surface, start: &str) -> Rect {
    let texts = s.texts();
    let rects = s.rects_of("Text");
    let i = texts
        .iter()
        .position(|t| t.starts_with(start))
        .unwrap_or_else(|| panic!("no {start:?} in {texts:?}"));
    rects[i]
}

/// The names in the order shown.
fn noms(s: &Surface) -> Vec<String> {
    s.texts().into_iter().filter(|t| t.ends_with(".png")).collect()
}

fn table(choisi: State<Option<Key>>) -> TableView<Fichier> {
    Table(
        fichiers(),
        |f: &Fichier| Key::from(f.nom.as_str()),
        vec![
            TableColumn("Nom", |f: &Fichier| Text(f.nom.clone())).sort_by(|a, b| a.nom.cmp(&b.nom)),
            TableColumn("Taille", |f: &Fichier| Text(f.taille.to_string()))
                .sort_by_key(|f: &Fichier| f.taille),
        ],
    )
    .selection(choisi)
}

fn handed(cell: &Rc<Cell<Option<State<Option<Key>>>>>) -> State<Option<Key>> {
    let s = State::new(None::<Key>);
    cell.set(Some(s));
    s
}

#[test]
fn un_clic_sur_un_titre_trie_et_un_second_inverse() {
    let cell = Rc::new(Cell::new(None));
    let c = cell.clone();
    let mut s = surface(component(move || table(handed(&c))));
    assert_eq!(noms(&s), ["b.png", "a.png", "c.png"]);

    let p = text_rect(&s, "Nom").center();
    click(&mut s, p);
    assert_eq!(noms(&s), ["a.png", "b.png", "c.png"]);
    assert!(s.texts().contains(&"Nom ▲".to_string()));

    let p = text_rect(&s, "Nom").center();
    click(&mut s, p);
    assert_eq!(noms(&s), ["c.png", "b.png", "a.png"]);
    assert!(s.texts().contains(&"Nom ▼".to_string()));

    let p = text_rect(&s, "Taille").center();
    click(&mut s, p);
    assert_eq!(noms(&s), ["c.png", "a.png", "b.png"]);
}

#[test]
fn un_tri_garde_dans_l_app() {
    let mut s = surface(component(|| {
        let tri = State::new(Some(TableSort {
            column: 1,
            ascending: false,
        }));
        Table(
            fichiers(),
            |f: &Fichier| Key::from(f.nom.as_str()),
            vec![
                TableColumn("Nom", |f: &Fichier| Text(f.nom.clone())),
                TableColumn("Taille", |f: &Fichier| Text(f.taille.to_string()))
                    .sort_by_key(|f: &Fichier| f.taille),
            ],
        )
        .sort_order(tri)
    }));
    assert_eq!(noms(&s), ["b.png", "a.png", "c.png"]);
    // "Nom" has no comparison: a click does nothing.
    let p = text_rect(&s, "Nom").center();
    click(&mut s, p);
    assert_eq!(noms(&s), ["b.png", "a.png", "c.png"]);
}

#[test]
fn le_bord_d_une_colonne_se_tire() {
    let mut s = surface(component(|| {
        Table(
            fichiers(),
            |f: &Fichier| Key::from(f.nom.as_str()),
            vec![
                TableColumn("Nom", |f: &Fichier| Text(f.nom.clone())).width_range(60.0, 120.0, 200.0),
                TableColumn("Taille", |f: &Fichier| Text(f.taille.to_string())),
            ],
        )
    }));
    let before = text_rect(&s, "Taille").x();
    let cell_before = text_rect(&s, "30").x();
    // The handle sits between the two titles.
    let edge = s.rects_of("TableColumnHandle")[0].center();
    moved(&mut s, edge);
    assert_eq!(s.cursor(), veka_foundation::Cursor::ResizeHorizontal);
    drag(&mut s, edge, Point::new(edge.x + 40.0, edge.y));
    let after = text_rect(&s, "Taille").x();
    assert!((after - before - 40.0).abs() < 0.5, "{before} -> {after}");
    // The cells follow the header.
    assert!((text_rect(&s, "30").x() - cell_before - 40.0).abs() < 0.5);

    // Up to its maximum only.
    let edge = Point::new(edge.x + 40.0, edge.y);
    drag(&mut s, edge, Point::new(edge.x + 300.0, edge.y));
    let max = text_rect(&s, "Taille").x();
    assert!((max - before - 80.0).abs() < 0.5, "{before} -> {max}");
}

#[test]
fn une_ligne_se_choisit_et_les_lignes_alternent() {
    let cell = Rc::new(Cell::new(None));
    let c = cell.clone();
    let mut s = surface(component(move || table(handed(&c))));
    let choisi = cell.get().unwrap();
    let p = text_rect(&s, "a.png").center();
    click(&mut s, p);
    assert_eq!(choisi.get(), Some(Key::from("a.png")));
    assert_eq!(s.rects_of("ListRow").len(), 3);
}

/// #2 of the KrampusEngine audit: columns with weights share the width left by the fixed ones.
#[test]
fn des_colonnes_se_partagent_la_place_selon_leur_poids() {
    let mut s = surface(component(|| {
        Table(
            fichiers(),
            |f: &Fichier| Key::from(f.nom.as_str()),
            vec![
                TableColumn("Nom", |f: &Fichier| Text(f.nom.clone())).weight(2.0),
                TableColumn("Taille", |f: &Fichier| Text(f.taille.to_string())).weight(1.0),
                TableColumn("Type", |_: &Fichier| Text("png")).width(50),
            ],
        )
    }));
    let nom = text_rect(&s, "Nom").x();
    let taille = text_rect(&s, "Taille").x();
    let kind = text_rect(&s, "Type").x();
    // The width of a column: from its title to the next one's.
    let (a, b) = (taille - nom, kind - taille);
    assert!(((a - 16.0) / (b - 16.0) - 2.0).abs() < 0.05, "{a} {b}");
    // The fixed column keeps its width at the end of the row.
    assert!(kind > 300.0, "{kind}");
    // The cells follow the header.
    assert!((text_rect(&s, "30").x() - taille).abs() < 0.5);

    // Dragging the edge of a stretched column changes its weight: it grows by the distance.
    let edge = s.rects_of("TableColumnHandle")[0].center();
    drag(&mut s, edge, Point::new(edge.x + 30.0, edge.y));
    let after = text_rect(&s, "Taille").x();
    assert!((after - taille - 30.0).abs() < 1.0, "{taille} -> {after}");
    // The table is still as wide: the fixed column has not moved.
    assert!((text_rect(&s, "Type").x() - kind).abs() < 0.5);
}

#[test]
fn les_largeurs_par_poids() {
    use veka_ui::views::{ColumnSize, table_column_widths};
    let w = table_column_widths(
        &[
            ColumnSize::Weighted {
                weight: 1.0,
                min: 40.0,
            },
            ColumnSize::Weighted {
                weight: 3.0,
                min: 40.0,
            },
            ColumnSize::Fixed(100.0),
        ],
        // Two gaps of a handle (8) and a gap (8).
        432.0,
    );
    assert_eq!(w, vec![75.0, 225.0, 100.0]);
    // A column whose share is under its minimum keeps it; the other takes the rest.
    let w = table_column_widths(
        &[
            ColumnSize::Weighted {
                weight: 1.0,
                min: 80.0,
            },
            ColumnSize::Weighted {
                weight: 9.0,
                min: 40.0,
            },
        ],
        216.0,
    );
    assert_eq!(w, vec![80.0, 120.0]);
}

/// A table built from `sizes` (or the declared widths): two stretched columns and a resizable one.
fn sized_table(
    sizes: Option<Vec<TableColumnSize>>,
    seen: Rc<std::cell::RefCell<Vec<TableColumnSize>>>,
) -> Element {
    let s = sizes.unwrap_or_else(|| {
        vec![
            TableColumnSize {
                width: 0.0,
                weight: 2.0,
            },
            TableColumnSize {
                width: 0.0,
                weight: 1.0,
            },
            TableColumnSize {
                width: 80.0,
                weight: 0.0,
            },
        ]
    });
    Table(
        fichiers(),
        |f: &Fichier| Key::from(f.nom.as_str()),
        vec![
            TableColumn("Nom", |f: &Fichier| Text(f.nom.clone())).weight(s[0].weight),
            TableColumn("Taille", |f: &Fichier| Text(f.taille.to_string())).weight(s[1].weight),
            TableColumn("Type", |_: &Fichier| Text("png")).width_range(40.0, s[2].width, 300.0),
        ],
    )
    .on_column_resize(move |sizes| *seen.borrow_mut() = sizes.to_vec())
}

/// #1 of the audit of 0.17.0: the sizes of the columns after a resize, to keep them and restore the table.
#[test]
fn les_tailles_des_colonnes_se_gardent() {
    let seen = Rc::new(std::cell::RefCell::new(Vec::new()));
    let s2 = seen.clone();
    let mut s = surface(component(move || sized_table(None, s2.clone())));
    assert!(seen.borrow().is_empty());
    // A stretched column and the fixed one resized: told at each release.
    let edge = s.rects_of("TableColumnHandle")[0].center();
    drag(&mut s, edge, Point::new(edge.x + 30.0, edge.y));
    let first = seen.borrow().clone();
    assert_eq!(first.len(), 3, "{first:?}");
    assert!(first[0].weight > 2.0 && first[1].weight == 1.0, "{first:?}");
    assert!(first[0].width > 0.0 && first[1].width > 0.0, "{first:?}");
    let edge = s.rects_of("TableColumnHandle")[1].center();
    drag(&mut s, edge, Point::new(edge.x - 20.0, edge.y));
    let sizes = seen.borrow().clone();
    assert_eq!(
        sizes[2],
        TableColumnSize {
            width: 80.0,
            weight: 0.0
        },
        "{sizes:?}"
    );
    let shown = |s: &Surface| ["Taille", "Type"].map(|t| text_rect(s, t).x());
    let before = shown(&s);

    // Given back as widths and weights, they draw the same table.
    let again = Rc::new(std::cell::RefCell::new(Vec::new()));
    let restored = surface(component(move || sized_table(Some(sizes.clone()), again.clone())));
    let after = shown(&restored);
    for (a, b) in before.iter().zip(after) {
        assert!((a - b).abs() < 0.5, "{before:?} -> {after:?}");
    }
}

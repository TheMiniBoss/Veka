//! `Table`: rows in columns, with a fixed header, columns resized by dragging their edge, a sort by clicking
//! a header, alternating rows and the selection of a `List` (whose lazy rows it uses).
//!
//! ```
//! # use veka_ui::prelude::*;
//! #[derive(Clone)]
//! struct Fichier { nom: String, taille: u64 }
//! # fn vue() -> impl View {
//! component(|| {
//!     let choisi = State::new(None::<Key>);
//!     let fichiers = vec![Fichier { nom: "a.png".into(), taille: 12 }];
//!     Table(fichiers, |f: &Fichier| Key::from(f.nom.as_str()), vec![
//!         TableColumn("Nom", |f: &Fichier| Text(f.nom.clone())).sort_by(|a, b| a.nom.cmp(&b.nom)),
//!         TableColumn("Taille", |f: &Fichier| Text(f.taille.to_string())).width(80),
//!     ])
//!     .selection(choisi)
//! })
//! # }
//! ```

use std::cmp::Ordering;
use std::rc::Rc;

use veka_colora::Token;
use veka_foundation::{Cursor, Point, Rect};

use crate::element::{Element, Key, View, component};
use crate::env::Font;
use crate::layout::{Alignment, Axis, Flex, FlexFrame, Frame};
use crate::state::State;
use crate::views::{DragGesture, ForEach, ListSelection, Rectangle, Text, list, stack};

/// The space between the edge of the table and the first column, as in a `List` row.
const EDGE: f32 = 12.0;
/// The width of the handle between two headers.
const HANDLE: f32 = 8.0;
/// The space between two columns.
const GAP: f32 = 8.0;

/// A column of a [`Table`]: its title, how a row shows in it, its width, and how rows compare in it.
pub struct TableColumn<T> {
    title: String,
    cell: Rc<dyn Fn(&T) -> Element>,
    width: f32,
    min: f32,
    max: f32,
    compare: Option<Rc<dyn Fn(&T, &T) -> Ordering>>,
}

impl<T> Clone for TableColumn<T> {
    fn clone(&self) -> Self {
        TableColumn {
            title: self.title.clone(),
            cell: self.cell.clone(),
            width: self.width,
            min: self.min,
            max: self.max,
            compare: self.compare.clone(),
        }
    }
}

/// A column titled `title`, where each row shows as `cell(row)`. 120 points wide, from 40 to 1000.
#[allow(non_snake_case)]
pub fn TableColumn<T: 'static>(title: impl Into<String>, cell: impl Fn(&T) -> Element + 'static) -> TableColumn<T> {
    TableColumn {
        title: title.into(),
        cell: Rc::new(cell),
        width: 120.0,
        min: 40.0,
        max: 1000.0,
        compare: None,
    }
}

impl<T: 'static> TableColumn<T> {
    /// A fixed width: it cannot be resized.
    pub fn width(mut self, width: impl crate::views::Length) -> Self {
        let w = width.points();
        (self.width, self.min, self.max) = (w, w, w);
        self
    }

    /// Its width at first, and how far it can be resized.
    pub fn width_range(mut self, min: f32, ideal: f32, max: f32) -> Self {
        (self.min, self.width, self.max) = (min, ideal.clamp(min, max.max(min)), max.max(min));
        self
    }

    /// A click on its header sorts the rows with `compare` (again: the other way).
    pub fn sort_by(mut self, compare: impl Fn(&T, &T) -> Ordering + 'static) -> Self {
        self.compare = Some(Rc::new(compare));
        self
    }

    /// A click on its header sorts the rows by `key(row)`.
    pub fn sort_by_key<K: Ord>(self, key: impl Fn(&T) -> K + 'static) -> Self {
        self.sort_by(move |a, b| key(a).cmp(&key(b)))
    }
}

/// The sort of a table: the column and the direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TableSort {
    pub column: usize,
    pub ascending: bool,
}

/// Rows in columns, like SwiftUI's `Table`: `Table(rows, |r| key, columns)`. Build it with [`Table`].
pub struct TableView<T> {
    rows: Rc<Vec<T>>,
    id: Rc<dyn Fn(&T) -> Key>,
    columns: Rc<Vec<TableColumn<T>>>,
    selection: ListSelection,
    sort: Option<crate::views::Bind<Option<TableSort>>>,
    alternating: bool,
}

/// A table of `rows`, each known by `id(row)` (for the selection), shown in `columns`.
#[allow(non_snake_case)]
pub fn Table<T: Clone + 'static>(
    rows: impl IntoIterator<Item = T>,
    id: impl Fn(&T) -> Key + 'static,
    columns: Vec<TableColumn<T>>,
) -> TableView<T> {
    TableView {
        rows: Rc::new(rows.into_iter().collect()),
        id: Rc::new(id),
        columns: Rc::new(columns),
        selection: ListSelection::None,
        sort: None,
        alternating: true,
    }
}

impl<T: Clone + 'static> TableView<T> {
    /// The selected rows, as in a `List` (`State<Option<Key>>` or `State<HashSet<Key>>`).
    pub fn selection(mut self, selection: impl Into<ListSelection>) -> Self {
        self.selection = selection.into();
        self
    }

    /// The sort, kept in a state of the app (otherwise the table keeps it itself).
    pub fn sort_order(mut self, sort: impl Into<crate::views::Bind<Option<TableSort>>>) -> Self {
        self.sort = Some(sort.into());
        self
    }

    /// Every other row shaded (`true` by default).
    pub fn alternating_rows(mut self, on: bool) -> Self {
        self.alternating = on;
        self
    }
}

/// The handle of a resizable column: it takes the pointer over its whole width and shows the left-right
/// arrows.
#[derive(Debug, PartialEq)]
struct ResizeHandle;

impl crate::primitive::Primitive for ResizeHandle {
    fn name(&self) -> &'static str {
        "TableColumnHandle"
    }

    fn hits_before_children(&self, _state: &dyn std::any::Any, rect: Rect, p: Point) -> bool {
        rect.contains(p)
    }

    fn cursor_at(&self, _state: &dyn std::any::Any, rect: Rect, p: Point) -> Option<Cursor> {
        rect.contains(p).then_some(Cursor::ResizeHorizontal)
    }
}

/// A cell of `width` (flexible when the column has no maximum), its content on the leading side.
fn cell(content: Element, width: f32, flexible: bool) -> Element {
    if flexible {
        content.wrap(FlexFrame {
            width: Flex::new().min(width).max(f32::INFINITY),
            height: Flex::new(),
            alignment: Alignment::Leading,
        })
    } else {
        content.wrap(Frame {
            width: Some(width),
            height: None,
            alignment: Alignment::Leading,
        })
    }
}

impl<T: Clone + 'static> View for TableView<T> {
    fn into_element(self) -> Element {
        let TableView {
            rows,
            id,
            columns,
            selection,
            sort,
            alternating,
        } = self;
        component(move || {
            let widths = State::new(columns.iter().map(|c| c.width).collect::<Vec<f32>>());
            let own_sort = State::new(None::<TableSort>);
            // The width of the column being resized when the drag began (negative: no drag).
            let start = State::new(-1.0f32);
            let sort = sort.clone().unwrap_or_else(|| own_sort.into());
            let current = (sort.get)();
            let w = widths.get();
            let last = columns.len().saturating_sub(1);
            let flex: Rc<Vec<bool>> = Rc::new(
                (0..columns.len()).map(|i| i == last && columns[i].max >= 1000.0).collect(),
            );

            // The header: titles, a sort arrow, and handles to resize.
            let mut head = Vec::new();
            for (i, c) in columns.iter().enumerate() {
                let arrow = match current {
                    Some(s) if s.column == i => {
                        if s.ascending {
                            " ▲"
                        } else {
                            " ▼"
                        }
                    }
                    _ => "",
                };
                let mut title = Text(format!("{}{arrow}", c.title))
                    .font(Font::Subheadline)
                    .foreground(Token::Gray);
                if c.compare.is_some() {
                    let set = sort.set.clone();
                    title = title.on_tap(move || {
                        let ascending = !matches!(current, Some(s) if s.column == i && s.ascending);
                        set(Some(TableSort { column: i, ascending }));
                    });
                }
                head.push(cell(title, w[i], flex[i]));
                if i < last {
                    let resizable = c.min < c.max;
                    let mut handle = stack(
                        Axis::Depth,
                        None,
                        vec![Rectangle().fill(Token::Separator).frame(1, 14)],
                    )
                    .frame(HANDLE, 18);
                    if resizable {
                        let (min, max) = (c.min, c.max);
                        handle = handle.wrap(ResizeHandle).gesture(
                            DragGesture::new()
                                .minimum_distance(0.0)
                                .on_changed(move |v| {
                                    let mut all = widths.get();
                                    if start.get() < 0.0 {
                                        start.set(all[i]);
                                    }
                                    all[i] = (start.get() + v.translation.x).clamp(min, max);
                                    widths.set(all);
                                })
                                .on_ended(move |_| start.set(-1.0)),
                        );
                    }
                    head.push(handle);
                }
            }
            let header = stack(Axis::Horizontal, Some(GAP / 2.0), head)
                .padding_insets(veka_foundation::Insets::new(6.0, EDGE, 6.0, EDGE));

            // The rows, sorted.
            let mut order: Vec<usize> = (0..rows.len()).collect();
            if let Some(s) = current
                && let Some(cmp) = columns.get(s.column).and_then(|c| c.compare.clone())
            {
                order.sort_by(|&a, &b| {
                    let o = cmp(&rows[a], &rows[b]);
                    if s.ascending { o } else { o.reverse() }
                });
            }
            let (rows2, columns2, id2, flex2, w2) = (rows.clone(), columns.clone(), id.clone(), flex.clone(), w.clone());
            let body = ForEach::from_fn(order.len(), move |k| {
                let row = &rows2[order[k]];
                let mut cells = Vec::new();
                for (i, c) in columns2.iter().enumerate() {
                    cells.push(cell((c.cell)(row), w2[i], flex2[i]));
                    if i < last {
                        cells.push(Rectangle().fill(veka_foundation::Color::Clear).frame(HANDLE, 1));
                    }
                }
                let mut e = stack(Axis::Horizontal, Some(GAP / 2.0), cells);
                e.key = Some(id2(row));
                e
            });
            let table = list(selection.clone(), vec![crate::views::ListPart::Rows(body)])
                .alternating_row_backgrounds(alternating);
            stack(
                Axis::Vertical,
                Some(0.0),
                vec![header, crate::views::Divider(), table],
            )
        })
    }
}

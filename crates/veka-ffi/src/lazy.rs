//! Les piles paresseuses et les listes (étape 11) : `veka_lazy_vstack`, `veka_lazy_hstack`,
//! `veka_for_each`, `veka_list` et `veka_section`, plus les piles alignées.

use std::ffi::{c_char, c_void};
use std::rc::Rc;

use veka_ui::schema::{Params, Value};
use veka_ui::views::ForEach;

use crate::{VekaContext, VekaElement, boxed, build_boxed, context, guard, string, take, take_all};

fn num(v: f32) -> Value {
    Value::Float(v as f64)
}

/// Construit la ligne `index` d'un `veka_for_each`. Renvoie un élément (consommé par Veka).
pub type VekaRowFn =
    Option<unsafe extern "C" fn(cx: *mut VekaContext, index: usize, user: *mut c_void) -> *mut VekaElement>;

/// `count` lignes construites à la demande par `row(cx, i, user)`, à mettre dans `veka_lazy_vstack` ou
/// `veka_lazy_hstack` : seules les lignes proches de la zone visible sont construites, au moment où elles
/// vont se voir. `user` doit rester valide tant que la vue existe.
#[unsafe(no_mangle)]
pub extern "C" fn veka_for_each(count: usize, row: VekaRowFn, user: *mut c_void) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        let row = row.ok_or("veka_for_each : fonction NULL")?;
        let user = user as usize;
        let rows = ForEach::from_fn(count, move |i| {
            // SAFETY : fonction et `user` fournis par le C, valides tant que la vue existe.
            let e = unsafe { row(context(), i, user as *mut c_void) };
            // SAFETY : élément rendu par le C (contrat de l'API).
            unsafe { take(e) }.unwrap_or_else(|_| {
                crate::set_error("veka_for_each : la ligne est NULL");
                veka_ui::views::Text("")
            })
        });
        Ok(boxed(rows.into_element()))
    })
}

unsafe fn lazy(name: &str, spacing: f32, items: *const *mut VekaElement, count: usize) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY : contrat de l'API.
        let children = unsafe { take_all(items, count) }?;
        let params = Params::new().with("spacing", num(spacing));
        build_boxed(name, params, children)
    })
}

/// Pile verticale paresseuse : dans une `veka_scroll_view`, seules les lignes proches de la zone visible
/// sont construites. Les `count` éléments (des vues ou des `veka_for_each`) sont consommés.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_lazy_vstack(
    spacing: f32,
    items: *const *mut VekaElement,
    count: usize,
) -> *mut VekaElement {
    // SAFETY : contrat de l'API.
    unsafe { lazy("LazyVStack", spacing, items, count) }
}

/// Pile horizontale paresseuse. Les `count` éléments sont consommés.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_lazy_hstack(
    spacing: f32,
    items: *const *mut VekaElement,
    count: usize,
) -> *mut VekaElement {
    // SAFETY : contrat de l'API.
    unsafe { lazy("LazyHStack", spacing, items, count) }
}

/// L'alignement des enfants d'une pile sur l'axe croisé (pour une pile horizontale : `Leading` est le
/// haut et `Trailing` le bas).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaAlignment {
    Leading,
    Center,
    Trailing,
}

impl VekaAlignment {
    fn name(self) -> &'static str {
        match self {
            VekaAlignment::Leading => "leading",
            VekaAlignment::Center => "center",
            VekaAlignment::Trailing => "trailing",
        }
    }
}

unsafe fn aligned(
    name: &str,
    spacing: f32,
    alignment: VekaAlignment,
    items: *const *mut VekaElement,
    count: usize,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY : contrat de l'API.
        let children = unsafe { take_all(items, count) }?;
        let params = Params::new()
            .with("spacing", num(spacing))
            .with("alignment", Value::Enum(Rc::from(alignment.name())));
        build_boxed(name, params, children)
    })
}

/// Pile verticale dont les enfants sont alignés à gauche, au centre ou à droite. Les `count` éléments
/// sont consommés.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_vstack_aligned(
    spacing: f32,
    alignment: VekaAlignment,
    items: *const *mut VekaElement,
    count: usize,
) -> *mut VekaElement {
    // SAFETY : contrat de l'API.
    unsafe { aligned("VStack", spacing, alignment, items, count) }
}

/// Pile horizontale dont les enfants sont alignés en haut, au centre ou en bas. Les `count` éléments
/// sont consommés.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_hstack_aligned(
    spacing: f32,
    alignment: VekaAlignment,
    items: *const *mut VekaElement,
    count: usize,
) -> *mut VekaElement {
    // SAFETY : contrat de l'API.
    unsafe { aligned("HStack", spacing, alignment, items, count) }
}

/// Une liste qui défile et ne construit que les lignes visibles, avec des filets entre les lignes.
/// `selection` est un état entier (ou NULL : pas de sélection) qui vaut l'identité de la ligne choisie
/// (son `veka_id`, sinon sa place), ou -1 quand rien n'est choisi. Les `count` éléments (des
/// `veka_for_each`, des `veka_section` ou des vues) sont consommés.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_list(
    selection: *mut crate::VekaState,
    items: *const *mut VekaElement,
    count: usize,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY : contrat de l'API.
        let children = unsafe { take_all(items, count) }?;
        let mut params = Params::new();
        if !selection.is_null() {
            params = params.with(
                "selection",
                Value::Binding(crate::keyboard::int_binding(selection)?),
            );
        }
        build_boxed("List", params, children)
    })
}

/// Une section de `veka_list` : un titre au-dessus des lignes et un texte en dessous (NULL : aucun).
/// Les `count` éléments sont consommés.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_section(
    header: *const c_char,
    footer: *const c_char,
    items: *const *mut VekaElement,
    count: usize,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY : contrat de l'API.
        let children = unsafe { take_all(items, count) }?;
        let mut params = Params::new();
        if !header.is_null() {
            // SAFETY : contrat de l'API.
            let h = unsafe { string(header, "veka_section") }?;
            params = params.with("header", Value::String(Rc::from(h)));
        }
        if !footer.is_null() {
            // SAFETY : contrat de l'API.
            let f = unsafe { string(footer, "veka_section") }?;
            params = params.with("footer", Value::String(Rc::from(f)));
        }
        build_boxed("Section", params, children)
    })
}

/// L'apparence des listes.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaListStyle {
    /// Les lignes d'un bord à l'autre (par défaut).
    Plain,
    /// Chaque section dans un groupe aux coins arrondis.
    Inset,
    /// The rows of a sidebar: no lines between them, the chosen one a capsule.
    Sidebar,
}

/// Le style des listes du sous-arbre.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_list_style(
    element: *mut VekaElement,
    style: VekaListStyle,
) -> *mut VekaElement {
    let v = match style {
        VekaListStyle::Plain => "plain",
        VekaListStyle::Inset => "inset",
        VekaListStyle::Sidebar => "sidebar",
    };
    let params = Params::new().with("style", Value::Enum(Rc::from(v)));
    // SAFETY : contrat de l'API.
    unsafe { crate::elements::modify(element, "listStyle", params) }
}

/// Reçoit les identités des lignes à effacer (`count` entiers, valides pendant l'appel).
pub type VekaDeleteFn =
    Option<unsafe extern "C" fn(cx: *mut VekaContext, ids: *const i64, count: usize, user: *mut c_void)>;

/// Suppr (ou ⌫) dans une liste du sous-arbre appelle `callback` avec les identités des lignes choisies,
/// dans l'ordre. Les lignes identifiées par un texte (en `.vk`) ne sont pas passées.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_on_delete(
    element: *mut VekaElement,
    callback: VekaDeleteFn,
    user: *mut c_void,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY : contrat de l'API.
        let e = unsafe { take(element) }?;
        let callback = callback.ok_or("veka_on_delete : fonction NULL")?;
        let user = user as usize;
        Ok(boxed(e.on_delete(move |keys| {
            let ids: Vec<i64> = keys
                .iter()
                .filter_map(|k| match k {
                    veka_ui::Key::Int(i) => Some(*i),
                    veka_ui::Key::Str(_) => None,
                })
                .collect();
            // SAFETY : fonction et `user` fournis par le C, valides tant que la vue existe.
            unsafe { callback(context(), ids.as_ptr(), ids.len(), user as *mut c_void) };
        })))
    })
}

/// How a column of a `veka_lazy_vgrid` takes its width.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaGridItemKind {
    /// Always `min` wide.
    Fixed,
    /// A share of the width left, between `min` and `max`.
    Flexible,
    /// As many columns as fit, each between `min` and `max`.
    Adaptive,
}

/// A column of a `veka_lazy_vgrid` (`max` ≤ 0: no limit).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaGridItem {
    pub kind: VekaGridItemKind,
    pub min: f32,
    pub max: f32,
}

/// A lazy vertical grid: the `count` elements (views or `veka_for_each`, consumed) fill rows of the
/// `column_count` columns; in a `veka_scroll_view`, only the rows near the visible part are built.
/// `spacing` is between rows, `column_spacing` between columns.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_lazy_vgrid(
    columns: *const VekaGridItem,
    column_count: usize,
    spacing: f32,
    column_spacing: f32,
    items: *const *mut VekaElement,
    count: usize,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let children = unsafe { take_all(items, count) }?;
        if columns.is_null() || column_count == 0 {
            return Err("veka_lazy_vgrid: no column".into());
        }
        // SAFETY: `column_count` columns (contract of the API).
        let columns = unsafe { std::slice::from_raw_parts(columns, column_count) };
        let max = |m: f32| if m > 0.0 { m } else { f32::INFINITY };
        let columns = columns
            .iter()
            .map(|c| match c.kind {
                VekaGridItemKind::Fixed => veka_ui::views::GridItem::fixed(c.min),
                VekaGridItemKind::Flexible => veka_ui::views::GridItem::flexible_range(c.min, max(c.max)),
                VekaGridItemKind::Adaptive => veka_ui::views::GridItem::adaptive_range(c.min, max(c.max)),
            })
            .collect();
        let cells = ForEach::chain(children.into_iter().map(ForEach::from_child).collect());
        let grid = veka_ui::views::LazyVGrid(columns, cells)
            .spacing(spacing)
            .column_spacing(column_spacing);
        Ok(boxed(veka_ui::View::into_element(grid)))
    })
}

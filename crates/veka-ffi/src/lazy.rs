//! Les piles paresseuses (étape 11) : `veka_lazy_vstack`, `veka_lazy_hstack` et `veka_for_each`.

use std::ffi::c_void;

use veka_ui::schema::{Params, Value};
use veka_ui::views::ForEach;

use crate::{VekaContext, VekaElement, boxed, build_boxed, context, guard, take, take_all};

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

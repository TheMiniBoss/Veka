//! Les panneaux : `veka_hsplit_view`, `veka_vsplit_view`, `veka_disclosure_group` et `veka_outline_group`.

use std::ffi::{c_char, c_void};

use veka_ui::views::{self, Bind};
use veka_ui::{Element, Key, View};

use crate::lazy::VekaRowFn;
use crate::state::state;
use crate::{VekaElement, VekaState, boxed, context, guard, string, take, take_all};

/// Des panneaux côte à côte, séparés par des poignées que l'on glisse. Les `count` éléments sont
/// consommés. `.frame(minWidth:…)` (par `veka_modifier`) règle chaque panneau.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_hsplit_view(items: *const *mut VekaElement, count: usize) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY : contrat de l'API.
        let children = unsafe { take_all(items, count) }?;
        Ok(boxed(views::HSplitView(children)))
    })
}

/// Des panneaux l'un sous l'autre, séparés par des poignées. Les `count` éléments sont consommés.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_vsplit_view(items: *const *mut VekaElement, count: usize) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY : contrat de l'API.
        let children = unsafe { take_all(items, count) }?;
        Ok(boxed(views::VSplitView(children)))
    })
}

/// Told the new shares of a split view's panels (`count`, valid during the call) when the person releases
/// a handle.
pub type VekaFractionsFn = Option<
    unsafe extern "C" fn(cx: *mut crate::VekaContext, fractions: *const f32, count: usize, user: *mut c_void),
>;

/// A split view whose shares are kept by the app (to save a layout): side by side, or one under the other
/// when `vertical`. `fractions` (NULL: their ideal sizes) gives the share of each of the `count` panels
/// (consumed), applied each time it changes; `changed` (may be NULL) gets the new shares when the person
/// releases a handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_split_view_fractions(
    vertical: bool,
    items: *const *mut VekaElement,
    count: usize,
    fractions: *const f32,
    changed: VekaFractionsFn,
    user: *mut c_void,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let children = unsafe { take_all(items, count) }?;
        let axis = if vertical {
            veka_ui::Axis::Vertical
        } else {
            veka_ui::Axis::Horizontal
        };
        let given = if fractions.is_null() {
            Vec::new()
        } else {
            // SAFETY: `count` floats, per the contract.
            unsafe { std::slice::from_raw_parts(fractions, count) }.to_vec()
        };
        let user = user as usize;
        Ok(boxed(views::split_view_fractions(
            axis,
            children,
            given,
            move |f| {
                if let Some(changed) = changed {
                    // SAFETY: function and `user` given by the C.
                    unsafe { changed(context(), f.as_ptr(), f.len(), user as *mut c_void) }
                }
            },
        )))
    })
}

/// Un titre qui montre ou cache `content` (consommé). `is_expanded` : un état booléen qui garde
/// l'ouverture ; NULL : le groupe la garde lui-même, replié au départ.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_disclosure_group(
    title: *const c_char,
    is_expanded: *mut VekaState,
    content: *mut VekaElement,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY : contrat de l'API.
        let title = unsafe { string(title, "titre") }?;
        let content = unsafe { take(content) }?;
        let mut group = views::DisclosureGroup(title, vec![content]);
        if !is_expanded.is_null() {
            let s = state::<bool>(is_expanded)?;
            group = group.is_expanded(Bind::from(s));
        }
        Ok(boxed(group.into_element()))
    })
}

/// Un arbre dont chaque nœud se déplie. `parents` donne, pour chacun des `count` nœuds, le numéro de
/// son parent, ou -1 pour un nœud du premier niveau. `row(cx, i, user)` construit la ligne du nœud `i`
/// (seuls les nœuds dépliés sont construits). `user` doit rester valide tant que la vue existe.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_outline_group(
    parents: *const i32,
    count: usize,
    row: VekaRowFn,
    user: *mut c_void,
) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe {
        outline(
            parents,
            count,
            row,
            user,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    }
}

/// `veka_outline_group` with more: `selection`, an integer state holding the chosen node (its number, -1:
/// none), shows the tree in a list whose rows are chosen with a click or the arrows; `expanded`, `count`
/// booleans that say which nodes are open, read and written by the view (`NULL`: the view keeps them,
/// closed at first); `reveal`, an integer state: when the code puts a node's number in it, its parents
/// open and the list scrolls to it, then it goes back to -1. Each may be NULL. `expanded` and `user`
/// must stay valid as long as the view exists; a change made to `expanded` by the C code shows at the next
/// change of a state.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_outline_group_ex(
    parents: *const i32,
    count: usize,
    row: VekaRowFn,
    user: *mut c_void,
    selection: *mut VekaState,
    expanded: *mut bool,
    reveal: *mut VekaState,
) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe { outline(parents, count, row, user, selection, expanded, reveal) }
}

unsafe fn outline(
    parents: *const i32,
    count: usize,
    row: VekaRowFn,
    user: *mut c_void,
    selection: *mut VekaState,
    expanded: *mut bool,
    reveal: *mut VekaState,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        let row = row.ok_or("veka_outline_group : fonction NULL")?;
        if parents.is_null() && count > 0 {
            return Err("veka_outline_group : parents NULL".into());
        }
        // SAFETY : `count` entiers valides (contrat de l'API).
        let parents: Vec<i32> = (0..count).map(|i| unsafe { *parents.add(i) }).collect();
        if let Some(bad) = parents.iter().find(|&&p| p >= count as i32 || p < -1) {
            return Err(format!("veka_outline_group : parent {bad} hors de 0..{count}"));
        }
        let mut kids: Vec<Vec<usize>> = vec![Vec::new(); count];
        let mut roots = Vec::new();
        for (i, &p) in parents.iter().enumerate() {
            match usize::try_from(p) {
                Ok(p) if p == i => {
                    return Err(format!("veka_outline_group : le nœud {i} est son propre parent"));
                }
                Ok(p) => kids[p].push(i),
                Err(_) => roots.push(i),
            }
        }
        let user = user as usize;
        let group = views::OutlineGroup(
            roots,
            move |&i: &usize| kids[i].clone(),
            move |&i: &usize| -> Element {
                // SAFETY : fonction et `user` fournis par le C, valides tant que la vue existe.
                let e = unsafe { row(context(), i, user as *mut c_void) };
                // SAFETY : élément rendu par le C (contrat de l'API).
                unsafe { take(e) }.unwrap_or_else(|_| {
                    crate::set_error("veka_outline_group : la ligne est NULL");
                    views::Text("")
                })
            },
        )
        // Le numéro du nœud : son identité reste la même quand d'autres nœuds se déplient.
        .id(|&i: &usize| Some(Key::Int(i as i64)));
        let group = if selection.is_null() {
            group
        } else {
            group.selection(views::ListSelection::from_binding(crate::keyboard::int_binding(
                selection,
            )?))
        };
        let group = if reveal.is_null() {
            group
        } else {
            group.reveal(Bind::key_from_binding(crate::keyboard::int_binding(reveal)?))
        };
        if expanded.is_null() {
            return Ok(boxed(group.into_element()));
        }
        let open = expanded as usize;
        let read = move || {
            (0..count)
                // SAFETY: `count` booleans, valid as long as the view exists (contract of the API).
                .filter(|&i| unsafe { *(open as *const bool).add(i) })
                .map(|i| Key::Int(i as i64))
                .collect::<std::collections::HashSet<Key>>()
        };
        let write = move |keys: std::collections::HashSet<Key>| {
            for i in 0..count {
                // SAFETY: as above.
                unsafe { *(open as *mut bool).add(i) = keys.contains(&Key::Int(i as i64)) };
            }
        };
        Ok(boxed(
            group
                .expanded_items(Bind {
                    get: std::rc::Rc::new(read),
                    set: std::rc::Rc::new(write),
                })
                .into_element(),
        ))
    })
}

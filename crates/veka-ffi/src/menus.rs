//! Les menus et les onglets : `veka_menu`, `veka_context_menu`, `veka_toolbar` et `veka_tab_view`.

use std::ffi::c_char;

use veka_ui::View;
use veka_ui::views::{self, Bind};

use crate::state::state;
use crate::{VekaElement, VekaState, boxed, guard, string, take, take_all};

/// Un bouton qui ouvre un menu. Les `count` éléments sont consommés : les `veka_button` sont les
/// lignes, les `veka_divider` des filets, le reste du texte qu'on ne choisit pas.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_menu(
    title: *const c_char,
    items: *const *mut VekaElement,
    count: usize,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY : contrat de l'API.
        let title = unsafe { string(title, "veka_menu") }?;
        let items = unsafe { take_all(items, count) }?;
        Ok(boxed(views::Menu(title, items)))
    })
}

/// Donne à `element` (consommé) un menu qui s'ouvre au clic droit. Les `count` éléments sont consommés.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_context_menu(
    element: *mut VekaElement,
    items: *const *mut VekaElement,
    count: usize,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY : contrat de l'API.
        let items = unsafe { take_all(items, count) }?;
        let element = unsafe { take(element) }?;
        Ok(boxed(element.context_menu(items)))
    })
}

/// Ajoute une barre d'outils au-dessus de `element` (consommé). Les `count` éléments sont rangés de gauche
/// à droite ; un `veka_spacer` pousse les suivants à droite. Consommés eux aussi.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_toolbar(
    element: *mut VekaElement,
    items: *const *mut VekaElement,
    count: usize,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY : contrat de l'API.
        let items = unsafe { take_all(items, count) }?;
        let element = unsafe { take(element) }?;
        Ok(boxed(element.toolbar(items)))
    })
}

/// Des onglets : `titles[i]` est le titre de l'onglet dont la vue est `contents[i]` (consommées). `selection`
/// est un état entier : le numéro de l'onglet choisi.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_tab_view(
    selection: *mut VekaState,
    titles: *const *const c_char,
    contents: *const *mut VekaElement,
    count: usize,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY : contrat de l'API.
        let contents = unsafe { take_all(contents, count) }?;
        if titles.is_null() && count > 0 {
            return Err("veka_tab_view : titres NULL".into());
        }
        let mut names = Vec::with_capacity(count);
        for i in 0..count {
            // SAFETY : `count` titres valides (contrat de l'API).
            names.push(unsafe { string(*titles.add(i), "veka_tab_view") }?.to_owned());
        }
        let s = state::<i64>(selection)?;
        let index = Bind::new(
            move || usize::try_from(s.get()).ok(),
            move |i: Option<usize>| s.set(i.map_or(-1, |i| i as i64)),
        );
        Ok(boxed(
            views::tab_view_element(names, contents, index).into_element(),
        ))
    })
}

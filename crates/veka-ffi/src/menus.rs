//! Les menus et les onglets : `veka_menu`, `veka_context_menu`, `veka_toolbar` et `veka_tab_view`.

use std::ffi::{c_char, c_void};

use veka_ui::View;
use veka_ui::views::{self, Bind};

use crate::state::state;
use crate::{VekaContext, VekaElement, VekaState, boxed, context, guard, string, take, take_all};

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

/// Une feuille modale au centre de la fenêtre tant que `is_presented` (un état booléen) est vrai. `element`
/// et `content` sont consommés. Échap la ferme (l'état passe à faux).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_sheet(
    element: *mut VekaElement,
    is_presented: *mut VekaState,
    content: *mut VekaElement,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY : contrat de l'API.
        let content = unsafe { take(content) }?;
        let element = unsafe { take(element) }?;
        let s = state::<bool>(is_presented)?;
        Ok(boxed(element.sheet(Bind::from(s), content)))
    })
}

/// Une bulle sous `element` tant que `is_presented` est vrai ; un clic à côté ou Échap la ferme. `element`
/// et `content` sont consommés.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_popover(
    element: *mut VekaElement,
    is_presented: *mut VekaState,
    content: *mut VekaElement,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY : contrat de l'API.
        let content = unsafe { take(content) }?;
        let element = unsafe { take(element) }?;
        let s = state::<bool>(is_presented)?;
        Ok(boxed(element.popover(Bind::from(s), content)))
    })
}

/// Fonction appelée quand le curseur d'un `TextEditor` bouge : `line` et `column` (à partir de 1), `offset`
/// (octets), et le rectangle du curseur dans la fenêtre.
pub type VekaCursorFn = Option<
    unsafe extern "C" fn(
        cx: *mut VekaContext,
        line: i64,
        column: i64,
        offset: i64,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        user: *mut c_void,
    ),
>;

/// Appelle `callback` quand le curseur d'un `TextEditor` de `element` (consommé) bouge. `user` doit rester
/// valide tant que la vue existe.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_on_cursor_change(
    element: *mut VekaElement,
    callback: VekaCursorFn,
    user: *mut c_void,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        let callback = callback.ok_or("veka_on_cursor_change : fonction NULL")?;
        // SAFETY : contrat de l'API.
        let element = unsafe { take(element) }?;
        // Le pointeur `user` n'est jamais déréférencé ici : il repart tel quel dans le rappel.
        let user = user as usize;
        Ok(boxed(element.on_cursor_change(move |c| {
            // SAFETY : la fonction et `user` viennent du C (contrat de l'API).
            unsafe {
                callback(
                    context(),
                    c.line as i64,
                    c.column as i64,
                    c.offset as i64,
                    c.rect.x(),
                    c.rect.y(),
                    c.rect.width(),
                    c.rect.height(),
                    user as *mut c_void,
                )
            }
        })))
    })
}

/// Un sélecteur de couleur : un libellé et une pastille qui ouvre des couleurs toutes faites et les curseurs
/// R, V, B. `selection` est un état couleur (`veka_state_new_color`) ; `with_opacity` ajoute le curseur d'opacité.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_color_picker(
    title: *const c_char,
    selection: *mut VekaState,
    with_opacity: bool,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY : contrat de l'API.
        let title = unsafe { string(title, "veka_color_picker") }?;
        let s = state::<veka_foundation::Color>(selection)?;
        Ok(boxed(
            views::ColorPicker(title, Bind::from(s))
                .supports_opacity(with_opacity)
                .into_element(),
        ))
    })
}

/// Une image à partir de pixels RGBA 8 bits (`width × height × 4` octets, alpha non prémultiplié) : copiés,
/// le C garde les siens. Sans `veka_modifier(…, "resizable")` elle garde sa taille (un pixel, un point).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_image_rgba(width: u32, height: u32, pixels: *const u8) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        if pixels.is_null() {
            return Err("veka_image_rgba : pixels NULL".into());
        }
        let n = (width as usize)
            .checked_mul(height as usize)
            .and_then(|n| n.checked_mul(4))
            .ok_or("veka_image_rgba : image trop grande")?;
        // SAFETY : `width × height × 4` octets lisibles (contrat de l'API).
        let data = unsafe { std::slice::from_raw_parts(pixels, n) }.to_vec();
        let image = veka_ui::ImageData::from_rgba(width, height, data)?;
        Ok(boxed(views::Image(image)))
    })
}

/// Une image à partir des octets d'un fichier PNG ou JPEG (copiés). NULL (et `veka_last_error`) si le
/// format n'est pas reconnu ou si le fichier est abîmé.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_image_decode(data: *const u8, len: usize) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        if data.is_null() {
            return Err("veka_image_decode : données NULL".into());
        }
        // SAFETY : `len` octets lisibles (contrat de l'API).
        let bytes = unsafe { std::slice::from_raw_parts(data, len) };
        Ok(boxed(views::Image(veka_ui::ImageData::decode(bytes)?)))
    })
}

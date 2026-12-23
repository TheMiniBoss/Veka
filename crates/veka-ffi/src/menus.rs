//! Les menus et les onglets : `veka_menu`, `veka_context_menu`, `veka_toolbar` et `veka_tab_view` ; when
//! room runs out: `veka_overflow_stack`, `veka_overflow_priority` and `veka_view_that_fits`.

use std::ffi::{c_char, c_void};

use veka_ui::View;
use veka_ui::views::{self, Bind};

use crate::state::state;
use crate::{VekaContext, VekaElement, VekaState, boxed, context, guard, string, take, take_all};

/// Un bouton qui ouvre un menu. Les `count` éléments sont consommés : les `veka_button` sont les
/// lignes (avec leur `veka_keyboard_shortcut` affiché à droite), les `veka_divider` des filets, un
/// `veka_menu` un sous-menu, un `veka_toggle` une ligne cochée, un `veka_picker` un sous-menu de choix,
/// une `veka_section` un groupe titré, le reste du texte qu'on ne choisit pas.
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
/// à droite ; un `veka_spacer` pousse les suivants à droite. Consommés eux aussi. Those that do not fit go
/// into a « … » menu at the end of the bar (see `veka_overflow_stack`).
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

/// An `veka_overflow_priority` that keeps the item in the row, whatever the room.
pub const VEKA_OVERFLOW_NEVER: f32 = 1.0e30;

/// A row that moves the items that do not fit into a « … » menu at its end. A `veka_button` becomes a line
/// of the menu, a `veka_toggle` a checked line, a `veka_picker` or a `veka_menu` a submenu, a `veka_divider`
/// a separator; the other views stay in the row. The `count` items are consumed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_overflow_stack(
    spacing: f32,
    items: *const *mut VekaElement,
    count: usize,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let items = unsafe { take_all(items, count) }?;
        Ok(boxed(views::OverflowStack(Some(spacing), items)))
    })
}

/// How long `element` (consumed) stays in the row of a `veka_overflow_stack` or a `veka_toolbar`: the lowest
/// priority goes into the « … » menu first (0 by default). `VEKA_OVERFLOW_NEVER` keeps it in the row.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_overflow_priority(
    element: *mut VekaElement,
    priority: f32,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let element = unsafe { take(element) }?;
        let priority = if priority >= VEKA_OVERFLOW_NEVER {
            views::OverflowPriority::Never
        } else {
            views::OverflowPriority::Value(priority)
        };
        Ok(boxed(element.overflow_priority(priority)))
    })
}

/// The first of the `count` variants (consumed) that fits the room at its ideal size on `axes`
/// (`VEKA_SCROLL_HORIZONTAL`, `VEKA_SCROLL_VERTICAL` or both), otherwise the last one. The largest first.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_view_that_fits(
    axes: u32,
    variants: *const *mut VekaElement,
    count: usize,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let variants = unsafe { take_all(variants, count) }?;
        let mut a = views::ScrollAxes {
            horizontal: axes & crate::scroll::VEKA_SCROLL_HORIZONTAL != 0,
            vertical: axes & crate::scroll::VEKA_SCROLL_VERTICAL != 0,
        };
        if !a.horizontal && !a.vertical {
            a = views::ScrollAxes::BOTH;
        }
        Ok(boxed(views::ViewThatFits(a, variants)))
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

/// A panel on the trailing side of `element` while `is_presented` (a boolean state) is true, as
/// `.inspector` of SwiftUI. `element` and `content` are consumed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_inspector(
    element: *mut VekaElement,
    is_presented: *mut VekaState,
    content: *mut VekaElement,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: the API's contract.
        let content = unsafe { take(content) }?;
        let element = unsafe { take(element) }?;
        let s = state::<bool>(is_presented)?;
        Ok(boxed(element.inspector(Bind::from(s), content)))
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

/// Calls `callback` on an Option click (Alt click on Windows) in a `TextEditor` of `element` (consumed),
/// with the place clicked as for [`veka_on_cursor_change`], the pointer as the rectangle. The cursor does not
/// move. `user` must stay valid as long as the view exists.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_on_option_click(
    element: *mut VekaElement,
    callback: VekaCursorFn,
    user: *mut c_void,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        let callback = callback.ok_or("veka_on_option_click: NULL function")?;
        // SAFETY: the API's contract.
        let element = unsafe { take(element) }?;
        // `user` is never dereferenced here: it goes back as it is in the callback.
        let user = user as usize;
        Ok(boxed(element.on_option_click(move |c| {
            // SAFETY: the function and `user` come from C (the API's contract).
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

/// Where `veka_context_menu_on` opens its menu.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaContextTarget {
    /// Anywhere in the view.
    All = 0,
    /// Only beside the rows of a list in the view.
    Background = 1,
}

/// `veka_context_menu` that opens only on `target`. A right click on a list row chooses it first.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_context_menu_on(
    element: *mut VekaElement,
    target: VekaContextTarget,
    items: *const *mut VekaElement,
    count: usize,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: API contract.
        let items = unsafe { take_all(items, count) }?;
        let element = unsafe { take(element) }?;
        let t = match target {
            VekaContextTarget::All => views::ContextMenuTarget::All,
            VekaContextTarget::Background => views::ContextMenuTarget::Background,
        };
        Ok(boxed(element.context_menu_on(t, items)))
    })
}

/// Receives any key: its stable name (`"a"`, `"return"`, `"f5"`, valid during the call), the modifiers
/// held (`VEKA_MODIFIER_SHIFT`, `_CONTROL`, `_OPTION`, `_META`: the keys themselves, never `_COMMAND`) and
/// `user`. Returns true when it takes the key.
pub type VekaKeyFn = Option<
    unsafe extern "C" fn(cx: *mut VekaContext, key: *const c_char, modifiers: u32, user: *mut c_void) -> bool,
>;

/// Every key pressed while this subtree has the focus (or nothing has it) goes to `callback`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_on_any_key(
    element: *mut VekaElement,
    callback: VekaKeyFn,
    user: *mut c_void,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: API contract.
        let e = unsafe { take(element) }?;
        let callback = callback.ok_or("veka_on_any_key: function NULL")?;
        let user = user as usize;
        Ok(boxed(e.on_any_key_press(move |press| {
            let name = std::ffi::CString::new(press.key.id()).unwrap_or_default();
            // SAFETY: function and `user` given by the C code.
            let taken = unsafe {
                callback(
                    context(),
                    name.as_ptr(),
                    u32::from(press.modifiers.bits()),
                    user as *mut c_void,
                )
            };
            if taken {
                views::KeyPressResult::Handled
            } else {
                views::KeyPressResult::Ignored
            }
        })))
    })
}

thread_local! {
    static LABEL: std::cell::RefCell<std::ffi::CString> = std::cell::RefCell::default();
}

/// How a shortcut shows in a menu (`"⇧⌘S"` on the Mac, `"Ctrl+Shift+S"` elsewhere when `mac` is false),
/// from a key name (`"s"`, `"f5"`, `"return"`) and modifiers. Valid until the next call; NULL for an
/// unknown key.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_key_label(key: *const c_char, modifiers: u32, mac: bool) -> *const c_char {
    guard(std::ptr::null(), || {
        // SAFETY: API contract.
        let name = unsafe { string(key, "veka_key_label") }?;
        let k = veka_ui::prelude::KeyEquivalent::from_name(name)
            .ok_or_else(|| format!("unknown key « {name} »"))?;
        let mut m = veka_ui::prelude::Modifiers::from_bits(modifiers as u8);
        if modifiers & crate::keyboard::VEKA_MODIFIER_COMMAND != 0 {
            m |= veka_ui::prelude::Modifiers::COMMAND;
        }
        let text = std::ffi::CString::new(veka_foundation::shortcut_label(k, m, mac)).unwrap_or_default();
        Ok(LABEL.with(|l| {
            *l.borrow_mut() = text;
            l.borrow().as_ptr()
        }))
    })
}

/// A field that records a shortcut into `shortcut`, a text state (`"ctrl+shift+s"`, `""`: none): a click,
/// then the keys (with Ctrl, ⌘ or Alt, or F1 to F24); Escape gives up, Backspace clears.
#[unsafe(no_mangle)]
pub extern "C" fn veka_shortcut_recorder(shortcut: *mut VekaState) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        let s = state::<String>(shortcut)?;
        Ok(boxed(views::ShortcutRecorder(Bind::new(
            move || veka_foundation::parse_shortcut_id(&s.get()),
            move |v: views::Shortcut| {
                s.set(
                    v.map(|(k, m)| veka_foundation::shortcut_id(k, m))
                        .unwrap_or_default(),
                )
            },
        ))))
    })
}

/// A right click in a view, at (`x`, `y`) in the view.
pub type VekaRightClickFn =
    Option<unsafe extern "C" fn(cx: *mut VekaContext, x: f32, y: f32, user: *mut c_void)>;

/// Calls `f(cx, x, y, user)` on a right click in `element`, before the context menu around it opens: a
/// viewport selects the object under the pointer, and the menu shows for it. Put it inside
/// `veka_context_menu`: `veka_context_menu(veka_on_right_click(viewport, f, user), items, n)`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_on_right_click(
    element: *mut VekaElement,
    f: VekaRightClickFn,
    user: *mut c_void,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let e = unsafe { take(element) }?;
        let f = f.ok_or("veka_on_right_click : fonction NULL")?;
        let user = user as usize;
        // SAFETY: function and `user` given by the C, valid while the view exists.
        Ok(boxed(e.on_right_click(move |p| unsafe {
            f(context(), p.x, p.y, user as *mut c_void)
        })))
    })
}

/// The context menus of `element` open on the release of the right button, and only if the pointer did
/// not move (`on`): a drag with the right button (an orbit in a viewport) opens none, even when a gesture
/// takes the button (`veka_spatial_tap_gesture_buttons`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_context_menu_on_release(
    element: *mut VekaElement,
    on: bool,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let e = unsafe { take(element) }?;
        Ok(boxed(e.context_menu_on_release(on)))
    })
}

/// Says whether a right click at (`x`, `y`) in the view opens the context menu.
pub type VekaContextAcceptsFn = Option<unsafe extern "C" fn(x: f32, y: f32, user: *mut c_void) -> bool>;

/// `accepts(x, y, user)` says whether a right click there opens the context menu around `element`: `false`
/// opens none (nothing to select under the pointer). Put it inside `veka_context_menu`, with
/// `veka_on_right_click` to select.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_context_menu_accepts(
    element: *mut VekaElement,
    accepts: VekaContextAcceptsFn,
    user: *mut c_void,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let e = unsafe { take(element) }?;
        let f = accepts.ok_or("veka_context_menu_accepts : fonction NULL")?;
        let user = user as usize;
        // SAFETY: function and `user` given by the C, valid while the view exists.
        Ok(boxed(e.context_menu_accepts(move |p| unsafe {
            f(p.x, p.y, user as *mut c_void)
        })))
    })
}

/// Opens the context menu of the view at (`x`, `y`) in the window, as a right click there would. Call it
/// from a callback; it takes effect at the end of the current event.
#[unsafe(no_mangle)]
pub extern "C" fn veka_context_menu_open(x: f32, y: f32) {
    views::open_context_menu(Some(veka_ui::Point::new(x, y)));
}

/// Opens the context menu of the view under the pointer (a menu key, Shift+F10).
#[unsafe(no_mangle)]
pub extern "C" fn veka_context_menu_open_at_pointer() {
    views::open_context_menu(None);
}

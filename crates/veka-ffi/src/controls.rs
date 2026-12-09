//! Les contrôles : `veka_toggle`, `veka_slider`, `veka_stepper`, `veka_picker` et `veka_divider`.

use std::ffi::c_char;

use veka_ui::views::{self, Bind, PickerStyle};

use crate::state::state;
use crate::{VekaElement, VekaState, boxed, guard, string};

/// Le style d'un `veka_picker`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaPickerStyle {
    /// Des segments côte à côte.
    Segmented,
    /// Un bouton qui ouvre un menu.
    Menu,
}

unsafe fn label(s: *const c_char, what: &str) -> Result<String, String> {
    if s.is_null() {
        return Ok(String::new());
    }
    // SAFETY : contrat de l'API.
    Ok(unsafe { string(s, what) }?.to_owned())
}

/// Un interrupteur avec un libellé (NULL : aucun), relié à un état booléen.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_toggle(title: *const c_char, is_on: *mut VekaState) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY : contrat de l'API.
        let t = unsafe { label(title, "veka_toggle") }?;
        Ok(boxed(views::Toggle(t, state::<bool>(is_on)?)))
    })
}

/// Une glissière reliée à un état nombre, de `min` à `max` ; `step` > 0 la fait aller de pas en pas.
#[unsafe(no_mangle)]
pub extern "C" fn veka_slider(value: *mut VekaState, min: f64, max: f64, step: f64) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        let e = views::Slider(state::<f64>(value)?, min..=max);
        Ok(boxed(if step > 0.0 { e.step(step) } else { e }))
    })
}

/// The slider `element` (from `veka_slider`) also lets its value be typed (`on`): a click that does not move
/// opens a number field in its place (Enter or a click elsewhere keeps the value typed, Escape goes back);
/// dragging still moves the knob.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_slider_exact_entry(element: *mut VekaElement, on: bool) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: API contract.
        let e = unsafe { crate::take(element) }?;
        Ok(boxed(e.exact_entry(on)))
    })
}

/// The toggle `element` (from `veka_toggle`) is neither on nor off (`mixed`): the knob in the middle with a
/// dash. A click still sets the opposite of the bound value; clear the mixed state when there is one value again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_toggle_mixed(element: *mut VekaElement, mixed: bool) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: API contract.
        let e = unsafe { crate::take(element) }?;
        Ok(boxed(e.toggle_mixed(mixed)))
    })
}

/// Deux boutons − et + avec un libellé, reliés à un état entier, de `min` à `max` par pas de `step`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_stepper(
    title: *const c_char,
    value: *mut VekaState,
    min: i64,
    max: i64,
    step: i64,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY : contrat de l'API.
        let t = unsafe { label(title, "veka_stepper") }?;
        let s = state::<i64>(value)?;
        let bind = Bind::new(move || s.get() as f64, move |v: f64| s.set(v.round() as i64));
        Ok(boxed(veka_ui::Element::new(
            views::StepperPrim {
                value: bind,
                lo: min as f64,
                hi: max as f64,
                step: step.max(1) as f64,
            },
            vec![views::Text(t)],
        )))
    })
}

/// Un choix parmi `count` libellés, relié à un état entier : la place du choix (0, 1…).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_picker(
    title: *const c_char,
    selection: *mut VekaState,
    labels: *const *const c_char,
    count: usize,
    style: VekaPickerStyle,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY : contrat de l'API.
        let t = unsafe { label(title, "veka_picker") }?;
        if labels.is_null() && count > 0 {
            return Err("veka_picker : libellés NULL".into());
        }
        let mut names = Vec::with_capacity(count);
        for i in 0..count {
            // SAFETY : `count` libellés valides (contrat de l'API).
            names.push(unsafe { label(*labels.add(i), "veka_picker") }?);
        }
        let s = state::<i64>(selection)?;
        let index = Bind::new(
            move || usize::try_from(s.get()).ok(),
            move |i: Option<usize>| s.set(i.map_or(-1, |i| i as i64)),
        );
        let e = views::picker_element(t, names, index);
        Ok(boxed(match style {
            VekaPickerStyle::Segmented => e,
            VekaPickerStyle::Menu => e.picker_style(PickerStyle::Menu),
        }))
    })
}

/// Un filet : horizontal dans une `veka_vstack`, vertical dans une `veka_hstack`.
#[unsafe(no_mangle)]
pub extern "C" fn veka_divider() -> *mut VekaElement {
    guard(std::ptr::null_mut(), || Ok(boxed(views::Divider())))
}

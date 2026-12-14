//! The menus of the app: `veka_commands` with `veka_command_menu` and `veka_command_group`, `veka_menu_bar`
//! drawn by Veka, and the menu bar as JSON for a host that shows it itself (`veka_host_menu_bar`).

use std::ffi::{CString, c_char};

use veka_foundation::menu::StandardCommand;
use veka_ui::views::{self, CommandGroupPlacement, CommandGroupPosition};

use crate::host::{VekaHost, dispatch_commands, host_ref};
use crate::{VekaElement, boxed, guard, string, take, take_all};

/// Where a `veka_command_group` goes, from its placement.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaCommandGroupPosition {
    /// Instead of the standard lines.
    Replacing,
    Before,
    After,
}

/// A group of the standard menus.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaCommandGroupPlacement {
    AppInfo,
    AppSettings,
    SystemServices,
    AppVisibility,
    AppTermination,
    NewItem,
    SaveItem,
    ImportExport,
    Printing,
    Undo,
    Pasteboard,
    TextEditing,
    TextFormatting,
    Toolbar,
    Sidebar,
    WindowSize,
    WindowArrangement,
    WindowList,
    Help,
}

fn placement(p: VekaCommandGroupPlacement) -> CommandGroupPlacement {
    use CommandGroupPlacement as P;
    use VekaCommandGroupPlacement as V;
    match p {
        V::AppInfo => P::AppInfo,
        V::AppSettings => P::AppSettings,
        V::SystemServices => P::SystemServices,
        V::AppVisibility => P::AppVisibility,
        V::AppTermination => P::AppTermination,
        V::NewItem => P::NewItem,
        V::SaveItem => P::SaveItem,
        V::ImportExport => P::ImportExport,
        V::Printing => P::Printing,
        V::Undo => P::Undo,
        V::Pasteboard => P::Pasteboard,
        V::TextEditing => P::TextEditing,
        V::TextFormatting => P::TextFormatting,
        V::Toolbar => P::Toolbar,
        V::Sidebar => P::Sidebar,
        V::WindowSize => P::WindowSize,
        V::WindowArrangement => P::WindowArrangement,
        V::WindowList => P::WindowList,
        V::Help => P::Help,
    }
}

/// The menus of the app on `element` (consumed), its root view: the `count` items (consumed) are
/// `veka_command_menu` and `veka_command_group`. The menu bar of macOS shows them, `veka_title_bar` draws
/// them on Windows, `veka_menu_bar` anywhere.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_commands(
    element: *mut VekaElement,
    items: *const *mut VekaElement,
    count: usize,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: API contract.
        let items = unsafe { take_all(items, count) }?;
        let element = unsafe { take(element) }?;
        Ok(boxed(element.commands(items)))
    })
}

/// A menu of the app, after the View menu. Its `count` lines (consumed) are made as those of `veka_menu`:
/// `veka_button` (with `veka_keyboard_shortcut`), `veka_toggle`, `veka_menu`, `veka_picker`, `veka_divider`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_command_menu(
    title: *const c_char,
    items: *const *mut VekaElement,
    count: usize,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: API contract.
        let title = unsafe { string(title, "veka_command_menu") }?.to_owned();
        let items = unsafe { take_all(items, count) }?;
        Ok(boxed(views::CommandMenu(title, items)))
    })
}

/// Lines (`count`, consumed) put in a standard menu: instead of the group `placement`, before or after it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_command_group(
    position: VekaCommandGroupPosition,
    placement_: VekaCommandGroupPlacement,
    items: *const *mut VekaElement,
    count: usize,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: API contract.
        let items = unsafe { take_all(items, count) }?;
        let position = match position {
            VekaCommandGroupPosition::Replacing => CommandGroupPosition::Replacing,
            VekaCommandGroupPosition::Before => CommandGroupPosition::Before,
            VekaCommandGroupPosition::After => CommandGroupPosition::After,
        };
        Ok(boxed(views::CommandGroup(position, placement(placement_), items)))
    })
}

/// The menus of the `veka_commands` around, drawn by Veka as a bar of titles: a click opens a menu, Alt +
/// its first letter or F10 too.
#[unsafe(no_mangle)]
pub extern "C" fn veka_menu_bar() -> *mut VekaElement {
    boxed(views::MenuBar())
}

/// The name of the app in its menus (« About Notes », « Quit Notes »). By default, the name of the program.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_set_app_name(name: *const c_char) {
    guard((), || {
        // SAFETY: API contract.
        views::set_app_name(unsafe { string(name, "veka_set_app_name") }?);
        Ok(())
    })
}

thread_local! {
    static JSON: std::cell::RefCell<CString> = std::cell::RefCell::default();
}

/// The menu bar of the host's view, as JSON, for a host that shows it itself (the menu bar of its own
/// window, or of macOS): `{"menus":[{"title":"File","role":"file","items":[…]}]}`, each line
/// `{"type":"action","id":3,"title":"Open…","shortcut":"ctrl+o","enabled":true,"checked":null,"standard":null}`,
/// `"submenu"` (with `items`), `"header"` or `"separator"`. `mac`: the menus of macOS (the menu of the app,
/// Window), else those of Windows. Ask again before showing it: checks and disabled lines are those of
/// now. Valid until the next call; NULL on error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_host_menu_bar(host: *mut VekaHost, mac: bool) -> *const c_char {
    guard(std::ptr::null(), || {
        let json = host_ref(host)?.surface().menu_bar_for(mac).to_json();
        let json = CString::new(json.replace('\0', " ")).unwrap_or_default();
        Ok(JSON.with(|j| {
            *j.borrow_mut() = json;
            j.borrow().as_ptr()
        }))
    })
}

/// Runs the line `id` of the last `veka_host_menu_bar`. Returns 0, 1 when the line asks the app to quit
/// (« Exit »: the host closes), or -1 on error. A line of a window command (« Minimize ») goes to the
/// callback of `veka_host_set_window_command_callback`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_host_perform_menu_item(host: *mut VekaHost, id: u32) -> i32 {
    let r = guard(-1, || {
        let surface = host_ref(host)?.surface();
        surface.perform_menu_item(id);
        let quit = surface.take_app_commands().contains(&StandardCommand::Quit);
        Ok(i32::from(quit))
    });
    dispatch_commands(host);
    r
}

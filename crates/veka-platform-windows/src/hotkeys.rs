//! Keyboard shortcuts that work in every app (`RegisterHotKey`), received by a window that never shows.

use std::cell::RefCell;

use veka_platform::{Key, Modifiers, PlatformEvent, SystemError};
use windows::Win32::Foundation::{
    ERROR_CLASS_ALREADY_EXISTS, ERROR_HOTKEY_ALREADY_REGISTERED, GetLastError, HINSTANCE, HWND, LPARAM,
    LRESULT, WPARAM,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, RegisterHotKey,
    UnregisterHotKey, VIRTUAL_KEY, VK_BACK, VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE, VK_F1, VK_HOME, VK_INSERT,
    VK_LEFT, VK_NEXT, VK_PRIOR, VK_RETURN, VK_RIGHT, VK_TAB, VK_UP, VkKeyScanW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, HWND_MESSAGE, RegisterClassExW, WINDOW_EX_STYLE, WINDOW_STYLE,
    WM_HOTKEY, WNDCLASSEXW,
};
use windows::core::w;

/// The window, and the id of the app behind each id of Windows (which stops at 0xBFFF).
#[derive(Default)]
struct Hotkeys {
    hwnd: Option<HWND>,
    slots: Vec<Option<u32>>,
}

thread_local! {
    static HOTKEYS: RefCell<Hotkeys> = RefCell::default();
}

fn window() -> windows::core::Result<HWND> {
    if let Some(hwnd) = HOTKEYS.with(|h| h.borrow().hwnd) {
        return Ok(hwnd);
    }
    let class_name = w!("VekaHotkeys");
    // SAFETY: a class with a static name and a window procedure of this module.
    let hwnd = unsafe {
        let hinstance: HINSTANCE = GetModuleHandleW(None)?.into();
        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wndproc),
            hInstance: hinstance,
            lpszClassName: class_name,
            ..Default::default()
        };
        if RegisterClassExW(&class) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
            return Err(windows::core::Error::from_thread());
        }
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class_name,
            w!(""),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            Some(hinstance),
            None,
        )?
    };
    HOTKEYS.with(|h| h.borrow_mut().hwnd = Some(hwnd));
    Ok(hwnd)
}

/// The virtual key of `key` in the active keyboard layout (the opposite of [`crate::key_of`]).
fn virtual_key(key: Key) -> Option<VIRTUAL_KEY> {
    Some(match key {
        Key::Enter => VK_RETURN,
        Key::Tab => VK_TAB,
        Key::Escape => VK_ESCAPE,
        Key::Backspace => VK_BACK,
        Key::Delete => VK_DELETE,
        Key::Insert => VK_INSERT,
        Key::ArrowLeft => VK_LEFT,
        Key::ArrowRight => VK_RIGHT,
        Key::ArrowUp => VK_UP,
        Key::ArrowDown => VK_DOWN,
        Key::Home => VK_HOME,
        Key::End => VK_END,
        Key::PageUp => VK_PRIOR,
        Key::PageDown => VK_NEXT,
        Key::F(n @ 1..=24) => VIRTUAL_KEY(VK_F1.0 + u16::from(n) - 1),
        Key::F(_) => return None,
        Key::Character(c) => {
            let unit = u16::try_from(c as u32).ok()?;
            // SAFETY: a call without a pointer. The high byte is the modifiers that write the character.
            let scan = unsafe { VkKeyScanW(unit) };
            if scan == -1 {
                return None;
            }
            VIRTUAL_KEY(scan as u16 & 0xFF)
        }
    })
}

/// Takes `key` in every app: each press gives a [`PlatformEvent::GlobalShortcut`] with `id`.
pub fn register_hotkey(id: u32, key: Key, modifiers: Modifiers) -> Result<(), SystemError> {
    let vk = virtual_key(key).ok_or(SystemError::InvalidShortcut)?;
    let hwnd = window().map_err(|e| SystemError::Other(e.message()))?;
    let mut mods = MOD_NOREPEAT;
    for (ours, theirs) in [
        (Modifiers::SHIFT, MOD_SHIFT),
        (Modifiers::CONTROL, MOD_CONTROL),
        (Modifiers::ALT, MOD_ALT),
        (Modifiers::META, MOD_WIN),
    ] {
        if modifiers.contains(ours) {
            mods = HOT_KEY_MODIFIERS(mods.0 | theirs.0);
        }
    }
    let slot = HOTKEYS.with(|h| {
        let slots = &mut h.borrow_mut().slots;
        slots.iter().position(Option::is_none).unwrap_or_else(|| {
            slots.push(None);
            slots.len() - 1
        })
    });
    // SAFETY: a window of this thread.
    unsafe { RegisterHotKey(Some(hwnd), slot as i32, mods, vk.0.into()) }.map_err(|e| {
        if e.code() == ERROR_HOTKEY_ALREADY_REGISTERED.to_hresult() {
            SystemError::Taken
        } else {
            SystemError::Other(e.message())
        }
    })?;
    HOTKEYS.with(|h| h.borrow_mut().slots[slot] = Some(id));
    Ok(())
}

pub fn unregister_hotkey(id: u32) {
    HOTKEYS.with(|h| {
        let mut h = h.borrow_mut();
        let hwnd = h.hwnd;
        if let Some(slot) = h.slots.iter().position(|s| *s == Some(id)) {
            h.slots[slot] = None;
            // SAFETY: the window that registered it, on its thread.
            unsafe {
                let _ = UnregisterHotKey(hwnd, slot as i32);
            }
        }
    });
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_HOTKEY {
        let id = HOTKEYS.with(|h| h.borrow().slots.get(wparam.0).copied().flatten());
        if let Some(id) = id {
            crate::win::push(PlatformEvent::GlobalShortcut { id });
            crate::win::pump();
        }
        return LRESULT(0);
    }
    // SAFETY: the default procedure, with the message as it came.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shortcut_is_taken_once_then_free_again() {
        let mods = Modifiers::CONTROL | Modifiers::ALT | Modifiers::SHIFT;
        register_hotkey(7, Key::F(22), mods).unwrap();
        // For Windows, as if another app asked.
        assert_eq!(register_hotkey(8, Key::F(22), mods), Err(SystemError::Taken));
        unregister_hotkey(7);
        register_hotkey(9, Key::F(22), mods).unwrap();
        unregister_hotkey(9);
        assert_eq!(
            register_hotkey(1, Key::Character('漢'), mods),
            Err(SystemError::InvalidShortcut)
        );
    }

    #[test]
    fn a_key_and_its_virtual_key_agree() {
        for key in [
            Key::Character('k'),
            Key::SPACE,
            Key::F(13),
            Key::PageDown,
            Key::Enter,
        ] {
            assert_eq!(crate::key_of(virtual_key(key).unwrap()), Some(key));
        }
    }
}

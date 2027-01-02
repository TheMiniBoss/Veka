//! Keyboard shortcuts that work in every app, with the hot keys of Carbon: AppKit has nothing of its own, and
//! they need no permission, unlike a monitor of the events.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;

use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_foundation::NSString;
use veka_platform::{Key, Modifiers, PlatformEvent, SystemError};

type Ref = *mut c_void;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct HotKeyId {
    signature: u32,
    id: u32,
}

#[repr(C)]
struct EventTypeSpec {
    class: u32,
    kind: u32,
}

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    static kTISPropertyUnicodeKeyLayoutData: *const c_void;
    fn GetEventDispatcherTarget() -> Ref;
    fn InstallEventHandler(
        target: Ref,
        handler: extern "C" fn(Ref, Ref, *mut c_void) -> i32,
        count: usize,
        types: *const EventTypeSpec,
        user: *mut c_void,
        out: *mut Ref,
    ) -> i32;
    fn GetEventParameter(
        event: Ref,
        name: u32,
        wanted: u32,
        actual: *mut u32,
        size: usize,
        actual_size: *mut usize,
        data: *mut c_void,
    ) -> i32;
    fn RegisterEventHotKey(
        code: u32,
        modifiers: u32,
        id: HotKeyId,
        target: Ref,
        options: u32,
        out: *mut Ref,
    ) -> i32;
    fn UnregisterEventHotKey(hot_key: Ref) -> i32;
    fn CopySymbolicHotKeys(out: *mut *mut AnyObject) -> i32;
    fn TISCopyCurrentKeyboardLayoutInputSource() -> *mut c_void;
    fn TISGetInputSourceProperty(source: *mut c_void, key: *const c_void) -> *const c_void;
    fn LMGetKbdType() -> u8;
    fn UCKeyTranslate(
        layout: *const c_void,
        code: u16,
        action: u16,
        modifiers: u32,
        keyboard: u32,
        options: u32,
        dead: *mut u32,
        max: usize,
        len: *mut usize,
        out: *mut u16,
    ) -> i32;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFDataGetBytePtr(data: *const c_void) -> *const u8;
    fn CFRelease(object: *const c_void);
}

const fn code(s: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*s)
}

const SIGNATURE: u32 = code(b"Veka");
const ALREADY_EXISTS: i32 = -9878;

thread_local! {
    static HANDLING: Cell<bool> = const { Cell::new(false) };
    static TAKEN: RefCell<Vec<(u32, Ref)>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn pressed(_: Ref, event: Ref, _: *mut c_void) -> i32 {
    let mut id = HotKeyId::default();
    // SAFETY: `event` lives during the call, and its parameter is a `HotKeyId`, of this size.
    let e = unsafe {
        GetEventParameter(
            event,
            code(b"----"),
            code(b"hkid"),
            std::ptr::null_mut(),
            size_of::<HotKeyId>(),
            std::ptr::null_mut(),
            (&raw mut id).cast(),
        )
    };
    if e == 0 && id.signature == SIGNATURE {
        crate::mac::push_and_pump(PlatformEvent::GlobalShortcut { id: id.id });
    }
    0
}

/// The codes of the keys that write no character (kVK_*), as `key_of` reads them.
fn named_key(key: Key) -> Option<u32> {
    const F: [u32; 20] = [
        122, 120, 99, 118, 96, 97, 98, 100, 101, 109, 103, 111, 105, 107, 113, 106, 64, 79, 80, 90,
    ];
    Some(match key {
        Key::Enter => 36,
        Key::Tab => 48,
        Key::Escape => 53,
        Key::Backspace => 51,
        Key::Delete => 117,
        Key::Insert => 114,
        Key::ArrowLeft => 123,
        Key::ArrowRight => 124,
        Key::ArrowDown => 125,
        Key::ArrowUp => 126,
        Key::Home => 115,
        Key::End => 119,
        Key::PageUp => 116,
        Key::PageDown => 121,
        Key::F(n) => *F.get(usize::from(n).checked_sub(1)?)?,
        Key::Character(' ') => 49,
        Key::Character(_) => return None,
    })
}

/// The key that writes `c` in the active keyboard layout, alone or else with Shift (the digits of a French
/// keyboard).
fn character_key(c: char) -> Option<u32> {
    // SAFETY: the layout data belongs to the source, released after the last use; `text` has 4 units, the size
    // given.
    unsafe {
        let source = TISCopyCurrentKeyboardLayoutInputSource();
        if source.is_null() {
            return None;
        }
        let data = TISGetInputSourceProperty(source, kTISPropertyUnicodeKeyLayoutData);
        let found = (!data.is_null()).then(|| {
            let layout = CFDataGetBytePtr(data).cast::<c_void>();
            let keyboard = u32::from(LMGetKbdType());
            const SHIFT: u32 = 2;
            [0, SHIFT].into_iter().find_map(|modifiers| {
                // Without the keypad (65 and after): it writes digits too.
                (0u16..65).find(|&code| {
                    let (mut dead, mut len, mut text) = (0u32, 0usize, [0u16; 4]);
                    // As on the key's cap (3), without dead keys (1).
                    let e = UCKeyTranslate(
                        layout,
                        code,
                        3,
                        modifiers,
                        keyboard,
                        1,
                        &mut dead,
                        4,
                        &mut len,
                        text.as_mut_ptr(),
                    );
                    e == 0
                        && String::from_utf16_lossy(&text[..len.min(4)]).to_lowercase()
                            == c.to_lowercase().to_string()
                })
            })
        });
        CFRelease(source);
        found.flatten().map(u32::from)
    }
}

/// Whether macOS itself uses these keys (⌘Space for Spotlight): it would take them first, without a word.
fn used_by_the_system(key: u32, modifiers: u32) -> bool {
    let mut list: *mut AnyObject = std::ptr::null_mut();
    // SAFETY: `list` receives an array of dictionaries of numbers, which this function owns.
    unsafe {
        if CopySymbolicHotKeys(&mut list) != 0 {
            return false;
        }
        let Some(list) = Retained::from_raw(list) else {
            return false;
        };
        let count: usize = msg_send![&*list, count];
        (0..count).any(|i| {
            let item: Retained<AnyObject> = msg_send![&*list, objectAtIndex: i];
            let number = |name: &str| -> Option<isize> {
                let n: Option<Retained<AnyObject>> =
                    msg_send![&*item, objectForKey: &*NSString::from_str(name)];
                n.map(|n| msg_send![&*n, integerValue])
            };
            number("kHISymbolicHotKeyEnabled") == Some(1)
                && number("kHISymbolicHotKeyCode") == Some(key as isize)
                && number("kHISymbolicHotKeyModifiers") == Some(modifiers as isize)
        })
    }
}

fn install_handler() -> Result<(), SystemError> {
    if HANDLING.get() {
        return Ok(());
    }
    let pressed_event = EventTypeSpec {
        class: code(b"keyb"),
        kind: 5,
    };
    // SAFETY: one event type; the handler lives as long as the program.
    let e = unsafe {
        InstallEventHandler(
            GetEventDispatcherTarget(),
            pressed,
            1,
            &pressed_event,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    HANDLING.set(e == 0);
    if e == 0 { Ok(()) } else { Err(failed(e)) }
}

fn failed(e: i32) -> SystemError {
    SystemError::Other(format!("macOS refused the shortcut ({e})"))
}

/// Takes `key` in every app: each press gives a [`PlatformEvent::GlobalShortcut`] with `id`.
pub fn register_hotkey(id: u32, key: Key, modifiers: Modifiers) -> Result<(), SystemError> {
    let key = named_key(key)
        .or_else(|| match key {
            Key::Character(c) => character_key(c),
            _ => None,
        })
        .ok_or(SystemError::InvalidShortcut)?;
    let mods = [
        (Modifiers::META, 0x0100),
        (Modifiers::SHIFT, 0x0200),
        (Modifiers::ALT, 0x0800),
        (Modifiers::CONTROL, 0x1000),
    ]
    .into_iter()
    .filter(|(m, _)| modifiers.contains(*m))
    .fold(0, |all, (_, bit)| all | bit);
    if used_by_the_system(key, mods) {
        return Err(SystemError::Taken);
    }
    install_handler()?;
    let mut hot_key: Ref = std::ptr::null_mut();
    let name = HotKeyId {
        signature: SIGNATURE,
        id,
    };
    // SAFETY: `hot_key` receives a reference, given back by `unregister_hotkey`.
    match unsafe { RegisterEventHotKey(key, mods, name, GetEventDispatcherTarget(), 0, &mut hot_key) } {
        0 => {
            TAKEN.with(|t| t.borrow_mut().push((id, hot_key)));
            Ok(())
        }
        ALREADY_EXISTS => Err(SystemError::Taken),
        e => Err(failed(e)),
    }
}

pub fn unregister_hotkey(id: u32) {
    let hot_key = TAKEN.with(|t| {
        let mut t = t.borrow_mut();
        let i = t.iter().position(|t| t.0 == id)?;
        Some(t.swap_remove(i).1)
    });
    if let Some(hot_key) = hot_key {
        // SAFETY: registered by `register_hotkey`, and given back once.
        unsafe { UnregisterEventHotKey(hot_key) };
    }
}

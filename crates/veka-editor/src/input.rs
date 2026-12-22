//! Route Tab before TextEditor handles indentation. All other events go to the
//! standard Veka application, including Shift+Tab, paste and IME composition.
use std::{cell::Cell, rc::Rc};
use veka::lang::Program;
use veka_platform::{Key, Modifiers};

pub(crate) fn completion_state(program: &Program) -> Rc<Cell<bool>> {
    let active = Rc::new(Cell::new(false));
    let state = active.clone();
    program.on_event(move |view, event, value| {
        if view == crate::EDITOR_VIEW && event == "completionActive" {
            state.set(value.as_bool() == Some(true));
        }
    });
    active
}

/// While the suggestion list is open, the keys that drive it become its menu commands (Tools), before
/// TextEditor sees them: Tab and Return accept (Ctrl/Command+J), ↑ and ↓ choose, Escape closes.
pub(super) fn route_tab(key: &mut Key, modifiers: &mut Modifiers, active: bool) {
    if !active || !modifiers.is_empty() {
        return;
    }
    let list = Modifiers::COMMAND | Modifiers::ALT | Modifiers::SHIFT;
    let (to, with) = match *key {
        Key::Tab | Key::Enter => (Key::Character('j'), Modifiers::COMMAND),
        // Letters, which TextEditor leaves to the menus (it takes the arrows and Escape with any modifier).
        Key::ArrowDown => (Key::Character('n'), list),
        Key::ArrowUp => (Key::Character('p'), list),
        Key::Escape => (Key::Character('k'), list),
        _ => return,
    };
    *key = to;
    *modifiers = with;
}

/// The keys that may repeat while held (↑ and ↓ through the list).
pub(super) fn repeats(key: Key) -> bool {
    matches!(key, Key::ArrowUp | Key::ArrowDown)
}

#[test]
fn indentation_keys_are_preserved_outside_completion() {
    for (active, original) in [(false, Modifiers::NONE), (true, Modifiers::SHIFT)] {
        let (mut key, mut modifiers) = (Key::Tab, original);
        route_tab(&mut key, &mut modifiers, active);
        assert_eq!((key, modifiers), (Key::Tab, original));
    }
}

#[test]
fn list_keys_become_its_commands() {
    let list = Modifiers::COMMAND | Modifiers::ALT | Modifiers::SHIFT;
    for (from, to, with) in [
        (Key::Tab, Key::Character('j'), Modifiers::COMMAND),
        (Key::Enter, Key::Character('j'), Modifiers::COMMAND),
        (Key::ArrowDown, Key::Character('n'), list),
        (Key::ArrowUp, Key::Character('p'), list),
        (Key::Escape, Key::Character('k'), list),
    ] {
        let (mut key, mut modifiers) = (from, Modifiers::NONE);
        route_tab(&mut key, &mut modifiers, true);
        assert_eq!((key, modifiers), (to, with));
        let (mut key, mut modifiers) = (from, Modifiers::NONE);
        route_tab(&mut key, &mut modifiers, false);
        assert_eq!((key, modifiers), (from, Modifiers::NONE));
    }
    assert!(repeats(Key::ArrowUp) && !repeats(Key::Tab));
}

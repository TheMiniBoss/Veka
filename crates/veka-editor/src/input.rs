//! Route Tab before TextEditor handles indentation. All other events go to the
//! standard Veka application, including Shift+Tab, paste and IME composition.
use std::{cell::Cell, rc::Rc};
use veka::lang::Program;
use veka_platform::{Key, Modifiers};

/// What the keys drive: the suggestion list, or the fields of a snippet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Completion {
    pub list: bool,
    pub snippet: bool,
}

pub(crate) fn completion_state(program: &Program) -> Rc<Cell<Completion>> {
    let active = Rc::new(Cell::new(Completion::default()));
    let state = active.clone();
    program.on_event(move |view, event, value| {
        if view == crate::EDITOR_VIEW {
            let on = value.as_bool() == Some(true);
            let mut c = state.get();
            match event {
                "completionActive" => c.list = on,
                "snippetActive" => c.snippet = on,
                _ => return,
            }
            state.set(c);
        }
    });
    active
}

/// While the suggestion list is open, the keys that drive it become its menu commands (Tools), before
/// TextEditor sees them: Tab and Return accept (Ctrl/Command+J), ↑ and ↓ choose, Escape closes.
/// In a snippet (the list closed), Tab goes to its next field and Escape leaves it.
pub(super) fn route_tab(key: &mut Key, modifiers: &mut Modifiers, active: Completion) {
    if !modifiers.is_empty() {
        return;
    }
    let list = Modifiers::COMMAND | Modifiers::ALT | Modifiers::SHIFT;
    if !active.list {
        if active.snippet {
            match *key {
                Key::Tab => (*key, *modifiers) = (Key::Character('l'), list),
                Key::Escape => (*key, *modifiers) = (Key::Character('k'), list),
                _ => {}
            }
        }
        return;
    }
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
    for (list, original) in [(false, Modifiers::NONE), (true, Modifiers::SHIFT)] {
        let (mut key, mut modifiers) = (Key::Tab, original);
        let active = Completion { list, snippet: false };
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
        route_tab(
            &mut key,
            &mut modifiers,
            Completion {
                list: true,
                snippet: true,
            },
        );
        assert_eq!((key, modifiers), (to, with));
        let (mut key, mut modifiers) = (from, Modifiers::NONE);
        route_tab(&mut key, &mut modifiers, Completion::default());
        assert_eq!((key, modifiers), (from, Modifiers::NONE));
    }
    assert!(repeats(Key::ArrowUp) && !repeats(Key::Tab));
    // In a snippet, the list closed: Tab goes to the next field, Escape leaves it, Return stays.
    let snippet = Completion {
        list: false,
        snippet: true,
    };
    for (from, to) in [
        (Key::Tab, Key::Character('l')),
        (Key::Escape, Key::Character('k')),
    ] {
        let (mut key, mut modifiers) = (from, Modifiers::NONE);
        route_tab(&mut key, &mut modifiers, snippet);
        assert_eq!((key, modifiers), (to, list));
    }
    let (mut key, mut modifiers) = (Key::Enter, Modifiers::NONE);
    route_tab(&mut key, &mut modifiers, snippet);
    assert_eq!(key, Key::Enter);
}

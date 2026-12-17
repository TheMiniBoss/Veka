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

pub(super) fn route_tab(key: &mut Key, modifiers: &mut Modifiers, active: bool) {
    if active && *key == Key::Tab && modifiers.is_empty() {
        // Use the very same menu command as Ctrl/Command+J.
        *key = Key::Character('j');
        *modifiers = Modifiers::COMMAND;
    }
}

#[test]
fn indentation_keys_are_preserved_outside_completion() {
    for (active, original) in [(false, Modifiers::NONE), (true, Modifiers::SHIFT)] {
        let (mut key, mut modifiers) = (Key::Tab, original);
        route_tab(&mut key, &mut modifiers, active);
        assert_eq!((key, modifiers), (Key::Tab, original));
    }
}

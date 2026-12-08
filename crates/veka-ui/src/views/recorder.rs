//! `ShortcutRecorder`: a field that records a keyboard shortcut, as an editor's preferences ask for one.
//!
//! ```
//! # use veka_ui::prelude::*;
//! # fn vue() -> impl View {
//! component(|| {
//!     let raccourci = State::new(None::<(KeyEquivalent, Modifiers)>);
//!     ShortcutRecorder(raccourci)
//! })
//! # }
//! ```

use veka_colora::Token;
use veka_foundation::{Key, Modifiers, shortcut_label};
use veka_graphics::{CornerRadii, Shape};

use crate::element::{Element, component};
use crate::state::State;
use crate::views::{Bind, KeyPressResult, Text};

/// A recorded shortcut.
pub type Shortcut = Option<(Key, Modifiers)>;

/// A field that shows `shortcut` and records a new one: click it (or Tab to it), then press the keys.
/// A key needs ⌘, Ctrl, Alt or ⌥ (but F1 to F24, which may be alone); Escape gives up, ⌫ or Suppr clears.
#[allow(non_snake_case)]
pub fn ShortcutRecorder(shortcut: impl Into<Bind<Shortcut>>) -> Element {
    let shortcut = shortcut.into();
    component(move || {
        let focused = State::new(false);
        let current = (shortcut.get)();
        let recording = focused.get();
        let label = match (recording, current) {
            (true, _) => Text("Tapez le raccourci…").foreground(Token::Accent),
            (false, Some((k, m))) => Text(shortcut_label(k, m, cfg!(target_os = "macos"))),
            (false, None) => Text("Aucun raccourci").foreground(Token::Placeholder),
        };
        let set = shortcut.set.clone();
        label
            .padding_hv(10, 4)
            .frame_width(160)
            .background_shape(Token::Fill, Shape::RoundedRectangle(CornerRadii::all(6.0)))
            .focusable()
            .focused(focused)
            .on_any_key_press(move |press| {
                if !focused.get() {
                    return KeyPressResult::Ignored;
                }
                let m = press.modifiers;
                match press.key {
                    Key::Escape if m.is_empty() => focused.set(false),
                    Key::Backspace | Key::Delete if m.is_empty() => {
                        set(None);
                        focused.set(false);
                    }
                    // Tab moves the focus, as in any field.
                    Key::Tab => return KeyPressResult::Ignored,
                    k @ Key::F(_) => {
                        set(Some((k, m)));
                        focused.set(false);
                    }
                    k if m.contains(Modifiers::CONTROL)
                        || m.contains(Modifiers::META)
                        || m.contains(Modifiers::ALT) =>
                    {
                        set(Some((k, m)));
                        focused.set(false);
                    }
                    // A key alone would type: not a shortcut.
                    _ => {}
                }
                KeyPressResult::Handled
            })
    })
}

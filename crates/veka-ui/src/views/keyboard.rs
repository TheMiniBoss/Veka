//! Keyboard and focus (step 9): `.focusable`, `.focused`, `.on_key_press`, `.keyboard_shortcut`.

use std::rc::Rc;

use veka_foundation::{Key, Modifiers, Rect};
use veka_graphics::Shape;

use crate::element::{Action, Element};
use crate::primitive::{EventCx, EventResult, KeyEvent, PaintCx, PointerEvent, Primitive};
use crate::state::State;

/// What an `.on_key_press` returns: the key is taken, or left to the views above.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyPressResult {
    Handled,
    Ignored,
}

/// A key, as `.on_key_press` receives it.
pub type KeyPress = KeyEvent;

/// The primitive of `.focusable()`: the view takes the focus and the accent ring surrounds it. The ring is
/// for the keyboard: a click gives the focus without it, until a key is used.
#[derive(Clone, Debug, PartialEq)]
pub struct Focusable;

impl Primitive for Focusable {
    fn name(&self) -> &'static str {
        "focusable"
    }

    fn focusable(&self) -> bool {
        true
    }

    // A click on the view gives it the focus, without taking the pointer from what is inside.
    fn hit_shape(&self) -> Option<Shape> {
        Some(Shape::Rectangle)
    }

    fn pointer(&self, _cx: &mut EventCx<'_>, _event: PointerEvent) -> EventResult {
        EventResult::default()
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        cx.paint_children();
        if cx.shows_focus() {
            match shape_radius(cx, rect) {
                Some(radius) => ring(cx, rect, radius),
                None => paint_focus_ring(cx, rect),
            }
        }
    }
}

/// The radius of the corners of the shape the view is made of, alone in its place (`Capsule().focusable()`,
/// or a `.contentShape`), modifiers aside. `None`: it has no shape of its own.
fn shape_radius(cx: &PaintCx<'_>, rect: Rect) -> Option<f32> {
    let half = rect.width().min(rect.height()) * 0.5;
    let of = |shape: Shape| match shape {
        Shape::Rectangle => None,
        Shape::Capsule | Shape::Circle | Shape::Ellipse => Some(half),
        Shape::RoundedRectangle(r) => Some(r.top_left.min(half)),
    };
    let mut at = cx.node;
    loop {
        let node = &cx.tree.nodes[at];
        if node.rect.size != cx.tree.nodes[cx.node].rect.size {
            return None;
        }
        let prim = node.prim.as_ref() as &dyn std::any::Any;
        if let Some(s) = prim.downcast_ref::<super::ShapePrim>() {
            return match s.radius {
                Some(r) => Some(r.radius(cx, at, node.rect).min(half)),
                None => of(s.shape),
            };
        }
        if let Some(s) = prim.downcast_ref::<super::ContentShapePrim>() {
            return of(s.shape);
        }
        let mut kids = cx.tree.live_children_iter(at);
        match (kids.next(), kids.next()) {
            (Some(only), None) => at = only,
            _ => return None,
        }
    }
}

/// The focus ring, as on macOS: the accent color around the view, apart from it by a small space (it also
/// shows around a view of the accent color).
///
/// In Abstract Waves it is a ring of the spectrum, rounded as the controls.
pub fn paint_focus_ring(cx: &mut PaintCx<'_>, rect: Rect) {
    // A one-line control is a capsule, a taller view has round corners.
    let radius = super::waves_controls::field_radius(&cx.env().clone(), rect);
    super::waves_controls::focus_ring(cx, rect, radius);
}

/// The ring around a view whose corners have this radius.
fn ring(cx: &mut PaintCx<'_>, rect: Rect, radius: f32) {
    super::waves_controls::focus_ring(cx, rect, radius);
}

/// The primitive of `.focused(…)`: binds the focus of the subtree to a state.
#[derive(Clone)]
pub struct FocusBinding {
    /// Does the state ask for the focus for this subtree?
    pub is_on: Rc<dyn Fn() -> bool>,
    /// The subtree takes (`true`) or loses (`false`) the focus.
    pub set: Rc<dyn Fn(bool)>,
}

impl std::fmt::Debug for FocusBinding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("FocusBinding")
    }
}

impl Primitive for FocusBinding {
    fn name(&self) -> &'static str {
        "focused"
    }
}

/// The primitive of `.default_focus` and `.prefers_default_focus`.
#[derive(Clone)]
pub struct DefaultFocus {
    /// Gives the `.focused` state its value (`.default_focus`). `None`: the subtree itself takes the focus
    /// (`.prefers_default_focus`).
    pub request: Option<Rc<dyn Fn()>>,
    /// `.prefers_default_focus(false)`: nothing to give.
    pub active: bool,
}

/// Whether its window, sheet or popover has already given the default focus since it opened.
#[derive(Default)]
pub(crate) struct DefaultFocusState {
    pub(crate) given: bool,
}

impl std::fmt::Debug for DefaultFocus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DefaultFocus")
    }
}

impl Primitive for DefaultFocus {
    fn name(&self) -> &'static str {
        "defaultFocus"
    }

    fn create_state(&self) -> Box<dyn std::any::Any> {
        Box::<DefaultFocusState>::default()
    }
}

/// The primitive of `.focus_scope()`.
#[derive(Clone, Debug, PartialEq)]
pub struct FocusScope;

impl Primitive for FocusScope {
    fn name(&self) -> &'static str {
        "focusScope"
    }
}

/// The primitive of `.focus_section()`.
#[derive(Clone, Debug, PartialEq)]
pub struct FocusSection;

impl Primitive for FocusSection {
    fn name(&self) -> &'static str {
        "focusSection"
    }
}

/// The primitive of `.on_key_press`.
#[derive(Clone)]
pub struct KeyPressPrim {
    /// La touche attendue (`None` : toutes).
    pub key: Option<Key>,
    pub action: Rc<dyn Fn(KeyPress) -> KeyPressResult>,
}

impl std::fmt::Debug for KeyPressPrim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KeyPressPrim").field("key", &self.key).finish()
    }
}

impl Primitive for KeyPressPrim {
    fn name(&self) -> &'static str {
        "onKeyPress"
    }

    fn key(&self, _cx: &mut EventCx<'_>, event: &KeyEvent) -> EventResult {
        if self.key.is_some_and(|k| k != event.key) {
            return EventResult::default();
        }
        // The action may change a state: it runs at once (nothing is borrowed here).
        let handled = (self.action)(*event) == KeyPressResult::Handled;
        EventResult {
            handled,
            ..Default::default()
        }
    }
}

/// The primitive of `.keyboard_shortcut`.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyboardShortcut {
    pub key: Key,
    pub modifiers: Modifiers,
}

impl KeyboardShortcut {
    /// `.keyboardShortcut("")` in `.vk`: no shortcut (no keyboard sends F0), with the same view around as
    /// a shortcut, so that going from one to the other keeps the views inside.
    pub(crate) const NONE: KeyboardShortcut = KeyboardShortcut {
        key: Key::F(0),
        modifiers: Modifiers::NONE,
    };
}

impl Primitive for KeyboardShortcut {
    fn name(&self) -> &'static str {
        "keyboardShortcut"
    }

    fn keyboard_shortcut(&self) -> Option<(Key, Modifiers)> {
        Some((self.key, self.modifiers))
    }
}

impl Element {
    /// The view can take the keyboard focus (click, Tab), and then receives the keys of `.on_key_press`. A
    /// ring of the accent color surrounds it as long as it has it.
    pub fn focusable(self) -> Element {
        self.wrap(Focusable)
    }

    /// Binds the focus to a boolean, as SwiftUI's `.focused($isActive)`: it becomes `true` when the subtree
    /// takes the focus, and setting it to `true` gives the focus to the first view of the subtree that can
    /// take it.
    pub fn focused(self, state: State<bool>) -> Element {
        self.wrap(FocusBinding {
            is_on: Rc::new(move || state.try_with(|v| *v).unwrap_or(false)),
            set: Rc::new(move |on| {
                if state.try_with(|v| *v) != Some(on) && state.is_alive() {
                    state.set(on);
                }
            }),
        })
    }

    /// Binds the focus to a value, as SwiftUI's `.focused($focus, equals: .name)`: `state` is `Some(value)`
    /// when the subtree has the focus, `None` when nothing bound has it any more.
    pub fn focused_equals<T: Clone + PartialEq + 'static>(
        self,
        state: State<Option<T>>,
        value: T,
    ) -> Element {
        let wanted = value.clone();
        self.wrap(FocusBinding {
            is_on: Rc::new(move || state.try_with(|v| v.as_ref() == Some(&wanted)).unwrap_or(false)),
            set: Rc::new(move |on| {
                let now = state.try_with(|v| v.clone());
                match (on, now) {
                    (true, Some(v)) if v.as_ref() != Some(&value) => state.set(Some(value.clone())),
                    (false, Some(Some(v))) if v == value => state.set(None),
                    _ => {}
                }
            }),
        })
    }

    /// Where the focus starts, as SwiftUI's `.defaultFocus($focus, .name)`: when the view appears in its window,
    /// or its sheet or popover opens, `state` takes `value` unless a view already has the focus.
    pub fn default_focus<T: Clone + 'static>(self, state: State<Option<T>>, value: T) -> Element {
        self.wrap(DefaultFocus {
            request: Some(Rc::new(move || {
                if state.is_alive() {
                    state.set(Some(value.clone()));
                }
            })),
            active: true,
        })
    }

    /// The focus starts on this view (the first one in it that can take it), without a state: when it
    /// appears in its window, when its sheet or popover opens, and when Tab enters its
    /// [`focus_scope`](Self::focus_scope). `false`: as if it was not there.
    pub fn prefers_default_focus(self, prefers: bool) -> Element {
        self.wrap(DefaultFocus {
            request: None,
            active: prefers,
        })
    }

    /// A group with its own default focus, as SwiftUI's `.focusScope`: Tab and ⇧Tab enter it by its view with
    /// `.prefers_default_focus`, rather than by its first or last one.
    pub fn focus_scope(self) -> Element {
        self.wrap(FocusScope)
    }

    /// The arrow keys move the focus between the views inside (a grid of cards, a row of buttons), then to
    /// the nearest other section, as SwiftUI's `.focusSection`. A view that uses the arrows itself (a text
    /// field, a slider) keeps them.
    pub fn focus_section(self) -> Element {
        self.wrap(FocusSection)
    }

    /// Reacts to a key, as SwiftUI's `.onKeyPress(.return) { … }`. The key comes from the view that has the
    /// focus and goes up to the root; `KeyPressResult::Handled` stops it there.
    pub fn on_key_press(self, key: Key, action: impl Fn(KeyPress) -> KeyPressResult + 'static) -> Element {
        self.wrap(KeyPressPrim {
            key: Some(key),
            action: Rc::new(action),
        })
    }

    /// As [`on_key_press`](Self::on_key_press), for all keys.
    pub fn on_any_key_press(self, action: impl Fn(KeyPress) -> KeyPressResult + 'static) -> Element {
        self.wrap(KeyPressPrim {
            key: None,
            action: Rc::new(action),
        })
    }

    /// Triggers the button (or the `.on_tap_gesture`) from anywhere in the window, as SwiftUI's
    /// `.keyboardShortcut`: `Key::Enter` for the default button, `Key::Escape` to cancel,
    /// `(Key::Character('s'), Modifiers::COMMAND)` for ⌘S / Ctrl+S.
    pub fn keyboard_shortcut(self, key: Key, modifiers: Modifiers) -> Element {
        self.wrap(KeyboardShortcut { key, modifiers })
    }
}

/// An action without a return value, taken as a key callback that always handles the key (`.onKeyPress` of
/// the schema and of `.vk`).
pub(crate) fn handled(action: Action) -> Rc<dyn Fn(KeyPress) -> KeyPressResult> {
    Rc::new(move |_| {
        action.call();
        KeyPressResult::Handled
    })
}

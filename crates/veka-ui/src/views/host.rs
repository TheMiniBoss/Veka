//! Host mode views: `host_passthrough`, a zone where the pointer goes to the host instead of Veka.
//!
//! The view keeps its place in the layout (a game viewport, for example). Pointer events that land on
//! it are not taken by Veka, and the callback receives the rectangle on screen each time it changes,
//! to convert coordinates.

use std::rc::Rc;

use veka_foundation::Rect;

use crate::element::Element;
use crate::primitive::Primitive;

/// The callback of `host_passthrough`: the zone's rectangle in window points.
pub type ZoneHandler = Rc<dyn Fn(Rect)>;

/// The primitive of `.host_passthrough(f)`.
#[derive(Clone)]
pub struct HostPassthroughPrim {
    pub handler: ZoneHandler,
}

impl std::fmt::Debug for HostPassthroughPrim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("HostPassthroughPrim")
    }
}

impl Primitive for HostPassthroughPrim {
    fn name(&self) -> &'static str {
        "hostPassthrough"
    }

    fn passes_pointer_to_host(&self) -> bool {
        true
    }
}

impl Element {
    /// Host mode: the pointer goes to the host over this view (a game viewport). `f` is called with
    /// the view's rectangle in window points, the first time and each time it changes.
    pub fn host_passthrough(self, f: impl Fn(Rect) + 'static) -> Element {
        self.wrap(HostPassthroughPrim { handler: Rc::new(f) })
    }
}

/// A floating window declared by a view ([`Element::floating_window`]).
#[derive(Clone)]
pub struct FloatingWindowPrim {
    pub id: Rc<str>,
    pub title: Rc<str>,
    /// Where the window is, in points of the window that declares it (its top left corner).
    pub frame: Rect,
    pub content: Element,
    /// The window was moved or resized by the person (its new frame).
    pub on_move: Option<Rc<dyn Fn(Rect)>>,
    /// The person asked to close the window.
    pub on_close: Option<crate::Action>,
    /// A new number each time the declaration is built again (its content may have changed).
    pub generation: u64,
}

impl std::fmt::Debug for FloatingWindowPrim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FloatingWindowPrim")
            .field("id", &self.id)
            .field("frame", &self.frame)
            .finish_non_exhaustive()
    }
}

impl Primitive for FloatingWindowPrim {
    fn name(&self) -> &'static str {
        "floatingWindow"
    }
}

thread_local! {
    static GENERATION: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// What a view declares as a floating window: [`Surface::floating_windows`](crate::Surface::floating_windows).
#[derive(Clone)]
pub struct FloatingWindow {
    pub id: Rc<str>,
    pub title: Rc<str>,
    pub frame: Rect,
    pub content: Element,
    pub on_move: Option<Rc<dyn Fn(Rect)>>,
    pub on_close: Option<crate::Action>,
    pub generation: u64,
}

impl std::fmt::Debug for FloatingWindow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FloatingWindow")
            .field("id", &self.id)
            .field("title", &self.title)
            .field("frame", &self.frame)
            .finish_non_exhaustive()
    }
}

impl Element {
    /// A real window of its own, next to the one of this view, that shows `content`, while this view is
    /// shown: a floating panel. `frame` is its place and size in points, from the top left corner of
    /// this view's window. Veka's apps open it as a window of the system; in host mode the host opens it
    /// (`veka_host_set_window_callbacks`). `id` names it: two windows of the same id are the same window.
    pub fn floating_window(
        self,
        id: impl Into<Rc<str>>,
        title: impl Into<Rc<str>>,
        frame: Rect,
        content: impl crate::View,
    ) -> FloatingWindowBuilder {
        FloatingWindowBuilder {
            element: self,
            prim: FloatingWindowPrim {
                id: id.into(),
                title: title.into(),
                frame,
                content: content.into_element(),
                on_move: None,
                on_close: None,
                generation: GENERATION.with(|g| {
                    g.set(g.get() + 1);
                    g.get()
                }),
            },
        }
    }
}

/// [`Element::floating_window`], with its callbacks.
pub struct FloatingWindowBuilder {
    element: Element,
    prim: FloatingWindowPrim,
}

impl FloatingWindowBuilder {
    /// The person moved or resized the window: `f` gets its new frame (keep it in a state).
    pub fn on_move(mut self, f: impl Fn(Rect) + 'static) -> Self {
        self.prim.on_move = Some(Rc::new(f));
        self
    }

    /// The person asked to close the window (its close button): `f` removes it from the views, or not.
    pub fn on_close(mut self, f: impl Fn() + 'static) -> Self {
        self.prim.on_close = Some(crate::Action::new(f));
        self
    }
}

impl crate::View for FloatingWindowBuilder {
    fn into_element(self) -> Element {
        self.element.wrap(self.prim)
    }
}

impl From<&FloatingWindowPrim> for FloatingWindow {
    fn from(p: &FloatingWindowPrim) -> Self {
        FloatingWindow {
            id: p.id.clone(),
            title: p.title.clone(),
            frame: p.frame,
            content: p.content.clone(),
            on_move: p.on_move.clone(),
            on_close: p.on_close.clone(),
            generation: p.generation,
        }
    }
}

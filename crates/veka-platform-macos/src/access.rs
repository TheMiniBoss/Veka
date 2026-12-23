//! VoiceOver: the tree of each window goes to NSAccessibility through AccessKit, which subclasses the
//! window's view.

use std::cell::RefCell;
use std::ffi::c_void;

use veka_platform::accesskit::{ActionHandler, ActionRequest, ActivationHandler, TreeUpdate};
use veka_platform::{PlatformEvent, WindowId};

/// The adapter of a window (none before the view exists).
#[derive(Default)]
pub(crate) struct Access(RefCell<Option<accesskit_macos::SubclassingAdapter>>);

impl std::fmt::Debug for Access {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Access")
    }
}

impl Access {
    /// Subclasses `view` (before it is shown or focused). `redraw` asks a frame: the tree comes with it.
    ///
    /// # Safety
    ///
    /// `view` is a valid `NSView`.
    pub(crate) unsafe fn install(&self, view: *mut c_void, window: WindowId, redraw: Box<dyn Fn()>) {
        // SAFETY: contract of the function.
        let adapter =
            unsafe { accesskit_macos::SubclassingAdapter::new(view, Activation(redraw), Actions(window)) };
        *self.0.borrow_mut() = Some(adapter);
    }

    pub(crate) fn update(&self, tree: &mut dyn FnMut() -> TreeUpdate) {
        let events = self
            .0
            .borrow_mut()
            .as_mut()
            .and_then(|a| a.update_if_active(tree));
        if let Some(events) = events {
            events.raise();
        }
    }

    pub(crate) fn focus_changed(&self, focused: bool) {
        let events = self
            .0
            .borrow_mut()
            .as_mut()
            .and_then(|a| a.update_view_focus_state(focused));
        if let Some(events) = events {
            events.raise();
        }
    }
}

/// The first time VoiceOver looks at the window: the tree comes with the next frame.
struct Activation(Box<dyn Fn()>);

impl ActivationHandler for Activation {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        (self.0)();
        None
    }
}

/// What VoiceOver asks (on the main thread): an event for the app.
struct Actions(WindowId);

impl ActionHandler for Actions {
    fn do_action(&mut self, request: ActionRequest) {
        // Not now: AccessKit is still in the middle of this call, and the action may run a modal panel.
        super::mac::push_later(PlatformEvent::AccessibilityAction {
            window: self.0,
            request,
        });
    }
}

/// VoiceOver for a view Veka does not own (host mode: Unreal, Unity…): the host gives its `NSView`.
pub struct NativeAccess {
    adapter: accesskit_macos::SubclassingAdapter,
    requests: std::rc::Rc<RefCell<Vec<ActionRequest>>>,
    wants_tree: std::rc::Rc<std::cell::Cell<bool>>,
}

struct HostActions(std::rc::Rc<RefCell<Vec<ActionRequest>>>);

impl ActionHandler for HostActions {
    fn do_action(&mut self, request: ActionRequest) {
        self.0.borrow_mut().push(request);
    }
}

struct HostActivation(std::rc::Rc<std::cell::Cell<bool>>);

impl ActivationHandler for HostActivation {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        self.0.set(true);
        None
    }
}

impl NativeAccess {
    /// Subclasses the host's `view`.
    ///
    /// # Safety
    ///
    /// `view` is a valid `NSView`, alive as long as this.
    pub unsafe fn new(view: *mut c_void) -> Self {
        let requests = std::rc::Rc::new(RefCell::new(Vec::new()));
        let wants_tree = std::rc::Rc::new(std::cell::Cell::new(false));
        // SAFETY: contract of the function.
        let adapter = unsafe {
            accesskit_macos::SubclassingAdapter::new(
                view,
                HostActivation(wants_tree.clone()),
                HostActions(requests.clone()),
            )
        };
        Self {
            adapter,
            requests,
            wants_tree,
        }
    }

    /// A screen reader waits for the tree (give it with the next frame).
    pub fn wants_tree(&self) -> bool {
        self.wants_tree.get()
    }

    /// Gives the tree, if a screen reader listens.
    pub fn update(&mut self, tree: &mut dyn FnMut() -> TreeUpdate) {
        self.wants_tree.set(false);
        if let Some(events) = self.adapter.update_if_active(tree) {
            events.raise();
        }
    }

    /// The host's window took or lost the keyboard focus.
    pub fn set_focused(&mut self, focused: bool) {
        if let Some(events) = self.adapter.update_view_focus_state(focused) {
            events.raise();
        }
    }

    /// What VoiceOver asked since the last call.
    pub fn take_requests(&self) -> Vec<ActionRequest> {
        std::mem::take(&mut *self.requests.borrow_mut())
    }
}

//! What each view says it is to assistive technologies (VoiceOver, Narrator), without code: a `Button` is a
//! button, a `Toggle` a switch with its state, a `Slider` a value one increases or decreases. The tree goes
//! to the system through [AccessKit](https://accesskit.dev) ([`Surface::accessibility_update`]), and what
//! the screen reader asks comes back through [`Surface::perform_accessibility_action`].
//!
//! [`Surface::accessibility_update`]: crate::Surface::accessibility_update
//! [`Surface::perform_accessibility_action`]: crate::Surface::perform_accessibility_action

pub use accesskit;
use accesskit::{Action as AkAction, Role, Toggled};

/// What a primitive says of itself (`Primitive::accessibility`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AccessInfo {
    pub role: Role,
    /// Its name ("Save"). `None`: the texts inside it, for a leaf.
    pub label: Option<String>,
    /// Its value as text (the text of a field, "50 %").
    pub value: Option<String>,
    pub toggled: Option<Toggled>,
    /// Value, minimum, maximum and step of a slider or a stepper.
    pub numeric: Option<(f64, f64, f64, f64)>,
    pub selected: Option<bool>,
    pub expanded: Option<bool>,
    pub placeholder: Option<String>,
    pub read_only: bool,
    /// What a screen reader can do with it (besides `Focus`, given to any view that takes the focus).
    pub actions: Vec<AkAction>,
    /// The texts inside make its label and are not elements of their own (a button, a link).
    pub leaf: bool,
}

impl AccessInfo {
    pub fn new(role: Role) -> Self {
        Self {
            role,
            ..Default::default()
        }
    }

    /// A control one clicks, named by the texts inside it.
    pub fn clickable(role: Role) -> Self {
        Self {
            role,
            actions: vec![AkAction::Click],
            leaf: true,
            ..Default::default()
        }
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.value = Some(value.into());
        self
    }

    pub fn action(mut self, action: AkAction) -> Self {
        self.actions.push(action);
        self
    }
}

/// What a screen reader asks a primitive to change (`Primitive::accessibility_request`).
#[derive(Clone, Debug, PartialEq)]
pub enum AccessRequest {
    Increment,
    Decrement,
    /// A new text (a field).
    SetValue(String),
    /// A new number (a slider).
    SetNumber(f64),
}

/// How a screen reader says an [`announce`]ment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AnnouncementPriority {
    /// After what it is saying.
    #[default]
    Default,
    /// At once: an error that stops the task.
    High,
}

/// What the screen reader has to say.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Announcement {
    pub(crate) text: String,
    pub(crate) priority: AnnouncementPriority,
}

thread_local! {
    static ANNOUNCEMENTS: std::cell::RefCell<Vec<Announcement>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The screen reader says `text`, as `AccessibilityNotification.Announcement` of SwiftUI: for what changes
/// without the focus moving there ("Saved", "3 results"). Nothing is shown, and nothing happens without a
/// screen reader.
///
/// ```
/// veka_ui::announce("3 results");
/// ```
pub fn announce(text: impl Into<String>) {
    announce_with(text, AnnouncementPriority::Default);
}

/// As [`announce`], with a priority.
pub fn announce_with(text: impl Into<String>, priority: AnnouncementPriority) {
    let text = text.into();
    if !text.trim().is_empty() {
        ANNOUNCEMENTS.with(|a| a.borrow_mut().push(Announcement { text, priority }));
    }
}

/// Announcements wait for the window in front.
pub(crate) fn announcing() -> bool {
    ANNOUNCEMENTS.with(|a| !a.borrow().is_empty())
}

pub(crate) fn take_announcements() -> Vec<Announcement> {
    ANNOUNCEMENTS.with(|a| std::mem::take(&mut *a.borrow_mut()))
}

/// The step of a slider without one: a tenth of its range.
pub(crate) fn default_step(lo: f64, hi: f64, step: Option<f64>) -> f64 {
    step.filter(|s| *s > 0.0).unwrap_or((hi - lo) / 10.0)
}

/// The value a slider or a stepper takes for `request`.
pub(crate) fn adjusted(value: f64, request: &AccessRequest, step: f64) -> Option<f64> {
    Some(match request {
        AccessRequest::Increment => value + step,
        AccessRequest::Decrement => value - step,
        AccessRequest::SetNumber(v) => *v,
        AccessRequest::SetValue(s) => s.trim().replace(',', ".").parse().ok()?,
    })
}

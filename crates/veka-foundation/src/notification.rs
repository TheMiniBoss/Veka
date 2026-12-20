//! A notification of the system (macOS Notification Center, Windows toasts).

use std::sync::atomic::{AtomicU64, Ordering};

/// A button of a [`Notification`]: its `id` comes back in [`NotificationResponse::action`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotificationAction {
    pub id: String,
    pub title: String,
}

/// What a notification shows. `Notification::new("Done", "The export is ready.")`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notification {
    /// Names it in [`NotificationResponse::notification`]; a new one with the same id replaces it.
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub body: String,
    pub actions: Vec<NotificationAction>,
    /// Plays the sound of the system.
    pub sound: bool,
}

impl Notification {
    pub fn new(title: impl Into<String>, body: impl Into<String>) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Notification {
            id: format!("veka-{}", NEXT.fetch_add(1, Ordering::Relaxed)),
            title: title.into(),
            subtitle: String::new(),
            body: body.into(),
            actions: Vec::new(),
            sound: true,
        }
    }

    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.id = id.into();
        self
    }

    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = subtitle.into();
        self
    }

    /// Adds a button.
    pub fn action(mut self, id: impl Into<String>, title: impl Into<String>) -> Self {
        self.actions.push(NotificationAction {
            id: id.into(),
            title: title.into(),
        });
        self
    }

    /// Without the sound of the system.
    pub fn silent(mut self) -> Self {
        self.sound = false;
        self
    }
}

/// The user clicked a notification of the app (`action`: `None`) or one of its buttons.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotificationResponse {
    /// [`Notification::id`].
    pub notification: String,
    /// [`NotificationAction::id`].
    pub action: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_notification_is_built_and_named() {
        let a = Notification::new("Done", "Ready")
            .subtitle("Export")
            .action("open", "Open");
        let b = Notification::new("Done", "Ready").silent().id("export");
        assert_ne!(a.id, Notification::new("x", "y").id);
        assert_eq!(a.actions[0].title, "Open");
        assert!(a.sound && !b.sound);
        assert_eq!(b.id, "export");
    }
}

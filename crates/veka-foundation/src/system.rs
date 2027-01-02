//! What the services of the system answer: global shortcuts, opening at login, the icon of the app, secrets.

use std::fmt;

/// Why the system did not do what the app asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SystemError {
    /// Another app has this shortcut already.
    Taken,
    /// A shortcut that cannot work: a letter without a modifier, or a key the keyboard does not have.
    InvalidShortcut,
    /// The user turned it off in the settings of the system: only they can turn it on again.
    NeedsApproval,
    /// Not here: the reason, as a sentence.
    Unavailable(&'static str),
    /// What the system said.
    Other(String),
}

impl fmt::Display for SystemError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SystemError::Taken => f.write_str("another app uses this shortcut"),
            SystemError::InvalidShortcut => {
                f.write_str("this shortcut needs a modifier, or a key that exists")
            }
            SystemError::NeedsApproval => f.write_str("turned off in the settings of the system"),
            SystemError::Unavailable(why) => f.write_str(why),
            SystemError::Other(e) => f.write_str(e),
        }
    }
}

impl std::error::Error for SystemError {}

/// Whether the app opens when the user logs in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LoginItemStatus {
    #[default]
    Disabled,
    Enabled,
    /// The app asked for it, and the user turned it off in the settings of the system (or has not allowed
    /// it yet).
    NeedsApproval,
}

/// The progress shown on the icon of the app.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AppProgress {
    /// From 0 to 1.
    Value(f32),
    /// Work of an unknown length.
    Indeterminate,
    /// Paused at this value (orange or yellow).
    Paused(f32),
    /// Stopped by an error at this value (red).
    Error(f32),
}

impl AppProgress {
    /// The same, with its value from 0 to 1 (not a number: 0).
    pub fn clamped(self) -> Self {
        let c = |v: f32| if v.is_nan() { 0.0 } else { v.clamp(0.0, 1.0) };
        match self {
            AppProgress::Value(v) => AppProgress::Value(c(v)),
            AppProgress::Paused(v) => AppProgress::Paused(c(v)),
            AppProgress::Error(v) => AppProgress::Error(c(v)),
            AppProgress::Indeterminate => self,
        }
    }
}

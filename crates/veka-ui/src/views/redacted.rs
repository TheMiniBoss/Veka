//! `.redacted(reason:)`, `.unredacted()` and `.privacy_sensitive()`, as in SwiftUI: while content loads,
//! texts become rounded bars and images grey shapes, in the place they will take.
//!
//! ```
//! # use veka_ui::prelude::*;
//! # fn vue(chargement: bool) -> impl View {
//! VStack![
//!     Text("Titre de l'article").font(Font::Headline),
//!     Text("Deux lignes de résumé qui arriveront bientôt."),
//! ]
//! .redacted(if chargement { RedactionReasons::PLACEHOLDER } else { RedactionReasons::NONE })
//! # }
//! ```

use veka_foundation::{Color, Rect};
use veka_graphics::{CornerRadii, Shape};

use crate::element::Element;
use crate::env::Environment;
use crate::primitive::{PaintCx, Primitive};

/// Why content is hidden, as SwiftUI's `RedactionReasons`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct RedactionReasons {
    /// The content is not there yet: every text and image shows a placeholder (`.placeholder`).
    pub placeholder: bool,
    /// Private content: only the views marked `.privacy_sensitive()` show a placeholder (`.privacy`).
    pub privacy: bool,
}

impl RedactionReasons {
    pub const NONE: RedactionReasons = RedactionReasons {
        placeholder: false,
        privacy: false,
    };
    pub const PLACEHOLDER: RedactionReasons = RedactionReasons {
        placeholder: true,
        privacy: false,
    };
    pub const PRIVACY: RedactionReasons = RedactionReasons {
        placeholder: false,
        privacy: true,
    };

    pub fn is_empty(self) -> bool {
        !self.placeholder && !self.privacy
    }

    /// Both sets of reasons.
    pub fn union(self, other: RedactionReasons) -> RedactionReasons {
        RedactionReasons {
            placeholder: self.placeholder || other.placeholder,
            privacy: self.privacy || other.privacy,
        }
    }

    /// From its name in the `.vk` and the C: `"placeholder"`, `"privacy"`, or `""` (none).
    pub fn from_name(name: &str) -> Option<RedactionReasons> {
        Some(match name {
            "placeholder" => Self::PLACEHOLDER,
            "privacy" => Self::PRIVACY,
            "" | "none" => Self::NONE,
            _ => return None,
        })
    }
}

/// Whether the views here draw a placeholder instead of their content.
pub(crate) fn is_redacted(env: &Environment) -> bool {
    let r = env.redaction_reasons;
    r.placeholder || (r.privacy && env.privacy_sensitive)
}

/// The color of placeholders: the foreground, faint.
pub(crate) fn placeholder_color(env: &Environment) -> Color {
    let mut c = env.text_style().color;
    c.a *= 0.18;
    c
}

/// A placeholder over `rect` (an image, a symbol).
pub(crate) fn paint_placeholder(cx: &mut PaintCx<'_>, rect: Rect) {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let color = placeholder_color(cx.env());
    let radius = (rect.width().min(rect.height()) * 0.18).min(8.0);
    cx.list()
        .fill(Shape::RoundedRectangle(CornerRadii::all(radius)), rect, color);
}

/// The bars of a text shown as a placeholder: one per line, over its characters (spaces at the ends
/// left out), a little lower than the line.
pub(crate) fn text_bars(boxes: &[(usize, Rect)], text: &str) -> Vec<Rect> {
    let mut lines: Vec<Rect> = Vec::new();
    for (byte, r) in boxes {
        let blank = text[*byte..].chars().next().is_none_or(char::is_whitespace);
        if blank || r.width() <= 0.0 {
            continue;
        }
        match lines.iter_mut().find(|l| (l.y() - r.y()).abs() < 0.5) {
            Some(l) => *l = l.union(r),
            None => lines.push(*r),
        }
    }
    lines
        .into_iter()
        .map(|l| {
            let h = l.height() * 0.62;
            Rect::new(l.x(), l.y() + (l.height() - h) * 0.5, l.width(), h)
        })
        .collect()
}

/// The modifiers of redaction, in the environment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RedactionPrim {
    /// `.redacted(reason:)`: adds reasons.
    Redacted(RedactionReasons),
    /// `.unredacted()`: no reasons below.
    Unredacted,
    /// `.privacy_sensitive()`: hidden when the reason is `.privacy`.
    PrivacySensitive(bool),
}

impl Primitive for RedactionPrim {
    fn name(&self) -> &'static str {
        match self {
            RedactionPrim::Redacted(_) => "redacted",
            RedactionPrim::Unredacted => "unredacted",
            RedactionPrim::PrivacySensitive(_) => "privacySensitive",
        }
    }

    fn update_env(&self, env: &mut crate::env::EnvironmentEdit<'_>) -> bool {
        match self {
            RedactionPrim::Redacted(r) => env.redaction_reasons = env.redaction_reasons.union(*r),
            RedactionPrim::Unredacted => env.redaction_reasons = RedactionReasons::NONE,
            RedactionPrim::PrivacySensitive(v) => env.privacy_sensitive = *v,
        }
        true
    }
}

impl Element {
    /// Shows the texts and images of the view as placeholders, as `.redacted(reason:)` of SwiftUI:
    /// `RedactionReasons::PLACEHOLDER` while content loads, `RedactionReasons::PRIVACY` to hide only the
    /// views marked `.privacy_sensitive()`. The views keep their size and still react.
    pub fn redacted(self, reason: RedactionReasons) -> Element {
        self.wrap(RedactionPrim::Redacted(reason))
    }

    /// Shows this view as it is, even inside `.redacted(…)`.
    pub fn unredacted(self) -> Element {
        self.wrap(RedactionPrim::Unredacted)
    }

    /// Hides this view when the reason is `RedactionReasons::PRIVACY`, as `.privacySensitive()`.
    pub fn privacy_sensitive(self) -> Element {
        self.wrap(RedactionPrim::PrivacySensitive(true))
    }
}

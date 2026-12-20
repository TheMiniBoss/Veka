//! What assistive technologies say of a view, as SwiftUI's `.accessibilityLabel` and `.accessibilityHint`.
//!
//! The values are kept on the tree and read with [`Surface::accessibility_elements`]. Veka does not yet
//! publish them to VoiceOver or Narrator: see "Current screen reader support" in the Veka Guidelines.
//!
//! [`Surface::accessibility_elements`]: crate::Surface::accessibility_elements

use veka_foundation::Rect;

use crate::element::Element;
use crate::primitive::Primitive;

/// The primitive of `.accessibility_label` and `.accessibility_hint`: the view keeps its layout and look.
#[derive(Clone, Debug, PartialEq)]
pub struct AccessibilityPrim {
    pub label: Option<String>,
    pub hint: Option<String>,
}

impl Primitive for AccessibilityPrim {
    fn name(&self) -> &'static str {
        "accessibility"
    }
}

/// A view with an accessibility label or hint, as [`Surface::accessibility_elements`] gives it.
///
/// [`Surface::accessibility_elements`]: crate::Surface::accessibility_elements
#[derive(Clone, Debug, PartialEq)]
pub struct AccessibilityElement {
    /// Where the view is, in the window.
    pub rect: Rect,
    /// What is said instead of the view's content (`None`: its content).
    pub label: Option<String>,
    /// What happens when the view is used, said after the label.
    pub hint: Option<String>,
}

impl Element {
    /// What a screen reader says for this view instead of its content, like `.accessibilityLabel` of
    /// SwiftUI: name an icon-only button by its action ("Delete"), not by its symbol.
    pub fn accessibility_label(self, label: impl Into<String>) -> Element {
        self.wrap(AccessibilityPrim {
            label: Some(label.into()),
            hint: None,
        })
    }

    /// What using this view does, said after its label, like `.accessibilityHint` of SwiftUI ("Moves the
    /// file to the Trash"). Use it when the label alone does not say it.
    pub fn accessibility_hint(self, hint: impl Into<String>) -> Element {
        self.wrap(AccessibilityPrim {
            label: None,
            hint: Some(hint.into()),
        })
    }
}

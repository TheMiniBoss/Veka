//! What assistive technologies (VoiceOver, Narrator) say of a view, and what they can do with it, with the
//! names of SwiftUI: `.accessibility_label`, `.accessibility_value`, `.accessibility_add_traits`…
//!
//! Every view of Veka already says what it is (a button, a switch and its state, a slider and its value, a
//! text field and its text): these modifiers change or complete it. The tree goes to the system through
//! AccessKit ([`Surface::accessibility_update`]).
//!
//! [`Surface::accessibility_update`]: crate::Surface::accessibility_update

use std::fmt;
use std::rc::Rc;

use veka_foundation::Rect;

use crate::element::{Action, Element};
use crate::primitive::Primitive;

/// What a view is, for assistive technologies, as SwiftUI's `AccessibilityTraits`. Added to (or removed
/// from) what the view already says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct AccessibilityTraits(pub u32);

impl AccessibilityTraits {
    pub const NONE: Self = Self(0);
    /// Something one clicks.
    pub const IS_BUTTON: Self = Self(1);
    /// The title of a part of the window: screen readers jump from one to the next.
    pub const IS_HEADER: Self = Self(1 << 1);
    /// The chosen one among others (a row, a tab).
    pub const IS_SELECTED: Self = Self(1 << 2);
    /// A link to a page.
    pub const IS_LINK: Self = Self(1 << 3);
    /// A picture.
    pub const IS_IMAGE: Self = Self(1 << 4);
    /// A text that does not change.
    pub const IS_STATIC_TEXT: Self = Self(1 << 5);
    /// Something that is on or off.
    pub const IS_TOGGLE: Self = Self(1 << 6);
    /// A part that takes the whole attention (the rest is not read).
    pub const IS_MODAL: Self = Self(1 << 7);
    /// A field to search.
    pub const IS_SEARCH_FIELD: Self = Self(1 << 8);
    /// Its value changes often (a timer): read less often.
    pub const UPDATES_FREQUENTLY: Self = Self(1 << 9);

    /// Every trait of `other` is in `self`.
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0 && other.0 != 0
    }

    /// The traits by their names in SwiftUI (`isButton`, `isHeader`…), for `.vk` and C.
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "isButton" => Self::IS_BUTTON,
            "isHeader" => Self::IS_HEADER,
            "isSelected" => Self::IS_SELECTED,
            "isLink" => Self::IS_LINK,
            "isImage" => Self::IS_IMAGE,
            "isStaticText" => Self::IS_STATIC_TEXT,
            "isToggle" => Self::IS_TOGGLE,
            "isModal" => Self::IS_MODAL,
            "isSearchField" => Self::IS_SEARCH_FIELD,
            "updatesFrequently" => Self::UPDATES_FREQUENTLY,
            _ => return None,
        })
    }
}

impl std::ops::BitOr for AccessibilityTraits {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

/// What becomes of the views inside one made an accessibility element (`.accessibility_element(children:)`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AccessibilityChildBehavior {
    /// They are not read: the element says only its own label.
    #[default]
    Ignore,
    /// Their texts make the element's label, read in one go (a row with a title and a date).
    Combine,
    /// They stay elements of their own, inside this one (a group with a name).
    Contain,
}

impl AccessibilityChildBehavior {
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "ignore" => Self::Ignore,
            "combine" => Self::Combine,
            "contain" => Self::Contain,
            _ => return None,
        })
    }
}

/// The direction of a swipe up or down on an adjustable element (`.accessibility_adjustable_action`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessibilityAdjustmentDirection {
    Increment,
    Decrement,
}

/// The level of a heading (`.accessibility_heading`): `H1` for the title of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessibilityHeadingLevel {
    Unspecified,
    H1,
    H2,
    H3,
    H4,
    H5,
    H6,
}

impl AccessibilityHeadingLevel {
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "unspecified" => Self::Unspecified,
            "h1" => Self::H1,
            "h2" => Self::H2,
            "h3" => Self::H3,
            "h4" => Self::H4,
            "h5" => Self::H5,
            "h6" => Self::H6,
            _ => return None,
        })
    }

    /// 1 to 6, or 0 when unspecified.
    pub fn number(self) -> usize {
        match self {
            Self::Unspecified => 0,
            Self::H1 => 1,
            Self::H2 => 2,
            Self::H3 => 3,
            Self::H4 => 4,
            Self::H5 => 5,
            Self::H6 => 6,
        }
    }
}

/// The function of `.accessibility_adjustable_action`.
#[derive(Clone)]
pub struct AdjustFn(pub Rc<dyn Fn(AccessibilityAdjustmentDirection)>);

impl fmt::Debug for AdjustFn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("AdjustFn")
    }
}

impl PartialEq for AdjustFn {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// A binding of `.accessibility_focused`: true while the screen reader is on the view.
#[derive(Clone)]
pub struct AccessFocusBinding(pub super::Bind<bool>);

impl fmt::Debug for AccessFocusBinding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("AccessFocusBinding")
    }
}

impl PartialEq for AccessFocusBinding {
    fn eq(&self, _: &Self) -> bool {
        false
    }
}

/// The primitive of the `.accessibility_…` modifiers: the view keeps its layout and look. Each modifier
/// sets one field; a chain of them on a view adds up (the outermost wins for a field set twice).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AccessibilityPrim {
    pub label: Option<String>,
    pub hint: Option<String>,
    pub value: Option<String>,
    pub add_traits: AccessibilityTraits,
    pub remove_traits: AccessibilityTraits,
    pub hidden: Option<bool>,
    /// `.accessibility_element(children:)`: the view is one element.
    pub element: Option<AccessibilityChildBehavior>,
    /// `.accessibility_action(named:)`: the actions a screen reader offers in its menu.
    pub actions: Vec<(String, Action)>,
    pub adjustable: Option<AdjustFn>,
    pub sort_priority: Option<f64>,
    pub heading: Option<AccessibilityHeadingLevel>,
    pub identifier: Option<String>,
    pub focused: Option<AccessFocusBinding>,
}

impl Primitive for AccessibilityPrim {
    fn local_layout(&self) -> bool {
        true
    }

    fn same_layout(&self, new: &dyn Primitive) -> bool {
        (new as &dyn std::any::Any).is::<Self>()
    }

    fn name(&self) -> &'static str {
        "accessibility"
    }
}

impl AccessibilityPrim {
    /// Adds what `outer` (a modifier around this one) sets.
    pub(crate) fn merge_outer(&mut self, outer: &AccessibilityPrim) {
        fn pick<T: Clone>(mine: &mut Option<T>, outer: &Option<T>) {
            if outer.is_some() {
                mine.clone_from(outer);
            }
        }
        pick(&mut self.label, &outer.label);
        pick(&mut self.hint, &outer.hint);
        pick(&mut self.value, &outer.value);
        self.add_traits = self.add_traits | outer.add_traits;
        self.remove_traits = self.remove_traits | outer.remove_traits;
        pick(&mut self.hidden, &outer.hidden);
        pick(&mut self.element, &outer.element);
        self.actions.extend(outer.actions.iter().cloned());
        pick(&mut self.adjustable, &outer.adjustable);
        pick(&mut self.sort_priority, &outer.sort_priority);
        pick(&mut self.heading, &outer.heading);
        pick(&mut self.identifier, &outer.identifier);
        pick(&mut self.focused, &outer.focused);
    }
}

/// A view with accessibility modifiers, as [`Surface::accessibility_elements`] gives it.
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
    /// Its identifier (`.accessibility_identifier`), for tests.
    pub identifier: Option<String>,
}

impl Element {
    fn access(self, prim: AccessibilityPrim) -> Element {
        self.wrap(prim)
    }

    /// What a screen reader says for this view instead of its content, like `.accessibilityLabel` of
    /// SwiftUI: name an icon-only button by its action ("Delete"), not by its symbol.
    pub fn accessibility_label(self, label: impl Into<String>) -> Element {
        self.access(AccessibilityPrim {
            label: Some(crate::localization::localized(label.into())),
            ..Default::default()
        })
    }

    /// What using this view does, said after its label, like `.accessibilityHint` of SwiftUI ("Moves the
    /// file to the Trash"). Use it when the label alone does not say it.
    pub fn accessibility_hint(self, hint: impl Into<String>) -> Element {
        self.access(AccessibilityPrim {
            hint: Some(hint.into()),
            ..Default::default()
        })
    }

    /// The value said after the label ("50 %", "3 of 10"), when the view's own does not say it well.
    pub fn accessibility_value(self, value: impl Into<String>) -> Element {
        self.access(AccessibilityPrim {
            value: Some(value.into()),
            ..Default::default()
        })
    }

    /// Adds traits to what the view says it is (`AccessibilityTraits::IS_HEADER` on a title).
    pub fn accessibility_add_traits(self, traits: AccessibilityTraits) -> Element {
        self.access(AccessibilityPrim {
            add_traits: traits,
            ..Default::default()
        })
    }

    /// Removes traits from what the view says it is.
    pub fn accessibility_remove_traits(self, traits: AccessibilityTraits) -> Element {
        self.access(AccessibilityPrim {
            remove_traits: traits,
            ..Default::default()
        })
    }

    /// Hides the view and what it holds from screen readers (a decoration).
    pub fn accessibility_hidden(self, hidden: bool) -> Element {
        self.access(AccessibilityPrim {
            hidden: Some(hidden),
            ..Default::default()
        })
    }

    /// Makes the view one element for screen readers; `children` says what becomes of the views inside.
    pub fn accessibility_element(self, children: AccessibilityChildBehavior) -> Element {
        self.access(AccessibilityPrim {
            element: Some(children),
            ..Default::default()
        })
    }

    /// An action a screen reader offers for this view in its menu ("Delete", "Reply"), like
    /// `.accessibilityAction(named:)` of SwiftUI: the actions of a swipe or of a context menu.
    pub fn accessibility_action(self, name: impl Into<String>, action: impl FnMut() + 'static) -> Element {
        self.access(AccessibilityPrim {
            actions: vec![(name.into(), Action::new(action))],
            ..Default::default()
        })
    }

    /// What a swipe up or down does on this view (it becomes adjustable, as a slider).
    pub fn accessibility_adjustable_action(
        self,
        f: impl Fn(AccessibilityAdjustmentDirection) + 'static,
    ) -> Element {
        self.access(AccessibilityPrim {
            adjustable: Some(AdjustFn(Rc::new(f))),
            ..Default::default()
        })
    }

    /// The order in which screen readers go through views of the same container: the higher first
    /// (0 by default).
    pub fn accessibility_sort_priority(self, priority: f64) -> Element {
        self.access(AccessibilityPrim {
            sort_priority: Some(priority),
            ..Default::default()
        })
    }

    /// Makes the view a heading of this level.
    pub fn accessibility_heading(self, level: AccessibilityHeadingLevel) -> Element {
        self.access(AccessibilityPrim {
            heading: Some(level),
            add_traits: AccessibilityTraits::IS_HEADER,
            ..Default::default()
        })
    }

    /// A name for tests and automation (never said): `Surface::accessibility_elements` and the MCP server
    /// find the view by it.
    pub fn accessibility_identifier(self, identifier: impl Into<String>) -> Element {
        self.access(AccessibilityPrim {
            identifier: Some(identifier.into()),
            ..Default::default()
        })
    }

    /// `focused` is true while the screen reader is on this view; setting it to true moves it there.
    pub fn accessibility_focused(self, focused: impl Into<super::Bind<bool>>) -> Element {
        self.access(AccessibilityPrim {
            focused: Some(AccessFocusBinding(focused.into())),
            ..Default::default()
        })
    }
}

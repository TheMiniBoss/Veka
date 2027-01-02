//! `.alert` and `.confirmation_dialog`, as in SwiftUI: a title, a message and buttons with a role, drawn
//! by Veka in a sheet (the same look as the rest, in an app or in a host such as Unreal or Unity).
//!
//! A click on a button closes the alert, then runs its action. Enter runs the default button (the first
//! one without a role), Escape the `Cancel` one (or just closes the alert).
//!
//! ```
//! # use veka_ui::prelude::*;
//! # fn view() -> impl View {
//! component(|| {
//!     let asking = State::new(false);
//!     Button("Delete", move || asking.set(true)).alert(
//!         "Delete the file?",
//!         asking,
//!         vec![
//!             AlertAction::destructive("Delete", || println!("deleted")),
//!             AlertAction::cancel("Cancel"),
//!         ],
//!         Some("You cannot undo this."),
//!     )
//! })
//! # }
//! ```

use std::rc::Rc;

use veka_colora::Token;
use veka_foundation::{Key, Modifiers, Rect, Size};

use crate::element::{Element, component};
use crate::layout::{Alignment, Axis};
use crate::primitive::{LayoutCx, Primitive, Proposal};
use crate::views::{Bind, ButtonStyle, Text, TextAlignment, stack, stack_aligned};

/// The role of a button of an alert, as `ButtonRole` of SwiftUI.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ButtonRole {
    /// An ordinary action: the first one is the default button (Enter).
    #[default]
    None,
    /// Gives up: Escape runs it; it goes last in a confirmation dialog.
    Cancel,
    /// Deletes or loses something: drawn in the danger color, never the default.
    Destructive,
    /// The main action of a screen, a sheet or a dialog (one per screen): prominent, and the default
    /// button of an alert; it goes last (on the right) in an [`ActionRow`] and an alert.
    Primary,
}

impl ButtonRole {
    pub const NAMES: [&'static str; 4] = ["none", "cancel", "destructive", "primary"];

    /// Where a button of this role goes in a row of actions, from the left: Cancel first, the main
    /// action last, on Windows as on macOS (Veka Guidelines, one order everywhere).
    pub fn order(self) -> u8 {
        match self {
            ButtonRole::Cancel => 0,
            ButtonRole::None => 1,
            ButtonRole::Destructive => 2,
            ButtonRole::Primary => 3,
        }
    }

    pub fn from_name(name: &str) -> Option<ButtonRole> {
        Some(match name {
            "none" => ButtonRole::None,
            "cancel" => ButtonRole::Cancel,
            "destructive" => ButtonRole::Destructive,
            "primary" => ButtonRole::Primary,
            _ => return None,
        })
    }
}

/// A button of an alert or a confirmation dialog.
#[derive(Clone)]
pub struct AlertAction {
    pub title: String,
    pub role: ButtonRole,
    pub action: Option<Rc<dyn Fn()>>,
}

impl std::fmt::Debug for AlertAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "AlertAction({:?}, {:?})", self.title, self.role)
    }
}

impl AlertAction {
    /// An ordinary button.
    pub fn new(title: impl Into<String>, action: impl Fn() + 'static) -> Self {
        Self::with_role(title, ButtonRole::None, Some(Rc::new(action)))
    }

    /// A button that deletes or loses something (red).
    pub fn destructive(title: impl Into<String>, action: impl Fn() + 'static) -> Self {
        Self::with_role(title, ButtonRole::Destructive, Some(Rc::new(action)))
    }

    /// The main action (prominent, on the right, chosen by Enter).
    pub fn primary(title: impl Into<String>, action: impl Fn() + 'static) -> Self {
        Self::with_role(title, ButtonRole::Primary, Some(Rc::new(action)))
    }

    /// The button that gives up: it only closes the alert.
    pub fn cancel(title: impl Into<String>) -> Self {
        Self::with_role(title, ButtonRole::Cancel, None)
    }

    pub fn with_role(title: impl Into<String>, role: ButtonRole, action: Option<Rc<dyn Fn()>>) -> Self {
        AlertAction {
            title: crate::localization::localized(title.into()),
            role,
            action,
        }
    }
}

impl AlertAction {
    /// The button `e` as a button of an alert: a `Button` (with `.role` around it, or not) whose label is
    /// a text. `None` for another view.
    pub fn from_element(e: &Element) -> Option<AlertAction> {
        let (role, button) = match e.primitive::<ButtonRoleMark>() {
            Some(m) => (m.0, e.children().first()?),
            None => (ButtonRole::None, e),
        };
        let action = button.primitive::<crate::views::ButtonPrim>()?.action.clone();
        let title = text_of(button.children().first()?)?;
        Some(AlertAction::with_role(
            title,
            role,
            Some(Rc::new(move || action.call())),
        ))
    }
}

/// The text of a view that is a `Text` (through its modifiers).
fn text_of(e: &Element) -> Option<String> {
    if let Some(t) = e.primitive::<crate::views::TextPrim>() {
        return Some(t.content.clone());
    }
    match e.children() {
        [one] => text_of(one),
        _ => None,
    }
}

/// The primitive of `.role`: says what a button does in an alert; a destructive one is red anywhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ButtonRoleMark(pub ButtonRole);

impl crate::primitive::Primitive for ButtonRoleMark {
    fn name(&self) -> &'static str {
        "role"
    }

    fn update_env(&self, env: &mut crate::env::EnvironmentEdit<'_>) -> bool {
        match self.0 {
            ButtonRole::Destructive => {
                env.accent = Token::Danger.into();
                env.destructive = true;
                true
            }
            ButtonRole::Primary => {
                env.button_style = ButtonStyle::Prominent;
                true
            }
            ButtonRole::None | ButtonRole::Cancel => false,
        }
    }
}

impl Element {
    /// The role of a button (`Button("Delete", f).role(ButtonRole::Destructive)`), as `Button(role:)` of
    /// SwiftUI: an alert or an [`ActionRow`] built from views reads it, a destructive button takes the
    /// danger color and a primary one is prominent.
    pub fn role(self, role: ButtonRole) -> Element {
        self.wrap(ButtonRoleMark(role))
    }
}

/// How the buttons of a presented dialog are laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// Side by side when there are two and they fit, one under the other otherwise.
    Alert,
    /// One under the other, the `Cancel` one last.
    Confirmation,
}

/// The two buttons of an alert: side by side in equal halves; when a title is too long for its half, each one
/// gets the room it needs; when both don't fit, one under the other, the main one first. A title never wraps
/// while there is a way not to.
#[derive(Clone, Copy, Debug, PartialEq)]
struct ButtonPair;

const BUTTON_GAP: f32 = 8.0;

impl ButtonPair {
    /// The widths side by side in `width`, or `None`: one under the other.
    fn widths(a: f32, b: f32, width: f32) -> Option<(f32, f32)> {
        let room = width - BUTTON_GAP;
        let half = room * 0.5;
        if a.max(b) <= half {
            Some((half, half))
        } else if a + b <= room {
            let more = (room - a - b) * 0.5;
            Some((a + more, b + more))
        } else {
            None
        }
    }

    /// Where the buttons go in `width`, from the top left.
    fn rects(cx: &mut LayoutCx<'_>, width: Option<f32>) -> Vec<Rect> {
        let children = cx.children();
        let ideal: Vec<Size> = children.iter().map(|&c| cx.measure(c, Proposal::IDEAL)).collect();
        let [a, b] = ideal[..] else {
            return Vec::new();
        };
        let width = width
            .filter(|w| w.is_finite())
            .unwrap_or(2.0 * a.width.max(b.width) + BUTTON_GAP);
        if let Some((wa, wb)) = Self::widths(a.width, b.width, width) {
            let h = a.height.max(b.height);
            return vec![Rect::new(0.0, 0.0, wa, h), Rect::new(wa + BUTTON_GAP, 0.0, wb, h)];
        }
        let line = Proposal::new(Some(width), None);
        let (ha, hb) = (
            cx.measure(children[0], line).height,
            cx.measure(children[1], line).height,
        );
        vec![
            Rect::new(0.0, hb + BUTTON_GAP, width, ha),
            Rect::new(0.0, 0.0, width, hb),
        ]
    }
}

impl Primitive for ButtonPair {
    fn name(&self) -> &'static str {
        "ButtonPair"
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        let rects = Self::rects(cx, p.width);
        let end = |f: fn(&Rect) -> f32| rects.iter().map(f).fold(0.0, f32::max);
        Size::new(end(Rect::max_x), end(Rect::max_y))
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let rects = Self::rects(cx, Some(rect.width()));
        for (c, r) in cx.children().into_iter().zip(rects) {
            let r = Rect::new(rect.x() + r.x(), rect.y() + r.y(), r.width(), r.height());
            cx.measure(c, Proposal::exact(r.size));
            cx.place(c, r);
        }
    }
}

/// The width of the panel of an alert.
const WIDTH: f32 = 280.0;

/// The panel of a presented alert: its title, its message and its buttons. Without `presented`, it has no
/// keyboard shortcuts (a closed alert stays in the tree, hidden).
fn panel(
    kind: Kind,
    title: Option<String>,
    message: Option<String>,
    mut actions: Vec<AlertAction>,
    presented: Bind<bool>,
) -> Element {
    if actions.is_empty() {
        actions.push(AlertAction::new("OK", || {}));
    }
    if kind == Kind::Confirmation {
        // The `Cancel` button goes last.
        actions.sort_by_key(|a| a.role == ButtonRole::Cancel);
    } else if actions.len() == 2 {
        // Side by side: one order everywhere, Cancel on the left, the main action on the right.
        actions.sort_by_key(|a| a.role.order());
    }
    let open = (presented.get)();
    let default = actions
        .iter()
        .position(|a| a.role == ButtonRole::Primary)
        .or_else(|| actions.iter().position(|a| a.role == ButtonRole::None))
        .or_else(|| (actions.len() == 1 && actions[0].role == ButtonRole::Cancel).then_some(0));
    let cancel = actions.iter().position(|a| a.role == ButtonRole::Cancel);
    let buttons: Vec<Element> = actions
        .iter()
        .enumerate()
        .map(|(i, a)| {
            let run = a.action.clone();
            let set = presented.set.clone();
            let mut b = crate::views::Button(a.title.clone(), move || {
                set(false);
                if let Some(f) = &run {
                    f();
                }
            })
            .frame_flex(
                crate::layout::Flex::new().max(f32::INFINITY),
                crate::layout::Flex::new(),
            );
            b = match a.role {
                ButtonRole::Destructive => b.tint(Token::Danger).button_style(ButtonStyle::Prominent),
                _ if Some(i) == default => b.button_style(ButtonStyle::Prominent),
                _ => b,
            };
            if open && Some(i) == default {
                b = b.keyboard_shortcut(Key::Enter, Modifiers::NONE);
            }
            if open && Some(i) == cancel && Some(i) != default {
                b = b.keyboard_shortcut(Key::Escape, Modifiers::NONE);
            }
            b
        })
        .collect();
    let row = if kind == Kind::Alert && buttons.len() == 2 {
        Element::new(ButtonPair, buttons)
    } else {
        stack(Axis::Vertical, Some(8.0), buttons)
    };
    let mut items = Vec::new();
    if let Some(t) = title.filter(|t| !t.is_empty()) {
        items.push(Text(t).bold().multiline_text_alignment(TextAlignment::Center));
    }
    if let Some(m) = message.filter(|m| !m.is_empty()) {
        items.push(
            Text(m)
                .font(crate::env::Font::Callout)
                .multiline_text_alignment(TextAlignment::Center),
        );
    }
    items.push(row.padding_insets(veka_foundation::Insets::new(8.0, 0.0, 0.0, 0.0)));
    stack_aligned(Axis::Vertical, Alignment::Center, Some(8.0), items)
        .padding(20)
        .frame_width(WIDTH)
}

impl Element {
    fn dialog(
        self,
        kind: Kind,
        title: Option<String>,
        presented: Bind<bool>,
        actions: Vec<AlertAction>,
        message: Option<String>,
    ) -> Element {
        let p = presented.clone();
        // A component, so that the shortcuts follow `presented`.
        let content =
            component(move || panel(kind, title.clone(), message.clone(), actions.clone(), p.clone()));
        self.dialog_sheet(presented, content)
    }

    /// An alert over the window while `presented` is true, as `.alert` of SwiftUI: its title, its buttons
    /// (an « OK » when there are none) and a message under the title.
    pub fn alert(
        self,
        title: impl Into<String>,
        presented: impl Into<Bind<bool>>,
        actions: Vec<AlertAction>,
        message: Option<&str>,
    ) -> Element {
        self.dialog(
            Kind::Alert,
            Some(crate::localization::localized(title.into())),
            presented.into(),
            actions,
            message.map(str::to_owned),
        )
    }

    /// A dialog that asks to confirm an action, as `.confirmationDialog` of SwiftUI: the buttons one under
    /// the other, the `Cancel` one last. `title_visible: false` hides the title
    /// (`titleVisibility: .hidden`).
    pub fn confirmation_dialog(
        self,
        title: impl Into<String>,
        title_visible: bool,
        presented: impl Into<Bind<bool>>,
        actions: Vec<AlertAction>,
        message: Option<&str>,
    ) -> Element {
        let title = crate::localization::localized(title.into());
        self.dialog(
            Kind::Confirmation,
            title_visible.then_some(title),
            presented.into(),
            actions,
            message.map(str::to_owned),
        )
    }
}

/// A row of actions, as at the bottom of a sheet, a form or a dialog: right-aligned, in one order
/// everywhere from their roles (Cancel on the left, then the others, the destructive and the primary
/// action on the right), whatever order they are written in. `ActionRow(vec![Button("Save", save)
/// .role(ButtonRole::Primary), Button("Cancel", close).role(ButtonRole::Cancel)])`.
#[allow(non_snake_case)]
pub fn ActionRow(mut buttons: Vec<Element>) -> Element {
    buttons.sort_by_key(|b| {
        b.primitive::<ButtonRoleMark>()
            .map_or(ButtonRole::None, |m| m.0)
            .order()
    });
    let mut items = vec![crate::views::Spacer()];
    items.extend(buttons);
    stack(Axis::Horizontal, None, items)
}

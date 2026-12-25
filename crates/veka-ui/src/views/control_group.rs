//! `ControlGroup`, as SwiftUI's: buttons that act on the same thing, side by side in one frame (back and
//! forward, zoom out and in, the alignment of a text).

use veka_colora::{Paint, Token};
use veka_foundation::{Rect, Size};
use veka_graphics::{CornerRadii, Shape};

use crate::element::Element;
use crate::env::Environment;
use crate::primitive::{LayoutCx, PaintCx, Primitive, Proposal};

/// How a [`ControlGroup`] shows its buttons, as SwiftUI's `ControlGroupStyle`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ControlGroupStyle {
    /// Joined in one frame, with a line between them.
    #[default]
    Automatic,
    /// As `Automatic`: the back and forward buttons of a navigation.
    Navigation,
    /// Each one alone, without a frame, a little apart (a palette of tools).
    Palette,
}

impl ControlGroupStyle {
    pub const NAMES: [&'static str; 3] = ["automatic", "navigation", "palette"];

    pub fn from_name(name: &str) -> Option<ControlGroupStyle> {
        Some(match name {
            "automatic" => ControlGroupStyle::Automatic,
            "navigation" => ControlGroupStyle::Navigation,
            "palette" => ControlGroupStyle::Palette,
            _ => return None,
        })
    }

    fn joined(self) -> bool {
        self != ControlGroupStyle::Palette
    }
}

/// Points between the buttons of a palette.
const PALETTE_GAP: f32 = 4.0;
const RADIUS: f32 = 7.0;

/// The primitive of a [`ControlGroup`]: its children are its buttons.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ControlGroupPrim;

impl Primitive for ControlGroupPrim {
    fn name(&self) -> &'static str {
        "ControlGroup"
    }

    fn accessibility(&self, _: &dyn std::any::Any, _: &Environment) -> Option<crate::access::AccessInfo> {
        Some(crate::access::AccessInfo::new(accesskit::Role::Group))
    }

    fn update_env(&self, env: &mut crate::env::EnvironmentEdit<'_>) -> bool {
        env.in_control_group = true;
        true
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, _p: Proposal) -> Size {
        let joined = cx.env().control_group_style.joined();
        let ch = cx.children();
        let (mut w, mut h) = (0.0f32, 0.0f32);
        for &c in &ch {
            let s = cx.measure(c, Proposal::new(None, None));
            w += s.width;
            h = h.max(s.height);
        }
        let gaps = ch.len().saturating_sub(1) as f32;
        w += if joined { gaps } else { gaps * PALETTE_GAP };
        Size::new(w, h)
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let joined = cx.env().control_group_style.joined();
        let mut x = rect.x();
        for c in cx.children() {
            let s = cx.measure(c, Proposal::new(None, Some(rect.height())));
            cx.measure(c, Proposal::exact(Size::new(s.width, rect.height())));
            cx.place(c, Rect::new(x, rect.y(), s.width, rect.height()));
            x += s.width + if joined { 1.0 } else { PALETTE_GAP };
        }
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        let env = cx.env().clone();
        if !env.control_group_style.joined() {
            cx.paint_children();
            return;
        }
        let shape = Shape::RoundedRectangle(CornerRadii::all(RADIUS));
        if env.waves_controls() {
            super::waves_controls::button(cx, rect, super::ButtonStyle::Automatic, 0.0, 0.0, None);
        } else {
            cx.list()
                .fill(shape, rect, env.color(&Token::TextFieldBackground.into()));
            cx.list()
                .stroke(shape, rect, env.color(&Token::Separator.into()), 1.0);
        }
        cx.paint_children();
        // A line between two buttons.
        let line = env.color(&Paint::from(Token::Separator));
        let rects: Vec<Rect> = cx.children().iter().map(|&c| cx.rect_of(c)).collect();
        for r in rects.iter().skip(1) {
            let inset = rect.height() * 0.25;
            let sep = Rect::new(r.x() - 1.0, rect.y() + inset, 1.0, rect.height() - 2.0 * inset);
            cx.list().fill(Shape::Rectangle, sep, line);
        }
    }
}

/// Buttons side by side in one frame, as SwiftUI's `ControlGroup`:
/// `ControlGroup(vec![Button(…), Button(…)])`. In a menu of the system, its buttons become lines.
#[allow(non_snake_case)]
pub fn ControlGroup(items: Vec<Element>) -> Element {
    Element::new(ControlGroupPrim, items)
}

/// The primitive of `.control_group_style(style)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ControlGroupStylePrim(pub ControlGroupStyle);

impl Primitive for ControlGroupStylePrim {
    fn name(&self) -> &'static str {
        "controlGroupStyle"
    }

    fn update_env(&self, env: &mut crate::env::EnvironmentEdit<'_>) -> bool {
        env.control_group_style = self.0;
        true
    }
}

impl Element {
    /// How the `ControlGroup`s of the subtree show their buttons.
    pub fn control_group_style(self, style: ControlGroupStyle) -> Element {
        self.wrap(ControlGroupStylePrim(style))
    }
}

/// The highlight of a button of a group, under the pointer (`hover`, 0 to 1) or pressed. In Abstract Waves
/// it is a capsule, and the pressed button turns into colored matter that reaches toward the pointer.
pub(crate) fn paint_group_button(
    cx: &mut PaintCx<'_>,
    rect: Rect,
    drop: &super::jelly::PressDrop,
    pressed: bool,
    hover: f32,
) {
    let env = cx.env().clone();
    let press = drop.press();
    if env.disabled || !(pressed || hover > 0.0 || press > 0.02) {
        return;
    }
    let inset = if env.control_group_style.joined() {
        2.0
    } else {
        0.0
    };
    let r = rect.inset(veka_foundation::Insets::all(inset));
    if env.waves_controls() && (pressed || press > 0.02) {
        super::waves_controls::group_button(cx, drop.rect(r), press.max(0.0));
        return;
    }
    let fill = env.color(&Paint::from(Token::Fill));
    let strength = if pressed { 2.0 } else { hover };
    let shape = if env.waves_controls() {
        Shape::Capsule
    } else {
        Shape::RoundedRectangle(CornerRadii::all(RADIUS - inset))
    };
    cx.list()
        .fill(shape, r, fill.with_alpha((fill.a * strength).min(1.0)));
}

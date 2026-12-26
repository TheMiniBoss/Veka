//! `GroupBox`, as SwiftUI's: content that belongs together, on a card of its own. In Abstract Waves the card
//! is a still panel of matter ([`Material::panel`]), in the classic look a filled rounded rectangle.

use veka_colora::{Paint, Radius, Token};
use veka_foundation::Rect;
use veka_graphics::{CornerRadii, Shape};

use super::{Material, stack_aligned};
use crate::element::Element;
use crate::layout::{Alignment, Axis};
use crate::primitive::{PaintCx, Primitive};
use crate::views::Text;

/// The primitive of a [`GroupBox`]: the card behind its content.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GroupBoxPrim;

impl Primitive for GroupBoxPrim {
    fn name(&self) -> &'static str {
        "GroupBox"
    }

    fn accessibility(
        &self,
        _: &dyn std::any::Any,
        _: &crate::env::Environment,
    ) -> Option<crate::access::AccessInfo> {
        Some(crate::access::AccessInfo::new(accesskit::Role::Group))
    }

    fn update_env(&self, env: &mut crate::env::EnvironmentEdit<'_>) -> bool {
        env.on_panel = true;
        true
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        let env = cx.env().clone();
        let shape = Shape::RoundedRectangle(CornerRadii::all(Radius::Large.resolve(env.palette().theme)));
        if env.waves_controls() {
            super::material::paint_matter(cx, shape, rect, &Material::panel_in(&cx.env().clone()));
        } else {
            cx.list().fill(shape, rect, env.color(&Paint::from(Token::Fill)));
        }
        cx.paint_children();
    }
}

fn card(content: Vec<Element>) -> Element {
    let body = stack_aligned(Axis::Vertical, Alignment::Leading, crate::Spacing::Small, content)
        .padding(crate::Spacing::Medium);
    Element::new(GroupBoxPrim, vec![body])
}

/// Content that belongs together, on a card: `GroupBox(row)`.
#[allow(non_snake_case)]
pub fn GroupBox(content: Element) -> Element {
    card(vec![content])
}

/// A `GroupBox` with a title above its content: `GroupBoxWith(Text("Account"), fields)`.
#[allow(non_snake_case)]
pub fn GroupBoxWith(label: Element, content: Element) -> Element {
    card(vec![label.font(crate::Font::Headline), content])
}

/// The card of `.vk`, C and plugins: the children one under the other, under an optional title.
pub(crate) fn group_box(title: Option<String>, mut children: Vec<Element>) -> Element {
    if let Some(title) = title {
        children.insert(0, Text(title).font(crate::Font::Headline));
    }
    card(children)
}

//! `Panel`: the panel every app shares. A title, its own controls and a Close button at the top, then its
//! content, on still matter with the margins and corners of a `NavigationSplitView` sidebar.

use veka_colora::{Paint, Token};
use veka_foundation::{Modifiers, Rect};
use veka_graphics::{CornerRadii, Shape};

use super::material::{Material, paint_matter};
use super::{Alignment2D, Bind, Spacer, SystemImage, Text, stack, stack_aligned};
use crate::Spacing;
use crate::element::Element;
use crate::layout::{Alignment, Axis, Flex, FlexFrame};
use crate::primitive::{PaintCx, Primitive};
use crate::tree::{NodeId, Tree};

/// Points between a panel and the edges of the place it is given.
pub const PANEL_MARGIN: f32 = 8.0;
/// The radius of its corners.
pub const PANEL_RADIUS: f32 = super::corners::PANEL;
/// The least height of its header, so that panels side by side start their content on one line.
const HEADER_HEIGHT: f32 = 28.0;

/// The primitive of a [`Panel`]: the surface behind its header and content.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PanelPrim {
    pub floating: bool,
}

impl Primitive for PanelPrim {
    fn name(&self) -> &'static str {
        "Panel"
    }

    fn accessibility(
        &self,
        _: &dyn std::any::Any,
        _: &crate::env::Environment,
    ) -> Option<crate::access::AccessInfo> {
        // Its title is read as a text: a name here would say it twice.
        Some(crate::access::AccessInfo::new(accesskit::Role::Group))
    }

    fn update_env(&self, env: &mut crate::env::EnvironmentEdit<'_>) -> bool {
        env.on_panel = true;
        true
    }

    /// Over other content, a click between its controls stops there.
    fn hit_shape(&self) -> Option<Shape> {
        self.floating
            .then(|| Shape::RoundedRectangle(CornerRadii::all(PANEL_RADIUS)))
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        let shape = Shape::RoundedRectangle(CornerRadii::all(PANEL_RADIUS));
        let env = cx.env().clone();
        if env.waves_controls() {
            if self.floating {
                // Over content: a body and a shadow, so that what is under it never disturbs its text.
                super::waves_controls::drop_body(cx, shape, rect, 1.0);
                paint_matter(
                    cx,
                    shape,
                    rect,
                    &super::waves_controls::over_matter(&env).blur(2.0),
                );
            } else {
                paint_matter(cx, shape, rect, &Material::panel_in(&env));
            }
        } else {
            let list = cx.list();
            list.fill(shape, rect, env.color(&Paint::from(Token::Separator)));
            let inner = Rect::new(
                rect.x() + 1.0,
                rect.y() + 1.0,
                (rect.width() - 2.0).max(0.0),
                (rect.height() - 2.0).max(0.0),
            );
            list.fill(
                Shape::RoundedRectangle(CornerRadii::all(PANEL_RADIUS - 1.0)),
                inner,
                env.color(&Paint::from(Token::WindowBackground)),
            );
        }
        cx.paint_children();
    }
}

/// Whether the view `id` is a docked panel or the sidebar of a `NavigationSplitView`, under its frames and transitions: its margins separate it from
/// what is beside it, without a line.
pub(super) fn is_docked(tree: &Tree, id: NodeId) -> bool {
    let mut at = id;
    loop {
        let node = &tree.nodes[at];
        let prim = node.prim.as_ref() as &dyn std::any::Any;
        if let Some(p) = prim.downcast_ref::<PanelPrim>() {
            return !p.floating;
        }
        if prim.is::<super::navigation::SidebarPrim>() {
            return node.env.waves_controls();
        }
        match node.children[..] {
            [only] => at = only,
            _ => return false,
        }
    }
}

/// The mark of the controls of a panel's header: [`PanelHeader`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PanelHeaderPrim;

impl Primitive for PanelHeaderPrim {
    fn name(&self) -> &'static str {
        "PanelHeader"
    }
}

/// The controls of a [`Panel`]'s header (tabs, buttons), between its title and its Close button. A child of the
/// panel, wherever it is among the others.
#[allow(non_snake_case)]
pub fn PanelHeader(controls: Vec<Element>) -> Element {
    Element::new(
        PanelHeaderPrim,
        vec![stack(Axis::Horizontal, Spacing::Small, controls)],
    )
}

/// A panel: a navigator, an inspector, a console, a library. `Panel::new(vec![rows]).title("Inspector")
/// .is_presented(open)`. Docked, it fills the place it is given; [`Panel::floating`], over other content, it is as
/// large as its own. To bring it out of the button that opens it, give it `.transition(Transition::zoom(id))`.
#[derive(Clone)]
pub struct Panel {
    title: String,
    is_presented: Option<Bind<bool>>,
    floating: bool,
    full_bleed: bool,
    margin: f32,
    children: Vec<Element>,
}

impl Panel {
    /// The children one under the other; those made by [`PanelHeader`] go in the header.
    pub fn new(children: Vec<Element>) -> Self {
        Self {
            title: String::new(),
            is_presented: None,
            floating: false,
            full_bleed: false,
            margin: PANEL_MARGIN,
            children,
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// A Close button in the header, which sets the state to false.
    pub fn is_presented(mut self, is_presented: impl Into<Bind<bool>>) -> Self {
        self.is_presented = Some(is_presented.into());
        self
    }

    /// Over other content: a denser surface with a shadow.
    pub fn floating(mut self, floating: bool) -> Self {
        self.floating = floating;
        self
    }

    /// The content goes to the edges of the panel, cut to its corners: a scene, an image, a list of its own.
    pub fn full_bleed(mut self, full_bleed: bool) -> Self {
        self.full_bleed = full_bleed;
        self
    }

    /// Points around the panel ([`PANEL_MARGIN`]). Half of it between panels that touch each other.
    pub fn margin(mut self, margin: f32) -> Self {
        self.margin = margin.max(0.0);
        self
    }

    pub fn into_element(self) -> Element {
        let (headers, content): (Vec<_>, Vec<_>) = self
            .children
            .into_iter()
            .partition(|c| c.primitive::<PanelHeaderPrim>().is_some());
        let grow = |e: Element, tall: bool| {
            let most = Flex::new().max(f32::INFINITY);
            e.wrap(FlexFrame {
                width: most,
                height: if tall { most } else { Flex::new() },
                alignment: Alignment2D::TOP_LEADING,
            })
        };

        let mut header = Vec::new();
        if !self.title.is_empty() {
            header.push(Text(self.title.clone()).font(crate::Font::Headline).line_limit(1));
            header.push(Spacer());
        }
        header.extend(headers);
        if let Some(open) = self.is_presented {
            if self.title.is_empty() {
                header.push(Spacer());
            }
            let mut close = super::ButtonWith(SystemImage("xmark"), move || (open.set)(false))
                .button_style(super::ButtonStyle::Borderless)
                .control_size(super::ControlSize::Small)
                .tint(Token::Foreground.secondary())
                .accessibility_label("Close")
                .help("Close");
            if self.floating {
                // What lies over content is dismissed as a popover is.
                close = close.keyboard_shortcut(veka_foundation::Key::Escape, Modifiers::default());
            }
            header.push(close);
        }

        let mut parts = Vec::new();
        if !header.is_empty() {
            let row = stack(Axis::Horizontal, Spacing::Small, header)
                .frame_flex(Flex::new().max(f32::INFINITY), Flex::new().min(HEADER_HEIGHT));
            parts.push(if self.full_bleed {
                row.padding(Spacing::Small)
            } else {
                row
            });
        }
        if !content.is_empty() {
            let body = stack_aligned(Axis::Vertical, Alignment::Leading, Spacing::Small, content);
            parts.push(if self.floating { body } else { grow(body, true) });
        }
        let body = if self.full_bleed {
            stack_aligned(Axis::Vertical, Alignment::Leading, Some(0.0), parts).corner_radius(PANEL_RADIUS)
        } else {
            stack_aligned(Axis::Vertical, Alignment::Leading, Spacing::Small, parts).padding(Spacing::Small)
        };
        let body = if self.floating { body } else { grow(body, true) };
        Element::new(
            PanelPrim {
                floating: self.floating,
            },
            vec![body],
        )
        .padding(self.margin)
    }
}

impl crate::View for Panel {
    fn into_element(self) -> Element {
        Panel::into_element(self)
    }
}

impl From<Panel> for Element {
    fn from(p: Panel) -> Element {
        p.into_element()
    }
}

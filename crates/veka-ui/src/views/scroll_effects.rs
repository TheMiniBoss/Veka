//! Effects tied to the place of a view, as in SwiftUI: `.scroll_transition` (a view changes as it enters
//! or leaves a `ScrollView`), `.visual_effect` (an effect computed from its frame),
//! `.container_relative_frame` (a size taken from the `ScrollView` or the window) and
//! `.on_scroll_visibility_change`.
//!
//! The effects only change how the view is drawn, never the layout: what is around it does not move.

use std::any::Any;
use std::rc::Rc;

use veka_colora::UnitPoint;
use veka_foundation::{Rect, Size, Transform2D, Vector};
use veka_graphics::DrawCommand;

use super::geometry_reader::{CoordinateSpaceName, GeometryProxy};
use crate::element::{Action, Element};
use crate::layout::Axis;
use crate::primitive::{LayoutCx, PaintCx, Primitive, Proposal};

/// What `.visual_effect` and `.scroll_transition` draw differently: opacity, scale, rotation and offset,
/// as SwiftUI's `VisualEffect`. Start from the one given and chain the changes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VisualEffect {
    pub opacity: f32,
    pub scale: (f32, f32),
    /// Degrees, clockwise.
    pub rotation: f32,
    pub offset: Vector,
    /// The point the scale and the rotation turn around (the center by default).
    pub anchor: UnitPoint,
}

impl Default for VisualEffect {
    fn default() -> Self {
        Self {
            opacity: 1.0,
            scale: (1.0, 1.0),
            rotation: 0.0,
            offset: Vector::new(0.0, 0.0),
            anchor: UnitPoint::CENTER,
        }
    }
}

impl VisualEffect {
    /// Multiplies the opacity by `opacity` (0 to 1).
    pub fn opacity(mut self, opacity: f32) -> Self {
        self.opacity *= opacity.clamp(0.0, 1.0);
        self
    }

    /// Scales by `scale` around the anchor.
    pub fn scale_effect(self, scale: f32) -> Self {
        self.scale_effect_xy(scale, scale)
    }

    pub fn scale_effect_xy(mut self, x: f32, y: f32) -> Self {
        self.scale = (self.scale.0 * x, self.scale.1 * y);
        self
    }

    /// Turns by `degrees`, clockwise, around the anchor.
    pub fn rotation_effect(mut self, degrees: f32) -> Self {
        self.rotation += degrees;
        self
    }

    /// Moves by (`x`, `y`) points.
    pub fn offset(mut self, x: f32, y: f32) -> Self {
        self.offset = Vector::new(self.offset.x + x, self.offset.y + y);
        self
    }

    /// The point the scale and the rotation turn around.
    pub fn anchor(mut self, anchor: UnitPoint) -> Self {
        self.anchor = anchor;
        self
    }

    fn is_identity(&self) -> bool {
        *self
            == VisualEffect {
                anchor: self.anchor,
                ..Default::default()
            }
    }

    /// The transform for a view at `rect`.
    pub fn transform(&self, rect: Rect) -> Transform2D {
        let p = (
            rect.x() + rect.width() * self.anchor.x,
            rect.y() + rect.height() * self.anchor.y,
        );
        Transform2D::translation(-p.0, -p.1)
            .then(&Transform2D::scale(self.scale.0, self.scale.1))
            .then(&Transform2D::rotation(self.rotation.to_radians()))
            .then(&Transform2D::translation(
                p.0 + self.offset.x,
                p.1 + self.offset.y,
            ))
    }

    /// Draws the children of `cx` with this effect.
    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        if self.is_identity() {
            return cx.paint_children();
        }
        let layer = self.opacity < 1.0;
        if layer {
            cx.list().push(DrawCommand::PushLayer {
                opacity: self.opacity.max(0.0),
            });
        }
        cx.list().push(DrawCommand::PushTransform(self.transform(rect)));
        cx.paint_children();
        cx.list().push(DrawCommand::PopTransform);
        if layer {
            cx.list().push(DrawCommand::PopLayer);
        }
    }
}

// --- scroll_transition ------------------------------------------------------------------------------

/// Where a view is in its `ScrollView`, as SwiftUI's `ScrollTransitionPhase`: `value` goes from -1 (out
/// of view at the top or leading edge) through 0 (entirely in view) to 1 (out at the bottom or trailing
/// edge), following how much of it is cut by the edge.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScrollTransitionPhase {
    pub value: f32,
}

impl ScrollTransitionPhase {
    pub const TOP_LEADING: Self = Self { value: -1.0 };
    pub const IDENTITY: Self = Self { value: 0.0 };
    pub const BOTTOM_TRAILING: Self = Self { value: 1.0 };

    /// Entirely in view.
    pub fn is_identity(&self) -> bool {
        self.value == 0.0
    }
}

type TransitionFn = Rc<dyn Fn(VisualEffect, ScrollTransitionPhase) -> VisualEffect>;

/// The primitive of `.scroll_transition`.
#[derive(Clone)]
pub struct ScrollTransitionPrim {
    /// The axis that counts; `None`: the one its `ScrollView` scrolls on.
    pub axis: Option<Axis>,
    pub transition: TransitionFn,
}

impl std::fmt::Debug for ScrollTransitionPrim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ScrollTransitionPrim")
    }
}

/// The phase of a view at `rect` in a scroll view showing `viewport`, on `axis`.
pub fn scroll_transition_phase(rect: Rect, viewport: Rect, axis: Axis) -> ScrollTransitionPhase {
    let (start, len, vs, ve) = match axis {
        Axis::Vertical => (rect.y(), rect.height(), viewport.y(), viewport.max_y()),
        Axis::Horizontal | Axis::Depth => (rect.x(), rect.width(), viewport.x(), viewport.max_x()),
    };
    let len = len.max(1.0);
    let end = start + len;
    let value = if start < vs - 0.01 {
        -((vs - start) / len).min(1.0)
    } else if end > ve + 0.01 {
        ((end - ve) / len).min(1.0)
    } else {
        0.0
    };
    ScrollTransitionPhase { value }
}

impl Primitive for ScrollTransitionPrim {
    fn name(&self) -> &'static str {
        "scrollTransition"
    }

    fn create_state(&self) -> Box<dyn Any> {
        Box::new(ScrollTransitionPhase::IDENTITY)
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let found = cx.scroll_ancestor().map(|st| {
            let vertical = st.max_offset().y > 0.0 || st.max_offset().x <= 0.0;
            (st.viewport(), vertical)
        });
        let phase = match found {
            Some((viewport, vertical)) => {
                let axis = self.axis.unwrap_or(if vertical {
                    Axis::Vertical
                } else {
                    Axis::Horizontal
                });
                scroll_transition_phase(rect, viewport, axis)
            }
            None => ScrollTransitionPhase::IDENTITY,
        };
        cx.state_and_text(|st: &mut ScrollTransitionPhase, _, _| *st = phase);
        for child in cx.children() {
            cx.place(child, rect);
        }
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        let phase = *cx.state::<ScrollTransitionPhase>();
        (self.transition)(VisualEffect::default(), phase).paint(cx, rect);
    }
}

// --- visual_effect ----------------------------------------------------------------------------------

type EffectFn = Rc<dyn Fn(VisualEffect, &GeometryProxy) -> VisualEffect>;

/// The primitive of `.visual_effect`.
#[derive(Clone)]
pub struct VisualEffectPrim {
    pub effect: EffectFn,
}

impl std::fmt::Debug for VisualEffectPrim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("VisualEffectPrim")
    }
}

impl Primitive for VisualEffectPrim {
    fn name(&self) -> &'static str {
        "visualEffect"
    }

    fn create_state(&self) -> Box<dyn Any> {
        Box::new(None::<GeometryProxy>)
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let mut spaces = Vec::new();
        let mut n = cx.tree.nodes[cx.node].parent;
        while let Some(id) = n {
            let node = &cx.tree.nodes[id];
            if let Some(s) = (node.prim.as_ref() as &dyn Any).downcast_ref::<CoordinateSpaceName>() {
                spaces.push((s.0.clone(), node.layout_rect));
            }
            n = node.parent;
        }
        let mut proxy = GeometryProxy::new(rect, spaces);
        if let Some(st) = cx.scroll_ancestor() {
            proxy = proxy.in_scroll_view(st.viewport());
        }
        cx.state_and_text(|st: &mut Option<GeometryProxy>, _, _| *st = Some(proxy));
        for child in cx.children() {
            cx.place(child, rect);
        }
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        let effect = match cx.state::<Option<GeometryProxy>>() {
            Some(p) => (self.effect)(VisualEffect::default(), p),
            None => VisualEffect::default(),
        };
        effect.paint(cx, rect);
    }
}

// --- container_relative_frame -----------------------------------------------------------------------

/// The primitive of `.container_relative_frame`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContainerRelativeFramePrim {
    pub horizontal: bool,
    pub vertical: bool,
    pub count: u32,
    pub span: u32,
    pub spacing: f32,
}

impl ContainerRelativeFramePrim {
    /// A length of `span` of `count` columns (or rows) in `container`, `spacing` between them.
    pub fn length(&self, container: f32) -> f32 {
        let count = self.count.max(1) as f32;
        let span = self.span.clamp(1, self.count.max(1)) as f32;
        let column = (container - self.spacing * (count - 1.0)) / count;
        (column * span + self.spacing * (span - 1.0)).max(0.0)
    }

    /// The size of the nearest `ScrollView` around (the window's when there is none).
    fn container(cx: &mut LayoutCx<'_>) -> Size {
        let window = cx.window_rect().size;
        match cx.scroll_ancestor() {
            Some(st) => {
                let c = st.container_size();
                let m = st.content_margins();
                Size::new(
                    if c.width > 0.0 {
                        c.width - m.leading - m.trailing
                    } else {
                        window.width
                    },
                    if c.height > 0.0 {
                        c.height - m.top - m.bottom
                    } else {
                        window.height
                    },
                )
            }
            None => window,
        }
    }
}

impl Primitive for ContainerRelativeFramePrim {
    fn name(&self) -> &'static str {
        "containerRelativeFrame"
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        let c = Self::container(cx);
        let w = self.horizontal.then(|| self.length(c.width));
        let h = self.vertical.then(|| self.length(c.height));
        let inner = Proposal::new(w.or(p.width), h.or(p.height));
        let mut s = Size::ZERO;
        for child in cx.children() {
            let k = cx.measure(child, inner);
            s = Size::new(s.width.max(k.width), s.height.max(k.height));
        }
        Size::new(w.unwrap_or(s.width), h.unwrap_or(s.height))
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        // The content is centered in the frame, as `.frame`.
        for child in cx.children() {
            let s = cx.measure(child, Proposal::exact(rect.size));
            let x = rect.x() + (rect.width() - s.width) / 2.0;
            let y = rect.y() + (rect.height() - s.height) / 2.0;
            cx.place(child, Rect::new(x, y, s.width, s.height));
        }
    }
}

// --- on_scroll_visibility_change --------------------------------------------------------------------

/// The primitive of `.on_scroll_visibility_change`.
pub struct ScrollVisibilityPrim {
    pub threshold: f32,
    pub action: Rc<dyn Fn(bool)>,
}

impl std::fmt::Debug for ScrollVisibilityPrim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ScrollVisibilityPrim")
    }
}

impl ScrollVisibilityPrim {
    /// `rect` is visible enough in `viewport`: at least `threshold` of its area.
    pub fn visible(&self, rect: Rect, viewport: Rect) -> bool {
        let w = (rect.max_x().min(viewport.max_x()) - rect.x().max(viewport.x())).max(0.0);
        let h = (rect.max_y().min(viewport.max_y()) - rect.y().max(viewport.y())).max(0.0);
        let area = rect.width() * rect.height();
        if area <= 0.0 {
            return viewport.contains(rect.origin);
        }
        w * h / area >= self.threshold.clamp(0.0, 1.0) - 1e-4
    }

    /// The action to call when the visibility became `visible`.
    pub(crate) fn changed(&self, visible: bool) -> Action {
        let f = self.action.clone();
        Action::new(move || f(visible))
    }
}

impl Primitive for ScrollVisibilityPrim {
    fn name(&self) -> &'static str {
        "onScrollVisibilityChange"
    }

    fn create_state(&self) -> Box<dyn Any> {
        Box::new(None::<bool>)
    }
}

impl Element {
    /// Changes how this view is drawn as it enters and leaves its `ScrollView`, as SwiftUI's
    /// `.scrollTransition`: `transition(effect, phase)` returns the effect for the phase (-1 to 1, 0 when
    /// entirely in view), following the scroll.
    pub fn scroll_transition(
        self,
        transition: impl Fn(VisualEffect, ScrollTransitionPhase) -> VisualEffect + 'static,
    ) -> Element {
        self.scroll_transition_axis(None, transition)
    }

    /// [`Element::scroll_transition`] counted on `axis` (`None`: the one its `ScrollView` scrolls on).
    pub fn scroll_transition_axis(
        self,
        axis: Option<Axis>,
        transition: impl Fn(VisualEffect, ScrollTransitionPhase) -> VisualEffect + 'static,
    ) -> Element {
        self.wrap(ScrollTransitionPrim {
            axis,
            transition: Rc::new(transition),
        })
    }

    /// An effect computed from the view's frame, as SwiftUI's `.visualEffect`: `effect(effect, proxy)`
    /// reads `proxy.frame(CoordinateSpace::ScrollView)` or `proxy.size()`. The layout does not change.
    pub fn visual_effect(
        self,
        effect: impl Fn(VisualEffect, &GeometryProxy) -> VisualEffect + 'static,
    ) -> Element {
        self.wrap(VisualEffectPrim {
            effect: Rc::new(effect),
        })
    }

    /// A size taken from the nearest `ScrollView` (the window when there is none), as SwiftUI's
    /// `.containerRelativeFrame(_:count:span:spacing:)`: on `axes`, `span` of `count` equal parts with
    /// `spacing` between them. Three cards per screen: `.container_relative_frame(ScrollAxes::HORIZONTAL,
    /// 3, 1, 8.0)`.
    pub fn container_relative_frame(
        self,
        axes: impl Into<super::ScrollAxes>,
        count: u32,
        span: u32,
        spacing: f32,
    ) -> Element {
        let axes = axes.into();
        self.wrap(ContainerRelativeFramePrim {
            horizontal: axes.horizontal,
            vertical: axes.vertical,
            count,
            span,
            spacing,
        })
    }

    /// `action(visible)` when at least `threshold` (0 to 1) of the view comes into its `ScrollView`, then
    /// when it goes below, as SwiftUI's `.onScrollVisibilityChange`.
    pub fn on_scroll_visibility_change(self, threshold: f32, action: impl Fn(bool) + 'static) -> Element {
        self.wrap(ScrollVisibilityPrim {
            threshold,
            action: Rc::new(action),
        })
    }
}

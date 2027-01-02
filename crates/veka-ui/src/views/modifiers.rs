//! Les modifiers. Chacun enveloppe l'élément dans un primitive (`padding`, `frame`…) ou modifie
//! directement le primitive quand c'est le sien (`fill` sur une forme).

use std::sync::Arc;

use veka_colora::{ColorAdjust, Paint, Theme};
use veka_foundation::{ColorScheme, Insets, Rect, Size};
use veka_graphics::Shape;

use crate::element::{Action, Element};
use crate::env::{Environment, Font, ThemeRef};
use crate::layout::{Flex, FlexFrame, Frame, Padding};
use crate::primitive::{EventCx, EventResult, LayoutCx, PaintCx, PointerEvent, Primitive, Proposal};
use crate::views::ShapePrim;
use veka_text::Weight;

/// Une longueur en points : accepte `24`, `24.0`, `24u32`…
pub trait Length {
    fn points(self) -> f32;
}

macro_rules! impl_length {
    ($($t:ty),*) => { $(impl Length for $t { fn points(self) -> f32 { self as f32 } })* };
}
impl_length!(i32, i64, u32, u64, usize, f32, f64);

/// Modifier d'environnement (police, couleur de premier plan…).
#[derive(Clone, Debug, PartialEq)]
pub enum EnvModifier {
    Font(Font),
    FontWeight(Weight),
    Foreground(Paint),
    Accent(Paint),
    Theme(ThemeRef),
    ColorScheme(ColorScheme),
    /// `.colorScheme(.system)` in `.vk`: the parent's.
    ParentColorScheme,
    ColorAdjust(ColorAdjust),
    /// `.ignore_reduce_motion()`.
    IgnoreReduceMotion,
    /// `.backdrop_quality(…)`: quality of the backdrop effects of the subtree.
    BackdropQuality(crate::env::BackdropQuality),
    /// `.dynamic_type_size(…)`: the size of text in the subtree.
    DynamicTypeSize(crate::env::DynamicTypeSize),
    /// `.control_style(…)`: how the controls of the subtree are drawn.
    ControlStyle(crate::env::ControlStyle),
    /// `.button_style(…)`: the style of the buttons of the subtree.
    ButtonStyle(crate::views::ButtonStyle),
    /// `.control_tuning(…)`: how the controls of the subtree are adapted.
    ControlTuning(std::rc::Rc<crate::ControlTuning>),
    /// `.vibrance(…)`: how much color and life the subtree shows.
    Vibrance(crate::env::Vibrance),
    /// `.working(…)`: a task runs in the subtree.
    Working(bool),
    /// `.celebrate(value)`: the key of the value that makes the subtree bloom when it changes.
    Celebrate(u64),
}

impl EnvModifier {
    pub fn schema_name(&self) -> &'static str {
        match self {
            EnvModifier::Font(_) => "font",
            EnvModifier::FontWeight(_) => "fontWeight",
            EnvModifier::Foreground(_) => "foregroundColor",
            EnvModifier::Accent(_) => "tint",
            EnvModifier::Theme(_) => "theme",
            EnvModifier::ColorScheme(_) | EnvModifier::ParentColorScheme => "colorScheme",
            EnvModifier::ColorAdjust(a) => match a {
                ColorAdjust::Brightness(_) => "brightness",
                ColorAdjust::Contrast(_) => "contrast",
                ColorAdjust::Saturation(_) => "saturation",
                ColorAdjust::HueRotation(_) => "hueRotation",
                ColorAdjust::Grayscale(_) => "grayscale",
            },
            EnvModifier::IgnoreReduceMotion => "ignoreReduceMotion",
            EnvModifier::BackdropQuality(_) => "backdropQuality",
            EnvModifier::DynamicTypeSize(_) => "dynamicTypeSize",
            EnvModifier::ControlStyle(_) => "controlStyle",
            EnvModifier::ButtonStyle(_) => "buttonStyle",
            EnvModifier::ControlTuning(_) => "controlTuning",
            EnvModifier::Vibrance(_) => "vibrance",
            EnvModifier::Working(_) => "working",
            EnvModifier::Celebrate(_) => "celebrate",
        }
    }
}

impl Primitive for EnvModifier {
    fn local_layout(&self) -> bool {
        true
    }

    fn same_layout(&self, new: &dyn Primitive) -> bool {
        crate::primitive::same(self, new)
    }

    fn name(&self) -> &'static str {
        self.schema_name()
    }

    fn update_env(&self, env: &mut crate::env::EnvironmentEdit<'_>) -> bool {
        match self {
            // As in SwiftUI, a weight set around (`.font_weight`) stays on a font set inside.
            EnvModifier::Font(f) => env.font = *f,
            EnvModifier::DynamicTypeSize(d) => env.dynamic_type_size = *d,
            EnvModifier::FontWeight(w) => env.font_weight = Some(*w),
            EnvModifier::Foreground(p) => env.foreground = p.clone(),
            EnvModifier::Accent(p) => env.accent = p.clone(),
            EnvModifier::Theme(t) => env.theme = Some(t.clone()),
            EnvModifier::ColorScheme(s) => env.color_scheme = *s,
            EnvModifier::ParentColorScheme => return false,
            EnvModifier::ColorAdjust(a) => env.adjust(*a),
            EnvModifier::IgnoreReduceMotion => env.ignore_reduce_motion = true,
            EnvModifier::BackdropQuality(q) => env.backdrop_quality = *q,
            EnvModifier::ControlStyle(c) => env.control_style = *c,
            EnvModifier::ButtonStyle(b) => env.button_style = *b,
            EnvModifier::ControlTuning(t) => env.control_tuning = t.clone(),
            EnvModifier::Vibrance(v) => env.vibrance = *v,
            EnvModifier::Working(w) => env.working = *w,
            EnvModifier::Celebrate(k) => env.celebration = Some(*k),
        }
        true
    }

    fn animatable(&self, env: &Environment) -> Option<veka_anima::AnimatableData> {
        let mut d = veka_anima::AnimatableData::new();
        match self {
            EnvModifier::Foreground(p) | EnvModifier::Accent(p) => {
                d.mark(if matches!(self, EnvModifier::Foreground(_)) {
                    1
                } else {
                    2
                });
                super::anima::push_paint(&mut d, &env.resolve_unadjusted(p));
            }
            EnvModifier::ColorAdjust(a) => {
                let (tag, v) = adjust_parts(*a);
                d.mark(10 + tag).push(v);
            }
            _ => return None,
        }
        Some(d)
    }

    fn with_animatable(
        &self,
        env: &Environment,
        data: &veka_anima::AnimatableData,
    ) -> Option<std::rc::Rc<dyn Primitive>> {
        let mut r = data.reader();
        let m = match self {
            EnvModifier::Foreground(p) => {
                EnvModifier::Foreground(super::anima::read_paint(&env.resolve_unadjusted(p), &mut r))
            }
            EnvModifier::Accent(p) => {
                EnvModifier::Accent(super::anima::read_paint(&env.resolve_unadjusted(p), &mut r))
            }
            EnvModifier::ColorAdjust(a) => {
                let v = r.f32();
                EnvModifier::ColorAdjust(match a {
                    ColorAdjust::Brightness(_) => ColorAdjust::Brightness(v),
                    ColorAdjust::Contrast(_) => ColorAdjust::Contrast(v),
                    ColorAdjust::Saturation(_) => ColorAdjust::Saturation(v),
                    ColorAdjust::HueRotation(_) => ColorAdjust::HueRotation(v),
                    ColorAdjust::Grayscale(_) => ColorAdjust::Grayscale(v),
                })
            }
            _ => return None,
        };
        Some(std::rc::Rc::new(m))
    }
}

fn adjust_parts(a: ColorAdjust) -> (u64, f32) {
    match a {
        ColorAdjust::Brightness(v) => (0, v),
        ColorAdjust::Contrast(v) => (1, v),
        ColorAdjust::Saturation(v) => (2, v),
        ColorAdjust::HueRotation(v) => (3, v),
        ColorAdjust::Grayscale(v) => (4, v),
    }
}

/// Fond : une forme remplie derrière le contenu, à sa taille.
#[derive(Clone, Debug, PartialEq)]
pub struct Background {
    pub paint: Paint,
    pub shape: Shape,
}

impl Primitive for Background {
    fn local_layout(&self) -> bool {
        true
    }

    fn same_layout(&self, new: &dyn Primitive) -> bool {
        crate::primitive::same(self, new)
    }

    fn name(&self) -> &'static str {
        "background"
    }

    fn covers_pointer(&self) -> bool {
        true
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        let paint = cx.env().resolve(&self.paint);
        cx.list().fill(self.shape, rect, paint);
        cx.paint_children();
    }

    fn animatable(&self, env: &Environment) -> Option<veka_anima::AnimatableData> {
        let mut d = veka_anima::AnimatableData::new();
        super::anima::push_shape(&mut d, &self.shape);
        super::anima::push_paint(&mut d, &env.resolve_unadjusted(&self.paint));
        Some(d)
    }

    fn with_animatable(
        &self,
        env: &Environment,
        data: &veka_anima::AnimatableData,
    ) -> Option<std::rc::Rc<dyn Primitive>> {
        let mut r = data.reader();
        let shape = super::anima::read_shape(self.shape, &mut r);
        let paint = super::anima::read_paint(&env.resolve_unadjusted(&self.paint), &mut r);
        Some(std::rc::Rc::new(Background { paint, shape }))
    }
}

/// Keeps the content inside the place it is offered (`.clipped()`): it never takes more than that place,
/// and what it draws, or the pointer, is cut to its rectangle. Menus and other overlays it opens still go
/// over the rest of the window.
#[derive(Clone, Debug, PartialEq)]
pub struct Clipped;

impl Primitive for Clipped {
    fn local_layout(&self) -> bool {
        true
    }

    fn same_layout(&self, new: &dyn Primitive) -> bool {
        crate::primitive::same(self, new)
    }

    fn name(&self) -> &'static str {
        "clipped"
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        let mut size = Size::ZERO;
        for child in cx.children() {
            let s = cx.measure(child, p);
            size = Size::new(size.width.max(s.width), size.height.max(s.height));
        }
        let cap = |v: f32, offered: Option<f32>| match offered {
            Some(o) if o.is_finite() => v.min(o.max(0.0)),
            _ => v,
        };
        Size::new(cap(size.width, p.width), cap(size.height, p.height))
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        cx.list().push(veka_graphics::DrawCommand::PushClip {
            shape: Shape::Rectangle,
            rect,
        });
        cx.paint_children();
        cx.list().push(veka_graphics::DrawCommand::PopClip);
    }

    fn clips_hits(&self) -> bool {
        true
    }
}

/// Action au clic sur n'importe quelle vue (`.on_tap`).
#[derive(Clone, Debug)]
pub struct TapGesture {
    pub action: Action,
}

#[derive(Default)]
struct TapState {
    tracking: bool,
}

impl Primitive for TapGesture {
    fn local_layout(&self) -> bool {
        true
    }

    fn same_layout(&self, new: &dyn Primitive) -> bool {
        (new as &dyn std::any::Any).is::<Self>()
    }

    fn name(&self) -> &'static str {
        "onTapGesture"
    }

    fn primary_action(&self) -> Option<Action> {
        Some(self.action.clone())
    }

    fn create_state(&self) -> Box<dyn std::any::Any> {
        Box::<TapState>::default()
    }

    fn hit_shape(&self) -> Option<Shape> {
        Some(Shape::Rectangle)
    }

    fn gesture_priority(&self) -> Option<crate::views::GesturePriority> {
        Some(crate::views::GesturePriority::Normal)
    }

    fn cancel_pointer(&self, cx: &mut EventCx<'_>) {
        cx.state::<TapState>().tracking = false;
    }

    fn pointer(&self, cx: &mut EventCx<'_>, event: PointerEvent) -> EventResult {
        let st = cx.state::<TapState>();
        match event {
            PointerEvent::Down { .. } => {
                st.tracking = true;
                EventResult {
                    handled: true,
                    ..Default::default()
                }
            }
            PointerEvent::Up { inside, .. } => {
                let fire = st.tracking && inside;
                st.tracking = false;
                EventResult {
                    handled: true,
                    claim: fire,
                    action: fire.then(|| self.action.clone()),
                    ..Default::default()
                }
            }
            _ => EventResult {
                handled: true,
                ..Default::default()
            },
        }
    }
}

impl Element {
    /// Marges égales sur les quatre côtés.
    #[track_caller]
    pub fn padding(self, all: impl Into<crate::Gap>) -> Element {
        let gap = all.into();
        self.padding_hv(gap, gap)
    }

    /// Marges horizontales et verticales.
    #[track_caller]
    pub fn padding_hv(self, horizontal: impl Into<crate::Gap>, vertical: impl Into<crate::Gap>) -> Element {
        let caller = std::panic::Location::caller();
        self.wrap(Padding::Axes(
            horizontal.into().exact_if_veka(caller),
            vertical.into().exact_if_veka(caller),
        ))
    }

    pub fn padding_insets(self, insets: Insets) -> Element {
        self.wrap(Padding::Fixed(insets))
    }

    /// Taille imposée (largeur × hauteur).
    pub fn frame(self, width: impl Length, height: impl Length) -> Element {
        self.wrap(Frame {
            width: Some(width.points()),
            height: Some(height.points()),
            alignment: crate::views::Alignment2D::CENTER,
        })
    }

    /// Taille souple, comme `.frame(minWidth:idealWidth:maxWidth:minHeight:idealHeight:maxHeight:)` de
    /// SwiftUI : `.frame_flex(Flex::new().min(150).max(400), Flex::new())`. Avec un maximum, la vue
    /// prend toute la place proposée jusque-là (`Flex::new().max(f32::INFINITY)` : toute la place).
    pub fn frame_flex(self, width: Flex, height: Flex) -> Element {
        self.wrap(FlexFrame {
            width,
            height,
            alignment: crate::views::Alignment2D::CENTER,
        })
    }

    pub fn frame_width(self, width: impl Length) -> Element {
        self.wrap(Frame {
            width: Some(width.points()),
            height: None,
            alignment: crate::views::Alignment2D::CENTER,
        })
    }

    pub fn frame_height(self, height: impl Length) -> Element {
        self.wrap(Frame {
            width: None,
            height: Some(height.points()),
            alignment: crate::views::Alignment2D::CENTER,
        })
    }

    /// Remplit une forme : couleur, jeton ou dégradé (sur une autre vue : premier plan).
    pub fn fill(self, paint: impl Into<Paint>) -> Element {
        let paint = paint.into();
        let p = paint.clone();
        match self.map_primitive(move |s: ShapePrim| ShapePrim {
            fill: Some(p),
            stroke: None,
            ..s
        }) {
            Ok(e) => e,
            Err(e) => e.foreground(paint),
        }
    }

    /// Dessine seulement le contour d'une forme.
    pub fn stroke(self, paint: impl Into<Paint>, width: impl Length) -> Element {
        let (paint, w) = (paint.into(), width.points());
        match self.map_primitive(move |s: ShapePrim| ShapePrim {
            stroke: Some((paint, w)),
            ..s
        }) {
            Ok(e) => e,
            Err(e) => e,
        }
    }

    /// Couleur du texte et des formes du sous-arbre.
    pub fn foreground(self, paint: impl Into<Paint>) -> Element {
        self.wrap(EnvModifier::Foreground(paint.into()))
    }

    /// Couleur d'accent (fond des boutons…).
    pub fn tint(self, paint: impl Into<Paint>) -> Element {
        self.wrap(EnvModifier::Accent(paint.into()))
    }

    /// The size of text in the subtree, like SwiftUI's `.dynamicTypeSize(.xLarge)`: text styles and custom
    /// fonts follow it.
    pub fn dynamic_type_size(self, size: crate::env::DynamicTypeSize) -> Element {
        self.wrap(EnvModifier::DynamicTypeSize(size))
    }

    /// How much color and life the subtree shows (`Vibrance::Calm`, `Balanced`, `Vivid`).
    pub fn vibrance(self, vibrance: crate::env::Vibrance) -> Element {
        self.wrap(EnvModifier::Vibrance(vibrance))
    }

    /// A slow, soft background drawn from the app's accent, behind the content (Abstract Waves surfaces
    /// over it bend its color). Nothing in a calm subtree; frozen in an inactive window or with reduced
    /// motion.
    pub fn ambient_background(self) -> Element {
        self.wrap(super::ambient::AmbientBackground)
    }

    /// The ambient background of a whole window, what `veka-app` puts behind a window's root: the view
    /// takes all the room (centered when it wants less), so the background reaches every edge.
    #[doc(hidden)]
    pub fn window_ambient_background(self) -> Element {
        self.frame_flex(
            crate::layout::Flex::new().max(f32::INFINITY),
            crate::layout::Flex::new().max(f32::INFINITY),
        )
        .ambient_background()
    }

    /// A task runs here while `working` is true: the Abstract Waves surfaces of the subtree flow faster and
    /// take their color, instead of a spinner beside them. Still with reduced motion (color only).
    pub fn working(self, working: bool) -> Element {
        self.wrap(EnvModifier::Working(working))
    }

    /// Each time `value` changes, the Abstract Waves surfaces of the subtree bloom once: their color rises
    /// at once and fades out (the end of an important action). Not when the view first appears.
    pub fn celebrate(self, value: impl std::hash::Hash) -> Element {
        self.wrap(EnvModifier::Celebrate(super::value_key(&value)))
    }

    pub fn font(self, font: Font) -> Element {
        self.wrap(EnvModifier::Font(font))
    }

    pub fn font_weight(self, weight: Weight) -> Element {
        self.wrap(EnvModifier::FontWeight(weight))
    }

    /// Fond rectangulaire.
    pub fn background(self, paint: impl Into<Paint>) -> Element {
        self.wrap(Background {
            paint: paint.into(),
            shape: Shape::Rectangle,
        })
    }

    /// Fond de la forme donnée (ex. `.background_shape(Color::Blue, Shape::Capsule)`).
    pub fn background_shape(self, paint: impl Into<Paint>, shape: Shape) -> Element {
        self.wrap(Background {
            paint: paint.into(),
            shape,
        })
    }

    /// The content takes at most the place offered, and nothing of it is drawn, or takes the pointer,
    /// outside its frame.
    pub fn clipped(self) -> Element {
        self.wrap(Clipped)
    }

    /// Thème Colora du sous-arbre.
    pub fn theme(self, theme: impl Into<Arc<Theme>>) -> Element {
        self.wrap(EnvModifier::Theme(ThemeRef(theme.into())))
    }

    /// Force le mode clair ou sombre du sous-arbre.
    pub fn color_scheme(self, scheme: ColorScheme) -> Element {
        self.wrap(EnvModifier::ColorScheme(scheme))
    }

    /// Le mode clair ou sombre de **toute la fenêtre**, barre de titre du système comprise (comme
    /// `preferredColorScheme` en SwiftUI). `None` : celui du système. La première vue qui le demande
    /// (en partant de la racine) l'emporte.
    pub fn preferred_color_scheme(self, scheme: Option<ColorScheme>) -> Element {
        self.wrap(PreferredColorScheme { scheme })
    }

    /// Ajoute `amount` (-1 à 1) à chaque composante.
    pub fn brightness(self, amount: f32) -> Element {
        self.wrap(EnvModifier::ColorAdjust(ColorAdjust::Brightness(amount)))
    }

    /// 1 = inchangé.
    pub fn contrast(self, amount: f32) -> Element {
        self.wrap(EnvModifier::ColorAdjust(ColorAdjust::Contrast(amount)))
    }

    /// 0 = gris, 1 = inchangé.
    pub fn saturation(self, amount: f32) -> Element {
        self.wrap(EnvModifier::ColorAdjust(ColorAdjust::Saturation(amount)))
    }

    /// Rotation de teinte, en degrés.
    pub fn hue_rotation(self, degrees: f32) -> Element {
        self.wrap(EnvModifier::ColorAdjust(ColorAdjust::HueRotation(degrees)))
    }

    /// 0 = inchangé, 1 = gris.
    pub fn grayscale(self, amount: f32) -> Element {
        self.wrap(EnvModifier::ColorAdjust(ColorAdjust::Grayscale(amount)))
    }

    /// Action au clic.
    pub fn on_tap(self, action: impl FnMut() + 'static) -> Element {
        self.wrap(TapGesture {
            action: Action::new(action),
        })
    }
}

/// Mode clair ou sombre demandé pour toute la fenêtre (`.preferred_color_scheme`).
#[derive(Clone, Debug, PartialEq)]
pub struct PreferredColorScheme {
    pub scheme: Option<ColorScheme>,
}

impl crate::primitive::Primitive for PreferredColorScheme {
    fn name(&self) -> &'static str {
        "preferredColorScheme"
    }

    fn preferred_color_scheme(&self) -> Option<ColorScheme> {
        self.scheme
    }
}

/// `.disabled(true)`: the views inside take no clicks, keys, focus, drops or shortcuts, and are drawn
/// lighter. Their tooltips still show. Like SwiftUI's `.disabled`, it stays on for the whole subtree.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DisabledPrim {
    pub disabled: bool,
}

/// The opacity of a disabled subtree.
pub const DISABLED_OPACITY: f32 = 0.4;

impl Primitive for DisabledPrim {
    fn local_layout(&self) -> bool {
        true
    }

    fn same_layout(&self, new: &dyn Primitive) -> bool {
        crate::primitive::same(self, new)
    }

    fn name(&self) -> &'static str {
        "disabled"
    }

    fn update_env(&self, env: &mut crate::env::EnvironmentEdit<'_>) -> bool {
        if self.disabled && !env.disabled {
            env.disabled = true;
            true
        } else {
            false
        }
    }

    // The pointer stops here: nothing inside gets it, nothing behind either.
    fn hits_before_children(
        &self,
        _state: &dyn std::any::Any,
        rect: Rect,
        p: veka_foundation::Point,
    ) -> bool {
        self.disabled && rect.contains(p)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, _rect: Rect) {
        if self.disabled {
            cx.list().push(veka_graphics::DrawCommand::PushLayer {
                opacity: DISABLED_OPACITY,
            });
            cx.paint_children();
            cx.list().push(veka_graphics::DrawCommand::PopLayer);
        } else {
            cx.paint_children();
        }
    }
}

impl Element {
    /// The views inside take no input and are drawn lighter (`true`), like SwiftUI's `.disabled`.
    pub fn disabled(self, disabled: bool) -> Element {
        self.wrap(DisabledPrim { disabled })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CornerRadius {
    Points(f32),
    Token(crate::Radius),
    Capsule,
    Concentric,
}
impl From<crate::Radius> for CornerRadius {
    fn from(r: crate::Radius) -> Self {
        Self::Token(r)
    }
}
impl<T: Length> From<T> for CornerRadius {
    fn from(n: T) -> Self {
        Self::Points(n.points())
    }
}
impl CornerRadius {
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "capsule" => Some(Self::Capsule),
            "concentric" => Some(Self::Concentric),
            _ => crate::Radius::named(name).map(Self::Token),
        }
    }
    pub(super) fn radius(self, cx: &PaintCx<'_>, id: crate::tree::NodeId, rect: Rect) -> f32 {
        let half = rect.width().min(rect.height()) * 0.5;
        let env = &cx.tree.nodes[id].env;
        let value = match self {
            Self::Points(n) => n,
            Self::Token(t) => t.resolve(env.palette().theme),
            Self::Capsule => half,
            Self::Concentric => {
                let mut parent = cx.tree.nodes[id].parent;
                while let Some(p) = parent {
                    let node = &cx.tree.nodes[p];
                    if let Some(r) = (node.shown().as_ref() as &dyn std::any::Any).downcast_ref::<Self>() {
                        let outer = node.rect;
                        let inset = (rect.x() - outer.x())
                            .min(rect.y() - outer.y())
                            .min(outer.x() + outer.width() - rect.x() - rect.width())
                            .min(outer.y() + outer.height() - rect.y() - rect.height())
                            .max(0.);
                        return (r.radius(cx, p, outer) - inset).max(0.).min(half);
                    }
                    parent = node.parent;
                }
                crate::Radius::Medium.resolve(env.palette().theme)
            }
        };
        value.max(0.).min(half)
    }
}
impl Primitive for CornerRadius {
    fn local_layout(&self) -> bool {
        true
    }

    fn same_layout(&self, new: &dyn Primitive) -> bool {
        crate::primitive::same(self, new)
    }

    fn name(&self) -> &'static str {
        "cornerRadius"
    }
    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        let radius = self.radius(cx, cx.node, rect);
        let shape = Shape::RoundedRectangle(crate::CornerRadii::all(radius));
        cx.list()
            .push(veka_graphics::DrawCommand::PushClip { shape, rect });
        cx.paint_children();
        cx.list().push(veka_graphics::DrawCommand::PopClip);
    }
    fn clips_hits(&self) -> bool {
        true
    }
}
impl Element {
    /// Clip the subtree to rounded corners, resolving the enclosing theme at paint time.
    pub fn corner_radius(self, radius: impl Into<CornerRadius>) -> Element {
        self.wrap(radius.into())
    }
    /// Use the monospaced family for stable columns of numbers.
    pub fn numeric(self) -> Element {
        self.monospaced()
    }
}

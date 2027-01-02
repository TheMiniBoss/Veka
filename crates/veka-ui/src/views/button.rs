use veka_foundation::{Insets, Rect, Size};
use veka_graphics::Shape;

use crate::element::Action;
use crate::primitive::{EventCx, EventResult, LayoutCx, PaintCx, PointerEvent, Primitive, Proposal};

/// Le primitive `Button`. Comportement (survol, appui, clic) séparé du look (style par défaut ici).
#[derive(Clone, Debug)]
pub struct ButtonPrim {
    pub action: Action,
}

/// État d'un bouton.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ButtonState {
    pub hovered: bool,
    /// Appuyé et le pointeur est encore dans le bouton.
    pub pressed: bool,
    /// Appui en cours (même si le pointeur est sorti).
    pub tracking: bool,
    /// How much the pointer shows on it (0 to 1, eased).
    hover: f32,
    /// Abstract Waves: the button as a drop of matter (pressed, pulled toward the pointer), the pointer,
    /// and the last tick.
    drop: super::jelly::PressDrop,
    pointer: veka_foundation::Point,
    last: Option<f64>,
}

/// The style of a button, like SwiftUI's `.buttonStyle` (`.button_style(ButtonStyle::Prominent)`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ButtonStyle {
    /// Abstract Waves: a calm capsule of neutral matter. Classic: the accent capsule.
    #[default]
    Automatic,
    /// The main action of a screen (one per screen): colored matter. Classic: the accent capsule.
    Prominent,
    /// No background: the label alone, in the accent color.
    Plain,
    /// A toolbar's button, as SwiftUI's `.borderless`: a small margin around the label, in the accent color,
    /// and a background only under the pointer.
    Borderless,
}

impl ButtonStyle {
    pub const NAMES: [&'static str; 4] = ["automatic", "prominent", "plain", "borderless"];

    pub fn from_name(name: &str) -> Option<ButtonStyle> {
        Some(match name {
            "automatic" => ButtonStyle::Automatic,
            "prominent" => ButtonStyle::Prominent,
            "plain" => ButtonStyle::Plain,
            "borderless" => ButtonStyle::Borderless,
            _ => return None,
        })
    }
}

/// Whether the label of a button is only an icon: a symbol, or a `Label` that shows its icon alone, with
/// or without modifiers around it.
pub(super) fn is_icon(tree: &crate::tree::Tree, mut id: crate::tree::NodeId) -> bool {
    loop {
        let node = &tree.nodes[id];
        let prim = node.prim.as_ref() as &dyn std::any::Any;
        if prim.is::<super::SymbolPrim>() {
            return true;
        }
        if prim.is::<super::LabelPrim>() {
            return node.env.styles.label == super::LabelStyle::IconOnly;
        }
        let mut kids = tree.live_children_iter(id);
        match (kids.next(), kids.next()) {
            (Some(only), None) => id = only,
            _ => return false,
        }
    }
}

/// The margins around the label of a button offered `p`, and the size of the label.
///
/// Buttons have the height of the controls beside them ([`super::ControlSize`]); one that holds only an
/// icon is as wide as it is high: a circle. A plain button draws no background: its margin is only room
/// around the label, and gives way to fit a smaller frame (SwiftUI's has none), so that the button never
/// reaches over its neighbours and takes their clicks.
fn margins(cx: &mut LayoutCx<'_>, p: Proposal) -> (Insets, Size) {
    let env = cx.env();
    let size = env.control_size;
    let plain = env.button_style == ButtonStyle::Plain && !env.in_control_group;
    let mut side = match env.button_style {
        ButtonStyle::Borderless if !env.in_control_group => size.least_margin() + 3.0,
        _ => size.title_margin(),
    };
    let least = size.least_margin();
    let kids = cx.children();
    let icon = matches!(kids[..], [only] if is_icon(cx.tree, only));
    let measure = |cx: &mut LayoutCx<'_>, p: Proposal| {
        let mut s = Size::ZERO;
        for &c in &kids {
            let m = cx.measure(c, p);
            s = Size::new(s.width.max(m.width), s.height.max(m.height));
        }
        s
    };
    let fit = |offered: Option<f32>, label: f32, margin: f32| match offered {
        Some(o) if plain => ((o - label) * 0.5).clamp(0.0, margin),
        _ => margin,
    };
    if icon {
        let s = measure(cx, Proposal::new(None, None));
        let (long, short) = (s.width.max(s.height), s.width.min(s.height));
        // A symbol in a wide frame is not an icon alone.
        if long <= short * 1.5 {
            let d = size.height().max(long + 2.0 * least);
            let x = fit(p.width, s.width, (d - s.width) * 0.5);
            let y = fit(p.height, s.height, (d - s.height) * 0.5);
            return (Insets::new(y, x, y, x), s);
        }
    }
    if plain {
        let ideal = measure(cx, Proposal::new(None, None));
        side = fit(p.width, ideal.width, side);
    }
    let least = if plain { 0.0 } else { least };
    let s = measure(
        cx,
        Proposal::new(
            p.width.map(|w| (w - 2.0 * side).max(0.0)),
            p.height.map(|h| (h - 2.0 * least).max(0.0)),
        ),
    );
    let y = fit(
        p.height,
        s.height,
        ((size.height() - s.height) * 0.5).max(size.least_margin()),
    );
    (Insets::new(y, side, y, side), s)
}

impl Primitive for ButtonPrim {
    fn local_layout(&self) -> bool {
        true
    }

    fn same_layout(&self, new: &dyn Primitive) -> bool {
        (new as &dyn std::any::Any).is::<Self>()
    }

    fn accessibility(
        &self,
        _: &dyn std::any::Any,
        _: &crate::env::Environment,
    ) -> Option<crate::access::AccessInfo> {
        Some(crate::access::AccessInfo::clickable(accesskit::Role::Button))
    }

    fn name(&self) -> &'static str {
        "Button"
    }

    fn primary_action(&self) -> Option<Action> {
        Some(self.action.clone())
    }

    fn create_state(&self) -> Box<dyn std::any::Any> {
        Box::<ButtonState>::default()
    }

    fn update_env(&self, env: &mut crate::env::EnvironmentEdit<'_>) -> bool {
        env.foreground = match (env.button_style, env.waves_controls()) {
            // A part of a `ControlGroup`: the title in the color of the text.
            _ if env.in_control_group => veka_colora::Token::Foreground.into(),
            (ButtonStyle::Plain | ButtonStyle::Borderless, _) => env.accent.clone(),
            // A destructive button of neutral matter: its title in red.
            (ButtonStyle::Automatic, true) if env.destructive => veka_colora::Token::Red.into(),
            (ButtonStyle::Automatic, true) => veka_colora::Token::Foreground.into(),
            // On a light tint, white would not read.
            _ if super::waves_controls::light_fill(env) => veka_foundation::Color::Black.into(),
            _ => veka_colora::Token::ButtonText.into(),
        };
        if env.font_weight.is_none() {
            env.font_weight = Some(veka_text::Weight::SemiBold);
        }
        super::ControlSize::apply(env);
        true
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        let (pad, s) = margins(cx, p);
        Size::new(s.width + pad.horizontal(), s.height + pad.vertical())
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let (pad, _) = margins(cx, Proposal::new(Some(rect.width()), Some(rect.height())));
        let inner = rect.inset(pad);
        for c in cx.children() {
            let s = cx.measure(c, crate::primitive::Proposal::exact(inner.size));
            cx.place(c, inner.centered(s));
        }
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        let st = *cx.state::<ButtonState>();
        let env = cx.env();
        // Eased, but where motion is reduced (or the button is disabled).
        let hover = match st.hovered {
            _ if env.disabled => 0.0,
            true if env.reduces_motion() => 1.0,
            false if env.reduces_motion() => 0.0,
            _ => st.hover,
        };
        let waves = env.waves_controls();
        if env.in_control_group {
            super::control_group::paint_group_button(cx, rect, &st.drop, st.pressed, hover);
            paint_label(cx, st.drop.transform(rect).filter(|_| waves));
            return;
        }
        if env.button_style == ButtonStyle::Plain {
            // Nothing behind it: the label itself fades under the press.
            let press = if waves && !env.reduces_motion() {
                st.drop.press().clamp(0.0, 1.0)
            } else {
                f32::from(u8::from(st.pressed))
            };
            if press > 0.0 {
                cx.list().push(veka_graphics::DrawCommand::PushLayer {
                    opacity: 1.0 - 0.45 * press,
                });
            }
            cx.paint_children();
            if press > 0.0 {
                cx.list().push(veka_graphics::DrawCommand::PopLayer);
            }
            return;
        }
        if env.button_style == ButtonStyle::Borderless {
            let shown = if st.pressed { 1.6 } else { hover };
            if !env.disabled && shown > 0.0 {
                let fill = env
                    .resolve(&veka_colora::Token::Fill.into())
                    .map_colors(|c| c.with_alpha((c.a * shown).min(1.0)));
                let r = if waves { st.drop.rect(rect) } else { rect };
                cx.list().fill(Shape::Capsule, r, fill);
            }
            paint_label(cx, st.drop.transform(rect).filter(|_| waves));
            return;
        }
        let state = control_state(env.disabled, st.pressed, st.hovered, false);
        if env.waves_controls() {
            let themed = match &env.accent {
                veka_colora::Paint::Token(t, _) => env.state_color(t, state),
                _ => None,
            };
            let style = env.button_style;
            // Almost in place, stretched toward the pointer around its far side (see `jelly::PressDrop`);
            // the label follows its matter.
            let r = st.drop.rect(rect);
            let press = st.drop.press();
            super::waves_controls::button(cx, r, style, press, hover, themed);
            paint_label(cx, st.drop.transform(rect));
            return;
        }
        // A theme may give the accent's token a color per state (`ButtonAccent.Hovered`…).
        let themed = match &env.accent {
            veka_colora::Paint::Token(t, _) => env.state_color(t, state),
            _ => None,
        };
        let base = env.resolve(&env.accent);
        let dark = if st.pressed { 0.25 } else { 0.1 * hover };
        let paint = match themed {
            Some(c) => veka_colora::Paint::Solid(c),
            None if dark > 0.0 => {
                base.map_colors(|c| c.mix(veka_foundation::Color::Black.with_alpha(c.a), dark))
            }
            None => base,
        };
        cx.list().fill(Shape::Capsule, rect, paint);
        cx.paint_children();
    }

    fn hit_shape(&self) -> Option<Shape> {
        Some(Shape::Capsule)
    }

    fn tick(&self, cx: &mut EventCx<'_>) -> crate::primitive::TickResult {
        let now = cx.now();
        let rect = cx.rect();
        let waves = cx.env().waves_controls() && !cx.env().reduces_motion();
        let st = cx.state::<ButtonState>();
        let dt = (now - st.last.unwrap_or(now - 1.0 / 60.0)).clamp(0.0, 0.1) as f32;
        st.last = Some(now);
        // Held (even with the pointer outside), it reaches toward the pointer; released, it springs back.
        let pressing = waves && (st.drop.step_at(st.tracking, st.pointer, rect, dt) || st.tracking);
        let hovering = super::controls::approach(&mut st.hover, f32::from(u8::from(st.hovered)), dt);
        let active = pressing || hovering;
        crate::primitive::TickResult {
            repaint: true,
            active,
            ..Default::default()
        }
    }

    /// A view around it started a drag from the press: no click when the pointer is released.
    fn cancel_pointer(&self, cx: &mut EventCx<'_>) {
        let st = cx.state::<ButtonState>();
        st.tracking = false;
        st.pressed = false;
    }

    fn pointer(&self, cx: &mut EventCx<'_>, event: PointerEvent) -> EventResult {
        let motion = !cx.env().reduces_motion();
        let waves = cx.env().waves_controls() && motion;
        let before = *cx.state::<ButtonState>();
        let st = cx.state::<ButtonState>();
        let mut action = None;
        match event {
            PointerEvent::Move { inside, position } => {
                st.hovered = inside;
                st.pressed = st.tracking && inside;
                st.pointer = position;
            }
            PointerEvent::Down { position } => {
                st.pointer = position;
                st.tracking = true;
                st.pressed = true;
                st.hovered = true;
            }
            PointerEvent::Up { inside, .. } => {
                if st.tracking && inside {
                    action = Some(self.action.clone());
                }
                st.tracking = false;
                st.pressed = false;
                st.hovered = inside;
            }
            PointerEvent::Leave => {
                st.hovered = false;
                st.pressed = false;
            }
        }
        let after = *st;
        let pressed_changed = before.tracking != after.tracking || before.pressed != after.pressed;
        let animate = pressed_changed && waves || before.hovered != after.hovered && motion;
        if animate {
            st.last = None;
        }
        EventResult {
            handled: true,
            repaint: before != *st,
            action,
            animate,
            reveal: false,
            ..Default::default()
        }
    }
}

/// The label of a button, following its matter.
fn paint_label(cx: &mut PaintCx<'_>, t: Option<veka_foundation::Transform2D>) {
    if let Some(t) = t {
        cx.list().push(veka_graphics::DrawCommand::PushTransform(t));
    }
    cx.paint_children();
    if t.is_some() {
        cx.list().push(veka_graphics::DrawCommand::PopTransform);
    }
}

/// The state a control paints: disabled, then pressed, hovered, focused.
pub(crate) fn control_state(
    disabled: bool,
    pressed: bool,
    hovered: bool,
    focused: bool,
) -> veka_colora::ControlState {
    use veka_colora::ControlState as S;
    if disabled {
        S::Disabled
    } else if pressed {
        S::Pressed
    } else if hovered {
        S::Hovered
    } else if focused {
        S::Focused
    } else {
        S::Normal
    }
}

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

const PADDING: Insets = Insets::new(8.0, 16.0, 8.0, 16.0);
const BORDERLESS_PADDING: Insets = Insets::new(4.0, 6.0, 4.0, 6.0);

/// The margin around the label of a button offered `p`. A plain button draws no background: its margin is
/// only room around the label, and gives way to fit a smaller frame (SwiftUI's has none), so that the button
/// never reaches over its neighbours and takes their clicks.
fn padding(cx: &mut LayoutCx<'_>, p: Proposal) -> Insets {
    let env = cx.env();
    if env.in_control_group {
        return PADDING;
    }
    match env.button_style {
        ButtonStyle::Borderless => BORDERLESS_PADDING,
        ButtonStyle::Plain => {
            let mut label = Size::ZERO;
            for c in cx.children() {
                let m = cx.measure(c, Proposal::new(None, None));
                label = Size::new(label.width.max(m.width), label.height.max(m.height));
            }
            let fit = |offered: Option<f32>, label: f32, margin: f32| {
                offered.map_or(margin, |o| ((o - label) / 2.0).clamp(0.0, margin))
            };
            let side = fit(p.width, label.width, PADDING.leading);
            let top = fit(p.height, label.height, PADDING.top);
            Insets::new(top, side, top, side)
        }
        _ => PADDING,
    }
}

impl Primitive for ButtonPrim {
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
            _ => veka_colora::Token::ButtonText.into(),
        };
        if env.font_weight.is_none() {
            env.font_weight = Some(veka_text::Weight::SemiBold);
        }
        true
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        let pad = padding(cx, p);
        let inner = Proposal::new(
            p.width.map(|w| (w - pad.horizontal()).max(0.0)),
            p.height.map(|h| (h - pad.vertical()).max(0.0)),
        );
        let mut s = Size::ZERO;
        for c in cx.children() {
            let m = cx.measure(c, inner);
            s = Size::new(s.width.max(m.width), s.height.max(m.height));
        }
        Size::new(s.width + pad.horizontal(), s.height + pad.vertical())
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let inner = rect.inset(padding(
            cx,
            Proposal::new(Some(rect.width()), Some(rect.height())),
        ));
        for c in cx.children() {
            let s = cx.measure(c, crate::primitive::Proposal::exact(inner.size));
            cx.place(c, inner.centered(s));
        }
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        let st = *cx.state::<ButtonState>();
        let env = cx.env();
        if env.in_control_group {
            super::control_group::paint_group_button(cx, rect, st.pressed, st.hovered);
            cx.paint_children();
            return;
        }
        if env.button_style == ButtonStyle::Plain {
            cx.paint_children();
            return;
        }
        if env.button_style == ButtonStyle::Borderless {
            if !env.disabled && (st.pressed || st.hovered) {
                let paint = env.resolve(&veka_colora::Token::Fill.into());
                cx.list().fill(Shape::Capsule, rect, paint);
            }
            cx.paint_children();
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
            super::waves_controls::button(cx, r, style, press, st.hovered, themed);
            let t = st.drop.transform(rect);
            if let Some(t) = t {
                cx.list().push(veka_graphics::DrawCommand::PushTransform(t));
            }
            cx.paint_children();
            if t.is_some() {
                cx.list().push(veka_graphics::DrawCommand::PopTransform);
            }
            return;
        }
        // A theme may give the accent's token a color per state (`ButtonAccent.Hovered`…).
        let themed = match &env.accent {
            veka_colora::Paint::Token(t, _) => env.state_color(t, state),
            _ => None,
        };
        let base = env.resolve(&env.accent);
        let dark = match (st.pressed, st.hovered) {
            (true, _) => 0.25,
            (false, true) => 0.1,
            _ => 0.0,
        };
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
        let st = cx.state::<ButtonState>();
        let dt = (now - st.last.unwrap_or(now - 1.0 / 60.0)).clamp(0.0, 0.1) as f32;
        st.last = Some(now);
        // Held (even with the pointer outside), it reaches toward the pointer; released, it springs back.
        let active = st.drop.step_at(st.tracking, st.pointer, rect, dt) || st.tracking;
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
        let waves = cx.env().waves_controls() && !cx.env().reduces_motion();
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
        if pressed_changed && waves {
            st.last = None;
        }
        EventResult {
            handled: true,
            repaint: before != *st,
            action,
            animate: pressed_changed && waves,
            reveal: false,
            ..Default::default()
        }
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

use veka_foundation::{Insets, Rect, Size};
use veka_graphics::Shape;

use crate::element::Action;
use crate::env::Environment;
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
}

impl ButtonStyle {
    pub const NAMES: [&'static str; 3] = ["automatic", "prominent", "plain"];

    pub fn from_name(name: &str) -> Option<ButtonStyle> {
        Some(match name {
            "automatic" => ButtonStyle::Automatic,
            "prominent" => ButtonStyle::Prominent,
            "plain" => ButtonStyle::Plain,
            _ => return None,
        })
    }
}

const PADDING: Insets = Insets::new(8.0, 16.0, 8.0, 16.0);

impl Primitive for ButtonPrim {
    fn name(&self) -> &'static str {
        "Button"
    }

    fn primary_action(&self) -> Option<Action> {
        Some(self.action.clone())
    }

    fn create_state(&self) -> Box<dyn std::any::Any> {
        Box::<ButtonState>::default()
    }

    fn update_env(&self, env: &mut Environment) -> bool {
        env.foreground = match (env.button_style, env.waves_controls()) {
            (ButtonStyle::Plain, _) => env.accent.clone(),
            (ButtonStyle::Automatic, true) => veka_colora::Token::Foreground.into(),
            _ => veka_colora::Token::ButtonText.into(),
        };
        if env.font_weight.is_none() {
            env.font_weight = Some(veka_text::Weight::SemiBold);
        }
        true
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        let inner = Proposal::new(
            p.width.map(|w| (w - PADDING.horizontal()).max(0.0)),
            p.height.map(|h| (h - PADDING.vertical()).max(0.0)),
        );
        let mut s = Size::ZERO;
        for c in cx.children() {
            let m = cx.measure(c, inner);
            s = Size::new(s.width.max(m.width), s.height.max(m.height));
        }
        Size::new(s.width + PADDING.horizontal(), s.height + PADDING.vertical())
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let inner = rect.inset(PADDING);
        for c in cx.children() {
            let s = cx.measure(c, crate::primitive::Proposal::exact(inner.size));
            cx.place(c, inner.centered(s));
        }
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        let st = *cx.state::<ButtonState>();
        let env = cx.env();
        if env.button_style == ButtonStyle::Plain {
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
            let (ox, oy) = st.drop.offset();
            let (sx, sy) = st.drop.scale(rect.width(), rect.height());
            let (px, py) = st.drop.pivot();
            let c = rect.center();
            let (x, w) = super::jelly::deform(c.x + ox, rect.width(), sx, px);
            let (y, h) = super::jelly::deform(c.y + oy, rect.height(), sy, py);
            let r = Rect::new(x - w * 0.5, y - h * 0.5, w, h);
            let press = st.drop.press();
            super::waves_controls::button(cx, r, style, press, st.hovered, themed);
            let (ox, oy) = (x - c.x, y - c.y);
            let moved = ox.abs() > 0.01 || oy.abs() > 0.01 || (sx - 1.0).abs() > 1e-3;
            if moved {
                let t = veka_foundation::Transform2D {
                    a: sx,
                    b: 0.0,
                    c: 0.0,
                    d: sy,
                    tx: c.x + ox - sx * c.x,
                    ty: c.y + oy - sy * c.y,
                };
                cx.list().push(veka_graphics::DrawCommand::PushTransform(t));
            }
            cx.paint_children();
            if moved {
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
        let c = rect.center();
        let pull = (st.pointer.x - c.x, st.pointer.y - c.y);
        let size = (rect.width(), rect.height());
        // Held (even with the pointer outside), it follows the pointer; released, it springs back.
        let active = st.drop.step(st.tracking, pull, size, dt) || st.tracking;
        crate::primitive::TickResult {
            repaint: true,
            active,
            ..Default::default()
        }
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

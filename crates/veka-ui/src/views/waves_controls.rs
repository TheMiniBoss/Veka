//! The controls drawn in Abstract Waves, Veka's default look (`ControlStyle::AbstractWaves`).
//!
//! A button is a capsule of matter. The other controls follow the design guidelines (no more than a
//! few surfaces of matter visible at once, no permanent loop): at rest they are flat, with the colors of
//! the spectrum (Veka's logo gradient, or the app's tint) where something is on or filled; the part being
//! touched **turns into matter** while it is held (a toggle's knob, a slider's knob, a stepper's half), or
//! while it moves (a picker's selection), and swells or stretches with a spring, then turns back.
//!
//! - The matter of controls is calm: the field does not flow at rest, small reliefs (`intensity` 0.4
//!   to 0.8). A press dents it and sends a pulse through it.
//! - With « Reduce transparency » every surface is a flat tone.
//!
//! The classic look stays in the controls themselves, unchanged.

use veka_colora::{Paint, Token};
use veka_foundation::{Color, Insets, Rect};
use veka_graphics::Shape;

use crate::env::Environment;
use crate::primitive::PaintCx;
use crate::views::material::{AbstractWaves, Chroma, paint_matter};

/// The matter of controls: the material's look, still at rest, with the spectrum of the app's tint when
/// it set one (`.tint`), Veka's otherwise.
pub(crate) fn control_matter(env: &Environment) -> AbstractWaves {
    let mut w = AbstractWaves::default().speed(0.0).intensity(0.55);
    if env.accent != Paint::from(Token::ButtonAccent) {
        w = w.spectrum(env.accent.clone());
    }
    w
}

/// A rectangle grown by `by` points on each side, around its center.
pub(crate) fn grown(r: Rect, by: f32) -> Rect {
    r.inset(Insets::all(-by))
}

/// The flat fill of a control's track.
fn track_fill(env: &Environment) -> Color {
    let c = env.color(&Paint::from(Token::Fill));
    if c.a == 0.0 {
        Color::Gray.with_alpha(0.2)
    } else {
        c
    }
}

/// The spectrum of the controls as a left-to-right gradient: what is on or filled.
fn spectrum_fill(env: &Environment, alpha: f32) -> Paint {
    let [a, b, c] = control_matter(env).resolve_spectrum(env);
    let g = veka_colora::LinearGradient::new([a, b, c].map(|c| c.with_alpha(c.a * alpha)));
    env.resolve(&Paint::from(g))
}

/// A knob that turns into matter: `rest` (white, or the background under a label) at rest, matter as
/// `matter` goes from 0 to 1 (a cross-fade), with a soft shadow under it.
fn knob(cx: &mut PaintCx<'_>, rect: Rect, rest_color: Color, matter: f32, waves: &AbstractWaves) {
    let shape = Shape::Capsule;
    let rest = 1.0 - matter.clamp(0.0, 1.0);
    // A soft shadow, then a thin ring: a white knob stays visible on a light window.
    cx.list().fill(
        shape,
        Rect::new(rect.x(), rect.y() + 1.0, rect.width(), rect.height()).inset(Insets::all(-1.0)),
        Color::Black.with_alpha(0.06 + 0.06 * rest),
    );
    // The ring stays while the knob is matter: on a light window, clear matter over a light track
    // would almost vanish.
    cx.list().fill(
        shape,
        rect.inset(Insets::all(-0.75)),
        Color::Black.with_alpha(0.22 * rest + 0.12 * (1.0 - rest)),
    );
    if rest > 0.0 {
        cx.list()
            .fill(shape, rect, rest_color.with_alpha(rest_color.a * rest));
    }
    if matter > 0.0 {
        // A light neutral base under the matter, so it reads as a knob on any window.
        let base = track_fill(&cx.env().clone());
        cx.list()
            .fill(shape, rect, base.with_alpha(base.a * matter.clamp(0.0, 1.0)));
        let w = AbstractWaves {
            opacity: matter.clamp(0.0, 1.0),
            ..waves.clone()
        };
        paint_matter(cx, shape, rect, &w);
    }
}

/// The matter of a knob being held: neutral, magnifying what is under it.
fn knob_matter(env: &Environment) -> AbstractWaves {
    control_matter(env)
        .chroma(Chroma::Monochrome)
        .intensity(0.7)
        .magnification(0.8)
}

/// A button's background in Abstract Waves. `press`: 0 at rest, 1 pressed (eased); `hovered`;
/// `themed`: the theme's color for the button's state, if any.
pub(crate) fn button(
    cx: &mut PaintCx<'_>,
    rect: Rect,
    style: super::ButtonStyle,
    press: f32,
    hovered: bool,
    themed: Option<Color>,
) {
    let env = cx.env().clone();
    let mut w = control_matter(&env);
    w = match style {
        super::ButtonStyle::Prominent => {
            let w = w.chroma(Chroma::Always).intensity(0.6);
            match themed {
                Some(c) => w.spectrum(c),
                None => w,
            }
        }
        _ => w.chroma(Chroma::Monochrome),
    };
    w.intensity += if hovered { 0.12 } else { 0.0 } + 0.35 * press;
    // The pressed button swells, as a drop being pushed.
    let r = grown(rect, 4.0 * press);
    // Under the matter, a base that makes it a button on any background: a light neutral tone, or for
    // the main action the spectrum (its label is white), which the matter bends and lights.
    let base = match (style, themed) {
        (super::ButtonStyle::Prominent, Some(c)) => Paint::Solid(c),
        (super::ButtonStyle::Prominent, None) => {
            // The deeper half of the spectrum, a little darker: a white label stays readable.
            let [a, b, _] = control_matter(&env).resolve_spectrum(&env);
            let deep = |c: Color| c.mix(Color::Black, 0.12);
            env.resolve(&Paint::from(veka_colora::LinearGradient::new([deep(a), deep(b)])))
        }
        _ => Paint::Solid(track_fill(&env)),
    };
    cx.list().fill(Shape::Capsule, r, base);
    paint_matter(cx, Shape::Capsule, r, &w);
}

/// A toggle in Abstract Waves: `t` the knob's place (0 off, 1 on, animated), `stretch` 0 to 1 while it
/// is pressed: the knob turns into matter and stretches.
pub(crate) fn toggle(cx: &mut PaintCx<'_>, track: Rect, t: f32, stretch: f32) {
    let env = cx.env().clone();
    cx.list().fill(Shape::Capsule, track, track_fill(&env));
    if t > 0.0 {
        let on = spectrum_fill(&env, t.clamp(0.0, 1.0));
        cx.list().fill(Shape::Capsule, track, on);
    }
    let d = track.height() - 4.0;
    let w = d * (1.0 + 0.45 * stretch);
    let x = track.x() + 2.0 + (track.width() - 4.0 - w) * t;
    // Held, it swells a little out of the track, as a drop.
    let k = grown(Rect::new(x, track.y() + 2.0, w, d), 2.0 * stretch);
    knob(cx, k, Color::White, stretch, &knob_matter(&env));
}

/// A slider in Abstract Waves: `track` the full track, `x` the knob's center, `grow` 0 to 1 while it is
/// dragged: the knob turns into a magnifying lens of matter and swells.
pub(crate) fn slider(cx: &mut PaintCx<'_>, track: Rect, x: f32, grow: f32) {
    let env = cx.env().clone();
    let cy = track.center().y;
    let rail = Rect::new(track.x(), cy - 2.5, track.width(), 5.0);
    cx.list().fill(Shape::Capsule, rail, track_fill(&env));
    let filled = Rect::new(rail.x(), rail.y(), (x - rail.x()).max(0.0), rail.height());
    if filled.width() > 0.5 {
        cx.list().fill(Shape::Capsule, filled, spectrum_fill(&env, 1.0));
    }
    let (kw, kh) = (24.0 + 14.0 * grow, 18.0 + 8.0 * grow);
    let k = Rect::new(x - kw * 0.5, cy - kh * 0.5, kw, kh);
    knob(cx, k, Color::White, grow, &knob_matter(&env).magnification(1.0));
}

/// A stepper's buttons in Abstract Waves: a flat capsule, the held half turned into colored matter.
pub(crate) fn stepper(cx: &mut PaintCx<'_>, b: Rect, held: i8, hovered: i8) {
    let env = cx.env().clone();
    let fill = track_fill(&env);
    cx.list().fill(Shape::Capsule, b, fill);
    let half = b.width() * 0.5;
    for dir in [-1i8, 1] {
        if held != dir && hovered != dir {
            continue;
        }
        let x = if dir < 0 { b.x() } else { b.x() + half };
        let seg = Rect::new(x, b.y(), half, b.height());
        if held == dir {
            let w = control_matter(&env).chroma(Chroma::Always).intensity(0.55);
            let r = grown(seg, 1.5);
            // The spectrum under the matter: the held half reads on a light window too.
            cx.list().fill(Shape::Capsule, r, spectrum_fill(&env, 0.55));
            paint_matter(cx, Shape::Capsule, r, &w);
        } else {
            let fg = env.color(&env.foreground);
            cx.list().fill(
                Shape::Capsule,
                seg.inset(Insets::all(2.0)),
                fg.with_alpha(fg.a * 0.06),
            );
        }
    }
}

/// A segmented picker in Abstract Waves: a flat capsule; the selection, white at rest, turns into a lens
/// of matter while it slides to the chosen segment, stretched toward it like a drop pulled along the bar.
/// `shown`: where the selection is drawn (in segments), `target`: the chosen segment.
pub(crate) fn segmented(
    cx: &mut PaintCx<'_>,
    bar: Rect,
    w: f32,
    shown: Option<f32>,
    target: Option<usize>,
    hovered: Option<usize>,
    pressed: Option<usize>,
) {
    let env = cx.env().clone();
    cx.list().fill(Shape::Capsule, bar, track_fill(&env));
    let fg = env.color(&env.foreground);
    if let Some(i) = hovered.filter(|&i| Some(i) != target && Some(i) != pressed) {
        let cell = Rect::new(bar.x() + w * i as f32, bar.y(), w, bar.height()).inset(Insets::all(2.0));
        cx.list().fill(Shape::Capsule, cell, fg.with_alpha(fg.a * 0.05));
    }
    // A segment being pressed turns into matter under the pointer, before the selection comes to it.
    if let Some(i) = pressed.filter(|&i| Some(i) != target) {
        let cell = Rect::new(bar.x() + w * i as f32, bar.y(), w, bar.height()).inset(Insets::all(2.0));
        let lens = knob_matter(&env).magnification(0.4).intensity(0.6);
        paint_matter(cx, Shape::Capsule, grown(cell, 1.0), &lens);
    }
    let Some(s) = shown else {
        return;
    };
    let to = target.map_or(s, |t| t as f32);
    let gap = (to - s).clamp(-1.0, 1.0);
    let extra = 0.35 * w * gap.abs();
    let mut x = bar.x() + w * s;
    if gap < 0.0 {
        x -= extra;
    }
    let cell = Rect::new(x, bar.y(), w + extra, bar.height()).inset(Insets::all(2.0));
    let matter = (gap.abs() * 4.0).min(1.0);
    // Under a label: the window's background, as the classic look (white text stays readable in dark mode).
    let rest = env.color(&Paint::from(Token::Background));
    knob(
        cx,
        grown(cell, 1.5 * matter),
        rest,
        matter,
        &knob_matter(&env).magnification(0.4),
    );
}

/// The button of a picker in menu style, in Abstract Waves: a capsule of matter, like a button.
pub(crate) fn menu_button(cx: &mut PaintCx<'_>, bar: Rect, active: bool, hovered: bool) {
    let env = cx.env().clone();
    // Less light than a button: on a light window, the rim and the reflection of a small capsule read as
    // a halo around its label.
    let mut w = control_matter(&env)
        .chroma(Chroma::Monochrome)
        .intensity(0.5)
        .highlight(0.45);
    w.intensity += if active {
        0.2
    } else if hovered {
        0.1
    } else {
        0.0
    };
    cx.list().fill(Shape::Capsule, bar, track_fill(&env));
    paint_matter(cx, Shape::Capsule, bar, &w);
}

/// The matter of menus and popovers: calm, and it blurs what it shows through, so what is behind does not
/// read as a ghost under the rows (over a nearly opaque veil of the menu's color).
fn menu_matter(env: &Environment) -> AbstractWaves {
    control_matter(env)
        .chroma(Chroma::Monochrome)
        .intensity(0.45)
        .highlight(0.6)
        .blur(10.0)
        .interactive(false)
}

/// A drawn chevron (⌄) centered on `c`: crisp at any size, whatever the font has.
pub(crate) fn chevron(cx: &mut PaintCx<'_>, c: veka_foundation::Point, color: Color) {
    use veka_foundation::Point;
    let mut path = veka_graphics::Path::new();
    path.move_to(Point::new(c.x - 4.0, c.y - 2.0))
        .line_to(Point::new(c.x, c.y + 2.0))
        .line_to(Point::new(c.x + 4.0, c.y - 2.0));
    let style = veka_graphics::StrokeStyle {
        cap: veka_graphics::LineCap::Round,
        join: veka_graphics::LineJoin::Round,
        ..veka_graphics::StrokeStyle::new(1.6)
    };
    cx.list().stroke_path(std::sync::Arc::new(path), color, style);
}

/// The radius of a menu's corners in Abstract Waves.
pub(crate) const MENU_RADIUS: f32 = 14.0;

/// A menu in Abstract Waves: a translucent surface of matter over a veil of the menu's color, so its rows
/// stay readable on any window. When its control announced a morph, the surface grows out of the control
/// (see [`super::morph`]) and the rows come once it is mostly there. `highlight`: the row under the
/// pointer or the arrows, a soft pill.
pub(crate) fn menu(cx: &mut PaintCx<'_>, rect: Rect, highlight: Option<Rect>) {
    use veka_foundation::Color;
    use veka_graphics::{CornerRadii, DrawCommand};
    let env = cx.env().clone();
    let time = cx.list().waves.time;
    let morph = super::morph::frame_for(cx.node, time);
    let (r, radius, content) = match &morph {
        Some(m) => {
            let (r, radius) = super::morph::morph_rect(m, rect, MENU_RADIUS);
            (r, radius, super::morph::content_opacity(m))
        }
        None => (rect, MENU_RADIUS, 1.0),
    };
    // Reduce motion: the whole menu fades in place.
    let alpha = match &morph {
        Some(m) if m.fade_only => m.progress.clamp(0.0, 1.0),
        _ => 1.0,
    };
    if r.width() <= 0.5 || r.height() <= 0.5 || alpha <= 0.0 {
        return;
    }
    if alpha < 1.0 {
        cx.list().push(DrawCommand::PushLayer { opacity: alpha });
    }
    let shape = Shape::RoundedRectangle(CornerRadii::all(radius));
    // A soft shadow under the surface.
    cx.list()
        .fill(shape, grown(r, 6.0), Color::Black.with_alpha(0.06));
    cx.list()
        .fill(shape, grown(r, 1.0), Color::Black.with_alpha(0.10));
    let mut veil = env.color(&Paint::from(Token::MenuBackground));
    if veil.a == 0.0 {
        veil = env.color(&Paint::from(Token::Background));
    }
    cx.list().fill(shape, r, veil.with_alpha(veil.a * 0.93));
    let w = menu_matter(&env);
    paint_matter(cx, shape, r, &w);
    if content > 0.0 {
        cx.list().push(DrawCommand::PushClip { shape, rect: r });
        if content < 1.0 {
            cx.list().push(DrawCommand::PushLayer { opacity: content });
        }
        if let Some(h) = highlight {
            let mut a = env.color(&Paint::from(Token::MenuAccent));
            if a.a == 0.0 {
                a = env.color(&env.accent);
            }
            cx.list().fill(Shape::Capsule, h, a.with_alpha(a.a * 0.22));
        }
        cx.paint_children();
        if content < 1.0 {
            cx.list().push(DrawCommand::PopLayer);
        }
        cx.list().push(DrawCommand::PopClip);
    }
    if alpha < 1.0 {
        cx.list().push(DrawCommand::PopLayer);
    }
}

/// A menu that was closed, shrinking back into its control: the surface alone (no rows), drawn by the
/// control. `m.progress` goes from 1 (the menu, at `menu`) to 0 (the control).
pub(crate) fn menu_ghost(cx: &mut PaintCx<'_>, m: &super::morph::MorphFrame, menu: Rect) {
    use veka_graphics::{CornerRadii, DrawCommand};
    if m.progress <= 0.0 || menu.width() <= 0.0 {
        return;
    }
    let env = cx.env().clone();
    let (r, radius) = super::morph::morph_rect(m, menu, MENU_RADIUS);
    let alpha = if m.fade_only {
        m.progress.clamp(0.0, 1.0)
    } else {
        1.0
    };
    if r.width() <= 0.5 || r.height() <= 0.5 {
        return;
    }
    if alpha < 1.0 {
        cx.list().push(DrawCommand::PushLayer { opacity: alpha });
    }
    let shape = Shape::RoundedRectangle(CornerRadii::all(radius));
    let mut veil = env.color(&Paint::from(Token::MenuBackground));
    if veil.a == 0.0 {
        veil = env.color(&Paint::from(Token::Background));
    }
    cx.list().fill(shape, r, veil.with_alpha(veil.a * 0.93));
    let w = control_matter(&env)
        .chroma(Chroma::Monochrome)
        .intensity(0.45)
        .highlight(0.6)
        .interactive(false);
    paint_matter(cx, shape, r, &w);
    if alpha < 1.0 {
        cx.list().push(DrawCommand::PopLayer);
    }
}

/// A tooltip's bubble in Abstract Waves (drawn by the surface, over everything): a veil of the window's
/// color under a calm matter, so its text reads on any window.
pub(crate) fn tooltip(list: &mut veka_graphics::DrawList, env: &Environment, rect: Rect) {
    use veka_graphics::CornerRadii;
    let shape = Shape::RoundedRectangle(CornerRadii::all((rect.height() * 0.5).min(10.0)));
    list.fill(shape, grown(rect, 3.0), Color::Black.with_alpha(0.06));
    let veil = env.color(&Paint::from(Token::WindowBackground));
    list.fill(shape, rect, veil.with_alpha(veil.a * 0.82));
    let w = control_matter(env)
        .chroma(Chroma::Monochrome)
        .intensity(0.4)
        .highlight(0.5)
        .interactive(false);
    super::material::push_matter(list, env, shape, rect, &w);
}

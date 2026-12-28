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

use crate::control_tuning::{ControlKind, Tune};
use crate::env::Environment;
use crate::primitive::PaintCx;
use crate::tree::NodeId;
use crate::views::material::{AbstractWaves, Chroma, Material, paint_matter};

/// The matter of controls: the material's look at their size, still at rest, with the spectrum of the app's
/// tint when it set one (`.tint`), Veka's otherwise. Its waves are smaller, so that a button shows whole
/// folds, and they bend what is behind gently, so that its label reads.
pub(crate) fn control_matter(env: &Environment) -> AbstractWaves {
    let mut w = AbstractWaves::default()
        .speed(0.0)
        .intensity(0.55)
        .wave_size(46.0)
        .refraction(3.5)
        .dispersion(2.4);
    w.tuning.fiber_height = 0.05;
    // Clear: no gray over what is behind, and folds that show by what they bend more than by themselves.
    w.tuning.veil = 0.0;
    w.tuning.fold_light = 0.5;
    with_accent(env, w)
}

/// The matter of what lies over other content (menus, popovers, sheets, floating panels): clear, with the full waves
/// of the material, which are seen by how they bend what is behind and not by themselves. Over a plain window it is as
/// calm as a panel, and it has a panel's edge. A press on a row does not dent it.
pub(crate) fn over_matter(env: &Environment) -> AbstractWaves {
    let panel = Material::panel_in(env);
    let waves = AbstractWaves::default();
    let w = AbstractWaves {
        amplitude: waves.amplitude,
        wave_size: waves.wave_size,
        // Under the blur, a gentler bend would not be seen.
        refraction: waves.refraction * 2.2,
        dispersion: waves.dispersion,
        intensity: 0.45,
        highlight: 0.6,
        light_boost: 1.0,
        tuning: veka_graphics::WavesTuning {
            fold_light: 0.0,
            veil: 0.02,
            edge_refraction: panel.tuning.edge_refraction,
            ..waves.tuning
        },
        ..panel
    };
    with_accent(env, w).interactive(false)
}

/// `w` with the spectrum of the app's tint, when it set one.
fn with_accent(env: &Environment, w: AbstractWaves) -> AbstractWaves {
    if env.accent == Paint::from(Token::ButtonAccent) {
        w
    } else {
        w.spectrum(env.accent.clone())
    }
}

/// The color of a control's matter at rest: neutral, but for a vivid subtree, where it keeps its spectrum.
fn rest_chroma(env: &Environment) -> Chroma {
    if env.vibrance == crate::env::Vibrance::Vivid {
        Chroma::Always
    } else {
        Chroma::Monochrome
    }
}

/// The tuning of `kind` in this environment (see [`crate::ControlTuning`]).
pub(crate) fn tune(env: &Environment, kind: ControlKind) -> Tune {
    Tune::of(&env.control_tuning, kind)
}

/// `w` with the tuning's factors.
fn tuned(mut w: AbstractWaves, t: &Tune) -> AbstractWaves {
    w.intensity *= t.intensity;
    w.highlight *= t.highlight;
    w.magnification *= t.magnification;
    w.blur *= t.blur;
    w.amplitude *= t.amplitude;
    w.wave_size *= t.wave_size;
    w.speed *= t.speed;
    w.refraction *= t.refraction;
    w.dispersion *= t.dispersion;
    w.opacity = (w.opacity * t.opacity).min(1.0);
    w
}

/// A capsule, or less round with the tuning's roundness.
fn capsule(t: &Tune, r: Rect) -> Shape {
    if t.roundness >= 0.999 {
        Shape::Capsule
    } else {
        let radius = 0.5 * r.width().min(r.height()) * t.roundness;
        Shape::RoundedRectangle(veka_graphics::CornerRadii::all(radius))
    }
}

/// A base (or veil) color with the tuning's opacity.
fn based(c: Color, t: &Tune) -> Color {
    c.with_alpha((c.a * t.base).min(1.0))
}

/// A rectangle grown by `by` points on each side, around its center.
pub(crate) fn grown(r: Rect, by: f32) -> Rect {
    r.inset(Insets::all(-by))
}

/// The shadow of a surface over the window: it fades out over `reach` points, with corners that open as it goes.
/// A single larger rectangle would read as a second frame around the surface.
fn soft_shadow(list: &mut veka_graphics::DrawList, r: Rect, radius: f32, reach: f32, opacity: f32) {
    const STEPS: u8 = 8;
    for i in 0..STEPS {
        // Closer together near the surface, where the shadow is the darkest.
        let t = f32::from(i + 1) / f32::from(STEPS);
        let out = 0.5 + (reach - 0.5) * t * t;
        list.fill(
            Shape::RoundedRectangle(veka_graphics::CornerRadii::all(radius + out)),
            grown(r, out),
            Color::Black.with_alpha(0.022 * opacity),
        );
    }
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
pub(crate) fn spectrum_fill(env: &Environment, alpha: f32) -> Paint {
    let [a, b, c] = control_matter(env).resolve_spectrum(env);
    let g = veka_colora::LinearGradient::new([a, b, c].map(|c| c.with_alpha(c.a * alpha)));
    env.resolve(&Paint::from(g))
}

/// A knob that turns into matter: `rest` (white, or the background under a label) at rest, matter as
/// `matter` goes from 0 to 1 (a cross-fade), with a soft shadow under it.
fn knob(cx: &mut PaintCx<'_>, rect: Rect, rest_color: Color, matter: f32, waves: &AbstractWaves, t: &Tune) {
    let shape = capsule(t, rect);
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
        let base = based(track_fill(&cx.env().clone()), t);
        cx.list()
            .fill(shape, rect, base.with_alpha(base.a * matter.clamp(0.0, 1.0)));
        let w = AbstractWaves {
            opacity: matter.clamp(0.0, 1.0),
            ..tuned(waves.clone(), t)
        };
        paint_matter(cx, shape, rect, &w);
    }
}

/// The matter of a knob being held: in the colors of the spectrum, hardly magnifying what is under it.
fn knob_matter(env: &Environment) -> AbstractWaves {
    control_matter(env)
        .chroma(Chroma::Always)
        .intensity(0.7)
        .magnification(0.08)
}

/// A button's background in Abstract Waves. `press`: 0 at rest, 1 pressed, `hover`: the same
/// for the pointer (both eased);
/// `themed`: the theme's color for the button's state, if any.
pub(crate) fn button(
    cx: &mut PaintCx<'_>,
    rect: Rect,
    style: super::ButtonStyle,
    press: f32,
    hover: f32,
    themed: Option<Color>,
) {
    let env = cx.env().clone();
    let t = tune(
        &env,
        if style == super::ButtonStyle::Prominent {
            ControlKind::ProminentButton
        } else {
            ControlKind::Button
        },
    );
    let mut w = control_matter(&env);
    w = match style {
        super::ButtonStyle::Prominent => {
            let mut w = w.chroma(Chroma::Always).intensity(0.4);
            // Split colours would leave pink glints on the accent at the far end
            // of a wide button.
            w.dispersion = 0.0;
            match themed {
                Some(c) => w.spectrum(c),
                None => w,
            }
        }
        _ => AbstractWaves {
            // Its label stays readable on a white picture in dark mode.
            legible: 1.0,
            ..w.chroma(rest_chroma(&env))
        },
    };
    // Neutral at rest, it takes its colors under the press.
    w.touched = press.clamp(0.0, 1.0);
    w.intensity += 0.12 * hover + 0.35 * press;
    // The pressed button swells, as a drop being pushed.
    let r = grown(rect, 4.0 * press * t.grow);
    // Under the matter, a base that makes it a button on any background: a light neutral tone, or for
    // the main action the spectrum (its label is white), which the matter bends and lights.
    let base = match (style, themed) {
        (super::ButtonStyle::Prominent, Some(c)) => Paint::Solid(based(c, &t)),
        (super::ButtonStyle::Prominent, None) => {
            // The deeper half of the spectrum, a little darker: a white label stays readable.
            let [a, b, _] = control_matter(&env).resolve_spectrum(&env);
            let deep = |c: Color| based(c.mix(Color::Black, 0.12), &t);
            env.resolve(&Paint::from(veka_colora::LinearGradient::new([deep(a), deep(b)])))
        }
        _ => Paint::Solid(based(track_fill(&env), &t)),
    };
    let shape = capsule(&t, r);
    cx.list().fill(shape, r, base);
    paint_matter(cx, shape, r, &tuned(w, &t));
    if style != super::ButtonStyle::Prominent {
        edge(cx, shape, r, hover);
    }
}

/// Is the filled button of this environment too light for a white title (a yellow tint)? Only for the app's own
/// tint: a theme chooses the color of its titles itself.
pub(crate) fn light_fill(env: &Environment) -> bool {
    if env.accent == Paint::from(Token::ButtonAccent) {
        return false;
    }
    let fill = if env.waves_controls() {
        let [a, b, _] = control_matter(env).resolve_spectrum(env);
        a.mix(b, 0.5).mix(Color::Black, 0.12)
    } else {
        env.color(&env.accent)
    };
    let [r, g, b, _] = Color { a: 1.0, ..fill }.to_linear_premultiplied();
    0.2126 * r + 0.7152 * g + 0.0722 * b > 0.4
}

/// The light tone and the thin edge of a secondary button. Its matter is clear: on a plain window, only they
/// say where it is. `hover`: 0 to 1, a little more tone under the pointer.
fn edge(cx: &mut PaintCx<'_>, shape: Shape, r: Rect, hover: f32) {
    let env = cx.env().clone();
    let fg = env.color(&Paint::from(Token::Foreground));
    // On a light window the matter adds nothing dark: a little tone and a stronger edge show the button there.
    let light = env.color_scheme == veka_colora::ColorScheme::Light;
    let (tone, line) = if light { (0.03, 0.16) } else { (0.0, 0.08) };
    cx.list()
        .fill(shape, r, fg.with_alpha(fg.a * (tone + 0.035 * hover)));
    cx.list().stroke(shape, r, fg.with_alpha(fg.a * line), 1.0);
}

/// A toggle in Abstract Waves: `t` the knob's place (0 off, 1 on, animated), `stretch` 0 to 1 while it
/// is pressed: the knob turns into matter and stretches.
/// `scale` and `pivot`: its stretch along the track from its speed, and where it turns around (see
/// [`super::jelly`]).
pub(crate) fn toggle(cx: &mut PaintCx<'_>, track: Rect, t: f32, stretch: f32, scale: f32, pivot: f32) {
    let env = cx.env().clone();
    let tu = tune(&env, ControlKind::Toggle);
    let shape = capsule(&tu, track);
    cx.list().fill(shape, track, based(track_fill(&env), &tu));
    if t > 0.0 {
        let on = spectrum_fill(&env, t.clamp(0.0, 1.0));
        cx.list().fill(shape, track, on);
    }
    // Off, on a light window or a card of matter, its track alone is barely seen: an edge says where it is.
    if t < 1.0 {
        let fg = env.color(&Paint::from(Token::Foreground));
        let light = env.color_scheme == veka_colora::ColorScheme::Light;
        let (tone, line) = if light { (0.1, 0.35) } else { (0.06, 0.3) };
        let off = 1.0 - t.clamp(0.0, 1.0);
        cx.list().fill(shape, track, fg.with_alpha(fg.a * tone * off));
        cx.list()
            .stroke(shape, track, fg.with_alpha(fg.a * line * off), 1.0);
    }
    // A capsule, wider than it is high (Liquid Glass's switch).
    let d = track.height() - 4.0;
    let w = d * (super::controls::KNOB_RATIO + 0.35 * stretch * tu.grow);
    let x = track.x() + 2.0 + (track.width() - 4.0 - w) * t;
    // Held, it swells a little out of the track, as a drop; moving, it stretches with its speed.
    let k = grown(Rect::new(x, track.y() + 2.0, w, d), 2.0 * stretch * tu.grow);
    let s = 1.0 + (scale - 1.0) * tu.grow;
    let (c, kw) = super::jelly::deform(k.center().x, k.width(), s, pivot);
    let kh = k.height() / s.sqrt();
    let k = Rect::new(c - kw * 0.5, k.center().y - kh * 0.5, kw, kh);
    knob(cx, k, Color::White, stretch, &knob_matter(&env), &tu);
}

/// A slider in Abstract Waves: `track` the full track, `x` the knob's center, `grow` 0 to 1 while it is
/// dragged: the knob turns into a magnifying lens of matter and swells; `scale` its stretch along the
/// track and across it, from its speed (see [`super::jelly`]).
pub(crate) fn slider(cx: &mut PaintCx<'_>, track: Rect, x: f32, grow: f32, scale: (f32, f32), pivot: f32) {
    let env = cx.env().clone();
    let tu = tune(&env, ControlKind::Slider);
    let cy = track.center().y;
    let rail = Rect::new(track.x(), cy - 2.5, track.width(), 5.0);
    cx.list()
        .fill(capsule(&tu, rail), rail, based(track_fill(&env), &tu));
    let filled = Rect::new(rail.x(), rail.y(), (x - rail.x()).max(0.0), rail.height());
    if filled.width() > 0.5 {
        cx.list()
            .fill(capsule(&tu, filled), filled, spectrum_fill(&env, 1.0));
    }
    let g = grow * tu.grow;
    let (sx, sy) = (1.0 + (scale.0 - 1.0) * tu.grow, 1.0 + (scale.1 - 1.0) * tu.grow);
    let (w0, kh) = (24.0 + 16.0 * g, (18.0 + 12.0 * g) * sy);
    // The stretch turns around the pivot: the knob trails behind its motion and wobbles on that side.
    let (cx_, kw) = super::jelly::deform(x, w0, sx, pivot);
    let k = Rect::new(cx_ - kw * 0.5, cy - kh * 0.5, kw, kh);
    knob(
        cx,
        k,
        Color::White,
        grow.clamp(0.0, 1.0),
        &knob_matter(&env).magnification(0.1),
        &tu,
    );
}

/// A stepper's buttons in Abstract Waves: a flat capsule, the held half turned into colored matter.
/// `drop`: the half last held (`side`), reaching toward the pointer (see [`super::jelly::PressDrop`]).
pub(crate) fn stepper(
    cx: &mut PaintCx<'_>,
    b: Rect,
    held: i8,
    hovered: i8,
    drop: &super::jelly::PressDrop,
    side: i8,
) {
    let env = cx.env().clone();
    let tu = tune(&env, ControlKind::Stepper);
    let fill = based(track_fill(&env), &tu);
    cx.list().fill(capsule(&tu, b), b, fill);
    let half = b.width() * 0.5;
    for dir in [-1i8, 1] {
        // Let go, the half still wobbles back as matter.
        let settling = side == dir && drop.press() > 0.02;
        if held != dir && hovered != dir && !settling {
            continue;
        }
        let x = if dir < 0 { b.x() } else { b.x() + half };
        let seg = Rect::new(x, b.y(), half, b.height());
        let seg = if side == dir { drop.rect(seg) } else { seg };
        if held == dir || settling {
            let w = control_matter(&env).chroma(Chroma::Always).intensity(0.55);
            let r = grown(seg, 1.5 * tu.grow);
            // The spectrum under the matter: the held half reads on a light window too.
            let shape = capsule(&tu, r);
            cx.list()
                .fill(shape, r, spectrum_fill(&env, (0.55 * tu.base).min(1.0)));
            paint_matter(cx, shape, r, &tuned(w, &tu));
        } else {
            let fg = env.color(&env.foreground);
            let cell = seg.inset(Insets::all(2.0));
            cx.list()
                .fill(capsule(&tu, cell), cell, fg.with_alpha(fg.a * 0.06));
        }
    }
}

/// The pressed button of a `ControlGroup`: as the held half of a stepper, colored matter as `press` goes
/// from 0 to 1.
pub(crate) fn group_button(cx: &mut PaintCx<'_>, rect: Rect, press: f32) {
    let env = cx.env().clone();
    let tu = tune(&env, ControlKind::Stepper);
    let shown = press.clamp(0.0, 1.0);
    let r = grown(rect, 1.5 * press * tu.grow);
    let shape = capsule(&tu, r);
    cx.list()
        .fill(shape, r, spectrum_fill(&env, (0.55 * shown * tu.base).min(1.0)));
    let mut w = control_matter(&env).chroma(Chroma::Always).intensity(0.55);
    w.opacity *= shown;
    paint_matter(cx, shape, r, &tuned(w, &tu));
}

/// A choice of a picker or a line of a menu, under the pointer or the arrows: a drop of matter in the colors of
/// the app over a light `tone`, whose waves stay gentle (`intensity`) so that the label reads.
fn hover_matter(cx: &mut PaintCx<'_>, shape: Shape, r: Rect, tone: Color, intensity: f32, t: &Tune) {
    let env = cx.env().clone();
    cx.list().fill(shape, r, tone);
    let w = control_matter(&env)
        .chroma(Chroma::Always)
        .intensity(intensity)
        .highlight(0.8 * intensity)
        .interactive(false);
    paint_matter(cx, shape, r, &tuned(w, t));
}

/// A segmented picker in Abstract Waves: a capsule of neutral waves; the selection, a lighter drop, neutral at
/// rest too, takes the colors of the app and swells into a lens bigger than the bar while it is touched or
/// travels to the chosen segment, stretched by its speed and wobbling as it lands (see [`super::jelly`]), then
/// sinks back in the bar.
/// `shown`: where the selection is drawn (in segments), `target`: the chosen segment, `lift`: how much it
/// is a lens (0 to 1, a little more during its bounce), `scale`: its stretch along the bar and across it.
/// `icons`: the segments hold only symbols; in dark mode the selection is then darker than the bar, not
/// lighter, so that a symbol in color stands out on it.
#[allow(clippy::too_many_arguments)]
pub(crate) fn segmented(
    cx: &mut PaintCx<'_>,
    bar: Rect,
    w: f32,
    shown: Option<f32>,
    target: Option<usize>,
    hovered: Option<usize>,
    pressed: Option<usize>,
    dragged: bool,
    lift: f32,
    scale: (f32, f32),
    pivot: f32,
    icons: bool,
) {
    let env = cx.env().clone();
    let tu = tune(&env, ControlKind::SegmentedPicker);
    // The bar, as a button: neutral waves that bend what is behind.
    let shape = capsule(&tu, bar);
    cx.list().fill(shape, bar, based(track_fill(&env), &tu));
    let ground = control_matter(&env).chroma(rest_chroma(&env));
    paint_matter(
        cx,
        shape,
        bar,
        &tuned(ground, &tune(&env, ControlKind::MenuButton)),
    );
    edge(cx, shape, bar, 0.0);
    let fg = env.color(&env.foreground);
    if let Some(i) = hovered.filter(|&i| Some(i) != target && Some(i) != pressed) {
        let cell = Rect::new(bar.x() + w * i as f32, bar.y(), w, bar.height()).inset(Insets::all(2.0));
        hover_matter(cx, capsule(&tu, cell), cell, fg.with_alpha(fg.a * 0.03), 0.3, &tu);
    }
    // A segment being pressed turns into matter under the pointer, before the selection comes to it.
    if let Some(i) = pressed.filter(|&i| Some(i) != target) {
        let cell = Rect::new(bar.x() + w * i as f32, bar.y(), w, bar.height()).inset(Insets::all(2.0));
        let lens = knob_matter(&env).magnification(0.04).intensity(0.6);
        let r = grown(cell, tu.grow);
        paint_matter(cx, capsule(&tu, r), r, &tuned(lens, &tu));
    }
    let Some(s) = shown else {
        return;
    };
    let matter = if dragged { 1.0 } else { lift.clamp(0.0, 1.0) };
    let g = lift.max(if dragged { 1.0 } else { 0.0 }) * tu.grow;
    // Lifted, the lens overflows the bar (more in height, as Liquid Glass's tab bar), then the stretch
    // of its speed, around its center.
    let cell = Rect::new(bar.x() + w * s, bar.y(), w, bar.height()).inset(Insets::all(2.0));
    let c = cell.center();
    let sx = 1.0 + (scale.0 - 1.0) * tu.grow;
    let w0 = cell.width() + 6.0 * g;
    let lh = (cell.height() + 10.0 * g) * (1.0 + (scale.1 - 1.0) * tu.grow);
    // The stretch turns around the pivot (see `jelly`): the lens trails behind and wobbles on that side.
    let (lx, lw) = super::jelly::deform(c.x, w0, sx, pivot);
    let lens = Rect::new(lx - lw * 0.5, c.y - lh * 0.5, lw, lh);
    // Lighter than the bar, and clear enough to show what its matter bends. Under a symbol in dark mode, dark:
    // on a gray selection, no accent has enough contrast.
    let light = env.color_scheme == veka_colora::ColorScheme::Light;
    let deep = icons && !light;
    let rest = if deep {
        Color::Black.with_alpha(0.6)
    } else {
        Color::White.with_alpha(if light { 0.72 } else { 0.26 })
    };
    knob(
        cx,
        lens,
        rest,
        matter,
        &knob_matter(&env).magnification(0.06),
        &tu,
    );
    // At rest it is the same matter, neutral: the colors come as it is touched.
    if matter < 1.0 {
        let mut still = control_matter(&env).chroma(rest_chroma(&env)).interactive(false);
        still.opacity = (1.0 - matter) * if deep { 0.7 } else { 1.0 };
        paint_matter(cx, capsule(&tu, lens), lens, &tuned(still, &tu));
    }
}

/// The button of a picker in menu style, in Abstract Waves: a capsule of matter, like a button.
pub(crate) fn menu_button(cx: &mut PaintCx<'_>, bar: Rect, active: bool, hovered: bool) {
    let env = cx.env().clone();
    let tu = tune(&env, ControlKind::MenuButton);
    let mut w = control_matter(&env).chroma(rest_chroma(&env));
    w.legible = 1.0;
    w.touched = f32::from(u8::from(active));
    w.intensity += if active {
        0.35
    } else if hovered {
        0.12
    } else {
        0.0
    };
    let shape = capsule(&tu, bar);
    cx.list().fill(shape, bar, based(track_fill(&env), &tu));
    paint_matter(cx, shape, bar, &tuned(w, &tu));
    edge(cx, shape, bar, if hovered { 1.0 } else { 0.0 });
}

/// The look of a surface on its way between a control and what it presents: at the start the control's
/// own look (a light neutral base under calm matter, as a menu button), at the end the menu's (a thin
/// veil of the menu's color under clear matter, with a shadow). In between the two blend, so
/// it reads as one widget changing, not one fading into another. Returns the veil, the matter and how
/// much shadow (0 to 1).
fn morph_look(
    env: &Environment,
    kind: ControlKind,
    morph: Option<&super::morph::MorphFrame>,
) -> (Color, AbstractWaves, f32) {
    let tu = tune(env, kind);
    let mut veil = env.color(&Paint::from(Token::MenuBackground));
    if veil.a == 0.0 {
        veil = env.color(&Paint::from(Token::Background));
    }
    // Denser in dark mode, where what is behind shows more.
    let dense = match env.color_scheme {
        veka_colora::ColorScheme::Dark => 1.25,
        veka_colora::ColorScheme::Light => 0.4,
    };
    let veil = if super::material::no_transparency(env) {
        veil.with_alpha(1.0)
    } else {
        based(veil.with_alpha(veil.a * dense), &tu)
    };
    let mut menu = tuned(over_matter(env).blur(8.0), &tu);
    if kind == ControlKind::Sheet {
        // Bent or lit at the edge, the dimmed window draws a second frame inside the sheet.
        menu.tuning.edge_refraction = 0.0;
        menu.tuning.edge_light = 0.0;
    }
    let look = match morph {
        Some(m) if !m.fade_only => {
            let t = (m.progress / 0.6).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        }
        _ => return (veil, menu, 1.0),
    };
    let lerp = |a: f32, b: f32| a + (b - a) * look;
    // At the start: the control's look, as `menu_button` draws it.
    let from = tune(env, ControlKind::MenuButton);
    let base = based(track_fill(env), &from);
    // The waves of the menu all along: waves that change size would sweep across it.
    let calm = control_matter(env);
    let w = menu
        .clone()
        .refraction(lerp(calm.refraction, menu.refraction))
        .dispersion(lerp(calm.dispersion, menu.dispersion))
        .intensity(lerp(0.5 * from.intensity, menu.intensity))
        .highlight(lerp(from.highlight, menu.highlight))
        // A sheet crosses the window: the words it passes over blur under it, instead of bending.
        .blur(lerp(
            if kind == ControlKind::Sheet { 10.0 } else { 0.0 },
            menu.blur,
        ));
    (base.mix(veil, look), w, look)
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
pub(crate) const MENU_RADIUS: f32 = super::corners::MEDIUM;

/// A menu in Abstract Waves: a translucent surface of matter over a veil of the menu's color, so its rows
/// stay readable on any window. When its control announced a morph, the surface grows out of the control
/// (see [`super::morph`]) and the rows come once it is mostly there. `highlight`: the row under the
/// pointer or the arrows, a soft pill, kept inside `cut` when the row is partly scrolled away.
pub(crate) fn menu(cx: &mut PaintCx<'_>, rect: Rect, highlight: Option<Rect>, cut: Option<Rect>) {
    let highlight = highlight.map(|h| (h, cut));
    surface(cx, ControlKind::Menu, rect, MENU_RADIUS, highlight, 1.0);
}

/// A popover in Abstract Waves: as a menu (see [`menu`]), with the popovers' tuning.
pub(crate) fn popover(cx: &mut PaintCx<'_>, rect: Rect) {
    surface(cx, ControlKind::Popover, rect, MENU_RADIUS, None, 1.0);
}

/// Where the surface is between its control and its place `to`: a menu or a popover opens where its control is; a
/// sheet comes from anywhere in the window, as a panel (see [`super::zoom`]).
fn on_its_way(kind: ControlKind, m: &super::morph::MorphFrame, to: Rect, to_radius: f32) -> (Rect, f32) {
    if kind == ControlKind::Sheet && !m.fade_only {
        super::zoom::pour(m, to, to_radius)
    } else {
        super::morph::morph_rect(m, to, to_radius)
    }
}

/// The content of a sheet travels with it, whole; the rows of a menu are where they stay, uncovered as it grows.
fn carried(kind: ControlKind, to: Rect, r: Rect) -> Option<veka_foundation::Transform2D> {
    (kind == ControlKind::Sheet && r != to).then(|| super::zoom::fit(to, r))
}

/// A surface over the window (a menu, a popover, a sheet) with corners of `to_radius`: see [`menu`]. `softer`: a factor
/// of its blur.
fn surface(
    cx: &mut PaintCx<'_>,
    kind: ControlKind,
    rect: Rect,
    to_radius: f32,
    highlight: Option<(Rect, Option<Rect>)>,
    softer: f32,
) {
    use veka_graphics::{CornerRadii, DrawCommand};
    let env = cx.env().clone();
    let time = cx.list().waves.time;
    let morph = super::morph::frame_for(cx.node, time);
    let to_radius = to_radius * tune(&env, kind).radius;
    let (r, radius, content) = match &morph {
        Some(m) => {
            let (r, radius) = on_its_way(kind, m, rect, to_radius);
            (r, radius, super::morph::content_opacity(m))
        }
        None => (rect, to_radius, 1.0),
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
    let (veil, mut w, shadow) = morph_look(&env, kind, morph.as_ref());
    w.blur *= softer;
    soft_shadow(cx.list(), r, radius, 12.0, shadow);
    cx.list().fill(shape, r, veil);
    paint_matter(cx, shape, r, &w);
    if content > 0.0 {
        cx.list().push(DrawCommand::PushClip { shape, rect: r });
        if content < 1.0 {
            cx.list().push(DrawCommand::PushLayer { opacity: content });
        }
        let travel = carried(kind, rect, r);
        if let Some(t) = travel {
            cx.list().push(DrawCommand::PushTransform(t));
        }
        let inside = cx.list().commands.len();
        if let Some((h, cut)) = highlight {
            let mut a = env.accent_for(Token::MenuAccent);
            if a.a == 0.0 {
                a = env.color(&env.accent);
            }
            // As far from the menu's corners as from its sides.
            let corner = super::corners::nested(to_radius, h.x() - rect.x(), h);
            let row = Shape::RoundedRectangle(CornerRadii::all(corner));
            if let Some(rect) = cut {
                let shape = Shape::Rectangle;
                cx.list().push(DrawCommand::PushClip { shape, rect });
            }
            hover_matter(cx, row, h, a.with_alpha(a.a * 0.24), 0.75, &tune(&env, kind));
            if cut.is_some() {
                cx.list().push(DrawCommand::PopClip);
            }
        }
        cx.paint_children();
        // Kept for the way back, when the layer is gone.
        let kept = std::rc::Rc::new(cx.list().copy_from(inside));
        cx.tree.nodes[cx.node].kept.replace(Some(kept));
        if travel.is_some() {
            cx.list().push(DrawCommand::PopTransform);
        }
        if content < 1.0 {
            cx.list().push(DrawCommand::PopLayer);
        }
        cx.list().push(DrawCommand::PopClip);
    }
    if alpha < 1.0 {
        cx.list().push(DrawCommand::PopLayer);
    }
}

/// A menu that was closed, shrinking back into its control, drawn by the control: the surface, and the rows
/// as `layer` (the menu's node) last drew them, which fade first. `m.progress` goes from 1 (the menu, at
/// `menu`) to 0 (the control).
pub(crate) fn menu_ghost(cx: &mut PaintCx<'_>, m: &super::morph::MorphFrame, layer: NodeId, menu: Rect) {
    ghost(cx, ControlKind::Menu, m, layer, menu, MENU_RADIUS, 1.0);
}

/// A popover that was closed, shrinking back into its view: see [`menu_ghost`].
pub(crate) fn popover_ghost(cx: &mut PaintCx<'_>, m: &super::morph::MorphFrame, layer: NodeId, rect: Rect) {
    ghost(cx, ControlKind::Popover, m, layer, rect, MENU_RADIUS, 1.0);
}

/// A surface that was closed (a menu, a popover, a sheet) shrinking back: see [`menu_ghost`].
fn ghost(
    cx: &mut PaintCx<'_>,
    kind: ControlKind,
    m: &super::morph::MorphFrame,
    layer: NodeId,
    menu: Rect,
    to_radius: f32,
    softer: f32,
) {
    use veka_graphics::{CornerRadii, DrawCommand};
    if m.progress <= 0.0 || menu.width() <= 0.0 {
        return;
    }
    let env = cx.env().clone();
    let to_radius = to_radius * tune(&env, kind).radius;
    let (r, radius) = on_its_way(kind, m, menu, to_radius);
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
    let (veil, mut w, _) = morph_look(&env, kind, Some(m));
    w.blur *= softer;
    cx.list().fill(shape, r, veil);
    paint_matter(cx, shape, r, &w.interactive(false));
    let content = if m.fade_only {
        1.0
    } else {
        super::morph::content_opacity(m)
    };
    let kept = cx.tree.nodes[layer].kept.borrow().clone();
    if let Some(kept) = kept.filter(|_| content > 0.0) {
        cx.list().push(DrawCommand::PushClip { shape, rect: r });
        cx.list().push(DrawCommand::PushLayer { opacity: content });
        let travel = carried(kind, menu, r);
        if let Some(t) = travel {
            cx.list().push(DrawCommand::PushTransform(t));
        }
        cx.list().append(&kept);
        if travel.is_some() {
            cx.list().push(DrawCommand::PopTransform);
        }
        cx.list().push(DrawCommand::PopLayer);
        cx.list().push(DrawCommand::PopClip);
    }
    if alpha < 1.0 {
        cx.list().push(DrawCommand::PopLayer);
    }
}

/// A tooltip's bubble in Abstract Waves (drawn by the surface, over everything): the window's color, opaque,
/// under a calm matter, so its text reads over any content.
pub(crate) fn tooltip(list: &mut veka_graphics::DrawList, env: &Environment, rect: Rect) {
    use veka_graphics::CornerRadii;
    let tu = tune(env, ControlKind::Tooltip);
    let radius = (super::corners::SMALL * tu.radius).min(rect.height() * 0.5);
    let shape = Shape::RoundedRectangle(CornerRadii::all(radius));
    soft_shadow(list, rect, radius, 6.0, 1.0);
    // However clear its matter is tuned, the text under it must not show through its own.
    let veil = env.color(&Paint::from(Token::WindowBackground));
    list.fill(shape, rect, veil.with_alpha(1.0));
    let mut w = tuned(with_accent(env, Material::panel_in(env)).interactive(false), &tu);
    // Bent, the text beside the bubble would show inside its edge.
    w.refraction = 0.0;
    super::material::push_matter(list, env, shape, rect, &w);
}

// --- Set 3: fields, tabs, scroll bars, sheets -----------------------------------------------------------

/// Two looks of one view: `children[0]` in Abstract Waves, `children[1]` in the classic look. Only the
/// look of the environment's [`crate::ControlStyle`] is laid out and painted; the other is hidden (no
/// size, no clicks). For views made of other views (a `TabView`, a `ColorPicker`'s swatches).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ByControlStyle;

impl ByControlStyle {
    fn shown(cx_env: &Environment) -> usize {
        if cx_env.waves_controls() { 0 } else { 1 }
    }
}

impl crate::primitive::Primitive for ByControlStyle {
    fn name(&self) -> &'static str {
        "ByControlStyle"
    }

    fn size_that_fits(
        &self,
        cx: &mut crate::primitive::LayoutCx<'_>,
        p: crate::primitive::Proposal,
    ) -> veka_foundation::Size {
        let i = Self::shown(cx.env());
        match cx.children().get(i) {
            Some(&c) => cx.measure(c, p),
            None => veka_foundation::Size::ZERO,
        }
    }

    fn place(&self, cx: &mut crate::primitive::LayoutCx<'_>, rect: Rect) {
        let i = Self::shown(cx.env());
        for (n, c) in cx.children().into_iter().enumerate() {
            if n == i {
                cx.measure(c, crate::primitive::Proposal::exact(rect.size));
                cx.place(c, rect);
            } else {
                // Far out of the window: what overflows a zero size takes no clicks.
                super::controls::hide(cx, c, veka_foundation::Point::new(-1.0e6, -1.0e6));
            }
        }
    }

    fn paint(&self, cx: &mut PaintCx<'_>, _rect: Rect) {
        let i = Self::shown(cx.env());
        if let Some(&c) = cx.children().get(i) {
            cx.paint_child(c);
        }
    }
}

/// A view with a look for each [`crate::ControlStyle`]: `waves` in Abstract Waves, `classic` otherwise.
pub(crate) fn by_control_style(
    waves: crate::element::Element,
    classic: crate::element::Element,
) -> crate::element::Element {
    crate::element::Element::new(ByControlStyle, vec![waves, classic])
}

/// A matter that shows what is behind as it is, but dark enough (light enough in light mode) for text on it to read:
/// flat, without waves, edge or light. Over a window of the theme it changes nothing.
fn text_limit() -> AbstractWaves {
    let mut w = AbstractWaves::default()
        .amplitude(0.0)
        .speed(0.0)
        .intensity(0.0)
        .refraction(0.0)
        .dispersion(0.0)
        .highlight(0.0)
        .magnification(0.0)
        .blur(0.0)
        .chroma(Chroma::Monochrome)
        .interactive(false);
    // The placeholder is fainter than a label.
    w.legible = 2.0;
    w.tuning.bezel_height = 0.0;
    w.tuning.edge_refraction = 0.0;
    w.tuning.edge_light = 0.0;
    w.tuning.fold_light = 0.0;
    w.tuning.shadow = 0.0;
    w.tuning.tint = 0.0;
    // The shader adds up to 0.08 of veil along the edge.
    w.tuning.veil = -0.08;
    w
}

/// The radius of a text field's corners in Abstract Waves: a one-line field is a capsule, as the controls
/// beside it; a taller one has round corners.
pub(crate) fn field_radius(env: &Environment, rect: Rect) -> f32 {
    let half = rect.height() * 0.5;
    let one_line = rect.height() <= env.control_size.height() * 1.5;
    let radius = if one_line { half } else { super::corners::SMALL };
    (radius * tune(env, ControlKind::TextField).radius).min(half)
}

/// A text field's frame in Abstract Waves. At rest a flat, soft well (no hard border: a hairline only,
/// so it stays visible on a light window). With the focus it turns into a thin pane of matter over the
/// window's color (calm, so the text stays readable) with a ring of the spectrum around it, in place of
/// the focus ring, which closes in on the field as `ring` goes from 0 to 1. `themed`: the theme's background for the field's state, if any.
pub(crate) fn field(cx: &mut PaintCx<'_>, rect: Rect, focused: bool, ring: f32, themed: Option<Color>) {
    use veka_graphics::CornerRadii;
    let env = cx.env().clone();
    let tu = tune(&env, ControlKind::TextField);
    let radius = field_radius(&env, rect);
    let shape = Shape::RoundedRectangle(CornerRadii::all(radius));
    let fill = themed.unwrap_or_else(|| based(track_fill(&env), &tu));
    // A theme's color is kept as it is. Without transparency, a matter would be one more flat tone.
    let limited = themed.is_none() && !super::material::no_transparency(&env);
    if focused {
        // Under the field's color, so that its waves look the same as on a window.
        if limited {
            paint_matter(cx, shape, rect, &text_limit());
        }
        let mut bg = env.color(&Paint::from(Token::TextFieldBackground));
        if bg.a == 0.0 {
            bg = env.color(&Paint::from(Token::Background));
        }
        // Mostly the field's color, so the text reads; the matter shows a little through it. A theme's
        // color is kept as it is.
        let bg = themed.unwrap_or(based(bg.with_alpha(bg.a * 0.85), &tu));
        cx.list().fill(shape, rect, bg);
        let w = control_matter(&env)
            .chroma(Chroma::Monochrome)
            .intensity(0.45)
            .magnification(0.0)
            .highlight(0.45)
            .interactive(false);
        // The colors come with the ring.
        let w = AbstractWaves {
            touched: ring.clamp(0.0, 1.0),
            ..w
        };
        paint_matter(cx, shape, rect, &tuned(w, &tu));
    } else {
        cx.list().fill(shape, rect, fill);
        if limited {
            paint_matter(cx, shape, rect, &text_limit());
        }
    }
    let fg = env.color(&env.foreground);
    cx.list().stroke(shape, rect, fg.with_alpha(fg.a * 0.08), 1.0);
    if focused || ring > 0.0 {
        focus_ring_at(cx, rect, radius, ring);
    }
}

/// The focus ring in Abstract Waves: a ring of the spectrum (Veka's gradient, or the app's tint) around
/// `rect`, a little out of it.
pub(crate) fn focus_ring(cx: &mut PaintCx<'_>, rect: Rect, radius: f32) {
    focus_ring_at(cx, rect, radius, 1.0);
}

/// The focus ring of a field as it comes and goes: how much it shows (0 to 1).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Ring {
    shown: f32,
    last: Option<f64>,
}

impl Ring {
    /// What to draw: at once where motion is reduced.
    pub fn shown(&self, env: &Environment, focused: bool) -> f32 {
        if env.reduces_motion() {
            f32::from(u8::from(focused))
        } else {
            self.shown
        }
    }

    /// Before the first step of a change.
    pub fn start(&mut self) {
        self.last = None;
    }

    /// One step at the time `now`; returns whether it still moves.
    pub fn step(&mut self, focused: bool, now: f64) -> bool {
        let dt = (now - self.last.unwrap_or(now - 1.0 / 60.0)).clamp(0.0, 0.1) as f32;
        self.last = Some(now);
        super::controls::approach(&mut self.shown, f32::from(u8::from(focused)), dt)
    }
}

/// [`focus_ring`] on its way: at 0 clear and wide around `rect`, at 1 in place.
fn focus_ring_at(cx: &mut PaintCx<'_>, rect: Rect, radius: f32, shown: f32) {
    use veka_graphics::CornerRadii;
    let env = cx.env().clone();
    let out = 2.5 + 5.0 * (1.0 - shown);
    let shape = Shape::RoundedRectangle(CornerRadii::all(radius + out));
    let paint = spectrum_fill(&env, 0.9 * shown.clamp(0.0, 1.0));
    cx.list().stroke(shape, grown(rect, out), paint, 2.5);
}

/// A scroll bar's thumb in Abstract Waves: a thin flat capsule; while it is dragged it turns into
/// matter, a little wider. `color`: the classic color (theme or faded text); `alpha`: the bar's fade.
pub(crate) fn scroll_thumb(cx: &mut PaintCx<'_>, thumb: Rect, color: Color, grabbed: bool, alpha: f32) {
    use veka_graphics::DrawCommand;
    if alpha < 1.0 {
        cx.list().push(DrawCommand::PushLayer { opacity: alpha });
    }
    if grabbed {
        // The spectrum under the matter: a held thumb reads on a dark window too.
        let env = cx.env().clone();
        let tu = tune(&env, ControlKind::ScrollBar);
        let r = grown(thumb, 1.5 * tu.grow);
        knob(cx, r, color, 1.0, &knob_matter(&env).magnification(0.03), &tu);
        cx.list()
            .fill(capsule(&tu, r), r, spectrum_fill(&env, (0.55 * tu.base).min(1.0)));
    } else {
        let tu = tune(&cx.env().clone(), ControlKind::ScrollBar);
        cx.list().fill(capsule(&tu, thumb), thumb, color);
    }
    if alpha < 1.0 {
        cx.list().push(DrawCommand::PopLayer);
    }
}

/// The radius of a sheet's corners in Abstract Waves.
pub(crate) const SHEET_RADIUS: f32 = super::corners::LARGE;

/// A sheet in Abstract Waves: the window dims, and the sheet, a surface of matter over the window's
/// color, grows out of the view that presented it (see [`super::morph`]); its content comes once it is
/// mostly there. `window`: the dimmed rectangle; `panel`: the sheet's; `alert`: it is an alert or a confirmation.
pub(crate) fn sheet(cx: &mut PaintCx<'_>, window: Rect, panel: Rect, alert: bool) {
    let time = cx.list().waves.time;
    let dim = super::morph::frame_for(cx.node, time).map_or(1.0, |m| m.progress.clamp(0.0, 1.0));
    cx.list()
        .fill(Shape::Rectangle, window, Color::Black.with_alpha(0.3 * dim));
    surface(
        cx,
        ControlKind::Sheet,
        panel,
        SHEET_RADIUS,
        None,
        sheet_blur(alert),
    );
}

/// How much more a sheet blurs what is behind: an alert more than another, since it opens over anything and its short
/// message must read at once, without letters behind it.
fn sheet_blur(alert: bool) -> f32 {
    if alert { 1.4 } else { 1.0 }
}

/// The body of a drop that turns into a panel: a soft shadow and a thin veil of the window's color under its matter.
pub(crate) fn drop_body(cx: &mut PaintCx<'_>, shape: Shape, r: Rect, opacity: f32) {
    let veil = cx.env().color(&Paint::from(Token::WindowBackground));
    let dense = if super::material::no_transparency(cx.env()) {
        1.0
    } else if cx.env().color_scheme == veka_colora::ColorScheme::Light {
        0.1
    } else {
        0.25
    };
    let list = cx.list();
    let radius = match shape {
        Shape::RoundedRectangle(c) => c.top_left,
        _ => super::corners::fit(f32::INFINITY, r),
    };
    soft_shadow(list, r, radius, 12.0, opacity);
    list.fill(shape, r, veil.with_alpha(veil.a * dense * opacity));
}

/// How far from its control a sheet still comes out of it, in points between their edges. Farther, crossing the
/// window would catch the eye more than what the sheet says: it fades in its place.
const SHEET_REACH: f32 = 320.0;

/// Where a sheet grows from when it comes out of `control` (its rectangle and corners), if that is a control
/// and not a large view, and the sheet opens near it.
pub(crate) fn sheet_from(control: Rect, panel: Rect) -> Option<(Rect, f32)> {
    let small = control.width() * control.height() < 0.5 * panel.width() * panel.height();
    let gap = |a: (f32, f32), b: (f32, f32)| (b.0 - a.1).max(a.0 - b.1).max(0.0);
    let away = gap((control.x(), control.max_x()), (panel.x(), panel.max_x()))
        .hypot(gap((control.y(), control.max_y()), (panel.y(), panel.max_y())));
    (small && away <= SHEET_REACH && control.width() > 0.0 && control.height() > 0.0)
        .then(|| (control, (control.height() * 0.5).min(MENU_RADIUS)))
}

/// A sheet that was closed, shrinking back into where it came from, while the window brightens again.
pub(crate) fn sheet_ghost(
    cx: &mut PaintCx<'_>,
    m: &super::morph::MorphFrame,
    layer: NodeId,
    window: Rect,
    panel: Rect,
    alert: bool,
) {
    if m.progress <= 0.0 || panel.width() <= 0.0 {
        return;
    }
    cx.list().fill(
        Shape::Rectangle,
        window,
        Color::Black.with_alpha(0.3 * m.progress.clamp(0.0, 1.0)),
    );
    ghost(
        cx,
        ControlKind::Sheet,
        m,
        layer,
        panel,
        SHEET_RADIUS,
        sheet_blur(alert),
    );
}

/// The gray of a window's buttons when the window is in the background, or of a disabled button.
pub(crate) fn window_light_off(env: &Environment) -> Color {
    match env.color_scheme {
        veka_foundation::ColorScheme::Light => Color::hex(0xD9D9DB),
        veka_foundation::ColorScheme::Dark => Color::hex(0x55555A),
    }
}

/// How much a held traffic light swells on each side, in points (before the tuning's `grow`).
pub(crate) const WINDOW_LIGHT_GROW: f32 = 2.5;

/// A window's traffic light in Abstract Waves (`WindowControls` in the macOS style): a drop of matter of
/// its color, at rest too, with a hairline rim. When the pointer is over the group the lights catch a
/// little more light (`hover` 0 to 1); the held light deepens and swells with a spring (`press` 0 to 1,
/// eased). `lit`: in its color (otherwise gray, neutral matter). A disabled light stays flat.
pub(crate) fn window_light(
    cx: &mut PaintCx<'_>,
    rect: Rect,
    color: Color,
    lit: bool,
    hover: f32,
    press: f32,
    enabled: bool,
) {
    let env = cx.env().clone();
    let tu = tune(&env, ControlKind::WindowButton);
    let r = grown(rect, WINDOW_LIGHT_GROW * press * tu.grow);
    let shape = capsule(&tu, r);
    // The rim: a light stays visible on a window of the same color.
    let rim = match env.color_scheme {
        veka_foundation::ColorScheme::Light => Color::Black.with_alpha(0.14),
        veka_foundation::ColorScheme::Dark => Color::Black.with_alpha(0.35),
    };
    cx.list()
        .fill(shape, r.inset(Insets::all(-0.5)), env.adjusted(rim));
    let color = env.adjusted(color.mix(Color::Black, 0.12 * press));
    cx.list().fill(shape, r, color);
    if !enabled {
        return;
    }
    // Small: a calm relief, a thin highlight, no lens (a bright rim would wash the color out).
    let mut w = control_matter(&env)
        .chroma(if lit { Chroma::Always } else { rest_chroma(&env) })
        .spectrum(color)
        .intensity(0.4 + 0.1 * hover + 0.3 * press)
        .magnification(0.0);
    w.highlight *= 0.35 + 0.15 * hover;
    let w = AbstractWaves {
        opacity: ((0.7 + 0.1 * hover + 0.2 * press) * tu.opacity).min(1.0),
        ..tuned(w, &tu)
    };
    paint_matter(cx, shape, r, &w);
    // The color again, through the matter: the light keeps its hue.
    cx.list().fill(shape, r, color.with_alpha(0.45));
}

/// A window's button in the Windows style, in Abstract Waves (`WindowControls`). At rest nothing but the
/// glyph; under the pointer a soft capsule (red for close); pressed, the capsule turns into matter and
/// swells. `hover`: the pointer is over this button; `press` 0 to 1, eased.
pub(crate) fn window_caption(cx: &mut PaintCx<'_>, rect: Rect, close: bool, hover: bool, press: f32) {
    let env = cx.env().clone();
    let tu = tune(&env, ControlKind::WindowButton);
    let cell = grown(rect.inset(Insets::new(4.0, 4.0, 4.0, 4.0)), 2.0 * press * tu.grow);
    let shape = capsule(&tu, cell);
    let red = env.adjusted(Color::hex(0xE81123));
    if hover || press > 0.0 {
        let base = if close {
            based(red, &tu)
        } else {
            let fg = env.color(&env.foreground);
            fg.with_alpha(fg.a * 0.08)
        };
        cx.list().fill(shape, cell, base);
    }
    if press > 0.0 {
        let w = if close {
            control_matter(&env)
                .chroma(Chroma::Always)
                .spectrum(red)
                .intensity(0.6)
        } else {
            control_matter(&env).chroma(Chroma::Always).intensity(0.6)
        };
        let w = AbstractWaves {
            opacity: press.min(1.0),
            ..tuned(w, &tu)
        };
        paint_matter(cx, shape, cell, &w);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What opens over the window lets it show through, in light and in dark, with the material's full waves, a panel's
    /// edge, and a limit that keeps its text readable.
    #[test]
    fn what_opens_over_the_window_is_clear() {
        for scheme in [veka_colora::ColorScheme::Light, veka_colora::ColorScheme::Dark] {
            let env = Environment {
                color_scheme: scheme,
                ..Environment::default()
            };
            let panel = Material::panel();
            for (kind, most) in [
                (ControlKind::Menu, 0.3),
                (ControlKind::Popover, 0.3),
                (ControlKind::Sheet, 0.6),
            ] {
                let (veil, w, _) = morph_look(&env, kind, None);
                assert!(veil.a <= most, "{kind:?} {scheme:?} {}", veil.a);
                assert!(w.refraction >= AbstractWaves::default().refraction);
                assert_eq!((w.legible, panel.legible), (1.0, 1.0));
                // Seen by what they bend: folds seen by themselves are a mess under the rows.
                assert_eq!(w.tuning.fold_light, 0.0);
                let edge = (w.tuning.edge_refraction, w.tuning.edge_light);
                if kind == ControlKind::Sheet {
                    assert_eq!(edge, (0.0, 0.0));
                } else {
                    assert_eq!(edge, (panel.tuning.edge_refraction, panel.tuning.edge_light));
                }
            }
        }
    }

    #[test]
    fn without_transparency_what_opens_over_the_window_is_solid() {
        let env = Environment {
            reduce_transparency: true,
            ..Environment::default()
        };
        for kind in [ControlKind::Menu, ControlKind::Popover, ControlKind::Sheet] {
            assert_eq!(morph_look(&env, kind, None).0.a, 1.0);
        }
    }
}

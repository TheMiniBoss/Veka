//! `ProgressView` and `Gauge`, as in SwiftUI.

use std::any::Any;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::ops::RangeInclusive;
use std::sync::Arc;

use veka_colora::{Paint, Token};
use veka_foundation::{Color, Point, Rect, Size};
use veka_graphics::{LineCap, Path, Shape, StrokeStyle};

use crate::element::Element;
use crate::env::Environment;
use crate::primitive::{EventCx, LayoutCx, PaintCx, Primitive, Proposal, TickResult};

use super::control_styles::{GaugeStyle, ProgressViewStyle};

/// The color of `token`, or of `fallback` when the theme leaves it clear.
fn token_color(env: &Environment, token: Token, fallback: Token) -> Color {
    let c = env.color(&Paint::from(token));
    if c.a == 0.0 {
        env.color(&Paint::from(fallback))
    } else {
        c
    }
}

/// The fill: the color of `.tint` when a view sets one, otherwise the control's token.
fn accent(env: &Environment, token: Token) -> Color {
    if env.accent != Paint::from(Token::ButtonAccent) {
        return env.color(&env.accent);
    }
    token_color(env, token, Token::Accent)
}

fn track(env: &Environment, token: Token) -> Color {
    let c = env.color(&Paint::from(token));
    if c.a == 0.0 {
        env.color(&Paint::from(Token::Fill))
    } else {
        c
    }
}

// --- ProgressView --------------------------------------------------------------------------------

/// A bar or a wheel that shows the progress of a task, as `ProgressView()` of SwiftUI: here, the progress
/// is unknown (a spinning wheel; it stays still when the system reduces motion).
#[allow(non_snake_case)]
pub fn ProgressView() -> Element {
    progress(None, 1.0, None)
}

/// A progress view with its label and, when known, how far it is: `value` out of `total` (as
/// `ProgressView("Copying", value: 3, total: 10)`).
#[allow(non_snake_case)]
pub fn ProgressViewWith(label: impl Into<Element>, value: Option<f64>, total: f64) -> Element {
    progress(value, total, Some(label.into()))
}

/// A progress bar without a label: `value` out of `total` (`ProgressView(value: 0.4)`).
#[allow(non_snake_case)]
pub fn ProgressViewValue(value: f64, total: f64) -> Element {
    progress(Some(value), total, None)
}

fn progress(value: Option<f64>, total: f64, label: Option<Element>) -> Element {
    Element::new(
        ProgressPrim {
            value,
            total,
            labeled: label.is_some(),
        },
        label.into_iter().collect(),
    )
}

/// The primitive of `ProgressView`.
#[derive(Clone, Debug, PartialEq)]
pub struct ProgressPrim {
    /// `None`: unknown.
    pub value: Option<f64>,
    pub total: f64,
    /// Its first child is its label.
    pub labeled: bool,
}

impl ProgressPrim {
    pub fn fraction(&self) -> Option<f32> {
        let v = self.value?;
        if self.total <= 0.0 {
            return Some(0.0);
        }
        Some((v / self.total).clamp(0.0, 1.0) as f32)
    }

    fn circular(&self, env: &Environment) -> bool {
        match env.styles.progress {
            ProgressViewStyle::Circular => true,
            ProgressViewStyle::Linear => false,
            ProgressViewStyle::Automatic => self.value.is_none(),
        }
    }
}

/// How far the wheel or the moving bar of an unknown progress has turned (in turns).
#[derive(Default)]
pub struct ProgressState {
    phase: f32,
    last: Option<f64>,
    /// A known progress as it is drawn, on its way to the value (`None`: not drawn yet).
    shown: Option<f32>,
}

const WHEEL: f32 = 20.0;
const BAR: f32 = 6.0;
const LABEL_GAP: f32 = 6.0;
const BAR_WIDTH: f32 = 160.0;

impl Primitive for ProgressPrim {
    fn local_layout(&self) -> bool {
        true
    }

    fn same_layout(&self, new: &dyn Primitive) -> bool {
        crate::primitive::same(self, new)
    }

    fn accessibility(
        &self,
        _: &dyn std::any::Any,
        _: &crate::env::Environment,
    ) -> Option<crate::access::AccessInfo> {
        let mut info = crate::access::AccessInfo::new(accesskit::Role::ProgressIndicator);
        if let Some(v) = self.value {
            info.numeric = Some((v, 0.0, self.total, 0.0));
        }
        info.leaf = true;
        Some(info)
    }

    fn name(&self) -> &'static str {
        "ProgressView"
    }

    fn create_state(&self) -> Box<dyn Any> {
        Box::<ProgressState>::default()
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        let circular = self.circular(cx.env());
        let label = if self.labeled {
            cx.children()
                .first()
                .map(|&c| cx.measure(c, Proposal::new(p.width, None)))
        } else {
            None
        };
        let gap = if label.is_some() { LABEL_GAP } else { 0.0 };
        let l = label.unwrap_or(Size::ZERO);
        if circular {
            let side = if self.value.is_some() { 28.0 } else { WHEEL };
            Size::new(l.width.max(side), side + gap + l.height)
        } else {
            let w = match p.width {
                Some(w) if w.is_finite() => w,
                _ => BAR_WIDTH.max(l.width),
            };
            Size::new(w, l.height + gap + BAR)
        }
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let circular = self.circular(cx.env());
        if self.value.is_none() && !cx.env().reduces_motion() {
            cx.request_tick();
        }
        // A new value: the bar or the ring goes there, instead of jumping.
        let to = self.fraction();
        let moves = cx.state_and_text::<ProgressState, _>(|st, _, env| match (st.shown, to) {
            (Some(from), Some(to)) if from != to && !env.reduces_motion() => {
                st.last = None;
                true
            }
            _ => {
                st.shown = to;
                false
            }
        });
        if moves {
            cx.request_tick();
        }
        if !self.labeled {
            return;
        }
        let Some(&label) = cx.children().first() else {
            return;
        };
        let s = cx.measure(label, Proposal::new(Some(rect.width()), None));
        let x = if circular {
            rect.x() + (rect.width() - s.width) * 0.5
        } else {
            rect.x()
        };
        // Under a ring, above a bar.
        let y = if circular {
            rect.max_y() - s.height
        } else {
            rect.y()
        };
        cx.place(label, Rect::new(x, y, s.width.min(rect.width()), s.height));
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        cx.paint_children();
        let env = cx.env().clone();
        let circular = self.circular(&env);
        let st = cx.state::<ProgressState>();
        let (phase, shown) = (st.phase, st.shown);
        let fraction = self.fraction().map(|f| shown.unwrap_or(f));
        let fill = accent(&env, Token::ProgressAccent);
        let back = track(&env, Token::ProgressBackground);
        if circular {
            let side = if self.value.is_some() { 28.0 } else { WHEEL };
            let c = Point::new(rect.x() + rect.width() * 0.5, rect.y() + side * 0.5);
            match fraction {
                Some(f) => {
                    let r = side * 0.5 - 2.5;
                    let style = StrokeStyle::new(4.0).cap(LineCap::Round);
                    cx.list()
                        .stroke_path(Arc::new(Path::circle(c, r)), back, style.clone());
                    if f > 0.0 {
                        let mut p = Path::new();
                        p.arc(c, r, -FRAC_PI_2, -FRAC_PI_2 + TAU * f);
                        cx.list().stroke_path(Arc::new(p), fill, style);
                    }
                }
                None => {
                    // Twelve spokes, the leading one darkest, as the system's wheel.
                    let ink = env.color(&Paint::from(Token::Foreground));
                    let lead = (phase * 12.0).floor();
                    for i in 0..12 {
                        let a = i as f32 / 12.0 * TAU - FRAC_PI_2;
                        let age = (lead - i as f32).rem_euclid(12.0);
                        let alpha = 0.85 - age / 12.0 * 0.7;
                        let (r0, r1) = (side * 0.22, side * 0.46);
                        let p = Path::line(
                            Point::new(c.x + r0 * a.cos(), c.y + r0 * a.sin()),
                            Point::new(c.x + r1 * a.cos(), c.y + r1 * a.sin()),
                        );
                        cx.list().stroke_path(
                            Arc::new(p),
                            ink.with_alpha(ink.a * alpha),
                            StrokeStyle::new(side * 0.09).cap(LineCap::Round),
                        );
                    }
                }
            }
            return;
        }
        // Right to left, the bar fills from the right.
        let mirrored = super::controls::rtl_mirror(cx, rect);
        let bar = Rect::new(rect.x(), rect.max_y() - BAR, rect.width(), BAR);
        cx.list().fill(Shape::Capsule, bar, back);
        // Abstract Waves: the spectrum, as what a slider or a switch fills, unless a theme or `.tint` says.
        let own = token_color(&env, Token::ProgressAccent, Token::Accent);
        let fill = if env.waves_controls() && own == env.color(&Paint::from(Token::Accent)) {
            super::waves_controls::spectrum_fill(&env, 1.0)
        } else {
            Paint::Solid(fill)
        };
        match fraction {
            Some(f) => {
                if f > 0.0 {
                    let w = (bar.width() * f).max(BAR);
                    cx.list()
                        .fill(Shape::Capsule, Rect::new(bar.x(), bar.y(), w, BAR), fill);
                }
            }
            None => {
                // A third of the bar that goes from one end to the other.
                let w = bar.width() / 3.0;
                let t = phase.fract();
                let x = bar.x() - w + (bar.width() + w) * t;
                let x0 = x.max(bar.x());
                let x1 = (x + w).min(bar.max_x());
                if x1 > x0 {
                    cx.list()
                        .fill(Shape::Capsule, Rect::new(x0, bar.y(), x1 - x0, BAR), fill);
                }
            }
        }
        super::controls::rtl_unmirror(cx, mirrored);
    }

    fn tick(&self, cx: &mut EventCx<'_>) -> TickResult {
        if cx.env().reduces_motion() {
            return TickResult::default();
        }
        let now = cx.now();
        let st = cx.state::<ProgressState>();
        let dt = (now - st.last.unwrap_or(now)).clamp(0.0, 0.1) as f32;
        st.last = Some(now);
        if let Some(to) = self.fraction() {
            let x = st.shown.get_or_insert(to);
            let active = super::controls::approach(x, to, dt);
            return TickResult {
                repaint: true,
                active,
                ..Default::default()
            };
        }
        // One turn a second.
        st.phase = (st.phase + dt).rem_euclid(1000.0);
        TickResult {
            repaint: true,
            active: true,
            ..Default::default()
        }
    }
}

// --- Gauge ---------------------------------------------------------------------------------------

/// A value within a range, as `Gauge(value:in:)` of SwiftUI.
#[allow(non_snake_case)]
pub fn Gauge(value: f64, range: RangeInclusive<f64>) -> Element {
    GaugeWith(value, range, None, None, None, None)
}

/// A gauge with its labels: what it measures, its current value, and its bounds.
#[allow(non_snake_case)]
pub fn GaugeWith(
    value: f64,
    range: RangeInclusive<f64>,
    label: Option<Element>,
    current_value_label: Option<Element>,
    minimum_value_label: Option<Element>,
    maximum_value_label: Option<Element>,
) -> Element {
    let slots = [
        label.is_some(),
        current_value_label.is_some(),
        minimum_value_label.is_some(),
        maximum_value_label.is_some(),
    ];
    let children = [
        label,
        current_value_label,
        minimum_value_label,
        maximum_value_label,
    ]
    .into_iter()
    .flatten()
    .collect();
    Element::new(
        GaugePrim {
            value,
            lo: *range.start(),
            hi: *range.end(),
            slots,
            bar_offset: std::cell::Cell::new(0.0),
        },
        children,
    )
}

/// The primitive of `Gauge`.
#[derive(Clone, Debug, PartialEq)]
pub struct GaugePrim {
    pub value: f64,
    pub lo: f64,
    pub hi: f64,
    /// Which labels it has, in its children's order: label, current value, minimum, maximum.
    pub slots: [bool; 4],
    /// Where `place` put the bar, from the top: `paint` draws it there.
    bar_offset: std::cell::Cell<f32>,
}

const RING: f32 = 58.0;
/// The ring of `AccessoryCircular` is open at the bottom: it runs over three quarters of a turn.
const RING_START: f32 = PI * 0.75;
const RING_SWEEP: f32 = PI * 1.5;

impl GaugePrim {
    pub fn fraction(&self) -> f32 {
        if self.hi <= self.lo {
            return 0.0;
        }
        ((self.value - self.lo) / (self.hi - self.lo)).clamp(0.0, 1.0) as f32
    }

    /// The child of slot `i` (0: label, 1: current value, 2: minimum, 3: maximum).
    fn child(&self, cx: &LayoutCx<'_>, i: usize) -> Option<crate::tree::NodeId> {
        if !self.slots[i] {
            return None;
        }
        let index = self.slots[..i].iter().filter(|s| **s).count();
        cx.children().get(index).copied()
    }
}

impl Primitive for GaugePrim {
    fn local_layout(&self) -> bool {
        true
    }

    fn same_layout(&self, new: &dyn Primitive) -> bool {
        crate::primitive::same(self, new)
    }

    fn name(&self) -> &'static str {
        "Gauge"
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        let m = |i: usize, cx: &mut LayoutCx<'_>| {
            self.child(cx, i)
                .map_or(Size::ZERO, |c| cx.measure(c, Proposal::new(None, None)))
        };
        let style = cx.env().styles.gauge;
        match style {
            GaugeStyle::LinearCapacity => {
                let (l, v, lo, hi) = (m(0, cx), m(1, cx), m(2, cx), m(3, cx));
                let top = l.height.max(v.height);
                let bottom = lo.height.max(hi.height);
                let w = match p.width {
                    Some(w) if w.is_finite() => w,
                    _ => BAR_WIDTH
                        .max(l.width + v.width + 8.0)
                        .max(lo.width + hi.width + 8.0),
                };
                let gap = |h: f32| if h > 0.0 { 4.0 } else { 0.0 };
                Size::new(w, top + gap(top) + BAR + gap(bottom) + bottom)
            }
            GaugeStyle::AccessoryCircular => {
                let l = m(0, cx);
                let gap = if l.height > 0.0 { 4.0 } else { 0.0 };
                Size::new(RING.max(l.width), RING + gap + l.height)
            }
        }
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let put = |i: usize, cx: &mut LayoutCx<'_>, at: &dyn Fn(Size) -> Point| {
            if let Some(c) = self.child(cx, i) {
                let s = cx.measure(c, Proposal::new(None, None));
                let o = at(s);
                cx.place(c, Rect::new(o.x, o.y, s.width, s.height));
            }
        };
        let style = cx.env().styles.gauge;
        match style {
            GaugeStyle::LinearCapacity => {
                let tops: Vec<_> = [0, 1].iter().filter_map(|&i| self.child(cx, i)).collect();
                let top = tops
                    .into_iter()
                    .map(|c| cx.measure(c, Proposal::new(None, None)).height)
                    .fold(0.0f32, f32::max);
                let bar_y = rect.y() + top + if top > 0.0 { 4.0 } else { 0.0 };
                self.bar_offset.set(bar_y - rect.y());
                let below = bar_y + BAR + 4.0;
                put(0, cx, &|_| Point::new(rect.x(), rect.y()));
                put(1, cx, &|s| Point::new(rect.max_x() - s.width, rect.y()));
                put(2, cx, &|_| Point::new(rect.x(), below));
                put(3, cx, &|s| Point::new(rect.max_x() - s.width, below));
            }
            GaugeStyle::AccessoryCircular => {
                let c = Point::new(rect.x() + rect.width() * 0.5, rect.y() + RING * 0.5);
                let r = RING * 0.5 - 4.0;
                let end = |a: f32| Point::new(c.x + r * a.cos(), c.y + r * a.sin());
                let (a, b) = (end(RING_START), end(RING_START + RING_SWEEP));
                put(1, cx, &|s| Point::new(c.x - s.width * 0.5, c.y - s.height * 0.5));
                put(2, cx, &|s| Point::new(a.x - s.width * 0.5, a.y));
                put(3, cx, &|s| Point::new(b.x - s.width * 0.5, b.y));
                put(0, cx, &|s| Point::new(c.x - s.width * 0.5, rect.y() + RING + 4.0));
            }
        }
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        cx.paint_children();
        let env = cx.env().clone();
        let fill = accent(&env, Token::GaugeAccent);
        let back = track(&env, Token::GaugeBackground);
        let f = self.fraction();
        let mirrored = super::controls::rtl_mirror(cx, rect);
        match env.styles.gauge {
            GaugeStyle::LinearCapacity => {
                // The bar sits under the top labels, at the offset found by `place`.
                let y = rect.y() + self.bar_offset.get();
                let bar = Rect::new(rect.x(), y, rect.width(), BAR);
                cx.list().fill(Shape::Capsule, bar, back);
                if f > 0.0 {
                    let w = (bar.width() * f).max(BAR);
                    cx.list()
                        .fill(Shape::Capsule, Rect::new(bar.x(), bar.y(), w, BAR), fill);
                }
            }
            GaugeStyle::AccessoryCircular => {
                let c = Point::new(rect.x() + rect.width() * 0.5, rect.y() + RING * 0.5);
                let r = RING * 0.5 - 4.0;
                let style = StrokeStyle::new(6.0).cap(LineCap::Round);
                let mut p = Path::new();
                p.arc(c, r, RING_START, RING_START + RING_SWEEP);
                cx.list().stroke_path(Arc::new(p), back, style.clone());
                if f > 0.0 {
                    let mut p = Path::new();
                    p.arc(c, r, RING_START, RING_START + RING_SWEEP * f);
                    cx.list().stroke_path(Arc::new(p), fill, style);
                }
            }
        }
        super::controls::rtl_unmirror(cx, mirrored);
    }
}

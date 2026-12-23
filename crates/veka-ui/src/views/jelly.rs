//! A drop of matter that moves (Abstract Waves): the motion of a slider's knob or a picker's selection,
//! modeled on Liquid Glass.
//!
//! Three springs, read frame by frame from Apple's videos:
//!
//! - **Position**: dragged, the drop sticks to the pointer; let go (or sent to a new place), it travels
//!   on a spring with a slight overshoot.
//! - **Stretch**: the drop stretches along its motion and thins across it, as much as it goes fast
//!   (saturating), keeping its area. The stretch itself is a soft spring: when the drop stops, it does not
//!   go back to round at once but overshoots into a squash (taller than wide), then wobbles to rest.
//! - **Lift**: touched, the drop swells into a lens with a little bounce; released and at rest, it sinks
//!   back flat.
//! - **Pivot**: the point the stretch and the wobble turn around. At rest it is the center; moving, it
//!   slides toward the leading side, so the drop trails behind and, once it stops, wobbles mostly on its
//!   trailing side. Reversing moves it to the other side; still, it comes back to the center.
//!
//! Everything is in points and seconds; the result is a scale on each axis around the drop's center.

/// A drop's span along its motion once deformed: `center` and `length` at rest, stretched by `scale`
/// around `pivot` (-1 the start side, 1 the end side, see [`Jelly::pivot`]). Returns the new center and
/// length: the point at the pivot stays where it is.
pub(crate) fn deform(center: f32, length: f32, scale: f32, pivot: f32) -> (f32, f32) {
    (center + pivot * 0.5 * length * (1.0 - scale), length * scale)
}

/// A spring toward a target: `x` its place, `v` its speed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Spring {
    x: f32,
    v: f32,
}

impl Spring {
    /// One step of `dt` seconds toward `target`, with a `response` (seconds, the period of the undamped
    /// spring) and a damping ratio. Semi-implicit Euler in small steps, stable at any frame rate.
    fn step(&mut self, target: f32, response: f32, damping: f32, dt: f32) {
        let w = 2.0 * std::f32::consts::PI / response.max(0.01);
        let (k, c) = (w * w, 2.0 * damping * w);
        let n = (dt / (1.0 / 480.0)).ceil().max(1.0) as usize;
        let h = dt / n as f32;
        for _ in 0..n {
            self.v += (-k * (self.x - target) - c * self.v) * h;
            self.x += self.v * h;
        }
    }

    fn settled(&self, target: f32, eps: f32) -> bool {
        (self.x - target).abs() < eps && self.v.abs() < eps * 10.0
    }
}

/// The tuning of a [`Jelly`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct JellyStyle {
    /// The travel's spring (when not dragged).
    pub response: f32,
    pub damping: f32,
    /// The most a drop stretches (`ln` of the scale along its motion: 0.25 ≈ 28 % longer, 22 % thinner).
    pub max_stretch: f32,
    /// The speed (points per second) that gives about 76 % of the most stretch.
    pub speed_ref: f32,
    /// The stretch's spring: soft and little damped, so the drop wobbles when it stops.
    pub stretch_response: f32,
    pub stretch_damping: f32,
    /// The lift's spring: a slight bounce as the lens swells.
    pub lift_response: f32,
    pub lift_damping: f32,
    /// The pivot's spring: slow to come back to the center, so the wobble after a stop keeps its side.
    pub pivot_response: f32,
}

impl JellyStyle {
    /// A slider's knob: it follows the pointer, stretches a little and wobbles when it stops.
    pub const KNOB: JellyStyle = JellyStyle {
        response: 0.32,
        damping: 0.78,
        max_stretch: 0.2,
        speed_ref: 520.0,
        stretch_response: 0.36,
        stretch_damping: 0.3,
        lift_response: 0.42,
        lift_damping: 0.55,
        pivot_response: 0.7,
    };

    /// A picker's (or a tab bar's) selection: it jumps from segment to segment, so it stretches more and
    /// overshoots on arrival.
    pub const SELECTION: JellyStyle = JellyStyle {
        response: 0.42,
        damping: 0.72,
        max_stretch: 0.26,
        speed_ref: 700.0,
        stretch_response: 0.4,
        stretch_damping: 0.32,
        lift_response: 0.42,
        lift_damping: 0.58,
        pivot_response: 0.75,
    };
}

/// A drop of matter in motion along one axis (see the module).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Jelly {
    pos: Spring,
    stretch: Spring,
    lift: Spring,
    /// -1 (the left or top side) to 1, 0 the center.
    pivot: Spring,
    /// The speed felt by the stretch, smoothed (a pointer's moves come in steps).
    speed: f32,
    placed: bool,
}

impl Jelly {
    /// Where the drop is (points).
    pub fn pos(&self) -> f32 {
        self.pos.x
    }

    /// Puts the drop at `x`, still (the first frame, or « Reduce motion »).
    pub fn place(&mut self, x: f32) {
        self.pos = Spring { x, v: 0.0 };
        self.stretch = Spring::default();
        self.pivot = Spring::default();
        self.speed = 0.0;
        self.placed = true;
    }

    pub fn placed(&self) -> bool {
        self.placed
    }

    /// How lifted the drop is: 0 flat, 1 a lens (a little more during the bounce).
    pub fn lift(&self) -> f32 {
        self.lift.x
    }

    /// Lifts it at once (« Reduce motion »).
    pub fn set_lift(&mut self, lift: f32) {
        self.lift = Spring { x: lift, v: 0.0 };
    }

    /// The scale along the motion and across it (their product is 1: the drop keeps its area).
    pub fn scale(&self) -> (f32, f32) {
        let s = self.stretch.x.clamp(-0.4, 0.5);
        (s.exp(), (-s).exp())
    }

    /// Where the stretch turns around: -1 the start side, 1 the end side, 0 the center.
    pub fn pivot(&self) -> f32 {
        self.pivot.x.clamp(-1.0, 1.0)
    }

    /// One step of `dt` seconds. `target`: where the drop goes (points); `dragged`: it sticks to `target`
    /// (the pointer) instead of traveling there; `lift`: 1 while touched or moving, 0 at rest.
    /// Returns whether it still moves.
    pub fn step(&mut self, style: &JellyStyle, target: f32, dragged: bool, lift: f32, dt: f32) -> bool {
        if !self.placed {
            self.place(target);
        }
        let dt = dt.clamp(0.0, 0.05);
        if dt <= 0.0 {
            return self.moving(target, lift);
        }
        let before = self.pos.x;
        if dragged {
            self.pos.x = target;
            self.pos.v = 0.0;
        } else {
            self.pos.step(target, style.response, style.damping, dt);
        }
        let v = (self.pos.x - before) / dt;
        // A pointer's moves come in steps: smooth over about 20 ms.
        let k = 1.0 - (-dt / 0.02).exp();
        self.speed += (v - self.speed) * k;
        let want = style.max_stretch * (self.speed.abs() / style.speed_ref.max(1.0)).tanh();
        self.stretch
            .step(want, style.stretch_response, style.stretch_damping, dt);
        self.lift.step(lift, style.lift_response, style.lift_damping, dt);
        // The pivot leads on the side the drop goes to; still, it slowly comes back to the center.
        let lead = (self.speed / style.speed_ref.max(1.0) * 2.0).tanh();
        let to = if self.speed.abs() > 20.0 { lead } else { 0.0 };
        self.pivot.step(to, style.pivot_response, 1.0, dt);
        let moving = self.moving(target, lift);
        if !moving {
            self.pos = Spring { x: target, v: 0.0 };
            self.stretch = Spring::default();
            self.lift = Spring { x: lift, v: 0.0 };
            self.pivot = Spring::default();
            self.speed = 0.0;
        }
        moving
    }

    /// Whether it is still moving toward `target` with `lift`.
    pub fn moving(&self, target: f32, lift: f32) -> bool {
        !(self.pos.settled(target, 0.05)
            && self.stretch.settled(0.0, 0.002)
            && self.lift.settled(lift, 0.002)
            && self.pivot.settled(0.0, 0.01)
            && self.speed.abs() < 1.0)
    }

    /// Whether it travels (not yet at `target`, or still fast).
    pub fn traveling(&self, target: f32) -> bool {
        (self.pos.x - target).abs() > 0.5 || self.speed.abs() > 20.0
    }
}

/// A drop of matter that is pressed (a button), modeled on Liquid Glass: pressed, it swells with a little
/// bounce; held, it stays in place but stretches toward the pointer, its far
/// side holding (the pivot, as for a moving drop) and the near side reaching out, keeping its area;
/// released, it springs back and wobbles a little through its place.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct PressDrop {
    press: Spring,
    /// The pull toward the pointer (points, a rubber band), which drives the stretch.
    ox: Spring,
    oy: Spring,
}

/// How far a held drop is pulled by a pointer `d` points away: about a third of it at first, then less and
/// less (at most about 0.35 · `reach`).
fn rubber(d: f32, reach: f32) -> f32 {
    d * 0.35 / (1.0 + d.abs() / reach.max(1.0))
}

/// How much a pressed drop stretches toward the pointer (per point of pull, relative to its size).
const PRESS_STRETCH: f32 = 0.3;

/// How far an elastic view (`AbstractWaves::elastic`) reaches toward the pointer on each axis: this many
/// points per point of pull, at most this share of its size and at most `REACH_MAX` points, so that a
/// large card stays sober. While one axis reaches further, the other thins by `REACH_THIN` of the excess.
const REACH_GAIN: f32 = 0.6;
const REACH_SHARE: f32 = 0.12;
const REACH_MAX: f32 = 12.0;
const REACH_THIN: f32 = 0.25;

/// A smooth `|o|`: no corner at 0, so the stretch eases in and out as the pointer crosses the middle.
fn smooth_abs(o: f32) -> f32 {
    (o * o + 36.0).sqrt() - 6.0
}

impl PressDrop {
    /// How pressed (0 to 1, a little more or less during the bounce).
    pub fn press(&self) -> f32 {
        self.press.x
    }

    /// Its stretch on each axis for a size `w` × `h` (1 or more), before keeping its area: see
    /// [`PressDrop::span`].
    pub fn stretch(&self, w: f32, h: f32) -> (f32, f32) {
        (
            1.0 + PRESS_STRETCH * smooth_abs(self.ox.x) / w.max(1.0),
            1.0 + PRESS_STRETCH * smooth_abs(self.oy.x) / h.max(1.0),
        )
    }

    /// The pivot of the stretch on each axis (-1 the start side, 1 the end side): the side away from the
    /// pointer, so the side near it reaches out.
    pub fn pivot(&self) -> (f32, f32) {
        // Soft around the middle: there the stretch is centered, and it shifts to the far side gradually.
        let f = |o: f32| -(o / 10.0).tanh();
        (f(self.ox.x), f(self.oy.x))
    }

    /// The drop's rectangle, from its rectangle at rest (`x`, `y` its center, `w` × `h`): stretched toward
    /// the pointer around the pivot, then evened around its center so that it
    /// keeps its area. The pivot only moves the stretch, which is nothing when the pull is: crossing the
    /// middle of the drop, the pivot flips sides without a jump.
    pub fn span(&self, x: f32, y: f32, w: f32, h: f32) -> (f32, f32, f32, f32) {
        let (sx, sy) = self.stretch(w, h);
        let (px, py) = self.pivot();
        let (cx, lw) = deform(x, w, sx, px);
        let (cy, lh) = deform(y, h, sy, py);
        let k = (sx * sy).sqrt();
        (cx, cy, lw / k, lh / k)
    }

    /// `r` deformed (see [`PressDrop::span`]).
    pub fn rect(&self, r: veka_foundation::Rect) -> veka_foundation::Rect {
        let c = r.center();
        let (x, y, w, h) = self.span(c.x, c.y, r.width(), r.height());
        veka_foundation::Rect::new(x - w * 0.5, y - h * 0.5, w, h)
    }

    /// `r` as an elastic view deforms it: the side near the pointer reaches out and the far side holds,
    /// on each axis on its own, so that a diagonal pull shows too. A button keeps its area instead
    /// ([`PressDrop::span`]), which all but cancels such a pull.
    pub fn reach(&self, r: veka_foundation::Rect) -> veka_foundation::Rect {
        let axis = |pull: f32, size: f32| {
            let most = (size * REACH_SHARE).clamp(0.001, REACH_MAX);
            most * (pull * REACH_GAIN / most).tanh()
        };
        let (ex, ey) = (axis(self.ox.x, r.width()), axis(self.oy.x, r.height()));
        let thinning = |along: f32, across: f32| REACH_THIN * (across.abs() - along.abs()).max(0.0);
        let w = r.width() + ex.abs() - thinning(ex, ey);
        let h = r.height() + ey.abs() - thinning(ey, ex);
        let c = r.center();
        veka_foundation::Rect::new(c.x + (ex - w) * 0.5, c.y + (ey - h) * 0.5, w, h)
    }

    /// The transform that takes what is drawn in `r` (a label) to the deformed rectangle, if it is not
    /// the identity.
    pub fn transform(&self, r: veka_foundation::Rect) -> Option<veka_foundation::Transform2D> {
        Self::onto(r, self.rect(r))
    }

    /// The transform that takes what is drawn in `r` to `d`, if it is not the identity.
    pub fn onto(r: veka_foundation::Rect, d: veka_foundation::Rect) -> Option<veka_foundation::Transform2D> {
        let (sx, sy) = (d.width() / r.width().max(1.0), d.height() / r.height().max(1.0));
        let (c, e) = (r.center(), d.center());
        if (sx - 1.0).abs() < 1e-4
            && (sy - 1.0).abs() < 1e-4
            && (e.x - c.x).abs() < 0.01
            && (e.y - c.y).abs() < 0.01
        {
            return None;
        }
        Some(veka_foundation::Transform2D {
            a: sx,
            b: 0.0,
            c: 0.0,
            d: sy,
            tx: e.x - sx * c.x,
            ty: e.y - sy * c.y,
        })
    }

    /// Steps it for a drop at `r` held with the pointer at `pointer` (see [`PressDrop::step`]).
    pub fn step_at(
        &mut self,
        held: bool,
        pointer: veka_foundation::Point,
        r: veka_foundation::Rect,
        dt: f32,
    ) -> bool {
        let c = r.center();
        self.step(
            held,
            (pointer.x - c.x, pointer.y - c.y),
            (r.width(), r.height()),
            dt,
        )
    }

    /// One step of `dt` seconds. `held`: pressed (even if the pointer left); `pull`: the pointer from the
    /// drop's center while held; `size`: its size, for how far it may stretch. Returns whether it moves.
    pub fn step(&mut self, held: bool, pull: (f32, f32), size: (f32, f32), dt: f32) -> bool {
        let dt = dt.clamp(0.0, 0.05);
        let (tx, ty) = if held {
            (rubber(pull.0, size.0), rubber(pull.1, size.1))
        } else {
            (0.0, 0.0)
        };
        let p = if held { 1.0 } else { 0.0 };
        // In quickly with a little bounce, out softer with a visible one.
        let (r, z) = if held { (0.28, 0.6) } else { (0.45, 0.42) };
        self.press.step(p, r, z, dt);
        self.ox.step(tx, 0.4, 0.5, dt);
        self.oy.step(ty, 0.4, 0.5, dt);
        let moving =
            !(self.press.settled(p, 0.002) && self.ox.settled(tx, 0.05) && self.oy.settled(ty, 0.05));
        if !moving && !held {
            *self = PressDrop::default();
        }
        moving
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    #[test]
    fn a_dragged_drop_stretches_with_its_speed_and_keeps_its_area() {
        let s = JellyStyle::KNOB;
        let mut j = Jelly::default();
        j.step(&s, 0.0, true, 1.0, DT);
        let mut slow = Jelly::default();
        slow.step(&s, 0.0, true, 1.0, DT);
        for i in 1..=20 {
            j.step(&s, i as f32 * 12.0, true, 1.0, DT); // 720 pt/s
            slow.step(&s, i as f32 * 2.0, true, 1.0, DT); // 120 pt/s
        }
        let (sx, sy) = j.scale();
        assert!(sx > 1.12 && sy < 0.9, "{sx} {sy}");
        assert!((sx * sy - 1.0).abs() < 1e-4);
        assert!(slow.scale().0 < sx && slow.scale().0 > 1.0);
        assert!(sx < (s.max_stretch + 0.05).exp());
        assert_eq!(j.pos(), 240.0, "dragged, it sticks to the pointer");
    }

    #[test]
    fn a_drop_that_stops_squashes_then_wobbles_to_rest() {
        let s = JellyStyle::KNOB;
        let mut j = Jelly::default();
        for i in 0..=20 {
            j.step(&s, i as f32 * 12.0, true, 1.0, DT);
        }
        let mut least = f32::MAX;
        let mut frames = 0;
        while j.step(&s, 240.0, true, 1.0, DT) {
            least = least.min(j.scale().0);
            frames += 1;
            assert!(frames < 300, "it comes to rest");
        }
        assert!(least < 0.97, "a squash after the stop: {least}");
        assert_eq!(j.scale(), (1.0, 1.0));
        assert!(frames > 10, "not at once: {frames}");
    }

    #[test]
    fn a_drop_sent_away_travels_overshoots_and_lands() {
        let s = JellyStyle::SELECTION;
        let mut j = Jelly::default();
        j.place(0.0);
        let mut most = 0.0f32;
        let mut stretched = 1.0f32;
        let mut frames = 0;
        while j.step(&s, 100.0, false, 1.0, DT) {
            most = most.max(j.pos());
            stretched = stretched.max(j.scale().0);
            frames += 1;
            assert!(frames < 300);
        }
        assert!(most > 100.5, "a slight overshoot: {most}");
        assert!(stretched > 1.1, "stretched on the way: {stretched}");
        assert_eq!(j.pos(), 100.0);
    }

    #[test]
    fn the_pivot_follows_the_direction_and_comes_back_to_the_center() {
        let s = JellyStyle::KNOB;
        let mut j = Jelly::default();
        for i in 0..=20 {
            j.step(&s, i as f32 * 12.0, true, 1.0, DT);
        }
        assert!(
            j.pivot() > 0.5,
            "moving right, the pivot leads on the right: {}",
            j.pivot()
        );
        // Stretched, the drop trails behind: its center is left of the pointer.
        let (c, len) = deform(240.0, 40.0, j.scale().0, j.pivot());
        assert!(len > 40.0 && c < 240.0 && c + len * 0.5 > 255.0, "{c} {len}");
        for i in 1..=20 {
            j.step(&s, 240.0 - i as f32 * 12.0, true, 1.0, DT);
        }
        assert!(j.pivot() < -0.3, "back to the left: {}", j.pivot());
        while j.step(&s, 0.0, true, 1.0, DT) {}
        assert_eq!(j.pivot(), 0.0);
    }

    #[test]
    fn a_held_button_stays_almost_in_place_and_reaches_toward_the_pointer() {
        let mut d = PressDrop::default();
        for _ in 0..90 {
            d.step(true, (120.0, 0.0), (80.0, 30.0), DT);
        }
        let (cx, cy, w, h) = d.span(0.0, 0.0, 80.0, 30.0);
        assert!(
            w > 81.0 && w < 84.0 && h < 30.0 && (w * h - 2400.0).abs() < 1.0,
            "{w} {h}"
        );
        // Its left side about holds, the right one reaches out toward the pointer.
        assert!(d.pivot().0 < -0.8);
        assert!(
            (cx - w * 0.5 + 40.0).abs() < 4.0 && cx + w * 0.5 > 41.0 && cy == 0.0,
            "{cx} {w}"
        );
        assert!(d.press() > 0.98);
        let mut flipped = false;
        let mut n = 0;
        while d.step(false, (0.0, 0.0), (80.0, 30.0), DT) {
            flipped |= d.pivot().0 > 0.2;
            n += 1;
            assert!(n < 400);
        }
        assert!(flipped, "released, it wobbles through its place");
        assert_eq!(d.stretch(80.0, 30.0), (1.0, 1.0));
    }

    #[test]
    fn a_held_button_does_not_jump_when_the_pointer_crosses_its_middle() {
        // Far below, the pointer goes from the left half to the right half: the rectangle moves smoothly.
        let mut d = PressDrop::default();
        for _ in 0..60 {
            d.step(true, (-30.0, 150.0), (80.0, 30.0), DT);
        }
        let mut last = d.span(0.0, 0.0, 80.0, 30.0);
        for i in 0..=60 {
            d.step(true, (-30.0 + i as f32, 150.0), (80.0, 30.0), DT);
            let now = d.span(0.0, 0.0, 80.0, 30.0);
            let left = |r: (f32, f32, f32, f32)| r.0 - r.2 * 0.5;
            let right = |r: (f32, f32, f32, f32)| r.0 + r.2 * 0.5;
            assert!((left(now) - left(last)).abs() < 0.5 && (right(now) - right(last)).abs() < 0.5);
            last = now;
        }
    }

    #[test]
    fn the_lift_bounces_a_little() {
        let s = JellyStyle::KNOB;
        let mut j = Jelly::default();
        j.place(0.0);
        let mut most = 0.0f32;
        while j.step(&s, 0.0, true, 1.0, DT) {
            most = most.max(j.lift());
        }
        assert!(most > 1.02 && most < 1.25, "{most}");
        assert_eq!(j.lift(), 1.0);
    }
}

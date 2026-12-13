//! The morph of Abstract Waves: a control and what it presents (a menu, a popover…) share one surface of
//! matter. When it opens, the surface leaves the control with its exact shape (a capsule) and grows with a
//! spring into the menu's rounded rectangle; its content fades in once the surface is mostly there. When it
//! closes, the menu shrinks back into the control. With « Reduce motion », the surface does not travel:
//! the menu fades in and out in place.
//!
//! The control drives a [`Morph`] (its progress, a spring) and, while the layer is open, tells it each frame
//! where it comes from with [`announce`]; the layer reads it with [`frame_for`] when it paints. Once closed,
//! the layer is gone at once (it takes no more clicks) and the control draws the surface shrinking back
//! into itself.

use std::cell::RefCell;
use std::collections::HashMap;

use veka_foundation::Rect;

use crate::tree::NodeId;

/// The spring of a morph: Anima's `.snappy` (response 0.4 s, a slight bounce), as Apple's menus.
const RESPONSE: f32 = 0.4;
pub(crate) const DAMPING: f32 = 0.82;

/// The progress of a morph, from 0 (the control) to 1 (the presented layer), driven by a spring.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Morph {
    /// Where it is (it can go a little beyond 1 with the bounce) and how fast it moves.
    pub progress: f32,
    velocity: f32,
    target: f32,
    last: Option<f64>,
}

impl Morph {
    /// Toward open (`true`) or closed. Returns whether it has to move.
    pub fn set_open(&mut self, open: bool) -> bool {
        let t = if open { 1.0 } else { 0.0 };
        if self.target == t && (self.progress - t).abs() < 1e-3 {
            return false;
        }
        self.target = t;
        self.last = None;
        true
    }

    /// Still on screen: open, or closing.
    pub fn visible(&self) -> bool {
        self.target > 0.5 || self.progress > 0.002
    }

    pub fn moving(&self) -> bool {
        (self.progress - self.target).abs() > 0.002 || self.velocity.abs() > 0.01
    }

    /// One step of the spring at `now` (seconds). Returns whether it still moves.
    #[cfg(test)]
    pub fn step(&mut self, now: f64) -> bool {
        self.step_with(now, 1.0, DAMPING)
    }

    /// One step with the spring of a control's tuning (see [`crate::ControlTuning`]): a response
    /// `response` times Veka's and a damping ratio `damping`.
    pub(crate) fn step_with(&mut self, now: f64, response: f32, damping: f32) -> bool {
        let response = RESPONSE * response.max(0.05);
        let dt = (now - self.last.unwrap_or(now - 1.0 / 60.0)).clamp(0.0, 0.05) as f32;
        self.last = Some(now);
        let k = (2.0 * std::f32::consts::PI / response).powi(2);
        let c = 4.0 * std::f32::consts::PI * damping / response;
        // Semi-implicit Euler, in small steps for stability.
        let n = (dt / (1.0 / 240.0)).ceil().max(1.0) as usize;
        let h = dt / n as f32;
        for _ in 0..n {
            let a = -k * (self.progress - self.target) - c * self.velocity;
            self.velocity += a * h;
            self.progress += self.velocity * h;
        }
        if !self.moving() {
            self.progress = self.target;
            self.velocity = 0.0;
            return false;
        }
        true
    }
}

/// What a presented layer needs to morph from its control, for one frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MorphFrame {
    /// The control's rectangle (window points) and the radius of its corners.
    pub from: Rect,
    pub from_radius: f32,
    /// The spring's progress (0 the control, 1 the layer; a little beyond 1 in the bounce).
    pub progress: f32,
    /// « Reduce motion »: the layer stays in place and only fades.
    pub fade_only: bool,
    /// Field time of the frame it was announced in: a layer only uses an announcement of its own frame.
    time: f32,
}

impl MorphFrame {
    /// A morph from `from` at `progress`, for a control drawing it itself (a menu closing).
    pub fn new(from: Rect, from_radius: f32, progress: f32, fade_only: bool) -> Self {
        MorphFrame {
            from,
            from_radius,
            progress,
            fade_only,
            time: 0.0,
        }
    }
}

thread_local! {
    static FRAMES: RefCell<HashMap<NodeId, MorphFrame>> = RefCell::new(HashMap::new());
}

/// Tells the layer `layer` where it morphs from in this frame (`time`: the draw list's field time).
pub(crate) fn announce(
    layer: NodeId,
    from: Rect,
    from_radius: f32,
    progress: f32,
    fade_only: bool,
    time: f32,
) {
    FRAMES.with(|f| {
        f.borrow_mut().insert(
            layer,
            MorphFrame {
                from,
                from_radius,
                progress,
                fade_only,
                time,
            },
        );
    });
}

/// The morph of `layer` in this frame, if its control announced one.
pub(crate) fn frame_for(layer: NodeId, time: f32) -> Option<MorphFrame> {
    FRAMES.with(|f| f.borrow().get(&layer).copied().filter(|m| m.time == time))
}

/// The geometry of the shared surface at progress `p`: from the control to `to` (radius `to_radius`).
pub fn morph_rect(m: &MorphFrame, to: Rect, to_radius: f32) -> (Rect, f32) {
    if m.fade_only {
        return (to, to_radius);
    }
    let p = m.progress.max(0.0);
    // As a drop of Liquid Glass, the two axes do not grow together: the one that grows less leads (the
    // capsule first widens), the one that grows more follows (then it pours down into the menu). Closing,
    // the long axis goes back first. Beyond 1 (the bounce) both overshoot alike.
    let grow_x = to.width() / m.from.width().max(1.0);
    let grow_y = to.height() / m.from.height().max(1.0);
    let lead = |p: f32| if p < 1.0 { 1.0 - (1.0 - p).powf(1.7) } else { p };
    let lag = |p: f32| if p < 1.0 { p.powf(1.5) } else { p };
    let (px, py) = if grow_y >= grow_x {
        (lead(p), lag(p))
    } else {
        (lag(p), lead(p))
    };
    let lx = |a: f32, b: f32| a + (b - a) * px;
    let ly = |a: f32, b: f32| a + (b - a) * py;
    // The bounce only grows the far edges a little (beyond 1), never past the control's side.
    let r = Rect::new(
        lx(m.from.x(), to.x()),
        ly(m.from.y(), to.y()),
        lx(m.from.width(), to.width()).max(0.0),
        ly(m.from.height(), to.height()).max(0.0),
    );
    let radius = (m.from_radius + (to_radius - m.from_radius) * p)
        .min(r.height() * 0.5)
        .min(r.width() * 0.5)
        .max(0.0);
    (r, radius)
}

/// How visible the layer's content is at progress `p`: it comes once the surface is mostly there, and
/// leaves first when it closes.
pub fn content_opacity(m: &MorphFrame) -> f32 {
    if m.fade_only {
        return m.progress.clamp(0.0, 1.0);
    }
    // The surface reveals the rows as it grows over them (they are clipped to it), so they can come early.
    ((m.progress - 0.3) / 0.45).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_spring_opens_with_a_slight_bounce_then_rests() {
        let mut m = Morph::default();
        assert!(m.set_open(true));
        let mut t = 0.0;
        let mut peak: f32 = 0.0;
        let mut steps = 0;
        while m.step(t) {
            t += 1.0 / 60.0;
            peak = peak.max(m.progress);
            steps += 1;
            assert!(steps < 120, "rests within two seconds");
        }
        assert_eq!(m.progress, 1.0);
        assert!(peak > 1.0 && peak < 1.08, "{peak}");
        assert!(m.visible());
        m.set_open(false);
        while m.step(t) {
            t += 1.0 / 60.0;
        }
        assert!(!m.visible());
    }

    #[test]
    fn the_surface_goes_from_the_control_to_the_layer() {
        let m = MorphFrame {
            from: Rect::new(10.0, 10.0, 80.0, 24.0),
            from_radius: 12.0,
            progress: 0.0,
            fade_only: false,
            time: 0.0,
        };
        let to = Rect::new(10.0, 10.0, 160.0, 200.0);
        assert_eq!(morph_rect(&m, to, 12.0).0, m.from);
        assert_eq!(content_opacity(&m), 0.0);
        let end = MorphFrame { progress: 1.0, ..m };
        assert_eq!(morph_rect(&end, to, 12.0), (to, 12.0));
        assert_eq!(content_opacity(&end), 1.0);
        let fade = MorphFrame {
            fade_only: true,
            progress: 0.5,
            ..m
        };
        assert_eq!(morph_rect(&fade, to, 12.0).0, to);
        assert_eq!(content_opacity(&fade), 0.5);
        // Halfway, the capsule has mostly widened, the menu has not yet poured down as much.
        let half = MorphFrame { progress: 0.5, ..m };
        let r = morph_rect(&half, to, 12.0).0;
        let fx = (r.width() - 80.0) / 80.0;
        let fy = (r.height() - 24.0) / 176.0;
        assert!(fx > 0.6 && fy < 0.4, "{fx} {fy}");
    }
}

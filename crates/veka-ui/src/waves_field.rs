//! The wave field shared by the materials of a window (Abstract Waves): its clock, the dent of a press and
//! the pulse that spreads from it. The renderer reads it in [`veka_graphics::WaveField`]; only its values
//! change from frame to frame, the tree is not repainted.

use veka_foundation::Point;
use veka_graphics::WaveField;

/// The prototype's easing constant for pressure (1 − e^(−8t)).
const EASE: f64 = 8.0;
/// A pulse is invisible after this age (it decays as e^(−1.95t) at the slowest, the prototype's decay).
const PULSE_LIFE: f64 = 4.0;
/// The most the waves move from one frame to the next, in seconds.
const LONGEST_FLOW: f64 = 0.1;
/// Past this wait between two frames, in seconds, the window was not drawn: the waves stood still.
const AWAY: f64 = 0.5;

#[derive(Debug, Default)]
pub(crate) struct FieldDriver {
    epoch: Option<f64>,
    last: Option<f64>,
    pressed: bool,
    pressure: f32,
    pulse_start: Option<f64>,
    origin: Option<Point>,
    previous: Option<Point>,
}

impl FieldDriver {
    /// A press at `p`: the field dents under the pointer and a pulse starts there. A surface holding the
    /// press takes its focus color.
    pub fn press(&mut self, p: Point, now: f64) {
        self.pressed = true;
        self.previous = self.origin;
        self.origin = Some(p);
        self.pulse_start = Some(now);
    }

    pub fn release(&mut self) {
        self.pressed = false;
    }

    /// Still moving after the last frame (pressure easing, pulse alive).
    pub fn active(&self, now: f64) -> bool {
        self.pressed || self.pressure > 0.002 || self.pulse_start.is_some_and(|s| now - s < PULSE_LIFE)
    }

    /// Brings `field` to `now`. Waves that did not move since the last frame start again from where they stopped, and
    /// so do those of a window that was not drawn for a while (hidden, behind another one).
    pub fn update(&mut self, field: &mut WaveField, now: f64, reduce_motion: bool) {
        let epoch = *self.epoch.get_or_insert(now);
        let dt = (now - self.last.unwrap_or(now)).clamp(0.0, 0.1);
        let elapsed = (now - self.last.unwrap_or(now)).max(0.0);
        let flowed = if (field.flowing || field.animated) && elapsed < AWAY {
            elapsed.min(LONGEST_FLOW)
        } else {
            0.0
        };
        field.paused += (elapsed - flowed) as f32;
        self.last = Some(now);
        let target = if self.pressed && !reduce_motion { 1.0 } else { 0.0 };
        let k = if reduce_motion {
            1.0
        } else {
            1.0 - (-dt * EASE).exp()
        };
        self.pressure += ((target - self.pressure as f64) * k) as f32;
        field.time = (now - epoch) as f32;
        field.pressure = self.pressure;
        let far = Point::new(-1e5, -1e5);
        field.pulse_origin = self.origin.unwrap_or(far);
        field.previous_origin = self.previous.unwrap_or(far);
        // Reduced motion: no ring, but the focus color still follows the press (instantly).
        field.pulse_age = match self.pulse_start {
            Some(s) if !reduce_motion => (now - s) as f32,
            Some(_) => 10.0,
            None => 10.0,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_dents_the_field_and_starts_a_pulse_that_fades() {
        let mut d = FieldDriver::default();
        let mut f = WaveField::default();
        d.update(&mut f, 1.0, false);
        assert_eq!(f.time, 0.0);
        assert_eq!(f.pressure, 0.0);
        assert!(!d.active(1.0));

        d.press(Point::new(40.0, 50.0), 1.0);
        for k in 1..=30 {
            d.update(&mut f, 1.0 + k as f64 / 60.0, false);
        }
        assert!(f.pressure > 0.95, "{}", f.pressure);
        assert_eq!(f.pulse_origin, Point::new(40.0, 50.0));
        assert!((f.pulse_age - 0.5).abs() < 1e-4);
        assert!((f.time - 0.5).abs() < 1e-4);

        d.release();
        for k in 31..=90 {
            d.update(&mut f, 1.0 + k as f64 / 60.0, false);
        }
        assert!(f.pressure < 0.001, "{}", f.pressure);
        assert!(d.active(2.5), "the pulse is still visible");
        assert!(!d.active(5.5));

        // A second press remembers the first one, for the focus color to move between them.
        d.press(Point::new(7.0, 8.0), 6.0);
        d.update(&mut f, 6.0, false);
        assert_eq!(f.previous_origin, Point::new(40.0, 50.0));
        assert_eq!(f.pulse_origin, Point::new(7.0, 8.0));
    }

    #[test]
    fn reduced_motion_has_no_dent_and_no_ring() {
        let mut d = FieldDriver::default();
        let mut f = WaveField::default();
        d.press(Point::new(1.0, 2.0), 0.0);
        d.update(&mut f, 0.1, true);
        assert_eq!(f.pressure, 0.0);
        assert_eq!(f.pulse_age, 10.0);
        assert_eq!(f.pulse_origin, Point::new(1.0, 2.0));
    }
}

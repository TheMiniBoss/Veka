//! Timelines: tracks with keyframes and named events, for animations written ahead. A view reads the value of
//! its tracks during playback (see `TimelineState` in veka-ui), which can drive any property or change a
//! state at a given moment.

use crate::animation::Curve;
use crate::curve::ease;

/// A keyframe: a value at a moment (seconds); `curve` eases the segment that starts here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Keyframe {
    pub time: f32,
    pub value: f32,
    pub curve: Curve,
}

impl Keyframe {
    pub fn new(time: f32, value: f32) -> Self {
        Self {
            time,
            value,
            curve: Curve::EaseInOut,
        }
    }

    pub fn curve(mut self, curve: Curve) -> Self {
        self.curve = curve;
        self
    }
}

/// A named track, its keyframes sorted by time.
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub name: String,
    pub keys: Vec<Keyframe>,
}

impl Track {
    /// The value at `t` (before the first key: its value; after the last one: its own).
    pub fn evaluate(&self, t: f32) -> f32 {
        let Some(first) = self.keys.first() else {
            return 0.0;
        };
        if t <= first.time {
            return first.value;
        }
        for w in self.keys.windows(2) {
            let (a, b) = (&w[0], &w[1]);
            if t <= b.time {
                let span = b.time - a.time;
                if span <= 1e-6 {
                    return b.value;
                }
                let p = ease(&a.curve, ((t - a.time) / span) as f64) as f32;
                return a.value + (b.value - a.value) * p;
            }
        }
        self.keys.last().map_or(0.0, |k| k.value)
    }
}

/// A named event at a moment.
#[derive(Clone, Debug, PartialEq)]
pub struct TimelineEvent {
    pub time: f32,
    pub name: String,
}

/// Tracks and events.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Timeline {
    pub tracks: Vec<Track>,
    pub events: Vec<TimelineEvent>,
    /// Seconds; 0 = up to the last key or the last event.
    pub length: f32,
    pub looping: bool,
    pub speed: f32,
}

impl Timeline {
    pub fn new() -> Self {
        Self {
            speed: 1.0,
            ..Default::default()
        }
    }

    /// Adds a track (the keys are sorted).
    pub fn track(mut self, name: impl Into<String>, keys: impl IntoIterator<Item = Keyframe>) -> Self {
        let mut keys: Vec<Keyframe> = keys.into_iter().collect();
        keys.sort_by(|a, b| a.time.total_cmp(&b.time));
        self.tracks.push(Track {
            name: name.into(),
            keys,
        });
        self
    }

    pub fn event(mut self, time: f32, name: impl Into<String>) -> Self {
        self.events.push(TimelineEvent {
            time,
            name: name.into(),
        });
        self.events.sort_by(|a, b| a.time.total_cmp(&b.time));
        self
    }

    pub fn length(mut self, seconds: f32) -> Self {
        self.length = seconds.max(0.0);
        self
    }

    pub fn looping(mut self, looping: bool) -> Self {
        self.looping = looping;
        self
    }

    pub fn speed(mut self, speed: f32) -> Self {
        self.speed = speed.max(0.01);
        self
    }

    /// The duration: `length`, or the last key or the last event.
    pub fn duration(&self) -> f32 {
        if self.length > 0.0 {
            return self.length;
        }
        let keys = self.tracks.iter().filter_map(|t| t.keys.last()).map(|k| k.time);
        let events = self.events.iter().map(|e| e.time);
        keys.chain(events).fold(0.0, f32::max)
    }

    /// The value of a track at `t` (0 if it does not exist).
    pub fn value(&self, track: &str, t: f32) -> f32 {
        self.tracks
            .iter()
            .find(|tr| tr.name == track)
            .map_or(0.0, |tr| tr.evaluate(t))
    }

    /// The events crossed going from `from` to `to` (either way; `from` excluded, `to` included).
    pub fn crossed(&self, from: f32, to: f32) -> Vec<&str> {
        let (lo, hi) = if from <= to { (from, to) } else { (to, from) };
        let mut out: Vec<&TimelineEvent> = self
            .events
            .iter()
            .filter(|e| {
                if from <= to {
                    e.time > lo && e.time <= hi
                } else {
                    e.time >= lo && e.time < hi
                }
            })
            .collect();
        if from > to {
            out.reverse();
        }
        out.into_iter().map(|e| e.name.as_str()).collect()
    }
}

/// The playback of a timeline: time, direction, running or not. Moves forward with
/// [`advance`](Self::advance).
#[derive(Clone, Debug, PartialEq)]
pub struct Playback {
    pub timeline: Timeline,
    pub time: f32,
    pub playing: bool,
    /// 1 forward, -1 backwards.
    pub direction: f32,
}

impl Playback {
    pub fn new(timeline: Timeline) -> Self {
        Self {
            timeline,
            time: 0.0,
            playing: false,
            direction: 1.0,
        }
    }

    pub fn value(&self, track: &str) -> f32 {
        self.timeline.value(track, self.time)
    }

    /// Moves forward by `dt` seconds; returns the events crossed. Stops at the end (unless it loops).
    pub fn advance(&mut self, dt: f32) -> Vec<String> {
        if !self.playing || dt <= 0.0 {
            return Vec::new();
        }
        let len = self.timeline.duration();
        let mut events = Vec::new();
        let mut from = self.time;
        let mut to = self.time + dt * self.timeline.speed * self.direction;
        loop {
            let end = if self.direction > 0.0 { len } else { 0.0 };
            let past = if self.direction > 0.0 {
                to >= end
            } else {
                to <= end
            };
            if !past || len <= 0.0 {
                events.extend(self.timeline.crossed(from, to).into_iter().map(String::from));
                self.time = to.clamp(0.0, len.max(0.0));
                break;
            }
            events.extend(self.timeline.crossed(from, end).into_iter().map(String::from));
            if !self.timeline.looping {
                self.time = end;
                self.playing = false;
                break;
            }
            // Loop: starts again from the beginning (or from the end, backwards). A large jump (the app was
            // asleep…) does not replay each missed round: one at most.
            let rest = (to - end) % len;
            from = if self.direction > 0.0 { 0.0 } else { len };
            to = from + rest;
            // An event at 0 (or at the end) plays again each round.
            if let Some(e) = self.timeline.events.iter().find(|e| e.time == from) {
                events.push(e.name.clone());
            }
        }
        events
    }

    pub fn play(&mut self) {
        let len = self.timeline.duration();
        // Started again at the end: starts from the beginning.
        if self.direction > 0.0 && self.time >= len {
            self.time = 0.0;
        } else if self.direction < 0.0 && self.time <= 0.0 {
            self.time = len;
        }
        self.playing = true;
    }

    pub fn pause(&mut self) {
        self.playing = false;
    }

    /// Pauses and goes back to the beginning.
    pub fn stop(&mut self) {
        self.playing = false;
        self.time = 0.0;
        self.direction = 1.0;
    }

    pub fn seek(&mut self, time: f32) {
        self.time = time.clamp(0.0, self.timeline.duration());
    }

    /// Goes the other way from the present moment.
    pub fn reverse(&mut self) {
        self.direction = -self.direction;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tl() -> Timeline {
        Timeline::new()
            .track(
                "x",
                [
                    Keyframe::new(0.0, 0.0).curve(Curve::Linear),
                    Keyframe::new(1.0, 100.0),
                    Keyframe::new(2.0, 50.0),
                ],
            )
            .event(0.5, "milieu")
            .event(2.0, "fin")
    }

    #[test]
    fn pistes() {
        let t = tl();
        assert_eq!(t.duration(), 2.0);
        assert_eq!(t.value("x", -1.0), 0.0);
        assert_eq!(t.value("x", 0.25), 25.0);
        assert_eq!(t.value("x", 1.5), 75.0, "ease in-out à mi-segment");
        assert_eq!(t.value("x", 3.0), 50.0);
        assert_eq!(t.value("y", 1.0), 0.0);
    }

    #[test]
    fn lecture_evenements_boucle_retour() {
        let mut p = Playback::new(tl());
        assert!(p.advance(1.0).is_empty(), "pas en lecture");
        p.play();
        assert_eq!(p.advance(0.6), ["milieu"]);
        assert_eq!(p.advance(2.0), ["fin"]);
        assert!(!p.playing && p.time == 2.0);
        p.reverse();
        p.play();
        assert_eq!(p.advance(1.6), ["milieu"]);
        assert!((p.time - 0.4).abs() < 1e-5);

        let mut p = Playback::new(tl().looping(true));
        p.play();
        // Two rounds at once: the missed round is not replayed.
        let ev = p.advance(4.6);
        assert_eq!(ev, ["milieu", "fin", "milieu"]);
        assert!(p.playing && (p.time - 0.6).abs() < 1e-4);
    }
}

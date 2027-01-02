//! Timelines in a view: [`TimelineState`] keeps a [`Playback`] as a state; during playback, the surface moves
//! it forward at each frame and evaluates the view again, which reads the value of its tracks with
//! [`TimelineState::value`].
//!
//! ```
//! # use veka_ui::prelude::*;
//! fn pulsation() -> impl View {
//!     let tl = TimelineState::playing(
//!         Timeline::new()
//!             .track("échelle", [Keyframe::new(0.0, 1.0), Keyframe::new(0.4, 1.3), Keyframe::new(0.8, 1.0)])
//!             .looping(true),
//!     );
//!     Circle().frame(20, 20).scale_effect(tl.value("échelle"))
//! }
//! ```

use std::cell::RefCell;
use std::rc::Rc;

use veka_anima::{Playback, Timeline};

use crate::state::State;

type Handler = Rc<RefCell<dyn FnMut(&str)>>;

#[doc(hidden)]
pub struct TimelineSlot {
    playback: Playback,
    on_event: Option<Handler>,
}

struct Entry {
    surface: u32,
    state: State<TimelineSlot>,
    /// The time at which the timeline last moved forward (none: it was just started).
    last: Option<f64>,
}

thread_local! {
    static PLAYING: RefCell<Vec<Entry>> = const { RefCell::new(Vec::new()) };
}

/// A timeline read by a view. A `Copy` handle, as [`State`]: to create while the view is evaluated, always in
/// the same order.
#[derive(Clone, Copy, Debug)]
pub struct TimelineState {
    state: State<TimelineSlot>,
}

impl std::fmt::Debug for TimelineSlot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.playback.fmt(f)
    }
}

impl TimelineState {
    /// Creates the timeline, paused at the start (the first time; `timeline` is ignored afterwards).
    pub fn new(timeline: Timeline) -> Self {
        Self::create(timeline, false)
    }

    /// As [`new`](Self::new), started as soon as it is created.
    pub fn playing(timeline: Timeline) -> Self {
        Self::create(timeline, true)
    }

    fn create(timeline: Timeline, autoplay: bool) -> Self {
        let mut created = false;
        let state = State::new_with(|| {
            created = true;
            let mut playback = Playback::new(timeline);
            if autoplay {
                playback.play();
            }
            TimelineSlot {
                playback,
                on_event: None,
            }
        });
        let t = Self { state };
        if created && autoplay {
            t.register();
        }
        t
    }

    /// The value of a track at the present moment (0 if it does not exist).
    pub fn value(&self, track: &str) -> f32 {
        self.state.with(|s| s.playback.value(track))
    }

    /// The present moment, in seconds.
    pub fn time(&self) -> f32 {
        self.state.with(|s| s.playback.time)
    }

    pub fn duration(&self) -> f32 {
        self.state.with(|s| s.playback.timeline.duration())
    }

    pub fn is_playing(&self) -> bool {
        self.state.with(|s| s.playback.playing)
    }

    /// True if the playback goes towards the start.
    pub fn is_reversed(&self) -> bool {
        self.state.with(|s| s.playback.direction < 0.0)
    }

    /// Starts (or resumes) the playback; at the end, it starts again from the beginning.
    pub fn play(&self) {
        self.state.update(|s| s.playback.play());
        self.register();
    }

    pub fn pause(&self) {
        self.state.update(|s| s.playback.pause());
    }

    /// Pauses and goes back to the beginning.
    pub fn stop(&self) {
        self.state.update(|s| s.playback.stop());
    }

    /// Goes to the moment `time` (seconds).
    pub fn seek(&self, time: f32) {
        self.state.update(|s| s.playback.seek(time));
    }

    /// Changes direction from the present moment.
    pub fn reverse(&self) {
        self.state.update(|s| s.playback.reverse());
    }

    /// Called for each event crossed during playback, with its name. May be called at each evaluation of the
    /// view (the last callback given is kept).
    pub fn on_event(&self, f: impl FnMut(&str) + 'static) {
        let h: Handler = Rc::new(RefCell::new(f));
        self.state.update_silent(|s| s.on_event = Some(h));
    }

    fn register(&self) {
        let Some(surface) = self.state.surface() else {
            return;
        };
        PLAYING.with(|p| {
            let mut p = p.borrow_mut();
            let bits = self.state.to_bits();
            if !p.iter().any(|e| e.state.to_bits() == bits) {
                p.push(Entry {
                    surface,
                    state: self.state,
                    last: None,
                });
            }
        });
    }

    /// The handle as an integer, for the C interface.
    #[doc(hidden)]
    pub fn to_bits(self) -> u64 {
        self.state.to_bits()
    }

    #[doc(hidden)]
    pub fn from_bits(bits: u64) -> Self {
        Self {
            state: State::from_bits(bits),
        }
    }
}

/// Moves the timelines of `surface` forward to `now` and runs their event callbacks.
///
/// Veka Guidelines (VG-MOTION-01, VG-MOTION-03): with `reduce_motion`, a timeline that ends goes straight
/// to its end (its events still fire), and a looping one holds still; a looping one also holds while the
/// window is not `active`. A held loop resumes where it stopped, without jumping over the time it held.
pub(crate) fn advance(surface: u32, now: f64, reduce_motion: bool, active: bool) {
    let entries: Vec<Entry> = PLAYING.with(|p| {
        let mut p = p.borrow_mut();
        let (mine, others): (Vec<Entry>, Vec<Entry>) = p.drain(..).partition(|e| e.surface == surface);
        *p = others;
        mine
    });
    let mut kept = Vec::new();
    for mut e in entries {
        if !e.state.is_alive() {
            continue;
        }
        let looping = e.state.try_with(|s| s.playback.timeline.looping).unwrap_or(false);
        if looping && (reduce_motion || !active) {
            e.last = None;
            kept.push(e);
            continue;
        }
        let dt = e.last.map_or(0.0, |l| now - l);
        e.last = Some(now);
        let dt = if reduce_motion && !looping {
            // The whole remaining length, whatever the speed: one step to the end.
            e.state
                .try_with(|s| {
                    let speed = s.playback.timeline.speed.abs().max(1e-3);
                    (s.playback.timeline.duration() / speed) as f64 + 1.0
                })
                .unwrap_or(dt)
        } else {
            dt
        };
        let playing = if dt > 0.0 {
            let (events, playing, handler) = e.state.update(|s| {
                let ev = s.playback.advance(dt as f32);
                (ev, s.playback.playing, s.on_event.clone())
            });
            if let Some(h) = handler {
                for name in &events {
                    (h.borrow_mut())(name);
                }
            }
            // A callback may have paused the timeline.
            playing && e.state.try_with(|s| s.playback.playing).unwrap_or(false)
        } else {
            e.state.try_with(|s| s.playback.playing).unwrap_or(false)
        };
        if playing {
            kept.push(e);
        }
    }
    PLAYING.with(|p| {
        let mut p = p.borrow_mut();
        for e in kept {
            let bits = e.state.to_bits();
            if !p.iter().any(|x| x.state.to_bits() == bits) {
                p.push(e);
            }
        }
    });
}

/// True if a timeline of `surface` moves: a loop held still (see [`advance`]) asks for no frame.
pub(crate) fn has_playing(surface: u32, reduce_motion: bool, active: bool) -> bool {
    PLAYING.with(|p| {
        p.borrow().iter().any(|e| {
            e.surface == surface
                && e.state.is_alive()
                && !((reduce_motion || !active)
                    && e.state.try_with(|s| s.playback.timeline.looping).unwrap_or(false))
        })
    })
}

pub(crate) fn forget(surface: u32) {
    PLAYING.with(|p| p.borrow_mut().retain(|e| e.surface != surface));
}

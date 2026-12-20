//! `phase_animator`: an animation that goes through several phases, as `.phaseAnimator(_:trigger:)` of
//! SwiftUI. Each phase is a value; the view is drawn for the current phase, and Veka animates from one
//! phase to the next with the animation of the phase it goes to.
//!
//! ```
//! # use veka_ui::prelude::*;
//! # fn vue(envois: u32) -> impl View {
//! // Grows then settles back each time `envois` changes.
//! SystemImage("paperplane").phase_animator(
//!     vec![1.0f32, 1.4, 1.0],
//!     Some(envois),
//!     |vue, &echelle| vue.scale_effect(echelle),
//!     |_| Animation::snappy(),
//! )
//! # }
//! ```

use std::hash::Hash;
use std::rc::Rc;

use veka_anima::{Animation, Curve, Repeat, SpringParams, spring_at};
use veka_foundation::Rect;

use crate::element::{Action, Element, component};
use crate::primitive::{EventCx, LayoutCx, Primitive, TickResult};
use crate::state::{State, with_animation};

/// How long `a` takes to reach its target, in seconds (a spring: until it stays within 1 % of it).
pub fn animation_length(a: &Animation) -> f32 {
    let speed = a.speed.max(1e-3);
    let once = match a.curve {
        Curve::Spring {
            mass,
            stiffness,
            damping,
        } => {
            let p = SpringParams {
                mass: mass as f64,
                stiffness: stiffness as f64,
                damping: damping as f64,
            };
            let mut t = 0.0;
            let step = 1.0 / 120.0;
            while t < 5.0 {
                let (x, v) = spring_at(p, 1.0, 0.0, t);
                if x.abs() < 0.01 && v.abs() < 0.05 {
                    break;
                }
                t += step;
            }
            t as f32
        }
        _ => a.duration,
    };
    let times = match a.repeat {
        Repeat::Once => 1.0,
        Repeat::Count(n) => n.max(1) as f32,
        Repeat::Forever => 1.0,
    };
    a.delay + once * times / speed
}

/// The primitive that moves a `phase_animator` on: it tells, by time, when the current phase is done.
pub struct PhaseTimerPrim {
    /// The phase shown.
    pub index: usize,
    pub count: usize,
    /// `None`: the phases loop as long as the view is shown.
    pub trigger: Option<u64>,
    /// How long the animation into each phase lasts.
    pub lengths: Rc<Vec<f32>>,
    /// Goes to a phase (with its animation).
    pub go: Rc<dyn Fn(usize)>,
}

impl std::fmt::Debug for PhaseTimerPrim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PhaseTimerPrim")
            .field("index", &self.index)
            .field("count", &self.count)
            .field("trigger", &self.trigger)
            .finish()
    }
}

#[derive(Default)]
struct PhaseTimer {
    /// The trigger last seen (`None` before the first layout).
    seen: Option<Option<u64>>,
    /// Going through the phases.
    running: bool,
    /// The phase whose animation is timed, and since when.
    timing: Option<(usize, Option<f64>)>,
    /// The phases have been left once (so coming back to the first ends a triggered cycle).
    left_first: bool,
}

impl Primitive for PhaseTimerPrim {
    fn name(&self) -> &'static str {
        "phaseAnimator"
    }

    fn create_state(&self) -> Box<dyn std::any::Any> {
        Box::<PhaseTimer>::default()
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        for c in cx.children() {
            cx.place(c, rect);
        }
        if self.count < 2 {
            return;
        }
        let trigger = self.trigger;
        let running = cx.state_and_text(|st: &mut PhaseTimer, _, _| {
            let first = st.seen.is_none();
            let triggered = !first && st.seen != Some(trigger);
            st.seen = Some(trigger);
            if (first && trigger.is_none()) || triggered {
                st.running = true;
                st.left_first = false;
                // The first step: from the phase shown to the next, at the next frame.
                st.timing = Some((usize::MAX, None));
            }
            st.running
        });
        if running {
            cx.request_tick();
        }
    }

    fn tick(&self, cx: &mut EventCx<'_>) -> TickResult {
        let now = cx.now();
        let (index, count, looping) = (self.index, self.count, self.trigger.is_none());
        let lengths = self.lengths.clone();
        let st = cx.state::<PhaseTimer>();
        if !st.running {
            return TickResult::default();
        }
        let next = match st.timing {
            // Start: go on from the phase shown.
            None | Some((usize::MAX, _)) => Some((index + 1) % count),
            Some((i, begun)) => {
                let begun = begun.unwrap_or(now);
                st.timing = Some((i, Some(begun)));
                if now - begun < lengths.get(i).copied().unwrap_or(0.0) as f64 {
                    None
                } else if i == 0 && st.left_first && !looping {
                    // A triggered cycle ends back on the first phase.
                    st.running = false;
                    st.timing = None;
                    return TickResult::default();
                } else {
                    Some((i + 1) % count)
                }
            }
        };
        let Some(next) = next else {
            return TickResult {
                active: true,
                ..Default::default()
            };
        };
        if next != 0 {
            st.left_first = true;
        }
        st.timing = Some((next, Some(now)));
        let go = self.go.clone();
        TickResult {
            active: true,
            action: Some(Action::new(move || go(next))),
            ..Default::default()
        }
    }
}

impl Element {
    /// Goes through `phases`, as `.phaseAnimator(_:trigger:content:animation:)` of SwiftUI: `content` draws
    /// the view for a phase, and `animation` gives the animation into each phase. With a `trigger`, each
    /// change of it plays the phases once, from the first back to it; without one (`None::<u32>`), they
    /// loop as long as the view is shown.
    pub fn phase_animator<P, T, C, A>(
        self,
        phases: Vec<P>,
        trigger: Option<T>,
        content: C,
        animation: A,
    ) -> Element
    where
        P: Clone + 'static,
        T: Hash,
        C: Fn(Element, &P) -> Element + 'static,
        A: Fn(&P) -> Animation + 'static,
    {
        let trigger = trigger.map(|t| super::value_key(&t));
        let phases = Rc::new(phases);
        let lengths: Rc<Vec<f32>> = Rc::new(phases.iter().map(|p| animation_length(&animation(p))).collect());
        let content = Rc::new(content);
        let animation = Rc::new(animation);
        let base = self;
        component(move || {
            let index = State::new(0usize);
            let count = phases.len();
            if count == 0 {
                return base.clone();
            }
            let i = index.get().min(count - 1);
            let shown = content(base.clone(), &phases[i]);
            let (phases2, animation2) = (phases.clone(), animation.clone());
            let go: Rc<dyn Fn(usize)> = Rc::new(move |next: usize| {
                let spec = animation2(&phases2[next]);
                with_animation(spec, || index.set(next));
            });
            Element::new(
                PhaseTimerPrim {
                    index: i,
                    count,
                    trigger,
                    lengths: lengths.clone(),
                    go,
                },
                vec![shown],
            )
        })
    }
}

//! The state of views.
//!
//! A [`State<T>`] is a **handle** (`Copy`) to a value kept by Veka for the view that created it. A view finds
//! its states again by **order of call**: the `State::new`s of a view must always be called in the same order
//! (never in an `if`).
//!
//! The interface lives on a single thread: Veka keeps the current context here, in thread-local variables.
//! This is what makes `clicks += 1` possible without a context to pass.

use std::any::{Any, TypeId};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap};
use std::fmt;
use std::marker::PhantomData;
use std::ops::{AddAssign, MulAssign, SubAssign};
use std::rc::Rc;

use slotmap::{SlotMap, new_key_type};

use veka_anima::Animation;

use crate::tree::NodeId;

new_key_type! {
    /// Identifier of a state value.
    pub struct StateKey;
}

/// View that owns a state: surface + node.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Owner {
    pub surface: u32,
    pub node: NodeId,
}

/// What a state tells of its changes (`State::on_write`).
type OnWrite = Rc<dyn Fn(&dyn Any)>;

struct Slot {
    value: Box<dyn Any>,
    type_id: TypeId,
    owner: Owner,
    /// Told of each change made by `update` (`AppStorage` writes the value to its store).
    on_write: Option<OnWrite>,
}

/// The states of a view while it is evaluated.
pub(crate) struct HookFrame {
    pub owner: Owner,
    pub hooks: Vec<StateKey>,
    pub index: usize,
    /// How many states of each type the view asked for so far ([`match_states_by_type`]).
    pub by_type: Option<HashMap<TypeId, usize>>,
}

thread_local! {
    static STATES: RefCell<SlotMap<StateKey, Slot>> = RefCell::new(SlotMap::with_key());
    static FRAME: RefCell<Option<HookFrame>> = const { RefCell::new(None) };
    /// The code being run read something that Veka does not watch ([`reads_outside`]).
    static READS_OUTSIDE: Cell<bool> = const { Cell::new(false) };
    static DIRTY: RefCell<BTreeSet<Owner>> = const { RefCell::new(BTreeSet::new()) };
    static WAKERS: RefCell<HashMap<u32, Rc<dyn Fn()>>> = RefCell::new(HashMap::new());
    static NEXT_SURFACE: Cell<u32> = const { Cell::new(1) };
    /// The spec of the `with_animation` under way.
    static TRANSACTION: Cell<Option<Animation>> = const { Cell::new(None) };
    /// The spec to animate the next frame of each surface with.
    static PENDING: RefCell<HashMap<u32, Animation>> = RefCell::new(HashMap::new());
}

/// Runs `f`; what the states changed inside change animates with `spec` (layout, colors, opacity…, entrances
/// and exits of views). As SwiftUI's `withAnimation`.
///
/// ```
/// # use veka_ui::prelude::*;
/// # fn vue() -> impl View {
/// let ouvert = State::new(false);
/// Button("Ouvrir", move || with_animation(Animation::bouncy(), || ouvert.set(true)))
/// # }
/// ```
pub fn with_animation<R>(spec: Animation, f: impl FnOnce() -> R) -> R {
    let prev = TRANSACTION.with(|t| t.replace(Some(spec)));
    let r = f();
    TRANSACTION.with(|t| t.set(prev));
    r
}

/// The animation of the `with_animation` under way, if there is one.
pub(crate) fn current_transaction() -> Option<Animation> {
    TRANSACTION.with(|t| t.get())
}

/// Wakes all the surfaces up (a request that does not come from a state, such as `scroll_to`).
pub(crate) fn wake_all() {
    let wakers: Vec<Rc<dyn Fn()>> = WAKERS.with(|w| w.borrow().values().cloned().collect());
    for w in wakers {
        w();
    }
}

/// The spec to apply to the next frame of `surface` (and forgets it).
pub(crate) fn take_transaction(surface: u32) -> Option<Animation> {
    PENDING.with(|p| p.borrow_mut().remove(&surface))
}

pub(crate) fn new_surface_id() -> u32 {
    NEXT_SURFACE.with(|n| {
        let id = n.get();
        n.set(id + 1);
        id
    })
}

pub(crate) fn set_waker(surface: u32, waker: Option<Rc<dyn Fn()>>) {
    WAKERS.with(|w| match waker {
        Some(f) => {
            w.borrow_mut().insert(surface, f);
        }
        None => {
            w.borrow_mut().remove(&surface);
        }
    });
}

/// To call when a view being evaluated reads something that can change without Veka knowing (a file, the
/// host): the view, and the views around it, are then always evaluated again with what holds them, even
/// when they are made from the same values.
#[doc(hidden)]
pub fn reads_outside() {
    READS_OUTSIDE.with(|r| r.set(true));
}

/// Runs `f`, and tells whether it called [`reads_outside`].
pub(crate) fn watch_outside<R>(f: impl FnOnce() -> R) -> (R, bool) {
    let prev = READS_OUTSIDE.with(|r| r.replace(false));
    let r = f();
    (r, READS_OUTSIDE.with(|o| o.replace(prev)))
}

/// Starts the evaluation of a view: its `State::new`s will find `hooks` in order.
pub(crate) fn begin_frame(owner: Owner, hooks: Vec<StateKey>) {
    FRAME.with(|f| {
        let prev = f.borrow_mut().replace(HookFrame {
            owner,
            hooks,
            index: 0,
            by_type: None,
        });
        assert!(prev.is_none(), "Veka: a view is evaluated while another one is");
    });
}

/// For a view whose code Veka does not control (a plugin's): its `State::new` of a type finds the state of
/// that type made in the same order, and it may make fewer or more of them than the last time (a plugin that
/// reports an error stops before it made them all). The states it does not ask for are kept. To call while
/// the view is evaluated, before its first state.
#[doc(hidden)]
pub fn match_states_by_type() {
    FRAME.with(|f| {
        if let Some(frame) = f.borrow_mut().as_mut() {
            frame.by_type = Some(HashMap::new());
        }
    });
}

/// Ends the evaluation; returns the states of the view.
pub(crate) fn end_frame() -> Vec<StateKey> {
    let frame = FRAME
        .with(|f| f.borrow_mut().take())
        .expect("an evaluation under way");
    if frame.by_type.is_none() && frame.index < frame.hooks.len() {
        // Fewer `State::new`s than the last time: a state was created in a condition.
        debug_assert!(
            false,
            "Veka: this view called State::new {} times instead of {}; \
             always call the State::new in the same order (not in an `if`)",
            frame.index,
            frame.hooks.len()
        );
    }
    frame.hooks
}

/// Removes the states of a view removed from the tree.
pub(crate) fn drop_states(keys: &[StateKey]) {
    STATES.with(|s| {
        let mut s = s.borrow_mut();
        for k in keys {
            s.remove(*k);
        }
    });
}

/// Views to evaluate again for a surface (emptied when read).
pub(crate) fn take_dirty(surface: u32) -> Vec<NodeId> {
    DIRTY.with(|d| {
        let mut d = d.borrow_mut();
        let mut out = Vec::new();
        d.retain(|o| {
            if o.surface == surface {
                out.push(o.node);
                false
            } else {
                true
            }
        });
        out
    })
}

pub(crate) fn has_dirty(surface: u32) -> bool {
    DIRTY.with(|d| d.borrow().iter().any(|o| o.surface == surface))
}

/// The view being evaluated, if one is.
pub(crate) fn current_owner() -> Option<Owner> {
    FRAME.with(|f| f.borrow().as_ref().map(|f| f.owner))
}

/// Evaluates again every view of `surface` that has a state (what they read changed: their window's id).
pub(crate) fn mark_surface_dirty(surface: u32) {
    let owners: BTreeSet<Owner> = STATES.with(|s| {
        let s = s.borrow();
        let owners = s.values().map(|slot| slot.owner);
        owners.filter(|o| o.surface == surface).collect()
    });
    for owner in owners {
        mark_dirty(owner);
    }
}

pub(crate) fn mark_dirty(owner: Owner) {
    if let Some(spec) = TRANSACTION.with(|t| t.get()) {
        PENDING.with(|p| p.borrow_mut().insert(owner.surface, spec));
    }
    let first = DIRTY.with(|d| {
        let mut d = d.borrow_mut();
        let first = !d.iter().any(|o| o.surface == owner.surface);
        d.insert(owner);
        first
    });
    if first {
        // Out of any borrow: the platform may ask for a frame at once.
        if let Some(w) = WAKERS.with(|w| w.borrow().get(&owner.surface).cloned()) {
            w();
        }
    }
}

/// A state value of a view. See the [module](self).
pub struct State<T> {
    key: StateKey,
    _t: PhantomData<*const T>,
}

impl<T> Clone for State<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for State<T> {}

impl<T: 'static> State<T> {
    /// Creates the state (the first time) or finds that of the previous evaluation.
    ///
    /// To call while a view is evaluated, always in the same order.
    pub fn new(initial: T) -> Self {
        Self::new_with(|| initial)
    }

    /// As [`new`](Self::new), with the initial value only computed the first time.
    pub fn new_with(initial: impl FnOnce() -> T) -> Self {
        let (existing, owner, i) = FRAME.with(|f| {
            let mut f = f.borrow_mut();
            let frame = f.as_mut().expect(
                "Veka: State::new must be called while a view is evaluated \
                 (in a function given to `component` or to the window)",
            );
            let i = frame.index;
            frame.index += 1;
            let existing = match &mut frame.by_type {
                None => frame.hooks.get(i).copied(),
                Some(seen) => {
                    let nth = seen.entry(TypeId::of::<T>()).or_default();
                    *nth += 1;
                    STATES.with(|s| {
                        let s = s.borrow();
                        let of_type =
                            |k: &&StateKey| s.get(**k).is_some_and(|x| x.type_id == TypeId::of::<T>());
                        frame.hooks.iter().filter(of_type).nth(*nth - 1).copied()
                    })
                }
            };
            (existing, frame.owner, i)
        });
        let key = if let Some(key) = existing {
            let ok = STATES.with(|s| {
                s.borrow()
                    .get(key)
                    .is_some_and(|slot| slot.type_id == TypeId::of::<T>())
            });
            assert!(
                ok,
                "Veka: the state number {} of this view changed its type; \
                 always call the State::new in the same order (not in an `if`)",
                i + 1
            );
            key
        } else {
            // Outside the borrows: the first value may read the view's environment or its store.
            let value: Box<dyn Any> = Box::new(initial());
            let key = STATES.with(|s| {
                s.borrow_mut().insert(Slot {
                    value,
                    type_id: TypeId::of::<T>(),
                    owner,
                    on_write: None,
                })
            });
            FRAME.with(|f| {
                if let Some(frame) = f.borrow_mut().as_mut() {
                    frame.hooks.push(key);
                }
            });
            key
        };
        Self { key, _t: PhantomData }
    }

    /// Reads the value without copying it.
    pub fn with<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        STATES.with(|s| {
            let s = s.borrow();
            let slot = s
                .get(self.key)
                .expect("Veka: this state belongs to a view that no longer exists");
            f(slot.value.downcast_ref::<T>().expect("state type"))
        })
    }

    /// Changes the value; the view that owns it will be evaluated again before the next frame.
    pub fn update<R>(&self, f: impl FnOnce(&mut T) -> R) -> R {
        let (r, owner, on_write) = STATES.with(|s| {
            let mut s = s.borrow_mut();
            let slot = s
                .get_mut(self.key)
                .expect("Veka: this state belongs to a view that no longer exists");
            let r = f(slot.value.downcast_mut::<T>().expect("state type"));
            (r, slot.owner, slot.on_write.clone())
        });
        mark_dirty(owner);
        if let Some(on_write) = on_write {
            // Read-only borrow: `on_write` may read states, never change them.
            STATES.with(|s| {
                if let Some(slot) = s.borrow().get(self.key) {
                    on_write(&*slot.value);
                }
            });
        }
        r
    }

    /// Calls `f` with the new value after each change made by [`update`](Self::update) or
    /// [`set`](Self::set) (not the quiet ones), until it is replaced. `f` must not change a state.
    #[doc(hidden)]
    pub fn on_write(&self, f: impl Fn(&T) + 'static) {
        let f: OnWrite = Rc::new(move |v: &dyn Any| {
            if let Some(v) = v.downcast_ref::<T>() {
                f(v)
            }
        });
        STATES.with(|s| {
            if let Some(slot) = s.borrow_mut().get_mut(self.key) {
                slot.on_write = Some(f);
            }
        });
    }

    /// Changes the value without evaluating the view again nor telling `on_write`: for a view that
    /// brings a state in line with its source while it is evaluated.
    #[doc(hidden)]
    pub fn update_quietly<R>(&self, f: impl FnOnce(&mut T) -> R) -> R {
        self.update_silent(f)
    }

    /// Changes the value without evaluating the view again (what is not shown: a callback…).
    pub(crate) fn update_silent<R>(&self, f: impl FnOnce(&mut T) -> R) -> R {
        STATES.with(|s| {
            let mut s = s.borrow_mut();
            let slot = s
                .get_mut(self.key)
                .expect("Veka: this state belongs to a view that no longer exists");
            f(slot.value.downcast_mut::<T>().expect("state type"))
        })
    }

    pub fn set(&self, value: T) {
        self.update(|v| *v = value);
    }

    /// True as long as the view that owns it exists.
    pub fn is_alive(&self) -> bool {
        STATES.with(|s| s.borrow().contains_key(self.key))
    }

    /// The surface of the view that owns it, if it still exists.
    pub(crate) fn surface(&self) -> Option<u32> {
        STATES.with(|s| s.borrow().get(self.key).map(|slot| slot.owner.surface))
    }

    /// Reads the value if the state still exists.
    pub(crate) fn try_with<R>(&self, f: impl FnOnce(&T) -> R) -> Option<R> {
        STATES.with(|s| {
            s.borrow()
                .get(self.key)
                .and_then(|slot| slot.value.downcast_ref::<T>())
                .map(f)
        })
    }
}

impl<T> State<T> {
    /// The handle as an integer, to pass it through a C interface.
    #[doc(hidden)]
    pub fn to_bits(self) -> u64 {
        slotmap::Key::data(&self.key).as_ffi()
    }

    /// Finds a handle created by [`to_bits`](Self::to_bits). A handle that is out of date or of another type
    /// panics when used, without undefined behavior.
    #[doc(hidden)]
    pub fn from_bits(bits: u64) -> Self {
        Self {
            key: slotmap::KeyData::from_ffi(bits).into(),
            _t: PhantomData,
        }
    }
}

impl<T: Clone + 'static> State<T> {
    pub fn get(&self) -> T {
        self.with(T::clone)
    }
}

impl<T: fmt::Display + 'static> fmt::Display for State<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.with(|v| v.fmt(f))
    }
}

impl<T: fmt::Debug + 'static> fmt::Debug for State<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_alive() {
            self.with(|v| f.debug_tuple("State").field(v).finish())
        } else {
            f.write_str("State(<removed>)")
        }
    }
}

impl<T: AddAssign<R> + 'static, R> AddAssign<R> for State<T> {
    fn add_assign(&mut self, rhs: R) {
        self.update(|v| *v += rhs);
    }
}

impl<T: SubAssign<R> + 'static, R> SubAssign<R> for State<T> {
    fn sub_assign(&mut self, rhs: R) {
        self.update(|v| *v -= rhs);
    }
}

impl<T: MulAssign<R> + 'static, R> MulAssign<R> for State<T> {
    fn mul_assign(&mut self, rhs: R) {
        self.update(|v| *v *= rhs);
    }
}

impl State<bool> {
    pub fn toggle(&self) {
        self.update(|v| *v = !*v);
    }
}

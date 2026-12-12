//! Data shared between views, as SwiftUI's `@Observable`: Veka notes which views read it while they are
//! evaluated, and evaluates only those again when it changes.

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use crate::state::{self, Owner};

/// Notes which views read a piece of data and tells them when it changes, as SwiftUI's
/// `ObservationRegistrar`. A key names a part of the data (a field), `None` the whole.
///
/// [`Shared`] uses one; a binding that keeps its data elsewhere (C, `.vk`) uses it directly.
#[derive(Default)]
pub struct ObservationRegistrar {
    readers: RefCell<Vec<(Owner, Option<u32>)>>,
}

impl ObservationRegistrar {
    pub fn new() -> Self {
        Self::default()
    }

    /// The view being evaluated reads `key` (`None`: all of it). Outside an evaluation (an action), it
    /// does nothing.
    pub fn access(&self, key: Option<u32>) {
        if let Some(owner) = state::current_owner() {
            let mut r = self.readers.borrow_mut();
            if !r.contains(&(owner, key)) {
                r.push((owner, key));
            }
        }
    }

    /// `key` changed (`None`: all of it): the views that read it are evaluated again before the next
    /// frame. They note what they read again then.
    pub fn changed(&self, key: Option<u32>) {
        let woken: Vec<Owner> = {
            let mut r = self.readers.borrow_mut();
            let mut out = Vec::new();
            r.retain(|&(owner, k)| {
                let hit = key.is_none() || k.is_none() || k == key;
                if hit && !out.contains(&owner) {
                    out.push(owner);
                }
                !hit
            });
            out
        };
        for owner in woken {
            state::mark_dirty(owner);
        }
    }

    /// The number of views noted (for tests).
    pub fn reader_count(&self) -> usize {
        self.readers.borrow().len()
    }
}

impl fmt::Debug for ObservationRegistrar {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ObservationRegistrar({} readers)", self.readers.borrow().len())
    }
}

struct Inner<T> {
    value: RefCell<T>,
    registrar: ObservationRegistrar,
}

/// A value shared by several views, created anywhere (in `main`, by a game), as SwiftUI's
/// `@Observable` model. Cloning it gives another handle to the same value.
///
/// The views that read it while they are evaluated (`get`, `with`) are the only ones evaluated again
/// when it changes (`set`, `update`). The whole value is one piece: a large model is better split into
/// several `Shared`.
///
/// ```
/// # use veka_ui::prelude::*;
/// #[derive(Clone)]
/// struct Document { title: String, pages: u32 }
///
/// let doc = Shared::new(Document { title: "Notes".into(), pages: 1 });
/// let d = doc.clone();
/// let view = component(move || {
///     let d = d.clone();
///     VStack![
///         Text(d.with(|doc| doc.title.clone())),
///         Button("Add a page", move || d.update(|doc| doc.pages += 1)),
///     ]
/// });
/// ```
pub struct Shared<T>(Rc<Inner<T>>);

impl<T> Clone for Shared<T> {
    fn clone(&self) -> Self {
        Shared(self.0.clone())
    }
}

impl<T> PartialEq for Shared<T> {
    /// The same value (not equal values).
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl<T: 'static> Shared<T> {
    pub fn new(value: T) -> Self {
        Shared(Rc::new(Inner {
            value: RefCell::new(value),
            registrar: ObservationRegistrar::new(),
        }))
    }

    /// Reads the value without copying it.
    pub fn with<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        self.0.registrar.access(None);
        f(&self.0.value.borrow())
    }

    /// Reads the value without noting the view as a reader (it is not evaluated again when it changes).
    pub fn with_untracked<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        f(&self.0.value.borrow())
    }

    /// Changes the value; the views that read it are evaluated again before the next frame (animated
    /// inside `with_animation`).
    pub fn update<R>(&self, f: impl FnOnce(&mut T) -> R) -> R {
        let r = f(&mut self.0.value.borrow_mut());
        self.0.registrar.changed(None);
        r
    }

    pub fn set(&self, value: T) {
        self.update(|v| *v = value);
    }

    /// Its registrar, to note or announce a part of it.
    pub fn registrar(&self) -> &ObservationRegistrar {
        &self.0.registrar
    }
}

impl<T: Clone + 'static> Shared<T> {
    pub fn get(&self) -> T {
        self.with(T::clone)
    }
}

impl<T: fmt::Debug + 'static> fmt::Debug for Shared<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Shared").field(&*self.0.value.borrow()).finish()
    }
}

impl<T: Default + 'static> Default for Shared<T> {
    fn default() -> Self {
        Shared::new(T::default())
    }
}

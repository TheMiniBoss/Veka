//! Work given to the main thread (the one of the interface) by the others.

use std::sync::{Arc, Mutex, PoisonError};

type Work = Box<dyn FnOnce() + Send>;
type Wake = Arc<dyn Fn() + Send + Sync>;

struct Queue {
    work: Vec<Work>,
    waker: Option<Wake>,
}

static QUEUE: Mutex<Queue> = Mutex::new(Queue {
    work: Vec::new(),
    waker: None,
});

fn queue<R>(f: impl FnOnce(&mut Queue) -> R) -> R {
    f(&mut QUEUE.lock().unwrap_or_else(PoisonError::into_inner))
}

/// Runs `f` on the main thread, soon, from any thread, as `DispatchQueue.main.async` in Swift: `f` may change
/// what the views read, open a window… To change a [`Shared`](crate::Shared), see
/// [`Shared::remote`](crate::Shared::remote).
///
/// What is given before the app runs waits for it.
pub fn run_on_main_thread(f: impl FnOnce() + Send + 'static) {
    let waker = queue(|q| {
        q.work.push(Box::new(f));
        // Already woken for the work that waits.
        (q.work.len() == 1).then(|| q.waker.clone()).flatten()
    });
    if let Some(wake) = waker {
        wake();
    }
}

/// How [`run_on_main_thread`] wakes the main thread (the host), which then calls [`run_main_thread`].
pub fn set_main_thread_waker(waker: Option<Wake>) {
    let waiting = queue(|q| {
        q.waker = waker;
        q.waker.clone().filter(|_| !q.work.is_empty())
    });
    if let Some(wake) = waiting {
        wake();
    }
}

/// Runs the work given by [`run_on_main_thread`], in order. For the host, on the main thread.
pub fn run_main_thread() {
    for f in queue(|q| std::mem::take(&mut q.work)) {
        f();
    }
}

//! Opening a web address (`Link`, a link in a `Text`): the app plugs in the system's function, a host
//! (Unreal, Unity) can plug in its own.

use std::cell::RefCell;
use std::rc::Rc;

/// The function that opens an address: true when it did.
pub type OpenUrlFn = Rc<dyn Fn(&str) -> bool>;

thread_local! {
    static OPEN_URL: RefCell<Option<OpenUrlFn>> = const { RefCell::new(None) };
    /// The addresses asked for while no function is plugged in, for the tests.
    static ASKED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Plugs in the function that opens an address on this thread (`None`: none, the addresses are kept
/// for [`take_opened_urls`]).
pub fn set_open_url(f: Option<OpenUrlFn>) {
    OPEN_URL.with(|o| *o.borrow_mut() = f);
}

/// Opens `url` with the function plugged in: the system's browser in an app. False when nothing opened it.
pub fn open_url(url: &str) -> bool {
    match OPEN_URL.with(|o| o.borrow().clone()) {
        Some(f) => f(url),
        None => {
            ASKED.with(|a| a.borrow_mut().push(url.to_owned()));
            false
        }
    }
}

/// The addresses asked for on this thread while no function was plugged in (the oldest first).
pub fn take_opened_urls() -> Vec<String> {
    ASKED.with(|a| std::mem::take(&mut *a.borrow_mut()))
}

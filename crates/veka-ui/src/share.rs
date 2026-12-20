//! Sharing with the system (`ShareLink`): the app plugs in the system's share sheet, a host (Unreal, Unity)
//! can plug in its own.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use veka_foundation::Rect;

/// One thing to share.
#[derive(Clone, Debug, PartialEq)]
pub enum ShareItem {
    Text(String),
    /// A web address.
    Url(String),
    /// A file on the disk.
    File(PathBuf),
}

impl From<&str> for ShareItem {
    /// An address (`https://…`) is shared as a link, `file:///…` as a file, anything else as text.
    fn from(s: &str) -> Self {
        if s.starts_with("https://") || s.starts_with("http://") {
            ShareItem::Url(s.to_owned())
        } else if let Some(path) = s.strip_prefix("file://") {
            ShareItem::File(PathBuf::from(path))
        } else {
            ShareItem::Text(s.to_owned())
        }
    }
}

impl From<String> for ShareItem {
    fn from(s: String) -> Self {
        ShareItem::from(s.as_str())
    }
}

impl From<PathBuf> for ShareItem {
    fn from(p: PathBuf) -> Self {
        ShareItem::File(p)
    }
}

/// What the system's share sheet is asked to share.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShareRequest {
    pub items: Vec<ShareItem>,
    /// A title for mail and messages (`subject:`).
    pub subject: Option<String>,
    /// A message that goes with the items (`message:`).
    pub message: Option<String>,
    /// The rectangle of the `ShareLink` in its window, in points: the sheet points at it.
    pub anchor: Rect,
}

/// The function that shows the share sheet: true when it did.
pub type ShareFn = Rc<dyn Fn(&ShareRequest) -> bool>;

thread_local! {
    static SHARE: RefCell<Option<ShareFn>> = const { RefCell::new(None) };
    /// The requests made while no function is plugged in, for the tests.
    static ASKED: RefCell<Vec<ShareRequest>> = const { RefCell::new(Vec::new()) };
}

/// Plugs in the function that shares on this thread (`None`: none, the requests are kept for
/// [`take_share_requests`]).
pub fn set_share(f: Option<ShareFn>) {
    SHARE.with(|s| *s.borrow_mut() = f);
}

/// Shows the share sheet with the function plugged in. False when nothing showed it.
pub fn share(request: &ShareRequest) -> bool {
    match SHARE.with(|s| s.borrow().clone()) {
        Some(f) => f(request),
        None => {
            ASKED.with(|a| a.borrow_mut().push(request.clone()));
            false
        }
    }
}

/// The requests made on this thread while no function was plugged in (the oldest first).
pub fn take_share_requests() -> Vec<ShareRequest> {
    ASKED.with(|a| std::mem::take(&mut *a.borrow_mut()))
}

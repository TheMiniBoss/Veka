//! Notifications of the system, as SwiftUI apps post them with `UNUserNotificationCenter`: the views ask,
//! the host (`veka-app`, or a game engine) shows them and gives back the answers.

use std::cell::RefCell;
use std::rc::Rc;

pub use veka_foundation::{Notification, NotificationAction, NotificationResponse};

/// What the views asked since the host last looked.
#[derive(Clone, Debug, PartialEq)]
pub enum NotificationRequest {
    /// Ask the user whether the app may post notifications (once; later, the system answers alone).
    Authorize,
    Post(Notification),
}

type OnAuthorized = Box<dyn FnOnce(bool)>;
type OnResponse = Rc<dyn Fn(&NotificationResponse)>;

thread_local! {
    static REQUESTS: RefCell<Vec<NotificationRequest>> = const { RefCell::new(Vec::new()) };
    static ON_AUTHORIZED: RefCell<Vec<OnAuthorized>> = const { RefCell::new(Vec::new()) };
    static ON_RESPONSE: RefCell<Option<OnResponse>> = const { RefCell::new(None) };
}

/// Notifications of the app.
///
/// ```
/// use veka_ui::{Notification, Notifications};
/// Notifications::request_authorization(|granted| println!("allowed: {granted}"));
/// Notifications::post(Notification::new("Export done", "photos.zip is ready.").action("show", "Show"));
/// Notifications::on_response(|r| println!("{} {:?}", r.notification, r.action));
/// ```
#[derive(Debug)]
pub struct Notifications;

impl Notifications {
    /// Asks the user whether the app may post notifications; `then` gets the answer.
    pub fn request_authorization(then: impl FnOnce(bool) + 'static) {
        ON_AUTHORIZED.with(|o| o.borrow_mut().push(Box::new(then)));
        REQUESTS.with(|r| r.borrow_mut().push(NotificationRequest::Authorize));
    }

    /// Shows `notification` now.
    pub fn post(notification: Notification) {
        REQUESTS.with(|r| r.borrow_mut().push(NotificationRequest::Post(notification)));
    }

    /// Called when the user clicks a notification of the app or one of its buttons (replaces the last
    /// one given).
    pub fn on_response(f: impl Fn(&NotificationResponse) + 'static) {
        ON_RESPONSE.with(|o| *o.borrow_mut() = Some(Rc::new(f)));
    }
}

/// The requests made since the last call, for the host.
pub fn take_notification_requests() -> Vec<NotificationRequest> {
    REQUESTS.with(|r| std::mem::take(&mut *r.borrow_mut()))
}

/// The host gives the answer to [`Notifications::request_authorization`].
pub fn deliver_notification_authorization(granted: bool) {
    let waiting = ON_AUTHORIZED.with(|o| std::mem::take(&mut *o.borrow_mut()));
    for then in waiting {
        then(granted);
    }
}

/// The host gives a click on a notification.
pub fn deliver_notification_response(response: &NotificationResponse) {
    if let Some(f) = ON_RESPONSE.with(|o| o.borrow().clone()) {
        f(response);
    }
}

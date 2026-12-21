//! Notifications with `UNUserNotificationCenter`. It needs an app packaged in a `.app` with a bundle
//! identifier: elsewhere these functions answer false and the app writes the notification to the log.
//!
//! The system answers on queues of its own: the answers go back to the main thread with libdispatch.

use std::cell::RefCell;
use std::ffi::c_void;

use block2::{DynBlock, RcBlock};
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyObject, Bool, NSObject, NSObjectProtocol};
use objc2::{AnyThread, class, define_class, msg_send};
use objc2_foundation::{NSArray, NSError, NSString};
use veka_platform::{Notification, NotificationResponse, PlatformEvent};

#[link(name = "UserNotifications", kind = "framework")]
unsafe extern "C" {}

#[repr(C)]
struct DispatchQueue {
    _private: [u8; 0],
}

unsafe extern "C" {
    static _dispatch_main_q: DispatchQueue;
    fn dispatch_async_f(queue: *const DispatchQueue, context: *mut c_void, work: extern "C" fn(*mut c_void));
}

/// Gives `event` to the app on the main thread.
fn send_to_main(event: PlatformEvent) {
    extern "C" fn deliver(context: *mut c_void) {
        // SAFETY: `context` comes from `Box::into_raw` below, once.
        let event = unsafe { Box::from_raw(context.cast::<PlatformEvent>()) };
        crate::mac::push_and_pump(*event);
    }
    let context = Box::into_raw(Box::new(event)).cast::<c_void>();
    // SAFETY: the main queue lives as long as the process; `deliver` takes the box back once.
    unsafe { dispatch_async_f(&raw const _dispatch_main_q, context, deliver) };
}

const DEFAULT_ACTION: &str = "com.apple.UNNotificationDefaultActionIdentifier";
const DISMISS_ACTION: &str = "com.apple.UNNotificationDismissActionIdentifier";
/// `UNNotificationPresentationOptions`: sound, list and banner, also when the app is in front.
const PRESENT: usize = 2 | 8 | 16;

define_class!(
    // SAFETY: NSObject has no rule for subclasses; no `Drop`. The system calls it from any thread, and
    // it only sends events to the main one.
    #[unsafe(super(NSObject))]
    #[name = "VekaNotificationDelegate"]
    struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    impl Delegate {
        #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
        fn will_present(&self, _center: &AnyObject, _notification: &AnyObject, handler: &DynBlock<dyn Fn(usize)>) {
            handler.call((PRESENT,));
        }

        #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
        fn did_receive(&self, _center: &AnyObject, response: &AnyObject, handler: &DynBlock<dyn Fn()>) {
            // SAFETY: a UNNotificationResponse: its action, then its notification's request's id.
            let (action, id) = unsafe {
                let action: Retained<NSString> = msg_send![response, actionIdentifier];
                let notification: Retained<AnyObject> = msg_send![response, notification];
                let request: Retained<AnyObject> = msg_send![&*notification, request];
                let id: Retained<NSString> = msg_send![&*request, identifier];
                (action.to_string(), id.to_string())
            };
            if action != DISMISS_ACTION {
                send_to_main(PlatformEvent::NotificationResponse {
                    response: NotificationResponse {
                        notification: id,
                        action: (action != DEFAULT_ACTION).then_some(action),
                    },
                });
            }
            handler.call(());
        }
    }
);

thread_local! {
    static DELEGATE: RefCell<Option<Retained<Delegate>>> = const { RefCell::new(None) };
    /// The categories given to the system (one per notification with buttons); it wants them all at once.
    static CATEGORIES: RefCell<Vec<Retained<AnyObject>>> = const { RefCell::new(Vec::new()) };
}

/// The notification center of the app, with its delegate; `None` outside of a packaged app, where the
/// system would stop the process.
fn center() -> Option<Retained<AnyObject>> {
    // SAFETY: NSBundle and UNUserNotificationCenter class methods; the delegate is kept alive here.
    unsafe {
        let bundle: Retained<AnyObject> = msg_send![class!(NSBundle), mainBundle];
        let id: Option<Retained<NSString>> = msg_send![&*bundle, bundleIdentifier];
        let path: Retained<NSString> = msg_send![&*bundle, bundlePath];
        if id.is_none() || !path.to_string().ends_with(".app") {
            return None;
        }
        let center: Retained<AnyObject> =
            msg_send![class!(UNUserNotificationCenter), currentNotificationCenter];
        DELEGATE.with(|d| {
            let mut d = d.borrow_mut();
            if d.is_none() {
                let delegate: Retained<Delegate> = msg_send![Delegate::alloc(), init];
                let _: () = msg_send![&*center, setDelegate: &*delegate];
                *d = Some(delegate);
            }
        });
        Some(center)
    }
}

/// Asks the user; the answer comes back as [`PlatformEvent::NotificationAuthorization`].
pub fn request_authorization() -> bool {
    let Some(center) = center() else { return false };
    let then = RcBlock::new(|granted: Bool, _error: *mut NSError| {
        send_to_main(PlatformEvent::NotificationAuthorization {
            granted: granted.as_bool(),
        });
    });
    // UNAuthorizationOptions: badge, sound, alert.
    let options: usize = 1 | 2 | 4;
    // SAFETY: a block of the signature the method wants, copied by it.
    unsafe {
        let _: () = msg_send![&*center, requestAuthorizationWithOptions: options, completionHandler: &*then];
    }
    true
}

/// A category with the buttons of `n`, given to the system with the others.
///
/// # Safety
/// `center` is the notification center.
unsafe fn register_category(center: &AnyObject, category_id: &NSString, n: &Notification) {
    // SAFETY: UNNotificationAction and UNNotificationCategory class methods, with arrays of their objects.
    unsafe {
        let actions: Vec<Retained<AnyObject>> = n
            .actions
            .iter()
            .map(|a| {
                // UNNotificationActionOptionForeground: the button brings the app in front.
                let options: usize = 4;
                msg_send![
                    class!(UNNotificationAction),
                    actionWithIdentifier: &*NSString::from_str(&a.id),
                    title: &*NSString::from_str(&a.title),
                    options: options
                ]
            })
            .collect();
        let actions = NSArray::from_retained_slice(&actions);
        let none: Retained<NSArray<AnyObject>> = NSArray::new();
        let category: Retained<AnyObject> = msg_send![
            class!(UNNotificationCategory),
            categoryWithIdentifier: category_id,
            actions: &*actions,
            intentIdentifiers: &*none,
            options: 0usize
        ];
        let all = CATEGORIES.with(|c| {
            let mut c = c.borrow_mut();
            c.retain(|old| {
                let id: Retained<NSString> = msg_send![&**old, identifier];
                &*id != category_id
            });
            c.push(category);
            NSArray::from_retained_slice(&c)
        });
        let set: Retained<AnyObject> = msg_send![class!(NSSet), setWithArray: &*all];
        let _: () = msg_send![center, setNotificationCategories: &*set];
    }
}

/// Shows `n` now.
pub fn post(n: &Notification) -> bool {
    let Some(center) = center() else { return false };
    let done = RcBlock::new(|error: *mut NSError| {
        if !error.is_null() {
            // SAFETY: a live NSError given to the block.
            let text = unsafe { (*error).localizedDescription() };
            eprintln!("Veka: notification: {text}");
        }
    });
    // SAFETY: a UNMutableNotificationContent filled with strings, then a request without a trigger
    // (now), given to the center.
    unsafe {
        let content: Allocated<AnyObject> = msg_send![class!(UNMutableNotificationContent), alloc];
        let content: Retained<AnyObject> = msg_send![content, init];
        let _: () = msg_send![&*content, setTitle: &*NSString::from_str(&n.title)];
        if !n.subtitle.is_empty() {
            let _: () = msg_send![&*content, setSubtitle: &*NSString::from_str(&n.subtitle)];
        }
        let _: () = msg_send![&*content, setBody: &*NSString::from_str(&n.body)];
        if n.sound {
            let sound: Retained<AnyObject> = msg_send![class!(UNNotificationSound), defaultSound];
            let _: () = msg_send![&*content, setSound: &*sound];
        }
        if !n.actions.is_empty() {
            let category_id = NSString::from_str(&format!("veka.{}", n.id));
            register_category(&center, &category_id, n);
            let _: () = msg_send![&*content, setCategoryIdentifier: &*category_id];
        }
        let request: Retained<AnyObject> = msg_send![
            class!(UNNotificationRequest),
            requestWithIdentifier: &*NSString::from_str(&n.id),
            content: &*content,
            trigger: std::ptr::null::<AnyObject>()
        ];
        let _: () = msg_send![&*center, addNotificationRequest: &*request, withCompletionHandler: &*done];
    }
    true
}

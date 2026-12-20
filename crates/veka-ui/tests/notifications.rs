//! The views ask for notifications; the host shows them and gives back the answers.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use veka_ui::{
    Notification, NotificationRequest, NotificationResponse, Notifications,
    deliver_notification_authorization, deliver_notification_response, take_notification_requests,
};

#[test]
fn requests_go_to_the_host_and_answers_come_back() {
    let granted = Rc::new(Cell::new(None));
    let g = granted.clone();
    Notifications::request_authorization(move |ok| g.set(Some(ok)));
    Notifications::post(
        Notification::new("Export done", "photos.zip")
            .id("export")
            .action("show", "Show"),
    );
    let requests = take_notification_requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0], NotificationRequest::Authorize);
    let NotificationRequest::Post(n) = &requests[1] else {
        panic!()
    };
    assert_eq!((n.id.as_str(), n.actions[0].id.as_str()), ("export", "show"));
    assert!(take_notification_requests().is_empty());

    deliver_notification_authorization(true);
    assert_eq!(granted.get(), Some(true));

    let clicks = Rc::new(RefCell::new(Vec::new()));
    let c = clicks.clone();
    Notifications::on_response(move |r| c.borrow_mut().push(r.clone()));
    let response = NotificationResponse {
        notification: "export".into(),
        action: Some("show".into()),
    };
    deliver_notification_response(&response);
    assert_eq!(*clicks.borrow(), vec![response]);
}

//! Downloads with `NSURLSession`: the user's proxies, certificates and VPN apply, as in the other apps.
//! The system answers on a queue of its own: the callback runs there.

use std::sync::Mutex;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool};
use objc2::{class, msg_send, sel};
use objc2_foundation::{NSError, NSString};

/// What a download gives back: the bytes, or why it failed.
pub type FetchDone = Box<dyn FnOnce(Result<Vec<u8>, String>) + Send>;

/// Downloads `url` in the background (`http`, `https`, `file`), then calls `done` once, on a queue of
/// the system.
pub fn fetch_url(url: &str, done: FetchDone) {
    let done = Mutex::new(Some(done));
    let finish = move |result: Result<Vec<u8>, String>| {
        if let Some(f) = done.lock().ok().and_then(|mut d| d.take()) {
            f(result);
        }
    };
    // SAFETY: NSURL, NSURLSession and NSURLSessionDataTask messages with objects of their types; the
    // block has the signature `dataTaskWithURL:completionHandler:` wants, and the method copies it.
    unsafe {
        let text = NSString::from_str(url);
        let nsurl: Option<Retained<AnyObject>> = msg_send![class!(NSURL), URLWithString: &*text];
        let Some(nsurl) = nsurl else {
            return finish(Err(format!("not a valid address: {url}")));
        };
        let session: Retained<AnyObject> = msg_send![class!(NSURLSession), sharedSession];
        let handler = RcBlock::new(
            move |data: *mut AnyObject, response: *mut AnyObject, error: *mut NSError| {
                if let Some(error) = error.as_ref() {
                    return finish(Err(error.localizedDescription().to_string()));
                }
                if let Some(response) = response.as_ref() {
                    let http: Bool = msg_send![response, respondsToSelector: sel!(statusCode)];
                    if http.as_bool() {
                        let status: isize = msg_send![response, statusCode];
                        if !(200..300).contains(&status) {
                            return finish(Err(format!("HTTP {status}")));
                        }
                    }
                }
                let Some(data) = data.as_ref() else {
                    return finish(Err("no data".into()));
                };
                let length: usize = msg_send![data, length];
                let bytes: *const u8 = msg_send![data, bytes];
                let out = if length == 0 || bytes.is_null() {
                    Vec::new()
                } else {
                    std::slice::from_raw_parts(bytes, length).to_vec()
                };
                finish(Ok(out));
            },
        );
        let task: Retained<AnyObject> =
            msg_send![&*session, dataTaskWithURL: &*nsurl, completionHandler: &*handler];
        let _: () = msg_send![&*task, resume];
    }
}

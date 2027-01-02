//! Secrets in the Keychain of the user: a generic password each, whose service is the id of the app.

use std::ffi::c_void;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool};
use objc2::{class, msg_send};
use objc2_foundation::NSString;
use veka_platform::SystemError;

#[link(name = "Security", kind = "framework")]
unsafe extern "C" {
    static kSecClass: &'static AnyObject;
    static kSecClassGenericPassword: &'static AnyObject;
    static kSecAttrService: &'static AnyObject;
    static kSecAttrAccount: &'static AnyObject;
    static kSecAttrLabel: &'static AnyObject;
    static kSecValueData: &'static AnyObject;
    static kSecReturnData: &'static AnyObject;
    fn SecItemCopyMatching(query: *const AnyObject, result: *mut *mut AnyObject) -> i32;
    fn SecItemAdd(attributes: *const AnyObject, result: *mut *mut AnyObject) -> i32;
    fn SecItemUpdate(query: *const AnyObject, changes: *const AnyObject) -> i32;
    fn SecItemDelete(query: *const AnyObject) -> i32;
    fn SecCopyErrorMessageString(status: i32, reserved: *mut c_void) -> *mut NSString;
}

const NOT_FOUND: i32 = -25300;

fn check(status: i32) -> Result<(), SystemError> {
    if status == 0 {
        return Ok(());
    }
    // SAFETY: a new string, or NULL.
    let said = unsafe { Retained::from_raw(SecCopyErrorMessageString(status, std::ptr::null_mut())) };
    Err(SystemError::Other(said.map_or_else(
        || format!("the Keychain answered {status}"),
        |s| s.to_string(),
    )))
}

/// A mutable dictionary (the same object as a `CFDictionary`).
fn dictionary(entries: &[(&AnyObject, &AnyObject)]) -> Retained<AnyObject> {
    // SAFETY: NSMutableDictionary keeps its values, and copies its keys (texts).
    unsafe {
        let d: Retained<AnyObject> = msg_send![class!(NSMutableDictionary), dictionary];
        for (key, value) in entries {
            let _: () = msg_send![&*d, setObject: *value, forKey: *key];
        }
        d
    }
}

/// What names the secret `key` of `app_id`, with `more`.
fn query(app_id: &str, key: &str, more: &[(&AnyObject, &AnyObject)]) -> Retained<AnyObject> {
    let (service, account) = (NSString::from_str(app_id), NSString::from_str(key));
    // SAFETY: constants of Security.
    let (class_key, password, service_key, account_key) = unsafe {
        (
            kSecClass,
            kSecClassGenericPassword,
            kSecAttrService,
            kSecAttrAccount,
        )
    };
    let mut all: Vec<(&AnyObject, &AnyObject)> = vec![
        (class_key, password),
        (service_key, &service),
        (account_key, &account),
    ];
    all.extend(more);
    dictionary(&all)
}

pub fn secret(app_id: &str, key: &str) -> Result<Option<String>, SystemError> {
    // SAFETY: a query for one item, whose data comes back as an NSData that this function owns.
    unsafe {
        let yes: Retained<AnyObject> = msg_send![class!(NSNumber), numberWithBool: Bool::YES];
        let query = query(app_id, key, &[(kSecReturnData, &yes)]);
        let mut found: *mut AnyObject = std::ptr::null_mut();
        let status = SecItemCopyMatching(&*query, &mut found);
        if status == NOT_FOUND {
            return Ok(None);
        }
        check(status)?;
        let Some(data) = Retained::from_raw(found) else {
            return Ok(Some(String::new()));
        };
        let len: usize = msg_send![&*data, length];
        let mut bytes = vec![0u8; len];
        let _: () = msg_send![&*data, getBytes: bytes.as_mut_ptr().cast::<c_void>(), length: len];
        String::from_utf8(bytes)
            .map(Some)
            .map_err(|_| SystemError::Other("this secret is not a text".into()))
    }
}

/// `None` removes it.
pub fn set_secret(app_id: &str, key: &str, value: Option<&str>) -> Result<(), SystemError> {
    if key.is_empty() {
        return Err(SystemError::Other("a secret needs a name".into()));
    }
    let Some(value) = value else {
        // SAFETY: a query for the items of this name.
        return match unsafe { SecItemDelete(&*query(app_id, key, &[])) } {
            NOT_FOUND => Ok(()),
            status => check(status),
        };
    };
    // SAFETY: NSData copies the bytes; the dictionaries live during the calls.
    unsafe {
        let data: Retained<AnyObject> = msg_send![
            class!(NSData),
            dataWithBytes: value.as_ptr().cast::<c_void>(),
            length: value.len()
        ];
        let status = SecItemUpdate(&*query(app_id, key, &[]), &*dictionary(&[(kSecValueData, &data)]));
        if status != NOT_FOUND {
            return check(status);
        }
        let label = NSString::from_str(app_id);
        let new = query(app_id, key, &[(kSecValueData, &data), (kSecAttrLabel, &label)]);
        check(SecItemAdd(&*new, std::ptr::null_mut()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Needs an unlocked Keychain: `cargo test -p veka-platform-macos -- --ignored`.
    #[test]
    #[ignore]
    fn a_secret_is_kept() {
        let app = format!("dev.veka.test-{}", std::process::id());
        let long = "é".repeat(5000);
        for value in ["s3cret", "", &long] {
            set_secret(&app, "token", Some(value)).unwrap();
            assert_eq!(secret(&app, "token").unwrap().as_deref(), Some(value));
        }
        set_secret(&app, "token", None).unwrap();
        set_secret(&app, "token", None).unwrap();
        assert_eq!(secret(&app, "token"), Ok(None));
    }
}

//! Opening the app when the user logs in (`SMAppService`, macOS 13), listed in System Settings > General >
//! Login Items.

use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject};
use objc2::{class, msg_send};
use objc2_foundation::{NSError, NSString};
use veka_platform::{LoginItemStatus, SystemError};

#[link(name = "ServiceManagement", kind = "framework")]
unsafe extern "C" {}

/// The service of this app; macOS only knows one for an app in a `.app`.
fn service() -> Result<Retained<AnyObject>, SystemError> {
    // SAFETY: NSBundle and SMAppService as documented; the class is looked for first.
    unsafe {
        let bundle: Retained<AnyObject> = msg_send![class!(NSBundle), mainBundle];
        let id: Option<Retained<NSString>> = msg_send![&*bundle, bundleIdentifier];
        if id.is_none() {
            return Err(SystemError::Unavailable(
                "only an app packaged in a .app can open at login",
            ));
        }
        let class = AnyClass::get(c"SMAppService")
            .ok_or(SystemError::Unavailable("opening at login needs macOS 13"))?;
        Ok(msg_send![class, mainAppService])
    }
}

fn status(service: &AnyObject) -> LoginItemStatus {
    // SAFETY: `status` is an NSInteger.
    let status: isize = unsafe { msg_send![service, status] };
    match status {
        1 => LoginItemStatus::Enabled,
        2 => LoginItemStatus::NeedsApproval,
        _ => LoginItemStatus::Disabled,
    }
}

pub fn login_item() -> LoginItemStatus {
    service().map(|s| status(&s)).unwrap_or_default()
}

pub fn set_login_item(on: bool) -> Result<(), SystemError> {
    let service = service()?;
    match (status(&service), on) {
        (LoginItemStatus::Enabled, true) | (LoginItemStatus::Disabled, false) => return Ok(()),
        _ => {}
    }
    // SAFETY: both methods give an NSError when they fail.
    let done: Result<(), Retained<NSError>> = unsafe {
        if on {
            msg_send![&*service, registerAndReturnError: _]
        } else {
            msg_send![&*service, unregisterAndReturnError: _]
        }
    };
    if on && status(&service) == LoginItemStatus::NeedsApproval {
        return Err(SystemError::NeedsApproval);
    }
    done.map_err(|e| SystemError::Other(e.localizedDescription().to_string()))
}

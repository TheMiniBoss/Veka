//! Opening the app when the user logs in: a value of the `Run` key of the registry, which Windows lists in
//! Settings > Apps > Startup.

use veka_platform::{LoginItemStatus, SystemError};
use windows::Win32::System::Registry::REG_SZ;

use crate::registry;

const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
/// What the user chose in the settings: an odd first byte turns the entry off.
const APPROVED: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run";

/// The command line of this program, as the `Run` key wants it.
fn command() -> Result<Vec<u8>, SystemError> {
    let exe = std::env::current_exe().map_err(|e| SystemError::Other(e.to_string()))?;
    Ok(registry::text(&format!("\"{}\"", exe.display())))
}

/// Whether Windows opens this program at login, under the name `app_id`.
pub fn login_item(app_id: &str) -> LoginItemStatus {
    let mine = command().ok();
    if mine.is_none() || registry::read(RUN, app_id) != mine {
        return LoginItemStatus::Disabled;
    }
    match registry::read(APPROVED, app_id).and_then(|v| v.first().copied()) {
        Some(b) if b & 1 == 1 => LoginItemStatus::NeedsApproval,
        _ => LoginItemStatus::Enabled,
    }
}

/// Opens this program at login, or no longer.
pub fn set_login_item(app_id: &str, on: bool) -> Result<(), SystemError> {
    if !on {
        return registry::remove(RUN, app_id);
    }
    registry::write(RUN, app_id, REG_SZ, &command()?)?;
    match login_item(app_id) {
        LoginItemStatus::NeedsApproval => Err(SystemError::NeedsApproval),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Registry::REG_BINARY;

    #[test]
    fn the_app_opens_at_login_unless_the_user_refuses() {
        let app = format!("veka-test-login-{}", std::process::id());
        assert_eq!(login_item(&app), LoginItemStatus::Disabled);
        set_login_item(&app, true).unwrap();
        assert_eq!(login_item(&app), LoginItemStatus::Enabled);
        registry::write(APPROVED, &app, REG_BINARY, &[3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]).unwrap();
        assert_eq!(login_item(&app), LoginItemStatus::NeedsApproval);
        assert_eq!(set_login_item(&app, true), Err(SystemError::NeedsApproval));
        set_login_item(&app, false).unwrap();
        set_login_item(&app, false).unwrap();
        assert_eq!(login_item(&app), LoginItemStatus::Disabled);
        registry::remove(APPROVED, &app).unwrap();
    }
}

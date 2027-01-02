//! Plugs the services of the system in: global shortcuts, opening at login, the icon of the app, secrets. On
//! Linux, `veka-ui` keeps them in memory.

/// `app`: this program is a Veka app, with its own event loop. A view in a host (a game engine, a window of
/// another toolkit) leaves the shortcuts and the icon to it.
#[cfg(any(windows, target_os = "macos"))]
pub(crate) fn install(app: bool) {
    veka_ui::set_system_services(Some(std::rc::Rc::new(native::System { app })));
}

#[cfg(not(any(windows, target_os = "macos")))]
pub(crate) fn install(_app: bool) {}

#[cfg(any(windows, target_os = "macos"))]
mod native {
    #[cfg(target_os = "macos")]
    use veka_platform_macos as os;
    #[cfg(windows)]
    use veka_platform_windows as os;
    use veka_ui::{AppProgress, LoginItemStatus, SystemError, SystemServices};

    const HOST: SystemError = SystemError::Unavailable("only in an app run by Veka, not in a host");

    pub(super) struct System {
        pub(super) app: bool,
    }

    /// Run while it is written (`cargo run`, `veka run`): this program is not the app the user will have.
    fn in_development() -> bool {
        std::env::var_os("CARGO").is_some()
            || std::env::current_exe().is_ok_and(|p| {
                p.file_stem()
                    .is_some_and(|s| s.eq_ignore_ascii_case("veka") || s.eq_ignore_ascii_case("VekaPlayer"))
            })
    }

    impl SystemServices for System {
        fn register_shortcut(
            &self,
            id: u32,
            key: veka_foundation::Key,
            modifiers: veka_foundation::Modifiers,
        ) -> Result<(), SystemError> {
            if !self.app {
                return Err(HOST);
            }
            os::register_hotkey(id, key, modifiers)
        }

        fn unregister_shortcut(&self, id: u32) {
            os::unregister_hotkey(id);
        }

        fn login_item(&self) -> LoginItemStatus {
            if !self.app || in_development() {
                return LoginItemStatus::Disabled;
            }
            #[cfg(windows)]
            return os::login_item(&app_id());
            #[cfg(target_os = "macos")]
            os::login_item()
        }

        fn set_login_item(&self, on: bool) -> Result<(), SystemError> {
            if !self.app {
                return Err(HOST);
            }
            if in_development() {
                return Err(SystemError::Unavailable(
                    "opening at login needs the built app, not `cargo run` or `veka run`",
                ));
            }
            #[cfg(windows)]
            return os::set_login_item(&app_id(), on);
            #[cfg(target_os = "macos")]
            os::set_login_item(on)
        }

        fn set_badge(&self, label: &str) {
            if self.app {
                os::set_app_badge(label);
            }
        }

        fn set_progress(&self, progress: Option<AppProgress>) {
            if self.app {
                os::set_app_progress(progress);
            }
        }

        fn secret(&self, app_id: &str, key: &str) -> Result<Option<String>, SystemError> {
            os::secret(app_id, key)
        }

        fn set_secret(&self, app_id: &str, key: &str, value: Option<&str>) -> Result<(), SystemError> {
            os::set_secret(app_id, key, value)
        }
    }

    #[cfg(windows)]
    fn app_id() -> String {
        veka_ui::app_id().unwrap_or_else(|| "veka".into())
    }
}

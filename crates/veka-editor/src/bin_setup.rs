//! The Windows setup front end. Only xtask's final build embeds the installer.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(windows)]
mod setup {
    use std::{
        cell::Cell,
        ffi::OsString,
        os::windows::ffi::{OsStrExt, OsStringExt},
        path::{Path, PathBuf},
        process::Command,
        rc::Rc,
        sync::{Arc, Mutex},
    };
    use veka::lang::{System, Val};
    use veka::prelude::*;

    #[cfg(veka_packaged)]
    const ENGINE: &[u8] = include_bytes!(env!("VEKA_SETUP_ENGINE"));
    #[cfg(not(veka_packaged))]
    const ENGINE: &[u8] = &[];

    // The engine resolves previous installations, user scope and custom paths.
    // Read its selected directory before removing the temporary setup files.
    fn installed_veka(inf: &Path) -> Option<PathBuf> {
        use windows::{
            Win32::System::WindowsProgramming::GetPrivateProfileStringW,
            core::{PCWSTR, w},
        };
        let name: Vec<_> = inf.as_os_str().encode_wide().chain([0]).collect();
        let mut buf = vec![0u16; 32768];
        // SAFETY: name is NUL terminated, and the output slice lives through the call.
        let len = unsafe {
            GetPrivateProfileStringW(
                w!("Setup"),
                w!("Dir"),
                PCWSTR::null(),
                Some(&mut buf),
                PCWSTR(name.as_ptr()),
            )
        } as usize;
        let dir = PathBuf::from(OsString::from_wide(&buf[..len]));
        let exe = dir.join("Veka.exe");
        (dir.is_absolute() && exe.is_file()).then_some(exe)
    }

    fn engine(args: &[OsString], interactive: bool) -> std::io::Result<(i32, Option<PathBuf>)> {
        if ENGINE.is_empty() {
            return Err(std::io::Error::other(
                "Preview build. Run cargo xtask package to build setup.",
            ));
        }
        let dir = tempfile::Builder::new().prefix("VekaSetup-").tempdir()?;
        let exe = dir.path().join("Setup.exe");
        std::fs::write(&exe, ENGINE)?;
        let inf = dir.path().join("install.inf");
        let mut cmd = Command::new(exe);
        cmd.args(args);
        if interactive {
            let mut save = OsString::from("/SAVEINF=");
            save.push(&inf);
            cmd.arg(save);
        }
        let status = cmd.status()?;
        let veka = if interactive && status.success() {
            installed_veka(&inf)
        } else {
            None
        };
        Ok((status.code().unwrap_or(1), veka))
    }

    fn flag(request: &Val, key: &str) -> bool {
        request.get(key).and_then(|v| v.as_bool()).unwrap_or_default()
    }

    fn arguments(request: &Val) -> Vec<OsString> {
        let mut args = vec![OsString::from(if flag(request, "french") {
            "/LANG=french"
        } else {
            "/LANG=english"
        })];
        let scope = if flag(request, "allUsers") {
            "/ALLUSERS"
        } else {
            "/CURRENTUSER"
        };
        args.extend([scope, "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"].map(OsString::from));
        let path = if flag(request, "path") {
            "addtopath"
        } else {
            "!addtopath"
        };
        let desktop = if flag(request, "desktop") {
            "desktopicon"
        } else {
            "!desktopicon"
        };
        args.push(format!("/TASKS={path},{desktop}").into());
        if let Some(Val::Str(dir)) = request.get("folder")
            && !dir.is_empty()
        {
            args.push(format!("/DIR={dir}").into());
        }
        args
    }

    /// Veka's updater runs `VekaSetup.exe /SILENT … /relaunch=yes`. Older editors send the same list, so
    /// this is how setup recognises an update and shows it with the Veka design.
    fn is_update(cli: &[OsString]) -> bool {
        cli.iter().any(|a| a.eq_ignore_ascii_case("/relaunch=yes"))
    }

    /// The updater's arguments for the engine: Veka Setup draws the progress, so Inno stays hidden.
    fn update_arguments(cli: &[OsString]) -> Vec<OsString> {
        cli.iter()
            .map(|a| {
                if a.eq_ignore_ascii_case("/SILENT") {
                    OsString::from("/VERYSILENT")
                } else {
                    a.clone()
                }
            })
            .collect()
    }

    #[derive(Default)]
    enum Phase {
        #[default]
        Ready,
        Working,
        Done(Option<PathBuf>),
        Failed(String),
    }

    #[derive(Default)]
    struct Host(Arc<Mutex<Phase>>, bool);
    impl System for Host {
        fn call(&self, name: &str, args: &[Val]) -> Option<Result<Val, String>> {
            match name {
                "appVersion" => Some(Ok(Val::from(veka::version::display()))),
                "updateStatus" => {
                    let phase = self.0.lock().unwrap();
                    let (state, message) = match &*phase {
                        Phase::Ready => ("ready", ""),
                        Phase::Working => ("working", ""),
                        Phase::Done(_) => ("done", ""),
                        Phase::Failed(e) => ("failed", e.as_str()),
                    };
                    Some(Ok(Val::record([
                        ("state", Val::from(state)),
                        ("message", Val::from(message)),
                        ("mode", Val::from(if self.1 { "update" } else { "install" })),
                    ])))
                }
                _ => veka_editor::launch_art(name, args),
            }
        }
    }

    /// Runs the engine on a thread and reports the result to the view.
    fn run_engine(
        state: Arc<Mutex<Phase>>,
        wake: veka::app::Refresher,
        args: Vec<OsString>,
        fr: bool,
        interactive: bool,
        preview: bool,
    ) {
        std::thread::spawn(move || {
            let status = if preview {
                std::thread::sleep(std::time::Duration::from_secs(2));
                Ok((0, None))
            } else {
                engine(&args, interactive)
            };
            let result = match status {
                Ok((0, veka)) => Phase::Done(veka),
                Ok((2 | 5, _)) => Phase::Ready,
                Ok((code, _)) => Phase::Failed(if fr {
                    format!("Échec de l’installation ({code}). Vérifie le dossier et les droits d’accès.")
                } else {
                    format!("Setup failed ({code}). Check the folder and permissions.")
                }),
                Err(e) => Phase::Failed(e.to_string()),
            };
            *state.lock().unwrap() = result;
            wake.refresh();
        });
    }

    pub fn run() -> Result<i32, Box<dyn std::error::Error>> {
        // The updater and unattended deployments keep the original argument list and exit code.
        let cli = std::env::args_os().skip(1).collect::<Vec<_>>();
        let preview = cli == ["--preview"];
        let update = is_update(&cli);
        if !cli.is_empty() && !preview && (!update || ENGINE.is_empty()) {
            return Ok(engine(&cli, false)?.0);
        }
        veka::app::warm_up(false);
        // Setup speaks the language of Windows, as Veka does (`VEKA_LOCALE`: another one, to try it).
        let french = std::env::var("VEKA_LOCALE")
            .unwrap_or_else(|_| veka_platform_windows::read_locale().identifier)
            .starts_with("fr");
        let host = Rc::new(Host(Arc::default(), update));
        let mut app = App::new().hot_reload(false).host_system(host.clone());
        let wake = app.refresher();
        let title = if preview || ENGINE.is_empty() {
            "Veka Setup (preview)"
        } else {
            "Veka Setup"
        };
        let window = veka_editor::floating_window(title, 880., 584.)
            // The color of the scene, before its first frame.
            .first_color(Color::hex(0x0C1736));
        let source = [
            veka_editor::AURORA_VK,
            include_str!("../../../installer/windows/setup.vk"),
        ]
        .join("\n");
        let program = app.window_vk_source(window, &source, "Setup");
        if program.errors().iter().any(|e| e.is_error()) {
            return Err(format!("{:?}", program.errors()).into());
        }
        program.set_model(Val::record([("french", Val::Bool(french))]));
        let launch = Rc::new(Cell::new(false));
        let choice = launch.clone();
        let result = host.0.clone();
        let start = {
            let state = host.0.clone();
            move |args: Vec<OsString>, fr: bool, interactive: bool| {
                let mut phase = state.lock().unwrap();
                if !matches!(*phase, Phase::Ready | Phase::Failed(_)) {
                    return;
                }
                *phase = Phase::Working;
                drop(phase);
                wake.refresh();
                run_engine(state.clone(), wake.clone(), args, fr, interactive, preview);
            }
        };
        // An update starts at once: there is nothing to choose.
        if update {
            start(update_arguments(&cli), french, false);
        }
        program.on_event(move |_, event, request| {
            if event == "finish" {
                choice.set(request.as_bool() == Some(true));
                return;
            }
            if event != "install" {
                return;
            }
            if update {
                start(update_arguments(&cli), flag(request, "french"), false);
            } else {
                start(arguments(request), flag(request, "french"), true);
            }
        });
        app.run()?;
        if launch.get()
            && !preview
            && !update
            && let Phase::Done(veka) = &*result.lock().unwrap()
        {
            let opened = veka
                .as_ref()
                .is_some_and(|path| Command::new(path).spawn().is_ok());
            if !opened {
                use windows::{
                    Win32::UI::WindowsAndMessaging::{MB_ICONWARNING, MessageBoxW},
                    core::w,
                };
                // SAFETY: both strings are static and NUL terminated.
                unsafe {
                    MessageBoxW(
                        None,
                        w!("Open Veka from the Start menu."),
                        w!("Veka Setup"),
                        MB_ICONWARNING,
                    );
                }
            }
        }
        Ok(0)
    }

    #[test]
    fn launch_uses_the_directory_saved_by_setup() {
        let temp = tempfile::tempdir().unwrap();
        let inf = temp.path().join("install.inf");
        let dir = temp.path().join("Veka test");
        std::fs::create_dir(&dir).unwrap();
        let config = format!("[Setup]\r\nDir={}\r\n", dir.display());
        let bytes: Vec<_> = std::iter::once(0xfeff)
            .chain(config.encode_utf16())
            .flat_map(u16::to_le_bytes)
            .collect();
        std::fs::write(&inf, bytes).unwrap();
        assert_eq!(installed_veka(&inf), None);
        let exe = dir.join("Veka.exe");
        std::fs::write(&exe, []).unwrap();
        assert_eq!(installed_veka(&inf), Some(exe));
    }

    #[test]
    fn an_update_hides_inno_behind_veka_setup() {
        let cli = [
            "/SILENT",
            "/SUPPRESSMSGBOXES",
            "/NORESTART",
            "/relaunch=yes",
            "/CURRENTUSER",
        ]
        .map(OsString::from);
        assert!(is_update(&cli));
        assert!(!is_update(&["/SILENT", "/NORESTART"].map(OsString::from)));
        assert_eq!(
            update_arguments(&cli),
            [
                "/VERYSILENT",
                "/SUPPRESSMSGBOXES",
                "/NORESTART",
                "/relaunch=yes",
                "/CURRENTUSER"
            ]
            .map(OsString::from)
        );
    }

    #[test]
    fn options_are_forwarded_as_separate_arguments() {
        let args = arguments(&Val::record([
            ("path", Val::Bool(true)),
            ("desktop", Val::Bool(false)),
            ("launch", Val::Bool(true)),
            ("folder", Val::from("C:/Mes applications/Veka")),
            ("french", Val::Bool(true)),
        ]));
        assert_eq!(
            args,
            [
                "/LANG=french",
                "/CURRENTUSER",
                "/VERYSILENT",
                "/SUPPRESSMSGBOXES",
                "/NORESTART",
                "/TASKS=addtopath,!desktopicon",
                "/DIR=C:/Mes applications/Veka",
            ]
            .map(OsString::from)
        );
    }
}

#[cfg(windows)]
fn main() {
    match setup::run() {
        Ok(code) => std::process::exit(code),
        Err(e) => {
            eprintln!("Veka Setup: {e}");
            std::process::exit(1);
        }
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Veka Setup is for Windows. Use the disk image on macOS.");
}

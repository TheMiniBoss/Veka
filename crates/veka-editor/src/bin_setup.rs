//! The Windows setup front end. Only xtask's final build embeds the installer.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(windows)]
mod setup {
    use std::{
        ffi::OsString,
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

    fn engine(args: &[OsString]) -> std::io::Result<i32> {
        if ENGINE.is_empty() {
            return Err(std::io::Error::other(
                "Preview build. Run cargo xtask package to build setup.",
            ));
        }
        let dir = tempfile::Builder::new().prefix("VekaSetup-").tempdir()?;
        let exe = dir.path().join("Setup.exe");
        std::fs::write(&exe, ENGINE)?;
        let status = Command::new(exe).args(args).status()?;
        Ok(status.code().unwrap_or(1))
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
        if flag(request, "advanced") {
            return args;
        }
        args.extend(["/CURRENTUSER", "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"].map(OsString::from));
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
        if flag(request, "launch") {
            args.push("/relaunch=yes".into());
        }
        args
    }

    #[derive(Default)]
    enum Phase {
        #[default]
        Ready,
        Working,
        Done,
        Failed(String),
    }

    #[derive(Default)]
    struct Host(Arc<Mutex<Phase>>);
    impl System for Host {
        fn call(&self, name: &str, args: &[Val]) -> Option<Result<Val, String>> {
            match name {
                "appVersion" => Some(Ok(Val::from(veka::version::display()))),
                "updateStatus" => {
                    let phase = self.0.lock().unwrap();
                    let (state, message) = match &*phase {
                        Phase::Ready => ("ready", ""),
                        Phase::Working => ("working", ""),
                        Phase::Done => ("done", ""),
                        Phase::Failed(e) => ("failed", e.as_str()),
                    };
                    Some(Ok(Val::record([
                        ("state", Val::from(state)),
                        ("message", Val::from(message)),
                    ])))
                }
                _ => veka_editor::launch_art(name, args),
            }
        }
    }

    pub fn run() -> Result<i32, Box<dyn std::error::Error>> {
        // The updater and unattended deployments keep the original argument list and exit code.
        let cli = std::env::args_os().skip(1).collect::<Vec<_>>();
        let preview = cli == ["--preview"];
        if !cli.is_empty() && !preview {
            return Ok(engine(&cli)?);
        }
        let host = Rc::new(Host::default());
        let mut app = App::new().hot_reload(false).host_system(host.clone());
        let wake = app.refresher();
        let title = if preview || ENGINE.is_empty() {
            "Veka Setup (preview)"
        } else {
            "Veka Setup"
        };
        let window = Window::new(title).size(Size::new(880., 584.)).resizable(false);
        let source = [
            veka_editor::AURORA_VK,
            include_str!("../../../installer/windows/setup.vk"),
        ]
        .join("\n");
        let program = app.window_vk_source(window, &source, "Setup");
        if program.errors().iter().any(|e| e.is_error()) {
            return Err(format!("{:?}", program.errors()).into());
        }
        program.on_event(move |_, event, request| {
            if event != "install" {
                return;
            }
            let mut phase = host.0.lock().unwrap();
            if !matches!(*phase, Phase::Ready | Phase::Failed(_)) {
                return;
            }
            *phase = Phase::Working;
            drop(phase);
            wake.refresh();
            let state = host.0.clone();
            let wake = wake.clone();
            let args = arguments(request);
            let fr = flag(request, "french");
            std::thread::spawn(move || {
                let status = if preview {
                    std::thread::sleep(std::time::Duration::from_secs(2));
                    Ok(0)
                } else {
                    engine(&args)
                };
                let result = match status {
                    Ok(0) => Phase::Done,
                    Ok(2 | 5) => Phase::Ready,
                    Ok(code) => Phase::Failed(if fr {
                        format!("Échec de l’installation ({code}). Vérifiez le dossier ou choisissez Avancé.")
                    } else {
                        format!("Setup failed ({code}). Check the folder or choose Advanced.")
                    }),
                    Err(e) => Phase::Failed(e.to_string()),
                };
                *state.lock().unwrap() = result;
                wake.refresh();
            });
        });
        app.run()?;
        Ok(0)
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
                "/relaunch=yes"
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

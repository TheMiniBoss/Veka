//! `cargo xtask drive`: starts a development build of a Veka app and tests it by commands, without the
//! mouse, the keyboard or the screen of the computer (`Docs/TEST_DRIVER.md`). The app side is
//! `crates/veka-app/src/drive`.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const HELP: &str = "\
cargo xtask drive [--session NAME] <command>

  start hub | editor | example NAME | vk FILE  [--locale fr-FR] [--real-data] [-- ARGUMENTS]
                         builds the app and opens it, with settings and projects of its own
                         (--real-data: those of the user), in English unless --locale
  stop                   closes it (ends it after 5 s)
  log                    what it wrote

  windows                the open windows; [--window ID|TITLE] before a command chooses one
  screens [SCREEN…]      the screens; with x,y,width,height,scale for each: as if the computer had these
  tree                   the views, with their names, states and places
  click VIEW [KEYS]      also double-click, right-click; KEYS held: shift, cmd+shift…
  move VIEW              press VIEW and release VIEW: a click in two times
  drag FROM TO [MS]      in 300 ms
  scroll VIEW DX DY      in points, DY > 0 towards the bottom
  pinch VIEW DELTA       0.1: 10 % bigger
  rotate VIEW DEGREES    two fingers turning, clockwise
  drop VIEW FILE…        files dropped from another app
  key KEY…               return, escape, cmd+s, shift+tab, leftArrow…
  type TEXT              in the field that has the focus
  menu [PATH]            the lines of the menu bar, or runs one: \"File > Save\"
  panel [FILE|cancel]    the answer to the next Open or Save panel; alone: what was asked
  resize 900x600         answers the size the window got
  window ACTION          front, minimize, zoom, fullscreen, close
  active on|off          drawn as the window in front, or behind
  appearance OPTION…     light, dark, reduce-motion, reduce-transparency, increase-contrast
  wait MS | settle       lets the animations go, or end
  shot FILE.png [--now]  the window's picture (--now: without waiting for the animations)

A VIEW is a name of `tree` (its identifier, its label or its text; #2 for the second one) or a place: 120,45.";

pub fn drive(args: &[String]) -> ExitCode {
    match run(args) {
        Ok(text) => {
            if !text.is_empty() {
                println!("{text}");
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("✗ {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> Result<String, String> {
    let mut args = args.to_vec();
    let mut name = "default".to_string();
    if args.first().is_some_and(|a| a == "--session") && args.len() > 1 {
        name = args[1].clone();
        args.drain(..2);
    }
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err("a session name is made of letters, digits, - and _".into());
    }
    let session = Session {
        folder: target().join("drive").join(name),
    };
    match args.first().map(String::as_str) {
        None | Some("help") => Ok(HELP.into()),
        Some("start") => session.start(&args[1..]),
        Some("stop") => session.stop(),
        Some("log") => std::fs::read_to_string(session.folder.join("log.txt")).map_err(|e| e.to_string()),
        Some("shot") if args.len() > 1 => {
            // The app does not run in this folder.
            args[1] = absolute(&args[1])?;
            session.send(&args)
        }
        Some("drop") if args.len() > 2 => {
            for file in &mut args[2..] {
                *file = absolute(file)?;
            }
            session.send(&args)
        }
        Some("panel") if args.len() == 2 && args[1] != "cancel" => {
            args[1] = absolute(&args[1])?;
            session.send(&args)
        }
        Some("--window") if args.get(2).is_some_and(|c| c == "shot") && args.len() > 3 => {
            args[3] = absolute(&args[3])?;
            session.send(&args)
        }
        Some(_) => session.send(&args),
    }
}

fn absolute(file: &str) -> Result<String, String> {
    std::path::absolute(file)
        .map(|p| p.to_string_lossy().into_owned())
        .map_err(|e| format!("{file}: {e}"))
}

fn target() -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| crate::root().join("target"), PathBuf::from)
}

struct Session {
    /// `box/` (commands and answers), `home/` (the app's settings and projects), `log.txt`.
    folder: PathBuf,
}

impl Session {
    fn requests(&self) -> PathBuf {
        self.folder.join("box")
    }

    /// The app keeps this file fresh while it runs; its text is its process id.
    fn alive(&self) -> bool {
        std::fs::metadata(self.requests().join("ready"))
            .and_then(|m| m.modified())
            .is_ok_and(|t| t.elapsed().is_ok_and(|age| age < Duration::from_secs(3)))
    }

    fn start(&self, args: &[String]) -> Result<String, String> {
        if self.alive() {
            return Err("an app is already open in this session: `stop` it, or use --session NAME".into());
        }
        let split = args.iter().position(|a| a == "--").unwrap_or(args.len());
        let (what, extra) = args.split_at(split);
        let real_data = what.iter().any(|a| a == "--real-data");
        // The same names on every computer, whatever its language.
        let mut locale = "en-US".to_string();
        let mut what = what.to_vec();
        if let Some(i) = what.iter().position(|a| a == "--locale") {
            locale = what.get(i + 1).cloned().ok_or("--locale fr-FR")?;
            what.drain(i..i + 2);
        }
        let what: Vec<&str> = what
            .iter()
            .map(String::as_str)
            .filter(|a| *a != "--real-data")
            .collect();
        let mut app_args: Vec<String> = Vec::new();
        let (package, kind, program) = match what.as_slice() {
            ["hub"] => ("veka-hub", "--bin", "VekaHub"),
            ["editor"] => ("veka-editor", "--bin", "VekaEditor"),
            ["example", name] => ("veka", "--example", *name),
            ["vk", file] => {
                app_args.push(absolute(file)?);
                ("veka-run", "--bin", "veka-run")
            }
            _ => return Err("start hub | editor | example NAME | vk FILE".into()),
        };
        app_args.extend(extra.iter().skip(1).cloned());
        let built = crate::cargo()
            .args(["build", "-q", "-p", package, kind, program])
            .current_dir(crate::root())
            .status()
            .map_err(|e| e.to_string())?;
        if !built.success() {
            return Err(format!("{program} does not build"));
        }

        let requests = self.requests();
        // The commands of an app that ended badly.
        let _ = std::fs::remove_dir_all(&requests);
        private_dir(&requests)?;
        let log = std::fs::File::create(self.folder.join("log.txt")).map_err(|e| e.to_string())?;
        let mut path = target().join("debug");
        if kind == "--example" {
            path.push("examples");
        }
        path.push(format!("{program}{}", std::env::consts::EXE_SUFFIX));
        let mut app = Command::new(&path);
        app.args(&app_args)
            .env("VEKA_DRIVE", &requests)
            .env("VEKA_LOCALE", locale)
            .stdin(Stdio::null())
            .stdout(log.try_clone().map_err(|e| e.to_string())?)
            .stderr(log);
        // `cargo run` would say so: notifications go to the log, not to the screen.
        app.env("CARGO", "1");
        if !real_data {
            let home = self.folder.join("home");
            std::fs::create_dir_all(home.join("Documents")).map_err(|e| e.to_string())?;
            for (key, folder) in [
                ("HOME", ""),
                ("USERPROFILE", ""),
                ("APPDATA", "AppData/Roaming"),
                ("LOCALAPPDATA", "AppData/Local"),
                ("XDG_CONFIG_HOME", ".config"),
                ("XDG_DATA_HOME", ".local/share"),
                ("VEKA_LIBRARY", "Library-of-packages"),
            ] {
                app.env(key, home.join(folder));
            }
            app.env_remove("VEKA_DATA");
        }
        let mut child = app.spawn().map_err(|e| format!("{}: {e}", path.display()))?;
        let start = Instant::now();
        while !self.alive() {
            if let Ok(Some(status)) = child.try_wait() {
                return Err(format!("the app ended ({status}):\n{}", self.log()));
            }
            if start.elapsed() > Duration::from_secs(60) {
                let _ = child.kill();
                return Err(format!("no window after 60 s:\n{}", self.log()));
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        self.send(&["windows".into()])
    }

    fn log(&self) -> String {
        std::fs::read_to_string(self.folder.join("log.txt")).unwrap_or_default()
    }

    /// Gives a command to the app and waits for its answer.
    fn send(&self, words: &[String]) -> Result<String, String> {
        if !self.alive() {
            return Err("no app is open in this session: `cargo xtask drive start hub`".into());
        }
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
        let request = self
            .requests()
            .join(format!("{:024}-{}.req", now.as_nanos(), std::process::id()));
        // Written aside, then renamed: never read half written.
        let part = request.with_extension("new");
        std::fs::write(&part, serde_json::json!(words).to_string())
            .and_then(|()| std::fs::rename(&part, &request))
            .map_err(|e| e.to_string())?;
        let answer = request.with_extension("res");
        loop {
            if let Ok(text) = std::fs::read_to_string(&answer) {
                let _ = std::fs::remove_file(&answer);
                let json: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
                let text = json["text"].as_str().unwrap_or_default().to_string();
                return if json["ok"] == true { Ok(text) } else { Err(text) };
            }
            if !self.alive() {
                return Err(format!("the app ended before it answered:\n{}", self.log()));
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn stop(&self) -> Result<String, String> {
        if !self.alive() {
            return Ok("no app is open".into());
        }
        let ready = self.requests().join("ready");
        let pid = std::fs::read_to_string(&ready).map_err(|e| e.to_string())?;
        // It may end before it answers.
        let _ = self.send(&["quit".into()]);
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(5) {
            if !ready.exists() {
                return Ok("closed".into());
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        if !self.alive() {
            return Ok("closed".into());
        }
        // The app writes its own id, and still does: this is the process `start` opened.
        let mut kill = if cfg!(windows) {
            let mut c = Command::new("taskkill");
            c.args(["/F", "/PID"]);
            c
        } else {
            Command::new("kill")
        };
        let killed = kill.arg(pid.trim()).stdout(Stdio::null()).status();
        match killed {
            Ok(s) if s.success() => {
                // Ended this way it leaves the file, which `start` would take for an app still open.
                let _ = std::fs::remove_file(&ready);
                Ok("ended: it did not close by itself (a question in a window?)".into())
            }
            _ => Err(format!("process {pid} does not end")),
        }
    }
}

/// A new folder only this user can open: what is written there drives the app.
fn private_dir(folder: &Path) -> Result<(), String> {
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o700))
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

//! The test driver (`cargo xtask drive`), on a whole app in its own process: a window without a screen on
//! Linux, a real one on Windows. macOS wants its windows on the main thread, which a test does not have.
#![cfg(all(debug_assertions, not(target_os = "macos")))]

use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::{Duration, Instant};

use veka_app::{App, Chrome, Size, Window, WindowLevel};
use veka_ui::prelude::{Button, Shared, State, Text, VStack, View, component};
use veka_ui::{Rect, window};

const APP: &str = r#"
view Main {
    @State var name = ""
    @State var message = "Nothing yet"
    @State var on = false
    @State var volume = 0.0
    @State var leaving = false

    VStack(alignment: .leading, spacing: 12) {
        Text(message)
        TextField("Name", text: $name)
            .accessibilityIdentifier("name")
            .onSubmit { message = "Hello \(name)" }
        Toggle("Sound", isOn: $on)
        Slider(value: $volume, in: 0...100)
            .accessibilityIdentifier("volume")
            .frame(width: 200)
        Button("Open") {
            let file = openFileDialog(["txt"])
            message = "Opened \(file)"
        }
        HStack(spacing: 12) {
            Button("Same") { message = "First" }
            Button("Same") { message = "Second" }
        }
        VStack {
            Button("Stop") { message = "Stopped" }
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel("Stop")
        Button("Leave") { leaving = true }
        Text("Right here")
            .contextMenu {
                Button("Rename") { message = "Renamed" }
            }
    }
    .padding(24)
    // Runs while the next frame is built, after the click.
    .onChange(of: leaving) { dismissWindow() }
}
"#;

/// Not a test of its own: the app, in the process [`Driven::start`] opens.
#[test]
fn driven_app() {
    if std::env::var_os("VEKA_DRIVE").is_none() {
        return;
    }
    if std::env::var_os("VEKA_TEST_DOCK").is_some() {
        return dock_app();
    }
    let mut app = App::new().hot_reload(false);
    let window = Window::new("Driven")
        .size(Size::new(480.0, 480.0))
        .min_size(Size::new(300.0, 300.0));
    let program = app.window_vk_source(window, APP, "Main");
    assert!(program.errors().is_empty(), "{:?}", program.errors());
    app.run().unwrap();
}

/// A window with its commands, and a dock moved, hidden and shown by its name.
fn dock_app() {
    fn main_view() -> impl View {
        VStack![
            Button("Move", || window::set_window_frame(
                "dock",
                Rect::new(40.0, 60.0, 500.0, 90.0)
            )),
            Button("Hide", || window::hide_window("dock")),
            Button("Show", || window::show_window("dock")),
            Button("Close", || window::dismiss_window_id("dock")),
            component(others),
        ]
        // Asked while a frame is built, without any input.
        .on_appear(|| {
            window::set_window_frame("dock", Rect::new(25.0, 30.0, 400.0, 80.0));
            // Another thread changes what a view reads.
            COUNT.with(|c| {
                let remote = c.remote();
                std::thread::spawn(move || remote.update(|n| *n += 7));
            });
        })
    }
    thread_local! {
        static COUNT: Shared<i32> = Shared::new(0);
    }
    fn others() -> impl View {
        let seen = COUNT.with(|c| c.get());
        VStack![
            Text(format!("Counted {seen}")),
            Text(format!("{} screens", window::screens().len())),
        ]
    }
    fn dock_view() -> impl View {
        let count = State::new(0);
        Button(format!("Clicked {}", count.get()), move || {
            count.update(|c| *c += 1)
        })
    }
    let main = Window::new("Main").size(Size::new(300.0, 300.0));
    let dock = Window::new("Dock")
        .id("dock")
        .size(Size::new(400.0, 80.0))
        .chrome(Chrome::custom())
        .position(veka_ui::Point::new(20.0, 30.0))
        .level(WindowLevel::Floating)
        .activates(false)
        .in_task_switcher(false)
        .visible(false);
    App::new()
        .window_with(main, main_view)
        .window_with(dock, dock_view)
        // At the bottom of the last screen.
        .on_screens_change(|screens| {
            if let Some(s) = screens.last() {
                let f = s.frame;
                window::set_window_frame_on("dock", s, Rect::new(f.x(), f.max_y() - 80.0, 450.0, 80.0));
            }
        })
        .run()
        .unwrap();
}

struct Driven {
    app: Child,
    folder: PathBuf,
    sent: usize,
}

impl Driven {
    fn start(name: &str) -> Self {
        Self::start_with(name, &[])
    }

    fn start_with(name: &str, env: &[(&str, &str)]) -> Self {
        let folder = std::env::temp_dir().join(format!("veka-drive-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let app = Command::new(std::env::current_exe().unwrap())
            .args(["driven_app", "--exact", "--nocapture"])
            .env("VEKA_DRIVE", &folder)
            .envs(env.iter().copied())
            .spawn()
            .unwrap();
        Driven { app, folder, sent: 0 }
    }

    /// Writes the request, and gives the file its answer comes in.
    fn post(&mut self, words: &[&str]) -> PathBuf {
        self.sent += 1;
        let request = self.folder.join(format!("{:04}.req", self.sent));
        let part = request.with_extension("new");
        std::fs::write(&part, serde_json::json!(words).to_string()).unwrap();
        std::fs::rename(&part, &request).unwrap();
        request.with_extension("res")
    }

    /// Waits for the app to end by itself.
    fn ends(&mut self) {
        let start = Instant::now();
        let status = loop {
            if let Some(s) = self.app.try_wait().unwrap() {
                break s;
            }
            assert!(start.elapsed() < Duration::from_secs(20), "the app does not quit");
            std::thread::sleep(Duration::from_millis(20));
        };
        assert!(status.success());
    }

    fn send(&mut self, words: &[&str]) -> Result<String, String> {
        let answer = self.post(words);
        let start = Instant::now();
        while !answer.exists() {
            assert!(
                start.elapsed() < Duration::from_secs(60),
                "no answer to {words:?}"
            );
            if let Some(status) = self.app.try_wait().unwrap() {
                panic!("the app ended ({status}) at {words:?}");
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        let json: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(answer).unwrap()).unwrap();
        let text = json["text"].as_str().unwrap().to_string();
        if json["ok"] == true { Ok(text) } else { Err(text) }
    }

    fn done(&mut self, words: &[&str]) -> String {
        self.send(words).unwrap_or_else(|e| panic!("{words:?}: {e}"))
    }

    #[track_caller]
    fn shows(&mut self, text: &str) {
        let tree = self.done(&["tree"]);
        assert!(tree.contains(text), "no {text:?} in\n{tree}");
    }
}

impl Drop for Driven {
    fn drop(&mut self) {
        let _ = self.app.kill();
        let _ = self.app.wait();
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

fn png_size(file: &Path) -> (u32, u32) {
    let png = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(file).unwrap()));
    let info = png.read_info().unwrap();
    (info.info().width, info.info().height)
}

#[test]
fn an_app_is_tested_by_commands() {
    if cfg!(target_os = "linux") && veka_render_wgpu::Gpu::headless().is_err() {
        eprintln!("no GPU here, not even a software one: skipped");
        return;
    }
    let mut app = Driven::start("commands");
    assert!(app.done(&["windows"]).contains("“Driven” 480×480"));

    // Keyboard, in the field a click gave the focus to.
    app.done(&["click", "Name"]);
    app.done(&["type", "Zoé B"]);
    app.shows("= “Zoé B” (Name) #name focused");
    app.done(&["key", "delete", "return"]);
    app.shows("“Hello Zoé ”");

    // Pointer.
    app.done(&["click", "Sound"]);
    app.shows("“Sound” on");
    let tree = app.done(&["tree"]);
    let slider = tree.lines().find(|l| l.contains("#volume")).unwrap();
    assert!(slider.contains("“0”"), "{slider}");
    let place = slider.rsplit_once('[').unwrap().1;
    let (x, y) = place.split_once(' ').unwrap().0.split_once(',').unwrap();
    let (x, y): (f32, f32) = (x.parse().unwrap(), y.parse().unwrap());
    let from = format!("{},{}", x + 10.0, y + 10.0);
    let to = format!("{},{}", x + 260.0, y + 10.0);
    app.done(&["drag", &from, &to, "100"]);
    app.shows("“100” #volume");
    app.done(&["right-click", "Right here"]);
    app.done(&["click", "Rename"]);
    app.shows("“Renamed”");

    // Two views of one name: which one is asked, not guessed.
    assert!(app.send(&["click", "Same"]).unwrap_err().contains("2 views"));
    app.done(&["click", "Same#2"]);
    app.shows("“Second”");
    assert!(app.send(&["click", "Nowhere"]).is_err());
    assert!(app.send(&["click", ""]).is_err());

    // A group and its button of the same name: the button.
    app.done(&["click", "Stop"]);
    app.shows("“Stopped”");

    // A panel of the system never opens: its answer is given before, or it is cancelled.
    app.done(&["panel", "/tmp/notes.txt"]);
    app.done(&["click", "Open"]);
    app.shows("Opened /tmp/notes.txt");
    assert_eq!(app.done(&["panel"]), "open: /tmp/notes.txt");

    // The picture has the size of the window.
    assert_eq!(app.done(&["resize", "600x500"]), "600×500");
    let shot = app.folder.join("shot.png");
    app.done(&["shot", &shot.to_string_lossy()]);
    let scale: f32 = {
        let windows = app.done(&["windows"]);
        let after = windows.split("scale ").nth(1).unwrap();
        after.split([',', ' ']).next().unwrap().parse().unwrap()
    };
    assert_eq!(png_size(&shot), ((600.0 * scale) as u32, (500.0 * scale) as u32));

    app.done(&["quit"]);
    app.ends();
}

/// A named window opened at launch is moved, hidden, shown, closed and opened again from another one.
#[test]
fn a_dock_is_driven_by_its_name() {
    if cfg!(target_os = "linux") && veka_render_wgpu::Gpu::headless().is_err() {
        eprintln!("no GPU here, not even a software one: skipped");
        return;
    }
    let mut app = Driven::start_with("dock", &[("VEKA_TEST_DOCK", "1")]);
    let line = |app: &mut Driven| {
        let windows = app.done(&["windows"]);
        windows.lines().find(|l| l.contains("“Dock”")).map(str::to_string)
    };
    let id_of = |line: &str| line.split(' ').next().unwrap().to_string();
    let main = id_of(&app.done(&["windows"]));
    app.done(&["--window", &main, "settle"]);
    let dock = line(&mut app).unwrap();
    assert!(dock.contains("400×80") && dock.contains("at 25,30"), "{dock}");
    assert!(dock.ends_with(", hidden"), "{dock}");
    let id = id_of(&dock);

    app.done(&["--window", &main, "click", "Show"]);
    assert!(!line(&mut app).unwrap().contains("hidden"));
    app.done(&["--window", &id, "click", "Clicked 0"]);

    app.done(&["--window", &main, "click", "Move"]);
    let moved = line(&mut app).unwrap();
    assert!(moved.contains("500×90") && moved.contains("at 40,60"), "{moved}");

    // Hidden, then shown: the same window, with the states of its views.
    app.done(&["--window", &main, "click", "Hide"]);
    assert!(line(&mut app).unwrap().ends_with(", hidden"));
    app.done(&["--window", &main, "click", "Show"]);
    assert_eq!(id_of(&line(&mut app).unwrap()), id);
    assert!(app.done(&["--window", &id, "tree"]).contains("Clicked 1"));

    // The screens: known, and told when they change, even to a hidden dock.
    app.done(&["--window", &main, "wait", "200"]);
    assert!(app.done(&["--window", &main, "tree"]).contains("Counted 7"));
    assert!(app.done(&["screens"]).contains(", main"));
    app.done(&["--window", &main, "click", "Hide"]);
    app.done(&["screens", "0,0,1440,900,2", "1440,0,1000,700,2"]);
    assert!(app.done(&["--window", &main, "tree"]).contains("2 screens"));
    // A real system looks for the screen it is told, and has not this one.
    #[cfg(target_os = "linux")]
    {
        let moved = line(&mut app).unwrap();
        assert!(
            moved.contains("450×80") && moved.contains("at 1440,620"),
            "{moved}"
        );
    }

    // Closed, it opens again by its name, visible.
    app.done(&["--window", &main, "click", "Close"]);
    assert_eq!(line(&mut app), None);
    app.done(&["--window", &main, "click", "Show"]);
    assert!(!line(&mut app).unwrap().contains("hidden"));
}

/// `dismissWindow()` from `.onChange` closes the window by itself, without waiting for the pointer to move.
#[test]
fn a_window_dismissed_while_a_frame_is_built_closes() {
    if cfg!(target_os = "linux") && veka_render_wgpu::Gpu::headless().is_err() {
        eprintln!("no GPU here, not even a software one: skipped");
        return;
    }
    let mut app = Driven::start("dismiss");
    app.shows("Leave");
    // The app may end before it answers.
    app.post(&["click", "Leave"]);
    app.ends();
}

//! The test driver (`cargo xtask drive`), on a whole app in its own process: a window without a screen on
//! Linux, a real one on Windows. macOS wants its windows on the main thread, which a test does not have.
#![cfg(all(debug_assertions, not(target_os = "macos")))]

use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::{Duration, Instant};

use veka_app::{App, Size, Window};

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
    let mut app = App::new().hot_reload(false);
    let window = Window::new("Driven")
        .size(Size::new(480.0, 480.0))
        .min_size(Size::new(300.0, 300.0));
    let program = app.window_vk_source(window, APP, "Main");
    assert!(program.errors().is_empty(), "{:?}", program.errors());
    app.run().unwrap();
}

struct Driven {
    app: Child,
    folder: PathBuf,
    sent: usize,
}

impl Driven {
    fn start(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("veka-drive-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let app = Command::new(std::env::current_exe().unwrap())
            .args(["driven_app", "--exact", "--nocapture"])
            .env("VEKA_DRIVE", &folder)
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

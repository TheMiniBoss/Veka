use std::{cell::Cell, rc::Rc};
use veka::foundation::Instant;
use veka::lang::{Program, System, Val};
use veka::ui::{InputEvent, PointerButton, prelude::*};
use veka_editor::{AURORA_VK, EDITOR_VK, LAUNCH_VIEW, LOADING_VK, launch::Launch, library::Library};
use veka_project::{Layout, Project};

const SETUP: &str = include_str!("../../../installer/windows/setup.vk");

#[derive(Default)]
struct Host(Cell<&'static str>, Cell<&'static str>);

impl System for Host {
    fn call(&self, name: &str, args: &[Val]) -> Option<Result<Val, String>> {
        match name {
            "appVersion" => Some(Ok(Val::from(veka::version::display()))),
            "updateStatus" => Some(Ok(Val::record([
                ("state", Val::from(self.0.get())),
                ("message", Val::from("Check the installation folder.")),
                ("mode", Val::from(self.1.get())),
            ]))),
            _ => {
                veka_editor::launch_art(name, args).or_else(|| veka_system::FsSystem::new().call(name, args))
            }
        }
    }
}

fn surface(source: &str, view: &str, size: Size) -> (Program, Surface, Rc<Host>) {
    surface_in(source, view, size, "install", "ready")
}

fn surface_in(
    source: &str,
    view: &str,
    size: Size,
    mode: &'static str,
    state: &'static str,
) -> (Program, Surface, Rc<Host>) {
    let p = Program::new(source);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let host = Rc::new(Host(Cell::new(state), Cell::new(mode)));
    p.set_system(host.clone());
    p.set_model(Val::record([("french", Val::Bool(false))]));
    let mut s = Surface::new(p.view(view));
    let mut env = s.environment().clone();
    env.background = Color::Clear.into();
    s.set_environment(env);
    s.resize(size, 1.);
    for i in 0..=14 {
        s.frame_at(Instant::from_nanos(i * 100_000_000));
        assert_eq!(Program::take_runtime_error(), None);
    }
    (p, s, host)
}

fn snapshot(s: &Surface, name: &str, width: u32, height: u32) {
    let Some(dir) = std::env::var_os("VEKA_DUMP_DIR") else {
        return;
    };
    let gpu = veka_render_wgpu::Gpu::headless().unwrap();
    let frame = veka_render_wgpu::FrameInfo {
        width,
        height,
        scale: 1.,
    };
    let bytes = veka_render_wgpu::render_to_rgba(&gpu, s.draw_list(), frame);
    let file = std::fs::File::create(std::path::Path::new(&dir).join(format!("{name}.png"))).unwrap();
    let mut encoder = png::Encoder::new(file, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().unwrap().write_image_data(&bytes).unwrap();
}

/// The system functions of the editor's window at launch.
struct Opening(Launch, veka_system::FsSystem);

impl System for Opening {
    fn call(&self, name: &str, args: &[Val]) -> Option<Result<Val, String>> {
        match name {
            "editorLaunch" => Some(Ok(self.0.state())),
            "appVersion" => Some(Ok(Val::from(veka::version::display()))),
            _ => veka_editor::launch_art(name, args).or_else(|| self.1.call(name, args)),
        }
    }
}

/// The window opens on the loading screen, which names the project; the editor comes in behind it, and it
/// fades once the editor is drawn.
#[test]
fn the_editor_opens_on_a_loading_screen() {
    let dir = std::env::temp_dir().join(format!("veka-loading-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let project = Project::create(&dir, "Meteo", Layout::native()).unwrap();
    let launch = Launch::new(&[project.document_path().to_path_buf()]);
    let library = Library::new();

    let p = Program::new(&[LOADING_VK, EDITOR_VK].join("\n"));
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    p.set_system(Rc::new(Opening(launch.clone(), veka_system::FsSystem::new())));
    p.set_model(Val::from("windows"));
    let mut s = Surface::new(p.view(LAUNCH_VIEW));
    s.resize(Size::new(1280., 780.), 1.);
    let clock = Cell::new(0);
    let frame = |s: &mut Surface| {
        clock.set(clock.get() + 50_000_000);
        s.frame_at(Instant::from_nanos(clock.get()));
        assert_eq!(Program::take_runtime_error(), None);
    };
    let shows = |s: &Surface, text: &str| s.texts().iter().any(|t| t == text);

    frame(&mut s);
    assert!(shows(&s, "Meteo") && shows(&s, "Opening…"), "{:?}", s.texts());
    assert_eq!(s.texts().len(), 2, "the editor is not there yet: {:?}", s.texts());
    snapshot(&s, "loading", 1280, 780);

    // As the app does after each frame.
    let next = || {
        let more = launch.advance(&library);
        p.set_model(p.model());
        more
    };
    assert!(next());
    frame(&mut s);
    assert!(shows(&s, "Preparing the editor…"));
    assert!(s.texts().len() > 3, "the editor opens behind: {:?}", s.texts());
    assert!(next());
    frame(&mut s);
    assert!(shows(&s, "Preparing the editor…"), "until the editor is drawn");
    snapshot(&s, "loading-editor", 1280, 780);
    assert!(!next());
    for _ in 0..3 {
        frame(&mut s);
    }
    snapshot(&s, "loading-fade", 1280, 780);
    for _ in 0..17 {
        frame(&mut s);
    }
    assert!(!shows(&s, "Preparing the editor…"), "{:?}", s.texts());
    snapshot(&s, "loading-done", 1280, 780);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_loading_screen_speaks_french() {
    veka_editor::load_strings();
    veka::ui::set_system_locale(veka::ui::Locale::new("fr-FR"));
    let launch = Launch::new(&[]);
    let p = Program::new(&[LOADING_VK, EDITOR_VK].join("\n"));
    p.set_system(Rc::new(Opening(launch.clone(), veka_system::FsSystem::new())));
    p.set_model(Val::from("macos"));
    let mut s = Surface::new(p.view(LAUNCH_VIEW));
    s.resize(Size::new(760., 480.), 1.);
    s.frame();
    assert_eq!(s.texts(), ["Veka Editor", "Ouverture…"]);
    launch.advance(&Library::new());
    p.set_model(p.model());
    s.frame();
    assert!(
        s.texts().iter().any(|t| t == "Préparation de l'éditeur…"),
        "{:?}",
        s.texts()
    );
}

#[test]
fn without_a_project_the_loading_screen_names_the_editor() {
    let launch = Launch::new(&[]);
    let p = Program::new(&[LOADING_VK, EDITOR_VK].join("\n"));
    p.set_system(Rc::new(Opening(launch, veka_system::FsSystem::new())));
    p.set_model(Val::from("macos"));
    let mut s = Surface::new(p.view(LAUNCH_VIEW));
    s.resize(Size::new(760., 480.), 1.);
    s.frame();
    assert_eq!(s.texts(), ["Veka Editor", "Opening…"]);
    assert_eq!(Program::take_runtime_error(), None);
}

fn click(s: &mut Surface, label: &str) {
    let position = s
        .texts()
        .iter()
        .zip(s.rects_of("Text"))
        .find(|(t, _)| *t == label)
        .unwrap()
        .1
        .center();
    assert!(
        position.y > 0. && position.y < 584. && position.x < 880.,
        "{label} at {position:?}"
    );
    s.handle(InputEvent::PointerDown {
        position,
        button: PointerButton::Primary,
    });
    s.handle(InputEvent::PointerUp {
        position,
        button: PointerButton::Primary,
    });
    s.frame();
    s.frame();
    assert_eq!(Program::take_runtime_error(), None);
}

#[test]
fn setup_states_and_localization() {
    let source = [AURORA_VK, SETUP].join("\n");
    let (p, mut s, host) = surface(&source, "Setup", Size::new(880., 584.));
    snapshot(&s, "setup", 880, 584);
    let requested = Rc::new(Cell::new(false));
    let signal = requested.clone();
    p.on_event(move |_, event, request| {
        assert_eq!(event, "install");
        assert_eq!(request.get("launch"), None);
        assert_eq!(request.get("french"), Some(Val::Bool(true)));
        signal.set(true);
    });
    click(&mut s, "Français");
    assert!(!s.texts().iter().any(|t| t == "Ouvrir Veka"));
    s.frame_at(Instant::from_nanos(2_100_000_000));
    snapshot(&s, "setup-fr", 880, 584);
    click(&mut s, "Installer");
    assert!(requested.get());
    for (state, label) in [
        ("working", "Installation en cours…"),
        ("failed", "Réessayer"),
        ("done", "Terminer"),
    ] {
        host.0.set(state);
        p.set_model(p.model());
        s.frame();
        s.frame();
        assert_eq!(Program::take_runtime_error(), None);
        assert!(s.texts().iter().any(|t| t == label), "{:?}", s.texts());
    }
    let finished = Rc::new(Cell::new(None));
    let choice = finished.clone();
    p.on_event(move |_, event, value| {
        assert_eq!(event, "finish");
        choice.set(value.as_bool());
    });
    s.frame_at(Instant::from_nanos(3_100_000_000));
    snapshot(&s, "setup-done", 880, 584);
    assert_eq!(finished.get(), None);
    click(&mut s, "Ouvrir Veka");
    click(&mut s, "Terminer");
    assert_eq!(finished.get(), Some(false));
}

#[test]
fn setup_starts_in_the_language_of_windows() {
    let p = Program::new(&[AURORA_VK, SETUP].join("\n"));
    p.set_system(Rc::new(Host(Cell::new("ready"), Cell::new("install"))));
    p.set_model(Val::record([("french", Val::Bool(true))]));
    let mut s = Surface::new(p.view("Setup"));
    s.resize(Size::new(880., 584.), 1.);
    for i in 0..=14 {
        s.frame_at(Instant::from_nanos(i * 100_000_000));
    }
    assert_eq!(Program::take_runtime_error(), None);
    let texts = s.texts();
    assert!(texts.iter().any(|t| t == "Installer"), "{texts:?}");
    click(&mut s, "English");
    s.frame_at(Instant::from_nanos(2_100_000_000));
    assert!(s.texts().iter().any(|t| t == "Install"));
}

#[test]
fn update_from_the_editor_shows_progress_without_choices() {
    let source = [AURORA_VK, SETUP].join("\n");
    let (p, mut s, host) = surface_in(&source, "Setup", Size::new(880., 584.), "update", "working");
    snapshot(&s, "setup-update", 880, 584);
    let texts = s.texts();
    assert!(texts.iter().any(|t| t == "Updating Veka…"), "{texts:?}");
    assert!(
        texts.iter().any(|t| t == "Veka reopens when the update is done."),
        "{texts:?}"
    );
    assert!(
        !texts.iter().any(|t| t == "Install" || t == "Install location"),
        "{texts:?}"
    );
    let retried = Rc::new(Cell::new(false));
    let signal = retried.clone();
    p.on_event(move |_, event, _| {
        assert_eq!(event, "install");
        signal.set(true);
    });
    host.0.set("failed");
    p.set_model(p.model());
    s.frame();
    s.frame();
    assert_eq!(Program::take_runtime_error(), None);
    assert!(
        s.texts().iter().any(|t| t == "Update not installed"),
        "{:?}",
        s.texts()
    );
    // The panel has slid to its place: until then, its buttons are where they show.
    s.frame_at(Instant::from_nanos(2_100_000_000));
    click(&mut s, "Retry");
    assert!(retried.get());
}

use std::{cell::Cell, rc::Rc};
use veka::foundation::Instant;
use veka::lang::{Program, System, Val};
use veka::ui::{InputEvent, PointerButton, prelude::*};
use veka_editor::{AURORA_VK, STARTUP_VK};

const SETUP: &str = include_str!("../../../installer/windows/setup.vk");

#[derive(Default)]
struct Host(Cell<&'static str>);

impl System for Host {
    fn call(&self, name: &str, args: &[Val]) -> Option<Result<Val, String>> {
        match name {
            "appVersion" => Some(Ok(Val::from(veka::version::display()))),
            "updateStatus" => Some(Ok(Val::record([
                ("state", Val::from(self.0.get())),
                ("message", Val::from("Check the installation folder.")),
            ]))),
            _ => {
                veka_editor::launch_art(name, args).or_else(|| veka_system::FsSystem::new().call(name, args))
            }
        }
    }
}

fn surface(source: &str, view: &str, size: Size) -> (Program, Surface, Rc<Host>) {
    let p = Program::new(source);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let host = Rc::new(Host(Cell::new("ready")));
    p.set_system(host.clone());
    p.set_model(Val::record([
        ("title", Val::from("Veka Editor")),
        ("ready", Val::Bool(false)),
    ]));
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

#[test]
fn splash_finishes_once_without_embedding_the_editor() {
    let source = [AURORA_VK, STARTUP_VK].join("\n");
    let (p, mut s, _host) = surface(&source, "Startup", Size::new(660., 420.));
    let finished = Rc::new(Cell::new(0));
    let count = finished.clone();
    p.on_event(move |view, event, _| {
        assert_eq!((view, event), ("Startup", "finished"));
        count.set(count.get() + 1);
    });
    assert!(s.texts().iter().any(|t| t == "Veka Editor"));
    assert!(s.rects_of("Button").is_empty());
    snapshot(&s, "splash", 660, 420);
    for i in 15..=28 {
        s.frame_at(Instant::from_nanos(i * 100_000_000));
    }
    assert_eq!(Program::take_runtime_error(), None);
    assert_eq!(
        finished.get(),
        0,
        "a slow first render must keep the splash alive"
    );
    p.set_model(Val::record([
        ("title", Val::from("Veka Editor")),
        ("ready", Val::Bool(true)),
    ]));
    for i in 29..=31 {
        s.frame_at(Instant::from_nanos(i * 100_000_000));
    }
    assert_eq!(finished.get(), 0, "the fade must finish before closing");
    for i in 32..=40 {
        s.frame_at(Instant::from_nanos(i * 100_000_000));
    }
    assert_eq!(finished.get(), 1);
    assert!(!s.texts().iter().any(|t| t == "New project…"));
}

#[test]
fn setup_launch_has_its_own_splash() {
    let source = [AURORA_VK, STARTUP_VK].join("\n");
    let (p, mut s, _host) = surface(&source, "Startup", Size::new(660., 420.));
    p.set_model(Val::record([
        ("title", Val::from("Veka Setup")),
        ("ready", Val::Bool(false)),
    ]));
    s.frame_at(Instant::from_nanos(1_500_000_000));
    assert!(s.texts().iter().any(|t| t == "Veka Setup"));
    assert!(s.needs_frame());
    snapshot(&s, "setup-splash", 660, 420);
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
    let (p, mut s, host) = surface(&source, "Setup", Size::new(896., 600.));
    snapshot(&s, "setup", 896, 600);
    let requested = Rc::new(Cell::new(false));
    let signal = requested.clone();
    p.on_event(move |_, event, request| {
        assert_eq!(event, "install");
        assert_eq!(request.get("launch"), None);
        assert_eq!(request.get("french"), Some(Val::Bool(true)));
        signal.set(true);
    });
    click(&mut s, "Français");
    assert!(!s.texts().iter().any(|t| t == "Ouvrir Veka Editor"));
    s.frame_at(Instant::from_nanos(2_100_000_000));
    snapshot(&s, "setup-fr", 896, 600);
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
    snapshot(&s, "setup-done", 896, 600);
    assert_eq!(finished.get(), None);
    click(&mut s, "Ouvrir Veka Editor");
    click(&mut s, "Terminer");
    assert_eq!(finished.get(), Some(false));
}

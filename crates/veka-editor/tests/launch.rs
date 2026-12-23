use std::{cell::Cell, rc::Rc};
use veka::foundation::Instant;
use veka::lang::{Program, System, Val};
use veka::ui::{InputEvent, PointerButton, prelude::*};
use veka_editor::{AURORA_VK, STARTUP_VK};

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
    p.set_model(launch_model(8., false, false));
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

fn launch_model(inset: f64, ready: bool, visible: bool) -> Val {
    Val::record([
        ("inset", Val::Float(inset)),
        ("setup", Val::Bool(inset > 0.)),
        ("ready", Val::Bool(ready)),
        ("visible", Val::Bool(visible)),
    ])
}

#[test]
fn shared_splash_grows_then_waits_for_the_window_before_fading() {
    let source = [AURORA_VK, STARTUP_VK].join("\n");
    for (width, height, inset, name) in [(896, 600, 8., "setup"), (1296, 819, 0., "editor")] {
        let (p, mut s, _host) = surface(&source, "Startup", Size::new(660., 420.));
        let step = Rc::new(Cell::new(0));
        let event_step = step.clone();
        p.on_event(move |view, event, _| {
            assert_eq!(view, "Startup");
            let next = match (event_step.get(), event) {
                (0, "present") => 1,
                (1, "finished") => 2,
                other => panic!("unexpected launch event {other:?}"),
            };
            event_step.set(next);
        });
        assert!(s.texts().iter().any(|t| t == "Veka"));
        assert!(s.rects_of("Button").is_empty());
        if name == "setup" {
            snapshot(&s, "splash", 660, 420);
        }
        for i in 15..=28 {
            s.frame_at(Instant::from_nanos(i * 100_000_000));
        }
        assert_eq!(step.get(), 0, "wait for a slow renderer");
        s.resize(Size::new(width as f32, height as f32), 1.);
        p.set_model(launch_model(inset, true, false));
        for i in 29..=31 {
            s.frame_at(Instant::from_nanos(i * 100_000_000));
        }
        assert_eq!(step.get(), 0);
        let mid = s.rects_of("Canvas")[0].size;
        let final_width = width as f32 - 2. * inset as f32;
        let final_height = height as f32 - 2. * inset as f32;
        assert!(mid.width > 644. && mid.width < final_width, "{mid:?}");
        assert!(mid.height > 404. && mid.height < final_height, "{mid:?}");
        snapshot(&s, &format!("{name}-expanding"), width, height);
        for i in 32..=46 {
            s.frame_at(Instant::from_nanos(i * 100_000_000));
        }
        assert_eq!(
            step.get(),
            1,
            "stay opaque until the window acknowledges presentation"
        );
        let full = s.rects_of("Canvas")[0].size;
        assert_eq!(full, Size::new(final_width, final_height));
        snapshot(&s, &format!("{name}-expanded"), width, height);
        p.set_model(launch_model(inset, true, true));
        for i in 47..=49 {
            s.frame_at(Instant::from_nanos(i * 100_000_000));
        }
        assert_eq!(step.get(), 1);
        for i in 50..=58 {
            s.frame_at(Instant::from_nanos(i * 100_000_000));
        }
        assert_eq!(step.get(), 2);
        assert_eq!(Program::take_runtime_error(), None);
    }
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
    assert!(!s.texts().iter().any(|t| t == "Ouvrir Veka"));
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
    click(&mut s, "Ouvrir Veka");
    click(&mut s, "Terminer");
    assert_eq!(finished.get(), Some(false));
}

#[test]
fn update_from_the_editor_shows_progress_without_choices() {
    let source = [AURORA_VK, SETUP].join("\n");
    let (p, mut s, host) = surface_in(&source, "Setup", Size::new(896., 600.), "update", "working");
    snapshot(&s, "setup-update", 896, 600);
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
    click(&mut s, "Retry");
    assert!(retried.get());
}

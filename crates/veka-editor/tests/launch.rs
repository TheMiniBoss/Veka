use std::{cell::Cell, rc::Rc};
use veka::foundation::Instant;
use veka::lang::{Program, System, Val};
use veka::ui::{InputEvent, PointerButton, prelude::*};
use veka_editor::{AURORA_VK, EDITOR_VK, STARTUP_VK};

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
    p.set_model(Val::from("windows"));
    let mut s = Surface::new(p.view(view));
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
fn escape_skips_the_intro() {
    let source = [AURORA_VK, STARTUP_VK, EDITOR_VK].join("\n");
    let (_p, mut s, _host) = surface(&source, "Startup", Size::new(1024., 640.));
    for pressed in [true, false] {
        s.handle(InputEvent::Key {
            key: KeyEquivalent::Escape,
            modifiers: Modifiers::NONE,
            pressed,
            repeat: false,
        });
    }
    s.frame_at(Instant::from_nanos(1_500_000_000));
    assert!(s.texts().iter().any(|t| t == "New project…"));
}

#[test]
fn splash_hands_off_to_the_editor() {
    let source = [AURORA_VK, STARTUP_VK, EDITOR_VK].join("\n");
    let (_p, mut s, _host) = surface(&source, "Startup", Size::new(1024., 640.));
    assert!(s.texts().iter().any(|t| t == "Skip"), "{:?}", s.texts());
    snapshot(&s, "splash", 1024, 640);
    for i in 15..=23 {
        s.frame_at(Instant::from_nanos(i * 100_000_000));
    }
    assert_eq!(Program::take_runtime_error(), None);
    assert!(s.texts().iter().any(|t| t == "New project…"), "{:?}", s.texts());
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
        assert_eq!(request.get("french"), Some(Val::Bool(true)));
        signal.set(true);
    });
    click(&mut s, "Français");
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
}

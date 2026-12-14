//! The controls of the Abstract Waves Studio (`crates/veka/examples/abstract_waves_studio`, once the Design
//! Lab): every control, in both looks, on every background; normal, large and in use cases; their tuning.

#[path = "../../veka/examples/abstract_waves_studio/lab.rs"]
#[allow(dead_code)]
mod lab;
#[path = "../../veka/examples/abstract_waves_studio/scenes.rs"]
#[allow(dead_code)]
mod scenes;
#[path = "../../veka/examples/abstract_waves_studio/settings.rs"]
#[allow(dead_code)]
mod settings;
#[path = "../../veka/examples/abstract_waves_studio/studio.rs"]
#[allow(dead_code)]
mod studio;
#[path = "../../veka/examples/abstract_waves_studio/tuning.rs"]
#[allow(dead_code)]
mod tuning;

use lab::{BACKGROUNDS, LOOKS, Lab, SPECIMENS};
use veka::prelude::*;
use veka::ui::{InputEvent, PointerButton};

const W: f32 = 1440.0;
const H: f32 = 880.0;

fn materials(list: &veka::graphics::DrawList) -> usize {
    list.commands
        .iter()
        .filter(|c| {
            matches!(
                c,
                veka::graphics::DrawCommand::Backdrop {
                    effect: veka::graphics::BackdropEffect::Material(_),
                    ..
                }
            )
        })
        .count()
}

fn open(start: Lab) -> Surface {
    let start = std::cell::RefCell::new(Some(start));
    let mut s = Surface::new(veka::ui::component(move || {
        lab::lab_with(start.borrow_mut().take().unwrap_or_default())
    }));
    s.resize(Size::new(W, H), 1.0);
    s
}

#[test]
fn every_control_shows_in_every_look_and_background() {
    let gpu = veka_render_wgpu::Gpu::headless().ok();
    let dump = std::env::var("VEKA_DUMP_DIR").ok();
    for (index, specimen) in SPECIMENS.iter().enumerate() {
        for look in LOOKS {
            for background in BACKGROUNDS {
                let mut s = open(Lab {
                    index,
                    look: look.into(),
                    background: background.into(),
                    ..Lab::default()
                });
                let list = s.frame().clone();
                let texts = s.texts();
                assert!(
                    texts.iter().any(|t| t == specimen.name),
                    "{}: {texts:?}",
                    specimen.name
                );
                assert!(texts.iter().any(|t| t == "WHAT TO CHECK"));
                for c in specimen.checks {
                    assert!(texts.iter().any(|t| t.ends_with(c)), "{c}: {texts:?}");
                }
                // Classic draws no matter; the buttons of Abstract Waves are matter at rest.
                let m = materials(&list);
                match look {
                    "Classic" => assert_eq!(m, 0, "{} {look}", specimen.name),
                    _ if index < 2 => assert!(m >= 1, "{} {look}", specimen.name),
                    _ => {}
                }
                if let Some(gpu) = &gpu {
                    let frame = veka_render_wgpu::FrameInfo {
                        width: W as u32,
                        height: H as u32,
                        scale: 1.0,
                    };
                    let img = veka_render_wgpu::render_to_rgba(gpu, &list, frame);
                    if let Some(dir) = &dump {
                        std::fs::write(format!("{dir}/lab-{index}-{look}-{background}.rgba"), &img).unwrap();
                    }
                }
            }
        }
    }
}

fn click(s: &mut Surface, p: Point) {
    s.handle(InputEvent::PointerMoved { position: p });
    s.handle(InputEvent::PointerDown {
        position: p,
        button: PointerButton::Primary,
    });
    s.handle(InputEvent::PointerUp {
        position: p,
        button: PointerButton::Primary,
    });
    s.frame();
}

fn text_rect(s: &Surface, t: &str) -> Rect {
    let i = s
        .texts()
        .iter()
        .position(|x| x == t)
        .unwrap_or_else(|| panic!("{t}: {:?}", s.texts()));
    s.rects_of("Text")[i]
}

#[test]
fn previous_next_and_the_list_go_through_every_control() {
    let mut s = open(Lab::default());
    s.frame();
    let n = SPECIMENS.len();
    for (i, specimen) in SPECIMENS.iter().enumerate() {
        assert!(s.texts().iter().any(|t| t == specimen.name), "{i}");
        assert!(s.texts().iter().any(|t| *t == format!("{} / {n}", i + 1)));
        let next = text_rect(&s, "Next").center();
        click(&mut s, next);
    }
    // Back to the first, then Previous wraps to the last.
    assert!(s.texts().iter().any(|t| *t == format!("1 / {n}")));
    let previous = text_rect(&s, "Previous").center();
    click(&mut s, previous);
    assert!(s.texts().iter().any(|t| *t == format!("{n} / {n}")));
    // A row of the list opens its control.
    let row = text_rect(&s, "4. Toggle").center();
    click(&mut s, row);
    assert!(s.texts().iter().any(|t| *t == format!("4 / {n}")));
}

#[test]
fn the_menu_the_popover_and_the_sheet_open_from_their_button() {
    let index = |name: &str| SPECIMENS.iter().position(|s| s.name == name).unwrap();
    let mut s = open(Lab {
        index: index("Menu"),
        ..Lab::default()
    });
    s.frame();
    let actions = text_rect(&s, "Actions").center();
    click(&mut s, actions);
    for i in 1..=40 {
        s.frame_at(veka::foundation::Instant::from_nanos(i * 16_000_000));
    }
    assert!(s.texts().iter().any(|t| t == "Duplicate"), "{:?}", s.texts());
    if let (Ok(gpu), Ok(dir)) = (veka_render_wgpu::Gpu::headless(), std::env::var("VEKA_DUMP_DIR")) {
        let frame = veka_render_wgpu::FrameInfo {
            width: W as u32,
            height: H as u32,
            scale: 1.0,
        };
        let img = veka_render_wgpu::render_to_rgba(&gpu, &s.frame().clone(), frame);
        std::fs::write(format!("{dir}/lab-menu-open.rgba"), &img).unwrap();
    }

    let mut s = open(Lab {
        index: index("Popover"),
        ..Lab::default()
    });
    s.frame();
    let show = text_rect(&s, "Show details").center();
    click(&mut s, show);
    for i in 1..=40 {
        s.frame_at(veka::foundation::Instant::from_nanos(i * 16_000_000));
    }
    assert!(
        s.texts().iter().any(|t| t == "Popover shown: true"),
        "{:?}",
        s.texts()
    );

    let mut s = open(Lab {
        index: index("Sheet"),
        ..Lab::default()
    });
    s.frame();
    let button = text_rect(&s, "Open settings").center();
    click(&mut s, button);
    for i in 1..=40 {
        s.frame_at(veka::foundation::Instant::from_nanos(i * 16_000_000));
    }
    assert!(
        s.texts().iter().any(|t| t == "Sheet shown: true"),
        "{:?}",
        s.texts()
    );
    assert!(s.texts().iter().any(|t| t == "Done"), "{:?}", s.texts());
    if let (Ok(gpu), Ok(dir)) = (veka_render_wgpu::Gpu::headless(), std::env::var("VEKA_DUMP_DIR")) {
        let frame = veka_render_wgpu::FrameInfo {
            width: W as u32,
            height: H as u32,
            scale: 1.0,
        };
        let img = veka_render_wgpu::render_to_rgba(&gpu, &s.frame().clone(), frame);
        std::fs::write(format!("{dir}/lab-sheet-open.rgba"), &img).unwrap();
    }
}

#[test]
fn every_control_shows_large_and_in_every_use_case() {
    for (index, specimen) in SPECIMENS.iter().enumerate() {
        let mut s = open(Lab {
            index,
            view: "Large".into(),
            ..Lab::default()
        });
        s.frame();
        assert!(
            s.texts().iter().any(|t| t.ends_with("(use the control above)")),
            "{}",
            specimen.name
        );
    }
    for scene in scenes::SCENES {
        for look in LOOKS {
            let mut s = open(Lab {
                view: "In context".into(),
                scene: scene.into(),
                look: look.into(),
                ..Lab::default()
            });
            s.frame();
            let texts = s.texts();
            let title = match scene {
                "Simple" => "Sign in",
                "Medium" => "Settings",
                "Layout" => "Layout",
                "Text" => "Text",
                "Grid" => "Grid",
                "Data" => "Data",
                "Controls" => "Controls",
                "Alerts" => "Alerts",
                "Navigation" => "Navigation",
                "Menus" => "App menus",
                _ => "Inspector",
            };
            assert!(texts.iter().any(|t| t == title), "{scene} {look}: {texts:?}");
            if let (Ok(gpu), Ok(dir)) = (veka_render_wgpu::Gpu::headless(), std::env::var("VEKA_DUMP_DIR")) {
                let frame = veka_render_wgpu::FrameInfo {
                    width: W as u32,
                    height: H as u32,
                    scale: 1.0,
                };
                let img = veka_render_wgpu::render_to_rgba(&gpu, &s.frame().clone(), frame);
                std::fs::write(format!("{dir}/lab-scene-{scene}-{look}.rgba"), &img).unwrap();
            }
        }
    }
}

#[test]
fn the_tuning_inspector_and_its_json() {
    use veka::ui::{ControlInternals, ControlKind, ControlLook, ControlTuning};
    let mut s = open(Lab::default());
    s.frame();
    let texts = s.texts();
    for t in [
        "Buttons",
        "Clarity",
        "Relief",
        "Roundness",
        "Bounce",
        "Matter relief",
        "Wave height",
        "Refraction",
        "Dispersion",
        "Reset all",
        "SAME TUNING",
        "Plain button",
        "LINKED",
        "Prominent buttons",
        "Blur of what is seen through the matter.",
    ] {
        assert!(texts.iter().any(|x| x == t), "{t}: {texts:?}");
    }
    // What a button does not use is hidden.
    for t in ["Spring duration", "Corner radius"] {
        assert!(!texts.iter().any(|x| x == t), "{t}: {texts:?}");
    }
    // A linked kind opens its control.
    let prominent = text_rect(&s, "Prominent buttons").center();
    click(&mut s, prominent);
    assert!(
        s.texts().iter().any(|x| x == "Prominent button"),
        "{:?}",
        s.texts()
    );

    // A menu: its spring and corners, no swell; linked to the menu button.
    let index = SPECIMENS.iter().position(|s| s.name == "Menu").unwrap();
    let mut s = open(Lab {
        index,
        ..Lab::default()
    });
    s.frame();
    let texts = s.texts();
    for t in [
        "Spring duration",
        "Spring damping",
        "Corner radius",
        "Menu buttons",
        "Context menu",
    ] {
        assert!(texts.iter().any(|x| x == t), "{t}: {texts:?}");
    }
    assert!(!texts.iter().any(|x| x == "Swell on press"), "{texts:?}");
    if let (Ok(gpu), Ok(dir)) = (veka_render_wgpu::Gpu::headless(), std::env::var("VEKA_DUMP_DIR")) {
        let frame = veka_render_wgpu::FrameInfo {
            width: W as u32,
            height: H as u32,
            scale: 1.0,
        };
        let img = veka_render_wgpu::render_to_rgba(&gpu, &s.frame().clone(), frame);
        std::fs::write(format!("{dir}/inspector-menu.rgba"), &img).unwrap();
    }
    let t = ControlTuning::new()
        .all(ControlLook::default().relief(1.5))
        .set(
            ControlKind::Toggle,
            ControlLook::default().clarity(-0.5).roundness(0.25),
        )
        .set_internals(
            ControlKind::Menu,
            ControlInternals {
                blur: 2.0,
                ..Default::default()
            },
        );
    let json = tuning::to_json(&t);
    assert_eq!(tuning::from_json(&json).unwrap(), t, "{json}");
    assert_eq!(tuning::from_json("{}").unwrap(), ControlTuning::default());
    assert!(tuning::from_json("[1]").is_err());
}

#[test]
fn a_tuning_changes_the_controls_and_the_default_does_not() {
    use veka::ui::{ControlLook, ControlTuning};
    let draw = |t: Option<ControlTuning>| {
        let mut s = Surface::new(Button("Continue", || {}).padding(20));
        s.resize(Size::new(300.0, 120.0), 1.0);
        if let Some(t) = t {
            s.set_control_tuning(t);
        }
        s.frame().to_string()
    };
    let veka = draw(None);
    assert_eq!(draw(Some(ControlTuning::default())), veka);
    let square = draw(Some(
        ControlTuning::new().all(ControlLook::default().roundness(0.0)),
    ));
    assert!(veka.contains("fill Capsule"), "{veka}");
    assert!(!square.contains("fill Capsule"), "{square}");
    // Veka's button is already clear: a tinted one differs.
    let tinted = draw(Some(
        ControlTuning::new().all(ControlLook::default().clarity(-1.0)),
    ));
    assert_ne!(tinted, veka);
}

#[test]
fn the_complex_use_case_keeps_its_popover_and_sheet_in_the_stage() {
    let (w, h) = (1440.0, 800.0);
    let start = std::cell::RefCell::new(Some(Lab {
        view: "In context".into(),
        scene: "Complex".into(),
        ..Lab::default()
    }));
    let mut s = Surface::new(veka::ui::component(move || {
        lab::lab_with(start.borrow_mut().take().unwrap_or_default())
    }));
    s.resize(Size::new(w, h), 1.0);
    s.frame();
    let clock = std::cell::Cell::new(0u64);
    let settle = |s: &mut Surface| {
        for _ in 0..60 {
            clock.set(clock.get() + 16_000_000);
            s.frame_at(veka::foundation::Instant::from_nanos(clock.get()));
        }
    };
    let dump = |s: &mut Surface, name: &str| {
        if let (Ok(gpu), Ok(dir)) = (veka_render_wgpu::Gpu::headless(), std::env::var("VEKA_DUMP_DIR")) {
            let frame = veka_render_wgpu::FrameInfo {
                width: w as u32,
                height: h as u32,
                scale: 1.0,
            };
            let img = veka_render_wgpu::render_to_rgba(&gpu, &s.frame().clone(), frame);
            std::fs::write(format!("{dir}/{name}.rgba"), &img).unwrap();
        }
    };
    let check_top = text_rect(&s, "WHAT TO CHECK").y();
    let details = text_rect(&s, "Details").center();
    click(&mut s, details);
    settle(&mut s);
    dump(&mut s, "complex-popover");
    let body = text_rect(&s, "A popover in a dense screen.");
    assert!(
        body.max_y() < check_top,
        "{body:?} goes under the checklist at {check_top}"
    );
    click(&mut s, details);
    settle(&mut s);

    let export = text_rect(&s, "Export…").center();
    click(&mut s, export);
    settle(&mut s);
    dump(&mut s, "complex-sheet");
    let title = text_rect(&s, "Export");
    let cancel = text_rect(&s, "Cancel");
    assert!(cancel.width() > 0.0);
    assert!(s.texts().iter().any(|t| t == "Medium"), "{:?}", s.texts());
    // A card around its content, not a band across the window.
    assert!(title.x() > 400.0, "{title:?}");
}

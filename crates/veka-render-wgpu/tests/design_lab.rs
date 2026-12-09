//! The Design Lab (`crates/veka/examples/design_lab`): every control, in both looks, on every background.

#[path = "../../veka/examples/design_lab/lab.rs"]
#[allow(dead_code)]
mod lab;

use lab::{BACKGROUNDS, LOOKS, Lab, SPECIMENS};
use veka::prelude::*;
use veka::ui::{InputEvent, PointerButton};

const W: f32 = 1100.0;
const H: f32 = 720.0;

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

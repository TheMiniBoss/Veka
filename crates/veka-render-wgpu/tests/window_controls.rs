//! The buttons of a window together (`WindowControls`): the traffic lights of macOS and the buttons of
//! Windows, in Abstract Waves and in the classic look, at rest, under the pointer and pressed.
//!
//! `VEKA_DUMP_DIR=dir` writes the pictures (`dir/window-controls-*.rgba`, 360 × 150 points at 2×).
//!
//! Without a GPU (nor a software one such as lavapipe or WARP), the test stops without failing.

use veka::prelude::*;
use veka::ui::window::TitleBarStyle;
use veka::ui::{InputEvent, PointerButton};
use veka_render_wgpu::{FrameInfo, Gpu, render_to_rgba};

const W: f32 = 360.0;
const H: f32 = 150.0;
const SCALE: f32 = 2.0;

fn bar() -> Element {
    VStack![spacing: 0;
        HStack![spacing: 0;
            WindowControlsWith(TitleBarStyle::Mac).padding(16),
            Spacer(),
        ],
        HStack![spacing: 0; Spacer(), WindowControlsWith(TitleBarStyle::Windows)],
        Spacer(),
    ]
    .window_drag_area()
}

fn at(t: f64) -> veka_foundation::Instant {
    veka_foundation::Instant::from_nanos((t * 1e9) as u64)
}

/// The surface after `events`, once the animations ended.
fn picture(style: ControlStyle, scheme: ColorScheme, events: &[InputEvent]) -> Surface {
    let mut s = Surface::new(component(bar));
    s.set_system_appearance(scheme, None);
    s.set_control_style(style);
    s.resize(Size::new(W, H), SCALE);
    s.frame_at(at(1.0));
    for e in events {
        s.handle(e.clone());
    }
    for i in 0..120 {
        s.frame_at(at(1.0 + i as f64 / 60.0));
    }
    s
}

#[test]
fn window_controls_pictures() {
    let gpu = match Gpu::headless() {
        Ok(g) => g,
        Err(e) => {
            eprintln!("no GPU, test skipped: {e:?}");
            return;
        }
    };
    let red = Point::new(22.0, 22.0);
    let green = Point::new(62.0, 22.0);
    let close = Point::new(W - 23.0, 60.0);
    let maximize = Point::new(W - 69.0, 60.0);
    let hover = |p: Point| vec![InputEvent::PointerMoved { position: p }];
    let press = |p: Point| {
        vec![
            InputEvent::PointerMoved { position: p },
            InputEvent::PointerDown {
                position: p,
                button: PointerButton::Primary,
            },
        ]
    };
    let cases: Vec<(&str, Vec<InputEvent>)> = vec![
        ("rest", vec![]),
        ("hover-red", hover(red)),
        ("press-green", press(green)),
        (
            "alt-green",
            vec![
                InputEvent::PointerMoved { position: green },
                InputEvent::Modifiers(Modifiers::ALT),
            ],
        ),
        ("hover-close", hover(close)),
        ("press-maximize", press(maximize)),
    ];
    let frame = FrameInfo {
        width: (W * SCALE) as u32,
        height: (H * SCALE) as u32,
        scale: SCALE,
    };
    let mut pictures = Vec::new();
    for (style, sname) in [
        (ControlStyle::AbstractWaves, "waves"),
        (ControlStyle::Classic, "classic"),
    ] {
        for (scheme, cname) in [(ColorScheme::Light, "light"), (ColorScheme::Dark, "dark")] {
            for (name, events) in &cases {
                let mut s = picture(style, scheme, events);
                let img = render_to_rgba(&gpu, s.frame(), frame);
                assert_eq!(img.len(), (frame.width * frame.height * 4) as usize);
                pictures.push((format!("{sname}-{cname}-{name}"), img));
            }
        }
    }
    // Inactive window: gray lights.
    let mut s = picture(ControlStyle::AbstractWaves, ColorScheme::Light, &[]);
    s.set_window_info(WindowInfo {
        active: false,
        ..WindowInfo::default()
    });
    let inactive = render_to_rgba(&gpu, s.frame(), frame);
    assert_ne!(inactive, pictures[0].1, "the lights turn gray in the background");
    pictures.push(("waves-light-inactive".into(), inactive));
    // The pointer and the press change the picture.
    assert_ne!(pictures[0].1, pictures[1].1);
    assert_ne!(pictures[1].1, pictures[2].1);
    if let Ok(dir) = std::env::var("VEKA_DUMP_DIR") {
        for (name, img) in pictures {
            std::fs::write(format!("{dir}/window-controls-{name}.rgba"), img).expect("dump");
        }
    }
}

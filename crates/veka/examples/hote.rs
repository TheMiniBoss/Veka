//! Host mode: Veka inside a program that owns its window, its loop and its pixels.
//!
//! The "host" here is a toy game loop: a scene (a square that bounces) it draws itself, a Veka panel on
//! the left, and a zone in the middle where the game stays visible and gets the mouse. It runs without
//! a window: it plays a few scripted frames and writes the last picture to `hote.ppm` (in the system's
//! temporary folder, or the path in `VEKA_HOST_OUT`).
//!
//! `cargo run --example hote`
//!
//! In a real host (SFML, Unreal…), the loop is the same: `resize`, `event` for each event of the host
//! (and `if !taken.pointer() { game.handle(e) }`), then `render_rgba(now)` or, on the host's GPU, `render`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use veka::app::host::Host;
use veka::prelude::*;
use veka::ui::{InputEvent, PointerButton};

const W: usize = 640;
const H: usize = 360;

/// The Veka part: a panel on the left, and a see-through zone for the game.
fn interface(clicks: Rc<Cell<u32>>, zone: Rc<RefCell<Rect>>) -> impl View {
    let mut shown = State::new(0u32);
    HStack![spacing: 0;
        VStack![spacing: 12;
            Text("Panel").font(Font::Title),
            Text(format!("Clicks: {shown}")),
            {
                let clicks = clicks.clone();
                Button("Count", move || {
                    shown += 1;
                    clicks.set(clicks.get() + 1);
                })
            },
        ]
        .padding(16)
        .frame(180, 360)
        .background(Color::rgba(0.92, 0.92, 0.96, 0.92)),
        Rectangle()
            .fill(Color::rgba(0.0, 0.0, 0.0, 0.0))
            .frame(460, 360)
            .host_passthrough(move |r| *zone.borrow_mut() = r),
    ]
}

/// The game: a blue field with a square that bounces. Drawn by the host, into its own pixels.
fn draw_game(pixels: &mut [u8], t: f64) {
    for y in 0..H {
        for x in 0..W {
            let i = (y * W + x) * 4;
            pixels[i..i + 4].copy_from_slice(&[24, 32 + (y * 60 / H) as u8, 90, 255]);
        }
    }
    let x = 200 + (t.sin() * 100.0) as usize;
    let y = 120 + (t.cos() * 60.0) as usize;
    for yy in y..y + 40 {
        for xx in x..x + 40 {
            let i = (yy * W + xx) * 4;
            pixels[i..i + 4].copy_from_slice(&[255, 170, 40, 255]);
        }
    }
}

/// The host puts Veka's picture over its own (the fallback path: a copy by the CPU). Veka's pixels are
/// premultiplied by alpha.
fn composite(game: &mut [u8], veka: &[u8]) {
    for (g, v) in game.chunks_exact_mut(4).zip(veka.chunks_exact(4)) {
        let a = u32::from(v[3]);
        for c in 0..3 {
            g[c] = (u32::from(v[c]) + u32::from(g[c]) * (255 - a) / 255).min(255) as u8;
        }
    }
}

fn main() {
    let clicks = Rc::new(Cell::new(0));
    let zone = Rc::new(RefCell::new(Rect::new(0.0, 0.0, 0.0, 0.0)));
    let mut host = Host::headless(component({
        let (c, z) = (clicks.clone(), zone.clone());
        move || interface(c.clone(), z.clone())
    }))
    .expect("a GPU (even a software one)");
    host.resize(Size::new(W as f32, H as f32), 1.0);

    let mut game_clicks = 0;
    let mut pixels = vec![0u8; W * H * 4];
    let mut button = Point::ZERO;
    for frame in 0..30 {
        let now = f64::from(frame) / 60.0;
        // The host's events of this frame: a click on the panel's button, then one on the game.
        let events: Vec<InputEvent> = match frame {
            10 => {
                let p = host.surface().rects_of("Button")[0].center();
                button = p;
                vec![
                    InputEvent::PointerDown {
                        position: p,
                        button: PointerButton::Primary,
                    },
                    InputEvent::PointerUp {
                        position: p,
                        button: PointerButton::Primary,
                    },
                ]
            }
            20 => {
                let p = zone.borrow().center();
                vec![
                    InputEvent::PointerDown {
                        position: p,
                        button: PointerButton::Primary,
                    },
                    InputEvent::PointerUp {
                        position: p,
                        button: PointerButton::Primary,
                    },
                ]
            }
            _ => vec![],
        };
        for e in events {
            let taken = host.event(e);
            if !taken.pointer() && matches!(e, InputEvent::PointerDown { .. }) {
                game_clicks += 1;
            }
        }
        draw_game(&mut pixels, now * 3.0);
        if let Some(ui) = host.render_rgba(now) {
            // Veka drew: keep its picture to put over the game on this and the next frames.
            composite_cache(&ui.pixels);
        }
        composite(&mut pixels, &cache());
    }
    println!(
        "panel clicks: {} (button at {button:?}), game clicks: {game_clicks}, game zone: {:?}",
        clicks.get(),
        zone.borrow()
    );
    let path = std::env::var("VEKA_HOST_OUT")
        .unwrap_or_else(|_| std::env::temp_dir().join("hote.ppm").display().to_string());
    let mut ppm = format!("P6\n{W} {H}\n255\n").into_bytes();
    for p in pixels.chunks_exact(4) {
        ppm.extend_from_slice(&p[..3]);
    }
    std::fs::write(&path, ppm).expect("write the picture");
    println!("last picture: {path}");
    assert_eq!(clicks.get(), 1, "the panel button took its click");
    assert_eq!(game_clicks, 1, "the click on the zone went to the game");
}

thread_local! {
    static LAST: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

fn composite_cache(pixels: &[u8]) {
    LAST.with(|l| *l.borrow_mut() = pixels.to_vec());
}

fn cache() -> Vec<u8> {
    LAST.with(|l| l.borrow().clone())
}

//! Experimental: Abstract Waves on custom views, rendered: the examples of SwiftUI's "Applying Liquid
//! Glass to custom views" (`examples/vk/abstract_waves_custom.vk`).
//!
//! `VEKA_DUMP_DIR=dir` writes the frames to make pictures and a film: `rest.rgba` and `held.rgba`
//! (1440 × 1200), `film-NNN.rgba` (720 × 600).
//!
//! Without a GPU the test is skipped.

use veka::foundation::Instant;
use veka::prelude::*;
use veka::ui::{InputEvent, PointerButton};
use veka_render_wgpu::{FrameInfo, Gpu, render_to_rgba_with_stats};

const W: f32 = 720.0;
const H: f32 = 600.0;

struct Film {
    s: veka::ui::Surface,
    gpu: Gpu,
    dump: Option<String>,
    frame: u64,
    shot: u32,
}

impl Film {
    fn render(&mut self, scale: f32, name: Option<&str>) -> u32 {
        let list = self.s.draw_list().clone();
        let info = FrameInfo {
            width: (W * scale) as u32,
            height: (H * scale) as u32,
            scale,
        };
        let (img, stats) = render_to_rgba_with_stats(&self.gpu, &list, info);
        if let (Some(dir), Some(name)) = (&self.dump, name) {
            std::fs::write(format!("{dir}/{name}.rgba"), &img).expect("write");
        }
        stats.effects
    }

    /// `n` frames at 30 a second, filmed when `film`.
    fn run(&mut self, n: usize, film: bool) {
        for _ in 0..n {
            self.frame += 1;
            self.s
                .frame_at(Instant::from_nanos(self.frame * 1_000_000_000 / 30));
            if film && self.dump.is_some() {
                let name = format!("film-{:03}", self.shot);
                self.shot += 1;
                self.render(1.0, Some(&name));
            }
        }
    }

    fn pointer(&mut self, p: Point, down: Option<bool>) {
        let event = match down {
            None => InputEvent::PointerMoved { position: p },
            Some(true) => InputEvent::PointerDown {
                position: p,
                button: PointerButton::Primary,
            },
            Some(false) => InputEvent::PointerUp {
                position: p,
                button: PointerButton::Primary,
            },
        };
        self.s.handle(event);
    }
}

#[test]
fn the_custom_views_example_renders() {
    let Ok(gpu) = Gpu::headless() else {
        eprintln!("no GPU, test skipped");
        return;
    };
    let program = veka::lang::Program::new(include_str!("../../veka/examples/vk/abstract_waves_custom.vk"));
    assert!(program.errors().is_empty());
    let mut s = veka::ui::Surface::new(program.view("AbstractWavesCustom"));
    s.resize(Size::new(W, H), 2.0);
    let mut film = Film {
        s,
        gpu,
        dump: std::env::var("VEKA_DUMP_DIR").ok(),
        frame: 0,
        shot: 0,
    };
    film.run(30, false);
    // Three lone surfaces (the texts), three groups, and the button.
    assert_eq!(film.render(2.0, Some("rest")), 7);

    // Press the orange text and pull: it stretches toward the pointer.
    let texts = film.s.rects_of("material");
    let orange = texts[2].center();
    let away = Point::new(orange.x + 90.0, orange.y - 50.0);
    film.run(6, true);
    film.pointer(orange, None);
    film.pointer(orange, Some(true));
    film.run(10, true);
    film.pointer(away, None);
    film.run(18, true);
    film.render(2.0, Some("held"));
    film.pointer(away, Some(false));
    film.run(24, true);

    // The eraser grows out of the pencil, then goes back.
    let button = film.s.rects_of("Button")[0].center();
    for _ in 0..2 {
        film.pointer(button, None);
        film.pointer(button, Some(true));
        film.run(2, true);
        film.pointer(button, Some(false));
        film.run(36, true);
    }
}

//! A benchmark of event handling on a large view: a `veka/dock` space with a 30-row table, a chart of 60
//! points and a floating panel (a « profiler » of many rows), as in a game editor.
//!
//! `cargo build --release -p veka-plugin-dock` then `cargo run --release -p veka-ffi --example event_bench`.
//!
//! Each scenario runs 120 frames after 30 frames of warm-up. In a frame, the pointer moves N times (each move
//! is given as `veka_app::Host` gives it: `pointer_taken_shown`, then `handle`; only `handle` while Veka owns the
//! drag), then the surface makes its frame. The times
//! are the medians and 95th percentiles per frame, in milliseconds:
//! - hover: 4 moves per frame over the table;
//! - drag: the bar of the floating panel is pressed, then 16 moves per frame, in a circle;
//! - drag ×256: the same with 256 moves per frame (6 frames).

use std::path::{Path, PathBuf};
use std::time::Instant;

use veka::{Val, load_plugin, plugin_state, plugin_view};
use veka_charts::{Chart, LineMark};
use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

const LAYOUT: &str = "veka-dock 1\nsplit horizontal\n  0.55 tabs table*\n  0.45 tabs chart*\noverlay profiler* 120 140 700 420\n";

fn lib_name(stem: &str) -> String {
    if cfg!(windows) {
        format!("{stem}.dll")
    } else if cfg!(target_os = "macos") {
        format!("lib{stem}.dylib")
    } else {
        format!("lib{stem}.so")
    }
}

/// The plugin as a package, from the library `cargo build -p veka-plugin-dock` leaves next to this example.
fn dock_package() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let profile = exe.parent().and_then(Path::parent).ok_or("no target folder")?;
    let lib = profile.join(lib_name("veka_plugin_dock"));
    if !lib.is_file() {
        return Err(format!(
            "{} not found: build it first with `cargo build --release -p veka-plugin-dock`",
            lib.display()
        ));
    }
    let dir = std::env::temp_dir().join(format!("veka-event-bench-{}", std::process::id()));
    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).map_err(|e| e.to_string())?;
    std::fs::write(
        dir.join("plugin.vk"),
        include_str!("../../../plugins/dock/plugin.vk"),
    )
    .map_err(|e| e.to_string())?;
    std::fs::copy(&lib, bin.join(lib.file_name().unwrap())).map_err(|e| e.to_string())?;
    Ok(dir)
}

#[derive(Clone)]
struct Row {
    name: String,
    a: f32,
    b: f32,
    c: u32,
    d: String,
}

fn panel(id: &str, title: &str, content: Element) -> Element {
    plugin_view(
        "dock.Panel",
        vec![("id", Val::from(id)), ("title", Val::from(title))],
        vec![content],
    )
    .unwrap_or_else(Text)
}

fn table() -> Element {
    let rows: Vec<Row> = (0..30)
        .map(|i| Row {
            name: format!("Entity {i}"),
            a: i as f32 * 1.5,
            b: (i as f32).sin(),
            c: i * 7,
            d: format!("tag{}", i % 4),
        })
        .collect();
    Table(
        rows,
        |r: &Row| Key::from(r.name.as_str()),
        vec![
            TableColumn("Name", |r: &Row| Text(r.name.clone())),
            TableColumn("A", |r: &Row| Text(format!("{:.1}", r.a))),
            TableColumn("B", |r: &Row| Text(format!("{:.2}", r.b))),
            TableColumn("C", |r: &Row| Text(r.c.to_string())),
            TableColumn("Tag", |r: &Row| Text(r.d.clone())),
        ],
    )
    .into_element()
}

/// The floating « profiler »: many rows of labels and values.
fn profiler() -> Element {
    let rows: Vec<Element> = (0..60)
        .map(|i| {
            HStack![
                Text(format!("System {i}")),
                Spacer(),
                Text(format!("{:.2} ms", (i as f32 * 0.37).fract() * 3.0)),
                Toggle("", State::new(i % 2 == 0)),
            ]
            .into_element()
        })
        .collect();
    ScrollView!(stack(Axis::Vertical, Some(4.0), rows).padding(8)).into_element()
}

fn view() -> impl View {
    component(|| {
        let layout = State::new(LAYOUT.to_string());
        let line = (0..60).map(|i| LineMark(i, (f64::from(i) * 0.2).sin() * 10.0 + 10.0));
        let panels = vec![
            panel("table", "Table", table()),
            panel("chart", "Chart", Chart(line).into_element().padding(8)),
            panel("profiler", "Profiler", profiler()),
        ];
        plugin_view("dock.Space", vec![("layout", plugin_state(&layout))], panels).unwrap_or_else(Text)
    })
}

fn surface() -> Surface {
    let mut s = Surface::new(view());
    s.resize(Size::new(1600.0, 900.0), 1.0);
    for _ in 0..3 {
        s.frame();
    }
    s
}

/// A move, as `veka_app::Host` gives it: while Veka owns a drag, it does not ask whether Veka takes the pointer.
fn move_to(s: &mut Surface, p: Point, dragging: bool) {
    if !dragging {
        let _ = s.pointer_taken_shown(p);
    }
    s.handle(InputEvent::PointerMoved { position: p });
}

fn stats(mut v: Vec<f64>) -> (f64, f64) {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let at = |q: f64| v[((v.len() - 1) as f64 * q).round() as usize];
    (at(0.5), at(0.95))
}

/// Runs `frames` frames of `moves` moves each at the points `point(frame, move)`; returns the times of the
/// events and of the frames, in ms.
fn run(
    s: &mut Surface,
    warm: usize,
    frames: usize,
    moves: usize,
    dragging: bool,
    point: impl Fn(usize, usize) -> Point,
) -> (Vec<f64>, Vec<f64>) {
    let (mut events, mut renders) = (Vec::new(), Vec::new());
    for f in 0..warm + frames {
        let t0 = Instant::now();
        for m in 0..moves {
            move_to(s, point(f, m), dragging);
        }
        let t1 = Instant::now();
        s.frame();
        let t2 = Instant::now();
        if f >= warm {
            events.push((t1 - t0).as_secs_f64() * 1000.0);
            renders.push((t2 - t1).as_secs_f64() * 1000.0);
        }
    }
    (events, renders)
}

fn report(name: &str, (events, renders): (Vec<f64>, Vec<f64>)) {
    let (em, ep) = stats(events);
    let (rm, rp) = stats(renders);
    println!("{name:<22} events {em:>8.2} / {ep:>8.2} ms   frame {rm:>7.2} / {rp:>7.2} ms");
}

fn main() {
    if let Err(e) = dock_package().and_then(|dir| load_plugin(&dir)) {
        eprintln!("Veka: {e}");
        std::process::exit(1);
    }
    println!("median / p95 per frame (events: all the moves of the frame)");

    // Hover over the table.
    let mut s = surface();
    let r = s
        .rects_of("Text")
        .into_iter()
        .zip(s.texts())
        .find(|(_, t)| t == "Entity 3")
        .map(|(r, _)| r)
        .expect("the table");
    let hover = run(&mut s, 30, 120, 4, false, |f, m| {
        Point::new(
            r.x() + ((f * 4 + m) % 200) as f32,
            r.y() + ((f * 4 + m) % 300) as f32,
        )
    });
    report("hover (4 moves)", hover);

    // Drag of the floating panel by its bar.
    for (moves, frames, name) in [(16, 120, "drag (16 moves)"), (256, 6, "drag (256 moves)")] {
        let mut s = surface();
        let bar = s
            .rects_of("Text")
            .into_iter()
            .zip(s.texts())
            .find(|(_, t)| t == "Profiler")
            .map(|(r, _)| r)
            .expect("the floating panel");
        let from = bar.center();
        move_to(&mut s, from, false);
        s.handle(InputEvent::PointerDown {
            position: from,
            button: PointerButton::Primary,
        });
        s.frame();
        let n = moves as f32;
        let times = run(
            &mut s,
            if frames > 10 { 30 } else { 2 },
            frames,
            moves,
            true,
            |f, m| {
                let a = (f as f32 * n + m as f32) * std::f32::consts::TAU / (n * 4.0);
                Point::new(from.x + 60.0 * a.cos(), from.y + 60.0 * a.sin())
            },
        );
        report(name, times);
        s.handle(InputEvent::PointerUp {
            position: from,
            button: PointerButton::Primary,
        });
    }
}

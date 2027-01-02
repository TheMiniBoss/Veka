//! What a large app costs the processor: long lists, many components, a lot of text, written in `.vk` and in
//! Rust.
//!
//! `cargo run --release -p veka --example large_bench [-- part-of-a-name [step]]` (with a step, it runs ten
//! times as often and the others once: to profile it).
//!
//! Each line is one thing a person does (a click that changes a counter, a key, a wheel turn, a hover), on a
//! large screen. The time covers the event and the frame that follows (evaluation, layout, drawing list),
//! without the GPU: the median and the slowest of the runs, in milliseconds.

use std::time::Instant;

use veka::lang::Program;
use veka::prelude::*;
use veka::ui::{InputEvent, PointerButton};

const SIZE: Size = Size::new(1280.0, 800.0);

/// A counter next to a part that does not read it: what changes is small, what is around is large.
fn vk(body: &str) -> String {
    format!(
        "view Row {{
    @Param var n = 0
    @State var on = false
    HStack(spacing: 8) {{
        Circle().fill(.Blue).frame(16, 16)
        VStack(alignment: .leading, spacing: 2) {{
            Text(\"Row \\(n)\").font(.headline)
            Text(\"A line of details for the row \\(n)\").font(.caption).foregroundStyle(.LabelSecondary)
        }}
        Spacer()
        Toggle(\"\", isOn: $on)
        Button(\"Open\") {{ on = true }}
    }}
    .padding(horizontal: 12, vertical: 6)
}}
view Main {{
    @State var count = 0
    @State var query = \"\"
    VStack(spacing: 8) {{
        HStack(spacing: 8) {{
            Button(\"Count\") {{ count += 1 }}.frame(120, 32)
            Text(\"\\(count)\")
            TextField(\"Search\", text: $query).frame(300, 32)
            Spacer()
        }}
        {body}
    }}
    .padding(16)
}}"
    )
}

struct Bench {
    surface: Surface,
    time: f64,
}

impl Bench {
    fn frame(&mut self) {
        self.time += 1.0 / 60.0;
        let t = veka::foundation::Instant::from_nanos((self.time * 1e9) as u64);
        self.surface.frame_at(t);
    }

    /// Frames until nothing moves (at most 120).
    fn settle(&mut self) {
        for _ in 0..120 {
            self.frame();
            if !self.surface.needs_frame_now() {
                break;
            }
        }
    }
}

fn run(name: &str, runs: usize, b: &mut Bench, mut step: impl FnMut(&mut Bench, usize)) {
    let only = std::env::args().nth(2);
    let runs = match only.as_deref() {
        None => runs,
        Some(o) if o == name => runs * 10,
        Some(_) => 1,
    };
    let mut ms: Vec<f64> = (0..runs)
        .map(|i| {
            let t = Instant::now();
            step(b, i);
            t.elapsed().as_secs_f64() * 1e3
        })
        .collect();
    ms.sort_by(f64::total_cmp);
    println!(
        "  {name:<10} {:8.2} ms  (slowest {:8.2})",
        ms[ms.len() / 2],
        ms[ms.len() - 1]
    );
}

fn bench(filter: &str, name: &str, root: impl FnOnce() -> Element) {
    if !name.contains(filter) {
        return;
    }
    let t = Instant::now();
    let mut surface = Surface::new(root());
    surface.resize(SIZE, 2.0);
    let mut b = Bench { surface, time: 1.0 };
    b.frame();
    let first = t.elapsed().as_secs_f64() * 1e3;
    b.settle();
    println!(
        "{name}: {} nodes made, {} commands",
        b.surface.nodes_created(),
        b.surface.draw_list().commands.len()
    );
    println!("  {:<10} {first:8.2} ms", "first");
    let press = |b: &mut Bench, x: f32, y: f32| {
        let position = Point::new(x, y);
        b.surface.handle(InputEvent::PointerMoved { position });
        b.surface.handle(InputEvent::PointerDown {
            position,
            button: PointerButton::Primary,
        });
        b.surface.handle(InputEvent::PointerUp {
            position,
            button: PointerButton::Primary,
        });
    };
    run("hover", 20, &mut b, |b, i| {
        b.surface.handle(InputEvent::PointerMoved {
            position: Point::new(400.0, 200.0 + i as f32 * 20.0),
        });
        b.frame();
    });
    run("scroll", 20, &mut b, |b, _| {
        b.surface.handle(InputEvent::Scroll {
            position: Point::new(600.0, 400.0),
            delta: veka::foundation::Vector::new(0.0, 60.0),
            phase: veka::foundation::ScrollPhase::Wheel,
        });
        b.frame();
    });
    b.settle();
    run("click", 20, &mut b, |b, _| {
        press(b, 60.0, 32.0);
        b.frame();
    });
    b.settle();
    press(&mut b, 400.0, 32.0);
    b.settle();
    run("key", 20, &mut b, |b, _| {
        b.surface.handle(InputEvent::Char('a'));
        b.frame();
    });
    b.settle();
    run("resize", 10, &mut b, |b, i| {
        b.surface
            .resize(Size::new(SIZE.width - i as f32 * 7.0, SIZE.height), 2.0);
        b.frame();
    });
    run("idle", 10, &mut b, |b, _| b.frame());
}

fn main() {
    let filter = std::env::args().nth(1).unwrap_or_default();
    let program = |body: &str| {
        let source = vk(body);
        let p = Program::new(&source);
        assert!(p.errors().is_empty(), "{:?}", p.errors());
        move || p.view("Main").into_element()
    };
    bench(
        &filter,
        "vk stack of 1000 rows",
        program("ScrollView { VStack(spacing: 0) { ForEach(0..<1000) { i in Row(n: i) } } }"),
    );
    bench(
        &filter,
        "vk lazy of 100000 rows",
        program("ScrollView { LazyVStack(spacing: 0) { ForEach(0..<100000) { i in Row(n: i) } } }"),
    );
    bench(
        &filter,
        "vk list of 5000 rows",
        program("List { ForEach(0..<5000) { i in Row(n: i) } }"),
    );
    bench(
        &filter,
        "vk 500 texts",
        program(
            "ScrollView { VStack(spacing: 4) { ForEach(0..<500) { i in Text(\"Paragraph \\(i). The quick brown fox jumps over the lazy dog, again and again, until the line has to wrap onto another one because the window is not that wide, whatever its size.\") } } }",
        ),
    );
    bench(&filter, "rust stack of 1000 rows", || {
        component(|| {
            let count = State::new(0);
            let rows: Vec<Element> = (0..1000)
                .map(|i| {
                    component(move || {
                        let on = State::new(false);
                        HStack![spacing: 8;
                            Circle().fill(Token::Blue).frame(16, 16),
                            VStack![alignment: Alignment::Leading, spacing: 2;
                                Text(format!("Row {i}")).font(Font::Headline),
                                Text(format!("A line of details for the row {i}")).font(Font::Caption),
                            ],
                            Spacer(),
                            Button("Open", move || on.set(true)),
                        ]
                        .padding_hv(12, 6)
                    })
                })
                .collect();
            VStack![spacing: 8;
                HStack![spacing: 8; Button("Count", move || count.update(|c| *c += 1)).frame(120, 32), Text(count.get().to_string()), Spacer()],
                ScrollView![veka::ui::views::stack(veka::ui::Axis::Vertical, Some(0.0), rows)],
            ].padding(16)
        })
    });
    let text = (0..3000)
        .map(|i| format!("Line {i} of a long document, with a few words in it.\n"))
        .collect::<String>();
    let typed = text.clone();
    bench(&filter, "rust editor of 3000 lines", || {
        component(move || {
            let text = State::new(typed.clone());
            TextEditor(text).padding(16)
        })
    });
    bench(&filter, "rust long text 3000 lines", || {
        component(move || {
            let count = State::new(0);
            VStack![spacing: 8;
                HStack![spacing: 8; Button("Count", move || count.update(|c| *c += 1)).frame(120, 32), Text(count.get().to_string()), Spacer()],
                ScrollView![Text(text.clone())],
            ].padding(16)
        })
    });
}

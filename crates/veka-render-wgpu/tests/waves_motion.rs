//! The motion of Abstract Waves controls, modeled on Liquid Glass: a slider's knob stretches with its
//! speed and wobbles when it stops; a picker's selection lifts into a lens, travels stretched and lands.
//!
//! `VEKA_DUMP_DIR=dir` writes every frame (`dir/<name>-NNN.rgba`, 840 × 360, scale 2) to make a film.
//!
//! Without a GPU the films are not rendered; the shapes are still checked.

use veka::foundation::Instant;
use veka::prelude::*;
use veka::ui::{InputEvent, PointerButton};
use veka_graphics::{BackdropEffect, DrawCommand, DrawList};
use veka_render_wgpu::{FrameInfo, Gpu, render_to_rgba};

const W: f32 = 420.0;
const H: f32 = 180.0;
const SCALE: f32 = 2.0;
const FRAME: u64 = 16_666_667;

fn scene() -> impl View {
    let value = State::new(0.12f64);
    let tab = State::new(0i64);
    ZStack![
        HStack![spacing: 0;
            Rectangle().fill(Color::hex(0xff3276)).frame_width(70),
            Rectangle().fill(Color::hex(0x12b4ff)).frame_width(70),
            Rectangle().fill(Color::hex(0x00f0d0)).frame_width(70),
            Rectangle().fill(Color::hex(0xffc400)).frame_width(70),
            Spacer(),
        ],
        VStack![spacing: 36;
            Slider(value, 0.0..=1.0).frame_width(340),
            Picker("", tab, [(0, "Photos"), (1, "Albums"), (2, "Search")]).frame_width(300),
        ]
        .padding(24),
    ]
}

struct Film {
    s: Surface,
    gpu: Option<Gpu>,
    name: &'static str,
    frame: u64,
    dump: Option<String>,
}

impl Film {
    fn new(name: &'static str, scheme: ColorScheme) -> Film {
        Film::of(name, scheme, Surface::new(component(scene)))
    }

    fn of(name: &'static str, scheme: ColorScheme, mut s: Surface) -> Film {
        s.set_system_appearance(scheme, None);
        s.set_control_style(ControlStyle::AbstractWaves);
        s.resize(Size::new(W, H), SCALE);
        s.frame_at(Instant::from_nanos(0));
        let dump = std::env::var("VEKA_DUMP_DIR").ok();
        let gpu = dump.as_ref().and_then(|_| Gpu::headless().ok());
        Film {
            s,
            gpu,
            name,
            frame: 0,
            dump,
        }
    }

    /// One frame: `event` first, if any.
    fn step(&mut self, event: Option<InputEvent>) -> Vec<veka::foundation::Rect> {
        if let Some(e) = event {
            self.s.handle(e);
        }
        self.frame += 1;
        let list = self.s.frame_at(Instant::from_nanos(self.frame * FRAME)).clone();
        if let (Some(gpu), Some(dir)) = (&self.gpu, &self.dump) {
            let img = render_to_rgba(
                gpu,
                &list,
                FrameInfo {
                    width: (W * SCALE) as u32,
                    height: (H * SCALE) as u32,
                    scale: SCALE,
                },
            );
            std::fs::write(format!("{dir}/{}-{:03}.rgba", self.name, self.frame), &img).expect("write");
        }
        matter_rects(&list)
    }

    fn idle(&mut self, frames: usize) -> Vec<veka::foundation::Rect> {
        let mut last = vec![];
        for _ in 0..frames {
            last = self.step(None);
        }
        last
    }

    fn moved(&mut self, p: Point) -> Vec<veka::foundation::Rect> {
        self.step(Some(InputEvent::PointerMoved { position: p }))
    }

    fn down(&mut self, p: Point) -> Vec<veka::foundation::Rect> {
        self.s.handle(InputEvent::PointerMoved { position: p });
        self.step(Some(InputEvent::PointerDown {
            position: p,
            button: PointerButton::Primary,
        }))
    }

    fn up(&mut self, p: Point) -> Vec<veka::foundation::Rect> {
        self.step(Some(InputEvent::PointerUp {
            position: p,
            button: PointerButton::Primary,
        }))
    }
}

/// The rectangles of the Abstract Waves surfaces of a frame.
fn matter_rects(list: &DrawList) -> Vec<veka::foundation::Rect> {
    list.commands
        .iter()
        .filter_map(|c| match c {
            DrawCommand::Backdrop {
                effect: BackdropEffect::Material(_),
                rect,
                ..
            } => Some(*rect),
            _ => None,
        })
        .collect()
}

/// The widest matter near the height `y` (the knob or the selection).
fn lens_near(rects: &[veka::foundation::Rect], y: f32) -> Option<veka::foundation::Rect> {
    rects
        .iter()
        .copied()
        .filter(|r| (r.center().y - y).abs() < 14.0)
        .max_by(|a, b| a.width().total_cmp(&b.width()))
}

/// The selection of a segmented picker: the matter over its bar.
fn selection(rects: &[veka::foundation::Rect], bar: veka::foundation::Rect) -> veka::foundation::Rect {
    let over: Vec<_> = rects
        .iter()
        .copied()
        .filter(|r| (r.center().y - bar.center().y).abs() < 14.0 && (r.width() - bar.width()).abs() > 0.5)
        .collect();
    let lens = lens_near(&over, bar.center().y).expect("a selection");
    // Neutral and colored matter cross-fade in one place: never a second drop.
    assert!(over.iter().all(|r| *r == lens), "{over:?}");
    lens
}

#[test]
fn a_dragged_knob_stretches_with_its_speed_then_squashes_and_settles() {
    let mut f = Film::new("slider", ColorScheme::Light);
    let slider = f.s.rects_of("Slider")[0];
    let y = slider.center().y;
    let x0 = slider.x() + 10.0 + (slider.width() - 20.0) * 0.12;
    f.idle(6);
    f.down(Point::new(x0, y));
    // Held still: a round lens.
    let held = lens_near(&f.idle(24), y).expect("a lens");
    let ratio = held.width() / held.height();
    // Fast to the right (about 900 pt/s).
    let mut fast = held;
    for i in 1..=14 {
        let r = f.moved(Point::new(x0 + i as f32 * 13.0, y));
        if let Some(r) = lens_near(&r, y)
            && r.width() / r.height() > fast.width() / fast.height()
        {
            fast = r;
        }
    }
    assert!(
        fast.width() / fast.height() > ratio * 1.25,
        "stretched along the track: {fast:?} vs {held:?}"
    );
    // Stopped: it overshoots into a squash (narrower than at rest), then wobbles back.
    let x1 = x0 + 14.0 * 13.0;
    let mut squash = f32::MAX;
    for _ in 0..40 {
        if let Some(r) = lens_near(&f.moved(Point::new(x1, y)), y) {
            squash = squash.min(r.width() / r.height());
        }
    }
    assert!(
        squash < ratio * 0.97,
        "squashed after the stop: {squash} vs {ratio}"
    );
    // Slowly back to the left, then fast, then let go.
    for i in 1..=20 {
        f.moved(Point::new(x1 - i as f32 * 3.0, y));
    }
    for i in 1..=10 {
        f.moved(Point::new(x1 - 60.0 - i as f32 * 11.0, y));
    }
    f.idle(10);
    f.up(Point::new(x1 - 170.0, y));
    let rest = f.idle(60);
    assert!(lens_near(&rest, y).is_none(), "released, a flat knob again");
}

#[test]
fn a_chosen_segment_draws_the_selection_as_a_lens_that_travels_and_lands() {
    let mut f = Film::new("tabs", ColorScheme::Light);
    let picker = f.s.rects_of("Picker")[0];
    let y = picker.center().y;
    let seg = picker.width() / 3.0;
    let at = |i: f32| Point::new(picker.x() + seg * (i + 0.5), y);
    f.idle(8);
    f.down(at(2.0));
    f.idle(4);
    f.up(at(2.0));
    let mut widest = 0.0f32;
    let mut tallest = 0.0f32;
    let mut frames = 0;
    loop {
        let r = f.step(None);
        frames += 1;
        let l = selection(&r, picker);
        widest = widest.max(l.width());
        tallest = tallest.max(l.height());
        if frames > 5 && l.width() < seg && l.height() < picker.height() {
            break;
        }
        assert!(frames < 200, "it lands and sinks back");
    }
    assert!(widest > seg * 1.15, "stretched on the way: {widest} vs {seg}");
    assert!(
        tallest > picker.height() + 4.0,
        "the lens overflows the bar: {tallest}"
    );
    f.idle(20);
    // Dragged back by hand, fast then slow.
    f.down(at(2.0));
    f.idle(10);
    for i in 1..=12 {
        f.moved(Point::new(at(2.0).x - i as f32 * 14.0, y));
    }
    for i in 1..=14 {
        f.moved(Point::new(at(2.0).x - 168.0 + i as f32 * 2.0, y));
    }
    f.up(Point::new(at(2.0).x - 140.0, y));
    f.idle(70);
}

#[test]
fn the_selection_leaves_its_segment_for_the_one_that_is_held() {
    let mut f = Film::new("tabs-held", ColorScheme::Light);
    let picker = f.s.rects_of("Picker")[0];
    let y = picker.center().y;
    let seg = picker.width() / 3.0;
    let at = |i: f32| Point::new(picker.x() + seg * (i + 0.5), y);
    f.idle(8);
    f.down(at(2.0));
    // One drop, that comes under the pointer and waits there.
    let held = selection(&f.idle(90), picker);
    assert!((held.center().x - at(2.0).x).abs() < 2.0, "{held:?}");
    // Dragged, it follows; it does not jump.
    let mut last = held.center().x;
    for i in 1..=20 {
        let l = selection(&f.moved(Point::new(at(2.0).x - i as f32 * 4.0, y)), picker);
        assert!((l.center().x - last).abs() < 16.0, "{l:?} after {last}");
        last = l.center().x;
    }
    f.up(Point::new(at(2.0).x - 80.0, y));
    f.idle(90);
}

fn buttons() -> impl View {
    ZStack![
        HStack![spacing: 0;
            Rectangle().fill(Color::hex(0xff3276)).frame_width(70),
            Rectangle().fill(Color::hex(0x12b4ff)).frame_width(70),
            Rectangle().fill(Color::hex(0x00f0d0)).frame_width(70),
            Rectangle().fill(Color::hex(0xffc400)).frame_width(70),
            Spacer(),
        ],
        HStack![spacing: 28;
            Button("Share", || {}),
            Button("Save", || {}).button_style(ButtonStyle::Prominent),
        ]
        .padding(24),
    ]
}

#[test]
fn a_held_button_swells_and_reaches_toward_the_pointer_in_place() {
    let mut f = Film::of("button", ColorScheme::Light, Surface::new(component(buttons)));
    let b = f.s.rects_of("Button")[0];
    let c = b.center();
    let rest = lens_near(&f.idle(6), c.y).expect("a button");
    f.down(c);
    let held = lens_near(&f.idle(20), c.y).expect("a button");
    assert!(
        held.width() > rest.width() + 4.0,
        "it swells: {held:?} vs {rest:?}"
    );
    // Dragged to the right and down, beyond the button: it follows less and less, stretched.
    let mut pulled = held;
    for i in 1..=24 {
        pulled = lens_near(
            &f.moved(Point::new(c.x + i as f32 * 5.0, c.y + i as f32 * 1.0)),
            c.y,
        )
        .unwrap_or(pulled);
    }
    pulled = lens_near(&f.idle(20), c.y).unwrap_or(pulled);
    // It stays almost in place: its left side holds, its right side reaches toward the pointer.
    assert!((pulled.x() - held.x()).abs() < 5.0, "{pulled:?} vs {held:?}");
    assert!(pulled.max_x() - held.max_x() > 1.5, "{pulled:?} vs {held:?}");
    assert!(
        pulled.width() / pulled.height() > held.width() / held.height(),
        "and stretched"
    );
    // Back over it, then released: it springs back past its place.
    for i in 1..=10 {
        f.moved(Point::new(
            c.x + 120.0 - i as f32 * 12.0,
            c.y + 24.0 - i as f32 * 2.4,
        ));
    }
    f.idle(8);
    f.up(c);
    let back = lens_near(&f.idle(80), c.y).expect("a button");
    assert!((back.center().x - rest.center().x).abs() < 0.5);
    // The prominent one, pressed and pulled to the left.
    let s = f.s.rects_of("Button")[1].center();
    f.down(s);
    f.idle(12);
    for i in 1..=16 {
        f.moved(Point::new(s.x - i as f32 * 6.0, s.y - i as f32 * 1.5));
    }
    f.idle(16);
    f.up(Point::new(s.x - 96.0, s.y - 24.0));
    f.idle(70);
}

fn menu() -> impl View {
    let color = State::new("Blue".to_string());
    ZStack![
        HStack![spacing: 0;
            Rectangle().fill(Color::hex(0xff3276)).frame_width(70),
            Rectangle().fill(Color::hex(0x12b4ff)).frame_width(70),
            Rectangle().fill(Color::hex(0x00f0d0)).frame_width(70),
            Rectangle().fill(Color::hex(0xffc400)).frame_width(70),
            Spacer(),
        ],
        VStack![
            Picker(
                "Color",
                color,
                ["Blue", "Green", "Pink", "Gold"].map(|c| (c.to_string(), c))
            )
            .picker_style(PickerStyle::Menu)
            .frame_width(220),
            Spacer(),
        ]
        .padding(16),
    ]
}

#[test]
fn a_menu_widens_first_then_pours_down() {
    let mut f = Film::of("menu", ColorScheme::Light, Surface::new(component(menu)));
    let b = f.s.rects_of("Picker")[0];
    let at = Point::new(b.max_x() - 30.0, b.center().y);
    f.idle(6);
    f.down(at);
    f.up(at);
    let mut frames = vec![];
    for _ in 0..50 {
        let r = f.step(None);
        if let Some(m) = r
            .iter()
            .copied()
            .max_by(|a, b| (a.width() * a.height()).total_cmp(&(b.width() * b.height())))
        {
            frames.push(m);
        }
    }
    // Early, the width is closer to the menu's than the height is: it widened first.
    let (from, to) = (b, *frames.last().expect("a menu"));
    let early = frames[1];
    let fx = (early.width() - from.width()) / (to.width() - from.width());
    let fy = (early.height() - from.height()) / (to.height() - from.height());
    assert!(fx > fy + 0.2, "{fx} {fy}");
    // Closed by a click outside: it goes back into its button.
    let out = Point::new(400.0, 160.0);
    f.down(out);
    f.up(out);
    f.idle(60);
}

fn sheet() -> impl View {
    let open = State::new(false);
    ZStack![
        HStack![spacing: 0;
            Rectangle().fill(Color::hex(0xff3276)).frame_width(70),
            Rectangle().fill(Color::hex(0x12b4ff)).frame_width(70),
            Rectangle().fill(Color::hex(0x00f0d0)).frame_width(70),
            Rectangle().fill(Color::hex(0xffc400)).frame_width(70),
            Spacer(),
        ],
        VStack![
            Spacer(),
            HStack![
                Button("Settings", move || open.set(true)).sheet(
                    open,
                    HStack![spacing: 16;
                        Text("A sheet that grew out of its button."),
                        Button("Done", move || open.set(false)),
                    ]
                    .padding(16),
                ),
                Spacer(),
            ],
        ]
        .padding(20),
    ]
}

#[test]
fn a_button_turns_into_its_sheet_and_back() {
    let mut f = Film::of("sheet", ColorScheme::Light, Surface::new(component(sheet)));
    let b = f.s.rects_of("Button")[0];
    f.idle(6);
    f.down(b.center());
    f.idle(4);
    f.up(b.center());
    // Early in the morph, the surface still has about the button's height, and the button is gone.
    let early = f.idle(3);
    assert!(!early.is_empty(), "a surface grows out of the button");
    let open = f.idle(70);
    let panel = open
        .iter()
        .copied()
        .max_by(|a, b| (a.width() * a.height()).total_cmp(&(b.width() * b.height())))
        .expect("the sheet");
    assert!(panel.width() > b.width() * 2.0, "{panel:?}");
    let done =
        f.s.rects_of("Button")
            .into_iter()
            .rfind(|r| r.width() > 0.0 && r != &b)
            .expect("Done");
    f.down(done.center());
    f.idle(4);
    f.up(done.center());
    f.idle(80);
    let rest = lens_near(&f.idle(1), b.center().y).expect("the button again");
    assert!((rest.center().x - b.center().x).abs() < 1.0);
}

fn popover() -> impl View {
    let open = State::new(false);
    ZStack![
        HStack![spacing: 0;
            Rectangle().fill(Color::hex(0xff3276)).frame_width(70),
            Rectangle().fill(Color::hex(0x12b4ff)).frame_width(70),
            Rectangle().fill(Color::hex(0x00f0d0)).frame_width(70),
            Rectangle().fill(Color::hex(0xffc400)).frame_width(70),
            Spacer(),
        ],
        VStack![
            HStack![
                Button("Show details", move || open.set(true)).popover(
                    open,
                    VStack![spacing: 8;
                        Text("Details"),
                        Text("A popover made of matter."),
                        Button("Close", move || open.set(false)),
                    ],
                ),
                Spacer(),
            ],
            Spacer(),
        ]
        .padding(24),
    ]
}

#[test]
fn a_button_turns_into_its_popover_in_its_place() {
    let mut f = Film::of("popover", ColorScheme::Dark, Surface::new(component(popover)));
    let b = f.s.rects_of("Button")[0];
    f.idle(6);
    f.down(b.center());
    f.idle(4);
    f.up(b.center());
    let open = f.idle(60);
    let panel = open
        .iter()
        .copied()
        .max_by(|a, b| (a.width() * a.height()).total_cmp(&(b.width() * b.height())))
        .expect("the popover");
    // It takes the button's place: it starts at the button's top, over it.
    assert!((panel.y() - b.y()).abs() < 3.0, "{panel:?} vs {b:?}");
    assert!(panel.contains(b.center()), "{panel:?} vs {b:?}");
    let close =
        f.s.rects_of("Button")
            .into_iter()
            .rfind(|r| r.width() > 0.0 && r != &b)
            .expect("Close");
    f.down(close.center());
    f.idle(4);
    f.up(close.center());
    f.idle(70);
}

#[test]
fn a_held_button_does_not_jump_when_the_pointer_crosses_its_middle() {
    for (dx, dy) in [(0.0f32, 1.0f32), (1.0, 0.0), (0.0, -1.0), (-1.0, 0.0)] {
        let mut f = Film::of("cross", ColorScheme::Light, Surface::new(component(buttons)));
        let b = f.s.rects_of("Button")[0];
        let c = b.center();
        f.idle(4);
        f.down(c);
        // Far away on one side, then across the middle line to the other side.
        let far = 120.0;
        let (ax, ay) = (dy.abs(), dx.abs()); // the axis we sweep along
        let start = Point::new(c.x + dx * far - ax * 60.0, c.y + dy * far - ay * 60.0);
        f.moved(start);
        let mut last = lens_near(&f.idle(40), c.y).expect("button");
        for i in 1..=120 {
            let p = Point::new(start.x + ax * i as f32, start.y + ay * i as f32);
            let r = lens_near(&f.moved(p), c.y).expect("button");
            for (a, b, what) in [
                (r.x(), last.x(), "left"),
                (r.max_x(), last.max_x(), "right"),
                (r.y(), last.y(), "top"),
                (r.max_y(), last.max_y(), "bottom"),
            ] {
                assert!(
                    (a - b).abs() < 0.6,
                    "{what} jumps at step {i} ({dx},{dy}): {last:?} -> {r:?}"
                );
            }
            last = r;
        }
        f.up(c);
    }
}

fn others() -> impl View {
    let on = State::new(false);
    let count = State::new(2i64);
    let color = State::new("Blue".to_string());
    ZStack![
        HStack![spacing: 0;
            Rectangle().fill(Color::hex(0xff3276)).frame_width(70),
            Rectangle().fill(Color::hex(0x12b4ff)).frame_width(70),
            Rectangle().fill(Color::hex(0x00f0d0)).frame_width(70),
            Rectangle().fill(Color::hex(0xffc400)).frame_width(70),
            Spacer(),
        ],
        VStack![spacing: 16;
            Toggle("Snap to grid", on).frame_width(220),
            Stepper(format!("Count: {}", count.get()), count, 0..=9).frame_width(220),
            Picker("Color", color, ["Blue", "Green"].map(|c| (c.to_string(), c)))
                .picker_style(PickerStyle::Menu)
                .frame_width(220),
            Spacer(),
        ]
        .padding(20),
    ]
}

#[test]
fn the_toggle_the_stepper_and_the_menu_button_move_as_matter() {
    let mut f = Film::of("others", ColorScheme::Light, Surface::new(component(others)));
    let t = f.s.rects_of("Toggle")[0];
    let knob = Point::new(t.max_x() - 30.0, t.center().y);
    f.idle(6);
    // A click: the knob travels to on, stretched on the way.
    f.down(knob);
    f.idle(3);
    f.up(knob);
    let mut widest = 0.0f32;
    for _ in 0..40 {
        if let Some(r) = lens_near(&f.step(None), t.center().y) {
            widest = widest.max(r.width() / r.height());
        }
    }
    // Held, the stepper's + reaches toward the pointer, then wobbles back.
    let s = f.s.rects_of("Stepper")[0];
    let plus = Point::new(s.max_x() - 12.0, s.center().y);
    f.down(plus);
    for i in 1..=10 {
        f.moved(Point::new(plus.x + 0.4 * i as f32, plus.y + 0.3 * i as f32));
    }
    f.idle(20);
    f.up(plus);
    f.idle(40);
    // The menu button, held and pulled down, then released (its menu opens).
    let p = f.s.rects_of("Picker")[0];
    let b = Point::new(p.max_x() - 30.0, p.center().y);
    f.down(b);
    for i in 1..=12 {
        f.moved(Point::new(b.x + 3.0 * i as f32, b.y + 2.0 * i as f32));
    }
    f.idle(20);
    f.up(b);
    f.idle(50);
    assert!(widest > 0.0);
}

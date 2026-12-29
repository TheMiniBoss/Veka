//! Color and life (Veka Guidelines): the same app in `calm`, `balanced` and `vivid`, light and dark, and
//! with its window inactive. With `VEKA_DUMP_DIR`, writes the captures (`life-<vibrance>-<scheme>.rgba`).

use veka::graphics::{BackdropEffect, DrawCommand, MaterialKind};
use veka::prelude::*;
use veka::ui::Vibrance;
use veka::ui::views::{ButtonStyle, Chroma, Material, SymbolTile};
use veka::ui::views::{ambient_amount, ambient_mesh};
use veka::ui::{InputEvent, PointerButton};

const W: f32 = 1100.0;
const H: f32 = 680.0;

fn rounded(r: f32) -> Shape {
    Shape::RoundedRectangle(CornerRadii::all(r))
}

/// A quiet panel of matter: neutral itself, it bends the color behind it.
fn panel(content: Element, r: f32) -> Element {
    content.material(
        Material::abstract_waves()
            .chroma(Chroma::Monochrome)
            .shape(rounded(r)),
    )
}

fn row(title: &str, symbol: &str, tile: Token, selected: bool) -> Element {
    let label =
        HStack![spacing: 0; LabelWith(Text(title), SymbolTile(symbol, tile)), Spacer()].padding_hv(10.0, 5.0);
    if selected {
        label.material(Material::abstract_waves().shape(rounded(10.0)))
    } else {
        label
    }
}

fn card(title: &str, detail: &str, symbol: &str) -> Element {
    panel(
        VStack![alignment: Alignment::Leading, spacing: 8;
            SystemImage(symbol).font(Font::Title),
            Text(title).font(Font::Headline),
            Text(detail).font(Font::Footnote).foreground(Token::Foreground.secondary()),
        ]
        .padding(16)
        .frame(220, 130),
        16.0,
    )
}

fn app() -> Element {
    let segment = State::new(String::from("Grid"));
    let sync = State::new(true);
    let sidebar = panel(
        VStack![alignment: Alignment::Leading, spacing: 4;
            Text("Atelier").font(Font::Title2).padding_hv(10.0, 8.0),
            row("Projects", "folder", Token::Blue, true),
            row("Recent", "clock", Token::Orange, false),
            row("Shared", "person.2", Token::Green, false),
            row("Favorites", "star", Token::Yellow, false),
            Spacer(),
            row("Trash", "trash", Token::Gray, false),
        ]
        .padding(10)
        .frame(220, 600),
        18.0,
    );
    let banner = HStack![spacing: 10;
        SystemImage("checkmark.circle.fill").foreground(Token::Success),
        Text("Export finished: 12 files"),
        Spacer(),
        Button("Show", || {}).button_style(ButtonStyle::Plain),
    ]
    .padding_hv(14.0, 10.0)
    .material(
        Material::abstract_waves()
            .spectrum(Token::Success)
            .shape(rounded(14.0)),
    );
    let detail = VStack![alignment: Alignment::Leading, spacing: 18;
        HStack![spacing: 12;
            Text("Projects").font(Font::LargeTitle),
            Spacer(),
            Picker("", segment, ["Grid", "List"].map(|s| (s.to_string(), s))).frame_width(160),
        ],
        banner,
        HStack![spacing: 16;
            card("Brand book", "Edited 2 hours ago", "book.closed"),
            card("Launch video", "Rendering, 64 %", "film").working(true),
            card("Website", "Shared with 3 people", "globe"),
        ],
        HStack![spacing: 16;
            card("Icons", "48 symbols", "square.grid.2x2"),
            card("Palette", "Accent and spectrum", "paintpalette"),
            Spacer(),
        ],
        Spacer(),
        HStack![spacing: 10;
            Toggle("Sync", sync).frame_width(140),
            Spacer(),
            Button("Cancel", || {}),
            Button("Share", || {}).button_style(ButtonStyle::Prominent),
        ],
    ]
    .frame(800, 600);
    HStack![spacing: 20; sidebar, detail]
        .padding(20)
        .frame(W, H)
        .ambient_background()
        .background(Token::WindowBackground)
}

fn open(vibrance: Vibrance, scheme: ColorScheme, active: bool) -> Surface {
    let mut s = Surface::new(veka::ui::component(move || app().vibrance(vibrance)));
    s.resize(Size::new(W, H), 1.0);
    s.set_system_appearance(scheme, None);
    s.set_window_info(veka::foundation::WindowInfo {
        active,
        ..Default::default()
    });
    s
}

fn dump(s: &mut Surface, name: &str) {
    if let (Ok(gpu), Ok(dir)) = (veka_render_wgpu::Gpu::headless(), std::env::var("VEKA_DUMP_DIR")) {
        let frame = veka_render_wgpu::FrameInfo {
            width: W as u32,
            height: H as u32,
            scale: 1.0,
        };
        let img = veka_render_wgpu::render_to_rgba(&gpu, &s.frame().clone(), frame);
        std::fs::write(format!("{dir}/{name}.rgba"), &img).unwrap();
    }
}

fn meshes(list: &veka::graphics::DrawList) -> usize {
    list.commands
        .iter()
        .filter(|c| format!("{c:?}").contains("Mesh("))
        .count()
}

#[test]
fn the_ambient_background_follows_the_vibrance_and_the_window() {
    for (vibrance, name) in [
        (Vibrance::Calm, "calm"),
        (Vibrance::Balanced, "balanced"),
        (Vibrance::Vivid, "vivid"),
    ] {
        for (scheme, sname) in [(ColorScheme::Light, "light"), (ColorScheme::Dark, "dark")] {
            let mut s = open(vibrance, scheme, true);
            let list = s.frame().clone();
            // Calm: no ambient background; balanced and vivid: one, which keeps drifting (a few frames
            // a second, not every frame).
            assert_eq!(
                meshes(&list),
                usize::from(vibrance != Vibrance::Calm),
                "{name} {sname}"
            );
            if vibrance != Vibrance::Calm {
                assert!(list.waves.drifting, "{name} {sname}");
            }
            dump(&mut s, &format!("life-{name}-{sname}"));
        }
    }
    // Inactive: still there, softer, and still (no frame requested for it).
    let mut s = open(Vibrance::Balanced, ColorScheme::Light, false);
    let list = s.frame().clone();
    assert_eq!(meshes(&list), 1);
    dump(&mut s, "life-balanced-light-inactive");
}

#[test]
fn the_ambient_drift_draws_ten_frames_a_second_not_every_frame() {
    use veka::foundation::Instant;
    let at = |s: f64| Instant::from_nanos((s * 1e9) as u64);
    let middle = |list: &veka::graphics::DrawList| {
        list.commands.iter().find_map(|c| match c {
            DrawCommand::FillShape {
                paint: Paint::Mesh(m),
                ..
            } => Some(m.at(1, 1).position),
            _ => None,
        })
    };
    let quiet = |active| {
        let mut s = Surface::new(veka::ui::component(|| {
            Text("Quiet").ambient_background().vibrance(Vibrance::Balanced)
        }));
        s.resize(Size::new(W, H), 1.0);
        s.set_window_info(veka::foundation::WindowInfo {
            active,
            ..Default::default()
        });
        for i in 0..120 {
            s.frame_at(at(8.0 + f64::from(i) / 60.0));
        }
        s
    };
    let mut s = quiet(true);
    let first = middle(&s.frame_at(at(10.0)).clone()).unwrap();
    // Nothing to draw at the display's rate: the host waits for the next step of the drift.
    assert!(!s.needs_frame());
    let wait = s.next_frame_delay(at(10.0)).unwrap();
    assert!(!wait.is_zero() && wait <= veka::ui::DRIFT_STEP, "{wait:?}");
    // Before the step, the same picture; at the step, the drift moved on, and the next step is a
    // whole step away.
    let step = 10.0 + wait.as_secs_f64();
    assert_eq!(middle(&s.frame_at(at(step - 0.01)).clone()), Some(first));
    assert_ne!(middle(&s.frame_at(at(step)).clone()), Some(first));
    assert_eq!(s.next_frame_delay(at(step)), Some(veka::ui::DRIFT_STEP));
    // An inactive window does not drift at all.
    let mut still = quiet(false);
    still.frame_at(at(10.0));
    assert!(!still.needs_frame());
    assert_eq!(still.next_frame_delay(at(10.0)), None);
}

#[test]
fn the_amount_of_color_rises_with_the_vibrance_and_falls_when_inactive() {
    let env = |vibrance, active| veka::ui::Environment {
        vibrance,
        window: veka::foundation::WindowInfo {
            active,
            ..Default::default()
        },
        ..Default::default()
    };
    let calm = ambient_amount(&env(Vibrance::Calm, true));
    let balanced = ambient_amount(&env(Vibrance::Balanced, true));
    let vivid = ambient_amount(&env(Vibrance::Vivid, true));
    assert_eq!(calm, 0.0);
    assert!(0.0 < balanced && balanced < vivid && vivid < 0.5);
    assert!(ambient_amount(&env(Vibrance::Balanced, false)) < balanced);
    assert!(ambient_mesh(&env(Vibrance::Calm, true), 0.0).is_none());
    // The middle point drifts with time.
    let a = ambient_mesh(&env(Vibrance::Balanced, true), 0.0).unwrap();
    let b = ambient_mesh(&env(Vibrance::Balanced, true), 9.0).unwrap();
    assert_ne!(a.at(1, 1).position, b.at(1, 1).position);
    // Matter shows less of its color when calm, and much less in an inactive window.
    assert!(env(Vibrance::Calm, true).chroma_scale() < env(Vibrance::Balanced, true).chroma_scale());
    assert!(env(Vibrance::Balanced, false).chroma_scale() < 0.5);
}

/// The Abstract Waves materials of a frame (their settings).
fn waves(list: &veka::graphics::DrawList) -> Vec<veka::graphics::AbstractWavesMaterial> {
    list.commands
        .iter()
        .filter_map(|c| match c {
            DrawCommand::Backdrop {
                effect: BackdropEffect::Material(m),
                ..
            } => match &m.kind {
                MaterialKind::AbstractWaves(w) => Some(*w),
                #[allow(unreachable_patterns)]
                _ => None,
            },
            _ => None,
        })
        .collect()
}

#[test]
fn a_working_surface_flows_and_takes_its_color() {
    let quiet = || {
        Text("Job")
            .frame(200, 80)
            .material(Material::abstract_waves().chroma(Chroma::Monochrome).speed(0.0))
    };
    let mut idle = Surface::new(veka::ui::component(quiet));
    idle.resize(Size::new(300.0, 200.0), 1.0);
    let w = waves(&idle.frame().clone());
    assert_eq!((w[0].chroma, w[0].speed), (0.0, 0.0));
    let mut busy = Surface::new(veka::ui::component(move || quiet().working(true)));
    busy.resize(Size::new(300.0, 200.0), 1.0);
    let list = busy.frame().clone();
    let w = waves(&list);
    assert_eq!(w[0].chroma, 1.0);
    assert!(w[0].speed > 1.0);
    assert!(list.waves.animated);
}

/// Waves at rest take a picture every so often, none in a window that is not in front, and start again from where
/// they stopped. What answers the user, or shows work, takes every frame.
#[test]
fn waves_at_rest_do_not_draw_at_the_rate_of_the_display() {
    let at = |t: f64| veka::foundation::Instant::from_nanos((t * 1e9) as u64);
    let window = |s: &mut Surface, active| {
        s.set_window_info(veka::foundation::WindowInfo {
            active,
            ..Default::default()
        });
    };
    let flow = |s: &mut Surface, t: f64| {
        let w = s.frame_at(at(t)).waves;
        w.time - w.paused
    };
    // Half a second, at the pace of waves at rest.
    let half = |s: &mut Surface, from: f64| {
        for i in 1..20 {
            flow(s, from + f64::from(i) * 0.025);
        }
        flow(s, from + 0.5)
    };
    let make = |speed: Option<f32>, working: bool| {
        let waves = Material::abstract_waves();
        let waves = speed.map_or(waves.clone(), |s| waves.speed(s));
        let mut s = Surface::new(veka::ui::component(move || {
            Text("Waves")
                .frame(200, 80)
                .material(waves.clone())
                .working(working)
        }));
        s.resize(Size::new(300.0, 200.0), 1.0);
        window(&mut s, true);
        s.frame_at(at(10.0));
        s
    };
    let mut s = make(None, false);
    assert!(!s.needs_frame_now());
    assert_eq!(s.next_frame_delay(at(10.0)), Some(veka::ui::FLOW_STEP));
    // A host that knows nothing of the delay still draws.
    assert!(s.needs_frame() && s.is_animating());
    // The pointer moving does not put the next picture off.
    s.set_now(at(10.016));
    assert!(s.next_frame_delay(at(10.016)).unwrap() < std::time::Duration::from_millis(3));
    let before = flow(&mut s, 11.0);
    assert!((half(&mut s, 11.0) - before - 0.5).abs() < 1e-3);

    window(&mut s, false);
    let stopped = flow(&mut s, 11.5);
    assert!(!s.needs_frame());
    assert_eq!(s.next_frame_delay(at(11.5)), None);
    assert!((flow(&mut s, 60.0) - stopped).abs() < 1e-3);
    window(&mut s, true);
    assert!((flow(&mut s, 90.0) - stopped).abs() < 1e-3, "no jump");
    assert!((half(&mut s, 90.0) - stopped - 0.5).abs() < 1e-3);
    // The menu bar of a Mac lays the views out as the window comes back, before its first frame.
    window(&mut s, false);
    let stopped = flow(&mut s, 90.5);
    window(&mut s, true);
    s.menu_bar_for(true);
    assert!((flow(&mut s, 101.7) - stopped).abs() < 1e-3, "no jump");
    // Nor for a window that was hidden, whose frames stopped on their own.
    assert!((flow(&mut s, 120.0) - stopped).abs() < 1e-3, "no jump");

    // A press takes every frame.
    s.handle(InputEvent::PointerDown {
        position: Point::new(150.0, 100.0),
        button: PointerButton::Primary,
    });
    s.frame_at(at(120.1));
    assert!(s.needs_frame_now());

    assert!(make(Some(3.0), false).needs_frame_now(), "fast waves");
    let mut busy = make(None, true);
    window(&mut busy, false);
    busy.frame_at(at(11.0));
    assert!(busy.needs_frame_now(), "work shows in any window");
}

#[test]
fn a_celebration_blooms_once_when_its_value_changes() {
    let mut s = Surface::new(veka::ui::component(move || {
        let done = State::new(0i64);
        VStack![spacing: 20;
            Text("Export").frame(200, 80)
                .material(Material::abstract_waves().chroma(Chroma::Monochrome))
                .celebrate(done.get()),
            Button("Finish", move || done.set(done.get() + 1)),
        ]
    }));
    s.resize(Size::new(300.0, 300.0), 1.0);
    s.frame();
    // Not when it first appears.
    for i in 1..=5 {
        let list = s
            .frame_at(veka::foundation::Instant::from_nanos(i * 16_000_000))
            .clone();
        assert!(waves(&list)[0].focus.is_none());
    }
    let i = s.texts().iter().position(|t| t == "Finish").unwrap();
    let p = s.rects_of("Text")[i].center();
    s.handle(InputEvent::PointerMoved { position: p });
    s.handle(InputEvent::PointerDown {
        position: p,
        button: PointerButton::Primary,
    });
    s.handle(InputEvent::PointerUp {
        position: p,
        button: PointerButton::Primary,
    });
    let list = s.frame().clone();
    let bloom = waves(&list)[0].focus.expect("a bloom");
    assert_eq!((bloom.from, bloom.to), (1.0, 0.0));
    assert!(list.waves.settling_until > list.waves.time);
}

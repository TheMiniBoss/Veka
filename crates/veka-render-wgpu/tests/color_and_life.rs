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
            // Calm: no ambient background; balanced and vivid: one, which keeps drifting.
            assert_eq!(
                meshes(&list),
                usize::from(vibrance != Vibrance::Calm),
                "{name} {sname}"
            );
            if vibrance != Vibrance::Calm {
                assert!(list.waves.animated, "{name} {sname}");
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
                MaterialKind::AbstractWaves(w) => Some(w.clone()),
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
    let mut idle = Surface::new(veka::ui::component(move || quiet()));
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

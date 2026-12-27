//! The Figma kit of Veka: `figma/kit.json` and the pictures of the material in `figma/waves/`, from which
//! the plugin of `figma/plugin/` builds the components.
//!
//! Both are read from what Veka draws: each control is laid out headlessly in light and in dark, its draw
//! list becomes layers, and the two colors of each paint become one Figma variable. `cargo xtask figma-kit`
//! rewrites the files (it needs a GPU, or a software one, for the pictures). Without it, the test checks on
//! Linux that the committed kit still matches the controls and the material.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use serde_json::{Map, Value, json};
use veka::prelude::*;
use veka::ui::colora::{Radius, Spacing, default_color, default_tokens};
use veka::ui::{InputEvent, PointerButton};
use veka_foundation::Instant;
use veka_graphics::{
    BackdropEffect, DrawCommand, DrawList, Glyph, MaterialEffect, MaterialKind, Paint, Path, PathEl, Shape,
};
use veka_render_wgpu::{FrameInfo, Gpu, render_to_rgba};

/// The room each control is laid out in.
const ROOM: (f32, f32) = (400.0, 300.0);
/// The material's pictures, in pixels per point.
const SCALE: f32 = 2.0;
/// Painted behind a control to find its frame; never a color of Veka.
const MARKER: u32 = 0x010203;

#[derive(Clone, Copy, PartialEq)]
enum Layout {
    /// The frame follows its label (buttons).
    Hug,
    /// A label on the left, the control on the right.
    Row,
    /// Layers where Veka puts them.
    Free,
}

struct Spec {
    component: &'static str,
    /// `Property=Value`, or empty.
    variant: &'static str,
    layout: Layout,
    /// The texts in drawing order: (Figma text property, text).
    texts: &'static [(&'static str, &'static str)],
    /// The names of the shapes and lines, in drawing order: Figma layers, and colors that are not a
    /// token of Veka (`Control/Track`). A shape past the end is numbered.
    shapes: &'static [&'static str],
    view: fn() -> Element,
    /// Clicked in its middle before it is read (an open menu).
    open: bool,
}

fn menu() -> Element {
    Menu(
        "Actions",
        vec![
            Button("Copy", || {}),
            Button("Paste", || {}),
            Divider(),
            Button("Delete", || {}),
        ],
    )
}

fn segmented() -> Element {
    Picker("Label", State::new(0i64), [(0, "One"), (1, "Two"), (2, "Three")]).frame_width(320)
}

const SPECS: &[Spec] = &[
    Spec {
        component: "Button",
        variant: "Style=Default",
        layout: Layout::Hug,
        texts: &[("Label", "Button")],
        shapes: &["Background"],
        view: || Button("Button", || {}),
        open: false,
    },
    Spec {
        component: "Button",
        variant: "Style=Prominent",
        layout: Layout::Hug,
        texts: &[("Label", "Button")],
        shapes: &["Tint"],
        view: || Button("Button", || {}).button_style(ButtonStyle::Prominent),
        open: false,
    },
    Spec {
        component: "Button",
        variant: "Style=Plain",
        layout: Layout::Hug,
        texts: &[("Label", "Button")],
        shapes: &[],
        view: || Button("Button", || {}).button_style(ButtonStyle::Plain),
        open: false,
    },
    Spec {
        component: "Toggle",
        variant: "State=Off",
        layout: Layout::Row,
        texts: &[("Label", "Label")],
        shapes: &[
            "Track",
            "Off tone",
            "Off edge",
            "Knob shadow",
            "Knob edge",
            "Knob",
        ],
        view: || Toggle("Label", State::new(false)).frame_width(260),
        open: false,
    },
    Spec {
        component: "Toggle",
        variant: "State=On",
        layout: Layout::Row,
        texts: &[("Label", "Label")],
        shapes: &["Track", "Track tint", "Knob shadow", "Knob edge", "Knob"],
        view: || Toggle("Label", State::new(true)).frame_width(260),
        open: false,
    },
    Spec {
        component: "Slider",
        variant: "",
        layout: Layout::Free,
        texts: &[],
        shapes: &["Track", "Track tint", "Knob shadow", "Knob edge", "Knob"],
        view: || Slider(State::new(0.6f64), 0.0..=1.0).frame_width(200),
        open: false,
    },
    Spec {
        component: "Stepper",
        variant: "",
        layout: Layout::Row,
        texts: &[("Label", "Label")],
        shapes: &["Track", "Minus", "Plus", "Plus stem", "Divider"],
        view: || Stepper("Label", State::new(2i64), 1..=4).frame_width(260),
        open: false,
    },
    Spec {
        component: "Segmented picker",
        variant: "",
        layout: Layout::Row,
        texts: &[
            ("Label", "Label"),
            ("Segment 1", "One"),
            ("Segment 2", "Two"),
            ("Segment 3", "Three"),
        ],
        shapes: &["Track", "Selection shadow", "Selection edge", "Selection"],
        view: segmented,
        open: false,
    },
    Spec {
        component: "Text field",
        variant: "",
        layout: Layout::Free,
        texts: &[("Placeholder", "Placeholder")],
        shapes: &["Field", "Field border"],
        view: || TextField("Placeholder", State::new(String::new())).frame_width(220),
        open: false,
    },
    Spec {
        component: "Menu",
        variant: "State=Closed",
        layout: Layout::Hug,
        texts: &[("Title", "Actions")],
        shapes: &["Track", "Chevron"],
        view: menu,
        open: false,
    },
    Spec {
        component: "Menu",
        variant: "State=Open",
        layout: Layout::Free,
        texts: &[("Item 1", "Copy"), ("Item 2", "Paste"), ("Item 3", "Delete")],
        shapes: &["Menu shadow", "Menu edge", "Menu background", "Divider"],
        view: menu,
        open: true,
    },
    Spec {
        component: "Surface",
        variant: "",
        layout: Layout::Free,
        texts: &[("Title", "Title"), ("Content", "Content")],
        shapes: &[],
        view: || {
            VStack![alignment: Alignment::Leading, spacing: 8;
                Text("Title").font(Font::Headline),
                Text("Content")
            ]
            .padding(16)
            .frame_width(240)
            .frame_alignment(Alignment::Leading)
            .material(Material::abstract_waves())
        },
        open: false,
    },
];

/// Lays `view` out and returns its draw list once every animation is over.
fn draw(view: impl Fn() -> Element + 'static, scheme: ColorScheme, open: bool) -> DrawList {
    let mut surface = Surface::new(component(move || ZStack![view().background(Color::hex(MARKER))]));
    surface.set_system_appearance(scheme, None);
    surface.set_reduce_motion(true);
    surface.resize(Size::new(ROOM.0, ROOM.1), 1.0);
    let at = |frame: u64| Instant::from_nanos(1_000_000_000 + frame * 16_000_000);
    surface.frame_at(at(0));
    if open {
        let position = Point::new(ROOM.0 / 2.0, ROOM.1 / 2.0);
        let button = PointerButton::Primary;
        surface.handle(InputEvent::PointerMoved { position });
        surface.handle(InputEvent::PointerDown { position, button });
        surface.handle(InputEvent::PointerUp { position, button });
        // Away again: nothing is shown under the pointer.
        let position = Point::new(1.0, 1.0);
        surface.handle(InputEvent::PointerMoved { position });
    }
    for frame in 1..200 {
        surface.frame_at(at(frame));
    }
    surface.frame().clone()
}

fn is_marker(paint: &Paint) -> bool {
    matches!(paint, Paint::Solid(c) if *c == Color::hex(MARKER))
}

fn marker(list: &DrawList) -> Rect {
    list.commands
        .iter()
        .find_map(|c| match c {
            DrawCommand::FillShape { rect, paint, .. } if is_marker(paint) => Some(*rect),
            _ => None,
        })
        .expect("the marker behind the control")
}

/// The commands that draw something: not the window behind, the marker, or what is fully transparent.
fn visible(list: &DrawList) -> Vec<(DrawCommand, f32)> {
    let room = Rect::from_origin_size(Point::ZERO, Size::new(ROOM.0, ROOM.1));
    let mut opacity = vec![1.0f32];
    let mut out = Vec::new();
    for command in &list.commands {
        let now = *opacity.last().expect("opacity");
        match command {
            DrawCommand::PushLayer { opacity: o } | DrawCommand::PushGroup { opacity: o, .. } => {
                opacity.push(now * o);
            }
            DrawCommand::PopLayer | DrawCommand::PopGroup => {
                opacity.pop();
            }
            DrawCommand::PushClip { .. } | DrawCommand::PopClip => {}
            DrawCommand::FillShape { rect, paint, .. } if *rect == room || is_marker(paint) => {}
            DrawCommand::FillShape { .. }
            | DrawCommand::StrokeShape { .. }
            | DrawCommand::FillPath { .. }
            | DrawCommand::StrokePath { .. }
            | DrawCommand::Glyphs(_)
            | DrawCommand::Backdrop { .. } => {
                if now > 0.004 {
                    out.push((command.clone(), now));
                }
            }
            other => panic!("the Figma kit cannot express {other:?}"),
        }
    }
    out
}

fn hex(c: Color) -> String {
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!(
        "#{:02X}{:02X}{:02X}{:02X}",
        byte(c.r),
        byte(c.g),
        byte(c.b),
        byte(c.a)
    )
}

/// Veka blends in linear light, Figma in sRGB: the opacity with which Figma shows `c` over `behind` as
/// Veka does.
fn seen_in_figma(c: Color, behind: Color) -> Color {
    if c.a >= 0.999 || c.a <= 0.0 {
        return c;
    }
    let linear = |v: f32| {
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let encoded = |v: f32| {
        if v <= 0.003_130_8 {
            v * 12.92
        } else {
            1.055 * v.powf(1.0 / 2.4) - 0.055
        }
    };
    let alphas: Vec<f32> = [(c.r, behind.r), (c.g, behind.g), (c.b, behind.b)]
        .into_iter()
        .filter(|(over, under)| (over - under).abs() > 0.02)
        .map(|(over, under)| {
            let shown = encoded(linear(over) * c.a + linear(under) * (1.0 - c.a));
            (shown - under) / (over - under)
        })
        .collect();
    if alphas.is_empty() {
        return c;
    }
    c.with_alpha((alphas.iter().sum::<f32>() / alphas.len() as f32).clamp(0.0, 1.0))
}

fn token_color(name: &str, scheme: ColorScheme) -> Color {
    default_color(&Token::named(name), scheme).expect(name)
}

/// The kit's colors: one per (light, dark) pair, named after Veka's token when it is one.
#[derive(Default)]
struct Colors {
    by_name: BTreeMap<String, (String, String)>,
}

impl Colors {
    fn add(&mut self, light: Color, dark: Color, usage: &str) -> String {
        let behind = |scheme| token_color("WindowBackground", scheme);
        let light = seen_in_figma(light, behind(ColorScheme::Light));
        let dark = seen_in_figma(dark, behind(ColorScheme::Dark));
        let pair = (hex(light), hex(dark));
        if let Some((name, _)) = self.by_name.iter().find(|(_, p)| **p == pair) {
            return name.clone();
        }
        // These first: several tokens share their values.
        let first = [
            "Accent",
            "Foreground",
            "White",
            "Black",
            "Background",
            "WindowBackground",
            "Fill",
        ]
        .map(Token::named);
        // Veka's translucent tokens come back within a rounding of their values.
        let near = |a: Color, b: Color| {
            [a.r - b.r, a.g - b.g, a.b - b.b, a.a - b.a]
                .iter()
                .all(|d| d.abs() < 2.5 / 255.0)
        };
        let token = first
            .into_iter()
            .chain(default_tokens())
            .find(|t| {
                [(light, ColorScheme::Light), (dark, ColorScheme::Dark)]
                    .into_iter()
                    .all(|(c, scheme)| default_color(t, scheme).is_some_and(|d| near(c, d)))
            })
            .map(|t| t.name().to_string());
        let base = token.unwrap_or_else(|| usage.to_string());
        let mut name = base.clone();
        let mut n = 1;
        while self.by_name.contains_key(&name) {
            n += 1;
            name = format!("{base} {n}");
        }
        self.by_name.insert(name.clone(), pair);
        name
    }

    fn paint(&mut self, light: &Paint, dark: &Paint, usage: &str) -> Value {
        match (light, dark) {
            (Paint::Solid(l), Paint::Solid(d)) => json!({ "color": self.add(*l, *d, usage) }),
            (Paint::Linear(l), Paint::Linear(d)) => {
                // Figma blends in sRGB: a stop between two of Veka's keeps their curve.
                let mut at: Vec<f32> = l.gradient.stops.iter().map(|s| s.location).collect();
                let halves: Vec<f32> = at.windows(2).map(|w| (w[0] + w[1]) / 2.0).collect();
                at.extend(halves);
                at.sort_by(f32::total_cmp);
                let stops: Vec<Value> = at
                    .into_iter()
                    .map(|t| {
                        let color = self.add(l.gradient.sample(t), d.gradient.sample(t), usage);
                        json!([round(t), color])
                    })
                    .collect();
                json!({
                    "from": [round(l.start.x), round(l.start.y)],
                    "to": [round(l.end.x), round(l.end.y)],
                    "stops": stops,
                })
            }
            other => panic!("the Figma kit cannot express the paints {other:?}"),
        }
    }
}

fn round(v: f32) -> f64 {
    (f64::from(v) * 100.0).round() / 100.0
}

/// Corner radii, and the rectangle the shape covers inside `rect`.
fn corners(shape: Shape, rect: Rect) -> (Rect, [f32; 4]) {
    let small = rect.size.width.min(rect.size.height);
    match shape {
        Shape::Rectangle => (rect, [0.0; 4]),
        Shape::Capsule => (rect, [small / 2.0; 4]),
        Shape::Circle => {
            let c = rect.center();
            let square = Rect::from_origin_size(
                Point::new(c.x - small / 2.0, c.y - small / 2.0),
                Size::new(small, small),
            );
            (square, [small / 2.0; 4])
        }
        Shape::RoundedRectangle(r) => (rect, [r.top_left, r.top_right, r.bottom_right, r.bottom_left]),
        Shape::Ellipse => panic!("the Figma kit cannot express an ellipse"),
    }
}

fn frame(layer: &mut Map<String, Value>, rect: Rect, origin: Point) {
    layer.insert("x".into(), json!(round(rect.origin.x - origin.x)));
    layer.insert("y".into(), json!(round(rect.origin.y - origin.y)));
    layer.insert("w".into(), json!(round(rect.size.width)));
    layer.insert("h".into(), json!(round(rect.size.height)));
}

/// The path as SVG commands from its top left corner, and the rectangle it covers.
fn svg(path: &Path) -> (Rect, String) {
    let points = |e: &PathEl| match *e {
        PathEl::MoveTo(a) | PathEl::LineTo(a) => vec![a],
        PathEl::QuadTo(a, b) => vec![a, b],
        PathEl::CubicTo(a, b, c) => vec![a, b, c],
        PathEl::Close => Vec::new(),
    };
    let all: Vec<Point> = path.elements.iter().flat_map(points).collect();
    let fold =
        |f: fn(f32, f32) -> f32, v: fn(&Point) -> f32| all.iter().map(v).reduce(f).expect("an empty path");
    let (x, y) = (fold(f32::min, |p| p.x), fold(f32::min, |p| p.y));
    let (right, bottom) = (fold(f32::max, |p| p.x), fold(f32::max, |p| p.y));
    let data: Vec<String> = path
        .elements
        .iter()
        .map(|e| {
            let letter = match e {
                PathEl::MoveTo(_) => "M",
                PathEl::LineTo(_) => "L",
                PathEl::QuadTo(..) => "Q",
                PathEl::CubicTo(..) => "C",
                PathEl::Close => "Z",
            };
            points(e).iter().fold(letter.to_string(), |s, p| {
                format!("{s} {} {}", round(p.x - x), round(p.y - y))
            })
        })
        .collect();
    let rect = Rect::from_origin_size(Point::new(x, y), Size::new(right - x, bottom - y));
    (rect, data.join(" "))
}

/// A text as Veka lays it out: its line box, baseline from the top and where each glyph starts.
struct Line {
    weight: Weight,
    width: f32,
    height: f32,
    baseline: f32,
}

/// The weight a run of glyphs is drawn in, found by laying the same text out in each weight, with its line.
fn line(text: &'static str, glyphs: &[Glyph]) -> Line {
    let drawn = offsets(glyphs);
    [Weight::Regular, Weight::Medium, Weight::SemiBold, Weight::Bold]
        .into_iter()
        .find_map(|weight| {
            let list = draw(move || Text(text).font_weight(weight), ColorScheme::Light, false);
            let same = drawn
                .iter()
                .zip(offsets(&list.glyphs))
                .all(|(a, b)| (a - b).abs() < 0.3);
            same.then(|| {
                let rect = marker(&list);
                Line {
                    weight,
                    width: rect.size.width,
                    height: rect.size.height,
                    baseline: list.glyphs[0].y - rect.origin.y,
                }
            })
        })
        .unwrap_or_else(|| panic!("no weight of Veka's font draws {text} at {drawn:?}"))
}

fn offsets(glyphs: &[Glyph]) -> Vec<f32> {
    let first = glyphs.first().expect("a glyph").x;
    glyphs.iter().map(|g| g.x - first).collect()
}

/// FNV-1a: tells when the pictures must be drawn again.
fn fingerprint(text: &str) -> String {
    let hash = text
        .bytes()
        .filter(|b| *b != b'\r')
        .fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        });
    format!("{hash:016x}")
}

/// A material surface alone, as transparent pixels: drawn over black and over white, the difference gives
/// how much of the background shows through.
fn picture(
    gpu: &Gpu,
    list: &DrawList,
    shape: Shape,
    size: Size,
    effect: &MaterialEffect,
) -> (u32, u32, Vec<u8>) {
    const AT: f32 = 16.0;
    let room = Rect::from_origin_size(Point::ZERO, Size::new(ROOM.0, ROOM.1));
    let info = FrameInfo {
        width: (ROOM.0 * SCALE) as u32,
        height: (ROOM.1 * SCALE) as u32,
        scale: SCALE,
    };
    let [black, white] = [Color::Black, Color::White].map(|behind| {
        let mut alone = DrawList::new();
        alone.waves = list.waves;
        alone.fill(Shape::Rectangle, room, behind);
        alone.push(DrawCommand::Backdrop {
            shape,
            rect: Rect::from_origin_size(Point::new(AT, AT), size),
            effect: BackdropEffect::Material(Box::new(effect.clone())),
        });
        render_to_rgba(gpu, &alone, info)
    });
    let start = (AT * SCALE) as u32;
    let width = (size.width * SCALE).ceil() as u32;
    let height = (size.height * SCALE).ceil() as u32;
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for y in start..start + height {
        for x in start..start + width {
            let i = ((y * info.width + x) * 4) as usize;
            let through: f32 = (0..3)
                .map(|c| f32::from(white[i + c]) - f32::from(black[i + c]))
                .sum::<f32>()
                / 3.0;
            let alpha = (255.0 - through).clamp(0.0, 255.0);
            for c in 0..3 {
                let straight = if alpha < 1.0 {
                    0.0
                } else {
                    f32::from(black[i + c]) * 255.0 / alpha
                };
                pixels.push(straight.round().min(255.0) as u8);
            }
            pixels.push(alpha.round() as u8);
        }
    }
    (width, height, pixels)
}

fn png(width: u32, height: u32, pixels: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .and_then(|mut w| w.write_image_data(pixels))
        .expect("png");
    out
}

/// The `waves.wgsl` the Figma shader of `figma/shader/` was ported from: the plugin says when Veka's has
/// changed since.
fn shader_port() -> &'static str {
    include_str!("../../../figma/shader/waves-refraction.ts")
        .lines()
        .find_map(|line| line.strip_prefix("// ported-from: "))
        .expect("the ported-from line of the Figma shader")
        .trim()
}

struct Kit {
    json: Value,
    pictures: BTreeMap<String, Vec<u8>>,
}

/// Reads the controls; `gpu`: also draws the material's pictures.
fn kit(gpu: Option<&Gpu>) -> Kit {
    let mut colors = Colors::default();
    let mut pictures = BTreeMap::new();
    let mut components = Vec::new();
    let mut metrics = BTreeMap::new();
    for s in Spacing::ALL {
        metrics.insert(s.key().replace('.', "/"), round(s.fallback()));
    }
    for r in Radius::ALL {
        metrics.insert(r.key().replace('.', "/"), round(r.fallback()));
    }
    // What the plugin's preview is painted with, used by a control or not.
    for name in ["Foreground", "WindowBackground"] {
        let [light, dark] = [ColorScheme::Light, ColorScheme::Dark].map(|scheme| token_color(name, scheme));
        colors.add(light, dark, name);
    }
    for spec in SPECS {
        let light = draw(spec.view, ColorScheme::Light, spec.open);
        let dark = draw(spec.view, ColorScheme::Dark, spec.open);
        let (lights, darks) = (visible(&light), visible(&dark));
        assert_eq!(
            lights.len(),
            darks.len(),
            "{}: light and dark differ",
            spec.component
        );
        // The frame the view takes; an open menu: the menu itself.
        let bounds = if spec.open {
            lights
                .iter()
                .filter_map(|(c, _)| match c {
                    DrawCommand::Backdrop { rect, .. } => Some(*rect),
                    _ => None,
                })
                .next()
                .expect("the open menu")
        } else {
            marker(&light)
        };
        let origin = bounds.origin;
        let id = [spec.component, spec.variant.split('=').next_back().unwrap_or("")]
            .join(" ")
            .trim()
            .to_lowercase()
            .replace(' ', "-");
        let mut layers = Vec::new();
        let mut texts = spec.texts.iter();
        let mut shapes = spec.shapes.iter();
        let mut count = 0;
        let mut materials = 0;
        for ((l, opacity), (d, _)) in lights.iter().zip(&darks) {
            let mut layer = Map::new();
            let mut name = || {
                count += 1;
                shapes
                    .next()
                    .map_or_else(|| format!("Shape {count}"), ToString::to_string)
            };
            let usage = |name: &str| format!("Control/{name}");
            match (l, d) {
                (
                    DrawCommand::FillShape { shape, rect, paint },
                    DrawCommand::FillShape { paint: other, .. },
                ) => {
                    let (rect, radius) = corners(*shape, *rect);
                    let name = name();
                    layer.insert("type".into(), json!("rect"));
                    layer.insert("fill".into(), colors.paint(paint, other, &usage(&name)));
                    layer.insert("name".into(), json!(name));
                    layer.insert("radius".into(), json!(radius.map(round)));
                    frame(&mut layer, rect, origin);
                }
                (
                    DrawCommand::StrokeShape {
                        shape,
                        rect,
                        paint,
                        width,
                    },
                    DrawCommand::StrokeShape { paint: other, .. },
                ) => {
                    let (rect, radius) = corners(*shape, *rect);
                    let name = name();
                    layer.insert("type".into(), json!("rect"));
                    layer.insert("stroke".into(), colors.paint(paint, other, &usage(&name)));
                    layer.insert("strokeWidth".into(), json!(round(*width)));
                    layer.insert("name".into(), json!(name));
                    layer.insert("radius".into(), json!(radius.map(round)));
                    frame(&mut layer, rect, origin);
                }
                (
                    DrawCommand::StrokePath { path, paint, style },
                    DrawCommand::StrokePath { paint: other, .. },
                ) => {
                    let (rect, data) = svg(path);
                    let name = name();
                    layer.insert("type".into(), json!("path"));
                    layer.insert("data".into(), json!(data));
                    layer.insert("stroke".into(), colors.paint(paint, other, &usage(&name)));
                    layer.insert("strokeWidth".into(), json!(round(style.width)));
                    layer.insert("name".into(), json!(name));
                    frame(&mut layer, rect, origin);
                }
                (DrawCommand::FillPath { path, paint, .. }, DrawCommand::FillPath { paint: other, .. }) => {
                    let (rect, data) = svg(path);
                    let name = name();
                    layer.insert("type".into(), json!("path"));
                    layer.insert("data".into(), json!(data));
                    layer.insert("fill".into(), colors.paint(paint, other, &usage(&name)));
                    layer.insert("name".into(), json!(name));
                    frame(&mut layer, rect, origin);
                }
                (DrawCommand::Glyphs(run), DrawCommand::Glyphs(other)) => {
                    let &(property, text) = texts.next().expect("a text too many");
                    assert_eq!(
                        run.glyphs.len(),
                        text.chars().count(),
                        "{}: {text} is not the text drawn here",
                        spec.component
                    );
                    let glyphs = &light.glyphs[run.glyphs.start as usize..run.glyphs.end as usize];
                    let line = line(text, glyphs);
                    let rect = Rect::from_origin_size(
                        Point::new(glyphs[0].x, glyphs[0].y - line.baseline),
                        Size::new(line.width, line.height),
                    );
                    layer.insert("type".into(), json!("text"));
                    layer.insert("name".into(), json!(property));
                    layer.insert("text".into(), json!(text));
                    layer.insert("size".into(), json!(round(run.size)));
                    layer.insert("weight".into(), json!(line.weight.0 as u16));
                    layer.insert(
                        "fill".into(),
                        colors.paint(&run.paint, &other.paint, &usage(property)),
                    );
                    frame(&mut layer, rect, origin);
                }
                // The limit under the text of a field: it has no waves, and shows nothing on a window.
                (
                    DrawCommand::Backdrop {
                        effect: BackdropEffect::Material(effect),
                        ..
                    },
                    _,
                ) if matches!(&effect.kind, MaterialKind::AbstractWaves(w) if w.intensity == 0.0) => continue,
                (
                    DrawCommand::Backdrop {
                        shape,
                        rect,
                        effect: BackdropEffect::Material(light_effect),
                    },
                    DrawCommand::Backdrop {
                        effect: BackdropEffect::Material(dark_effect),
                        ..
                    },
                ) => {
                    materials += 1;
                    let name = if materials == 1 {
                        "Waves".to_string()
                    } else {
                        format!("Waves {materials}")
                    };
                    let slug = name.to_lowercase().replace(' ', "-");
                    let mut images = Map::new();
                    for (mode, list, effect) in
                        [("light", &light, light_effect), ("dark", &dark, dark_effect)]
                    {
                        let file = format!("{id}-{slug}-{mode}.png");
                        if let Some(gpu) = gpu {
                            let (w, h, pixels) = picture(gpu, list, *shape, rect.size, effect);
                            pictures.insert(file.clone(), png(w, h, &pixels));
                        }
                        images.insert(mode.into(), json!(file));
                    }
                    let (rect, radius) = corners(*shape, *rect);
                    layer.insert("type".into(), json!("material"));
                    layer.insert("name".into(), json!(name));
                    layer.insert("image".into(), Value::Object(images));
                    layer.insert(
                        "settings".into(),
                        json!(fingerprint(&format!("{light_effect:?}{dark_effect:?}"))),
                    );
                    layer.insert("radius".into(), json!(radius.map(round)));
                    frame(&mut layer, rect, origin);
                }
                (l, d) => panic!("{}: light draws {l:?}, dark {d:?}", spec.component),
            }
            // The capsule under a material is often fully transparent.
            let empty = |c: &Value| {
                colors
                    .by_name
                    .get(c.as_str().unwrap_or_default())
                    .is_some_and(|(l, d)| l.ends_with("00") && d.ends_with("00"))
            };
            if layer.get("fill").and_then(|f| f.get("color")).is_some_and(empty) {
                continue;
            }
            if *opacity < 0.999 {
                layer.insert("opacity".into(), json!(round(*opacity)));
            }
            layers.push(Value::Object(layer));
        }
        assert!(texts.next().is_none(), "{}: a text is missing", spec.component);
        metrics.insert(
            format!("size/{} height", spec.component),
            round(bounds.size.height),
        );
        components.push(json!({
            "name": spec.component,
            "variant": spec.variant,
            "layout": match spec.layout {
                Layout::Hug => "hug",
                Layout::Row => "row",
                Layout::Free => "free",
            },
            "width": round(bounds.size.width),
            "height": round(bounds.size.height),
            "layers": layers,
        }));
    }
    // A color no layer paints with (a fill left out as transparent) is not a variable.
    let mut used = BTreeSet::new();
    for layer in components.iter().filter_map(|c| c["layers"].as_array()).flatten() {
        for paint in [&layer["fill"], &layer["stroke"]] {
            used.extend(paint["color"].as_str());
            let stops = paint["stops"].as_array().into_iter().flatten();
            used.extend(stops.filter_map(|s| s[1].as_str()));
        }
    }
    used.extend(["Foreground", "WindowBackground"]);
    let colors: Map<String, Value> = colors
        .by_name
        .iter()
        .filter(|(name, _)| used.contains(name.as_str()))
        .map(|(name, (light, dark))| (name.clone(), json!({ "light": light, "dark": dark })))
        .collect();
    let json = json!({
        "schema": 1,
        "font": "LT Flode Neue",
        "shader": fingerprint(include_str!("../src/waves.wgsl")),
        "shaderPort": shader_port(),
        "colors": colors,
        "metrics": metrics,
        "components": components,
    });
    Kit { json, pictures }
}

fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../figma")
}

#[test]
fn the_figma_kit_matches_the_controls() {
    let write = std::env::var("VEKA_FIGMA_KIT").is_ok_and(|v| v == "write");
    // Text layout can differ by a rounding between systems: one of them is the reference.
    if !write && !cfg!(target_os = "linux") {
        return;
    }
    let gpu = write.then(|| Gpu::headless().expect("a GPU to draw the material"));
    let kit = kit(gpu.as_ref());
    let text = serde_json::to_string_pretty(&kit.json).expect("json") + "\n";
    let file = folder().join("kit.json");
    if write {
        let waves = folder().join("waves");
        // Only what the kit names is kept.
        let _ = std::fs::remove_dir_all(&waves);
        std::fs::create_dir_all(&waves).expect("figma/waves");
        for (name, bytes) in &kit.pictures {
            std::fs::write(waves.join(name), bytes).expect("write");
        }
        std::fs::write(file, text).expect("write");
    } else {
        let committed = std::fs::read_to_string(file).expect("figma/kit.json");
        assert!(
            committed.replace('\r', "") == text,
            "figma/kit.json no longer matches Veka: run `cargo xtask figma-kit` and commit figma/"
        );
    }
}

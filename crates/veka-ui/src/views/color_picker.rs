//! `ColorPicker`, avec le nom de SwiftUI : un libellé et la pastille de la couleur ; un clic ouvre une bulle
//! avec des couleurs toutes faites et les curseurs rouge, vert, bleu (et opacité).
//!
//! ```
//! # use veka_ui::prelude::*;
//! # fn vue() -> impl View {
//! component(|| {
//!     let fond = State::new(Color::rgb(0.2, 0.5, 1.0));
//!     ColorPicker("Fond", fond)
//! })
//! # }
//! ```

use veka_colora::Token;
use veka_foundation::{Color, Point, Rect, Size};
use veka_graphics::{DrawCommand, Path, Shape};

use crate::element::{Action, Element, View, component};
use crate::env::Font;
use crate::layout::Axis;
use crate::primitive::{EventCx, EventResult, LayoutCx, PaintCx, PointerEvent, Primitive, Proposal};
use crate::state::State;
use std::rc::Rc;

use crate::views::{
    Bind, Canvas, ControlSize, Divider, NumberFormat, Picker, RoundedRectangle, Slider, Spacer, Text,
    TextFieldPrim, ViewThatFits, stack, value_field,
};

/// Les couleurs toutes faites, rangées sur deux lignes de six.
const PRESETS: [Color; 12] = [
    Color::rgb(1.0, 0.23, 0.19),
    Color::rgb(1.0, 0.58, 0.0),
    Color::rgb(1.0, 0.8, 0.0),
    Color::rgb(0.2, 0.78, 0.35),
    Color::rgb(0.0, 0.78, 0.75),
    Color::rgb(0.0, 0.48, 1.0),
    Color::rgb(0.35, 0.34, 0.84),
    Color::rgb(0.69, 0.32, 0.87),
    Color::rgb(1.0, 0.18, 0.33),
    Color::rgb(0.6, 0.4, 0.2),
    Color::rgb(0.56, 0.56, 0.58),
    Color::rgb(0.0, 0.0, 0.0),
];

/// Un sélecteur de couleur, comme `ColorPicker` de SwiftUI : `ColorPicker("Fond", fond)`.
/// `.supports_opacity(false)` enlève le curseur d'opacité. The panel has sliders with number fields, in
/// RGB or HSB, and a hexadecimal field.
#[allow(non_snake_case)]
pub fn ColorPicker(title: impl Into<String>, selection: impl Into<Bind<Color>>) -> ColorPickerView {
    ColorPickerView {
        title: crate::localization::localized(title.into()),
        selection: selection.into(),
        opacity: true,
        range: ChannelRange::Byte,
        inline: false,
    }
}

/// The numbers of the channels in a `ColorPicker`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChannelRange {
    /// 0 to 255 (hue in degrees, saturation and brightness in percent).
    #[default]
    Byte,
    /// 0 to 1 (hue in degrees).
    Unit,
}

/// Un `ColorPicker` en cours d'écriture.
#[derive(Clone)]
pub struct ColorPickerView {
    title: String,
    selection: Bind<Color>,
    opacity: bool,
    range: ChannelRange,
    inline: bool,
}

impl ColorPickerView {
    /// Shows the channels' number fields in the picker's row, beside the swatch (for an inspector);
    /// a click on the swatch still opens the panel.
    pub fn inline_components(mut self, yes: bool) -> Self {
        self.inline = yes;
        self
    }

    /// Avec (par défaut) ou sans curseur d'opacité.
    pub fn supports_opacity(mut self, yes: bool) -> Self {
        self.opacity = yes;
        self
    }

    /// The numbers typed and shown: 0 to 255 (default) or 0 to 1.
    pub fn channel_range(mut self, range: ChannelRange) -> Self {
        self.range = range;
        self
    }
}

/// Hue (0 to 360), saturation and brightness (0 to 1) of `c`.
pub fn to_hsb(c: Color) -> (f32, f32, f32) {
    let max = c.r.max(c.g).max(c.b);
    let min = c.r.min(c.g).min(c.b);
    let d = max - min;
    let h = if d <= 0.0 {
        0.0
    } else if max == c.r {
        60.0 * ((c.g - c.b) / d).rem_euclid(6.0)
    } else if max == c.g {
        60.0 * ((c.b - c.r) / d + 2.0)
    } else {
        60.0 * ((c.r - c.g) / d + 4.0)
    };
    let s = if max <= 0.0 { 0.0 } else { d / max };
    (h, s, max)
}

/// The color of hue `h` (degrees), saturation `s` and brightness `v` (0 to 1), with alpha `a`.
pub fn from_hsb(h: f32, s: f32, v: f32, a: f32) -> Color {
    let h = h.rem_euclid(360.0) / 60.0;
    let c = v * s;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    Color::rgba(r + m, g + m, b + m, a)
}

/// One channel of the color: its name, its largest number, how to read it and write it (in 0 to 1, or
/// degrees for the hue).
struct Channel {
    name: &'static str,
    max: f64,
    integer: bool,
    get: fn(Color) -> f32,
    set: fn(Color, f32) -> Color,
}

/// The channels shown: R, G, B or H, S, B, then A when `opacity`.
fn channels(range: ChannelRange, hsb: bool, opacity: bool) -> Vec<Channel> {
    let byte = range == ChannelRange::Byte;
    let max = if byte { 255.0 } else { 1.0 };
    let percent = if byte { 100.0 } else { 1.0 };
    let c = |name, max, get, set| Channel {
        name,
        max,
        integer: byte || name == "H",
        get,
        set,
    };
    let mut out = if hsb {
        vec![
            c(
                "H",
                360.0,
                |c| to_hsb(c).0,
                |c, v| {
                    let (_, s, b) = to_hsb(c);
                    from_hsb(v, s, b, c.a)
                },
            ),
            c(
                "S",
                percent,
                |c| to_hsb(c).1,
                |c, v| {
                    let (h, _, b) = to_hsb(c);
                    from_hsb(h, v.clamp(0.0, 1.0), b, c.a)
                },
            ),
            c(
                "B",
                percent,
                |c| to_hsb(c).2,
                |c, v| {
                    let (h, s, _) = to_hsb(c);
                    from_hsb(h, s, v.clamp(0.0, 1.0), c.a)
                },
            ),
        ]
    } else {
        vec![
            c(
                "R",
                max,
                |c| c.r,
                |c, v| Color {
                    r: v.clamp(0.0, 1.0),
                    ..c
                },
            ),
            c(
                "G",
                max,
                |c| c.g,
                |c, v| Color {
                    g: v.clamp(0.0, 1.0),
                    ..c
                },
            ),
            c(
                "B",
                max,
                |c| c.b,
                |c, v| Color {
                    b: v.clamp(0.0, 1.0),
                    ..c
                },
            ),
        ]
    };
    if opacity {
        out.push(c("A", max, |c| c.a, |c, v| c.with_alpha(v.clamp(0.0, 1.0))));
    }
    out
}

/// The number field of a channel, and its value as `scale × channel`.
fn channel_value(sel: &Bind<Color>, ch: &Channel) -> (Bind<f64>, NumberFormat) {
    let (g, s, now) = (sel.get.clone(), sel.set.clone(), sel.get.clone());
    let scale = if ch.name == "H" { 1.0 } else { ch.max };
    let (get, set) = (ch.get, ch.set);
    let value = Bind::new(
        move || f64::from(get(g())) * scale,
        move |v: f64| {
            // `s` écrit toute la couleur : on repart de la couleur d'à présent.
            let v = (v / scale) as f32;
            s(set(now(), v));
        },
    );
    let format = if ch.integer {
        NumberFormat::integer()
    } else {
        NumberFormat::number().precision(3)
    }
    .range(0.0..=ch.max);
    (value, format)
}

/// A channel inline in the row of the picker: its letter and its number field, wide enough for the widest
/// value.
fn inline_channel(sel: &Bind<Color>, ch: Channel, size: ControlSize) -> Element {
    let (value, format) = channel_value(sel, &ch);
    let width = match (size, ch.integer) {
        (ControlSize::Mini, true) => 38,
        (ControlSize::Mini, false) => 48,
        (_, true) => 50,
        (_, false) => 64,
    };
    stack(
        Axis::Horizontal,
        Some(3.0),
        vec![
            Text(ch.name.to_owned())
                .font(Font::Caption)
                .foreground(Token::Gray),
            value_field(String::new(), value, format).frame_width(width),
        ],
    )
    .control_size(size)
}

fn channel(sel: &Bind<Color>, ch: Channel) -> Element {
    let (value, format) = channel_value(sel, &ch);
    stack(
        Axis::Horizontal,
        Some(8.0),
        vec![
            Text(ch.name.to_owned()).font(Font::Footnote).frame_width(14),
            Slider(value.clone(), 0.0..=ch.max),
            value_field(String::new(), value, format).frame_width(64),
        ],
    )
}

/// `#RRGGBB`, or `#RRGGBBAA` when `alpha` and the color is not opaque.
pub fn hex_with_alpha(c: Color, alpha: bool) -> String {
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    if alpha && c.a < 1.0 {
        format!("#{:02X}{:02X}{:02X}{:02X}", b(c.r), b(c.g), b(c.b), b(c.a))
    } else {
        format!("#{:02X}{:02X}{:02X}", b(c.r), b(c.g), b(c.b))
    }
}

/// `#RRGGBB`.
pub fn hex(c: Color) -> String {
    hex_with_alpha(c, false)
}

/// The color of `#RGB`, `#RRGGBB` or `#RRGGBBAA` (the `#` is optional).
pub fn parse_hex(text: &str) -> Option<Color> {
    let t = text.trim().trim_start_matches('#');
    let digits: Vec<u8> = t
        .chars()
        .map(|c| c.to_digit(16).map(|d| d as u8))
        .collect::<Option<_>>()?;
    let pair = |i: usize| f32::from(digits[i] * 16 + digits[i + 1]) / 255.0;
    match digits.len() {
        3 => {
            let one = |i: usize| f32::from(digits[i] * 17) / 255.0;
            Some(Color::rgb(one(0), one(1), one(2)))
        }
        6 => Some(Color::rgb(pair(0), pair(2), pair(4))),
        8 => Some(Color::rgba(pair(0), pair(2), pair(4), pair(6))),
        _ => None,
    }
}

/// One side of a clipping rectangle: is a point inside, and where a segment crosses it.
type Side = (fn(Point, Rect) -> bool, fn(Point, Point, Rect) -> Point);

/// The part of the convex polygon `poly` inside `r` (Sutherland–Hodgman, one edge of `r` at a time).
fn clip_to_rect(poly: &[Point], r: Rect) -> Vec<Point> {
    let edges: [Side; 4] = [
        (|p, r| p.x >= r.x(), |a, b, r| lerp_x(a, b, r.x())),
        (|p, r| p.x <= r.max_x(), |a, b, r| lerp_x(a, b, r.max_x())),
        (|p, r| p.y >= r.y(), |a, b, r| lerp_y(a, b, r.y())),
        (|p, r| p.y <= r.max_y(), |a, b, r| lerp_y(a, b, r.max_y())),
    ];
    let mut out = poly.to_vec();
    for (inside, cut) in edges {
        let input = std::mem::take(&mut out);
        for (i, &cur) in input.iter().enumerate() {
            let prev = input[(i + input.len() - 1) % input.len()];
            match (inside(prev, r), inside(cur, r)) {
                (true, true) => out.push(cur),
                (true, false) => out.push(cut(prev, cur, r)),
                (false, true) => {
                    out.push(cut(prev, cur, r));
                    out.push(cur);
                }
                (false, false) => {}
            }
        }
        if out.is_empty() {
            break;
        }
    }
    out
}

fn lerp_x(a: Point, b: Point, x: f32) -> Point {
    let t = if b.x == a.x { 0.0 } else { (x - a.x) / (b.x - a.x) };
    Point::new(x, a.y + (b.y - a.y) * t)
}

fn lerp_y(a: Point, b: Point, y: f32) -> Point {
    let t = if b.y == a.y { 0.0 } else { (y - a.y) / (b.y - a.y) };
    Point::new(a.x + (b.x - a.x) * t, y)
}

/// A checkerboard under `color`, to see its transparency, in a rectangle with corners of `radius` (a
/// circle when it is half the side). `split`: the left half shows the color opaque, the right half with
/// its alpha over the checkerboard (as the color wells of macOS). Each part is the rounded shape cut to
/// its rectangle, so the corners stay round whatever the renderer clips.
fn checkered(color: Color, width: f32, height: f32, radius: f32, split: bool) -> Element {
    let board = Canvas(move |ctx, size| {
        let cell = 5.0;
        let all = Rect::new(0.0, 0.0, size.width, size.height);
        let outline: Vec<Point> = Path::rounded_rect(all, radius)
            .flatten(0.1)
            .into_iter()
            .flat_map(|(points, _)| points)
            .collect();
        let mut part = |r: Rect, c: Color| {
            let poly = clip_to_rect(&outline, r);
            if poly.len() >= 3 {
                ctx.fill(Path::polygon(&poly), c);
            }
        };
        // One shape for an opaque color: two halves would show a line where they meet.
        if color.a >= 1.0 {
            part(all, color);
            return;
        }
        part(all, Color::rgb(1.0, 1.0, 1.0));
        let (cols, rows) = (
            (size.width / cell).ceil() as i32,
            (size.height / cell).ceil() as i32,
        );
        for y in 0..rows {
            for x in 0..cols {
                if (x + y) % 2 == 1 {
                    part(
                        Rect::new(x as f32 * cell, y as f32 * cell, cell, cell),
                        Color::rgb(0.8, 0.8, 0.8),
                    );
                }
            }
        }
        let half = if split { size.width / 2.0 } else { 0.0 };
        if split {
            part(Rect::new(0.0, 0.0, half, size.height), color.with_alpha(1.0));
        }
        part(Rect::new(half, 0.0, size.width - half, size.height), color);
    });
    stack(
        Axis::Depth,
        None,
        vec![board, RoundedRectangle(radius).stroke(Token::Separator, 1)],
    )
    .frame(width, height)
}

/// A color well, or a preset color: clickable, with a ring while the pointer is over it and dimmed while
/// pressed (its shape: corners of `radius`).
#[derive(Clone, Debug)]
struct WellPrim {
    action: Action,
    radius: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct WellState {
    hovered: bool,
    pressed: bool,
    tracking: bool,
}

fn well(content: Element, radius: f32, action: impl FnMut() + 'static) -> Element {
    Element::new(
        WellPrim {
            action: Action::new(action),
            radius,
        },
        vec![content],
    )
}

impl Primitive for WellPrim {
    fn name(&self) -> &'static str {
        "ColorWell"
    }

    fn primary_action(&self) -> Option<Action> {
        Some(self.action.clone())
    }

    fn create_state(&self) -> Box<dyn std::any::Any> {
        Box::<WellState>::default()
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        cx.children().first().map_or(Size::ZERO, |&c| cx.measure(c, p))
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        if let Some(&c) = cx.children().first() {
            cx.measure(c, Proposal::exact(rect.size));
            cx.place(c, rect);
        }
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        let st = *cx.state::<WellState>();
        let disabled = cx.env().disabled;
        if st.pressed && !disabled {
            cx.list().push(DrawCommand::PushLayer { opacity: 0.6 });
            cx.paint_children();
            cx.list().push(DrawCommand::PopLayer);
        } else {
            cx.paint_children();
        }
        if (st.hovered || st.pressed) && !disabled {
            let env = cx.env().clone();
            let ring = env.resolve(&veka_colora::Paint::from(Token::Foreground));
            let r = rect.inset(veka_foundation::Insets::all(-2.5));
            let shape = Shape::RoundedRectangle(veka_graphics::CornerRadii::all(self.radius + 2.5));
            cx.list()
                .stroke(shape, r, ring.map_colors(|c| c.with_alpha(c.a * 0.6)), 1.5);
        }
    }

    fn hit_shape(&self) -> Option<Shape> {
        Some(Shape::RoundedRectangle(veka_graphics::CornerRadii::all(
            self.radius,
        )))
    }

    // The well takes the pointer for its swatch (a canvas).
    fn hit_children(&self) -> bool {
        false
    }

    fn pointer(&self, cx: &mut EventCx<'_>, event: PointerEvent) -> EventResult {
        let before = *cx.state::<WellState>();
        let st = cx.state::<WellState>();
        let mut action = None;
        match event {
            PointerEvent::Move { inside, .. } => {
                st.hovered = inside;
                st.pressed = st.tracking && inside;
            }
            PointerEvent::Down { .. } => {
                st.tracking = true;
                st.pressed = true;
                st.hovered = true;
            }
            PointerEvent::Up { inside, .. } => {
                if st.tracking && inside {
                    action = Some(self.action.clone());
                }
                st.tracking = false;
                st.pressed = false;
                st.hovered = inside;
            }
            PointerEvent::Leave => {
                st.hovered = false;
                st.pressed = false;
            }
        }
        EventResult {
            handled: true,
            repaint: before != *st,
            action,
            ..Default::default()
        }
    }
}

impl View for ColorPickerView {
    fn into_element(self) -> Element {
        let ColorPickerView {
            title,
            selection,
            opacity,
            range,
            inline,
        } = self;
        component(move || {
            let open = State::new(false);
            let hsb = State::new(false);
            let color = (selection.get)();
            // Abstract Waves: round swatches, as its capsules.
            let toggle = move || open.set(!open.get());
            let swatch = super::waves_controls::by_control_style(
                well(checkered(color, 22.0, 22.0, 11.0, opacity), 11.0, toggle),
                well(checkered(color, 30.0, 18.0, 5.0, opacity), 5.0, toggle),
            );
            let mut rows = Vec::new();
            for line in PRESETS.chunks(6) {
                let cells = line
                    .iter()
                    .map(|&p| {
                        let set = selection.set.clone();
                        let keep = (selection.get)().a;
                        let set2 = set.clone();
                        super::waves_controls::by_control_style(
                            well(RoundedRectangle(12).fill(p).frame(24, 24), 12.0, move || {
                                set(p.with_alpha(keep))
                            }),
                            well(RoundedRectangle(5).fill(p).frame(24, 24), 5.0, move || {
                                set2(p.with_alpha(keep))
                            }),
                        )
                    })
                    .collect();
                rows.push(stack(Axis::Horizontal, Some(6.0), cells));
            }
            rows.push(Divider());
            rows.push(Picker("", hsb, [(false, "RGB"), (true, "HSB")]));
            for ch in channels(range, hsb.get(), opacity) {
                rows.push(channel(&selection, ch));
            }
            let (get, set) = (selection.get.clone(), selection.set.clone());
            let keep = selection.get.clone();
            let hex_field = Element::new(
                TextFieldPrim {
                    placeholder: String::new(),
                    get: Rc::new(move || hex_with_alpha(get(), opacity)),
                    set: Rc::new(move |t: String| {
                        if let Some(mut c) = parse_hex(&t) {
                            if !opacity || t.trim().trim_start_matches('#').len() != 8 {
                                c.a = if opacity { keep().a } else { c.a };
                            }
                            set(c);
                        }
                    }),
                    secure: false,
                    multiline: false,
                    deferred: true,
                    number_drag: None,
                },
                Vec::new(),
            );
            rows.push(stack(
                Axis::Horizontal,
                Some(8.0),
                vec![
                    super::waves_controls::by_control_style(
                        checkered(color, 44.0, 24.0, 12.0, opacity),
                        checkered(color, 44.0, 24.0, 5.0, opacity),
                    ),
                    Spacer(),
                    hex_field.frame_width(130),
                ],
            ));
            let panel = stack(Axis::Vertical, Some(8.0), rows)
                .frame_width(240)
                .control_size(ControlSize::Small);
            // The panel comes out of the swatch, not of the whole row.
            let swatch = swatch.popover(open, panel);
            let title_row = stack(
                Axis::Horizontal,
                Some(8.0),
                vec![Text(title.clone()), Spacer(), swatch.clone()],
            );
            if inline {
                let mut wide = vec![Text(title.clone()), Spacer()];
                let mut narrow = Vec::new();
                for ch in channels(range, hsb.get(), opacity) {
                    wide.push(inline_channel(&selection, ch, ControlSize::Small));
                }
                for ch in channels(range, hsb.get(), opacity) {
                    if !narrow.is_empty() {
                        narrow.push(Spacer());
                    }
                    narrow.push(inline_channel(&selection, ch, ControlSize::Mini));
                }
                wide.push(swatch);
                // In a narrow inspector, the channels go under the title.
                ViewThatFits(
                    Axis::Horizontal,
                    vec![
                        stack(Axis::Horizontal, Some(8.0), wide),
                        stack(
                            Axis::Vertical,
                            Some(6.0),
                            vec![title_row, stack(Axis::Horizontal, Some(2.0), narrow)],
                        ),
                    ],
                )
            } else {
                title_row
            }
        })
    }
}

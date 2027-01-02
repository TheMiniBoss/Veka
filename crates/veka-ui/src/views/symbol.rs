//! Symbols, as SF Symbols in SwiftUI: `SystemImage("star.fill")` is `Image(systemName: "star.fill")`.
//!
//! ```
//! # use veka_ui::prelude::*;
//! # fn view(level: f32) -> Element {
//! VStack![
//!     Label("Favorites", "star.fill"),
//!     SystemImage("wifi")
//!         .variable_value(level)
//!         .symbol_rendering_mode(SymbolRenderingMode::Hierarchical)
//!         .foreground(Color::Blue)
//!         .image_scale(ImageScale::Large),
//!     SystemImage("bell").symbol_variant(SymbolVariants::SLASH | SymbolVariants::FILL),
//! ]
//! # }
//! ```
//!
//! A symbol follows the text around it: its size comes from `.font(…)` (and `.image_scale(…)`), the
//! width of its strokes from the weight (`.font_weight(…)`, any value from ultralight to black), its color
//! from `.foreground(…)` / `.foreground_style(…)`. `.resizable()` makes it fill its frame instead.
//! The names are those of SF Symbols for the common symbols, and those of Tabler Icons with dots for the
//! rest (see `veka_symbols`).

use std::cell::RefCell;
use std::sync::Arc;

use veka_colora::{LinearGradient, Paint, UnitPoint};
use veka_foundation::{Color, Point, Rect, Size, Transform2D};
use veka_graphics::{BlendMode, DrawCommand, FillRule, LineCap, LineJoin, Path, StrokeStyle};
pub use veka_symbols::Variants as SymbolVariants;
use veka_symbols::{Glyph, LayerStyle};

use crate::element::Element;
use crate::env::Environment;
use crate::primitive::{EventCx, LayoutCx, PaintCx, Primitive, Proposal, TickResult};
use crate::views::symbol_effect::{
    EffectSpec, EffectTrigger, Effects, LayerMotion, ReplaceEffect, SymbolEffect, SymbolEffectOptions,
};

/// How the layers of a symbol are colored, as `SymbolRenderingMode` of SwiftUI.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SymbolRenderingMode {
    /// Every layer in the foreground style.
    #[default]
    Monochrome,
    /// The foreground style, lighter for secondary and tertiary layers.
    Hierarchical,
    /// One style per role: `.foreground_style3(primary, secondary, tertiary)`.
    Palette,
    /// The symbol's own colors (the red of `heart`), the foreground style elsewhere.
    Multicolor,
}

impl SymbolRenderingMode {
    pub const ALL: [SymbolRenderingMode; 4] = [
        SymbolRenderingMode::Monochrome,
        SymbolRenderingMode::Hierarchical,
        SymbolRenderingMode::Palette,
        SymbolRenderingMode::Multicolor,
    ];

    pub fn name(self) -> &'static str {
        match self {
            SymbolRenderingMode::Monochrome => "monochrome",
            SymbolRenderingMode::Hierarchical => "hierarchical",
            SymbolRenderingMode::Palette => "palette",
            SymbolRenderingMode::Multicolor => "multicolor",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.name() == name)
    }
}

/// Flat colors, or each color as a gradient (SF Symbols 7), as `SymbolColorRenderingMode` of SwiftUI.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SymbolColorRenderingMode {
    #[default]
    Flat,
    /// Each color lighter at the top.
    Gradient,
}

impl SymbolColorRenderingMode {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "flat" => Some(Self::Flat),
            "gradient" => Some(Self::Gradient),
            _ => None,
        }
    }
}

/// How a variable value shows, as `SymbolVariableValueMode` of SwiftUI.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SymbolVariableValueMode {
    /// Layers light up one after the other (`wifi` at 0.5: the first bars).
    #[default]
    Color,
    /// The variable layers draw themselves up to the value (SF Symbols 7's Variable Draw).
    Draw,
}

impl SymbolVariableValueMode {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "color" => Some(Self::Color),
            "draw" => Some(Self::Draw),
            _ => None,
        }
    }
}

/// The size of a symbol next to text of the same font, as `Image.Scale` of SwiftUI.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ImageScale {
    Small,
    #[default]
    Medium,
    Large,
}

impl ImageScale {
    /// The side of the symbol's square, for each point of the font size.
    pub fn factor(self) -> f32 {
        match self {
            ImageScale::Small => 0.96,
            ImageScale::Medium => 1.2,
            ImageScale::Large => 1.6,
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "small" => Some(Self::Small),
            "medium" => Some(Self::Medium),
            "large" => Some(Self::Large),
            _ => None,
        }
    }
}

/// A symbol by its name, as `Image(systemName:)` of SwiftUI. An unknown name shows nothing (a square
/// of the same size, empty).
#[allow(non_snake_case)]
pub fn SystemImage(name: impl Into<String>) -> Element {
    Element::new(
        SymbolPrim {
            name: name.into(),
            variable_value: None,
            resizable: false,
        },
        Vec::new(),
    )
}

/// A custom symbol by its name, as `Image(symbol:)` in `.vk`: one added from a `.vkglyph` file
/// (`veka::symbols::register_file`, or the `Ressources/Symbols` folder of a project) or an imported SVG.
/// It takes every modifier of [`SystemImage`].
#[allow(non_snake_case)]
pub fn SymbolImage(name: impl Into<String>) -> Element {
    SystemImage(name)
}

/// A white symbol on a rounded tile of `color`, as the icons of a settings list or a sidebar: one color
/// per category (`SymbolTile("wifi", Token::Blue)`). Use it as the icon of a label:
/// `LabelWith(Text("Wi-Fi"), SymbolTile("wifi", Token::Blue))`. Toolbar icons stay monochrome.
#[allow(non_snake_case)]
pub fn SymbolTile(name: impl Into<String>, color: impl Into<Paint>) -> Element {
    SystemImage(name)
        .font(crate::env::Font::Callout)
        .foreground(Color::White)
        .frame(26.0, 26.0)
        .background_shape(
            color,
            veka_graphics::Shape::RoundedRectangle(veka_graphics::CornerRadii::all(7.0)),
        )
}

/// A symbol and a title side by side, as `Label(_:systemImage:)` of SwiftUI. `.label_style` shows both,
/// the title only or the icon only (a toolbar shows the icon only).
#[allow(non_snake_case)]
pub fn Label(title: impl Into<String>, system_image: impl Into<String>) -> Element {
    LabelWith(
        crate::views::Text(Into::<String>::into(title)),
        SystemImage(system_image),
    )
}

/// A label whose title and icon are any views: `LabelWith(Text("Veka").bold(), Image(logo))`.
#[allow(non_snake_case)]
pub fn LabelWith(title: Element, icon: Element) -> Element {
    Element::new(LabelPrim, vec![icon, title])
}

/// The primitive of [`Label`]: its children are the icon, then the title.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LabelPrim;

/// The space between the icon and the title.
const LABEL_SPACING: f32 = 6.0;

impl LabelPrim {
    /// Which of the icon and the title show.
    fn shown(style: crate::views::LabelStyle) -> (bool, bool) {
        use crate::views::LabelStyle as S;
        match style {
            S::Automatic | S::TitleAndIcon => (true, true),
            S::TitleOnly => (false, true),
            S::IconOnly => (true, false),
        }
    }
}

impl Primitive for LabelPrim {
    fn local_layout(&self) -> bool {
        true
    }

    fn same_layout(&self, new: &dyn Primitive) -> bool {
        crate::primitive::same(self, new)
    }

    fn name(&self) -> &'static str {
        "Label"
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        let (icon, title) = Self::shown(cx.env().styles.label);
        let kids = cx.children();
        let free = Proposal::new(None, p.height);
        let i = match (icon, kids.first()) {
            (true, Some(&c)) => cx.measure(c, free),
            _ => Size::ZERO,
        };
        let gap = if icon && title { LABEL_SPACING } else { 0.0 };
        let t = match (title, kids.get(1)) {
            (true, Some(&c)) => cx.measure(
                c,
                Proposal::new(p.width.map(|w| (w - i.width - gap).max(0.0)), p.height),
            ),
            _ => Size::ZERO,
        };
        Size::new(i.width + gap + t.width, i.height.max(t.height))
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let (icon, title) = Self::shown(cx.env().styles.label);
        let kids = cx.children();
        let mut x = rect.x();
        let free = Proposal::new(None, Some(rect.height()));
        if let Some(&c) = kids.first() {
            if icon {
                let s = cx.measure(c, free);
                cx.place(
                    c,
                    Rect::new(x, rect.y() + (rect.height() - s.height) * 0.5, s.width, s.height),
                );
                x += s.width + if title { LABEL_SPACING } else { 0.0 };
            } else {
                super::controls::hide(cx, c, rect.origin);
            }
        }
        if let Some(&c) = kids.get(1) {
            if title {
                let w = (rect.max_x() - x).max(0.0);
                let s = cx.measure(c, Proposal::new(Some(w), Some(rect.height())));
                cx.place(
                    c,
                    Rect::new(
                        x,
                        rect.y() + (rect.height() - s.height) * 0.5,
                        s.width.min(w),
                        s.height,
                    ),
                );
            } else {
                super::controls::hide(cx, c, rect.origin);
            }
        }
    }

    fn paint(&self, cx: &mut PaintCx<'_>, _rect: Rect) {
        let (icon, title) = Self::shown(cx.env().styles.label);
        let kids = cx.children();
        if let (true, Some(&c)) = (icon, kids.first()) {
            cx.paint_child(c);
        }
        if let (true, Some(&c)) = (title, kids.get(1)) {
            cx.paint_child(c);
        }
    }
}

/// The primitive of [`SystemImage`].
#[derive(Clone, Debug, PartialEq)]
pub struct SymbolPrim {
    pub name: String,
    /// From 0 to 1: how much of the symbol's variable layers show (`None`: all of it).
    pub variable_value: Option<f32>,
    /// `.resizable()`: it fills its frame (a square in it) instead of following the font.
    pub resizable: bool,
}

/// What a symbol drew last time, in its own coordinates: drawn again as long as nothing changed.
#[derive(Default)]
pub struct SymbolState {
    drawn: RefCell<Option<(Key, Arc<Vec<DrawCommand>>)>>,
    effects: Effects,
}

#[derive(Clone, PartialEq)]
struct Key {
    glyph: *const Glyph,
    side: f32,
    weight: f32,
    value: Option<f32>,
    mode: SymbolRenderingMode,
    color_mode: SymbolColorRenderingMode,
    value_mode: SymbolVariableValueMode,
    paints: [Paint; 3],
}

impl SymbolPrim {
    fn glyph(&self, env: &Environment) -> Option<Arc<Glyph>> {
        let name = directional(&self.name, env.layout_direction);
        veka_symbols::glyph(&name, env.symbol_variants)
            .or_else(|| veka_symbols::glyph(&self.name, env.symbol_variants))
    }

    fn natural_side(env: &Environment) -> f32 {
        env.font.scaled_size(env.dynamic_type_size) * env.image_scale.factor()
    }
}

impl Primitive for SymbolPrim {
    fn local_layout(&self) -> bool {
        true
    }

    fn same_layout(&self, new: &dyn Primitive) -> bool {
        crate::primitive::same(self, new)
    }

    fn accessibility(
        &self,
        _: &dyn std::any::Any,
        _: &crate::env::Environment,
    ) -> Option<crate::access::AccessInfo> {
        Some(crate::access::AccessInfo::new(accesskit::Role::Image))
    }

    fn name(&self) -> &'static str {
        "SystemImage"
    }

    fn create_state(&self) -> Box<dyn std::any::Any> {
        Box::<SymbolState>::default()
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        let natural = Self::natural_side(cx.env());
        if !self.resizable {
            return Size::new(natural, natural);
        }
        let w = p.width.filter(|v| v.is_finite());
        let h = p.height.filter(|v| v.is_finite());
        let side = match (w, h) {
            (Some(w), Some(h)) => w.min(h),
            (Some(s), None) | (None, Some(s)) => s,
            (None, None) => natural,
        };
        Size::new(side, side)
    }

    fn place(&self, cx: &mut LayoutCx<'_>, _rect: Rect) {
        let moves = cx.state_and_text::<SymbolState, _>(|st, _, env| {
            st.effects.layout(
                &env.symbol_effects,
                self.glyph(env),
                env.symbol_content_transition,
            )
        });
        if moves {
            cx.request_tick();
        }
    }

    fn tick(&self, cx: &mut EventCx<'_>) -> TickResult {
        let now = cx.now();
        let active = cx.state::<SymbolState>().effects.tick(now);
        TickResult {
            repaint: true,
            active,
            ..Default::default()
        }
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        if super::is_redacted(cx.env()) {
            let side = rect.width().min(rect.height());
            return super::paint_placeholder(cx, rect.centered(veka_foundation::Size::new(side, side)));
        }
        let env = cx.env();
        let Some(glyph) = self.glyph(env) else { return };
        let mut side = rect.width().min(rect.height());
        if side <= 0.0 {
            return;
        }
        let weight = env.font_weight.unwrap_or(env.font.weight()).0;
        // On the pixels, as text is: the same symbol looks the same, and as sharp, wherever it is. Its
        // middle is in the middle of a pixel when its lines are an odd number of pixels wide, between two
        // when it is even: a line through it is then dark, not spread in gray. One that fills its frame
        // follows it exactly (it may be growing).
        let px = cx.scale();
        let mut middle = rect.center();
        if !self.resizable {
            side = (side * px).round().max(1.0) / px;
            let line = veka_symbols::stroke_width(weight) * side / veka_symbols::GRID * px;
            let odd = (line + 0.1).floor().max(1.0) % 2.0 == 1.0;
            let snap = |v: f32| {
                if odd {
                    ((v * px).floor() + 0.5) / px
                } else {
                    (v * px).round() / px
                }
            };
            middle = Point::new(snap(middle.x), snap(middle.y));
        }
        let still = env.reduces_motion();
        let key = Key {
            glyph: Arc::as_ptr(&glyph),
            side,
            weight,
            value: self.variable_value,
            mode: env.symbol_rendering_mode,
            color_mode: env.symbol_color_rendering_mode,
            value_mode: env.symbol_variable_value_mode,
            paints: paints(env),
        };
        let state = cx.state::<SymbolState>();
        let frame = state.effects.frame(&glyph, still);
        let origin = Point::new(middle.x - side * 0.5, middle.y - side * 0.5);
        if frame.motions.is_some() || frame.old.is_some() {
            // Moving: drawn again at each frame, not kept.
            let mut commands = Vec::new();
            if let Some((old, motions)) = &frame.old {
                let old_key = Key {
                    glyph: Arc::as_ptr(old),
                    ..key.clone()
                };
                commands.extend(draw(old, &old_key, Some(motions)));
            }
            commands.extend(draw(&glyph, &key, frame.motions.as_deref()));
            let list = cx.list();
            list.push(DrawCommand::PushTransform(Transform2D::translation(
                origin.x, origin.y,
            )));
            for c in commands {
                list.push(c);
            }
            list.push(DrawCommand::PopTransform);
            return;
        }
        let cached = state
            .drawn
            .borrow()
            .as_ref()
            .filter(|(k, _)| *k == key)
            .map(|(_, c)| c.clone());
        let commands = match cached {
            Some(c) => c,
            None => {
                let c = Arc::new(draw(&glyph, &key, None));
                *state.drawn.borrow_mut() = Some((key, c.clone()));
                c
            }
        };
        let list = cx.list();
        list.push(DrawCommand::PushTransform(Transform2D::translation(
            origin.x, origin.y,
        )));
        for c in commands.iter() {
            list.push(c.clone());
        }
        list.push(DrawCommand::PopTransform);
    }
}

/// The styles of the three roles, resolved: the foreground, then the palette's others.
fn paints(env: &Environment) -> [Paint; 3] {
    let primary = env.resolve(&env.foreground);
    let secondary = env.foreground_palette[0]
        .as_ref()
        .map(|p| env.resolve(p))
        .unwrap_or_else(|| primary.clone());
    let tertiary = env.foreground_palette[1]
        .as_ref()
        .map(|p| env.resolve(p))
        .unwrap_or_else(|| secondary.clone());
    [primary, secondary, tertiary]
}

/// A color as a gradient, lighter at the top (`.symbol_color_rendering_mode(.gradient)`).
fn gradient(paint: Paint) -> Paint {
    match paint {
        Paint::Solid(c) => LinearGradient {
            start: UnitPoint::TOP,
            end: UnitPoint::BOTTOM,
            ..LinearGradient::new([c.mix(Color::White, 0.45).with_alpha(c.a), c])
        }
        .into(),
        other => other,
    }
}

/// The opacity of a layer that a variable value leaves off.
const INACTIVE: f32 = 0.25;

/// The order to draw the layers in. In the hierarchical mode they all have the same color: the lighter ones
/// first, so that the layers of one role follow each other and the primary ones are on top. A layer that cuts
/// the ones below it keeps its place.
fn drawing_order(glyph: &Glyph, mode: SymbolRenderingMode) -> Vec<usize> {
    let mut order: Vec<usize> = (0..glyph.layers.len()).collect();
    if mode == SymbolRenderingMode::Hierarchical {
        let cuts = |i: &usize| matches!(glyph.layers[*i].style, LayerStyle::Gap { .. });
        for part in order.split_mut(cuts) {
            part.sort_by_key(|i| std::cmp::Reverse(glyph.layers[*i].role.index()));
        }
    }
    order
}

/// The commands of a symbol in a square of `key.side` points from (0, 0).
fn draw(glyph: &Glyph, key: &Key, motions: Option<&[LayerMotion]>) -> Vec<DrawCommand> {
    let k = key.side / veka_symbols::GRID;
    // A symbol drawn at several weights: its drawing at this one.
    let weighted;
    let glyph = if glyph.has_masters() {
        weighted = glyph.at_weight(key.weight);
        &weighted
    } else {
        glyph
    };
    let scaled = glyph.map(|p| Point::new(p.x * k, p.y * k));
    let widths = glyph.widths(key.weight);
    let stroke_style = |w: f32| StrokeStyle::new(w).cap(LineCap::Round).join(LineJoin::Round);
    let one_color = key.mode == SymbolRenderingMode::Monochrome;
    let variable = glyph.variable_layers().max(1) as f32;
    // Variable Draw on a symbol without variable layers: its whole outline draws itself up to the value.
    let whole_draw = glyph.variable_layers() == 0 && key.value_mode == SymbolVariableValueMode::Draw;
    let mut out = Vec::new();
    // A fade of the whole symbol is one group: layers that overlap (a bell and its rim) do not show
    // darker seams where they meet, as they would faded one by one.
    let common = motions
        .map(|m| m.iter().map(|l| l.opacity).fold(0.0f32, f32::max).min(1.0))
        .unwrap_or(1.0);
    if common <= 0.0 {
        return out;
    }
    let cuts = scaled.has_cuts() || common < 1.0;
    if cuts {
        out.push(DrawCommand::PushGroup {
            blend: BlendMode::Normal,
            opacity: common,
        });
    }
    // Translucent layers of the same opacity are drawn in one group, for the places where their lines meet
    // not to be darker.
    let mut shared: Option<f32> = None;
    let close = |shared: &mut Option<f32>, out: &mut Vec<DrawCommand>| {
        if shared.take().is_some() {
            out.push(DrawCommand::PopGroup);
        }
    };
    for index in drawing_order(&scaled, key.mode) {
        let layer = &scaled.layers[index];
        let mut m = motions.and_then(|m| m.get(index)).copied().unwrap_or_default();
        if m.opacity <= 0.0 {
            continue;
        }
        m.opacity /= common;
        // The layer's motion, from the 24 × 24 grid to points.
        let moved = m.transform != Transform2D::IDENTITY;
        if moved {
            close(&mut shared, &mut out);
            out.push(DrawCommand::PushTransform(
                Transform2D::scale(1.0 / k, 1.0 / k)
                    .then(&m.transform)
                    .then(&Transform2D::scale(k, k)),
            ));
        }
        let trimmed;
        let layer_path =
            if m.trim != (0.0, 1.0) && matches!(layer.style, LayerStyle::Stroke | LayerStyle::Gap { .. }) {
                if m.trim.1 <= m.trim.0 {
                    if moved {
                        out.push(DrawCommand::PopTransform);
                    }
                    continue;
                }
                trimmed = Arc::new(veka_symbols::trim_subpaths(&layer.path, m.trim.0, m.trim.1));
                &trimmed
            } else {
                &layer.path
            };
        let (paint, mut alpha) = match key.mode {
            SymbolRenderingMode::Monochrome => (key.paints[0].clone(), 1.0),
            SymbolRenderingMode::Hierarchical => {
                (key.paints[0].clone(), [1.0, 0.5, 0.25][layer.role.index()])
            }
            SymbolRenderingMode::Palette => (key.paints[layer.role.index()].clone(), 1.0),
            SymbolRenderingMode::Multicolor => (
                layer
                    .color
                    .map(Paint::Solid)
                    .unwrap_or_else(|| key.paints[0].clone()),
                1.0,
            ),
        };
        let paint = match key.color_mode {
            SymbolColorRenderingMode::Flat => paint,
            SymbolColorRenderingMode::Gradient => gradient(paint),
        };
        alpha *= m.opacity;
        // The part of the layer that the variable value lights up.
        let lit = match (key.value, layer.variable) {
            (Some(v), Some(i)) => (v * variable - i as f32).clamp(0.0, 1.0),
            (Some(v), None) if whole_draw => v,
            _ => 1.0,
        };
        // Variable color: lit by the effect, dimmed (or hidden) otherwise.
        if let Some(on) = m.lit {
            let off = if m.hide_inactive { 0.0 } else { INACTIVE };
            alpha *= off + (1.0 - off) * on;
        }
        let stroke = widths.strokes[index] * k;
        let erase = layer.knockout && one_color || matches!(layer.style, LayerStyle::Gap { .. });
        let shapes = |path: &Arc<Path>, out: &mut Vec<DrawCommand>, paint: &Paint| match layer.style {
            LayerStyle::Stroke => out.push(DrawCommand::StrokePath {
                path: path.clone(),
                paint: paint.clone(),
                style: stroke_style(stroke),
            }),
            LayerStyle::Gap { extra } => out.push(DrawCommand::StrokePath {
                path: path.clone(),
                paint: Paint::Solid(Color::Black),
                style: stroke_style(stroke + extra * k * 2.0),
            }),
            LayerStyle::Fill | LayerStyle::FillAndStroke => {
                // Heavier than regular: the fill grows by its outline (unless it is drawn at each weight).
                let outline = if layer.style == LayerStyle::FillAndStroke {
                    stroke
                } else if !layer.masters.is_empty() {
                    0.0
                } else {
                    widths.growth * k
                };
                let fill = |out: &mut Vec<DrawCommand>, path: Arc<Path>, paint: &Paint, outline: f32| {
                    out.push(DrawCommand::FillPath {
                        path: path.clone(),
                        paint: paint.clone(),
                        rule: FillRule::default(),
                    });
                    if outline > 0.0 {
                        out.push(DrawCommand::StrokePath {
                            path,
                            paint: paint.clone(),
                            style: stroke_style(outline),
                        });
                    }
                };
                // Lines drawn in negative (the check of `checkmark.circle.fill`) thicken as well.
                let holes = (layer.style == LayerStyle::Fill && outline > 0.0)
                    .then(|| veka_symbols::thin_holes(&glyph.layers[index].path))
                    .flatten();
                match holes {
                    None => fill(out, path.clone(), paint, outline),
                    Some((solid, holes)) => {
                        let scaled =
                            |p: &Path| Arc::new(veka_symbols::map_path(p, |p| Point::new(p.x * k, p.y * k)));
                        let (solid, holes) = (scaled(&solid), scaled(&holes));
                        // In its own group: the holes are cut in this layer only.
                        out.push(DrawCommand::PushGroup {
                            blend: BlendMode::Normal,
                            opacity: 1.0,
                        });
                        fill(out, solid, paint, outline);
                        out.push(DrawCommand::PushGroup {
                            blend: BlendMode::DestinationOut,
                            opacity: 1.0,
                        });
                        fill(out, holes, &Paint::Solid(Color::Black), outline * 0.5);
                        out.push(DrawCommand::PopGroup);
                        out.push(DrawCommand::PopGroup);
                    }
                }
            }
        };
        if erase {
            close(&mut shared, &mut out);
            out.push(DrawCommand::PushGroup {
                blend: BlendMode::DestinationOut,
                opacity: m.opacity.min(1.0),
            });
            shapes(layer_path, &mut out, &Paint::Solid(Color::Black));
            out.push(DrawCommand::PopGroup);
            if moved {
                out.push(DrawCommand::PopTransform);
            }
            continue;
        }
        let mut layer_group = |alpha: f32, path: &Arc<Path>, out: &mut Vec<DrawCommand>| {
            if alpha <= 0.0 || path.is_empty() {
                return;
            }
            // Translucent: in a group, so that where the stroke crosses itself it is not darker.
            if shared != Some(alpha) {
                close(&mut shared, out);
                if alpha < 1.0 {
                    out.push(DrawCommand::PushGroup {
                        blend: BlendMode::Normal,
                        opacity: alpha,
                    });
                    shared = Some(alpha);
                }
            }
            shapes(path, out, &paint);
        };
        match key.value_mode {
            SymbolVariableValueMode::Color => {
                if lit < 1.0 {
                    alpha *= if lit > 0.0 { 1.0 } else { INACTIVE };
                }
                layer_group(alpha, layer_path, &mut out);
            }
            SymbolVariableValueMode::Draw => {
                if lit >= 1.0 {
                    layer_group(alpha, layer_path, &mut out);
                } else {
                    layer_group(alpha * INACTIVE, layer_path, &mut out);
                    if whole_draw && layer.style != LayerStyle::Stroke {
                        // A fill has no line to follow: it comes in.
                        layer_group(alpha * lit, layer_path, &mut out);
                    } else if lit > 0.0 {
                        let part = Arc::new(veka_symbols::trim_path(layer_path, 0.0, lit));
                        layer_group(alpha, &part, &mut out);
                    }
                }
            }
        }
        if moved {
            close(&mut shared, &mut out);
            out.push(DrawCommand::PopTransform);
        }
    }
    close(&mut shared, &mut out);
    if cuts {
        out.push(DrawCommand::PopGroup);
    }
    out
}

impl Element {
    /// How much of a symbol's variable layers show, from 0 to 1, as `Image(systemName:variableValue:)`.
    pub fn variable_value(self, value: f32) -> Element {
        self.map_primitive(move |p: SymbolPrim| SymbolPrim {
            variable_value: Some(value.clamp(0.0, 1.0)),
            ..p
        })
        .unwrap_or_else(|e| e)
    }

    /// Variants added to the symbols of the subtree, as `.symbolVariant(…)` of SwiftUI
    /// (`SymbolVariants::NONE` removes those of the parents).
    pub fn symbol_variant(self, variants: SymbolVariants) -> Element {
        self.wrap(SymbolEnv::Variants(variants))
    }

    /// How the layers of the symbols of the subtree are colored, as `.symbolRenderingMode(…)`.
    pub fn symbol_rendering_mode(self, mode: SymbolRenderingMode) -> Element {
        self.wrap(SymbolEnv::RenderingMode(mode))
    }

    /// Flat colors or gradients for the symbols of the subtree, as `.symbolColorRenderingMode(…)`.
    pub fn symbol_color_rendering_mode(self, mode: SymbolColorRenderingMode) -> Element {
        self.wrap(SymbolEnv::ColorRenderingMode(mode))
    }

    /// How a variable value shows, as `.symbolVariableValueMode(…)`.
    pub fn symbol_variable_value_mode(self, mode: SymbolVariableValueMode) -> Element {
        self.wrap(SymbolEnv::VariableValueMode(mode))
    }

    /// The size of the symbols of the subtree next to their text, as `.imageScale(…)`.
    pub fn image_scale(self, scale: ImageScale) -> Element {
        self.wrap(SymbolEnv::ImageScale(scale))
    }

    /// An effect that plays on the symbols of the subtree for as long as they show, as
    /// `.symbolEffect(_:)` of SwiftUI (a state effect, such as `disappear`, stays applied).
    pub fn symbol_effect(self, effect: SymbolEffect) -> Element {
        self.symbol_effect_spec(EffectSpec {
            effect,
            options: SymbolEffectOptions::default(),
            trigger: EffectTrigger::Active(true),
        })
    }

    /// An effect while `active` is true, as `.symbolEffect(_:isActive:)`.
    pub fn symbol_effect_active(self, effect: SymbolEffect, active: bool) -> Element {
        self.symbol_effect_spec(EffectSpec {
            effect,
            options: SymbolEffectOptions::default(),
            trigger: EffectTrigger::Active(active),
        })
    }

    /// An effect that plays each time `value` changes, as `.symbolEffect(_:value:)`.
    pub fn symbol_effect_value(self, effect: SymbolEffect, value: impl std::hash::Hash) -> Element {
        self.symbol_effect_spec(EffectSpec {
            effect,
            options: SymbolEffectOptions::default(),
            trigger: EffectTrigger::Value(crate::views::value_key(&value)),
        })
    }

    /// An effect with options (speed, repeat), always active, as `.symbolEffect(_:options:)`.
    pub fn symbol_effect_with(self, effect: SymbolEffect, options: SymbolEffectOptions) -> Element {
        self.symbol_effect_spec(EffectSpec {
            effect,
            options,
            trigger: EffectTrigger::Active(true),
        })
    }

    /// An effect, its options and what makes it play.
    pub fn symbol_effect_spec(self, spec: EffectSpec) -> Element {
        self.wrap(SymbolEnv::Effect(spec))
    }

    /// How a symbol of the subtree whose name changes replaces the old one, as
    /// `.contentTransition(.symbolEffect(.replace))`.
    pub fn content_transition_symbol(self, effect: ReplaceEffect) -> Element {
        self.wrap(SymbolEnv::ContentTransition(Some(effect)))
    }

    /// The foreground style, as `.foregroundStyle(_:)` of SwiftUI.
    pub fn foreground_style(self, primary: impl Into<Paint>) -> Element {
        self.foreground(primary).wrap(SymbolEnv::Palette([None, None]))
    }

    /// Two styles: the primary and secondary layers of palette symbols, as `.foregroundStyle(_:_:)`.
    pub fn foreground_style2(self, primary: impl Into<Paint>, secondary: impl Into<Paint>) -> Element {
        self.foreground(primary)
            .wrap(SymbolEnv::Palette([Some(secondary.into()), None]))
    }

    /// Three styles, one per layer role, as `.foregroundStyle(_:_:_:)`.
    pub fn foreground_style3(
        self,
        primary: impl Into<Paint>,
        secondary: impl Into<Paint>,
        tertiary: impl Into<Paint>,
    ) -> Element {
        self.foreground(primary).wrap(SymbolEnv::Palette([
            Some(secondary.into()),
            Some(tertiary.into()),
        ]))
    }
}

/// The modifiers of symbols, in the environment.
#[derive(Clone, Debug, PartialEq)]
pub enum SymbolEnv {
    Variants(SymbolVariants),
    RenderingMode(SymbolRenderingMode),
    ColorRenderingMode(SymbolColorRenderingMode),
    VariableValueMode(SymbolVariableValueMode),
    ImageScale(ImageScale),
    Palette([Option<Paint>; 2]),
    Effect(EffectSpec),
    ContentTransition(Option<ReplaceEffect>),
}

impl Primitive for SymbolEnv {
    fn local_layout(&self) -> bool {
        true
    }

    fn same_layout(&self, new: &dyn Primitive) -> bool {
        crate::primitive::same(self, new)
    }

    fn name(&self) -> &'static str {
        match self {
            SymbolEnv::Variants(_) => "symbolVariant",
            SymbolEnv::RenderingMode(_) => "symbolRenderingMode",
            SymbolEnv::ColorRenderingMode(_) => "symbolColorRenderingMode",
            SymbolEnv::VariableValueMode(_) => "symbolVariableValueMode",
            SymbolEnv::ImageScale(_) => "imageScale",
            SymbolEnv::Palette(_) => "foregroundStyle",
            SymbolEnv::Effect(_) => "symbolEffect",
            SymbolEnv::ContentTransition(_) => "contentTransition",
        }
    }

    fn update_env(&self, env: &mut crate::env::EnvironmentEdit<'_>) -> bool {
        match self {
            SymbolEnv::Variants(v) if v.is_empty() => env.symbol_variants = SymbolVariants::NONE,
            SymbolEnv::Variants(v) => env.symbol_variants |= *v,
            SymbolEnv::RenderingMode(m) => env.symbol_rendering_mode = *m,
            SymbolEnv::ColorRenderingMode(m) => env.symbol_color_rendering_mode = *m,
            SymbolEnv::VariableValueMode(m) => env.symbol_variable_value_mode = *m,
            SymbolEnv::ImageScale(s) => env.image_scale = *s,
            SymbolEnv::Palette(p) => env.foreground_palette = p.clone(),
            SymbolEnv::Effect(e) => env.symbol_effects.push(*e),
            SymbolEnv::ContentTransition(t) => env.symbol_content_transition = *t,
        }
        true
    }
}

/// `forward` and `backward` in a name (`chevron.forward`, `arrow.backward`), as in SF Symbols: right and
/// left, the other way round in a right-to-left interface.
fn directional(name: &str, direction: crate::LayoutDirection) -> std::borrow::Cow<'_, str> {
    if !name.contains("forward") && !name.contains("backward") {
        return std::borrow::Cow::Borrowed(name);
    }
    let rtl = direction == crate::LayoutDirection::RightToLeft;
    let (fwd, back) = if rtl { ("left", "right") } else { ("right", "left") };
    let name = name
        .split('.')
        .map(|p| match p {
            "forward" => fwd,
            "backward" => back,
            p => p,
        })
        .collect::<Vec<_>>()
        .join(".");
    std::borrow::Cow::Owned(name)
}

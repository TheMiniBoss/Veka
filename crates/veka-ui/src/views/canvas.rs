//! `Canvas`: a view that draws what it wants in its rectangle, as SwiftUI's `Canvas`.
//!
//! ```
//! # use veka_ui::prelude::*;
//! # fn view() -> Element {
//! Canvas(|ctx, size| {
//!     let mid = size.height * 0.5;
//!     ctx.stroke(Path::line(Point::new(0.0, mid), Point::new(size.width, mid)), Color::Gray, 1.0);
//!     ctx.fill(Path::circle(Point::new(20.0, mid), 6.0), Color::Blue);
//!     ctx.draw_text("0.5", Point::new(30.0, mid - 8.0));
//! })
//! .frame(200, 100)
//! # }
//! ```
//!
//! Coordinates are local, in points, from the top left corner. The closure runs again each time the view
//! is laid out (its state changed, its size changed). Paints are the usual ones: colors, gradients and
//! the theme's tokens.

use std::rc::Rc;
use std::sync::Arc;

use veka_colora::Paint;
use veka_foundation::{Color, Point, Rect, Size, Transform2D};
use veka_graphics::{
    BlendMode, DrawCommand, FillRule, Image as ImageData, ImageFilter, Path, Shape, StrokeStyle,
};
use veka_text::{TextLayout, TextStyle, TextSystem};

use crate::element::Element;
use crate::env::Environment;
use crate::primitive::{LayoutCx, PaintCx, Primitive, Proposal};

/// What a `Canvas` drew, kept until it is painted.
#[derive(Clone, Debug)]
enum Op {
    Command(DrawCommand),
    Text(Rc<TextLayout>, Point),
}

/// The drawing calls of a `Canvas` (SwiftUI's `GraphicsContext`). Transforms, clips and opacity apply to
/// what is drawn after them, until the end of the [`layer`](Self::layer) they were set in (or of the
/// canvas).
pub struct GraphicsContext<'a> {
    ops: Vec<Op>,
    /// The pops each open layer owes, innermost last, and whether it is a group.
    pops: Vec<(Vec<DrawCommand>, bool)>,
    text: &'a mut TextSystem,
    env: &'a Environment,
    size: Size,
}

impl GraphicsContext<'_> {
    /// The canvas's size, in points.
    pub fn size(&self) -> Size {
        self.size
    }

    /// The environment (theme, font, color scheme) the canvas is drawn in.
    pub fn environment(&self) -> &Environment {
        self.env
    }

    fn push(&mut self, c: DrawCommand) {
        self.ops.push(Op::Command(c));
    }

    fn owe(&mut self, pop: DrawCommand) {
        if let Some((l, _)) = self.pops.last_mut() {
            l.push(pop);
        }
    }

    /// Fills the inside of `path` (non zero rule).
    pub fn fill(&mut self, path: impl Into<Arc<Path>>, paint: impl Into<Paint>) {
        self.fill_with(path, paint, FillRule::NonZero);
    }

    /// Fills the inside of `path` found with `rule` (`EvenOdd` for holes of any direction).
    pub fn fill_with(&mut self, path: impl Into<Arc<Path>>, paint: impl Into<Paint>, rule: FillRule) {
        let paint = self.env.resolve(&paint.into());
        self.push(DrawCommand::FillPath {
            path: path.into(),
            paint,
            rule,
        });
    }

    /// Strokes `path` with a solid line of `width` points.
    pub fn stroke(&mut self, path: impl Into<Arc<Path>>, paint: impl Into<Paint>, width: f32) {
        self.stroke_with(path, paint, StrokeStyle::new(width));
    }

    /// Strokes `path` with `style` (width, ends, corners, dashes).
    pub fn stroke_with(&mut self, path: impl Into<Arc<Path>>, paint: impl Into<Paint>, style: StrokeStyle) {
        let paint = self.env.resolve(&paint.into());
        self.push(DrawCommand::StrokePath {
            path: path.into(),
            paint,
            style,
        });
    }

    /// The size `text` takes in the canvas's font.
    pub fn measure_text(&mut self, text: &str) -> Size {
        self.text.layout(text, &self.env.text_style(), None).size
    }

    /// The size `text` takes with `style`.
    pub fn measure_text_styled(&mut self, text: &str, style: &TextStyle) -> Size {
        self.text.layout(text, style, None).size
    }

    /// Draws `text` in the canvas's font and color (`.font`, `.foregroundStyle`), its top left corner at
    /// `at`.
    pub fn draw_text(&mut self, text: &str, at: Point) {
        let style = self.env.text_style();
        self.draw_text_styled(text, at, style);
    }

    /// Draws `text` with `style` (size, weight, color), its top left corner at `at`.
    pub fn draw_text_styled(&mut self, text: &str, at: Point, style: TextStyle) {
        let layout = self.text.layout(text, &style, None);
        self.ops.push(Op::Text(Rc::new(layout), at));
    }

    /// Draws all of `image` in `rect`.
    pub fn draw_image(&mut self, image: &ImageData, rect: Rect) {
        self.draw_image_region(image, rect, Rect::new(0.0, 0.0, 1.0, 1.0), ImageFilter::Linear);
    }

    /// Draws the part `source` (0 to 1) of `image` in `rect`, its pixels sampled with `filter`.
    pub fn draw_image_region(&mut self, image: &ImageData, rect: Rect, source: Rect, filter: ImageFilter) {
        self.draw_image_tinted(image, rect, source, filter, Color::White);
    }

    /// As [`draw_image_region`](Self::draw_image_region), its colors multiplied by `tint` (a white
    /// sprite takes the tint's color; white leaves it as it is).
    pub fn draw_image_tinted(
        &mut self,
        image: &ImageData,
        rect: Rect,
        source: Rect,
        filter: ImageFilter,
        tint: impl Into<Paint>,
    ) {
        let tint = self.env.color(&tint.into());
        self.push(DrawCommand::Image {
            image: image.clone(),
            rect,
            source,
            opacity: 1.0,
            filter,
            tint,
        });
    }

    /// Only what falls inside `rect` is drawn after this (in the current coordinates; a rotated
    /// rectangle clips to its bounds).
    pub fn clip(&mut self, rect: Rect) {
        self.push(DrawCommand::PushClip {
            shape: Shape::Rectangle,
            rect,
        });
        self.owe(DrawCommand::PopClip);
    }

    /// Only what falls inside `shape` placed in `rect` is drawn after this (a rounded rectangle…).
    pub fn clip_shape(&mut self, shape: Shape, rect: Rect) {
        self.push(DrawCommand::PushClip { shape, rect });
        self.owe(DrawCommand::PopClip);
    }

    /// Moves what is drawn after this by `dx`, `dy`.
    pub fn translate(&mut self, dx: f32, dy: f32) {
        self.transform(Transform2D::translation(dx, dy));
    }

    /// Scales what is drawn after this, from the origin.
    pub fn scale(&mut self, sx: f32, sy: f32) {
        self.transform(Transform2D::scale(sx, sy));
    }

    /// Rotates what is drawn after this around the origin, clockwise on screen.
    pub fn rotate(&mut self, radians: f32) {
        self.transform(Transform2D::rotation(radians));
    }

    /// Applies `t` to what is drawn after this.
    pub fn transform(&mut self, t: Transform2D) {
        self.push(DrawCommand::PushTransform(t));
        self.owe(DrawCommand::PopTransform);
    }

    /// Multiplies the opacity of what is drawn after this.
    pub fn opacity(&mut self, opacity: f32) {
        self.push(DrawCommand::PushLayer {
            opacity: opacity.clamp(0.0, 1.0),
        });
        self.owe(DrawCommand::PopLayer);
    }

    /// Draws what `f` draws as one layer, composited with `blend` and `opacity`. Transforms, clips and
    /// opacity set inside stop at its end.
    pub fn layer(&mut self, blend: BlendMode, opacity: f32, f: impl FnOnce(&mut Self)) {
        self.begin_layer(blend, opacity);
        f(self);
        self.end_layer();
    }

    /// Runs `f`; the transforms, clips and opacity it sets stop when it returns (SwiftUI's `drawLayer`
    /// without its own layer).
    pub fn scope(&mut self, f: impl FnOnce(&mut Self)) {
        self.pops.push((Vec::new(), false));
        f(self);
        self.end_layer();
    }

    /// Opens a layer, as [`layer`](Self::layer) without a closure (for the C API): closed by
    /// [`end_layer`](Self::end_layer), or at the end of the canvas. A normal layer at full opacity is
    /// only a scope.
    pub fn begin_layer(&mut self, blend: BlendMode, opacity: f32) {
        let group = blend != BlendMode::Normal || opacity < 1.0;
        if group {
            self.push(DrawCommand::PushGroup {
                blend,
                opacity: opacity.clamp(0.0, 1.0),
            });
        }
        self.pops.push((Vec::new(), group));
    }

    /// Closes the last layer opened (nothing when only the canvas's own scope is open).
    pub fn end_layer(&mut self) {
        if self.pops.len() > 1 {
            self.close();
        }
    }

    fn close(&mut self) {
        let Some((owed, group)) = self.pops.pop() else {
            return;
        };
        for c in owed.into_iter().rev() {
            self.push(c);
        }
        if group {
            self.push(DrawCommand::PopGroup);
        }
    }
}

/// The drawing closure of a `Canvas`.
pub type CanvasDraw = Rc<dyn Fn(&mut GraphicsContext<'_>, Size)>;

/// The primitive of `Canvas`.
#[derive(Clone)]
pub struct CanvasPrim {
    pub draw: CanvasDraw,
}

impl std::fmt::Debug for CanvasPrim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("CanvasPrim")
    }
}

/// What the canvas drew at its last layout.
#[derive(Default)]
pub struct CanvasState {
    ops: Vec<Op>,
}

/// A view that draws in its rectangle with `draw(ctx, size)`. It takes the space it is offered (10 × 10
/// points when asked its ideal size), like SwiftUI's `Canvas`.
#[allow(non_snake_case)]
pub fn Canvas(draw: impl Fn(&mut GraphicsContext<'_>, Size) + 'static) -> Element {
    Element::new(CanvasPrim { draw: Rc::new(draw) }, Vec::new())
}

impl Primitive for CanvasPrim {
    fn name(&self) -> &'static str {
        "Canvas"
    }

    fn create_state(&self) -> Box<dyn std::any::Any> {
        Box::<CanvasState>::default()
    }

    fn size_that_fits(&self, _cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        let pick = |v: Option<f32>| v.filter(|v| v.is_finite()).unwrap_or(10.0);
        Size::new(pick(p.width), pick(p.height))
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let draw = self.draw.clone();
        cx.state_and_text(|st: &mut CanvasState, text, env| {
            let mut ctx = GraphicsContext {
                ops: Vec::new(),
                pops: vec![(Vec::new(), false)],
                text,
                env,
                size: rect.size,
            };
            draw(&mut ctx, rect.size);
            // The layers left open, then the canvas's own.
            while !ctx.pops.is_empty() {
                ctx.close();
            }
            st.ops = ctx.ops;
        });
    }

    /// A drawing, as a shape or a text: a click goes to the view that holds it (a button, a gesture) or that is
    /// behind it. In a host, it stays Veka's.
    fn covers_pointer(&self) -> bool {
        true
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        let ops = cx.state::<CanvasState>().ops.clone();
        let list = cx.list();
        list.push(DrawCommand::PushTransform(Transform2D::translation(
            rect.x(),
            rect.y(),
        )));
        for op in ops {
            match op {
                Op::Command(c) => list.push(c),
                Op::Text(l, at) => l.draw(list, at),
            }
        }
        list.push(DrawCommand::PopTransform);
    }
}

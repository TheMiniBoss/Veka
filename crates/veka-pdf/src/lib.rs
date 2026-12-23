//! # Veka PDF
//!
//! Writes a [`DrawList`] as a vector PDF, for « Export as PDF » and printing (`ImageRenderer::pdf`).
//!
//! - Shapes, paths and strokes stay vectors; linear and radial gradients become PDF shadings, the other
//!   gradients their average color.
//! - Text is written as the outlines of its glyphs: sharp at any zoom, the same on every system, but not
//!   selectable.
//! - Images are embedded with their transparency, and color glyphs (emoji) as images.
//! - Transparency and blend modes of layers and groups apply to what they contain; backdrop effects (blur,
//!   glass) become their tint.
//!
//! ```
//! use veka_graphics::{DrawCommand, DrawList, Shape};
//! use veka_foundation::{Color, Rect, Size};
//!
//! let mut list = DrawList::new();
//! list.push(DrawCommand::FillShape {
//!     shape: Shape::Circle,
//!     rect: Rect::new(10.0, 10.0, 100.0, 100.0),
//!     paint: Color::Blue.into(),
//! });
//! let mut pdf = veka_pdf::Pdf::new();
//! pdf.page(Size::new(200.0, 200.0), &list);
//! let bytes = pdf.finish();
//! assert!(bytes.starts_with(b"%PDF-1.4"));
//! ```

use std::collections::HashMap;
use std::fmt::Write as _;

use swash::scale::image::Content;
use swash::scale::{Render, ScaleContext, Scaler, Source, StrikeWith};
use swash::zeno::{Command, PathData};
use veka_colora::{Ink, Paint};
use veka_foundation::{Color, Point, Rect, Size};
use veka_graphics::{
    BackdropEffect, BlendMode, DrawCommand, DrawList, FillRule, Image, LineCap, LineJoin, PathEl, Shape,
    StrokeStyle,
};

/// The size at which color glyphs are drawn into their pictures, in pixels per em.
const PICTURE_PPEM: f32 = 160.0;

/// The picture of a color glyph, and where it goes from the glyph's origin (left, and top upwards).
type Picture = Option<(Image, i32, i32)>;

/// A PDF being written: pages, then [`finish`](Self::finish).
pub struct Pdf {
    objects: Vec<Vec<u8>>,
    pages: Vec<usize>,
    /// Images already written, by id: their object.
    images: HashMap<u64, usize>,
    /// Color glyphs already drawn, by font, face and glyph (`None`: a glyph with an outline).
    pictures: HashMap<(u64, u32, u32), Picture>,
    scaler: ScaleContext,
}

impl Default for Pdf {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for Pdf {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Pdf({} pages)", self.pages.len())
    }
}

/// `1.5` written without useless digits.
fn n(v: f32) -> String {
    if !v.is_finite() {
        return "0".into();
    }
    let s = format!("{:.3}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" || s.is_empty() {
        "0".into()
    } else {
        s.to_owned()
    }
}

fn deflate(data: &[u8]) -> Vec<u8> {
    miniz_oxide::deflate::compress_to_vec_zlib(data, 6)
}

fn blend_name(b: BlendMode) -> &'static str {
    match b {
        BlendMode::Multiply => "Multiply",
        BlendMode::Screen => "Screen",
        BlendMode::Overlay => "Overlay",
        BlendMode::Darken => "Darken",
        BlendMode::Lighten => "Lighten",
        BlendMode::ColorDodge => "ColorDodge",
        BlendMode::ColorBurn => "ColorBurn",
        BlendMode::SoftLight => "SoftLight",
        BlendMode::HardLight => "HardLight",
        BlendMode::Difference => "Difference",
        BlendMode::Exclusion => "Exclusion",
        BlendMode::Hue => "Hue",
        BlendMode::Saturation => "Saturation",
        BlendMode::Color => "Color",
        BlendMode::Luminosity => "Luminosity",
        _ => "Normal",
    }
}

fn ink_color(i: &Ink) -> Color {
    match i {
        Ink::Color(c) => *c,
        Ink::Token(..) => Color::Gray,
    }
}

/// The resources a page uses, named in its content.
#[derive(Default)]
struct Resources {
    /// `(fill alpha, stroke alpha, blend)` → name.
    states: Vec<(u16, u16, &'static str)>,
    /// Shading objects.
    shadings: Vec<usize>,
    /// Image objects.
    images: Vec<usize>,
}

impl Resources {
    fn state(&mut self, alpha: f32, blend: &'static str) -> String {
        let a = (alpha.clamp(0.0, 1.0) * 1000.0).round() as u16;
        let key = (a, a, blend);
        let i = match self.states.iter().position(|s| *s == key) {
            Some(i) => i,
            None => {
                self.states.push(key);
                self.states.len() - 1
            }
        };
        format!("/G{i} gs\n")
    }
}

/// What a `q … Q` level carries that PDF does not keep by itself.
#[derive(Clone, Copy)]
struct Level {
    opacity: f32,
    blend: &'static str,
}

impl Pdf {
    pub fn new() -> Self {
        Pdf {
            // Objects 1 and 2: the catalog and the page tree, written at the end.
            objects: vec![Vec::new(), Vec::new()],
            pages: Vec::new(),
            images: HashMap::new(),
            pictures: HashMap::new(),
            scaler: ScaleContext::new(),
        }
    }

    fn add(&mut self, body: Vec<u8>) -> usize {
        self.objects.push(body);
        self.objects.len()
    }

    fn stream(&mut self, dict: &str, data: &[u8]) -> usize {
        let packed = deflate(data);
        let mut body = format!(
            "<< {dict} /Filter /FlateDecode /Length {} >>\nstream\n",
            packed.len()
        )
        .into_bytes();
        body.extend_from_slice(&packed);
        body.extend_from_slice(b"\nendstream");
        self.add(body)
    }

    /// Adds a page of `size` points with `list` drawn on it (its origin at the top left, as in Veka).
    pub fn page(&mut self, size: Size, list: &DrawList) {
        let mut res = Resources::default();
        let mut out = String::new();
        // The PDF's origin is at the bottom left: everything below is drawn in Veka's frame.
        let _ = writeln!(out, "1 0 0 -1 0 {} cm", n(size.height));
        let mut stack = vec![Level {
            opacity: 1.0,
            blend: "Normal",
        }];
        for command in &list.commands {
            let top = *stack.last().expect("the page level");
            match command {
                DrawCommand::FillShape { shape, rect, paint } => {
                    self.fill(
                        &mut out,
                        &mut res,
                        top,
                        paint,
                        *rect,
                        |o| shape_path(o, shape, rect),
                        FillRule::NonZero,
                    );
                }
                DrawCommand::StrokeShape {
                    shape,
                    rect,
                    paint,
                    width,
                } => {
                    let style = StrokeStyle {
                        width: *width,
                        ..Default::default()
                    };
                    stroke(&mut out, &mut res, top, paint, &style, |o| {
                        shape_path(o, shape, rect)
                    });
                }
                DrawCommand::FillPath { path, paint, rule } => {
                    let bounds = path_bounds(&path.elements);
                    self.fill(
                        &mut out,
                        &mut res,
                        top,
                        paint,
                        bounds,
                        |o| path_ops(o, &path.elements),
                        *rule,
                    );
                }
                DrawCommand::StrokePath { path, paint, style } => {
                    stroke(&mut out, &mut res, top, paint, style, |o| {
                        path_ops(o, &path.elements)
                    });
                }
                DrawCommand::Glyphs(run) => self.glyphs(&mut out, &mut res, top, list, run),
                DrawCommand::Image {
                    image,
                    rect,
                    source,
                    opacity,
                    tint,
                    ..
                } => {
                    if image.external || image.pixels.len() < (image.width * image.height * 4) as usize {
                        continue;
                    }
                    let alpha = top.opacity * opacity * tint.a;
                    self.draw_image(&mut out, &mut res, image, rect, source, alpha, top.blend);
                }
                DrawCommand::PushClip { shape, rect } => {
                    out.push_str("q\n");
                    shape_path(&mut out, shape, rect);
                    out.push_str("W n\n");
                    stack.push(top);
                }
                DrawCommand::PushTransform(t) => {
                    let _ = writeln!(
                        out,
                        "q\n{} {} {} {} {} {} cm",
                        n(t.a),
                        n(t.b),
                        n(t.c),
                        n(t.d),
                        n(t.tx),
                        n(t.ty)
                    );
                    stack.push(top);
                }
                DrawCommand::PushLayer { opacity } => {
                    out.push_str("q\n");
                    stack.push(Level {
                        opacity: top.opacity * opacity,
                        ..top
                    });
                }
                DrawCommand::PushGroup { blend, opacity } => {
                    out.push_str("q\n");
                    stack.push(Level {
                        opacity: top.opacity * opacity,
                        blend: blend_name(*blend),
                    });
                }
                // No shaders in a PDF: the view is drawn without the effect.
                DrawCommand::PushShader { .. } => {
                    out.push_str("q\n");
                    stack.push(top);
                }
                DrawCommand::PopClip
                | DrawCommand::PopTransform
                | DrawCommand::PopLayer
                | DrawCommand::PopGroup => {
                    if stack.len() > 1 {
                        stack.pop();
                        out.push_str("Q\n");
                    }
                }
                DrawCommand::Backdrop { shape, rect, effect } => {
                    // What is behind can't be read in a PDF: the effect's tint stands for it.
                    let tint = match effect {
                        BackdropEffect::Blur(b) => {
                            Some(b.tint.with_alpha(b.tint.a * b.tint_amount.max(0.35)))
                        }
                        _ => None,
                    };
                    if let Some(tint) = tint {
                        let paint = Paint::Solid(tint);
                        self.fill(
                            &mut out,
                            &mut res,
                            top,
                            &paint,
                            *rect,
                            |o| shape_path(o, shape, rect),
                            FillRule::NonZero,
                        );
                    }
                }
            }
        }
        // Unbalanced pushes are closed.
        for _ in 1..stack.len() {
            out.push_str("Q\n");
        }
        let content = self.stream("", out.as_bytes());
        let mut r = String::from("<< /ExtGState <<");
        for (i, (fa, sa, bm)) in res.states.iter().enumerate() {
            let _ = write!(
                r,
                " /G{i} << /ca {} /CA {} /BM /{bm} >>",
                n(*fa as f32 / 1000.0),
                n(*sa as f32 / 1000.0)
            );
        }
        r.push_str(" >> /Shading <<");
        for (i, o) in res.shadings.iter().enumerate() {
            let _ = write!(r, " /S{i} {o} 0 R");
        }
        r.push_str(" >> /XObject <<");
        for (i, o) in res.images.iter().enumerate() {
            let _ = write!(r, " /I{i} {o} 0 R");
        }
        r.push_str(" >> >>");
        let page = self.add(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Resources {r} /Contents {content} 0 R >>",
                n(size.width),
                n(size.height)
            )
            .into_bytes(),
        );
        self.pages.push(page);
    }

    /// Fills the path `path` writes with `paint`; a gradient is laid out in `bounds`.
    #[allow(clippy::too_many_arguments)]
    fn fill(
        &mut self,
        out: &mut String,
        res: &mut Resources,
        top: Level,
        paint: &Paint,
        bounds: Rect,
        path: impl Fn(&mut String),
        rule: FillRule,
    ) {
        let even_odd = rule == FillRule::EvenOdd;
        let shading = match paint {
            Paint::Linear(g) if g.gradient.stops.len() >= 2 => {
                let p = |u: veka_colora::UnitPoint| {
                    (
                        bounds.x() + u.x * bounds.width(),
                        bounds.y() + u.y * bounds.height(),
                    )
                };
                let (a, b) = (p(g.start), p(g.end));
                let coords = format!("[{} {} {} {}]", n(a.0), n(a.1), n(b.0), n(b.1));
                Some(self.shading(2, &coords, &g.gradient.stops))
            }
            Paint::Radial(g) if g.gradient.stops.len() >= 2 => {
                let (cx, cy) = (
                    bounds.x() + g.center.x * bounds.width(),
                    bounds.y() + g.center.y * bounds.height(),
                );
                let coords = format!(
                    "[{} {} {} {} {} {}]",
                    n(cx),
                    n(cy),
                    n(g.start_radius.max(0.0)),
                    n(cx),
                    n(cy),
                    n(g.end_radius.max(0.0))
                );
                Some(self.shading(3, &coords, &g.gradient.stops))
            }
            _ => None,
        };
        out.push_str("q\n");
        match shading {
            Some((obj, alpha)) => {
                res.shadings.push(obj);
                out.push_str(&res.state(top.opacity * alpha, top.blend));
                path(out);
                out.push_str(if even_odd { "W* n\n" } else { "W n\n" });
                let _ = writeln!(out, "/S{} sh", res.shadings.len() - 1);
            }
            None => {
                let c = paint.average();
                out.push_str(&res.state(top.opacity * c.a, top.blend));
                let _ = writeln!(out, "{} {} {} rg", n(c.r), n(c.g), n(c.b));
                path(out);
                out.push_str(if even_odd { "f*\n" } else { "f\n" });
            }
        }
        out.push_str("Q\n");
    }

    /// An axial (2) or radial (3) shading over `stops`, and the average alpha of its colors.
    fn shading(&mut self, kind: u8, coords: &str, stops: &[veka_colora::Stop]) -> (usize, f32) {
        let mut stops: Vec<(f32, Color)> = stops
            .iter()
            .map(|s| (s.location.clamp(0.0, 1.0), ink_color(&s.ink)))
            .collect();
        stops.sort_by(|a, b| a.0.total_cmp(&b.0));
        let alpha = stops.iter().map(|s| s.1.a).sum::<f32>() / stops.len() as f32;
        let rgb = |c: Color| format!("[{} {} {}]", n(c.r), n(c.g), n(c.b));
        let mut functions = Vec::new();
        for w in stops.windows(2) {
            functions.push(format!(
                "<< /FunctionType 2 /Domain [0 1] /C0 {} /C1 {} /N 1 >>",
                rgb(w[0].1),
                rgb(w[1].1)
            ));
        }
        let (first, last) = (stops[0], stops[stops.len() - 1]);
        let function = if functions.len() == 1 {
            functions.remove(0)
        } else {
            let bounds: Vec<String> = stops[1..stops.len() - 1].iter().map(|s| n(s.0)).collect();
            let encode: Vec<&str> = functions.iter().map(|_| "0 1").collect();
            format!(
                "<< /FunctionType 3 /Domain [{} {}] /Functions [{}] /Bounds [{}] /Encode [{}] >>",
                n(first.0),
                n(last.0),
                functions.join(" "),
                bounds.join(" "),
                encode.join(" ")
            )
        };
        let obj = self.add(
            format!(
                "<< /ShadingType {kind} /ColorSpace /DeviceRGB /Coords {coords} /Domain [{} {}] /Function {function} /Extend [true true] >>",
                n(first.0),
                n(last.0)
            )
            .into_bytes(),
        );
        (obj, alpha)
    }

    /// Draws the part `source` of `image` (from 0 to 1) in `rect`.
    #[allow(clippy::too_many_arguments)]
    fn draw_image(
        &mut self,
        out: &mut String,
        res: &mut Resources,
        image: &Image,
        rect: &Rect,
        source: &Rect,
        alpha: f32,
        blend: &'static str,
    ) {
        let obj = self.image(image);
        let i = match res.images.iter().position(|o| *o == obj) {
            Some(i) => i,
            None => {
                res.images.push(obj);
                res.images.len() - 1
            }
        };
        out.push_str("q\n");
        out.push_str(&res.state(alpha, blend));
        // Only `source` of the image shows in `rect`.
        let _ = writeln!(
            out,
            "{} {} {} {} re W n",
            n(rect.x()),
            n(rect.y()),
            n(rect.width()),
            n(rect.height())
        );
        let (sw, sh) = (source.width().max(1e-6), source.height().max(1e-6));
        let (w, h) = (rect.width() / sw, rect.height() / sh);
        let (x, y) = (rect.x() - source.x() * w, rect.y() - source.y() * h);
        // The image's unit square, its first row at the top.
        let _ = writeln!(out, "{} 0 0 {} {} {} cm /I{i} Do\nQ", n(w), n(-h), n(x), n(y + h));
    }

    fn glyphs(
        &mut self,
        out: &mut String,
        res: &mut Resources,
        top: Level,
        list: &DrawList,
        run: &veka_graphics::GlyphRun,
    ) {
        let Some(font) = list.fonts.get(run.font.0 as usize) else {
            return;
        };
        let data = (*font.data).as_ref();
        let Some(font_ref) = swash::FontRef::from_index(data, font.index as usize) else {
            return;
        };
        let glyphs = list
            .glyphs
            .get(run.glyphs.start as usize..run.glyphs.end as usize)
            .unwrap_or(&[]);
        // Color glyphs have no outline to fill in one color: they are embedded as pictures.
        let mut painter = self
            .scaler
            .builder(font_ref)
            .size(PICTURE_PPEM)
            .hint(false)
            .normalized_coords(&font.coords[..])
            .build();
        let pictures: Vec<Picture> = glyphs
            .iter()
            .map(|g| {
                self.pictures
                    .entry((font.key, font.index, g.id))
                    .or_insert_with(|| picture(&mut painter, g.id))
                    .clone()
            })
            .collect();
        let mut scaler = self
            .scaler
            .builder(font_ref)
            .size(run.size)
            .hint(false)
            .normalized_coords(&font.coords[..])
            .build();
        let c = run.paint.average();
        let mut path = String::new();
        let mut last = (0.0, 0.0);
        for (g, _) in glyphs.iter().zip(&pictures).filter(|(_, p)| p.is_none()) {
            let Some(outline) = scaler.scale_outline(g.id as u16) else {
                continue;
            };
            // Outlines are y-up from the baseline: flipped into Veka's frame at the glyph's place.
            let at = |p: swash::zeno::Vector| (g.x + p.x, g.y - p.y);
            for cmd in outline.path().commands() {
                match cmd {
                    Command::MoveTo(p) => {
                        let (x, y) = at(p);
                        let _ = writeln!(path, "{} {} m", n(x), n(y));
                        last = (x, y);
                    }
                    Command::LineTo(p) => {
                        let (x, y) = at(p);
                        let _ = writeln!(path, "{} {} l", n(x), n(y));
                        last = (x, y);
                    }
                    Command::QuadTo(c1, p) => {
                        // Raised to a cubic curve, exactly.
                        let (cx, cy) = at(c1);
                        let (x, y) = at(p);
                        let (ax, ay) = (
                            last.0 + (cx - last.0) * 2.0 / 3.0,
                            last.1 + (cy - last.1) * 2.0 / 3.0,
                        );
                        let (bx, by) = (x + (cx - x) * 2.0 / 3.0, y + (cy - y) * 2.0 / 3.0);
                        let _ = writeln!(
                            path,
                            "{} {} {} {} {} {} c",
                            n(ax),
                            n(ay),
                            n(bx),
                            n(by),
                            n(x),
                            n(y)
                        );
                        last = (x, y);
                    }
                    Command::CurveTo(c1, c2, p) => {
                        let (ax, ay) = at(c1);
                        let (bx, by) = at(c2);
                        let (x, y) = at(p);
                        let _ = writeln!(
                            path,
                            "{} {} {} {} {} {} c",
                            n(ax),
                            n(ay),
                            n(bx),
                            n(by),
                            n(x),
                            n(y)
                        );
                        last = (x, y);
                    }
                    Command::Close => path.push_str("h\n"),
                }
            }
        }
        if !path.is_empty() {
            out.push_str("q\n");
            out.push_str(&res.state(top.opacity * c.a, top.blend));
            let _ = writeln!(out, "{} {} {} rg", n(c.r), n(c.g), n(c.b));
            out.push_str(&path);
            out.push_str("f\nQ\n");
        }
        let k = run.size / PICTURE_PPEM;
        for (g, picture) in glyphs.iter().zip(&pictures) {
            let Some((image, left, up)) = picture else {
                continue;
            };
            let rect = Rect::new(
                g.x + *left as f32 * k,
                g.y - *up as f32 * k,
                image.width as f32 * k,
                image.height as f32 * k,
            );
            let whole = Rect::new(0.0, 0.0, 1.0, 1.0);
            self.draw_image(out, res, image, &rect, &whole, top.opacity * c.a, top.blend);
        }
    }

    /// The image object of `image` (with its transparency as a soft mask), written once.
    fn image(&mut self, image: &veka_graphics::Image) -> usize {
        if let Some(o) = self.images.get(&image.id) {
            return *o;
        }
        let count = (image.width * image.height) as usize;
        let mut rgb = Vec::with_capacity(count * 3);
        let mut alpha = Vec::with_capacity(count);
        for px in image.pixels.chunks_exact(4).take(count) {
            rgb.extend_from_slice(&px[..3]);
            alpha.push(px[3]);
        }
        let dims = format!(
            "/Width {} /Height {} /BitsPerComponent 8",
            image.width, image.height
        );
        let smask = if alpha.iter().any(|a| *a != 255) {
            let m = self.stream(
                &format!("/Type /XObject /Subtype /Image {dims} /ColorSpace /DeviceGray"),
                &alpha,
            );
            format!(" /SMask {m} 0 R")
        } else {
            String::new()
        };
        let obj = self.stream(
            &format!("/Type /XObject /Subtype /Image {dims} /ColorSpace /DeviceRGB{smask}"),
            &rgb,
        );
        self.images.insert(image.id, obj);
        obj
    }

    /// The PDF's bytes.
    pub fn finish(mut self) -> Vec<u8> {
        let kids: Vec<String> = self.pages.iter().map(|p| format!("{p} 0 R")).collect();
        self.objects[0] = b"<< /Type /Catalog /Pages 2 0 R >>".to_vec();
        self.objects[1] = format!(
            "<< /Type /Pages /Kids [{}] /Count {} >>",
            kids.join(" "),
            kids.len()
        )
        .into_bytes();
        let mut out = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
        let mut offsets = Vec::with_capacity(self.objects.len());
        for (i, body) in self.objects.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
            out.extend_from_slice(body);
            out.extend_from_slice(b"\nendobj\n");
        }
        let xref = out.len();
        let mut table = format!("xref\n0 {}\n0000000000 65535 f \n", self.objects.len() + 1);
        for o in offsets {
            let _ = writeln!(table, "{o:010} 00000 n ");
        }
        let _ = write!(
            table,
            "trailer\n<< /Size {} /Root 1 0 R /Producer (Veka) >>\nstartxref\n{xref}\n%%EOF\n",
            self.objects.len() + 1
        );
        out.extend_from_slice(table.as_bytes());
        out
    }
}

/// Writes the outline of `shape` placed in `rect`.
/// The colors of an emoji, as a picture (`None` for a glyph drawn from its outline).
fn picture(scaler: &mut Scaler, glyph: u32) -> Picture {
    let sources = [Source::ColorOutline(0), Source::ColorBitmap(StrikeWith::BestFit)];
    let mut image = Render::new(&sources).render(scaler, glyph as u16)?;
    if image.content != Content::Color {
        return None;
    }
    // Layers of outlines come out premultiplied, bitmaps do not: an image holds straight alpha.
    if matches!(image.source, Source::ColorOutline(_)) {
        for p in image.data.chunks_exact_mut(4) {
            let a = u32::from(p[3]).max(1);
            for c in &mut p[..3] {
                *c = (u32::from(*c) * 255 / a).min(255) as u8;
            }
        }
    }
    let place = image.placement;
    let picture = Image::from_rgba(place.width, place.height, image.data).ok()?;
    Some((picture, place.left, place.top))
}

fn shape_path(out: &mut String, shape: &Shape, rect: &Rect) {
    let (x, y, w, h) = (rect.x(), rect.y(), rect.width(), rect.height());
    match shape {
        Shape::Rectangle => {
            let _ = writeln!(out, "{} {} {} {} re", n(x), n(y), n(w), n(h));
        }
        Shape::RoundedRectangle(r) => {
            rounded(
                out,
                x,
                y,
                w,
                h,
                [r.top_left, r.top_right, r.bottom_right, r.bottom_left],
            );
        }
        Shape::Capsule => {
            let r = w.min(h) / 2.0;
            rounded(out, x, y, w, h, [r; 4]);
        }
        Shape::Circle => {
            let d = w.min(h);
            ellipse(out, x + (w - d) / 2.0, y + (h - d) / 2.0, d, d);
        }
        Shape::Ellipse => ellipse(out, x, y, w, h),
    }
}

/// The share of a radius where a cubic curve's control points go, for a quarter of a circle.
const K: f32 = 0.552_284_8;

fn rounded(out: &mut String, x: f32, y: f32, w: f32, h: f32, radii: [f32; 4]) {
    let max = w.min(h) / 2.0;
    let [tl, tr, br, bl] = radii.map(|r| r.clamp(0.0, max));
    let (x1, y1) = (x + w, y + h);
    let mut p = |s: String| out.push_str(&s);
    p(format!("{} {} m\n", n(x + tl), n(y)));
    p(format!("{} {} l\n", n(x1 - tr), n(y)));
    p(format!(
        "{} {} {} {} {} {} c\n",
        n(x1 - tr + tr * K),
        n(y),
        n(x1),
        n(y + tr - tr * K),
        n(x1),
        n(y + tr)
    ));
    p(format!("{} {} l\n", n(x1), n(y1 - br)));
    p(format!(
        "{} {} {} {} {} {} c\n",
        n(x1),
        n(y1 - br + br * K),
        n(x1 - br + br * K),
        n(y1),
        n(x1 - br),
        n(y1)
    ));
    p(format!("{} {} l\n", n(x + bl), n(y1)));
    p(format!(
        "{} {} {} {} {} {} c\n",
        n(x + bl - bl * K),
        n(y1),
        n(x),
        n(y1 - bl + bl * K),
        n(x),
        n(y1 - bl)
    ));
    p(format!("{} {} l\n", n(x), n(y + tl)));
    p(format!(
        "{} {} {} {} {} {} c\nh\n",
        n(x),
        n(y + tl - tl * K),
        n(x + tl - tl * K),
        n(y),
        n(x + tl),
        n(y)
    ));
}

fn ellipse(out: &mut String, x: f32, y: f32, w: f32, h: f32) {
    let (rx, ry) = (w / 2.0, h / 2.0);
    let (cx, cy) = (x + rx, y + ry);
    let (kx, ky) = (rx * K, ry * K);
    let _ = writeln!(out, "{} {} m", n(cx + rx), n(cy));
    let _ = writeln!(
        out,
        "{} {} {} {} {} {} c",
        n(cx + rx),
        n(cy + ky),
        n(cx + kx),
        n(cy + ry),
        n(cx),
        n(cy + ry)
    );
    let _ = writeln!(
        out,
        "{} {} {} {} {} {} c",
        n(cx - kx),
        n(cy + ry),
        n(cx - rx),
        n(cy + ky),
        n(cx - rx),
        n(cy)
    );
    let _ = writeln!(
        out,
        "{} {} {} {} {} {} c",
        n(cx - rx),
        n(cy - ky),
        n(cx - kx),
        n(cy - ry),
        n(cx),
        n(cy - ry)
    );
    let _ = writeln!(
        out,
        "{} {} {} {} {} {} c\nh",
        n(cx + kx),
        n(cy - ry),
        n(cx + rx),
        n(cy - ky),
        n(cx + rx),
        n(cy)
    );
}

fn path_ops(out: &mut String, elements: &[PathEl]) {
    let mut last = Point::new(0.0, 0.0);
    for e in elements {
        match *e {
            PathEl::MoveTo(p) => {
                let _ = writeln!(out, "{} {} m", n(p.x), n(p.y));
                last = p;
            }
            PathEl::LineTo(p) => {
                let _ = writeln!(out, "{} {} l", n(p.x), n(p.y));
                last = p;
            }
            PathEl::QuadTo(c, p) => {
                // Raised to a cubic curve, exactly.
                let c1 = Point::new(
                    last.x + (c.x - last.x) * 2.0 / 3.0,
                    last.y + (c.y - last.y) * 2.0 / 3.0,
                );
                let c2 = Point::new(p.x + (c.x - p.x) * 2.0 / 3.0, p.y + (c.y - p.y) * 2.0 / 3.0);
                let _ = writeln!(
                    out,
                    "{} {} {} {} {} {} c",
                    n(c1.x),
                    n(c1.y),
                    n(c2.x),
                    n(c2.y),
                    n(p.x),
                    n(p.y)
                );
                last = p;
            }
            PathEl::CubicTo(a, b, p) => {
                let _ = writeln!(
                    out,
                    "{} {} {} {} {} {} c",
                    n(a.x),
                    n(a.y),
                    n(b.x),
                    n(b.y),
                    n(p.x),
                    n(p.y)
                );
                last = p;
            }
            PathEl::Close => out.push_str("h\n"),
        }
    }
}

fn path_bounds(elements: &[PathEl]) -> Rect {
    let mut min = Point::new(f32::MAX, f32::MAX);
    let mut max = Point::new(f32::MIN, f32::MIN);
    let mut add = |p: Point| {
        min = Point::new(min.x.min(p.x), min.y.min(p.y));
        max = Point::new(max.x.max(p.x), max.y.max(p.y));
    };
    for e in elements {
        match *e {
            PathEl::MoveTo(p) | PathEl::LineTo(p) => add(p),
            PathEl::QuadTo(a, p) => {
                add(a);
                add(p);
            }
            PathEl::CubicTo(a, b, p) => {
                add(a);
                add(b);
                add(p);
            }
            PathEl::Close => {}
        }
    }
    if min.x > max.x {
        return Rect::new(0.0, 0.0, 0.0, 0.0);
    }
    Rect::new(min.x, min.y, max.x - min.x, max.y - min.y)
}

fn stroke(
    out: &mut String,
    res: &mut Resources,
    top: Level,
    paint: &Paint,
    style: &StrokeStyle,
    path: impl Fn(&mut String),
) {
    let c = paint.average();
    out.push_str("q\n");
    out.push_str(&res.state(top.opacity * c.a, top.blend));
    let cap = match style.cap {
        LineCap::Butt => 0,
        LineCap::Round => 1,
        LineCap::Square => 2,
    };
    let join = match style.join {
        LineJoin::Miter => 0,
        LineJoin::Round => 1,
        LineJoin::Bevel => 2,
    };
    let _ = writeln!(
        out,
        "{} {} {} RG {} w {cap} J {join} j {} M",
        n(c.r),
        n(c.g),
        n(c.b),
        n(style.width),
        n(style.miter_limit.max(1.0))
    );
    if !style.dash.is_empty() {
        let dash: Vec<String> = style.dash.iter().map(|d| n(*d)).collect();
        let _ = writeln!(out, "[{}] {} d", dash.join(" "), n(style.dash_phase));
    }
    path(out);
    out.push_str("S\nQ\n");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use veka_colora::LinearGradient;

    fn text(bytes: &[u8]) -> String {
        String::from_utf8_lossy(bytes).into_owned()
    }

    /// The decompressed streams of a PDF.
    fn streams(pdf: &[u8]) -> Vec<Vec<u8>> {
        let find = |from: usize, mark: &[u8]| {
            pdf[from..]
                .windows(mark.len())
                .position(|w| w == mark)
                .map(|i| from + i)
        };
        let mut out = Vec::new();
        let mut at = 0;
        while let Some(start) = find(at, b">>\nstream\n") {
            let start = start + b">>\nstream\n".len();
            let Some(end) = find(start, b"\nendstream") else {
                break;
            };
            out.extend(miniz_oxide::inflate::decompress_to_vec_zlib(&pdf[start..end]).ok());
            at = end;
        }
        out
    }

    #[test]
    fn a_page_with_shapes_is_a_valid_pdf() {
        let mut list = DrawList::new();
        list.push(DrawCommand::FillShape {
            shape: Shape::RoundedRectangle(veka_graphics::CornerRadii::all(8.0)),
            rect: Rect::new(10.0, 10.0, 100.0, 50.0),
            paint: Color::Blue.with_alpha(0.5).into(),
        });
        list.push(DrawCommand::FillShape {
            shape: Shape::Rectangle,
            rect: Rect::new(0.0, 80.0, 200.0, 40.0),
            paint: Paint::Linear(LinearGradient::new([Color::Red, Color::Yellow, Color::Green])),
        });
        list.push(DrawCommand::PushTransform(
            veka_foundation::Transform2D::translation(5.0, 5.0),
        ));
        list.push(DrawCommand::StrokeShape {
            shape: Shape::Circle,
            rect: Rect::new(0.0, 0.0, 30.0, 30.0),
            paint: Color::Black.into(),
            width: 2.0,
        });
        list.push(DrawCommand::PopTransform);
        let mut pdf = Pdf::new();
        pdf.page(Size::new(200.0, 150.0), &list);
        pdf.page(Size::new(200.0, 150.0), &DrawList::new());
        let bytes = pdf.finish();
        let t = text(&bytes);
        assert!(t.starts_with("%PDF-1.4"));
        assert!(t.contains("/Count 2"));
        assert!(t.contains("/ShadingType 2"));
        assert!(t.contains("/FunctionType 3"));
        assert!(t.contains("/ca 0.5"));
        assert!(t.trim_end().ends_with("%%EOF"));
        // Every offset of the table points at its object.
        let xref = t.rfind("xref\n").unwrap();
        for (i, line) in t[xref..]
            .lines()
            .skip(3)
            .take_while(|l| l.ends_with(" n "))
            .enumerate()
        {
            let off: usize = line[..10].parse().unwrap();
            assert!(
                t[off..].starts_with(&format!("{} 0 obj", i + 1)),
                "object {}",
                i + 1
            );
        }
    }

    #[test]
    fn images_are_embedded_once_with_their_alpha() {
        let image = veka_graphics::Image {
            id: 7,
            width: 2,
            height: 1,
            pixels: Arc::from(vec![255u8, 0, 0, 255, 0, 0, 255, 128]),
            external: false,
        };
        let mut list = DrawList::new();
        for x in [0.0, 50.0] {
            list.image(
                &image,
                Rect::new(x, 0.0, 40.0, 20.0),
                Rect::new(0.0, 0.0, 1.0, 1.0),
                1.0,
            );
        }
        let mut pdf = Pdf::new();
        pdf.page(Size::new(100.0, 20.0), &list);
        let t = text(&pdf.finish());
        assert_eq!(t.matches("/ColorSpace /DeviceRGB /SMask").count(), 1);
        assert_eq!(t.matches("/ColorSpace /DeviceGray").count(), 1);
    }

    /// An emoji of a color font has no outline to fill: it is embedded as a picture.
    #[test]
    fn color_emoji_are_embedded_as_pictures() {
        // Noto (Linux), Apple and Segoe: whichever the system running the test has.
        let Some(data) = [
            "/usr/share/fonts/truetype/noto/NotoColorEmoji.ttf",
            "/System/Library/Fonts/Apple Color Emoji.ttc",
            "C:\\Windows\\Fonts\\seguiemj.ttf",
        ]
        .iter()
        .find_map(|path| std::fs::read(path).ok()) else {
            return;
        };
        let id = swash::FontRef::from_index(&data, 0).unwrap().charmap().map('😀');
        let mut list = DrawList::new();
        let font = list.font(veka_graphics::FontRef {
            key: 1,
            data: Arc::new(data),
            index: 0,
            coords: Default::default(),
        });
        let glyph = |x| veka_graphics::Glyph {
            id: id.into(),
            x,
            y: 40.0,
        };
        list.glyphs(
            font,
            32.0,
            veka_foundation::Point::new(0.0, 0.0),
            [glyph(0.0), glyph(40.0)],
            Color::Black,
        );
        let mut pdf = Pdf::new();
        pdf.page(Size::new(100.0, 60.0), &list);
        let bytes = pdf.finish();
        // One picture for the two faces (its colors and their mask), drawn twice.
        assert_eq!(text(&bytes).matches("/Subtype /Image").count(), 2);
        let drawn: usize = streams(&bytes)
            .iter()
            .map(|s| text(s).matches(" Do\n").count())
            .sum();
        assert_eq!(drawn, 2);
    }

    #[test]
    fn numbers_are_short() {
        assert_eq!(n(1.5), "1.5");
        assert_eq!(n(2.0), "2");
        assert_eq!(n(-0.0001), "0");
        assert_eq!(n(f32::NAN), "0");
    }
}

//! Canvas in C: `veka_canvas(draw, user)` calls `draw(ctx, width, height, user)` each time the view is
//! laid out, and `draw` paints with `veka_canvas_fill`, `veka_canvas_stroke`, `veka_canvas_text`…
//!
//! A `VekaPath*` belongs to the C: build it with `veka_path_new` (or a shape constructor), lend it to
//! the drawing calls as often as needed, and free it with `veka_path_free`. A `VekaCanvasCtx*` is only
//! valid during the `draw` call it is given to.

use std::ffi::{c_char, c_void};
use std::sync::Arc;

use veka_charts::{AreaMark, Chart, LineMark, Mark, RuleMarkY, Value};
use veka_foundation::{Point, Rect};
use veka_ui::views::{Canvas, GraphicsContext, ImageFilter};
use veka_ui::{BlendMode, FillRule, LineCap, LineJoin, Path, StrokeStyle};

use crate::colora::take_paint;
use crate::host::{VekaFilter, VekaTexture};
use crate::value::VekaColor;
use crate::{VekaElement, boxed, guard, string};

/// The drawing context of a canvas, given to its `draw` function. Opaque.
pub struct VekaCanvasCtx {
    _private: u8,
}

/// A path: lines, curves and shapes, drawn by `veka_canvas_fill` and `veka_canvas_stroke`. Opaque.
pub struct VekaPath {
    path: Arc<Path>,
}

/// Draws a canvas of `width` × `height` points (coordinates from its top left corner).
pub type VekaCanvasFn =
    Option<unsafe extern "C" fn(ctx: *mut VekaCanvasCtx, width: f32, height: f32, user: *mut c_void)>;

/// Which points a fill covers.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaFillRule {
    /// Inside if the path winds around it (the default).
    NonZero,
    /// Inside if a ray from it crosses the path an odd number of times: holes of any direction.
    EvenOdd,
}

/// The ends of an open stroke.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaLineCap {
    Butt,
    Round,
    Square,
}

/// The corners of a stroke.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaLineJoin {
    Miter,
    Round,
    Bevel,
}

/// How a path is stroked. `veka_stroke_style(width)` gives the defaults (butt ends, miter corners, no
/// dashes). `dash` (lengths on, off, on…) is read during the call only; NULL or `dash_count` 0 for a
/// solid line.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaStrokeStyle {
    pub width: f32,
    pub cap: VekaLineCap,
    pub join: VekaLineJoin,
    pub miter_limit: f32,
    pub dash: *const f32,
    pub dash_count: usize,
    pub dash_phase: f32,
}

/// A solid stroke `width` points wide, with butt ends and miter corners.
#[unsafe(no_mangle)]
pub extern "C" fn veka_stroke_style(width: f32) -> VekaStrokeStyle {
    VekaStrokeStyle {
        width,
        cap: VekaLineCap::Butt,
        join: VekaLineJoin::Miter,
        miter_limit: 4.0,
        dash: std::ptr::null(),
        dash_count: 0,
        dash_phase: 0.0,
    }
}

unsafe fn stroke_style(s: *const VekaStrokeStyle) -> StrokeStyle {
    // SAFETY: NULL or a valid style (contract of the API).
    let Some(s) = (unsafe { s.as_ref() }) else {
        return StrokeStyle::new(1.0);
    };
    let mut style = StrokeStyle::new(s.width);
    style.cap = match s.cap {
        VekaLineCap::Butt => LineCap::Butt,
        VekaLineCap::Round => LineCap::Round,
        VekaLineCap::Square => LineCap::Square,
    };
    style.join = match s.join {
        VekaLineJoin::Miter => LineJoin::Miter,
        VekaLineJoin::Round => LineJoin::Round,
        VekaLineJoin::Bevel => LineJoin::Bevel,
    };
    style.miter_limit = s.miter_limit;
    if !s.dash.is_null() && s.dash_count > 0 {
        // SAFETY: `dash_count` lengths (contract of the API).
        style.dash = unsafe { std::slice::from_raw_parts(s.dash, s.dash_count) }.to_vec();
    }
    style.dash_phase = s.dash_phase;
    style
}

fn rule(r: VekaFillRule) -> FillRule {
    match r {
        VekaFillRule::NonZero => FillRule::NonZero,
        VekaFillRule::EvenOdd => FillRule::EvenOdd,
    }
}

// --- Paths ---------------------------------------------------------------------------------------

fn path_boxed(path: Path) -> *mut VekaPath {
    Box::into_raw(Box::new(VekaPath { path: Arc::new(path) }))
}

/// Changes a path the C owns (a drawn path keeps the shape it had then).
unsafe fn edit(path: *mut VekaPath, f: impl FnOnce(&mut Path)) {
    // SAFETY: NULL or a path of `veka_path_new` not freed (contract of the API).
    if let Some(p) = unsafe { path.as_mut() } {
        f(Arc::make_mut(&mut p.path));
    } else {
        crate::set_error("NULL path");
    }
}

/// An empty path, to build with `veka_path_move_to`, `veka_path_line_to`… Free it with `veka_path_free`.
#[unsafe(no_mangle)]
pub extern "C" fn veka_path_new() -> *mut VekaPath {
    path_boxed(Path::new())
}

/// Starts a new figure at (`x`, `y`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_path_move_to(path: *mut VekaPath, x: f32, y: f32) {
    // SAFETY: contract of the API.
    unsafe {
        edit(path, |p| {
            p.move_to(Point::new(x, y));
        })
    }
}

/// A straight line to (`x`, `y`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_path_line_to(path: *mut VekaPath, x: f32, y: f32) {
    // SAFETY: contract of the API.
    unsafe {
        edit(path, |p| {
            p.line_to(Point::new(x, y));
        })
    }
}

/// A quadratic curve to (`x`, `y`), pulled towards (`cx`, `cy`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_path_quad_to(path: *mut VekaPath, cx: f32, cy: f32, x: f32, y: f32) {
    // SAFETY: contract of the API.
    unsafe {
        edit(path, |p| {
            p.quad_to(Point::new(cx, cy), Point::new(x, y));
        })
    }
}

/// A cubic curve to (`x`, `y`), with the controls (`c1x`, `c1y`) and (`c2x`, `c2y`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_path_cubic_to(
    path: *mut VekaPath,
    c1x: f32,
    c1y: f32,
    c2x: f32,
    c2y: f32,
    x: f32,
    y: f32,
) {
    // SAFETY: contract of the API.
    unsafe {
        edit(path, |p| {
            p.cubic_to(Point::new(c1x, c1y), Point::new(c2x, c2y), Point::new(x, y));
        })
    }
}

/// An arc of the circle of center (`x`, `y`), from `start` to `end` degrees (0 to the right, clockwise
/// on screen), joined by a line to where the path was.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_path_arc(
    path: *mut VekaPath,
    x: f32,
    y: f32,
    radius: f32,
    start: f32,
    end: f32,
) {
    // SAFETY: contract of the API.
    unsafe {
        edit(path, |p| {
            p.arc(Point::new(x, y), radius, start.to_radians(), end.to_radians());
        })
    }
}

/// Closes the current figure with a line to its start.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_path_close(path: *mut VekaPath) {
    // SAFETY: contract of the API.
    unsafe {
        edit(path, |p| {
            p.close();
        })
    }
}

/// Adds the figures of `other` (not freed) to `path`: holes with `VEKA_FILL_RULE_EVEN_ODD`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_path_append(path: *mut VekaPath, other: *const VekaPath) {
    // SAFETY: contract of the API.
    let Some(o) = (unsafe { other.as_ref() }) else {
        crate::set_error("NULL path");
        return;
    };
    let els = o.path.elements.clone();
    // SAFETY: contract of the API.
    unsafe { edit(path, |p| p.elements.extend(els)) }
}

/// A rectangle.
#[unsafe(no_mangle)]
pub extern "C" fn veka_path_rect(x: f32, y: f32, width: f32, height: f32) -> *mut VekaPath {
    path_boxed(Path::rect(Rect::new(x, y, width, height)))
}

/// A rectangle with round corners of `radius`.
#[unsafe(no_mangle)]
pub extern "C" fn veka_path_rounded_rect(
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    radius: f32,
) -> *mut VekaPath {
    path_boxed(Path::rounded_rect(Rect::new(x, y, width, height), radius))
}

/// The ellipse inside a rectangle.
#[unsafe(no_mangle)]
pub extern "C" fn veka_path_ellipse(x: f32, y: f32, width: f32, height: f32) -> *mut VekaPath {
    path_boxed(Path::ellipse(Rect::new(x, y, width, height)))
}

/// A circle of center (`x`, `y`).
#[unsafe(no_mangle)]
pub extern "C" fn veka_path_circle(x: f32, y: f32, radius: f32) -> *mut VekaPath {
    path_boxed(Path::circle(Point::new(x, y), radius))
}

/// Frees a path (NULL does nothing). What was drawn with it stays.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_path_free(path: *mut VekaPath) {
    if !path.is_null() {
        // SAFETY: a path of `veka_path_new` not yet freed (contract of the API).
        drop(unsafe { Box::from_raw(path) });
    }
}

// --- The canvas ----------------------------------------------------------------------------------

/// A view that draws with `draw(ctx, width, height, user)` each time it is laid out (its size changed,
/// a state changed). It takes the space it is offered. `user` must stay valid while the view exists.
#[unsafe(no_mangle)]
pub extern "C" fn veka_canvas(draw: VekaCanvasFn, user: *mut c_void) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        let draw = draw.ok_or("veka_canvas: NULL function")?;
        let user = user as usize;
        Ok(boxed(Canvas(move |g, size| {
            let ctx = g as *mut GraphicsContext<'_> as *mut VekaCanvasCtx;
            // SAFETY: function and `user` given by the C, valid while the view exists; `ctx` lives
            // during the call.
            unsafe { draw(ctx, size.width, size.height, user as *mut c_void) };
        })))
    })
}

/// The `GraphicsContext` behind `ctx`.
unsafe fn graphics<'a>(ctx: *mut VekaCanvasCtx) -> Option<&'a mut GraphicsContext<'a>> {
    // SAFETY: `ctx` is the one `veka_canvas` gave, during its `draw` call (contract of the API).
    let g = unsafe { (ctx as *mut GraphicsContext<'a>).as_mut() };
    if g.is_none() {
        crate::set_error("NULL canvas context");
    }
    g
}

unsafe fn path<'a>(p: *const VekaPath) -> Option<&'a VekaPath> {
    // SAFETY: NULL or a live path (contract of the API).
    let p = unsafe { p.as_ref() };
    if p.is_none() {
        crate::set_error("NULL path");
    }
    p
}

/// Fills the inside of `path` with `color`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_canvas_fill(
    ctx: *mut VekaCanvasCtx,
    path: *const VekaPath,
    color: VekaColor,
    rule: VekaFillRule,
) {
    // SAFETY: contract of the API.
    if let (Some(g), Some(p)) = unsafe { (graphics(ctx), self::path(path)) } {
        g.fill_with(
            p.path.clone(),
            veka_foundation::Color::from(color),
            self::rule(rule),
        );
    }
}

/// Fills the inside of `path` with `paint` (a token or a gradient; consumed).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_canvas_fill_paint(
    ctx: *mut VekaCanvasCtx,
    path: *const VekaPath,
    paint: *mut crate::colora::VekaPaint,
    rule: VekaFillRule,
) {
    guard((), || {
        // SAFETY: contract of the API.
        let paint = unsafe { take_paint(paint) }?;
        if let (Some(g), Some(p)) = unsafe { (graphics(ctx), self::path(path)) } {
            g.fill_with(p.path.clone(), paint, self::rule(rule));
        }
        Ok(())
    })
}

/// Strokes `path` with `color` (`style` NULL: a solid line of 1 point).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_canvas_stroke(
    ctx: *mut VekaCanvasCtx,
    path: *const VekaPath,
    color: VekaColor,
    style: *const VekaStrokeStyle,
) {
    // SAFETY: contract of the API.
    if let (Some(g), Some(p)) = unsafe { (graphics(ctx), self::path(path)) } {
        let style = unsafe { stroke_style(style) };
        g.stroke_with(p.path.clone(), veka_foundation::Color::from(color), style);
    }
}

/// Strokes `path` with `paint` (a token or a gradient; consumed).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_canvas_stroke_paint(
    ctx: *mut VekaCanvasCtx,
    path: *const VekaPath,
    paint: *mut crate::colora::VekaPaint,
    style: *const VekaStrokeStyle,
) {
    guard((), || {
        // SAFETY: contract of the API.
        let paint = unsafe { take_paint(paint) }?;
        if let (Some(g), Some(p)) = unsafe { (graphics(ctx), self::path(path)) } {
            let style = unsafe { stroke_style(style) };
            g.stroke_with(p.path.clone(), paint, style);
        }
        Ok(())
    })
}

/// Draws `text` in the canvas's font and color, its top left corner at (`x`, `y`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_canvas_text(ctx: *mut VekaCanvasCtx, text: *const c_char, x: f32, y: f32) {
    guard((), || {
        // SAFETY: contract of the API.
        let text = unsafe { string(text, "veka_canvas_text") }?;
        if let Some(g) = unsafe { graphics(ctx) } {
            g.draw_text(text, Point::new(x, y));
        }
        Ok(())
    })
}

/// Draws `text` `size` points high (0: the canvas's size) in `color`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_canvas_text_styled(
    ctx: *mut VekaCanvasCtx,
    text: *const c_char,
    x: f32,
    y: f32,
    size: f32,
    color: VekaColor,
) {
    guard((), || {
        // SAFETY: contract of the API.
        let text = unsafe { string(text, "veka_canvas_text_styled") }?;
        if let Some(g) = unsafe { graphics(ctx) } {
            let mut style = g.environment().text_style();
            if size > 0.0 {
                style.size = size;
            }
            style.color = veka_foundation::Color::from(color);
            g.draw_text_styled(text, Point::new(x, y), style);
        }
        Ok(())
    })
}

/// The width and height `text` takes in the canvas's font, in `width` and `height` (either may be NULL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_canvas_measure_text(
    ctx: *mut VekaCanvasCtx,
    text: *const c_char,
    width: *mut f32,
    height: *mut f32,
) {
    guard((), || {
        // SAFETY: contract of the API.
        let text = unsafe { string(text, "veka_canvas_measure_text") }?;
        if let Some(g) = unsafe { graphics(ctx) } {
            let s = g.measure_text(text);
            // SAFETY: NULL or writable (contract of the API).
            unsafe {
                if let Some(w) = width.as_mut() {
                    *w = s.width;
                }
                if let Some(h) = height.as_mut() {
                    *h = s.height;
                }
            }
        }
        Ok(())
    })
}

/// Draws the part (`u0`, `v0`)–(`u1`, `v1`) (0 to 1) of a host texture in the rectangle, sampled with
/// `filter`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_canvas_texture(
    ctx: *mut VekaCanvasCtx,
    texture: *const VekaTexture,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    u0: f32,
    v0: f32,
    u1: f32,
    v1: f32,
    filter: VekaFilter,
) {
    // SAFETY: contract of the API.
    let Some(t) = (unsafe { texture.as_ref() }) else {
        crate::set_error("NULL texture");
        return;
    };
    if let Some(g) = unsafe { graphics(ctx) } {
        let filter = match filter {
            VekaFilter::Linear => ImageFilter::Linear,
            VekaFilter::Nearest => ImageFilter::Nearest,
            VekaFilter::Auto => ImageFilter::Auto,
        };
        g.draw_image_region(
            &t.image,
            Rect::new(x, y, width, height),
            Rect::new(u0, v0, u1 - u0, v1 - v0),
            filter,
        );
    }
}

/// As `veka_canvas_texture`, its colors multiplied by `tint` (a white sprite takes the tint's color;
/// white leaves it as it is).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_canvas_texture_tinted(
    ctx: *mut VekaCanvasCtx,
    texture: *const VekaTexture,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    u0: f32,
    v0: f32,
    u1: f32,
    v1: f32,
    filter: VekaFilter,
    tint: VekaColor,
) {
    // SAFETY: contract of the API.
    let Some(t) = (unsafe { texture.as_ref() }) else {
        crate::set_error("NULL texture");
        return;
    };
    // SAFETY: contract of the API.
    if let Some(g) = unsafe { graphics(ctx) } {
        let filter = match filter {
            VekaFilter::Linear => ImageFilter::Linear,
            VekaFilter::Nearest => ImageFilter::Nearest,
            VekaFilter::Auto => ImageFilter::Auto,
        };
        g.draw_image_tinted(
            &t.image,
            Rect::new(x, y, width, height),
            Rect::new(u0, v0, u1 - u0, v1 - v0),
            filter,
            veka_ui::Color::from(tint),
        );
    }
}

/// Only what falls inside the rectangle is drawn after this (until the end of the layer).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_canvas_clip(ctx: *mut VekaCanvasCtx, x: f32, y: f32, width: f32, height: f32) {
    // SAFETY: contract of the API.
    if let Some(g) = unsafe { graphics(ctx) } {
        g.clip(Rect::new(x, y, width, height));
    }
}

/// Moves what is drawn after this.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_canvas_translate(ctx: *mut VekaCanvasCtx, x: f32, y: f32) {
    // SAFETY: contract of the API.
    if let Some(g) = unsafe { graphics(ctx) } {
        g.translate(x, y);
    }
}

/// Scales what is drawn after this, from the origin.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_canvas_scale(ctx: *mut VekaCanvasCtx, x: f32, y: f32) {
    // SAFETY: contract of the API.
    if let Some(g) = unsafe { graphics(ctx) } {
        g.scale(x, y);
    }
}

/// Rotates what is drawn after this around the origin, by `degrees` clockwise on screen.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_canvas_rotate(ctx: *mut VekaCanvasCtx, degrees: f32) {
    // SAFETY: contract of the API.
    if let Some(g) = unsafe { graphics(ctx) } {
        g.rotate(degrees.to_radians());
    }
}

/// Multiplies the opacity of what is drawn after this.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_canvas_opacity(ctx: *mut VekaCanvasCtx, opacity: f32) {
    // SAFETY: contract of the API.
    if let Some(g) = unsafe { graphics(ctx) } {
        g.opacity(opacity);
    }
}

/// Opens a layer: the transforms, clips and opacity set until `veka_canvas_end_layer` stop there, and
/// what is drawn in it is composited once with `opacity` (1: no group, only the scope).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_canvas_begin_layer(ctx: *mut VekaCanvasCtx, opacity: f32) {
    // SAFETY: contract of the API.
    if let Some(g) = unsafe { graphics(ctx) } {
        g.begin_layer(BlendMode::Normal, opacity);
    }
}

/// Closes the layer of the last `veka_canvas_begin_layer`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_canvas_end_layer(ctx: *mut VekaCanvasCtx) {
    // SAFETY: contract of the API.
    if let Some(g) = unsafe { graphics(ctx) } {
        g.end_layer();
    }
}

// --- The chart -----------------------------------------------------------------------------------

/// One line of a chart: `count` values, spread evenly across the width (NaN leaves a gap).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaChartSeries {
    pub values: *const f32,
    pub count: usize,
    pub color: VekaColor,
}

/// How a chart looks. Start from `veka_chart_style()`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaChartStyle {
    /// Fills the area under the first series, lighter.
    pub area: bool,
    /// A horizontal reference line at `rule` (a budget, a limit), in `rule_color`.
    pub has_rule: bool,
    pub rule: f32,
    pub rule_color: VekaColor,
    /// The values at the bottom and the top; otherwise from 0 to a little above the largest value.
    pub has_range: bool,
    pub min: f32,
    pub max: f32,
    /// The grid lines of the values (0 for none).
    pub grid: u32,
    /// The grid's values on the left.
    pub labels: bool,
    pub line_width: f32,
}

/// The default style: no area, no rule, automatic range, a grid with labels, lines of 2.
#[unsafe(no_mangle)]
pub extern "C" fn veka_chart_style() -> VekaChartStyle {
    VekaChartStyle {
        area: false,
        has_rule: false,
        rule: 0.0,
        rule_color: VekaColor {
            r: 0.2,
            g: 0.78,
            b: 0.35,
            a: 1.0,
        },
        has_range: false,
        min: 0.0,
        max: 1.0,
        grid: 4,
        labels: true,
        line_width: 2.0,
    }
}

/// A line chart of `count` series (copied; at least one), drawn with `style` (NULL: the default).
///
/// # Safety
/// `series` points to `count` series whose `values` point to `count` floats each; `style` is NULL or
/// valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_chart(
    series: *const VekaChartSeries,
    count: usize,
    style: *const VekaChartStyle,
) -> *mut VekaElement {
    // SAFETY: same contract.
    unsafe { veka_chart_ex(series, count, style, std::ptr::null_mut(), true) }
}

/// As `veka_chart`, with the sample under the pointer in `selection` (an int state, -1 for none; NULL:
/// kept by the chart), and `tooltip` to mark it with its values (`veka_chart` does).
///
/// # Safety
/// As `veka_chart`; `selection` is NULL or an int state.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_chart_ex(
    series: *const VekaChartSeries,
    count: usize,
    style: *const VekaChartStyle,
    selection: *mut crate::VekaState,
    tooltip: bool,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        if series.is_null() || count == 0 {
            return Err("veka_chart: no series".into());
        }
        // SAFETY: `count` series (contract of the API).
        let series = unsafe { std::slice::from_raw_parts(series, count) };
        let values = |s: &VekaChartSeries| -> Result<Vec<f32>, String> {
            if s.count == 0 {
                return Ok(Vec::new());
            }
            if s.values.is_null() {
                return Err("veka_chart: NULL values".into());
            }
            // SAFETY: `s.count` floats (contract of the API).
            Ok(unsafe { std::slice::from_raw_parts(s.values, s.count) }.to_vec())
        };
        // SAFETY: NULL or a valid style (contract of the API).
        let style = unsafe { style.as_ref() }
            .copied()
            .unwrap_or_else(|| veka_chart_style());
        let series = series
            .iter()
            .map(|s| Ok((values(s)?, veka_foundation::Color::from(s.color))))
            .collect::<Result<Vec<_>, String>>()?;
        let longest = series.iter().map(|s| s.0.len()).max().unwrap_or(0);
        // From 0 (or the smallest value, if negative) to a little above the largest value.
        let (low, high) = if style.has_range {
            (style.min, style.max)
        } else {
            let all = series.iter().flat_map(|s| s.0.iter().copied());
            let all = all.chain(style.has_rule.then_some(style.rule));
            let (low, high) = all
                .filter(|v| v.is_finite())
                .fold((0.0f32, 0.0f32), |(a, b), v| (a.min(v), b.max(v)));
            (
                low,
                if high > low {
                    high + (high - low) * 0.1
                } else {
                    low + 1.0
                },
            )
        };
        let mut marks = Vec::new();
        for (i, (values, color)) in series.iter().enumerate() {
            let mark = |m: Mark| {
                let m = m.foreground_style(*color);
                // One line for each series.
                if series.len() > 1 {
                    m.foreground_style_by(format!("{}", i + 1))
                } else {
                    m
                }
            };
            for (x, y) in values.iter().enumerate() {
                let (x, y) = (x as f64, f64::from(*y));
                if style.area && i == 0 {
                    marks.push(mark(AreaMark(x, y)));
                }
                marks.push(mark(LineMark(x, y)).symbol_size(style.line_width));
            }
        }
        if style.has_rule {
            let color = veka_foundation::Color::from(style.rule_color);
            marks.push(RuleMarkY(f64::from(style.rule)).foreground_style(color));
        }
        let mut c = Chart(marks)
            .chart_x_axis(false)
            .chart_x_scale(0.0, (longest.max(2) - 1) as f64)
            .chart_y_scale(low.into(), high.into())
            .chart_y_axis(style.labels && style.grid > 0)
            .chart_grid(style.grid > 0)
            .chart_legend(false)
            .chart_selection_marker(tooltip);
        if !selection.is_null() {
            let b = crate::keyboard::int_binding(selection)?;
            let (get, set) = (b.get.clone(), b.set.clone());
            c = c.chart_x_selection(veka_ui::views::Bind::new(
                move || match get() {
                    veka_ui::schema::Value::Int(i) if i >= 0 => Some(Value::Number(i as f64)),
                    _ => None,
                },
                move |v: Option<Value>| {
                    let i = v.and_then(|v| v.number()).map_or(-1, |i| i as i64);
                    set(veka_ui::schema::Value::Int(i));
                },
            ));
        }
        Ok(boxed(veka_ui::View::into_element(c)))
    })
}

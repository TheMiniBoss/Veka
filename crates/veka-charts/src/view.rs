//! `Chart`: the view. It draws the plot in a canvas, with the axes, the legend and the selection.

use std::cell::RefCell;
use std::rc::Rc;

use veka_anima::AnimatableData;
use veka_colora::{Paint, Token};
use veka_foundation::{Point, Rect, Size};
use veka_graphics::{LineCap, LineJoin, Path, StrokeStyle};
use veka_text::TextStyle;
use veka_ui::views::{Bind, CanvasPrim, GraphicsContext};
use veka_ui::{
    Element, Environment, LayoutCx, PaintCx, Primitive, Proposal, Shape, State, View, component, separators,
};

use crate::layout::{Placed, Plot, color, paint_of, series_name};
use crate::mark::{Mark, MarkKind};
use crate::value::Value;

/// A chart made of marks. Build it with [`Chart`].
#[derive(Clone)]
pub struct ChartView {
    marks: Rc<Vec<Mark>>,
    x_domain: Option<(f64, f64)>,
    y_domain: Option<(f64, f64)>,
    x_axis: bool,
    y_axis: bool,
    grid: bool,
    legend: bool,
    selection: Option<Bind<Option<Value>>>,
    marks_selection: bool,
}

impl std::fmt::Debug for ChartView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChartView")
            .field("marks", &self.marks)
            .finish_non_exhaustive()
    }
}

/// A chart of marks, as SwiftUI's `Chart`:
///
/// ```
/// # use veka_charts::*;
/// # let sales = [("May", 12.0), ("June", 18.0)];
/// Chart(sales.map(|(month, total)| BarMark(("Month", month), ("Sales", total))));
/// ```
#[allow(non_snake_case)]
pub fn Chart(marks: impl IntoIterator<Item = Mark>) -> ChartView {
    ChartView {
        marks: Rc::new(marks.into_iter().collect()),
        x_domain: None,
        y_domain: None,
        x_axis: true,
        y_axis: true,
        grid: true,
        legend: true,
        selection: None,
        marks_selection: true,
    }
}

impl ChartView {
    /// The values at the two ends of the x axis (numbers), instead of those of the marks.
    pub fn chart_x_scale(mut self, low: f64, high: f64) -> Self {
        self.x_domain = Some((low, high));
        self
    }

    /// The values at the two ends of the y axis.
    pub fn chart_y_scale(mut self, low: f64, high: f64) -> Self {
        self.y_domain = Some((low, high));
        self
    }

    /// Hides or shows the labels under the plot (shown by default).
    pub fn chart_x_axis(mut self, visible: bool) -> Self {
        self.x_axis = visible;
        self
    }

    /// Hides or shows the labels on the left (shown by default).
    pub fn chart_y_axis(mut self, visible: bool) -> Self {
        self.y_axis = visible;
        self
    }

    /// The grid lines of the values (shown by default).
    pub fn chart_grid(mut self, visible: bool) -> Self {
        self.grid = visible;
        self
    }

    /// The names of the series under the plot (shown by default when there are series).
    pub fn chart_legend(mut self, visible: bool) -> Self {
        self.legend = visible;
        self
    }

    /// The x value under the pointer (the y value of horizontal bars): the app reads it, and setting it
    /// marks that place with its values.
    pub fn chart_x_selection(mut self, selection: impl Into<Bind<Option<Value>>>) -> Self {
        self.selection = Some(selection.into());
        self
    }

    /// Marks the selected place with its values (shown by default). Without it, `chart_x_selection` still
    /// follows the pointer, and the app shows what it wants.
    pub fn chart_selection_marker(mut self, visible: bool) -> Self {
        self.marks_selection = visible;
        self
    }

    /// What VoiceOver and Narrator say: the series and the values they go through.
    pub fn description(&self) -> String {
        let plot = Plot::new(&self.marks, self.x_domain, self.y_domain);
        let names: Vec<Option<Rc<str>>> = if plot.series.is_empty() {
            vec![None]
        } else {
            plot.series.iter().cloned().map(Some).collect()
        };
        let lines: Vec<String> = names
            .iter()
            .map(|name| {
                let values: Vec<String> = self
                    .marks
                    .iter()
                    .filter(|m| series_name(m) == *name)
                    .take(20)
                    .map(|m| {
                        [&m.x, &m.y]
                            .into_iter()
                            .flatten()
                            .map(|p| text_of(&p.value, None))
                            .collect::<Vec<_>>()
                            .join(" ")
                    })
                    .collect();
                match name {
                    Some(n) => format!("{n}: {}", values.join(", ")),
                    None => values.join(", "),
                }
            })
            .collect();
        format!("Chart. {}", lines.join(". "))
    }
}

/// A value written out: whole numbers without decimals, dates as their day.
fn text_of(value: &Value, env: Option<&Environment>) -> String {
    match value {
        Value::Category(n) => n.to_string(),
        Value::Number(v) => {
            let text = if v.fract() == 0.0 {
                format!("{v:.0}")
            } else {
                format!("{v:.2}")
                    .trim_end_matches('0')
                    .trim_end_matches('.')
                    .to_string()
            };
            match env {
                Some(env) => text.replace('.', separators(&env.locale).1),
                None => text,
            }
        }
        Value::Date(t) => veka_ui::Date::from_days_since_epoch((t / 86_400.0).floor() as i64).to_string(),
    }
}

/// Where the pointer can select: the plot, and the value of each place along the independent axis.
#[derive(Default)]
struct Hit {
    plot: Rect,
    horizontal: bool,
    places: Vec<(f32, Value)>,
}

impl ChartView {
    fn draw(&self, ctx: &mut GraphicsContext<'_>, size: Size, selected: Option<&Value>, hit: &RefCell<Hit>) {
        let mut style = ctx.environment().text_style();
        style.size = (style.size * 0.75).max(9.0);
        style.color = ctx.environment().color(&Token::Gray.into());
        let line_h = ctx.measure_text_styled("0", &style).height;
        let sectors = self.marks.iter().any(|m| m.kind == MarkKind::Sector);
        let plot = Plot::new(&self.marks, self.x_domain, self.y_domain);
        let mut bottom = size.height;
        if self.legend && !plot.series.is_empty() {
            bottom -= line_h + 6.0;
            self.draw_legend(ctx, &plot, size, &style);
        }
        if sectors {
            self.draw_sectors(
                ctx,
                &plot,
                Rect::new(0.0, 0.0, size.width, bottom.max(1.0)),
                &style,
            );
            return;
        }
        // Which axis is on the left, and which under.
        let (under, left) = if plot.horizontal {
            (&plot.dependent, &plot.independent)
        } else {
            (&plot.independent, &plot.dependent)
        };
        let locale = ctx.environment().locale.clone();
        let count = |length: f32, each: f32| ((length / each) as u32).clamp(2, 10);
        let left_ticks = left.ticks(count(bottom, 40.0), &locale);
        let under_ticks = under.ticks(count(size.width, 70.0), &locale);
        let mut x0 = 0.0f32;
        if self.y_axis {
            for (_, label) in &left_ticks {
                x0 = x0.max(ctx.measure_text_styled(label, &style).width);
            }
            x0 += 6.0;
        }
        let y0 = line_h / 2.0;
        let under_room = if self.x_axis { line_h + 4.0 } else { y0 };
        let area = Rect::new(
            x0,
            y0,
            (size.width - x0).max(1.0),
            (bottom - y0 - under_room).max(1.0),
        );
        // A numeric axis grows to the right and upwards; categories on the left read from the top.
        let across = |t: f32| area.x() + t * area.width();
        let up = |t: f32| area.max_y() - t * area.height();
        let down = |t: f32| area.y() + t * area.height();
        let point = |at: f32, value: f32| {
            if plot.horizontal {
                Point::new(across(value), down(at))
            } else {
                Point::new(across(at), up(value))
            }
        };

        for (t, label) in &left_ticks {
            let y = if plot.horizontal { down(*t) } else { up(*t) };
            if self.grid && !plot.horizontal {
                let y = y.round() + 0.5;
                ctx.stroke(
                    Path::line(Point::new(area.x(), y), Point::new(area.max_x(), y)),
                    Token::Separator,
                    1.0,
                );
            }
            if self.y_axis {
                let w = ctx.measure_text_styled(label, &style);
                ctx.draw_text_styled(
                    label,
                    Point::new(x0 - 6.0 - w.width, y - w.height / 2.0),
                    style.clone(),
                );
            }
        }
        let mut free_from = f32::NEG_INFINITY;
        for (t, label) in &under_ticks {
            let x = across(*t);
            if self.grid && plot.horizontal {
                let x = x.round() + 0.5;
                ctx.stroke(
                    Path::line(Point::new(x, area.y()), Point::new(x, area.max_y())),
                    Token::Separator,
                    1.0,
                );
            }
            if self.x_axis {
                let w = ctx.measure_text_styled(label, &style).width;
                let at = (x - w / 2.0).clamp(0.0, (size.width - w).max(0.0));
                // A label that would cover the one before is left out.
                if at >= free_from {
                    ctx.draw_text_styled(label, Point::new(at, area.max_y() + 4.0), style.clone());
                    free_from = at + w + 4.0;
                }
            }
        }

        let along = if plot.horizontal {
            area.height()
        } else {
            area.width()
        };
        let thickness = (plot.band * along).max(1.0);
        let marks = &self.marks;
        // Areas and lines first gather their points, by series.
        for kind in [MarkKind::Area, MarkKind::Line] {
            let mut groups: Vec<(Option<Rc<str>>, Vec<&Placed>)> = Vec::new();
            for p in plot.placed.iter().filter(|p| marks[p.mark].kind == kind) {
                let name = series_name(&marks[p.mark]);
                match groups.iter_mut().find(|g| g.0 == name) {
                    Some(g) => g.1.push(p),
                    None => groups.push((name, vec![p])),
                }
            }
            for (name, mut points) in groups {
                points.sort_by(|a, b| a.at.total_cmp(&b.at));
                // A mark without a value (NaN) cuts the line there.
                let gaps: Vec<f32> = marks
                    .iter()
                    .filter(|m| m.kind == kind && series_name(m) == name)
                    .filter(|m| {
                        let other = if plot.horizontal { &m.x } else { &m.y };
                        let other = other.as_ref().and_then(|p| p.value.number());
                        other.is_some_and(|v| !v.is_finite())
                    })
                    .filter_map(|m| plot.independent.position(value_at(m, plot.horizontal)?))
                    .collect();
                for points in points.chunk_by(|a, b| !gaps.iter().any(|g| *g > a.at && *g < b.at)) {
                    let mark = &marks[points[0].mark];
                    let paint = paint_of(mark, &plot.series);
                    let mut path = Path::new();
                    for (i, p) in points.iter().enumerate() {
                        let at = point(p.at, p.top);
                        if i == 0 {
                            path.move_to(at);
                        } else {
                            path.line_to(at);
                        }
                    }
                    if kind == MarkKind::Area {
                        for p in points.iter().rev() {
                            path.line_to(point(p.at, p.base));
                        }
                        path.close();
                        let paint = ctx.environment().resolve(&paint).opacity(0.35);
                        ctx.fill(path, paint);
                    } else if points.len() == 1 {
                        ctx.fill(Path::circle(point(points[0].at, points[0].top), 2.0), paint);
                    } else {
                        let stroke = StrokeStyle::new(mark.size.unwrap_or(2.0))
                            .cap(LineCap::Round)
                            .join(LineJoin::Round);
                        ctx.stroke_with(path, paint, stroke);
                    }
                }
            }
        }
        for p in &plot.placed {
            let mark = &marks[p.mark];
            let paint = paint_of(mark, &plot.series);
            match mark.kind {
                MarkKind::Bar => {
                    let width = thickness / p.slot.1 as f32;
                    let offset = (p.slot.0 as f32 - (p.slot.1 as f32 - 1.0) / 2.0) * width;
                    let (a, b) = (point(p.at, p.base), point(p.at, p.top));
                    let rect = if plot.horizontal {
                        Rect::new(a.x.min(b.x), a.y + offset - width / 2.0, (b.x - a.x).abs(), width)
                    } else {
                        Rect::new(a.x + offset - width / 2.0, a.y.min(b.y), width, (b.y - a.y).abs())
                    };
                    let selected = selected.is_none_or(|s| value_at(mark, plot.horizontal) == Some(s));
                    let paint = if selected {
                        paint
                    } else {
                        ctx.environment().resolve(&paint).opacity(0.4)
                    };
                    ctx.fill(Path::rounded_rect(rect, (width / 6.0).min(4.0)), paint);
                }
                MarkKind::Rectangle => {
                    let c = point(p.at, p.top);
                    let cell = |scale: &crate::scale::Scale, length: f32| match scale {
                        crate::scale::Scale::Band { names } => length / names.len() as f32 - 1.0,
                        _ => mark.size.unwrap_or(12.0),
                    };
                    let (w, h) = (cell(under, area.width()), cell(left, area.height()));
                    ctx.fill(Path::rect(Rect::new(c.x - w / 2.0, c.y - h / 2.0, w, h)), paint);
                }
                MarkKind::Point => {
                    ctx.fill(
                        Path::circle(point(p.at, p.top), mark.size.unwrap_or(8.0) / 2.0),
                        paint,
                    );
                }
                MarkKind::Rule => {
                    // Its own color, else gray.
                    let paint = mark.paint.clone().unwrap_or_else(|| Token::Gray.into());
                    let (a, b) = if p.top.is_nan() {
                        (point(p.at, 0.0), point(p.at, 1.0))
                    } else {
                        (point(0.0, p.top), point(1.0, p.top))
                    };
                    ctx.stroke(Path::line(a, b), paint, mark.size.unwrap_or(1.0));
                }
                MarkKind::Line | MarkKind::Area | MarkKind::Sector => {}
            }
            if let Some(text) = &mark.annotation {
                let at = match (p.at.is_nan(), p.top.is_nan()) {
                    (false, false) => point(p.at, p.top),
                    (true, false) => point(1.0, p.top),
                    (false, true) => point(p.at, 1.0),
                    (true, true) => continue,
                };
                let w = ctx.measure_text_styled(text, &style);
                let x = (at.x - w.width / 2.0).clamp(0.0, (size.width - w.width).max(0.0));
                ctx.draw_text_styled(
                    text,
                    Point::new(x, (at.y - w.height - 3.0).max(0.0)),
                    style.clone(),
                );
            }
        }

        let mut places: Vec<(f32, Value)> = Vec::new();
        for p in plot.placed.iter().filter(|p| !p.at.is_nan()) {
            if let Some(v) = value_at(&marks[p.mark], plot.horizontal)
                && !places.iter().any(|q| &q.1 == v)
            {
                places.push((p.at, v.clone()));
            }
        }
        if let Some((at, value)) = selected.and_then(|s| places.iter().find(|p| &p.1 == s)) {
            self.draw_selection(ctx, &plot, *at, value, area, &point, &style);
        }
        *hit.borrow_mut() = Hit {
            plot: area,
            horizontal: plot.horizontal,
            places,
        };
    }

    /// A line at the selected place (bars are highlighted instead) and the values there.
    #[allow(clippy::too_many_arguments)]
    fn draw_selection(
        &self,
        ctx: &mut GraphicsContext<'_>,
        plot: &Plot,
        at: f32,
        value: &Value,
        area: Rect,
        point: &dyn Fn(f32, f32) -> Point,
        style: &TextStyle,
    ) {
        if !self.marks.iter().any(|m| m.kind == MarkKind::Bar) {
            ctx.stroke(Path::line(point(at, 0.0), point(at, 1.0)), Token::Gray, 1.0);
        }
        let env = ctx.environment().clone();
        let mut lines: Vec<(Option<Paint>, String)> = vec![(None, text_of(value, Some(&env)))];
        for m in self.marks.iter() {
            if value_at(m, plot.horizontal) != Some(value) || m.kind == MarkKind::Rule {
                continue;
            }
            let other = if plot.horizontal { &m.x } else { &m.y };
            let Some(other) = other else { continue };
            let name = series_name(m).or_else(|| other.label.clone());
            let text = text_of(&other.value, Some(&env));
            let text = name.map_or(text.clone(), |n| format!("{n}: {text}"));
            let line = (Some(paint_of(m, &plot.series)), text);
            // An area under its line: the same value, written once.
            if !lines.contains(&line) {
                lines.push(line);
            }
        }
        let mut text_style = style.clone();
        text_style.color = env.color(&Token::Foreground.into());
        let line_h = ctx.measure_text_styled("0", &text_style).height;
        let dot = line_h * 0.5;
        let width = lines
            .iter()
            .map(|(p, l)| {
                ctx.measure_text_styled(l, &text_style).width + if p.is_some() { dot + 4.0 } else { 0.0 }
            })
            .fold(0.0f32, f32::max);
        let size = Size::new(width + 12.0, line_h * lines.len() as f32 + 8.0);
        let anchor = point(at, 1.0);
        let left = if anchor.x + 8.0 + size.width <= area.max_x() {
            anchor.x + 8.0
        } else {
            (anchor.x - 8.0 - size.width).max(0.0)
        };
        let top = if plot.horizontal {
            (anchor.y - size.height / 2.0).clamp(area.y(), (area.max_y() - size.height).max(area.y()))
        } else {
            area.y()
        };
        let bubble = Rect::new(left, top, size.width, size.height);
        ctx.fill(Path::rounded_rect(bubble, 5.0), Token::WindowBackground);
        ctx.stroke(Path::rounded_rect(bubble, 5.0), Token::Separator, 1.0);
        let mut y = bubble.y() + 4.0;
        for (paint, text) in lines {
            let mut x = bubble.x() + 6.0;
            if let Some(paint) = paint {
                ctx.fill(
                    Path::circle(Point::new(x + dot / 2.0, y + line_h / 2.0), dot / 2.0),
                    paint,
                );
                x += dot + 4.0;
            }
            ctx.draw_text_styled(&text, Point::new(x, y), text_style.clone());
            y += line_h;
        }
    }

    fn draw_legend(&self, ctx: &mut GraphicsContext<'_>, plot: &Plot, size: Size, style: &TextStyle) {
        let line_h = ctx.measure_text_styled("0", style).height;
        let dot = line_h * 0.55;
        let y = size.height - line_h;
        let mut x = 0.0;
        for (i, name) in plot.series.iter().enumerate() {
            let paint = self
                .marks
                .iter()
                .find(|m| series_name(m).as_ref() == Some(name))
                .and_then(|m| m.paint.clone())
                .unwrap_or_else(|| color(i));
            let w = ctx.measure_text_styled(name, style).width;
            ctx.fill(
                Path::circle(Point::new(x + dot / 2.0, y + line_h / 2.0), dot / 2.0),
                paint,
            );
            ctx.draw_text_styled(name, Point::new(x + dot + 4.0, y), style.clone());
            x += dot + 4.0 + w + 14.0;
        }
    }

    fn draw_sectors(&self, ctx: &mut GraphicsContext<'_>, plot: &Plot, area: Rect, style: &TextStyle) {
        let slices: Vec<(usize, f64)> = self
            .marks
            .iter()
            .enumerate()
            .filter(|(_, m)| m.kind == MarkKind::Sector)
            .filter_map(|(i, m)| Some((i, m.y.as_ref()?.value.number()?)))
            .filter(|(_, v)| v.is_finite() && *v > 0.0)
            .collect();
        let total: f64 = slices.iter().map(|s| s.1).sum();
        if total <= 0.0 {
            return;
        }
        let radius = (area.width().min(area.height()) / 2.0).max(1.0);
        let center = Point::new(area.x() + area.width() / 2.0, area.y() + area.height() / 2.0);
        // From the top, clockwise.
        let mut start = -std::f32::consts::FRAC_PI_2;
        for (k, (i, v)) in slices.iter().enumerate() {
            let mark = &self.marks[*i];
            let end = start + (*v / total) as f32 * std::f32::consts::TAU;
            let paint = match (&mark.paint, series_name(mark)) {
                (Some(p), _) => p.clone(),
                (None, Some(_)) => paint_of(mark, &plot.series),
                (None, None) => color(k),
            };
            let inner = radius * mark.inner_radius;
            ctx.fill(sector(center, inner, radius, start, end), paint);
            ctx.stroke(
                sector(center, inner, radius, start, end),
                Token::WindowBackground,
                1.5,
            );
            if let Some(text) = &mark.annotation {
                let middle = (start + end) / 2.0;
                let r = (radius + inner.max(radius * 0.4)) / 2.0;
                let w = ctx.measure_text_styled(text, style);
                let at = Point::new(
                    center.x + r * middle.cos() - w.width / 2.0,
                    center.y + r * middle.sin() - w.height / 2.0,
                );
                let mut white = style.clone();
                white.color = veka_foundation::Color::rgb(1.0, 1.0, 1.0);
                ctx.draw_text_styled(text, at, white);
            }
            start = end;
        }
    }
}

/// The value of a mark along the independent axis.
fn value_at(mark: &Mark, horizontal: bool) -> Option<&Value> {
    let p = if horizontal { &mark.y } else { &mark.x };
    p.as_ref().map(|p| &p.value)
}

/// A slice between the angles `start` and `end` (radians, clockwise from the right), its arcs drawn as
/// short segments.
fn sector(center: Point, inner: f32, outer: f32, start: f32, end: f32) -> Path {
    let steps = (((end - start) * outer / 4.0).ceil() as usize).clamp(2, 180);
    let at = |r: f32, i: usize| {
        let a = start + (end - start) * i as f32 / steps as f32;
        Point::new(center.x + r * a.cos(), center.y + r * a.sin())
    };
    let mut path = Path::new();
    path.move_to(at(outer, 0));
    for i in 1..=steps {
        path.line_to(at(outer, i));
    }
    if inner > 0.0 {
        for i in (0..=steps).rev() {
            path.line_to(at(inner, i));
        }
    } else {
        path.line_to(center);
    }
    path.close();
    path
}

/// The canvas of a chart, whose values are animated when they change inside an animation.
struct ChartPrim {
    chart: ChartView,
    canvas: CanvasPrim,
    selected: Option<Value>,
    hit: Rc<RefCell<Hit>>,
}

impl std::fmt::Debug for ChartPrim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChartPrim")
            .field("chart", &self.chart)
            .finish_non_exhaustive()
    }
}

impl ChartPrim {
    fn new(chart: ChartView, selected: Option<Value>, hit: Rc<RefCell<Hit>>) -> ChartPrim {
        let (c, s, h) = (chart.clone(), selected.clone(), hit.clone());
        ChartPrim {
            canvas: CanvasPrim {
                draw: Rc::new(move |ctx, size| c.draw(ctx, size, s.as_ref(), &h)),
            },
            chart,
            selected,
            hit,
        }
    }
}

impl Primitive for ChartPrim {
    fn name(&self) -> &'static str {
        "Chart"
    }

    fn create_state(&self) -> Box<dyn std::any::Any> {
        self.canvas.create_state()
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        self.canvas.size_that_fits(cx, p)
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        self.canvas.place(cx, rect);
    }

    fn hit_shape(&self) -> Option<Shape> {
        Some(Shape::Rectangle)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        self.canvas.paint(cx, rect);
    }

    fn animatable(&self, _env: &Environment) -> Option<AnimatableData> {
        let mut data = AnimatableData::new();
        for m in self.chart.marks.iter() {
            for p in [&m.x, &m.y].into_iter().flatten() {
                if let Value::Number(v) = p.value {
                    data.push(v as f32);
                }
            }
        }
        Some(data)
    }

    fn with_animatable(&self, _env: &Environment, data: &AnimatableData) -> Option<Rc<dyn Primitive>> {
        let mut r = data.reader();
        let mut marks = (*self.chart.marks).clone();
        for m in &mut marks {
            for p in [&mut m.x, &mut m.y].into_iter().flatten() {
                if let Value::Number(v) = &mut p.value {
                    *v = r.f32() as f64;
                }
            }
        }
        let mut chart = self.chart.clone();
        chart.marks = Rc::new(marks);
        Some(Rc::new(ChartPrim::new(
            chart,
            self.selected.clone(),
            self.hit.clone(),
        )))
    }
}

impl View for ChartView {
    fn into_element(self) -> Element {
        component(move || {
            let chart = self.clone();
            let own = State::new(None::<Value>);
            let selection: Bind<Option<Value>> = chart.selection.clone().unwrap_or_else(|| own.into());
            let selected = (selection.get)().filter(|_| chart.marks_selection);
            let hit = Rc::new(RefCell::new(Hit::default()));
            let h = hit.clone();
            let current = (selection.get)();
            let label = chart.description();
            let set = selection.set.clone();
            Element::new(ChartPrim::new(chart, selected, hit), Vec::new())
                .accessibility_label(label)
                .on_continuous_hover(move |phase| {
                    let hit = h.borrow();
                    let value = phase.location().and_then(|p| {
                        let t = if hit.horizontal {
                            (p.y - hit.plot.y()) / hit.plot.height()
                        } else {
                            (p.x - hit.plot.x()) / hit.plot.width()
                        };
                        hit.places
                            .iter()
                            .min_by(|a, b| (a.0 - t).abs().total_cmp(&(b.0 - t).abs()))
                            .map(|p| p.1.clone())
                    });
                    if value != current {
                        set(value);
                    }
                })
        })
        .into_element()
    }
}

//! `Chart`: a small line chart drawn with a [`Canvas`](super::Canvas), for a curve such as frame times.
//!
//! ```
//! # use veka_ui::prelude::*;
//! # fn vue() -> impl View {
//! Chart([16.1, 16.9, 33.0, 16.5, 17.2])
//!     .rule(16.7, Token::Green)
//!     .area(true)
//!     .into_element()
//!     .frame_height(120)
//! # }
//! ```

use std::cell::Cell;
use std::rc::Rc;

use veka_colora::{Paint, Token};
use veka_foundation::{Point, Rect, Size};
use veka_graphics::{LineCap, LineJoin, Path, StrokeStyle};

use crate::component;
use crate::element::{Element, View};
use crate::state::State;
use crate::views::{Bind, Canvas, GraphicsContext};

/// The label of a sample in the tooltip (`|i| format!("Frame {i}")`).
type SampleLabel = Rc<dyn Fn(usize) -> String>;

/// One line of a [`Chart`].
#[derive(Clone, Debug)]
pub struct ChartSeries {
    pub values: Vec<f32>,
    pub paint: Paint,
}

/// A line chart: one or more series, spread evenly across the width, with horizontal grid lines and
/// their values on the left. The sample under the pointer is marked, with its values in a tooltip.
/// Build it with [`Chart`].
#[derive(Clone)]
pub struct ChartView {
    series: Vec<ChartSeries>,
    rules: Vec<(f32, Paint)>,
    y_range: Option<(f32, f32)>,
    grid: u32,
    labels: bool,
    area: bool,
    line_width: f32,
    selection: Option<Bind<Option<usize>>>,
    hover: bool,
    sample_label: Option<SampleLabel>,
}

impl std::fmt::Debug for ChartView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChartView")
            .field("series", &self.series)
            .field("rules", &self.rules)
            .field("y_range", &self.y_range)
            .finish_non_exhaustive()
    }
}

/// A line chart of `values` (blue). Non-finite values leave a gap in the line.
pub fn Chart(values: impl Into<Vec<f32>>) -> ChartView {
    ChartView {
        series: vec![ChartSeries {
            values: values.into(),
            paint: Token::Blue.into(),
        }],
        rules: Vec::new(),
        y_range: None,
        grid: 4,
        labels: true,
        area: false,
        line_width: 2.0,
        selection: None,
        hover: true,
        sample_label: None,
    }
}

impl ChartView {
    /// The color of the first series.
    pub fn color(mut self, paint: impl Into<Paint>) -> Self {
        self.series[0].paint = paint.into();
        self
    }

    /// Adds another series, drawn over the previous ones.
    pub fn series(mut self, values: impl Into<Vec<f32>>, paint: impl Into<Paint>) -> Self {
        self.series.push(ChartSeries {
            values: values.into(),
            paint: paint.into(),
        });
        self
    }

    /// A horizontal reference line at `y` (a budget, a limit).
    pub fn rule(mut self, y: f32, paint: impl Into<Paint>) -> Self {
        self.rules.push((y, paint.into()));
        self
    }

    /// The values at the bottom and the top. By default: from 0 (or the smallest value, if negative)
    /// to a little above the largest value.
    pub fn y_range(mut self, low: f32, high: f32) -> Self {
        self.y_range = Some((low, high));
        self
    }

    /// The number of grid intervals (4 by default, 0 for none).
    pub fn grid(mut self, intervals: u32) -> Self {
        self.grid = intervals;
        self
    }

    /// Shows the grid's values on the left (`true` by default).
    pub fn labels(mut self, show: bool) -> Self {
        self.labels = show;
        self
    }

    /// Fills the area under the first series with its color, lighter.
    pub fn area(mut self, fill: bool) -> Self {
        self.area = fill;
        self
    }

    /// The width of the lines (2 by default).
    pub fn line_width(mut self, width: f32) -> Self {
        self.line_width = width;
        self
    }

    /// The sample under the pointer (an index in the series), as SwiftUI's `chartXSelection`: the app
    /// reads it, and setting it marks that sample with its tooltip.
    pub fn x_selection(mut self, selection: impl Into<Bind<Option<usize>>>) -> Self {
        self.selection = Some(selection.into());
        self
    }

    /// Marks the sample under the pointer with its values in a tooltip (`true` by default).
    pub fn hover_tooltip(mut self, show: bool) -> Self {
        self.hover = show;
        self
    }

    /// The title of a sample in the tooltip (by default its number, from 0).
    pub fn sample_label(mut self, f: impl Fn(usize) -> String + 'static) -> Self {
        self.sample_label = Some(Rc::new(f));
        self
    }

    /// The range drawn, from [`y_range`](Self::y_range) or the values and rules.
    pub fn range(&self) -> (f32, f32) {
        if let Some((lo, hi)) = self.y_range {
            return if hi > lo { (lo, hi) } else { (lo, lo + 1.0) };
        }
        let all = self
            .series
            .iter()
            .flat_map(|s| s.values.iter().copied())
            .chain(self.rules.iter().map(|r| r.0))
            .filter(|v| v.is_finite());
        let (min, max) = all.fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), v| {
            (a.min(v), b.max(v))
        });
        if !min.is_finite() {
            return (0.0, 1.0);
        }
        let lo = min.min(0.0);
        let hi = if max > lo {
            max + (max - lo) * 0.1
        } else {
            lo + 1.0
        };
        (lo, hi)
    }

    fn draw(
        &self,
        ctx: &mut GraphicsContext<'_>,
        size: Size,
        selected: Option<usize>,
        geometry: &Cell<(Rect, usize)>,
    ) {
        let (lo, hi) = self.range();
        let label = |v: f32| {
            let span = hi - lo;
            if span >= 10.0 {
                format!("{}", v.round() as i64)
            } else if span >= 1.0 {
                format!("{v:.1}")
            } else {
                format!("{v:.2}")
            }
        };
        let mut style = ctx.environment().text_style();
        style.size = (style.size * 0.75).max(9.0);
        style.color = ctx.environment().color(&Token::Gray.into());

        // The plot: the labels' column on the left, half a label of room above and below.
        let pad = if self.labels {
            style.size * 0.7
        } else {
            self.line_width
        };
        let mut left = 0.0f32;
        if self.labels && self.grid > 0 {
            for i in 0..=self.grid {
                let v = lo + (hi - lo) * i as f32 / self.grid as f32;
                left = left.max(ctx.measure_text_styled(&label(v), &style).width);
            }
            left += 6.0;
        }
        let plot = Rect::new(
            left,
            pad,
            (size.width - left).max(1.0),
            (size.height - 2.0 * pad).max(1.0),
        );
        let y_of = |v: f32| plot.max_y() - (v - lo) / (hi - lo) * plot.height();
        let samples = self.series.iter().map(|s| s.values.len()).max().unwrap_or(0);
        geometry.set((plot, samples));

        for i in 0..=self.grid.max(1) {
            if self.grid == 0 {
                break;
            }
            let v = lo + (hi - lo) * i as f32 / self.grid as f32;
            let y = y_of(v).round() + 0.5;
            ctx.stroke(
                Path::line(Point::new(plot.x(), y), Point::new(plot.max_x(), y)),
                Token::Separator,
                1.0,
            );
            if self.labels {
                let text = label(v);
                let w = ctx.measure_text_styled(&text, &style);
                ctx.draw_text_styled(
                    &text,
                    Point::new(left - 6.0 - w.width, y - w.height / 2.0),
                    style.clone(),
                );
            }
        }

        let x_of = |i: usize, n: usize| {
            if n <= 1 {
                plot.x() + plot.width() / 2.0
            } else {
                plot.x() + plot.width() * i as f32 / (n - 1) as f32
            }
        };
        // Each unbroken run of finite values, as points.
        let runs = |values: &[f32]| {
            let n = values.len();
            let mut runs: Vec<Vec<Point>> = Vec::new();
            let mut cur = Vec::new();
            for (i, v) in values.iter().enumerate() {
                if v.is_finite() {
                    cur.push(Point::new(x_of(i, n), y_of(*v)));
                } else if !cur.is_empty() {
                    runs.push(std::mem::take(&mut cur));
                }
            }
            if !cur.is_empty() {
                runs.push(cur);
            }
            runs
        };

        if self.area {
            let s = &self.series[0];
            let base = y_of(lo.max(0.0).min(hi));
            for run in runs(&s.values) {
                if run.len() < 2 {
                    continue;
                }
                let mut path = Path::new();
                path.move_to(Point::new(run[0].x, base));
                for p in &run {
                    path.line_to(*p);
                }
                path.line_to(Point::new(run[run.len() - 1].x, base)).close();
                ctx.fill(path, s.paint.opacity(0.2));
            }
        }

        let line = StrokeStyle::new(self.line_width)
            .cap(LineCap::Round)
            .join(LineJoin::Round);
        for s in &self.series {
            for run in runs(&s.values) {
                if run.len() == 1 {
                    ctx.fill(Path::circle(run[0], self.line_width), s.paint.clone());
                    continue;
                }
                let mut path = Path::new();
                path.move_to(run[0]);
                for p in &run[1..] {
                    path.line_to(*p);
                }
                ctx.stroke_with(path, s.paint.clone(), line.clone());
            }
        }

        let dash = StrokeStyle::new(1.0).dash([4.0, 3.0], 0.0);
        for (v, paint) in &self.rules {
            if !(lo..=hi).contains(v) {
                continue;
            }
            let y = y_of(*v).round() + 0.5;
            ctx.stroke_with(
                Path::line(Point::new(plot.x(), y), Point::new(plot.max_x(), y)),
                paint.clone(),
                dash.clone(),
            );
        }

        if let Some(i) = selected.filter(|&i| i < samples) {
            self.draw_selection(ctx, plot, i, samples, &x_of, &y_of, &style);
        }
    }

    /// The sample `i`: a vertical line, a dot on each series, and their values in a tooltip.
    #[allow(clippy::too_many_arguments)]
    fn draw_selection(
        &self,
        ctx: &mut GraphicsContext<'_>,
        plot: Rect,
        i: usize,
        samples: usize,
        x_of: &dyn Fn(usize, usize) -> f32,
        y_of: &dyn Fn(f32) -> f32,
        style: &veka_text::TextStyle,
    ) {
        let x = x_of(i, samples).round() + 0.5;
        ctx.stroke(
            Path::line(Point::new(x, plot.y()), Point::new(x, plot.max_y())),
            Token::Gray,
            1.0,
        );
        let mut lines = vec![match &self.sample_label {
            Some(f) => f(i),
            None => format!("{i}"),
        }];
        for s in &self.series {
            let Some(v) = s.values.get(i).copied().filter(|v| v.is_finite()) else {
                continue;
            };
            let p = Point::new(x_of(i, s.values.len()), y_of(v));
            ctx.fill(Path::circle(p, self.line_width + 2.0), Token::WindowBackground);
            ctx.fill(Path::circle(p, self.line_width + 1.0), s.paint.clone());
            lines.push(value_text(v));
        }

        // The tooltip, at the right of the line (at its left near the right edge).
        let mut text_style = style.clone();
        text_style.color = ctx.environment().color(&Token::Foreground.into());
        let line_h = ctx.measure_text_styled("0", &text_style).height;
        let dot = line_h * 0.5;
        let width = lines
            .iter()
            .enumerate()
            .map(|(k, l)| ctx.measure_text_styled(l, &text_style).width + if k > 0 { dot + 4.0 } else { 0.0 })
            .fold(0.0f32, f32::max);
        let (pad_x, pad_y) = (6.0, 4.0);
        let size = Size::new(width + 2.0 * pad_x, line_h * lines.len() as f32 + 2.0 * pad_y);
        let left = if x + 8.0 + size.width <= plot.max_x() {
            x + 8.0
        } else {
            (x - 8.0 - size.width).max(0.0)
        };
        let bubble = Rect::new(left, plot.y(), size.width, size.height);
        ctx.fill(Path::rounded_rect(bubble, 5.0), Token::WindowBackground);
        ctx.stroke(Path::rounded_rect(bubble, 5.0), Token::Separator, 1.0);
        let mut y = bubble.y() + pad_y;
        let mut colors = self
            .series
            .iter()
            .filter(|s| s.values.get(i).is_some_and(|v| v.is_finite()));
        for (k, l) in lines.iter().enumerate() {
            let mut at = Point::new(bubble.x() + pad_x, y);
            if k > 0
                && let Some(s) = colors.next()
            {
                ctx.fill(
                    Path::circle(Point::new(at.x + dot / 2.0, y + line_h / 2.0), dot / 2.0),
                    s.paint.clone(),
                );
                at.x += dot + 4.0;
            }
            ctx.draw_text_styled(l, at, text_style.clone());
            y += line_h;
        }
    }
}

/// A value in the tooltip: whole numbers without decimals, others with up to two.
fn value_text(v: f32) -> String {
    if v.fract() == 0.0 && v.abs() < 1e9 {
        format!("{}", v as i64)
    } else {
        let t = format!("{v:.2}");
        t.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

impl View for ChartView {
    fn into_element(self) -> Element {
        component(move || {
            let chart = Rc::new(self.clone());
            let own = State::new(None::<usize>);
            let selection: Bind<Option<usize>> = chart.selection.clone().unwrap_or_else(|| own.into());
            let selected = if chart.hover || chart.selection.is_some() {
                (selection.get)()
            } else {
                None
            };
            let geometry = Rc::new(Cell::new((Rect::ZERO, 0usize)));
            let g = geometry.clone();
            let c = chart.clone();
            let canvas = Canvas(move |ctx, size| c.draw(ctx, size, selected, &g));
            if !chart.hover && chart.selection.is_none() {
                return canvas;
            }
            let set = selection.set.clone();
            canvas.on_continuous_hover(move |phase| {
                let (plot, n) = geometry.get();
                let index = phase.location().filter(|_| n > 0).map(|p| {
                    if n == 1 {
                        0
                    } else {
                        let t = ((p.x - plot.x()) / plot.width()).clamp(0.0, 1.0);
                        (t * (n - 1) as f32).round() as usize
                    }
                });
                if index != selected {
                    set(index);
                }
            })
        })
        .into_element()
    }
}

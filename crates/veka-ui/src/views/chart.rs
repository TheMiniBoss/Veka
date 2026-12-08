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

use std::rc::Rc;

use veka_colora::{Paint, Token};
use veka_foundation::{Point, Rect, Size};
use veka_graphics::{LineCap, LineJoin, Path, StrokeStyle};

use crate::element::{Element, View};
use crate::views::{Canvas, GraphicsContext};

/// One line of a [`Chart`].
#[derive(Clone, Debug)]
pub struct ChartSeries {
    pub values: Vec<f32>,
    pub paint: Paint,
}

/// A line chart: one or more series, spread evenly across the width, with horizontal grid lines and
/// their values on the left. Build it with [`Chart`].
#[derive(Clone, Debug)]
pub struct ChartView {
    series: Vec<ChartSeries>,
    rules: Vec<(f32, Paint)>,
    y_range: Option<(f32, f32)>,
    grid: u32,
    labels: bool,
    area: bool,
    line_width: f32,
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

    fn draw(&self, ctx: &mut GraphicsContext<'_>, size: Size) {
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
    }
}

impl View for ChartView {
    fn into_element(self) -> Element {
        let chart = Rc::new(self);
        Canvas(move |ctx, size| chart.draw(ctx, size))
    }
}

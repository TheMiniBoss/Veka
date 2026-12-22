//! The marks of a chart: `LineMark`, `BarMark`, `PointMark`, `AreaMark`, `RuleMark`, `RectangleMark` and
//! `SectorMark`.

use std::rc::Rc;

use veka_colora::Paint;

use crate::value::{IntoPlottable, Plottable};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkKind {
    Line,
    Area,
    Bar,
    Rectangle,
    Rule,
    Point,
    Sector,
}

/// One shape of a chart, placed by its values.
#[derive(Clone, Debug)]
pub struct Mark {
    pub kind: MarkKind,
    pub x: Option<Plottable>,
    pub y: Option<Plottable>,
    /// The series it belongs to (`.foreground_style_by`): its color and its place in the legend.
    pub series: Option<Plottable>,
    pub paint: Option<Paint>,
    /// Bars of the same place side by side instead of stacked (`.position_by`).
    pub grouped: bool,
    pub annotation: Option<Rc<str>>,
    /// The diameter of a point, the width of a line.
    pub size: Option<f32>,
    /// Sectors: the hole, as a fraction of the radius (a donut).
    pub inner_radius: f32,
}

impl Mark {
    fn new(kind: MarkKind, x: Option<Plottable>, y: Option<Plottable>) -> Mark {
        Mark {
            kind,
            x,
            y,
            series: None,
            paint: None,
            grouped: false,
            annotation: None,
            size: None,
            inner_radius: 0.0,
        }
    }

    /// Colors the mark by series, listed in the legend.
    pub fn foreground_style_by(mut self, series: impl IntoPlottable) -> Mark {
        self.series = Some(series.into_plottable());
        self
    }

    /// The mark's own color.
    pub fn foreground_style(mut self, paint: impl Into<Paint>) -> Mark {
        self.paint = Some(paint.into());
        self
    }

    /// The series of the bars side by side instead of on top of each other.
    pub fn position_by(mut self, series: impl IntoPlottable) -> Mark {
        self.series = Some(series.into_plottable());
        self.grouped = true;
        self
    }

    /// A text above the mark.
    pub fn annotation(mut self, text: impl AsRef<str>) -> Mark {
        self.annotation = Some(text.as_ref().into());
        self
    }

    /// The diameter of a `PointMark` (8), the width of a `LineMark` or `RuleMark`.
    pub fn symbol_size(mut self, size: f32) -> Mark {
        self.size = Some(size);
        self
    }

    /// The hole of a `SectorMark`, from 0 (a pie) to 1: 0.6 makes a donut.
    pub fn inner_radius(mut self, fraction: f32) -> Mark {
        self.inner_radius = fraction.clamp(0.0, 0.95);
        self
    }
}

/// A point of a line: the points of a series are joined in order.
#[allow(non_snake_case)]
pub fn LineMark(x: impl IntoPlottable, y: impl IntoPlottable) -> Mark {
    Mark::new(MarkKind::Line, Some(x.into_plottable()), Some(y.into_plottable()))
}

/// A point of a filled area; the areas of several series are stacked.
#[allow(non_snake_case)]
pub fn AreaMark(x: impl IntoPlottable, y: impl IntoPlottable) -> Mark {
    Mark::new(MarkKind::Area, Some(x.into_plottable()), Some(y.into_plottable()))
}

/// A bar. Vertical, or horizontal when `y` is a category and `x` a number.
#[allow(non_snake_case)]
pub fn BarMark(x: impl IntoPlottable, y: impl IntoPlottable) -> Mark {
    Mark::new(MarkKind::Bar, Some(x.into_plottable()), Some(y.into_plottable()))
}

/// A dot.
#[allow(non_snake_case)]
pub fn PointMark(x: impl IntoPlottable, y: impl IntoPlottable) -> Mark {
    Mark::new(
        MarkKind::Point,
        Some(x.into_plottable()),
        Some(y.into_plottable()),
    )
}

/// A cell at a pair of values (a heat map with two categories).
#[allow(non_snake_case)]
pub fn RectangleMark(x: impl IntoPlottable, y: impl IntoPlottable) -> Mark {
    Mark::new(
        MarkKind::Rectangle,
        Some(x.into_plottable()),
        Some(y.into_plottable()),
    )
}

/// A horizontal line across the chart at `y` (a goal, a mean).
#[allow(non_snake_case)]
pub fn RuleMarkY(y: impl IntoPlottable) -> Mark {
    Mark::new(MarkKind::Rule, None, Some(y.into_plottable()))
}

/// A vertical line across the chart at `x`.
#[allow(non_snake_case)]
pub fn RuleMarkX(x: impl IntoPlottable) -> Mark {
    Mark::new(MarkKind::Rule, Some(x.into_plottable()), None)
}

/// A slice of a pie (or a donut, with `.inner_radius`), as large as `angle` among the others.
#[allow(non_snake_case)]
pub fn SectorMark(angle: impl IntoPlottable) -> Mark {
    Mark::new(MarkKind::Sector, None, Some(angle.into_plottable()))
}

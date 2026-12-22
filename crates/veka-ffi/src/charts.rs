//! Charts of marks in C (`veka_marks_chart`), as SwiftUI's `Chart { BarMark(…) }`.

use std::ffi::c_char;

use veka_charts::{
    AreaMark, BarMark, Chart, LineMark, Mark, PointMark, RectangleMark, RuleMarkX, RuleMarkY, SectorMark,
    Value,
};
use veka_ui::View;
use veka_ui::views::Bind;

use crate::value::VekaColor;
use crate::{VekaElement, VekaState, boxed, guard, string};

/// The shape of a mark.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaMarkKind {
    Line = 0,
    Area = 1,
    Bar = 2,
    Point = 3,
    /// A cell at a pair of values.
    Rectangle = 4,
    /// A horizontal line at `y`.
    RuleY = 5,
    /// A vertical line at `x`.
    RuleX = 6,
    /// A slice of a pie, `y` large.
    Sector = 7,
}

/// One mark. Set the fields you need and leave the others at zero (`VekaMark mark = {0};`). The strings are
/// copied.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaMark {
    pub kind: VekaMarkKind,
    /// The x category; NULL: the number `x`.
    pub x_name: *const c_char,
    pub x: f64,
    /// The y category; NULL: the number `y`.
    pub y_name: *const c_char,
    pub y: f64,
    /// Colors the marks by series, listed in the legend; NULL: none.
    pub series: *const c_char,
    /// The mark's own color; an alpha of 0: that of its series.
    pub color: VekaColor,
    /// A text on the mark; NULL: none.
    pub annotation: *const c_char,
    /// Series side by side instead of stacked.
    pub grouped: bool,
    /// A point's diameter, a line's width; 0: the default.
    pub size: f32,
    /// Sectors: the hole, from 0 (a pie) to 1.
    pub inner_radius: f32,
}

/// How a chart of marks looks. Start from `veka_marks_chart_options()`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaMarksChartOptions {
    pub x_axis: bool,
    pub y_axis: bool,
    pub grid: bool,
    pub legend: bool,
    /// The values at the bottom and the top; otherwise from the marks.
    pub has_y_range: bool,
    pub y_min: f64,
    pub y_max: f64,
    /// A string state: the x value under the pointer, "" for none; NULL: kept by the chart.
    pub x_selection: *mut VekaState,
}

/// The default options: both axes, grid, legend, automatic range.
#[unsafe(no_mangle)]
pub extern "C" fn veka_marks_chart_options() -> VekaMarksChartOptions {
    VekaMarksChartOptions {
        x_axis: true,
        y_axis: true,
        grid: true,
        legend: true,
        has_y_range: false,
        y_min: 0.0,
        y_max: 1.0,
        x_selection: std::ptr::null_mut(),
    }
}

/// # Safety
/// The strings of `m` are NULL or valid.
unsafe fn mark_of(m: &VekaMark) -> Result<Mark, String> {
    let what = "veka_marks_chart";
    let text = |s: *const c_char| {
        (!s.is_null())
            // SAFETY: contract of the API.
            .then(|| unsafe { string(s, what) })
            .transpose()
    };
    let x = text(m.x_name)?.map_or(Value::Number(m.x), Value::from);
    let y = text(m.y_name)?.map_or(Value::Number(m.y), Value::from);
    let mut mark = match m.kind {
        VekaMarkKind::Line => LineMark(x, y),
        VekaMarkKind::Area => AreaMark(x, y),
        VekaMarkKind::Bar => BarMark(x, y),
        VekaMarkKind::Point => PointMark(x, y),
        VekaMarkKind::Rectangle => RectangleMark(x, y),
        VekaMarkKind::RuleY => RuleMarkY(y),
        VekaMarkKind::RuleX => RuleMarkX(x),
        VekaMarkKind::Sector => SectorMark(y),
    };
    if let Some(series) = text(m.series)? {
        mark = mark.foreground_style_by(series);
    }
    if m.color.a > 0.0 {
        mark = mark.foreground_style(veka_foundation::Color::from(m.color));
    }
    if let Some(a) = text(m.annotation)? {
        mark = mark.annotation(a);
    }
    if m.size > 0.0 {
        mark = mark.symbol_size(m.size);
    }
    mark.grouped = m.grouped;
    Ok(mark.inner_radius(m.inner_radius))
}

/// A chart of `count` marks (copied), drawn with `options` (NULL: the default).
///
/// # Safety
/// `marks` points to `count` marks with NULL or valid strings; `options` is NULL or valid, its
/// `x_selection` NULL or a string state.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_marks_chart(
    marks: *const VekaMark,
    count: usize,
    options: *const VekaMarksChartOptions,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        if marks.is_null() && count > 0 {
            return Err("veka_marks_chart: NULL marks".into());
        }
        let marks: &[VekaMark] = if count == 0 {
            &[]
        } else {
            // SAFETY: `count` marks (contract of the API).
            unsafe { std::slice::from_raw_parts(marks, count) }
        };
        let marks = marks
            .iter()
            // SAFETY: contract of the API.
            .map(|m| unsafe { mark_of(m) })
            .collect::<Result<Vec<_>, _>>()?;
        // SAFETY: NULL or valid options (contract of the API).
        let o = unsafe { options.as_ref() }
            .copied()
            .unwrap_or_else(|| veka_marks_chart_options());
        let mut chart = Chart(marks)
            .chart_x_axis(o.x_axis)
            .chart_y_axis(o.y_axis)
            .chart_grid(o.grid)
            .chart_legend(o.legend);
        if o.has_y_range {
            chart = chart.chart_y_scale(o.y_min, o.y_max);
        }
        if !o.x_selection.is_null() {
            let b = crate::keyboard::string_binding(o.x_selection)?;
            let (get, set) = (b.get.clone(), b.set.clone());
            chart = chart.chart_x_selection(Bind::new(
                move || match get() {
                    // A number written back is read as a number again.
                    veka_ui::schema::Value::String(s) if !s.is_empty() => Some(
                        s.parse()
                            .map_or_else(|_| Value::from(&*s), |n: f64| Value::Number(n)),
                    ),
                    _ => None,
                },
                move |v: Option<Value>| {
                    let text = match v {
                        None => String::new(),
                        Some(Value::Category(n)) => n.to_string(),
                        Some(Value::Number(n) | Value::Date(n)) => n.to_string(),
                    };
                    set(veka_ui::schema::Value::String(text.into()));
                },
            ));
        }
        Ok(boxed(chart.into_element()))
    })
}

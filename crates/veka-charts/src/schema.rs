//! The charts of `.vk`: `Chart { BarMark(x: "May", y: 12) … }`. The marks are children of the chart, so
//! that `ForEach` and `if` make them like any view.

use std::sync::OnceLock;

use veka_ui::schema::{BuildFn, Children, Entry, EntryKind, ParamSpec, Params, Schema, Value, ValueType};
use veka_ui::views::Bind;
use veka_ui::{Date, Element, Primitive, View};

use crate::mark::{
    AreaMark, BarMark, LineMark, Mark, PointMark, RectangleMark, RuleMarkX, RuleMarkY, SectorMark,
};
use crate::value::Value as Plotted;
use crate::view::Chart;

/// A mark waiting for its chart; it shows nothing by itself.
#[derive(Debug)]
struct MarkPrim(Mark);

impl Primitive for MarkPrim {
    fn name(&self) -> &'static str {
        "Mark"
    }
}

/// A number, a date written `"2026-05-01"`, or a category.
fn plotted(value: &Value) -> Option<Plotted> {
    match value {
        Value::Int(i) => Some(Plotted::from(*i)),
        Value::Float(f) => Some(Plotted::from(*f)),
        Value::String(s) | Value::Enum(s) => Some(match Date::parse(s) {
            Some(d) => d.into(),
            None => Plotted::from(&**s),
        }),
        Value::Bool(b) => Some(Plotted::from(b.to_string())),
        _ => None,
    }
}

/// The value given as `name`; missing or unreadable, a gap.
fn value(p: &Params, name: &str) -> Plotted {
    p.get(name).and_then(plotted).unwrap_or(Plotted::Number(f64::NAN))
}

fn mark(p: &Params, mut m: Mark) -> Element {
    // The name of the axis, so that VoiceOver and the tooltip can say it.
    if let Some(series) = p.get("series").and_then(plotted) {
        m = m.foreground_style_by(series);
    }
    if let Some(paint) = p.paint("color") {
        m = m.foreground_style(paint);
    }
    if let Some(text) = p.string("annotation") {
        m = m.annotation(text);
    }
    if let Some(size) = p.number("size") {
        m = m.symbol_size(size);
    }
    if let Some(r) = p.number("innerRadius") {
        m = m.inner_radius(r);
    }
    m.grouped = p.bool("grouped").unwrap_or(false);
    Element::new(MarkPrim(m), Vec::new())
}

fn collect(element: &Element, marks: &mut Vec<Mark>) {
    match element.primitive::<MarkPrim>() {
        Some(m) => marks.push(m.0.clone()),
        None => element.children().iter().for_each(|c| collect(c, marks)),
    }
}

const fn param(name: &'static str, ty: ValueType, required: bool, doc: &'static str) -> ParamSpec {
    ParamSpec {
        name,
        ty,
        required,
        doc,
    }
}

const X: ParamSpec = param(
    "x",
    ValueType::Any,
    true,
    "a number, a category or a date (`\"2026-05-01\"`)",
);
const Y: ParamSpec = param("y", ValueType::Any, true, "a number, a category or a date");
const SERIES: ParamSpec = param(
    "series",
    ValueType::Any,
    false,
    "colors the marks by series, with a legend",
);
const COLOR: ParamSpec = param("color", ValueType::Paint, false, "the mark's own color");
const ANNOTATION: ParamSpec = param("annotation", ValueType::String, false, "a text on the mark");
const SIZE: ParamSpec = param(
    "size",
    ValueType::Number,
    false,
    "a point's diameter, a line's width",
);
const GROUPED: ParamSpec = param(
    "grouped",
    ValueType::Bool,
    false,
    "series side by side instead of stacked",
);

const XY: &[ParamSpec] = &[X, Y, SERIES, COLOR, ANNOTATION, SIZE];
const BAR: &[ParamSpec] = &[X, Y, SERIES, COLOR, ANNOTATION, GROUPED];
const RULE: &[ParamSpec] = &[
    param("y", ValueType::Any, false, "a horizontal line at this value"),
    param("x", ValueType::Any, false, "a vertical line at this value"),
    COLOR,
    ANNOTATION,
    SIZE,
];
const SECTOR: &[ParamSpec] = &[
    param(
        "angle",
        ValueType::Number,
        true,
        "how large the slice is among the others",
    ),
    SERIES,
    COLOR,
    ANNOTATION,
    param(
        "innerRadius",
        ValueType::Number,
        false,
        "0 for a pie, 0.6 for a donut",
    ),
];

/// The parameters `Chart` takes besides those of the simple curve.
const CHART: &[ParamSpec] = &[
    param("xAxis", ValueType::Bool, false, "the labels under the plot (yes)"),
    param("yAxis", ValueType::Bool, false, "the labels on the left (yes)"),
    param("legend", ValueType::Bool, false, "the names of the series (yes)"),
    param(
        "xSelection",
        ValueType::Binding,
        false,
        "the x value under the pointer (`\"\"` for none)",
    ),
];

static SIMPLE_CHART: OnceLock<BuildFn> = OnceLock::new();

fn chart(p: &Params, children: Vec<Element>) -> Element {
    let mut marks = Vec::new();
    children.iter().for_each(|c| collect(c, &mut marks));
    // `Chart(values: …)`: the simple curve.
    if marks.is_empty()
        && p.get("values").is_some()
        && let Some(simple) = SIMPLE_CHART.get()
    {
        return simple(p, Vec::new());
    }
    let mut chart = Chart(marks)
        .chart_x_axis(p.bool("xAxis").unwrap_or(true))
        .chart_y_axis(p.bool("yAxis").unwrap_or(p.bool("labels").unwrap_or(true)))
        .chart_legend(p.bool("legend").unwrap_or(true))
        .chart_grid(p.number("grid") != Some(0.0));
    if let (Some(low), Some(high)) = (p.number("min"), p.number("max")) {
        chart = chart.chart_y_scale(low.into(), high.into());
    }
    if let Some(b) = p.binding("xSelection") {
        let (get, set) = (b.get.clone(), b.set.clone());
        chart = chart.chart_x_selection(Bind::new(
            move || plotted(&get()).filter(|v| *v != Plotted::Category("".into())),
            move |v: Option<Plotted>| {
                let new = match v {
                    None => Value::String("".into()),
                    Some(Plotted::Category(n)) => Value::String(n),
                    Some(Plotted::Number(n)) => Value::Float(n),
                    Some(Plotted::Date(t)) => Value::String(
                        Date::from_days_since_epoch((t / 86_400.0).floor() as i64)
                            .to_string()
                            .into(),
                    ),
                };
                if (b.get)().key() != new.key() {
                    set(new);
                }
            },
        ));
    }
    View::into_element(chart)
}

/// Adds the marks to `schema`, and lets its `Chart` take them.
pub fn extend(schema: &mut Schema) {
    static PARAMS: OnceLock<Vec<ParamSpec>> = OnceLock::new();
    let simple = schema.get("Chart").map(|e| (e.params, e.build));
    let params = PARAMS.get_or_init(|| {
        let mut all = simple.map_or(Vec::new(), |(p, _)| p.to_vec());
        // `values` is not needed when there are marks.
        for p in &mut all {
            p.required = false;
        }
        all.extend_from_slice(CHART);
        all
    });
    if let Some((_, build)) = simple {
        // Already extended: keep the first one.
        let _ = SIMPLE_CHART.set(build);
    }
    schema.register(Entry {
        name: "Chart",
        kind: EntryKind::Primitive,
        params,
        children: Children::Many,
        doc: "a chart of marks, as Swift Charts (`Chart { BarMark(x: \"May\", y: 12) }`), or a simple curve (`Chart(values: temps)`)",
        build: chart,
    });
    let marks: [(&'static str, &'static [ParamSpec], BuildFn, &'static str); 7] = [
        (
            "LineMark",
            XY,
            |p, _| mark(p, LineMark(value(p, "x"), value(p, "y"))),
            "a point of a line",
        ),
        (
            "BarMark",
            BAR,
            |p, _| mark(p, BarMark(value(p, "x"), value(p, "y"))),
            "a bar; `y` a category: it lies down",
        ),
        (
            "PointMark",
            XY,
            |p, _| mark(p, PointMark(value(p, "x"), value(p, "y"))),
            "a dot",
        ),
        (
            "AreaMark",
            XY,
            |p, _| mark(p, AreaMark(value(p, "x"), value(p, "y"))),
            "a point of a filled area",
        ),
        (
            "RectangleMark",
            XY,
            |p, _| mark(p, RectangleMark(value(p, "x"), value(p, "y"))),
            "a cell (heat map)",
        ),
        (
            "RuleMark",
            RULE,
            |p, _| {
                let m = if p.get("y").is_some() {
                    RuleMarkY(value(p, "y"))
                } else {
                    RuleMarkX(value(p, "x"))
                };
                mark(p, m)
            },
            "a line across the chart (a goal, a mean)",
        ),
        (
            "SectorMark",
            SECTOR,
            |p, _| mark(p, SectorMark(value(p, "angle"))),
            "a slice of a pie or a donut",
        ),
    ];
    for (name, params, build, doc) in marks {
        schema.register(Entry {
            name,
            kind: EntryKind::Primitive,
            params,
            children: Children::None,
            doc,
            build,
        });
    }
}

/// Veka's schema with the charts.
pub fn schema() -> Schema {
    let mut s = Schema::builtin();
    extend(&mut s);
    s
}

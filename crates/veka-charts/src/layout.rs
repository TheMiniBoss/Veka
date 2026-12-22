//! What the marks become before any pixel: the series and their colors, the scales, and where each mark
//! starts and ends once stacked. Positions run from 0 to 1 along each axis.

use std::rc::Rc;

use veka_colora::{Paint, Token};

use crate::mark::{Mark, MarkKind};
use crate::scale::Scale;
use crate::value::Value;

/// The colors of the series, in turn.
const PALETTE: [Token; 8] = [
    Token::Blue,
    Token::Green,
    Token::Orange,
    Token::Purple,
    Token::Red,
    Token::Teal,
    Token::Pink,
    Token::Yellow,
];

/// One mark placed: `at` along the independent axis, from `base` to `top` along the other.
#[derive(Clone, Debug)]
pub struct Placed {
    /// Index in the marks.
    pub mark: usize,
    pub at: f32,
    pub base: f32,
    pub top: f32,
    /// Side by side bars: their slot and the number of slots.
    pub slot: (usize, usize),
}

/// The plot, worked out from the marks alone.
#[derive(Clone, Debug)]
pub struct Plot {
    /// Bars lie down: categories from top to bottom, values from left to right.
    pub horizontal: bool,
    /// The axis of `at`: x, or y when horizontal.
    pub independent: Scale,
    /// The axis of `base` and `top`.
    pub dependent: Scale,
    pub series: Vec<Rc<str>>,
    pub placed: Vec<Placed>,
    /// The width of a bar or a cell, as a fraction of the independent axis.
    pub band: f32,
}

/// The name of the series of a mark.
pub fn series_name(mark: &Mark) -> Option<Rc<str>> {
    mark.series.as_ref().map(|s| match &s.value {
        Value::Category(n) => n.clone(),
        v => v.number().unwrap_or_default().to_string().into(),
    })
}

/// The series of `marks`, in their order of appearance.
pub fn series_of(marks: &[Mark]) -> Vec<Rc<str>> {
    let mut all: Vec<Rc<str>> = Vec::new();
    for name in marks.iter().filter_map(series_name) {
        if !all.contains(&name) {
            all.push(name);
        }
    }
    all
}

/// The color of a mark: its own, else its series'.
pub fn paint_of(mark: &Mark, series: &[Rc<str>]) -> Paint {
    if let Some(p) = &mark.paint {
        return p.clone();
    }
    let i = series_name(mark)
        .and_then(|n| series.iter().position(|s| *s == n))
        .unwrap_or(0);
    color(i)
}

/// The color of the `i`th series.
pub fn color(i: usize) -> Paint {
    PALETTE[i % PALETTE.len()].clone().into()
}

impl Plot {
    pub fn new(marks: &[Mark], x_domain: Option<(f64, f64)>, y_domain: Option<(f64, f64)>) -> Plot {
        let category = |p: &Option<crate::value::Plottable>| {
            matches!(p.as_ref().map(|p| &p.value), Some(Value::Category(_)))
        };
        let horizontal = marks
            .iter()
            .any(|m| m.kind == MarkKind::Bar && category(&m.y) && !category(&m.x));
        // Each mark's values as (independent, dependent).
        let pair = |m: &Mark| {
            let (i, d) = if horizontal { (&m.y, &m.x) } else { (&m.x, &m.y) };
            (i.clone().map(|p| p.value), d.clone().map(|p| p.value))
        };
        let series = series_of(marks);
        let grouped: Vec<Rc<str>> = {
            let bars: Vec<Mark> = marks
                .iter()
                .filter(|m| m.kind == MarkKind::Bar && m.grouped)
                .cloned()
                .collect();
            series_of(&bars)
        };
        // Bars and areas of the same place are stacked: (kind, place, below zero) -> the total so far.
        // Cells (two categories) keep their value.
        let mut totals: Vec<((MarkKind, Value, bool), f64)> = Vec::new();
        let mut ends: Vec<(Option<f64>, Option<f64>)> = Vec::new();
        for m in marks {
            let (at, value) = pair(m);
            let stacked = matches!(m.kind, MarkKind::Bar | MarkKind::Area) && !m.grouped;
            let end = value.as_ref().and_then(Value::number).filter(|v| v.is_finite());
            let start = matches!(m.kind, MarkKind::Bar | MarkKind::Area).then_some(0.0);
            match (stacked, at, end) {
                (true, Some(at), Some(v)) => {
                    let key = (m.kind, at, v < 0.0);
                    let below = match totals.iter_mut().find(|(k, _)| *k == key) {
                        Some((_, total)) => {
                            let below = *total;
                            *total += v;
                            below
                        }
                        None => {
                            totals.push((key, v));
                            0.0
                        }
                    };
                    ends.push((Some(below), Some(below + v)));
                }
                _ => ends.push((start, end)),
            }
        }
        let independent_values: Vec<Value> = marks.iter().filter_map(|m| pair(m).0).collect();
        let bars = marks.iter().any(|m| m.kind == MarkKind::Bar);
        let (ind_domain, dep_domain) = if horizontal {
            (y_domain, x_domain)
        } else {
            (x_domain, y_domain)
        };
        let mut independent = Scale::fit(independent_values.iter(), false, ind_domain);
        // Numbers or dates under bars: half a bar of room at each end.
        let gap = smallest_gap(&independent_values);
        if bars
            && ind_domain.is_none()
            && let Some(gap) = gap
        {
            match &mut independent {
                Scale::Linear { low, high } | Scale::Time { low, high } => {
                    let used = independent_values.iter().filter_map(Value::number);
                    let (a, b) = used.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| {
                        (a.min(v), b.max(v))
                    });
                    (*low, *high) = (a - gap / 2.0, b + gap / 2.0);
                }
                Scale::Band { .. } => {}
            }
        }
        let zero = marks
            .iter()
            .any(|m| matches!(m.kind, MarkKind::Bar | MarkKind::Area));
        let categories: Vec<Value> = marks
            .iter()
            .filter_map(|m| pair(m).1)
            .filter(|v| matches!(v, Value::Category(_)))
            .collect();
        let numbers: Vec<Value> = if categories.is_empty() {
            let dates = marks.iter().any(|m| matches!(pair(m).1, Some(Value::Date(_))));
            ends.iter()
                .flat_map(|(a, b)| [*a, *b])
                .flatten()
                .map(|v| if dates { Value::Date(v) } else { Value::Number(v) })
                .collect()
        } else {
            categories
        };
        let dependent = Scale::fit(numbers.iter(), zero, dep_domain);
        let band = match &independent {
            Scale::Band { names } => 0.7 / names.len().max(1) as f32,
            Scale::Linear { low, high } | Scale::Time { low, high } => {
                gap.map_or(0.1, |g| (0.7 * g / (high - low)) as f32).min(0.7)
            }
        };
        let placed = marks
            .iter()
            .enumerate()
            .filter_map(|(i, m)| {
                let (at, value) = pair(m);
                // A rule across the chart has only one of the two.
                let at = match at {
                    Some(v) => independent.position(&v)?,
                    None => f32::NAN,
                };
                let (base, top) = match (&value, ends[i]) {
                    (Some(Value::Category(_)), _) => {
                        let p = dependent.position(value.as_ref()?)?;
                        (p, p)
                    }
                    (Some(_), (start, Some(end))) => {
                        let top = dependent.position(&Value::Number(end))?;
                        let base = start
                            .and_then(|s| dependent.position(&Value::Number(s)))
                            .unwrap_or(top);
                        (base, top)
                    }
                    (Some(_), _) => return None,
                    (None, _) => (f32::NAN, f32::NAN),
                };
                let slot = match series_name(m).filter(|_| m.grouped) {
                    Some(n) => (
                        grouped.iter().position(|s| *s == n).unwrap_or(0),
                        grouped.len().max(1),
                    ),
                    None => (0, 1),
                };
                Some(Placed {
                    mark: i,
                    at,
                    base,
                    top,
                    slot,
                })
            })
            .collect();
        Plot {
            horizontal,
            independent,
            dependent,
            series,
            placed,
            band,
        }
    }
}

/// The smallest distance between two different numbers of `values`.
fn smallest_gap(values: &[Value]) -> Option<f64> {
    let mut all: Vec<f64> = values
        .iter()
        .filter_map(Value::number)
        .filter(|v| v.is_finite())
        .collect();
    all.sort_by(f64::total_cmp);
    all.dedup();
    all.windows(2).map(|w| w[1] - w[0]).min_by(f64::total_cmp)
}

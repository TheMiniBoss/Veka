//! From values to places along an axis, and the graduations.

use std::rc::Rc;

use veka_ui::{Date, Locale};

use crate::value::Value;

/// An axis: a range of numbers or dates, or categories on bands.
#[derive(Clone, Debug, PartialEq)]
pub enum Scale {
    Linear { low: f64, high: f64 },
    Time { low: f64, high: f64 },
    Band { names: Vec<Rc<str>> },
}

const DAY: f64 = 86_400.0;

/// A step of 1, 2 or 5 times a power of ten that cuts `span` in about `count` parts.
pub fn nice_step(span: f64, count: u32) -> f64 {
    let raw = span / count.max(1) as f64;
    let power = 10f64.powf(raw.log10().floor());
    let f = raw / power;
    let nice = if f < 1.5 {
        1.0
    } else if f < 3.5 {
        2.0
    } else if f < 7.5 {
        5.0
    } else {
        10.0
    };
    nice * power
}

impl Scale {
    /// The scale of `values`: categories in their order of appearance; numbers widened to round
    /// graduations, from 0 when `zero` is true (bars, areas).
    pub fn fit<'a>(values: impl Iterator<Item = &'a Value>, zero: bool, domain: Option<(f64, f64)>) -> Scale {
        let mut names: Vec<Rc<str>> = Vec::new();
        let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
        let mut time = false;
        for v in values {
            match v {
                Value::Category(n) => {
                    if !names.contains(n) {
                        names.push(n.clone());
                    }
                }
                Value::Number(v) | Value::Date(v) if v.is_finite() => {
                    low = low.min(*v);
                    high = high.max(*v);
                }
                _ => {}
            }
            time |= matches!(v, Value::Date(_));
        }
        if !names.is_empty() {
            return Scale::Band { names };
        }
        if let Some((l, h)) = domain {
            (low, high) = (l, h);
        } else {
            if low > high {
                (low, high) = (0.0, 1.0);
            }
            if zero && !time {
                (low, high) = (low.min(0.0), high.max(0.0));
            }
        }
        if high <= low {
            high = low + if time { DAY } else { 1.0 };
        }
        if time {
            return Scale::Time { low, high };
        }
        if domain.is_none() {
            let step = nice_step(high - low, 5);
            low = (low / step).floor() * step;
            high = (high / step).ceil() * step;
        }
        Scale::Linear { low, high }
    }

    /// Where `value` is, from 0 (the start of the axis) to 1; a category is at the middle of its band.
    pub fn position(&self, value: &Value) -> Option<f32> {
        match self {
            Scale::Linear { low, high } | Scale::Time { low, high } => value
                .number()
                .filter(|v| v.is_finite())
                .map(|v| ((v - low) / (high - low)) as f32),
            Scale::Band { names } => {
                let Value::Category(n) = value else {
                    return None;
                };
                let i = names.iter().position(|x| x == n)?;
                Some((i as f32 + 0.5) / names.len() as f32)
            }
        }
    }

    /// The value at `t` (0 to 1): the category of that band, or the number.
    pub fn value_at(&self, t: f32) -> Value {
        let t = t.clamp(0.0, 1.0);
        match self {
            Scale::Linear { low, high } => Value::Number(low + (high - low) * t as f64),
            Scale::Time { low, high } => Value::Date(low + (high - low) * t as f64),
            Scale::Band { names } => {
                let i = ((t * names.len() as f32) as usize).min(names.len().saturating_sub(1));
                Value::Category(names[i].clone())
            }
        }
    }

    /// The graduations: their place (0 to 1) and label, about `count` of them.
    pub fn ticks(&self, count: u32, locale: &Locale) -> Vec<(f32, String)> {
        match self {
            Scale::Band { names } => names
                .iter()
                .enumerate()
                .map(|(i, n)| ((i as f32 + 0.5) / names.len() as f32, n.to_string()))
                .collect(),
            Scale::Linear { low, high } => {
                let step = nice_step(high - low, count);
                let decimals = (-step.log10().floor()).max(0.0) as usize;
                let mut i = (low / step - 1e-9).ceil();
                let mut ticks = Vec::new();
                while i * step <= high + step * 1e-9 && ticks.len() < 100 {
                    let v = i * step;
                    ticks.push((((v - low) / (high - low)) as f32, number(v, decimals, locale)));
                    i += 1.0;
                }
                ticks
            }
            Scale::Time { low, high } => time_ticks(*low, *high, count, locale),
        }
    }
}

fn number(v: f64, decimals: usize, locale: &Locale) -> String {
    let text = format!("{:.*}", decimals, if v == 0.0 { 0.0 } else { v });
    if locale.identifier().starts_with("fr") || locale.identifier().starts_with("de") {
        text.replace('.', ",")
    } else {
        text
    }
}

/// Hours, days, months or years, according to the span.
fn time_ticks(low: f64, high: f64, count: u32, locale: &Locale) -> Vec<(f32, String)> {
    let at = |t: f64| ((t - low) / (high - low)) as f32;
    let span = high - low;
    let months = veka_ui::month_names(true, locale);
    let mut ticks = Vec::new();
    if span <= 2.0 * DAY {
        let step = [
            60.0, 300.0, 900.0, 1800.0, 3600.0, 7200.0, 10800.0, 21600.0, 43200.0,
        ]
        .into_iter()
        .find(|s| span / s <= count.max(1) as f64 + 1.0)
        .unwrap_or(DAY);
        let mut t = (low / step).ceil() * step;
        while t <= high {
            let s = t.rem_euclid(DAY) as u32;
            ticks.push((at(t), format!("{:02}:{:02}", s / 3600, s / 60 % 60)));
            t += step;
        }
    } else if span <= 92.0 * DAY {
        let step = (span / DAY / count.max(1) as f64).ceil().max(1.0) as i64;
        let mut day = (low / DAY).ceil() as i64;
        while day as f64 * DAY <= high {
            let d = Date::from_days_since_epoch(day);
            let month = months.get(d.month as usize - 1).cloned().unwrap_or_default();
            ticks.push((at(day as f64 * DAY), format!("{} {month}", d.day)));
            day += step;
        }
    } else {
        let first = Date::from_days_since_epoch((low / DAY).floor() as i64).first_of_month();
        let total = (span / (30.44 * DAY)).ceil() as i64;
        let years = total > 30;
        let step = if years {
            12 * ((total / 12) as u32).div_ceil(count.max(1)).max(1) as i64
        } else {
            (total as u32).div_ceil(count.max(1)).max(1) as i64
        };
        let mut d = if years {
            Date::clamped(first.year, 1, 1)
        } else {
            first
        };
        while d.days_since_epoch() as f64 * DAY <= high && ticks.len() < 100 {
            let t = d.days_since_epoch() as f64 * DAY;
            if t >= low {
                let label = if years || d.month == 1 {
                    d.year.to_string()
                } else {
                    months.get(d.month as usize - 1).cloned().unwrap_or_default()
                };
                ticks.push((at(t), label));
            }
            d = d.add_months(step);
        }
    }
    ticks
}

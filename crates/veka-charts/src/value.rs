//! What a mark is placed with: numbers, categories and dates, each with the name of what it measures.

use std::rc::Rc;

use veka_ui::{Date, DateTime};

/// One value of a chart.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Number(f64),
    /// A name, placed on its own band of the axis.
    Category(Rc<str>),
    /// Seconds since January 1, 1970 (local time).
    Date(f64),
}

impl Value {
    /// The number or the date; `None` for a category.
    pub fn number(&self) -> Option<f64> {
        match self {
            Value::Number(v) | Value::Date(v) => Some(*v),
            Value::Category(_) => None,
        }
    }
}

macro_rules! from_number {
    ($($t:ty),*) => {$(
        impl From<$t> for Value {
            fn from(v: $t) -> Value {
                Value::Number(v as f64)
            }
        }
    )*};
}
from_number!(f32, f64, i32, i64, u32, u64, usize);

impl From<&str> for Value {
    fn from(v: &str) -> Value {
        Value::Category(v.into())
    }
}

impl From<String> for Value {
    fn from(v: String) -> Value {
        Value::Category(v.into())
    }
}

impl From<&String> for Value {
    fn from(v: &String) -> Value {
        Value::Category(v.as_str().into())
    }
}

impl From<Date> for Value {
    fn from(d: Date) -> Value {
        Value::Date(d.days_since_epoch() as f64 * 86_400.0)
    }
}

impl From<DateTime> for Value {
    fn from(d: DateTime) -> Value {
        Value::Date(d.seconds_since_epoch() as f64)
    }
}

/// A value and what it measures (`("Month", "May")`): SwiftUI's `.value("Month", month)`.
#[derive(Clone, Debug, PartialEq)]
pub struct Plottable {
    pub label: Option<Rc<str>>,
    pub value: Value,
}

/// What a mark takes: a value, or a `(label, value)` pair.
pub trait IntoPlottable {
    fn into_plottable(self) -> Plottable;
}

impl<T: Into<Value>> IntoPlottable for T {
    fn into_plottable(self) -> Plottable {
        Plottable {
            label: None,
            value: self.into(),
        }
    }
}

impl<T: Into<Value>> IntoPlottable for (&str, T) {
    fn into_plottable(self) -> Plottable {
        Plottable {
            label: Some(self.0.into()),
            value: self.1.into(),
        }
    }
}

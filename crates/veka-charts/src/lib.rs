//! Charts for Veka, as SwiftUI's Swift Charts.
//!
//! ```
//! use veka_charts::*;
//!
//! # let sales = [("May", "Paris", 12.0), ("June", "Lyon", 18.0)];
//! Chart(sales.map(|(month, shop, total)| {
//!     BarMark(("Month", month), ("Sales", total)).foreground_style_by(("Shop", shop))
//! }));
//! ```

mod layout;
mod mark;
mod scale;
pub mod schema;
mod value;
mod view;

pub use layout::{Placed, Plot};
pub use mark::{
    AreaMark, BarMark, LineMark, Mark, MarkKind, PointMark, RectangleMark, RuleMarkX, RuleMarkY, SectorMark,
};
pub use scale::{Scale, nice_step};
pub use value::{IntoPlottable, Plottable, Value};
pub use view::{Chart, ChartItem, ChartView};

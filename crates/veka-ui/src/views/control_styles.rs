//! The styles of the controls of lot 5, set on a subtree as in SwiftUI: `.progress_view_style`,
//! `.gauge_style`, `.label_style`, `.form_style` and `.date_picker_style`.

use crate::element::Element;
use crate::env::Environment;
use crate::primitive::Primitive;

/// How a `ProgressView` looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ProgressViewStyle {
    /// A bar when the progress is known, a spinning wheel otherwise.
    #[default]
    Automatic,
    /// A bar.
    Linear,
    /// A ring (a wheel when the progress is unknown).
    Circular,
}

/// How a `Gauge` looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GaugeStyle {
    /// A bar filled up to the value, its label above and its bounds below.
    #[default]
    LinearCapacity,
    /// An open ring with the value in it and the bounds at its ends.
    AccessoryCircular,
}

/// What a `Label` shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LabelStyle {
    /// Its title and its icon (as `TitleAndIcon`).
    #[default]
    Automatic,
    TitleAndIcon,
    TitleOnly,
    IconOnly,
}

/// How a `Form` lays out its rows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FormStyle {
    /// Labels aligned right in a column, the controls to their right, as the classic settings of macOS.
    #[default]
    Columns,
    /// Rows in rounded groups, the label left and the control right, as System Settings.
    Grouped,
}

/// How a `DatePicker` looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DatePickerStyle {
    /// Fields for each part (day, month, year, hour, minute), changed with the arrows or the keyboard.
    #[default]
    Field,
    /// A button that opens a calendar.
    Graphical,
}

impl ProgressViewStyle {
    /// The names of `.vk` and C.
    pub const NAMES: [&'static str; 3] = ["automatic", "linear", "circular"];

    pub fn from_name(name: &str) -> Option<ProgressViewStyle> {
        Some(match name {
            "automatic" => ProgressViewStyle::Automatic,
            "linear" => ProgressViewStyle::Linear,
            "circular" => ProgressViewStyle::Circular,
            _ => return None,
        })
    }
}

impl GaugeStyle {
    /// The names of `.vk` and C.
    pub const NAMES: [&'static str; 2] = ["linearCapacity", "accessoryCircular"];

    pub fn from_name(name: &str) -> Option<GaugeStyle> {
        Some(match name {
            "linearCapacity" => GaugeStyle::LinearCapacity,
            "accessoryCircular" => GaugeStyle::AccessoryCircular,
            _ => return None,
        })
    }
}

impl LabelStyle {
    /// The names of `.vk` and C.
    pub const NAMES: [&'static str; 4] = ["automatic", "titleAndIcon", "titleOnly", "iconOnly"];

    pub fn from_name(name: &str) -> Option<LabelStyle> {
        Some(match name {
            "automatic" => LabelStyle::Automatic,
            "titleAndIcon" => LabelStyle::TitleAndIcon,
            "titleOnly" => LabelStyle::TitleOnly,
            "iconOnly" => LabelStyle::IconOnly,
            _ => return None,
        })
    }
}

impl FormStyle {
    /// The names of `.vk` and C.
    pub const NAMES: [&'static str; 2] = ["columns", "grouped"];

    pub fn from_name(name: &str) -> Option<FormStyle> {
        Some(match name {
            "columns" => FormStyle::Columns,
            "grouped" => FormStyle::Grouped,
            _ => return None,
        })
    }
}

impl DatePickerStyle {
    /// The names of `.vk` and C.
    pub const NAMES: [&'static str; 3] = ["field", "graphical", "compact"];

    pub fn from_name(name: &str) -> Option<DatePickerStyle> {
        Some(match name {
            "field" => DatePickerStyle::Field,
            "graphical" => DatePickerStyle::Graphical,
            "compact" => DatePickerStyle::Field,
            _ => return None,
        })
    }
}

/// The styles of a subtree (in [`Environment::styles`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ControlStyles {
    pub progress: ProgressViewStyle,
    pub gauge: GaugeStyle,
    pub label: LabelStyle,
    pub form: FormStyle,
    pub date_picker: DatePickerStyle,
}

/// The primitive of the style modifiers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StyleModifier {
    Progress(ProgressViewStyle),
    Gauge(GaugeStyle),
    Label(LabelStyle),
    Form(FormStyle),
    DatePicker(DatePickerStyle),
}

impl Primitive for StyleModifier {
    fn name(&self) -> &'static str {
        match self {
            StyleModifier::Progress(_) => "progressViewStyle",
            StyleModifier::Gauge(_) => "gaugeStyle",
            StyleModifier::Label(_) => "labelStyle",
            StyleModifier::Form(_) => "formStyle",
            StyleModifier::DatePicker(_) => "datePickerStyle",
        }
    }

    fn update_env(&self, env: &mut Environment) -> bool {
        match *self {
            StyleModifier::Progress(s) => env.styles.progress = s,
            StyleModifier::Gauge(s) => env.styles.gauge = s,
            StyleModifier::Label(s) => env.styles.label = s,
            StyleModifier::Form(s) => env.styles.form = s,
            StyleModifier::DatePicker(s) => env.styles.date_picker = s,
        }
        true
    }
}

impl Element {
    /// How the progress views of the subtree look.
    pub fn progress_view_style(self, style: ProgressViewStyle) -> Element {
        self.wrap(StyleModifier::Progress(style))
    }

    /// How the gauges of the subtree look.
    pub fn gauge_style(self, style: GaugeStyle) -> Element {
        self.wrap(StyleModifier::Gauge(style))
    }

    /// What the labels of the subtree show.
    pub fn label_style(self, style: LabelStyle) -> Element {
        self.wrap(StyleModifier::Label(style))
    }

    /// How the forms of the subtree lay out their rows.
    pub fn form_style(self, style: FormStyle) -> Element {
        self.wrap(StyleModifier::Form(style))
    }

    /// How the date pickers of the subtree look.
    pub fn date_picker_style(self, style: DatePickerStyle) -> Element {
        // Also a value of the environment: a `DatePicker` builds its field or its button from it.
        self.wrap(StyleModifier::DatePicker(style))
            .environment::<DatePickerStyleKey>(style)
    }
}

/// The style of the date pickers, as a value of the environment read while a `DatePicker` is built.
pub struct DatePickerStyleKey;

impl super::EnvironmentKey for DatePickerStyleKey {
    type Value = DatePickerStyle;
    fn default_value() -> DatePickerStyle {
        DatePickerStyle::default()
    }
}

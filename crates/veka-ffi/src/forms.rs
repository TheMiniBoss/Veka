//! The controls of SwiftUI's lot 5: progress views, gauges, links, label styles, forms and date pickers,
//! with the dates (`VekaDateTime`) and the functions a host plugs in (open an address, the local time).

use std::ffi::{CStr, CString, c_char, c_void};
use std::rc::Rc;

use veka_ui::views::{
    self, ControlSize, DatePickerComponents, DatePickerStyle, FormStyle, GaugeStyle, LabelStyle,
    ProgressViewStyle,
};
use veka_ui::{Date, DateTime, State, Time, View};

use crate::state::state;
use crate::{VekaContext, VekaElement, VekaState, boxed, guard, string, take, take_all};

/// A text that may be NULL (`None`).
unsafe fn optional(s: *const c_char, what: &str) -> Result<Option<String>, String> {
    if s.is_null() {
        return Ok(None);
    }
    // SAFETY: API contract.
    Ok(Some(unsafe { string(s, what) }?.to_owned()))
}

// --- Dates -------------------------------------------------------------------------------------------

/// A date and a time of day in local time (no time zone). `month` and `day` start at 1.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VekaDateTime {
    pub year: i32,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

impl From<DateTime> for VekaDateTime {
    fn from(d: DateTime) -> Self {
        VekaDateTime {
            year: d.date.year,
            month: d.date.month,
            day: d.date.day,
            hour: d.time.hour,
            minute: d.time.minute,
            second: d.time.second,
        }
    }
}

impl From<VekaDateTime> for DateTime {
    /// A date that does not exist is brought into range (February 30 is February 28 or 29).
    fn from(d: VekaDateTime) -> Self {
        DateTime::new(
            Date::clamped(d.year, d.month, d.day),
            Time::new(d.hour.min(23), d.minute.min(59), d.second.min(59)).unwrap_or_default(),
        )
    }
}

/// Now, in local time (the host's time when it set one with `veka_set_local_now`).
#[unsafe(no_mangle)]
pub extern "C" fn veka_date_time_now() -> VekaDateTime {
    DateTime::now().into()
}

/// Gives the local time with `now` (a game's own clock), or with the system again when `now` is NULL.
pub type VekaLocalNowFn = Option<unsafe extern "C" fn(user: *mut c_void) -> VekaDateTime>;

#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_set_local_now(now: VekaLocalNowFn, user: *mut c_void) {
    let user = user as usize;
    veka_ui::set_local_now(now.map(|f| -> veka_ui::LocalNowFn {
        // SAFETY: function and `user` given by the C (contract of the API).
        Rc::new(move || unsafe { f(user as *mut c_void) }.into())
    }));
}

/// Creates a date state (the first time) or finds the same one (the next times).
#[unsafe(no_mangle)]
pub extern "C" fn veka_state_new_date_time(_cx: *mut VekaContext, initial: VekaDateTime) -> *mut VekaState {
    guard(std::ptr::null_mut(), || {
        Ok(State::new(DateTime::from(initial)).to_bits() as usize as *mut VekaState)
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn veka_state_get_date_time(_cx: *mut VekaContext, s: *mut VekaState) -> VekaDateTime {
    guard(VekaDateTime::default(), || Ok(state::<DateTime>(s)?.get().into()))
}

#[unsafe(no_mangle)]
pub extern "C" fn veka_state_set_date_time(_cx: *mut VekaContext, s: *mut VekaState, value: VekaDateTime) {
    guard((), || {
        state::<DateTime>(s)?.set(value.into());
        Ok(())
    })
}

// --- Opening an address ------------------------------------------------------------------------------

/// Opens `url` (UTF-8, valid during the call); returns whether it did.
pub type VekaOpenUrlHostFn = Option<unsafe extern "C" fn(url: *const c_char, user: *mut c_void) -> bool>;

/// The function that opens the addresses of `veka_link` and of the links of texts, for a host (Unreal,
/// Unity) that opens them itself. NULL: the system's browser again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_set_open_url(open: VekaOpenUrlHostFn, user: *mut c_void) {
    let user = user as usize;
    match open {
        Some(f) => veka_ui::set_open_url(Some(Rc::new(move |url: &str| {
            let c = CString::new(url.replace('\0', "")).unwrap_or_default();
            let c: &CStr = &c;
            // SAFETY: function and `user` given by the C (contract of the API).
            unsafe { f(c.as_ptr(), user as *mut c_void) }
        }))),
        None => {
            veka_ui::set_open_url(None);
            veka_app::install_open_url();
        }
    }
}

// --- Controls ----------------------------------------------------------------------------------------

/// A progress view: `title` may be NULL; `value` < 0 means the progress is unknown (a spinning wheel),
/// otherwise a bar of `value` out of `total`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_progress_view(
    title: *const c_char,
    value: f64,
    total: f64,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: API contract.
        let title = unsafe { optional(title, "veka_progress_view") }?;
        let value = (value >= 0.0).then_some(value);
        let total = if total > 0.0 { total } else { 1.0 };
        Ok(boxed(match (title, value) {
            (Some(t), v) => views::ProgressViewWith(views::Text(t), v, total),
            (None, Some(v)) => views::ProgressViewValue(v, total),
            (None, None) => views::ProgressView(),
        }))
    })
}

/// A gauge of `value` from `min` to `max`, with its texts (each may be NULL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_gauge(
    value: f64,
    min: f64,
    max: f64,
    label: *const c_char,
    current_value_label: *const c_char,
    minimum_value_label: *const c_char,
    maximum_value_label: *const c_char,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: API contract.
        let t = |s: *const c_char| unsafe { optional(s, "veka_gauge") }.map(|o| o.map(views::Text));
        Ok(boxed(views::GaugeWith(
            value,
            min..=max,
            t(label)?,
            t(current_value_label)?,
            t(minimum_value_label)?,
            t(maximum_value_label)?,
        )))
    })
}

/// A link: `title` in the accent color, a click opens `url` (with `veka_on_open_url` around it, or the
/// function of `veka_set_open_url`, or the system's browser).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_link(title: *const c_char, url: *const c_char) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: API contract.
        let title = unsafe { string(title, "veka_link: title") }?;
        let url = unsafe { string(url, "veka_link: url") }?;
        Ok(boxed(views::Link(title, url)))
    })
}

/// A button that opens the system's share sheet (`ShareLink`) for `count` items: an address
/// (`https://…`) is shared as a link, `file:///…` as a file, anything else as text. `title` (NULL: « Share »),
/// `subject` and `message` (NULL: none) are optional.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_share_link(
    items: *const *const c_char,
    count: usize,
    title: *const c_char,
    subject: *const c_char,
    message: *const c_char,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        if items.is_null() && count > 0 {
            return Err("veka_share_link: NULL items".into());
        }
        let mut list = Vec::with_capacity(count);
        for i in 0..count {
            // SAFETY: `count` readable strings (API contract).
            let item = unsafe { string(*items.add(i), "veka_share_link: item") }?;
            list.push(veka_ui::ShareItem::from(item));
        }
        let optional = |p: *const c_char, what: &str| -> Result<Option<String>, String> {
            if p.is_null() {
                Ok(None)
            } else {
                // SAFETY: a valid string (API contract).
                unsafe { string(p, what) }
                    .map(|s| Some(s.to_owned()))
                    .map_err(|e| e.to_string())
            }
        };
        let mut link = views::ShareLinkItems(list);
        if let Some(t) = optional(title, "veka_share_link: title")? {
            link = link.title(t);
        }
        if let Some(s) = optional(subject, "veka_share_link: subject")? {
            link = link.subject(s);
        }
        if let Some(m) = optional(message, "veka_share_link: message")? {
            link = link.message(m);
        }
        Ok(boxed(veka_ui::View::into_element(link)))
    })
}

/// A label whose title and icon are any elements (both consumed).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_label_with(
    title: *mut VekaElement,
    icon: *mut VekaElement,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: API contract.
        let (t, i) = (unsafe { take(title) }?, unsafe { take(icon) }?);
        Ok(boxed(views::LabelWith(t, i)))
    })
}

/// A form: `count` rows (consumed), some of them sections (`veka_form_section`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_form(rows: *const *mut VekaElement, count: usize) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: API contract.
        let rows = unsafe { take_all(rows, count) }?;
        Ok(boxed(views::Form(views::form_rows_from_children(rows))))
    })
}

/// A section of a form with its header (NULL: none) and `count` rows (consumed).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_form_section(
    header: *const c_char,
    rows: *const *mut VekaElement,
    count: usize,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: API contract.
        let header = unsafe { optional(header, "veka_form_section") }?;
        let rows = unsafe { take_all(rows, count) }?;
        Ok(boxed(views::FormSection(header.unwrap_or_default(), rows)))
    })
}

/// A value with its label (`content` consumed); in a form, the label goes in the column of labels.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_labeled_content(
    title: *const c_char,
    content: *mut VekaElement,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: API contract.
        let title = unsafe { string(title, "veka_labeled_content") }?;
        let content = unsafe { take(content) }?;
        Ok(boxed(views::LabeledContent(title, content)))
    })
}

/// What a `veka_date_picker` shows.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaDatePickerComponents {
    Date,
    HourAndMinute,
    DateAndTime,
}

/// A date picker (`title` may be NULL) bound to a date state (`veka_state_new_date_time`). `min` and `max`
/// may be NULL (no bound).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_date_picker(
    title: *const c_char,
    selection: *mut VekaState,
    components: VekaDatePickerComponents,
    min: *const VekaDateTime,
    max: *const VekaDateTime,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: API contract.
        let title = unsafe { optional(title, "veka_date_picker") }?.unwrap_or_default();
        let s = state::<DateTime>(selection)?;
        let mut v = views::DatePicker(title, s).displayed_components(match components {
            VekaDatePickerComponents::Date => DatePickerComponents::DATE,
            VekaDatePickerComponents::HourAndMinute => DatePickerComponents::HOUR_AND_MINUTE,
            VekaDatePickerComponents::DateAndTime => DatePickerComponents::ALL,
        });
        // SAFETY: NULL or a valid pointer (API contract).
        if let Some(m) = unsafe { min.as_ref() } {
            v = v.from(DateTime::from(*m));
        }
        if let Some(m) = unsafe { max.as_ref() } {
            v = v.through(DateTime::from(*m));
        }
        Ok(boxed(v.into_element()))
    })
}

// --- Styles ------------------------------------------------------------------------------------------

/// The style of the progress views of a subtree.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaProgressViewStyle {
    Automatic,
    Linear,
    Circular,
}

/// The style of the gauges of a subtree.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaGaugeStyle {
    LinearCapacity,
    AccessoryCircular,
}

/// What the labels of a subtree show.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaLabelStyle {
    Automatic,
    TitleAndIcon,
    TitleOnly,
    IconOnly,
}

/// The size of the controls of a subtree: 20, 24, 32, 40 or 48 points high.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaControlSize {
    Mini,
    Small,
    Regular,
    Large,
    ExtraLarge,
}

/// How the forms of a subtree lay out their rows.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaFormStyle {
    Columns,
    Grouped,
}

/// How the date pickers of a subtree look.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaDatePickerStyle {
    Field,
    Graphical,
}

fn modify(
    element: *mut VekaElement,
    f: impl FnOnce(veka_ui::Element) -> veka_ui::Element,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: API contract.
        let e = unsafe { take(element) }?;
        Ok(boxed(f(e)))
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_progress_view_style(
    element: *mut VekaElement,
    style: VekaProgressViewStyle,
) -> *mut VekaElement {
    modify(element, |e| {
        e.progress_view_style(match style {
            VekaProgressViewStyle::Automatic => ProgressViewStyle::Automatic,
            VekaProgressViewStyle::Linear => ProgressViewStyle::Linear,
            VekaProgressViewStyle::Circular => ProgressViewStyle::Circular,
        })
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_gauge_style(
    element: *mut VekaElement,
    style: VekaGaugeStyle,
) -> *mut VekaElement {
    modify(element, |e| {
        e.gauge_style(match style {
            VekaGaugeStyle::LinearCapacity => GaugeStyle::LinearCapacity,
            VekaGaugeStyle::AccessoryCircular => GaugeStyle::AccessoryCircular,
        })
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_label_style(
    element: *mut VekaElement,
    style: VekaLabelStyle,
) -> *mut VekaElement {
    modify(element, |e| {
        e.label_style(match style {
            VekaLabelStyle::Automatic => LabelStyle::Automatic,
            VekaLabelStyle::TitleAndIcon => LabelStyle::TitleAndIcon,
            VekaLabelStyle::TitleOnly => LabelStyle::TitleOnly,
            VekaLabelStyle::IconOnly => LabelStyle::IconOnly,
        })
    })
}

/// The size of the controls of the subtree, as SwiftUI's `.controlSize`: buttons, menus, pickers, steppers
/// and fields of one size have the same height; a button that holds only an icon is a circle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_control_size(
    element: *mut VekaElement,
    size: VekaControlSize,
) -> *mut VekaElement {
    modify(element, |e| {
        e.control_size(match size {
            VekaControlSize::Mini => ControlSize::Mini,
            VekaControlSize::Small => ControlSize::Small,
            VekaControlSize::Regular => ControlSize::Regular,
            VekaControlSize::Large => ControlSize::Large,
            VekaControlSize::ExtraLarge => ControlSize::ExtraLarge,
        })
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_form_style(
    element: *mut VekaElement,
    style: VekaFormStyle,
) -> *mut VekaElement {
    modify(element, |e| {
        e.form_style(match style {
            VekaFormStyle::Columns => FormStyle::Columns,
            VekaFormStyle::Grouped => FormStyle::Grouped,
        })
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_date_picker_style(
    element: *mut VekaElement,
    style: VekaDatePickerStyle,
) -> *mut VekaElement {
    modify(element, |e| {
        e.date_picker_style(match style {
            VekaDatePickerStyle::Field => DatePickerStyle::Field,
            VekaDatePickerStyle::Graphical => DatePickerStyle::Graphical,
        })
    })
}

//! `DatePicker`, as in SwiftUI: a date, a time of day or both, with two styles (`.date_picker_style`):
//!
//! - `Field` (the default): a field with a segment per component (year, month, day, hour, minute). A
//!   click picks a segment; the arrows (keys or the small buttons) change it; digits type it; ← → and
//!   Tab go from segment to segment.
//! - `Graphical`: a button with the date, which opens a calendar in a popover (and the field of the
//!   time next to it). As with Apple's, the calendar stays open while days are picked: a click beside
//!   it, Escape or Return closes it. The arrows move the day, Page Up and Page Down the month.
//!
//! The first day of the week of the calendar is the environment value [`FirstWeekday`] (Monday unless
//! set). The names of the months are in English.

use std::any::Any;
use std::ops::RangeInclusive;
use std::rc::Rc;

use veka_colora::{Paint, Token};
use veka_foundation::{Key, Point, Rect, Size};
use veka_graphics::{CornerRadii, Path, Shape};

use crate::date::{Date, DateTime, Time, Weekday};
use crate::element::{Action, Element, View, component};
use crate::env::Environment;
use crate::primitive::{
    EventCx, EventResult, KeyEvent, LayoutCx, PaintCx, PointerEvent, Primitive, Proposal, TickResult,
};
use crate::state::State;

use super::control_styles::DatePickerStyle;
use super::controls::{labeled_place, labeled_size};
use super::{Bind, ButtonWith, EnvironmentKey, Text, stack};

/// The first day of the week of a calendar (`.environment::<FirstWeekday>(Weekday::Sunday)`). By default,
/// the one of the locale: Sunday in the United States, Monday in France.
pub struct FirstWeekday;

impl EnvironmentKey for FirstWeekday {
    type Value = Weekday;
    fn default_value() -> Weekday {
        crate::format::first_weekday(&crate::locale::current_locale())
    }
    fn same(a: &Weekday, b: &Weekday) -> bool {
        a == b
    }
}

/// What a `DatePicker` shows: the date, the time (hour and minute), or both.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DatePickerComponents {
    pub date: bool,
    pub hour_and_minute: bool,
}

impl DatePickerComponents {
    pub const DATE: DatePickerComponents = DatePickerComponents {
        date: true,
        hour_and_minute: false,
    };
    pub const HOUR_AND_MINUTE: DatePickerComponents = DatePickerComponents {
        date: false,
        hour_and_minute: true,
    };
    pub const ALL: DatePickerComponents = DatePickerComponents {
        date: true,
        hour_and_minute: true,
    };

    /// From the names of `.vk` (`"date"`, `"hourAndMinute"`); `None` for another name.
    pub fn from_name(name: &str) -> Option<DatePickerComponents> {
        match name {
            "date" => Some(Self::DATE),
            "hourAndMinute" => Some(Self::HOUR_AND_MINUTE),
            "all" | "dateAndTime" => Some(Self::ALL),
            _ => None,
        }
    }
}

/// A value a `DatePicker` can bind: [`DateTime`], [`Date`] or [`Time`].
pub trait DatePickerValue: Clone + 'static {
    /// What the picker shows when nothing else is asked.
    const COMPONENTS: DatePickerComponents;
    fn to_date_time(&self) -> DateTime;
    fn from_date_time(value: DateTime) -> Self;
}

impl DatePickerValue for DateTime {
    const COMPONENTS: DatePickerComponents = DatePickerComponents::ALL;
    fn to_date_time(&self) -> DateTime {
        *self
    }
    fn from_date_time(value: DateTime) -> Self {
        value
    }
}

impl DatePickerValue for Date {
    const COMPONENTS: DatePickerComponents = DatePickerComponents::DATE;
    fn to_date_time(&self) -> DateTime {
        DateTime::new(*self, Time::default())
    }
    fn from_date_time(value: DateTime) -> Self {
        value.date
    }
}

impl DatePickerValue for Time {
    const COMPONENTS: DatePickerComponents = DatePickerComponents::HOUR_AND_MINUTE;
    fn to_date_time(&self) -> DateTime {
        DateTime::new(Date::default(), *self)
    }
    fn from_date_time(value: DateTime) -> Self {
        value.time
    }
}

/// A date picker: `DatePicker("Start", start)` with a `State<DateTime>`, `State<Date>` or `State<Time>`.
/// `.displayed_components(…)` and `.range(…)` (`in:` of SwiftUI) complete it.
#[allow(non_snake_case)]
pub fn DatePicker<T: DatePickerValue>(
    label: impl Into<String>,
    selection: impl Into<Bind<T>>,
) -> DatePickerView {
    let b: Bind<T> = selection.into();
    let (get, set) = (b.get, b.set);
    DatePickerView {
        label: crate::localization::localized(label.into()),
        selection: Bind::new(move || get().to_date_time(), move |d| set(T::from_date_time(d))),
        components: T::COMPONENTS,
        range: None,
    }
}

/// A `DatePicker` being written.
#[derive(Clone)]
pub struct DatePickerView {
    label: String,
    selection: Bind<DateTime>,
    components: DatePickerComponents,
    range: Option<(DateTime, DateTime)>,
}

impl DatePickerView {
    /// What it shows (`displayedComponents:`).
    pub fn displayed_components(mut self, components: DatePickerComponents) -> Self {
        self.components = components;
        self
    }

    /// The dates it allows (`in:`), its bounds included.
    pub fn range<T: DatePickerValue>(mut self, range: RangeInclusive<T>) -> Self {
        self.range = Some((range.start().to_date_time(), range.end().to_date_time()));
        self
    }

    /// The dates it allows, from `start` (`in: start...`).
    pub fn from<T: DatePickerValue>(mut self, start: T) -> Self {
        let end = self.range.map_or(MAX, |r| r.1);
        self.range = Some((start.to_date_time(), end));
        self
    }

    /// The dates it allows, up to `end` (`in: ...end`).
    pub fn through<T: DatePickerValue>(mut self, end: T) -> Self {
        let start = self.range.map_or(MIN, |r| r.0);
        self.range = Some((start, end.to_date_time()));
        self
    }
}

const MIN: DateTime = DateTime {
    date: Date {
        year: 1,
        month: 1,
        day: 1,
    },
    time: Time {
        hour: 0,
        minute: 0,
        second: 0,
    },
};
const MAX: DateTime = DateTime {
    date: Date {
        year: 9999,
        month: 12,
        day: 31,
    },
    time: Time {
        hour: 23,
        minute: 59,
        second: 59,
    },
};

/// `value` brought into `range`.
fn clamp(value: DateTime, range: Option<(DateTime, DateTime)>) -> DateTime {
    match range {
        Some((lo, hi)) => value.max(lo).min(hi.max(lo)),
        None => value,
    }
}

/// `Sep 3, 2026`, `3 sept. 2026`: in the locale of the view being evaluated.
pub fn format_date(d: Date) -> String {
    crate::format::format_date(
        d,
        crate::format::DateStyle::Abbreviated,
        &crate::locale::current_locale(),
    )
}

impl View for DatePickerView {
    fn into_element(self) -> Element {
        let DatePickerView {
            label,
            selection,
            components,
            range,
        } = self;
        component(move || {
            let open = State::new(false);
            let shown_month = State::new(None::<Date>);
            let focused = State::new(false);
            let on = |s: State<bool>| s.try_with(|v| *v).unwrap_or(false);
            let value = (selection.get)();
            let style = Environment::get::<super::DatePickerStyleKey>();
            let time_only = DatePickerComponents::HOUR_AND_MINUTE;
            let control = if style == DatePickerStyle::Field {
                date_field(&label, &selection, components, range, value)
            } else if components.date {
                let first = Environment::get::<FirstWeekday>();
                let month = shown_month.get().unwrap_or(value.date.first_of_month());
                let pick = selection.set.clone();
                let calendar = Element::new(
                    CalendarPrim {
                        month,
                        selected: Some(value.date),
                        today: Date::today(),
                        first_weekday: first,
                        range: range.map(|(lo, hi)| (lo.date, hi.date)),
                        on_pick: Rc::new(move |d: Date| {
                            pick(clamp(DateTime::new(d, value.time), range));
                            shown_month.set(None);
                        }),
                        on_month: Rc::new(move |m: Date| shown_month.set(Some(m))),
                    },
                    calendar_children(month, Some(value.date), Date::today(), first),
                )
                .wrap(super::FocusBinding {
                    is_on: Rc::new(move || on(open) && on(focused)),
                    set: Rc::new(move |now| {
                        if on(focused) != now && focused.is_alive() {
                            focused.set(now);
                        }
                    }),
                })
                .padding(10);
                let button = ButtonWith(Text(format_date(value.date)), move || {
                    shown_month.set(None);
                    // Open, the calendar takes the arrows.
                    focused.set(!open.get());
                    open.set(!open.get());
                })
                .popover(open, calendar);
                if components.hour_and_minute {
                    stack(
                        crate::layout::Axis::Horizontal,
                        Some(6.0),
                        vec![button, date_field(&label, &selection, time_only, range, value)],
                    )
                } else {
                    button
                }
            } else {
                date_field(&label, &selection, time_only, range, value)
            };
            Element::new(DatePickerPrim, vec![Text(label.clone()), control])
        })
    }
}

// --- DatePicker (the label and the style) ------------------------------------------------------------

/// The primitive of [`DatePicker`]: its children are the label, then the field (`Field`) or the button of
/// the calendar (`Graphical`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DatePickerPrim;

impl Primitive for DatePickerPrim {
    fn name(&self) -> &'static str {
        "DatePicker"
    }

    fn form_label(&self) -> bool {
        true
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        let control = cx
            .children()
            .get(1)
            .map_or(Size::ZERO, |&c| cx.measure(c, Proposal::IDEAL));
        labeled_size(cx, p, control)
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let c = cx.children().get(1).copied();
        let control = c.map_or(Size::ZERO, |c| cx.measure(c, Proposal::IDEAL));
        let at = labeled_place(cx, rect, control);
        if let Some(c) = c {
            cx.place(c, at);
        }
    }
}

// --- The field ---------------------------------------------------------------------------------------

/// A component of a date that a segment of the field shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DateComponent {
    Year,
    Month,
    Day,
    Hour,
    Minute,
}

impl DateComponent {
    /// The digits it takes.
    fn digits(self) -> usize {
        if self == DateComponent::Year { 4 } else { 2 }
    }

    fn get(self, v: DateTime) -> i64 {
        match self {
            DateComponent::Year => v.date.year as i64,
            DateComponent::Month => v.date.month as i64,
            DateComponent::Day => v.date.day as i64,
            DateComponent::Hour => v.time.hour as i64,
            DateComponent::Minute => v.time.minute as i64,
        }
    }

    /// Its text in the field (`2026`, `03`).
    fn text(self, v: DateTime) -> String {
        format!("{:0width$}", self.get(v), width = self.digits())
    }

    /// `delta` steps further: the month, the day, the hour and the minute go round without changing the
    /// others (as in SwiftUI); the day stays in its month.
    pub fn step(self, v: DateTime, delta: i64) -> DateTime {
        let wrap = |x: i64, lo: i64, n: i64| (x - lo + delta).rem_euclid(n) + lo;
        let d = v.date;
        match self {
            DateComponent::Year => DateTime::new(d.add_years(delta as i32), v.time),
            DateComponent::Month => DateTime::new(
                Date::clamped(d.year, wrap(d.month as i64, 1, 12) as u8, d.day),
                v.time,
            ),
            DateComponent::Day => DateTime::new(
                Date::clamped(
                    d.year,
                    d.month,
                    wrap(d.day as i64, 1, d.days_in_month() as i64) as u8,
                ),
                v.time,
            ),
            DateComponent::Hour => DateTime::new(
                d,
                Time {
                    hour: wrap(v.time.hour as i64, 0, 24) as u8,
                    ..v.time
                },
            ),
            DateComponent::Minute => DateTime::new(
                d,
                Time {
                    minute: wrap(v.time.minute as i64, 0, 60) as u8,
                    ..v.time
                },
            ),
        }
    }

    /// The value with this component set to `n`, when it exists.
    pub fn set(self, v: DateTime, n: i64) -> Option<DateTime> {
        let d = v.date;
        let t = v.time;
        Some(match self {
            DateComponent::Year => DateTime::new(Date::clamped(n.clamp(1, 9999) as i32, d.month, d.day), t),
            DateComponent::Month if (1..=12).contains(&n) => {
                DateTime::new(Date::clamped(d.year, n as u8, d.day), t)
            }
            DateComponent::Day if n >= 1 && n <= d.days_in_month() as i64 => {
                DateTime::new(Date::clamped(d.year, d.month, n as u8), t)
            }
            DateComponent::Hour if (0..24).contains(&n) => DateTime::new(d, Time { hour: n as u8, ..t }),
            DateComponent::Minute if (0..60).contains(&n) => DateTime::new(d, Time { minute: n as u8, ..t }),
            _ => return None,
        })
    }

    /// The largest value: past it, typing one more digit cannot fit.
    fn max(self) -> i64 {
        match self {
            DateComponent::Year => 9999,
            DateComponent::Month => 12,
            DateComponent::Day => 31,
            DateComponent::Hour => 23,
            DateComponent::Minute => 59,
        }
    }
}

/// The field of the date `value`: its children are the segments and the separators between them.
/// `label` names it to screen readers.
fn date_field(
    label: &str,
    selection: &Bind<DateTime>,
    components: DatePickerComponents,
    range: Option<(DateTime, DateTime)>,
    value: DateTime,
) -> Element {
    use DateComponent as C;
    let mut parts: Vec<Option<DateComponent>> = Vec::new();
    let mut children = Vec::new();
    let mut push = |p: Option<DateComponent>, text: String| {
        parts.push(p);
        children.push(Text(text));
    };
    if components.date {
        push(Some(C::Year), C::Year.text(value));
        push(None, "-".into());
        push(Some(C::Month), C::Month.text(value));
        push(None, "-".into());
        push(Some(C::Day), C::Day.text(value));
    }
    if components.date && components.hour_and_minute {
        push(None, " ".into());
    }
    if components.hour_and_minute {
        push(Some(C::Hour), C::Hour.text(value));
        push(None, ":".into());
        push(Some(C::Minute), C::Minute.text(value));
    }
    Element::new(
        DateFieldPrim {
            label: label.to_owned(),
            parts,
            value,
            range,
            set: selection.set.clone(),
        },
        children,
    )
}

/// The primitive of the field of a `DatePicker`.
#[derive(Clone)]
pub struct DateFieldPrim {
    /// The label of its picker.
    pub label: String,
    /// What each child shows: a component, or a separator (`None`).
    pub parts: Vec<Option<DateComponent>>,
    pub value: DateTime,
    pub range: Option<(DateTime, DateTime)>,
    pub set: Rc<dyn Fn(DateTime)>,
}

impl std::fmt::Debug for DateFieldPrim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DateFieldPrim")
            .field("parts", &self.parts)
            .field("value", &self.value)
            .finish()
    }
}

/// The state of the field of a `DatePicker`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DateFieldState {
    /// The segment picked (an index in the parts).
    pub selected: Option<usize>,
    /// The digits typed in it so far.
    pub typed: String,
    pub focused: bool,
    /// Where the segments are (by part), and the two arrows.
    rects: Vec<Rect>,
    /// The focus ring as it comes and goes (Abstract Waves).
    ring: super::waves_controls::Ring,
    up: Rect,
    down: Rect,
}

const ARROWS: f32 = 14.0;

impl DateFieldPrim {
    fn segments(&self) -> impl Iterator<Item = usize> + '_ {
        self.parts.iter().enumerate().filter_map(|(i, p)| p.map(|_| i))
    }

    /// The segment the arrows change when none is picked: the day, or the minute.
    fn default_segment(&self) -> Option<usize> {
        self.parts
            .iter()
            .position(|p| *p == Some(DateComponent::Day))
            .or_else(|| self.segments().last())
    }

    /// The segment after (or before) `i`.
    fn next(&self, i: Option<usize>, forward: bool) -> Option<usize> {
        let segs: Vec<usize> = self.segments().collect();
        let at = i.and_then(|i| segs.iter().position(|&s| s == i));
        match (at, forward) {
            (None, true) => segs.first().copied(),
            (None, false) => segs.last().copied(),
            (Some(k), true) => segs.get(k + 1).copied(),
            (Some(k), false) => k.checked_sub(1).and_then(|k| segs.get(k).copied()),
        }
    }

    fn commit(&self, v: DateTime) -> Option<Action> {
        let v = clamp(v, self.range);
        if v == self.value {
            return None;
        }
        let set = self.set.clone();
        Some(Action::new(move || set(v)))
    }

    fn step(&self, i: Option<usize>, delta: i64) -> Option<Action> {
        let c = self.parts.get(i?).copied().flatten()?;
        self.commit(c.step(self.value, delta))
    }
}

impl Primitive for DateFieldPrim {
    fn name(&self) -> &'static str {
        "DateField"
    }

    /// One field named by its picker, not a row of loose texts.
    fn accessibility(&self, _: &dyn Any, _: &crate::env::Environment) -> Option<crate::access::AccessInfo> {
        let mut shown = Vec::new();
        let has = |c| self.parts.contains(&Some(c));
        if has(DateComponent::Day) {
            shown.push(format_date(self.value.date));
        }
        if has(DateComponent::Hour) {
            let time = |c: DateComponent| c.text(self.value);
            shown.push(format!(
                "{}:{}",
                time(DateComponent::Hour),
                time(DateComponent::Minute)
            ));
        }
        let mut info = crate::access::AccessInfo::new(accesskit::Role::DateInput)
            .label(self.label.clone())
            .value(shown.join(" "));
        info.leaf = true;
        Some(info)
    }

    /// A date reads left to right in every language, with its arrows on the right.
    fn mirrors_children(&self) -> bool {
        false
    }

    fn create_state(&self) -> Box<dyn Any> {
        Box::<DateFieldState>::default()
    }

    fn update_env(&self, env: &mut crate::env::EnvironmentEdit<'_>) -> bool {
        env.foreground = Token::TextFieldText.into();
        super::ControlSize::apply(env);
        true
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, _p: Proposal) -> Size {
        let mut w = 0.0f32;
        let mut h = 0.0f32;
        for c in cx.children() {
            let s = cx.measure(c, Proposal::IDEAL);
            w += s.width;
            h = h.max(s.height);
        }
        let size = cx.env().control_size;
        Size::new(
            w + 2.0 * size.field_margin() + ARROWS,
            size.height().max(h + 2.0 * size.least_margin()),
        )
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let margin = cx.env().control_size.field_margin();
        let mut x = rect.x() + margin;
        let mut rects = Vec::new();
        for c in cx.children() {
            let s = cx.measure(c, Proposal::IDEAL);
            let r = Rect::new(x, rect.y() + (rect.height() - s.height) * 0.5, s.width, s.height);
            cx.place(c, r);
            rects.push(r);
            x += s.width;
        }
        let ax = rect.max_x() - ARROWS - margin * 0.5;
        let half = rect.height() * 0.5;
        cx.state_and_text::<DateFieldState, _>(|st, _, _| {
            st.rects = rects;
            st.up = Rect::new(ax, rect.y(), ARROWS, half);
            st.down = Rect::new(ax, rect.y() + half, ARROWS, half);
        });
    }

    fn paints_from_layout(&self) -> bool {
        true
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        let st = cx.state::<DateFieldState>().clone();
        let env = cx.env().clone();
        if env.waves_controls() {
            let ring = st.ring.shown(&env, st.focused);
            super::waves_controls::field(cx, rect, st.focused, ring, None);
        } else {
            let field = Shape::RoundedRectangle(CornerRadii::all(6.0));
            cx.list()
                .fill(field, rect, env.color(&Paint::from(Token::TextFieldBackground)));
            let border = if st.focused {
                Token::TextFieldAccent
            } else {
                Token::Separator
            };
            cx.list()
                .stroke(field, rect, env.color(&Paint::from(border)), 1.0);
        }
        if st.focused
            && let Some(r) = st.selected.and_then(|i| st.rects.get(i))
        {
            let sel = Rect::new(r.x() - 2.0, r.y() - 1.0, r.width() + 4.0, r.height() + 2.0);
            cx.list().fill(
                Shape::RoundedRectangle(CornerRadii::all(super::corners::fit(5.0, sel))),
                sel,
                env.color(&Paint::from(Token::Selection)),
            );
        }
        cx.paint_children();
        // The arrows: two small triangles, one above the other.
        let ink = env.color(&env.foreground).with_alpha(0.6);
        for (r, up) in [(st.up, true), (st.down, false)] {
            let c = Point::new(
                r.x() + r.width() * 0.5 - 2.0,
                r.y() + r.height() * 0.5 + if up { 1.0 } else { -1.0 },
            );
            let (dy, w) = (if up { -2.5 } else { 2.5 }, 3.5);
            let mut p = Path::new();
            p.move_to(Point::new(c.x - w, c.y - dy * 0.5));
            p.line_to(Point::new(c.x + w, c.y - dy * 0.5));
            p.line_to(Point::new(c.x, c.y + dy * 0.5 + dy * 0.5));
            p.close();
            cx.list()
                .fill_path(std::sync::Arc::new(p), ink, veka_graphics::FillRule::NonZero);
        }
    }

    fn hit_shape(&self) -> Option<Shape> {
        Some(Shape::Rectangle)
    }

    fn hit_children(&self) -> bool {
        false
    }

    fn focusable(&self) -> bool {
        true
    }

    fn tick(&self, cx: &mut EventCx<'_>) -> TickResult {
        let now = cx.now();
        let st = cx.state::<DateFieldState>();
        let focused = st.focused;
        TickResult {
            repaint: true,
            active: st.ring.step(focused, now),
            ..Default::default()
        }
    }

    fn focus_changed(&self, cx: &mut EventCx<'_>, focused: bool) -> EventResult {
        let motion = cx.env().waves_controls() && !cx.env().reduces_motion();
        let st = cx.state::<DateFieldState>();
        st.focused = focused;
        st.ring.start();
        st.typed.clear();
        if focused && st.selected.is_none() {
            st.selected = self.default_segment();
        }
        EventResult {
            repaint: true,
            animate: motion,
            ..Default::default()
        }
    }

    fn pointer(&self, cx: &mut EventCx<'_>, event: PointerEvent) -> EventResult {
        let PointerEvent::Down { position } = event else {
            return EventResult {
                handled: true,
                ..Default::default()
            };
        };
        let default = self.default_segment();
        let st = cx.state::<DateFieldState>();
        st.typed.clear();
        let mut action = None;
        if st.up.contains(position) || st.down.contains(position) {
            let delta = if st.up.contains(position) { 1 } else { -1 };
            let i = st.selected.or(default);
            st.selected = i;
            action = self.step(i, delta);
        } else if let Some(i) = self.segments().min_by(|&a, &b| {
            let d = |i: usize| {
                st.rects
                    .get(i)
                    .map_or(f32::MAX, |r| (r.center().x - position.x).abs())
            };
            d(a).total_cmp(&d(b))
        }) {
            st.selected = Some(i);
        }
        EventResult {
            handled: true,
            repaint: true,
            action,
            ..Default::default()
        }
    }

    fn key(&self, cx: &mut EventCx<'_>, event: &KeyEvent) -> EventResult {
        let default = self.default_segment();
        let st = cx.state::<DateFieldState>();
        let sel = st.selected.or(default);
        let mut r = EventResult {
            handled: true,
            repaint: true,
            ..Default::default()
        };
        match event.key {
            Key::ArrowUp => {
                st.typed.clear();
                st.selected = sel;
                r.action = self.step(sel, 1);
            }
            Key::ArrowDown => {
                st.typed.clear();
                st.selected = sel;
                r.action = self.step(sel, -1);
            }
            Key::ArrowLeft | Key::ArrowRight => {
                st.typed.clear();
                st.selected = self.next(sel, event.key == Key::ArrowRight).or(sel);
            }
            Key::Tab => {
                st.typed.clear();
                match self.next(sel, !event.modifiers.contains(veka_foundation::Modifiers::SHIFT)) {
                    Some(n) => st.selected = Some(n),
                    // Out of the last segment: Tab goes to the next view.
                    None => return EventResult::default(),
                }
            }
            Key::Character(ch) if ch.is_ascii_digit() => {
                let Some(i) = sel else {
                    return EventResult::default();
                };
                let Some(c) = self.parts[i] else {
                    return EventResult::default();
                };
                st.selected = Some(i);
                st.typed.push(ch);
                let n: i64 = st.typed.parse().unwrap_or(0);
                if let Some(v) = c.set(self.value, n) {
                    r.action = self.commit(v);
                }
                // Full, or one more digit could not fit: on to the next segment.
                if st.typed.len() >= c.digits() || n * 10 > c.max() {
                    st.typed.clear();
                    st.selected = self.next(Some(i), true).or(Some(i));
                }
            }
            _ => return EventResult::default(),
        }
        r
    }
}

// --- The calendar ------------------------------------------------------------------------------------

/// The children of the calendar of `month`: its title, the two arrows, the days of the week, then the days.
fn calendar_children(month: Date, selected: Option<Date>, today: Date, first: Weekday) -> Vec<Element> {
    let locale = crate::locale::current_locale();
    let months = crate::format::month_names(false, &locale);
    let days = crate::format::weekday_names(true, &locale);
    let mut name = months[(month.month.clamp(1, 12) - 1) as usize].clone();
    if let Some(first) = name.chars().next() {
        name = first.to_uppercase().chain(name.chars().skip(1)).collect();
    }
    let mut kids = vec![
        Text(crate::Verbatim(format!("{name} {}", month.year))).bold(),
        super::SystemImage("chevron.backward").foreground(Token::Accent),
        super::SystemImage("chevron.forward").foreground(Token::Accent),
    ];
    let mut d = first;
    for _ in 0..7 {
        kids.push(
            Text(crate::Verbatim(
                days[d.index() as usize]
                    .trim_end_matches('.')
                    .chars()
                    .take(2)
                    .collect::<String>(),
            ))
            .font(crate::env::Font::Caption)
            .foreground(Token::Foreground.secondary()),
        );
        d = d.next();
    }
    for day in 1..=month.days_in_month() {
        let date = Date { day, ..month };
        let t = Text(day.to_string());
        kids.push(if Some(date) == selected {
            t.foreground(Token::White).bold()
        } else if date == today {
            t.foreground(Token::Accent).bold()
        } else {
            t
        });
    }
    kids
}

/// The primitive of the calendar of a `DatePicker` (`Graphical`).
#[derive(Clone)]
pub struct CalendarPrim {
    /// The first day of the month shown.
    pub month: Date,
    pub selected: Option<Date>,
    pub today: Date,
    pub first_weekday: Weekday,
    pub range: Option<(Date, Date)>,
    pub on_pick: Rc<dyn Fn(Date)>,
    pub on_month: Rc<dyn Fn(Date)>,
}

impl std::fmt::Debug for CalendarPrim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CalendarPrim")
            .field("month", &self.month)
            .field("selected", &self.selected)
            .finish()
    }
}

/// The state of a calendar: where its days are.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CalendarState {
    pub days: Vec<Rect>,
    pub prev: Rect,
    pub next: Rect,
    pub hovered: Option<usize>,
    /// The day whose disk is drawn (month, day), and where the disk is while it slides to another day.
    shown: Option<Date>,
    glide: Option<Rect>,
    last: Option<f64>,
}

/// The disk of a day, in its cell.
fn day_disk(cell: Rect) -> Rect {
    let d = cell.height() - 2.0;
    cell.centered(Size::new(d, d))
}

const CELL: Size = Size::new(30.0, 26.0);
const TITLE: f32 = 26.0;
const WEEKDAYS: f32 = 20.0;

impl CalendarPrim {
    /// The column of the first day of the month.
    fn offset(&self) -> usize {
        (self.month.weekday().index() as i64 - self.first_weekday.index() as i64).rem_euclid(7) as usize
    }

    fn allowed(&self, d: Date) -> bool {
        self.range.is_none_or(|(lo, hi)| d >= lo && d <= hi)
    }
}

impl Primitive for CalendarPrim {
    fn name(&self) -> &'static str {
        "Calendar"
    }

    /// It mirrors itself: what it draws and takes clicks on follows its texts.
    fn mirrors_children(&self) -> bool {
        false
    }

    fn create_state(&self) -> Box<dyn Any> {
        Box::<CalendarState>::default()
    }

    fn size_that_fits(&self, _cx: &mut LayoutCx<'_>, _p: Proposal) -> Size {
        Size::new(7.0 * CELL.width, TITLE + WEEKDAYS + 6.0 * CELL.height)
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let kids = cx.children();
        let rtl = cx.env().layout_direction == crate::LayoutDirection::RightToLeft;
        // A cell of the left-to-right layout, where it shows.
        let shown = |r: Rect| {
            if rtl {
                Rect::new(2.0 * rect.center().x - r.max_x(), r.y(), r.width(), r.height())
            } else {
                r
            }
        };
        let put = |cx: &mut LayoutCx<'_>, c: crate::tree::NodeId, cell: Rect, center: bool| {
            let s = cx.measure(c, Proposal::IDEAL);
            let x = if center {
                cell.x() + (cell.width() - s.width) * 0.5
            } else if rtl {
                cell.max_x() - 4.0 - s.width
            } else {
                cell.x() + 4.0
            };
            let r = Rect::new(x, cell.y() + (cell.height() - s.height) * 0.5, s.width, s.height);
            cx.place(c, r);
        };
        let title = Rect::new(rect.x(), rect.y(), rect.width(), TITLE);
        let prev = shown(Rect::new(
            rect.max_x() - 2.0 * CELL.width,
            rect.y(),
            CELL.width,
            TITLE,
        ));
        let next = shown(Rect::new(rect.max_x() - CELL.width, rect.y(), CELL.width, TITLE));
        if kids.len() < 10 {
            return;
        }
        put(cx, kids[0], title, false);
        put(cx, kids[1], prev, true);
        put(cx, kids[2], next, true);
        for i in 0..7 {
            let cell = Rect::new(
                rect.x() + i as f32 * CELL.width,
                rect.y() + TITLE,
                CELL.width,
                WEEKDAYS,
            );
            put(cx, kids[3 + i], shown(cell), true);
        }
        let offset = self.offset();
        let mut days = Vec::new();
        for (k, &c) in kids[10..].iter().enumerate() {
            let slot = offset + k;
            let cell = Rect::new(
                rect.x() + (slot % 7) as f32 * CELL.width,
                rect.y() + TITLE + WEEKDAYS + (slot / 7) as f32 * CELL.height,
                CELL.width,
                CELL.height,
            );
            let cell = shown(cell);
            put(cx, c, cell, true);
            days.push(cell);
        }
        let month = self.month;
        let here = |d: Option<Date>| d.filter(|d| d.year == month.year && d.month == month.month);
        let selected = here(self.selected);
        let moves = cx.state_and_text::<CalendarState, _>(|st, _, env| {
            st.days = days;
            st.prev = prev;
            st.next = next;
            // Another day of the month: the disk slides there from the last one.
            let from = here(st.shown).filter(|_| st.shown != selected && selected.is_some());
            if let Some(from) = from.filter(|_| !env.reduces_motion()) {
                let at = st
                    .glide
                    .or(st.days.get(from.day as usize - 1).map(|r| day_disk(*r)));
                st.glide = at;
                st.last = None;
            } else if st.shown != selected {
                st.glide = None;
            }
            st.shown = selected;
            st.glide.is_some()
        });
        if moves {
            cx.request_tick();
        }
    }

    fn paints_from_layout(&self) -> bool {
        true
    }

    fn paint(&self, cx: &mut PaintCx<'_>, _rect: Rect) {
        let st = cx.state::<CalendarState>().clone();
        let env = cx.env().clone();
        let accent = env.color(&env.accent);
        for (k, r) in st.days.iter().enumerate() {
            let date = Date {
                day: k as u8 + 1,
                ..self.month
            };
            let disk = day_disk(*r);
            if Some(date) == self.selected {
                cx.list().fill(Shape::Circle, st.glide.unwrap_or(disk), accent);
            } else if st.hovered == Some(k) && self.allowed(date) {
                cx.list()
                    .fill(Shape::Circle, disk, env.color(&Paint::from(Token::Fill)));
            }
        }
        let kids = cx.children();
        for (i, &c) in kids.iter().enumerate() {
            let day_out = i >= 10 && {
                let date = Date {
                    day: (i - 9) as u8,
                    ..self.month
                };
                !self.allowed(date)
            };
            if day_out {
                // A day out of the range: drawn faded.
                cx.list()
                    .push(veka_graphics::DrawCommand::PushLayer { opacity: 0.35 });
                cx.paint_child(c);
                cx.list().push(veka_graphics::DrawCommand::PopLayer);
            } else {
                cx.paint_child(c);
            }
        }
    }

    fn tick(&self, cx: &mut EventCx<'_>) -> TickResult {
        let now = cx.now();
        let st = cx.state::<CalendarState>();
        let dt = (now - st.last.unwrap_or(now - 1.0 / 60.0)).clamp(0.0, 0.1) as f32;
        st.last = Some(now);
        let to = st
            .shown
            .and_then(|d| st.days.get(d.day as usize - 1))
            .map(|r| day_disk(*r));
        let active = match (&mut st.glide, to) {
            (Some(r), Some(to)) => super::controls::glide(r, to, dt),
            _ => false,
        };
        if !active {
            st.glide = None;
        }
        TickResult {
            repaint: true,
            active,
            ..Default::default()
        }
    }

    fn hit_shape(&self) -> Option<Shape> {
        Some(Shape::Rectangle)
    }

    fn hit_children(&self) -> bool {
        false
    }

    fn cursor_at(&self, _state: &dyn Any, _rect: Rect, _p: Point) -> Option<veka_foundation::Cursor> {
        None
    }

    fn focusable(&self) -> bool {
        true
    }

    fn key(&self, cx: &mut EventCx<'_>, event: &KeyEvent) -> EventResult {
        // Closed, it takes no key.
        if cx.rect().width() <= 0.0 || cx.rect().height() <= 0.0 {
            return EventResult::default();
        }
        let rtl = cx.env().layout_direction == crate::LayoutDirection::RightToLeft;
        let day = self.selected.unwrap_or(self.month);
        let to = match event.key {
            Key::ArrowLeft => day.add_days(if rtl { 1 } else { -1 }),
            Key::ArrowRight => day.add_days(if rtl { -1 } else { 1 }),
            Key::ArrowUp => day.add_days(-7),
            Key::ArrowDown => day.add_days(7),
            Key::PageUp => day.add_months(-1),
            Key::PageDown => day.add_months(1),
            Key::Enter => {
                return EventResult {
                    handled: true,
                    message: Some(Rc::new(super::DismissPresentation)),
                    ..Default::default()
                };
            }
            _ => return EventResult::default(),
        };
        let action = self.allowed(to).then(|| {
            let f = self.on_pick.clone();
            Action::new(move || f(to))
        });
        EventResult {
            handled: true,
            action,
            ..Default::default()
        }
    }

    fn pointer(&self, cx: &mut EventCx<'_>, event: PointerEvent) -> EventResult {
        let st = cx.state::<CalendarState>();
        let before = st.hovered;
        let mut action = None;
        match event {
            PointerEvent::Move { position, .. } => {
                st.hovered = st.days.iter().position(|r| r.contains(position));
            }
            PointerEvent::Leave => st.hovered = None,
            PointerEvent::Up { position, inside } if inside => {
                if st.prev.contains(position) || st.next.contains(position) {
                    let delta = if st.prev.contains(position) { -1 } else { 1 };
                    let m = self.month.add_months(delta);
                    let f = self.on_month.clone();
                    action = Some(Action::new(move || f(m)));
                } else if let Some(k) = st.days.iter().position(|r| r.contains(position)) {
                    let date = Date {
                        day: k as u8 + 1,
                        ..self.month
                    };
                    if self.allowed(date) {
                        let f = self.on_pick.clone();
                        action = Some(Action::new(move || f(date)));
                    }
                }
            }
            _ => {}
        }
        EventResult {
            handled: true,
            repaint: before != cx.state::<CalendarState>().hovered,
            action,
            ..Default::default()
        }
    }
}

//! Dates and times of day in local time, without a time zone: what a `DatePicker` shows and binds.
//!
//! [`Date`], [`Time`] and [`DateTime`] are plain values (a year, a month, a day…) with the calendar
//! (Gregorian, proleptic) computed here: leap years, the days of a month, the day of the week, « one
//! month after January 31 ». [`DateTime::now`] reads the local time from the system, or from the function
//! a host plugs in with [`set_local_now`].
//!
//! The features `chrono` and `jiff` add conversions (`From`) from and to the types of those crates; the
//! feature `timezones` adds [`DateTime::now_in`], the time in a zone of the IANA database (with `jiff`).

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

/// A day of the week.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Weekday {
    Monday,
    Tuesday,
    Wednesday,
    Thursday,
    Friday,
    Saturday,
    Sunday,
}

impl Weekday {
    pub const ALL: [Weekday; 7] = [
        Weekday::Monday,
        Weekday::Tuesday,
        Weekday::Wednesday,
        Weekday::Thursday,
        Weekday::Friday,
        Weekday::Saturday,
        Weekday::Sunday,
    ];

    /// From 0 (Monday) to 6 (Sunday).
    pub fn index(self) -> u8 {
        self as u8
    }

    /// The day `index` (0: Monday, 6: Sunday; taken modulo 7).
    pub fn from_index(index: i64) -> Weekday {
        Weekday::ALL[index.rem_euclid(7) as usize]
    }

    /// Its name in English (`"Monday"`).
    pub fn name(self) -> &'static str {
        [
            "Monday",
            "Tuesday",
            "Wednesday",
            "Thursday",
            "Friday",
            "Saturday",
            "Sunday",
        ][self as usize]
    }

    /// The short name, two letters (`"Mo"`), as above the columns of a calendar.
    pub fn short_name(self) -> &'static str {
        &self.name()[..2]
    }

    /// The day after.
    pub fn next(self) -> Weekday {
        Weekday::from_index(self as i64 + 1)
    }

    /// From its name in English, `"monday"` or `"mon"` (any case).
    pub fn from_name(name: &str) -> Option<Weekday> {
        let n = name.to_ascii_lowercase();
        Weekday::ALL
            .into_iter()
            .find(|d| d.name().to_ascii_lowercase() == n || d.name()[..3].to_ascii_lowercase() == n)
    }
}

/// The names of the months in English, from January.
pub const MONTH_NAMES: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// A leap year of the Gregorian calendar (2024, 2000; not 1900).
pub fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

/// The days of `month` (1 to 12) in `year`: 28 to 31.
pub fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

/// A day of the calendar: `Date::new(2026, 12, 12)`. Dates compare in the order of time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Date {
    pub year: i32,
    /// 1 to 12.
    pub month: u8,
    /// 1 to the days of the month.
    pub day: u8,
}

impl Date {
    /// The date, when it exists (`Date::new(2026, 2, 30)` is `None`).
    pub fn new(year: i32, month: u8, day: u8) -> Option<Date> {
        ((1..=12).contains(&month) && day >= 1 && day <= days_in_month(year, month)).then_some(Date {
            year,
            month,
            day,
        })
    }

    /// The date, its month and day brought into range (`(2026, 2, 30)` is February 28).
    pub fn clamped(year: i32, month: u8, day: u8) -> Date {
        let month = month.clamp(1, 12);
        Date {
            year,
            month,
            day: day.clamp(1, days_in_month(year, month)),
        }
    }

    /// The days since January 1, 1970 (negative before).
    pub fn days_since_epoch(self) -> i64 {
        // The algorithm `days_from_civil` of Howard Hinnant.
        let y = self.year as i64 - if self.month <= 2 { 1 } else { 0 };
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let m = self.month as i64;
        let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + self.day as i64 - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }

    /// The date `days` after January 1, 1970.
    pub fn from_days_since_epoch(days: i64) -> Date {
        // The algorithm `civil_from_days` of Howard Hinnant.
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = (doy - (153 * mp + 2) / 5 + 1) as u8;
        let month = if mp < 10 { mp + 3 } else { mp - 9 } as u8;
        let year = (yoe + era * 400 + if month <= 2 { 1 } else { 0 }) as i32;
        Date { year, month, day }
    }

    /// Its day of the week.
    pub fn weekday(self) -> Weekday {
        // January 1, 1970 was a Thursday (index 3).
        Weekday::from_index(self.days_since_epoch() + 3)
    }

    /// `days` later (earlier when negative).
    pub fn add_days(self, days: i64) -> Date {
        Date::from_days_since_epoch(self.days_since_epoch() + days)
    }

    /// `months` later, the day kept when it exists: one month after January 31 is the last day of
    /// February.
    pub fn add_months(self, months: i64) -> Date {
        let m = self.year as i64 * 12 + (self.month as i64 - 1) + months;
        let year = m.div_euclid(12) as i32;
        let month = (m.rem_euclid(12) + 1) as u8;
        Date::clamped(year, month, self.day)
    }

    /// `years` later (February 29 becomes February 28 in a common year).
    pub fn add_years(self, years: i32) -> Date {
        Date::clamped(self.year + years, self.month, self.day)
    }

    /// The first day of its month.
    pub fn first_of_month(self) -> Date {
        Date { day: 1, ..self }
    }

    /// The days of its month.
    pub fn days_in_month(self) -> u8 {
        days_in_month(self.year, self.month)
    }

    /// The days from `self` to `other` (negative when `other` is before).
    pub fn days_until(self, other: Date) -> i64 {
        other.days_since_epoch() - self.days_since_epoch()
    }

    /// The name of its month in English.
    pub fn month_name(self) -> &'static str {
        MONTH_NAMES[(self.month.clamp(1, 12) - 1) as usize]
    }

    /// Today, in local time.
    pub fn today() -> Date {
        DateTime::now().date
    }

    /// From `"2026-12-12"`.
    pub fn parse(text: &str) -> Option<Date> {
        let mut it = text.trim().splitn(3, '-');
        let (y, m, d) = (it.next()?, it.next()?, it.next()?);
        Date::new(y.parse().ok()?, m.parse().ok()?, d.parse().ok()?)
    }
}

impl fmt::Display for Date {
    /// `2026-12-12` (ISO 8601).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

impl Default for Date {
    /// January 1, 1970.
    fn default() -> Self {
        Date {
            year: 1970,
            month: 1,
            day: 1,
        }
    }
}

/// A time of day: `Time::new(14, 30, 0)`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Time {
    /// 0 to 23.
    pub hour: u8,
    /// 0 to 59.
    pub minute: u8,
    /// 0 to 59.
    pub second: u8,
}

impl Time {
    /// The time, when it exists.
    pub fn new(hour: u8, minute: u8, second: u8) -> Option<Time> {
        (hour < 24 && minute < 60 && second < 60).then_some(Time { hour, minute, second })
    }

    /// The seconds since midnight.
    pub fn seconds(self) -> u32 {
        self.hour as u32 * 3600 + self.minute as u32 * 60 + self.second as u32
    }

    /// The time `seconds` after midnight (taken modulo one day).
    pub fn from_seconds(seconds: i64) -> Time {
        let s = seconds.rem_euclid(86_400);
        Time {
            hour: (s / 3600) as u8,
            minute: (s / 60 % 60) as u8,
            second: (s % 60) as u8,
        }
    }

    /// From `"14:30"` or `"14:30:15"`.
    pub fn parse(text: &str) -> Option<Time> {
        let mut it = text.trim().split(':');
        let h = it.next()?.parse().ok()?;
        let m = it.next()?.parse().ok()?;
        let s = match it.next() {
            Some(s) => s.parse().ok()?,
            None => 0,
        };
        if it.next().is_some() {
            return None;
        }
        Time::new(h, m, s)
    }
}

impl fmt::Display for Time {
    /// `14:30`, or `14:30:15` when it has seconds.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.second == 0 {
            write!(f, "{:02}:{:02}", self.hour, self.minute)
        } else {
            write!(f, "{:02}:{:02}:{:02}", self.hour, self.minute, self.second)
        }
    }
}

/// A date and a time of day, in local time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DateTime {
    pub date: Date,
    pub time: Time,
}

impl DateTime {
    pub fn new(date: Date, time: Time) -> DateTime {
        DateTime { date, time }
    }

    /// Now, in local time: the host's function when it plugged one in ([`set_local_now`]), otherwise
    /// the system's clock and time zone.
    pub fn now() -> DateTime {
        if let Some(f) = LOCAL_NOW.with(|n| n.borrow().clone()) {
            return f();
        }
        system_now()
    }

    /// The seconds since January 1, 1970 at midnight (as if this time were UTC).
    pub fn seconds_since_epoch(self) -> i64 {
        self.date.days_since_epoch() * 86_400 + self.time.seconds() as i64
    }

    /// The date and time `seconds` after January 1, 1970 at midnight.
    pub fn from_seconds_since_epoch(seconds: i64) -> DateTime {
        DateTime {
            date: Date::from_days_since_epoch(seconds.div_euclid(86_400)),
            time: Time::from_seconds(seconds.rem_euclid(86_400)),
        }
    }

    /// `seconds` later (earlier when negative).
    pub fn add_seconds(self, seconds: i64) -> DateTime {
        DateTime::from_seconds_since_epoch(self.seconds_since_epoch() + seconds)
    }

    /// From `"2026-12-12T14:30"` (or a space instead of the `T`).
    pub fn parse(text: &str) -> Option<DateTime> {
        let text = text.trim();
        let (d, t) = text.split_once(['T', ' ']).unwrap_or((text, "00:00"));
        Some(DateTime {
            date: Date::parse(d)?,
            time: Time::parse(t)?,
        })
    }

    /// Now in the time zone `zone` of the IANA database (`"Europe/Paris"`), `None` when the zone is
    /// unknown.
    #[cfg(feature = "timezones")]
    pub fn now_in(zone: &str) -> Option<DateTime> {
        let tz = jiff::tz::TimeZone::get(zone).ok()?;
        Some(DateTime::from(tz.to_datetime(jiff::Timestamp::now())))
    }
}

impl fmt::Display for DateTime {
    /// `2026-12-12 14:30`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.date, self.time)
    }
}

/// The function that gives the local time: a host's, or a test's.
pub type LocalNowFn = Rc<dyn Fn() -> DateTime>;

thread_local! {
    static LOCAL_NOW: RefCell<Option<LocalNowFn>> = const { RefCell::new(None) };
}

/// Plugs in the function that gives the local time on this thread (`None`: the system's again). A
/// host gives its own (the time of its game); a test gives a fixed day.
pub fn set_local_now(f: Option<LocalNowFn>) {
    LOCAL_NOW.with(|n| *n.borrow_mut() = f);
}

/// The local time from the system's clock and time zone (UTC when the system does not say).
fn system_now() -> DateTime {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    sys::local(secs).unwrap_or_else(|| DateTime::from_seconds_since_epoch(secs))
}

#[cfg(unix)]
mod sys {
    use super::{Date, DateTime, Time};
    use std::ffi::{c_char, c_int, c_long};

    /// `struct tm` of glibc, musl and macOS: the same fields in the same order.
    #[repr(C)]
    struct Tm {
        sec: c_int,
        min: c_int,
        hour: c_int,
        mday: c_int,
        mon: c_int,
        year: c_int,
        wday: c_int,
        yday: c_int,
        isdst: c_int,
        gmtoff: c_long,
        zone: *const c_char,
    }

    unsafe extern "C" {
        fn localtime_r(time: *const i64, out: *mut Tm) -> *mut Tm;
    }

    pub(super) fn local(secs: i64) -> Option<DateTime> {
        let mut tm = Tm {
            sec: 0,
            min: 0,
            hour: 0,
            mday: 0,
            mon: 0,
            year: 0,
            wday: 0,
            yday: 0,
            isdst: 0,
            gmtoff: 0,
            zone: std::ptr::null(),
        };
        // SAFETY: both pointers point to values that live during the call; `localtime_r` writes `tm`.
        let r = unsafe { localtime_r(&secs, &mut tm) };
        if r.is_null() {
            return None;
        }
        Some(DateTime {
            date: Date::new(tm.year + 1900, (tm.mon + 1) as u8, tm.mday as u8)?,
            time: Time::new(tm.hour as u8, tm.min as u8, tm.sec.min(59) as u8)?,
        })
    }
}

#[cfg(windows)]
mod sys {
    use super::{Date, DateTime, Time};

    /// `SYSTEMTIME` of Win32.
    #[repr(C)]
    #[derive(Default)]
    struct SystemTime {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLocalTime(out: *mut SystemTime);
    }

    pub(super) fn local(_secs: i64) -> Option<DateTime> {
        let mut t = SystemTime::default();
        // SAFETY: `GetLocalTime` writes the structure it is given.
        unsafe { GetLocalTime(&mut t) };
        Some(DateTime {
            date: Date::new(t.year as i32, t.month as u8, t.day as u8)?,
            time: Time::new(t.hour as u8, t.minute as u8, t.second as u8)?,
        })
    }
}

#[cfg(not(any(unix, windows)))]
mod sys {
    pub(super) fn local(_secs: i64) -> Option<super::DateTime> {
        None
    }
}

// --- Conversions -------------------------------------------------------------------------------------

#[cfg(feature = "chrono")]
mod with_chrono {
    use super::{Date, DateTime, Time};
    use chrono::{Datelike, Timelike};

    impl From<chrono::NaiveDate> for Date {
        fn from(d: chrono::NaiveDate) -> Date {
            Date::clamped(d.year(), d.month() as u8, d.day() as u8)
        }
    }

    impl From<Date> for chrono::NaiveDate {
        fn from(d: Date) -> chrono::NaiveDate {
            chrono::NaiveDate::from_ymd_opt(d.year, d.month as u32, d.day as u32).unwrap_or_default()
        }
    }

    impl From<chrono::NaiveTime> for Time {
        fn from(t: chrono::NaiveTime) -> Time {
            Time::from_seconds(t.num_seconds_from_midnight() as i64)
        }
    }

    impl From<Time> for chrono::NaiveTime {
        fn from(t: Time) -> chrono::NaiveTime {
            chrono::NaiveTime::from_hms_opt(t.hour as u32, t.minute as u32, t.second as u32)
                .unwrap_or_default()
        }
    }

    impl From<chrono::NaiveDateTime> for DateTime {
        fn from(d: chrono::NaiveDateTime) -> DateTime {
            DateTime::new(d.date().into(), d.time().into())
        }
    }

    impl From<DateTime> for chrono::NaiveDateTime {
        fn from(d: DateTime) -> chrono::NaiveDateTime {
            chrono::NaiveDateTime::new(d.date.into(), d.time.into())
        }
    }
}

#[cfg(feature = "jiff")]
mod with_jiff {
    use super::{Date, DateTime, Time};

    impl From<jiff::civil::Date> for Date {
        fn from(d: jiff::civil::Date) -> Date {
            Date::clamped(d.year() as i32, d.month() as u8, d.day() as u8)
        }
    }

    impl From<Date> for jiff::civil::Date {
        fn from(d: Date) -> jiff::civil::Date {
            jiff::civil::Date::new(d.year as i16, d.month as i8, d.day as i8).unwrap_or_default()
        }
    }

    impl From<jiff::civil::Time> for Time {
        fn from(t: jiff::civil::Time) -> Time {
            Time {
                hour: t.hour() as u8,
                minute: t.minute() as u8,
                second: t.second() as u8,
            }
        }
    }

    impl From<Time> for jiff::civil::Time {
        fn from(t: Time) -> jiff::civil::Time {
            jiff::civil::Time::new(t.hour as i8, t.minute as i8, t.second as i8, 0).unwrap_or_default()
        }
    }

    impl From<jiff::civil::DateTime> for DateTime {
        fn from(d: jiff::civil::DateTime) -> DateTime {
            DateTime::new(d.date().into(), d.time().into())
        }
    }

    impl From<DateTime> for jiff::civil::DateTime {
        fn from(d: DateTime) -> jiff::civil::DateTime {
            jiff::civil::DateTime::from_parts(d.date.into(), d.time.into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar() {
        assert!(is_leap_year(2024) && is_leap_year(2000) && !is_leap_year(1900) && !is_leap_year(2026));
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2026, 2), 28);
        assert_eq!(Date::new(2026, 2, 29), None);
        let d = Date::new(2026, 12, 12).unwrap();
        assert_eq!(d.weekday(), Weekday::Saturday);
        assert_eq!(Date::new(1970, 1, 1).unwrap().weekday(), Weekday::Thursday);
        assert_eq!(Date::from_days_since_epoch(d.days_since_epoch()), d);
        assert_eq!(d.add_days(20), Date::new(2027, 1, 1).unwrap());
        assert_eq!(
            Date::new(2026, 1, 31).unwrap().add_months(1),
            Date::new(2026, 2, 28).unwrap()
        );
        assert_eq!(
            Date::new(2024, 2, 29).unwrap().add_years(1),
            Date::new(2025, 2, 28).unwrap()
        );
        assert_eq!(
            Date::new(2026, 1, 15).unwrap().add_months(-2),
            Date::new(2025, 11, 15).unwrap()
        );
        // Every day of four centuries comes back from its number.
        for n in -146_097..146_097 {
            let d = Date::from_days_since_epoch(n);
            assert_eq!(d.days_since_epoch(), n);
            assert!(Date::new(d.year, d.month, d.day).is_some());
        }
    }

    #[test]
    fn text_and_time() {
        assert_eq!(Date::parse("2026-12-12").unwrap().to_string(), "2026-12-12");
        assert_eq!(Time::parse("9:05").unwrap().to_string(), "09:05");
        assert_eq!(Time::parse("23:59:30").unwrap().to_string(), "23:59:30");
        assert_eq!(Time::parse("24:00"), None);
        let t = DateTime::parse("2026-12-31T23:30").unwrap();
        assert_eq!(t.add_seconds(3600).to_string(), "2027-01-01 00:30");
        assert_eq!(Weekday::from_name("sun"), Some(Weekday::Sunday));
        // The system's local time is a real date.
        let now = DateTime::now();
        assert!(now.date.year >= 2024);
        set_local_now(Some(Rc::new(|| DateTime::parse("2030-05-01 08:00").unwrap())));
        assert_eq!(Date::today(), Date::new(2030, 5, 1).unwrap());
        set_local_now(None);
    }
}

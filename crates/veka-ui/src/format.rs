//! Numbers, dates and lists written the way a country writes them, as Foundation's `FormatStyle`:
//! `1,234.5` in the United States, `1 234,5` in France, `1.234,5` in Germany.
//!
//! The core knows English, French and the separators of the common languages. A host plugs in the
//! formats of its system with [`set_locale_formatter`] (the app does it on macOS and Windows), which wins
//! for every locale it knows.

use std::cell::RefCell;
use std::rc::Rc;

use crate::date::{Date, DateTime, MONTH_NAMES, Time, Weekday};
use crate::locale::{Locale, current_locale};

/// How long a date is written, as `Date.FormatStyle.DateStyle`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DateStyle {
    /// `12/20/2026`, `20/12/2026`.
    #[default]
    Numeric,
    /// `Dec 20, 2026`, `20 déc. 2026`.
    Abbreviated,
    /// `December 20, 2026`, `20 décembre 2026`.
    Long,
    /// `Sunday, December 20, 2026`, `dimanche 20 décembre 2026`.
    Complete,
}

/// The formats of a system. Each method returns `None` to leave it to the core.
pub trait LocaleFormatter {
    /// `value` with `decimals` digits after the separator (as needed, up to 3, when `None`).
    fn decimal(&self, _value: f64, _decimals: Option<usize>, _locale: &Locale) -> Option<String> {
        None
    }
    fn date(&self, _date: Date, _style: DateStyle, _locale: &Locale) -> Option<String> {
        None
    }
    /// A time of day, with its seconds when `seconds`.
    fn time(&self, _time: Time, _seconds: bool, _locale: &Locale) -> Option<String> {
        None
    }
    /// The 12 names of the months, from January.
    fn month_names(&self, _short: bool, _locale: &Locale) -> Option<Vec<String>> {
        None
    }
    /// The 7 names of the days, from Monday.
    fn weekday_names(&self, _short: bool, _locale: &Locale) -> Option<Vec<String>> {
        None
    }
    /// The first day of the week (Sunday in the United States, Monday in France).
    fn first_weekday(&self, _locale: &Locale) -> Option<Weekday> {
        None
    }
    /// True when times are written with AM and PM.
    fn uses_12_hour_clock(&self, _locale: &Locale) -> Option<bool> {
        None
    }
}

thread_local! {
    static FORMATTER: RefCell<Option<Rc<dyn LocaleFormatter>>> = const { RefCell::new(None) };
}

/// Plugs in the formats of the system (`None`: the core's own).
pub fn set_locale_formatter(formatter: Option<Rc<dyn LocaleFormatter>>) {
    FORMATTER.with(|f| *f.borrow_mut() = formatter);
}

fn system<T>(f: impl FnOnce(&dyn LocaleFormatter) -> Option<T>) -> Option<T> {
    let formatter = FORMATTER.with(|s| s.borrow().clone())?;
    f(&*formatter)
}

/// The group and decimal separators of `locale`.
pub fn separators(locale: &Locale) -> (&'static str, &'static str) {
    let lang = locale.language_code();
    let region = locale.region_code();
    match lang {
        "de" | "fr" | "it" if matches!(region, Some("CH" | "LI")) => ("’", "."),
        "es" if matches!(region, Some("MX" | "US")) => (",", "."),
        "pt" if region == Some("PT") => ("\u{202F}", ","),
        // A narrow no-break space, as macOS and Windows write French numbers.
        "fr" | "nb" | "no" | "nn" | "sv" | "fi" | "cs" | "sk" | "pl" | "ru" | "uk" | "bg" | "hu" | "lt"
        | "lv" | "et" => ("\u{202F}", ","),
        "de" | "es" | "it" | "nl" | "da" | "tr" | "id" | "ro" | "hr" | "sl" | "sr" | "el" | "pt" | "ca"
        | "vi" => (".", ","),
        _ => (",", "."),
    }
}

fn group(digits: &str, sep: &str) -> String {
    let mut out = String::with_capacity(digits.len() + digits.len() / 3 * sep.len());
    let n = digits.len();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (n - i).is_multiple_of(3) {
            out.push_str(sep);
        }
        out.push(c);
    }
    out
}

/// A whole number: `1,234,567` (`1 234 567` in French). Numbers of four digits stay whole in Spanish
/// and Polish, as their systems write them.
pub fn format_integer(value: i64, locale: &Locale) -> String {
    if let Some(s) = system(|f| f.decimal(value as f64, Some(0), locale)) {
        return s;
    }
    let digits = value.unsigned_abs().to_string();
    let (sep, _) = separators(locale);
    let grouped = if digits.len() == 4 && matches!(locale.language_code(), "es" | "pl") {
        digits
    } else {
        group(&digits, sep)
    };
    if value < 0 { format!("-{grouped}") } else { grouped }
}

/// A number with `decimals` digits after the separator, or as many as needed up to 3 when `None`:
/// `3.14`, `3,14` in French.
pub fn format_decimal(value: f64, decimals: Option<usize>, locale: &Locale) -> String {
    if !value.is_finite() {
        return if value.is_nan() {
            "NaN".into()
        } else if value > 0.0 {
            "∞".into()
        } else {
            "-∞".into()
        };
    }
    if let Some(s) = system(|f| f.decimal(value, decimals, locale)) {
        return s;
    }
    let (sep, dec) = separators(locale);
    decimal_with(
        value,
        decimals,
        sep,
        dec,
        matches!(locale.language_code(), "es" | "pl"),
    )
}

/// `value` with the separators `group` and `dec` (`short_four`: `1234`, not `1 234`).
fn decimal_with(value: f64, decimals: Option<usize>, group_sep: &str, dec: &str, short_four: bool) -> String {
    let text = match decimals {
        Some(d) => format!("{:.*}", d, value.abs()),
        None => {
            let t = format!("{:.3}", value.abs());
            t.trim_end_matches('0').trim_end_matches('.').to_owned()
        }
    };
    let (int, frac) = text.split_once('.').unwrap_or((&text, ""));
    let int = if int.len() == 4 && short_four {
        int.to_owned()
    } else {
        group(int, group_sep)
    };
    let negative = value < 0.0 && text.chars().any(|c| c.is_ascii_digit() && c != '0');
    let mut out = String::new();
    if negative {
        out.push('-');
    }
    out.push_str(&int);
    if !frac.is_empty() {
        out.push_str(dec);
        out.push_str(frac);
    }
    out
}

fn french_like(locale: &Locale) -> bool {
    matches!(
        locale.language_code(),
        "fr" | "de" | "es" | "it" | "pt" | "nl" | "sv" | "nb" | "no" | "da" | "fi" | "pl" | "cs" | "ru"
    )
}

/// A fraction as a percentage: `0.25` gives `25%` (`25 %` in French).
pub fn format_percent(fraction: f64, decimals: Option<usize>, locale: &Locale) -> String {
    let n = format_decimal(fraction * 100.0, decimals.or(Some(0)), locale);
    if french_like(locale) && locale.language_code() != "nl" {
        format!("{n}\u{202F}%")
    } else {
        format!("{n}%")
    }
}

/// An amount in the currency `code` (ISO 4217): `$1,234.50`, `1 234,50 €`.
pub fn format_currency(amount: f64, code: &str, locale: &Locale) -> String {
    let symbol = match (code, locale.region_code()) {
        ("USD", Some("US") | None) => "$",
        ("USD", _) => "$US",
        ("EUR", _) => "€",
        ("GBP", _) => "£",
        ("JPY", _) => "¥",
        ("CHF", _) => "CHF",
        ("CAD", Some("CA")) => "$",
        ("CAD", _) => "$CA",
        _ => code,
    };
    let decimals = if code == "JPY" { 0 } else { 2 };
    let n = format_decimal(amount.abs(), Some(decimals), locale);
    let sign = if amount < 0.0 { "-" } else { "" };
    if french_like(locale) && locale.language_code() != "nl" {
        format!("{sign}{n}\u{a0}{symbol}")
    } else if symbol.chars().count() > 1 && symbol.chars().all(|c| c.is_ascii_uppercase()) {
        format!("{sign}{symbol}\u{a0}{n}")
    } else {
        format!("{sign}{symbol}{n}")
    }
}

const FR_MONTHS: [&str; 12] = [
    "janvier",
    "février",
    "mars",
    "avril",
    "mai",
    "juin",
    "juillet",
    "août",
    "septembre",
    "octobre",
    "novembre",
    "décembre",
];
const FR_MONTHS_SHORT: [&str; 12] = [
    "janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.", "déc.",
];
const FR_DAYS: [&str; 7] = [
    "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche",
];
const FR_DAYS_SHORT: [&str; 7] = ["lun.", "mar.", "mer.", "jeu.", "ven.", "sam.", "dim."];

/// The 12 names of the months in `locale`, from January (`short`: `Jan`, `janv.`).
pub fn month_names(short: bool, locale: &Locale) -> Vec<String> {
    if let Some(n) = system(|f| f.month_names(short, locale)).filter(|n| n.len() == 12) {
        return n;
    }
    match (locale.language_code(), short) {
        ("fr", false) => FR_MONTHS.iter().map(|s| s.to_string()).collect(),
        ("fr", true) => FR_MONTHS_SHORT.iter().map(|s| s.to_string()).collect(),
        (_, false) => MONTH_NAMES.iter().map(|s| s.to_string()).collect(),
        (_, true) => MONTH_NAMES.iter().map(|s| s[..3].to_string()).collect(),
    }
}

/// The 7 names of the days in `locale`, from Monday (`short`: `Mon`, `lun.`).
pub fn weekday_names(short: bool, locale: &Locale) -> Vec<String> {
    if let Some(n) = system(|f| f.weekday_names(short, locale)).filter(|n| n.len() == 7) {
        return n;
    }
    match (locale.language_code(), short) {
        ("fr", false) => FR_DAYS.iter().map(|s| s.to_string()).collect(),
        ("fr", true) => FR_DAYS_SHORT.iter().map(|s| s.to_string()).collect(),
        (_, false) => Weekday::ALL.iter().map(|d| d.name().to_string()).collect(),
        (_, true) => Weekday::ALL.iter().map(|d| d.name()[..3].to_string()).collect(),
    }
}

/// The first day of the week in `locale`: Sunday in the United States, Canada, Japan, Brazil…, Saturday
/// in most Arabic countries, Monday elsewhere.
pub fn first_weekday(locale: &Locale) -> Weekday {
    if let Some(d) = system(|f| f.first_weekday(locale)) {
        return d;
    }
    match locale.region_code() {
        Some(
            "US" | "CA" | "JP" | "BR" | "MX" | "IL" | "IN" | "KR" | "TW" | "HK" | "PH" | "ZA" | "AU" | "SA"
            | "PE" | "CO" | "AR",
        ) => Weekday::Sunday,
        Some("EG" | "AE" | "DZ" | "IQ" | "JO" | "KW" | "LY" | "OM" | "QA" | "SD" | "SY") => Weekday::Saturday,
        None if matches!(locale.language_code(), "en" | "ja" | "he" | "ko" | "zh") => Weekday::Sunday,
        _ => Weekday::Monday,
    }
}

/// True when `locale` writes times with AM and PM (the United States, Canada, India, Australia…).
pub fn uses_12_hour_clock(locale: &Locale) -> bool {
    if let Some(b) = system(|f| f.uses_12_hour_clock(locale)) {
        return b;
    }
    match locale.language_code() {
        "en" => !matches!(locale.region_code(), Some("GB" | "IE" | "NZ" | "ZA" | "150")),
        "hi" | "ar" | "ko" | "bn" | "ur" => true,
        _ => false,
    }
}

/// A date in `locale`: `12/20/2026`, `20/12/2026`, `December 20, 2026`, `20 décembre 2026`…
pub fn format_date(date: Date, style: DateStyle, locale: &Locale) -> String {
    if let Some(s) = system(|f| f.date(date, style, locale)) {
        return s;
    }
    let (y, m, d) = (date.year, date.month, date.day);
    let us = locale.language_code() == "en" && matches!(locale.region_code(), Some("US") | None);
    let iso = matches!(locale.language_code(), "ja" | "zh" | "ko" | "sv" | "lt" | "hu");
    match style {
        DateStyle::Numeric if us => format!("{m}/{d}/{y}"),
        DateStyle::Numeric if iso => format!("{y}-{m:02}-{d:02}"),
        DateStyle::Numeric if matches!(locale.language_code(), "de" | "ru" | "pl" | "cs" | "fi" | "nb") => {
            format!("{d:02}.{m:02}.{y}")
        }
        DateStyle::Numeric => format!("{d:02}/{m:02}/{y}"),
        DateStyle::Abbreviated | DateStyle::Long | DateStyle::Complete => {
            let short = style == DateStyle::Abbreviated;
            let month = &month_names(short, locale)[(m.clamp(1, 12) - 1) as usize];
            let body = if locale.language_code() == "en" && us {
                format!("{month} {d}, {y}")
            } else if locale.language_code() == "fr" {
                let day = if d == 1 { "1er".to_owned() } else { d.to_string() };
                format!("{day} {month} {y}")
            } else {
                format!("{d} {month} {y}")
            };
            if style == DateStyle::Complete {
                let day = &weekday_names(false, locale)[date.weekday().index() as usize];
                if locale.language_code() == "en" {
                    format!("{day}, {body}")
                } else {
                    format!("{day} {body}")
                }
            } else {
                body
            }
        }
    }
}

/// A time of day in `locale`: `2:30 PM`, `14:30`.
pub fn format_time(time: Time, seconds: bool, locale: &Locale) -> String {
    if let Some(s) = system(|f| f.time(time, seconds, locale)) {
        return s;
    }
    let sec = if seconds {
        format!(":{:02}", time.second)
    } else {
        String::new()
    };
    if uses_12_hour_clock(locale) {
        let h = match time.hour % 12 {
            0 => 12,
            h => h,
        };
        let ampm = if time.hour < 12 { "AM" } else { "PM" };
        format!("{h}:{:02}{sec}\u{202F}{ampm}", time.minute)
    } else {
        format!("{:02}:{:02}{sec}", time.hour, time.minute)
    }
}

/// A date and its time in `locale`: `12/20/2026, 2:30 PM`, `20/12/2026 14:30`.
pub fn format_date_time(value: DateTime, style: DateStyle, locale: &Locale) -> String {
    let date = format_date(value.date, style, locale);
    let time = format_time(value.time, false, locale);
    match locale.language_code() {
        "en" => format!("{date}, {time}"),
        "fr" if style != DateStyle::Numeric => format!("{date} à {time}"),
        _ => format!("{date} {time}"),
    }
}

/// A list joined the way `locale` writes it: `a, b, and c`, `a, b et c`.
pub fn format_list<S: AsRef<str>>(items: &[S], locale: &Locale) -> String {
    let and = match locale.language_code() {
        "fr" => "et",
        "de" => "und",
        "es" => "y",
        "it" => "e",
        "pt" => "e",
        "nl" => "en",
        "sv" | "da" | "nb" | "no" => "och",
        _ => "and",
    };
    match items {
        [] => String::new(),
        [a] => a.as_ref().to_owned(),
        [a, b] => format!("{} {and} {}", a.as_ref(), b.as_ref()),
        [init @ .., last] => {
            let head: Vec<&str> = init.iter().map(AsRef::as_ref).collect();
            let comma = if locale.language_code() == "en" { "," } else { "" };
            format!("{}{comma} {and} {}", head.join(", "), last.as_ref())
        }
    }
}

/// A duration in seconds as a clock: `1:05:09`, or `5:09` under one hour.
pub fn format_duration(seconds: f64) -> String {
    let s = seconds.abs().round() as u64;
    let sign = if seconds < -0.5 { "-" } else { "" };
    let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
    if h > 0 {
        format!("{sign}{h}:{m:02}:{s:02}")
    } else {
        format!("{sign}{m}:{s:02}")
    }
}

/// The formats a system gives for its own locale (what the app reads on macOS and Windows), used for
/// that locale only: another locale (`.locale(…)`) keeps the core's.
#[derive(Clone, Debug, PartialEq)]
pub struct SystemFormats {
    pub locale: Locale,
    pub decimal_separator: String,
    pub group_separator: String,
    /// From January.
    pub month_names: Vec<String>,
    pub month_short_names: Vec<String>,
    /// From Monday.
    pub weekday_names: Vec<String>,
    pub weekday_short_names: Vec<String>,
    pub first_weekday: Weekday,
    /// Numeric, abbreviated, long, complete (`d`, `dd`, `M`…`MMMM`, `y`, `yy`, `yyyy`, `EEE`, `EEEE`,
    /// text between `'`).
    pub date_patterns: [String; 4],
    /// Without and with seconds (`H`, `HH`, `h`, `hh`, `m`, `mm`, `s`, `ss`, `a`).
    pub time_patterns: [String; 2],
    pub am: String,
    pub pm: String,
}

impl SystemFormats {
    fn mine(&self, locale: &Locale) -> bool {
        self.locale == *locale
    }

    fn render(&self, pattern: &str, date: Option<Date>, time: Option<Time>) -> Option<String> {
        let mut out = String::new();
        let mut chars = pattern.chars().peekable();
        while let Some(c) = chars.next() {
            if c == '\'' {
                if chars.peek() == Some(&'\'') {
                    chars.next();
                    out.push('\'');
                    continue;
                }
                for q in chars.by_ref() {
                    if q == '\'' {
                        break;
                    }
                    out.push(q);
                }
                continue;
            }
            if !c.is_ascii_alphabetic() {
                out.push(c);
                continue;
            }
            let mut n = 1;
            while chars.peek() == Some(&c) {
                chars.next();
                n += 1;
            }
            let pick = |names: &[String], i: usize| names.get(i).cloned();
            let text = match c {
                'd' => {
                    let d = date?.day;
                    if n >= 2 { format!("{d:02}") } else { d.to_string() }
                }
                'M' | 'L' => {
                    let m = date?.month;
                    let i = (m.clamp(1, 12) - 1) as usize;
                    match n {
                        1 => m.to_string(),
                        2 => format!("{m:02}"),
                        3 => pick(&self.month_short_names, i)?,
                        _ => pick(&self.month_names, i)?,
                    }
                }
                'y' | 'u' => {
                    let y = date?.year;
                    if n == 2 {
                        format!("{:02}", y.rem_euclid(100))
                    } else {
                        y.to_string()
                    }
                }
                'E' | 'c' | 'e' => {
                    let i = date?.weekday().index() as usize;
                    if n >= 4 {
                        pick(&self.weekday_names, i)?
                    } else {
                        pick(&self.weekday_short_names, i)?
                    }
                }
                'H' | 'k' => {
                    let h = time?.hour;
                    if n >= 2 { format!("{h:02}") } else { h.to_string() }
                }
                'h' | 'K' => {
                    let h = match time?.hour % 12 {
                        0 if c == 'h' => 12,
                        h => h,
                    };
                    if n >= 2 { format!("{h:02}") } else { h.to_string() }
                }
                'm' => {
                    let m = time?.minute;
                    if n >= 2 { format!("{m:02}") } else { m.to_string() }
                }
                's' => {
                    let s = time?.second;
                    if n >= 2 { format!("{s:02}") } else { s.to_string() }
                }
                'a' | 'b' | 'B' => {
                    if time?.hour < 12 {
                        self.am.clone()
                    } else {
                        self.pm.clone()
                    }
                }
                // Eras, zones, quarters…: not written.
                _ => String::new(),
            };
            out.push_str(&text);
        }
        let out = out.trim().to_owned();
        (!out.is_empty()).then_some(out)
    }
}

impl LocaleFormatter for SystemFormats {
    fn decimal(&self, value: f64, decimals: Option<usize>, locale: &Locale) -> Option<String> {
        self.mine(locale).then(|| {
            decimal_with(
                value,
                decimals,
                &self.group_separator,
                &self.decimal_separator,
                false,
            )
        })
    }
    fn date(&self, date: Date, style: DateStyle, locale: &Locale) -> Option<String> {
        let i = match style {
            DateStyle::Numeric => 0,
            DateStyle::Abbreviated => 1,
            DateStyle::Long => 2,
            DateStyle::Complete => 3,
        };
        self.mine(locale)
            .then(|| self.render(&self.date_patterns[i], Some(date), None))
            .flatten()
    }
    fn time(&self, time: Time, seconds: bool, locale: &Locale) -> Option<String> {
        self.mine(locale)
            .then(|| self.render(&self.time_patterns[seconds as usize], None, Some(time)))
            .flatten()
    }
    fn month_names(&self, short: bool, locale: &Locale) -> Option<Vec<String>> {
        self.mine(locale).then(|| {
            if short {
                self.month_short_names.clone()
            } else {
                self.month_names.clone()
            }
        })
    }
    fn weekday_names(&self, short: bool, locale: &Locale) -> Option<Vec<String>> {
        self.mine(locale).then(|| {
            if short {
                self.weekday_short_names.clone()
            } else {
                self.weekday_names.clone()
            }
        })
    }
    fn first_weekday(&self, locale: &Locale) -> Option<Weekday> {
        self.mine(locale).then_some(self.first_weekday)
    }
    fn uses_12_hour_clock(&self, locale: &Locale) -> Option<bool> {
        if !self.mine(locale) {
            return None;
        }
        let mut quoted = false;
        let twelve = self.time_patterns[0].chars().any(|c| {
            if c == '\'' {
                quoted = !quoted;
            }
            !quoted && (c == 'h' || c == 'a' || c == 'K')
        });
        Some(twelve)
    }
}

/// The formats of the locale of the view being evaluated, as SwiftUI's `.formatted()`:
/// `Text(Formatted::number(3.5))`, `Text(Formatted::date(day, DateStyle::Long))`.
pub struct Formatted;

impl Formatted {
    pub fn integer(value: i64) -> String {
        format_integer(value, &current_locale())
    }
    pub fn number(value: f64) -> String {
        format_decimal(value, None, &current_locale())
    }
    pub fn decimal(value: f64, decimals: usize) -> String {
        format_decimal(value, Some(decimals), &current_locale())
    }
    pub fn percent(fraction: f64) -> String {
        format_percent(fraction, None, &current_locale())
    }
    pub fn currency(amount: f64, code: &str) -> String {
        format_currency(amount, code, &current_locale())
    }
    pub fn date(date: Date, style: DateStyle) -> String {
        format_date(date, style, &current_locale())
    }
    pub fn time(time: Time) -> String {
        format_time(time, false, &current_locale())
    }
    pub fn date_time(value: DateTime, style: DateStyle) -> String {
        format_date_time(value, style, &current_locale())
    }
    pub fn list<S: AsRef<str>>(items: &[S]) -> String {
        format_list(items, &current_locale())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers() {
        let us = Locale::new("en-US");
        let fr = Locale::new("fr-FR");
        let de = Locale::new("de-DE");
        assert_eq!(format_integer(1234567, &us), "1,234,567");
        assert_eq!(format_integer(-1234567, &fr), "-1\u{202F}234\u{202F}567");
        assert_eq!(format_decimal(1234.5, Some(2), &de), "1.234,50");
        assert_eq!(format_decimal(5.43219, None, &fr), "5,432");
        assert_eq!(format_decimal(2.0, None, &us), "2");
        assert_eq!(format_decimal(-0.0001, Some(2), &us), "0.00");
        assert_eq!(format_integer(1234, &Locale::new("es-ES")), "1234");
        assert_eq!(format_percent(0.25, None, &fr), "25\u{202F}%");
        assert_eq!(format_percent(0.25, None, &us), "25%");
        assert_eq!(format_currency(1234.5, "EUR", &fr), "1\u{202F}234,50\u{a0}€");
        assert_eq!(format_currency(-3.0, "USD", &us), "-$3.00");
        assert_eq!(format_decimal(1234.5, Some(1), &Locale::new("pt-BR")), "1.234,5");
        assert_eq!(format_decimal(1234.5, Some(1), &Locale::new("de-CH")), "1’234.5");
    }

    #[test]
    fn dates() {
        let day = Date::new(2026, 12, 20).unwrap();
        let us = Locale::new("en-US");
        let fr = Locale::new("fr-FR");
        assert_eq!(format_date(day, DateStyle::Numeric, &us), "12/20/2026");
        assert_eq!(format_date(day, DateStyle::Numeric, &fr), "20/12/2026");
        assert_eq!(format_date(day, DateStyle::Long, &us), "December 20, 2026");
        assert_eq!(
            format_date(day, DateStyle::Complete, &fr),
            "dimanche 20 décembre 2026"
        );
        assert_eq!(
            format_date(Date::new(2026, 2, 1).unwrap(), DateStyle::Abbreviated, &fr),
            "1er févr. 2026"
        );
        let t = Time::new(14, 5, 0).unwrap();
        assert_eq!(format_time(t, false, &us), "2:05\u{202F}PM");
        assert_eq!(format_time(t, false, &fr), "14:05");
        assert_eq!(first_weekday(&us), Weekday::Sunday);
        assert_eq!(first_weekday(&fr), Weekday::Monday);
    }

    #[test]
    fn lists_and_durations() {
        assert_eq!(format_list(&["a", "b", "c"], &Locale::new("en")), "a, b, and c");
        assert_eq!(format_list(&["a", "b", "c"], &Locale::new("fr")), "a, b et c");
        assert_eq!(format_duration(3909.0), "1:05:09");
        assert_eq!(format_duration(309.0), "5:09");
    }

    struct Fixed;
    impl LocaleFormatter for Fixed {
        fn decimal(&self, _: f64, _: Option<usize>, _: &Locale) -> Option<String> {
            Some("system".into())
        }
    }

    #[test]
    fn system_formats_render_patterns() {
        let f = SystemFormats {
            locale: Locale::new("de-DE"),
            decimal_separator: ",".into(),
            group_separator: ".".into(),
            month_names: MONTH_NAMES.iter().map(|s| format!("M-{s}")).collect(),
            month_short_names: MONTH_NAMES.iter().map(|s| s[..3].to_string()).collect(),
            weekday_names: Weekday::ALL.iter().map(|d| d.name().to_string()).collect(),
            weekday_short_names: Weekday::ALL.iter().map(|d| d.name()[..2].to_string()).collect(),
            first_weekday: Weekday::Monday,
            date_patterns: [
                "dd.MM.yy".into(),
                "d. MMM y".into(),
                "d. MMMM y".into(),
                "EEEE, d. MMMM y 'um'".into(),
            ],
            time_patterns: ["h:mm a".into(), "HH:mm:ss".into()],
            am: "AM".into(),
            pm: "PM".into(),
        };
        let de = Locale::new("de-DE");
        let day = Date::new(2026, 12, 20).unwrap();
        assert_eq!(f.date(day, DateStyle::Numeric, &de).unwrap(), "20.12.26");
        assert_eq!(
            f.date(day, DateStyle::Complete, &de).unwrap(),
            "Sunday, 20. M-December 2026 um"
        );
        assert_eq!(
            f.time(Time::new(0, 5, 9).unwrap(), false, &de).unwrap(),
            "12:05 PM".replace("PM", "AM")
        );
        assert_eq!(
            f.time(Time::new(13, 5, 9).unwrap(), true, &de).unwrap(),
            "13:05:09"
        );
        assert_eq!(f.uses_12_hour_clock(&de), Some(true));
        assert_eq!(f.decimal(1234.5, Some(1), &de).unwrap(), "1.234,5");
        assert_eq!(f.decimal(1.0, None, &Locale::new("fr")), None);
    }

    #[test]
    fn system_formatter_wins() {
        set_locale_formatter(Some(Rc::new(Fixed)));
        assert_eq!(format_integer(5, &Locale::new("fr")), "system");
        set_locale_formatter(None);
        assert_eq!(format_integer(5, &Locale::new("fr")), "5");
    }
}

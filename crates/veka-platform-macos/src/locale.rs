//! The language and formats of the system, from `NSLocale` and `NSDateFormatter`.

use objc2::rc::Retained;
use objc2_foundation::{NSArray, NSCalendar, NSDateFormatter, NSDateFormatterStyle, NSLocale, NSString};
use veka_platform::LocaleInfo;

fn strings(a: &NSArray<NSString>) -> Vec<String> {
    (0..a.count()).map(|i| a.objectAtIndex(i).to_string()).collect()
}

/// From Sunday first (as Foundation gives them) to Monday first.
fn monday_first(mut days: Vec<String>) -> Vec<String> {
    if days.len() == 7 {
        days.rotate_left(1);
    }
    days
}

fn pattern(locale: &NSLocale, date: NSDateFormatterStyle, time: NSDateFormatterStyle) -> String {
    let f = NSDateFormatter::new();
    f.setLocale(Some(locale));
    f.setDateStyle(date);
    f.setTimeStyle(time);
    f.dateFormat().to_string()
}

/// The language and formats chosen in System Settings > General > Language & Region.
pub fn read_locale() -> LocaleInfo {
    let locale: Retained<NSLocale> = NSLocale::autoupdatingCurrentLocale();
    let f = NSDateFormatter::new();
    f.setLocale(Some(&locale));
    let none = NSDateFormatterStyle::NoStyle;
    let first = NSCalendar::autoupdatingCurrentCalendar().firstWeekday();
    LocaleInfo {
        identifier: locale.localeIdentifier().to_string().replace('_', "-"),
        decimal_separator: locale.decimalSeparator().to_string(),
        group_separator: locale.groupingSeparator().to_string(),
        month_names: strings(&f.standaloneMonthSymbols()),
        month_short_names: strings(&f.shortMonthSymbols()),
        weekday_names: monday_first(strings(&f.weekdaySymbols())),
        weekday_short_names: monday_first(strings(&f.shortWeekdaySymbols())),
        // Foundation: 1 is Sunday.
        first_weekday: ((first as u8).wrapping_add(5)) % 7,
        date_patterns: [
            pattern(&locale, NSDateFormatterStyle::ShortStyle, none),
            pattern(&locale, NSDateFormatterStyle::MediumStyle, none),
            pattern(&locale, NSDateFormatterStyle::LongStyle, none),
            pattern(&locale, NSDateFormatterStyle::FullStyle, none),
        ],
        time_patterns: [
            pattern(&locale, none, NSDateFormatterStyle::ShortStyle),
            pattern(&locale, none, NSDateFormatterStyle::MediumStyle),
        ],
        am: f.AMSymbol().to_string(),
        pm: f.PMSymbol().to_string(),
    }
}

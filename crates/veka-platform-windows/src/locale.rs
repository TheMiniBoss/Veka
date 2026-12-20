//! The language and formats of the system, from `GetLocaleInfoEx`.

use veka_platform::LocaleInfo;
use windows::Win32::Globalization::{
    GetLocaleInfoEx, GetUserDefaultLocaleName, LOCALE_IFIRSTDAYOFWEEK, LOCALE_S1159, LOCALE_S2359,
    LOCALE_SABBREVDAYNAME1, LOCALE_SABBREVMONTHNAME1, LOCALE_SDAYNAME1, LOCALE_SDECIMAL, LOCALE_SLONGDATE,
    LOCALE_SMONTHNAME1, LOCALE_SSHORTDATE, LOCALE_SSHORTTIME, LOCALE_STHOUSAND, LOCALE_STIMEFORMAT,
};
use windows::core::PCWSTR;

/// A value of the user's locale (`LOCALE_NAME_USER_DEFAULT`).
fn info(lctype: u32) -> String {
    let mut buf = [0u16; 128];
    // SAFETY: a null name is the user's locale; the buffer is ours and its length given.
    let n = unsafe { GetLocaleInfoEx(PCWSTR::null(), lctype, Some(&mut buf)) };
    let n = (n.max(1) as usize - 1).min(buf.len());
    String::from_utf16_lossy(&buf[..n])
}

fn range(first: u32, count: u32) -> Vec<String> {
    (0..count).map(|i| info(first + i)).collect()
}

/// A picture of Windows (`dddd d MMMM yyyy`, `HH:mm tt`) in the patterns of `LocaleInfo` (`EEEE`, `a`).
fn pattern(windows: &str) -> String {
    let mut out = String::new();
    let mut chars = windows.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\'' {
            out.push(c);
            for q in chars.by_ref() {
                out.push(q);
                if q == '\'' {
                    break;
                }
            }
            continue;
        }
        let mut n = 1;
        while chars.peek() == Some(&c) {
            chars.next();
            n += 1;
        }
        match (c, n) {
            ('d', 3) => out.push_str("EEE"),
            ('d', n) if n >= 4 => out.push_str("EEEE"),
            ('t', _) => out.push('a'),
            ('g', _) => {}
            _ => out.extend(std::iter::repeat_n(c, n)),
        }
    }
    out.trim().to_owned()
}

/// The long date without its day of the week (`dddd d MMMM yyyy` gives `d MMMM yyyy`).
fn without_weekday(p: &str) -> String {
    let s = p.replace("EEEE", "").replace("EEE", "");
    s.trim_matches(|c: char| c == ',' || c == ' ').to_owned()
}

/// The language and formats chosen in Settings > Time & language > Language & region.
pub fn read_locale() -> LocaleInfo {
    let mut name = [0u16; 85];
    // SAFETY: the buffer is ours and its length given.
    let n = unsafe { GetUserDefaultLocaleName(&mut name) };
    let identifier = String::from_utf16_lossy(&name[..(n.max(1) as usize - 1).min(name.len())]);
    let complete = pattern(&info(LOCALE_SLONGDATE));
    let long = without_weekday(&complete);
    LocaleInfo {
        identifier,
        decimal_separator: info(LOCALE_SDECIMAL),
        group_separator: info(LOCALE_STHOUSAND),
        month_names: range(LOCALE_SMONTHNAME1, 12),
        month_short_names: range(LOCALE_SABBREVMONTHNAME1, 12),
        // Windows: from Monday.
        weekday_names: range(LOCALE_SDAYNAME1, 7),
        weekday_short_names: range(LOCALE_SABBREVDAYNAME1, 7),
        first_weekday: info(LOCALE_IFIRSTDAYOFWEEK).parse().unwrap_or(0),
        date_patterns: [
            pattern(&info(LOCALE_SSHORTDATE)),
            long.replace("MMMM", "MMM"),
            long,
            complete,
        ],
        time_patterns: [
            pattern(&info(LOCALE_SSHORTTIME)),
            pattern(&info(LOCALE_STIMEFORMAT)),
        ],
        am: info(LOCALE_S1159),
        pm: info(LOCALE_S2359),
    }
}

//! The language and region of the interface, as Foundation's `Locale`, the direction it reads in, and the
//! plural rules of each language (CLDR).

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use crate::element::Element;
use crate::env::Environment;
use crate::primitive::Primitive;
use crate::views::EnvironmentKey;

/// A language and its region, by its BCP 47 identifier: `Locale::new("fr-FR")`, `"en-US"`, `"ar"`.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Locale(Rc<str>);

impl Locale {
    /// `"fr_FR"` and `"fr-FR"` are the same locale.
    pub fn new(identifier: &str) -> Self {
        let id = identifier.trim().replace('_', "-");
        // `fr-FR@calendar=…`, `en-US.UTF-8`: only the language and region matter here.
        let id = id.split(['@', '.']).next().unwrap_or("").to_owned();
        Locale(Rc::from(if id.is_empty() { "en-US" } else { id.as_str() }))
    }

    /// The locale of the system, given by the host app (`en-US` until then).
    pub fn current() -> Self {
        SYSTEM.with(|s| s.borrow().clone())
    }

    pub fn identifier(&self) -> &str {
        &self.0
    }

    /// The language: `"fr"` for `fr-FR`.
    pub fn language_code(&self) -> &str {
        self.0.split('-').next().unwrap_or("en")
    }

    /// The region: `Some("FR")` for `fr-FR`.
    pub fn region_code(&self) -> Option<&str> {
        self.0.split('-').skip(1).find(|p| {
            p.len() == 2 && p.chars().all(|c| c.is_ascii_alphabetic())
                || p.len() == 3 && p.chars().all(|c| c.is_ascii_digit())
        })
    }

    /// Right to left for Arabic, Hebrew, Persian, Urdu and a few others.
    pub fn layout_direction(&self) -> LayoutDirection {
        match self.language_code() {
            "ar" | "he" | "iw" | "fa" | "ur" | "ps" | "sd" | "ug" | "yi" | "dv" | "ckb" => {
                LayoutDirection::RightToLeft
            }
            _ => LayoutDirection::LeftToRight,
        }
    }

    /// The plural category of `n` in this language (« 1 fichier », « 2 fichiers »).
    pub fn plural_category(&self, n: f64) -> PluralCategory {
        plural_category(self.language_code(), n)
    }
}

impl Default for Locale {
    fn default() -> Self {
        Locale::current()
    }
}

impl fmt::Debug for Locale {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Locale({})", self.0)
    }
}

impl fmt::Display for Locale {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

thread_local! {
    static SYSTEM: RefCell<Locale> = RefCell::new(Locale(Rc::from("en-US")));
}

/// The locale of the system (the host app reads it from the platform). Views built after this use it.
pub fn set_system_locale(locale: Locale) {
    SYSTEM.with(|s| *s.borrow_mut() = locale);
}

/// The locale of the view being evaluated: the one put above by `.locale(…)`, otherwise the system's.
pub fn current_locale() -> Locale {
    Environment::get::<LocaleKey>().unwrap_or_else(Locale::current)
}

/// Which way the interface reads, as SwiftUI's `LayoutDirection`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LayoutDirection {
    #[default]
    LeftToRight,
    RightToLeft,
}

/// The plural categories of CLDR.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PluralCategory {
    Zero,
    One,
    Two,
    Few,
    Many,
    Other,
}

impl PluralCategory {
    /// `"zero"`, `"one"`, `"two"`, `"few"`, `"many"`, `"other"` (the keys of a `.vktrad` or `.xcstrings`).
    pub fn name(self) -> &'static str {
        match self {
            PluralCategory::Zero => "zero",
            PluralCategory::One => "one",
            PluralCategory::Two => "two",
            PluralCategory::Few => "few",
            PluralCategory::Many => "many",
            PluralCategory::Other => "other",
        }
    }
}

/// The cardinal plural rules of CLDR for the common languages (others: `other`, as Chinese or Japanese).
pub fn plural_category(language: &str, n: f64) -> PluralCategory {
    use PluralCategory::*;
    let abs = n.abs();
    let int = abs.trunc();
    let i = int as u64;
    let has_fraction = abs.fract() != 0.0;
    // `v = 0`: no visible fraction digits.
    let v0 = !has_fraction;
    let m10 = i % 10;
    let m100 = i % 100;
    match language {
        "ja" | "zh" | "ko" | "th" | "vi" | "id" | "ms" | "lo" | "my" | "km" => Other,
        "fr" | "pt" | "hy" | "kab" => {
            if int == 0.0 || int == 1.0 {
                One
            } else if v0 && i != 0 && i.is_multiple_of(1_000_000) {
                Many
            } else {
                Other
            }
        }
        "ru" | "uk" | "be" => {
            if !v0 {
                Other
            } else if m10 == 1 && m100 != 11 {
                One
            } else if (2..=4).contains(&m10) && !(12..=14).contains(&m100) {
                Few
            } else {
                Many
            }
        }
        "pl" => {
            if !v0 {
                Other
            } else if i == 1 {
                One
            } else if (2..=4).contains(&m10) && !(12..=14).contains(&m100) {
                Few
            } else {
                Many
            }
        }
        "cs" | "sk" => {
            if !v0 {
                Many
            } else if i == 1 {
                One
            } else if (2..=4).contains(&i) {
                Few
            } else {
                Other
            }
        }
        "ar" => {
            if has_fraction {
                Other
            } else if i == 0 {
                Zero
            } else if i == 1 {
                One
            } else if i == 2 {
                Two
            } else if (3..=10).contains(&m100) {
                Few
            } else if (11..=99).contains(&m100) {
                Many
            } else {
                Other
            }
        }
        "he" | "iw" => {
            if v0 && i == 1 {
                One
            } else if v0 && i == 2 {
                Two
            } else {
                Other
            }
        }
        "ro" => {
            if v0 && i == 1 {
                One
            } else if !v0 || i == 0 || (1..=19).contains(&m100) {
                Few
            } else {
                Other
            }
        }
        "lt" => {
            if has_fraction {
                Many
            } else if m10 == 1 && !(11..=19).contains(&m100) {
                One
            } else if (2..=9).contains(&m10) && !(11..=19).contains(&m100) {
                Few
            } else {
                Other
            }
        }
        "lv" => {
            if m10 == 0 || (11..=19).contains(&m100) {
                Zero
            } else if m10 == 1 && m100 != 11 {
                One
            } else {
                Other
            }
        }
        "ga" => match i {
            1 if v0 => One,
            2 if v0 => Two,
            3..=6 if v0 => Few,
            7..=10 if v0 => Many,
            _ => Other,
        },
        "cy" => match i {
            0 if v0 => Zero,
            1 if v0 => One,
            2 if v0 => Two,
            3 if v0 => Few,
            6 if v0 => Many,
            _ => Other,
        },
        // English, German, Dutch, Swedish, Italian, Spanish… : one for exactly 1.
        _ => {
            if v0 && i == 1 {
                One
            } else if language == "es" || language == "it" || language == "ca" {
                if v0 && i != 0 && i.is_multiple_of(1_000_000) {
                    Many
                } else {
                    Other
                }
            } else {
                Other
            }
        }
    }
}

/// The key of `.locale(…)`, read while views are evaluated (translations, formats).
pub struct LocaleKey;

impl EnvironmentKey for LocaleKey {
    type Value = Option<Locale>;
    fn default_value() -> Self::Value {
        None
    }
    fn same(a: &Self::Value, b: &Self::Value) -> bool {
        a == b
    }
}

/// Stands where [`LocaleKey`] is put by a chosen locale (see [`Element::parent_locale`]).
struct NoLocaleKey;

impl EnvironmentKey for NoLocaleKey {
    type Value = ();
    fn default_value() -> Self::Value {}
}

/// `.locale(…)` and `.layout_direction(…)` in the environment.
#[derive(Clone, Debug, PartialEq)]
pub enum LocalePrim {
    Locale(Locale),
    Direction(LayoutDirection),
    /// `.locale("")` in `.vk`: the parent's.
    Inherit,
}

impl Primitive for LocalePrim {
    fn name(&self) -> &'static str {
        match self {
            LocalePrim::Locale(_) | LocalePrim::Inherit => "locale",
            LocalePrim::Direction(_) => "layoutDirection",
        }
    }

    fn update_env(&self, env: &mut crate::env::EnvironmentEdit<'_>) -> bool {
        match self {
            LocalePrim::Locale(l) => {
                env.layout_direction = l.layout_direction();
                env.locale = l.clone();
            }
            LocalePrim::Direction(d) => env.layout_direction = *d,
            LocalePrim::Inherit => return false,
        }
        true
    }
}

impl Element {
    /// The views inside this one speak `locale`: their texts are translated, their numbers and dates
    /// formatted, and they read right to left for Arabic or Hebrew. As `.environment(\.locale, …)`.
    pub fn locale(self, locale: Locale) -> Element {
        self.wrap(LocalePrim::Locale(locale.clone()))
            .environment::<LocaleKey>(Some(locale))
    }

    /// The language of the parent, with the same views around as [`Element::locale`], so that going from
    /// one to the other keeps the views inside, with what they hold.
    pub(crate) fn parent_locale(self) -> Element {
        self.wrap(LocalePrim::Inherit).environment::<NoLocaleKey>(())
    }

    /// The views inside this one read in `direction`, as `.environment(\.layoutDirection, …)`.
    pub fn layout_direction(self, direction: LayoutDirection) -> Element {
        self.wrap(LocalePrim::Direction(direction))
    }
}

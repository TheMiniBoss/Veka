//! Translated texts, as SwiftUI's `LocalizedStringKey` and string catalogs.
//!
//! The translations of an app are a `.vktrad` file: the JSON of Apple's `.xcstrings` (a source language,
//! one entry per text, a translation per language with its state, plural variations), under Veka's own
//! extension. `Text("Hello")` shows the translation of `"Hello"` in the language of the view, if the
//! catalog has one, otherwise `"Hello"`. `Text(Verbatim(name))` never looks.
//!
//! A text with values names them by their kind: `%lld` for a whole number, `%lf` for a number, `%@` for a
//! text (`%1$@`, `%2$lld` to change their order in a translation). Its translation can depend on the
//! plural category of its first number, in each language (« 1 fichier », « 2 fichiers »).

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;
use std::sync::LazyLock;

use serde_json::Value;

use crate::locale::{Locale, PluralCategory, current_locale};

/// A translation: a text, or one per plural category.
#[derive(Clone, Debug, PartialEq)]
pub enum Translation {
    Text(String),
    Plural(HashMap<String, String>),
}

/// A catalog of translations, read from a `.vktrad` (or `.xcstrings`) file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StringCatalog {
    pub source_language: String,
    /// Key → language (`"fr"`, `"fr-CA"`) → translation.
    pub strings: HashMap<String, HashMap<String, Translation>>,
}

fn unit_value(v: &Value) -> Option<String> {
    let unit = v.get("stringUnit")?;
    let value = unit.get("value")?.as_str()?;
    (!value.is_empty()).then(|| value.to_owned())
}

impl StringCatalog {
    /// The catalog of a `.vktrad` (or `.xcstrings`) text.
    pub fn parse(json: &str) -> Result<Self, String> {
        let v: Value = serde_json::from_str(json).map_err(|e| format!("not a valid catalog: {e}"))?;
        let source_language = v
            .get("sourceLanguage")
            .and_then(Value::as_str)
            .unwrap_or("en")
            .to_owned();
        let mut strings = HashMap::new();
        if let Some(entries) = v.get("strings").and_then(Value::as_object) {
            for (key, entry) in entries {
                let mut langs = HashMap::new();
                if let Some(locs) = entry.get("localizations").and_then(Value::as_object) {
                    for (lang, loc) in locs {
                        let t = if let Some(plural) =
                            loc.pointer("/variations/plural").and_then(Value::as_object)
                        {
                            let forms: HashMap<String, String> = plural
                                .iter()
                                .filter_map(|(cat, u)| Some((cat.clone(), unit_value(u)?)))
                                .collect();
                            if forms.is_empty() {
                                continue;
                            }
                            Translation::Plural(forms)
                        } else if let Some(text) = unit_value(loc) {
                            Translation::Text(text)
                        } else {
                            continue;
                        };
                        langs.insert(lang.replace('_', "-"), t);
                    }
                }
                strings.insert(key.clone(), langs);
            }
        }
        Ok(StringCatalog {
            source_language,
            strings,
        })
    }

    /// The catalog of the file `path`.
    pub fn load(path: impl AsRef<Path>) -> Result<Self, String> {
        let path = path.as_ref();
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::parse(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// Whether it translates anything in the language of `locale`.
    fn speaks(&self, locale: &Locale) -> bool {
        self.strings.values().any(|langs| {
            langs.contains_key(locale.identifier()) || langs.contains_key(locale.language_code())
        })
    }

    /// The translation of `key` for `locale`: its exact language (`fr-CA`), then its language (`fr`).
    pub fn translation(&self, key: &str, locale: &Locale) -> Option<&Translation> {
        let langs = self.strings.get(key)?;
        langs
            .get(locale.identifier())
            .or_else(|| langs.get(locale.language_code()))
    }

    /// The languages it has translations for.
    pub fn languages(&self) -> Vec<String> {
        let mut out: Vec<String> = self.strings.values().flat_map(|l| l.keys().cloned()).collect();
        out.sort();
        out.dedup();
        out
    }
}

/// A catalog, with the table it belongs to (`None`: the app's own).
type TableCatalog = (Option<Rc<str>>, Rc<StringCatalog>);

thread_local! {
    /// Each catalog, with the table it belongs to (`None`: the app's own).
    static CATALOGS: RefCell<Vec<TableCatalog>> = const { RefCell::new(Vec::new()) };
}

/// Adds the translations of `catalog` (a later catalog wins for the same text).
pub fn add_string_catalog(catalog: StringCatalog) {
    CATALOGS.with(|c| c.borrow_mut().insert(0, (None, Rc::new(catalog))));
}

/// Adds the translations of `catalog` to the table `table`: only the views under `.string_table(table)`
/// read them, and those views read no other catalog. An app that shows another app (an editor and the
/// preview of the app it edits) keeps its own texts apart from the other's.
pub fn add_string_catalog_to(table: &str, catalog: StringCatalog) {
    CATALOGS.with(|c| {
        c.borrow_mut()
            .insert(0, (Some(Rc::from(table)), Rc::new(catalog)))
    });
}

/// The key of `.string_table(…)`: the table of catalogs the views read their translations from.
pub struct StringTableKey;

impl crate::views::EnvironmentKey for StringTableKey {
    type Value = Option<Rc<str>>;
    fn default_value() -> Self::Value {
        None
    }
}

impl crate::Element {
    /// The views inside this one read their translations from the catalogs of `table` (added with
    /// [`add_string_catalog_to`]); `None`: from the app's own catalogs.
    pub fn string_table(self, table: Option<&str>) -> crate::Element {
        self.environment::<StringTableKey>(table.map(Rc::from))
    }
}

/// Runs `f` in the language of a view: its locale (`Environment::get::<LocaleKey>()`) and its string table
/// (`Environment::get::<StringTableKey>()`), both read while the view is built. For the actions of a view,
/// which run later.
pub fn with_language<R>(locale: Option<Locale>, table: Option<Rc<str>>, f: impl FnOnce() -> R) -> R {
    use crate::views::data_flow::with_value;
    with_value::<crate::LocaleKey, _>(locale, || with_value::<StringTableKey, _>(table, f))
}

/// Forgets every catalog.
pub fn clear_string_catalogs() {
    CATALOGS.with(|c| c.borrow_mut().clear());
}

/// True once a catalog is loaded.
pub fn has_string_catalogs() -> bool {
    CATALOGS.with(|c| !c.borrow().is_empty())
}

fn find(key: &str, locale: &Locale) -> Option<Translation> {
    let table = crate::env::Environment::get::<StringTableKey>();
    CATALOGS.with(|c| {
        let catalogs = c.borrow();
        catalogs
            .iter()
            .filter(|(t, _)| *t == table)
            .find_map(|(_, cat)| cat.translation(key, locale).cloned())
            .or_else(|| {
                let text = FRAMEWORK.translation(key, locale)?;
                // Only in an app translated in this language, or one line would be alone in it.
                let speaks = catalogs.iter().any(|(_, cat)| cat.speaks(locale));
                speaks.then(|| text.clone())
            })
    })
}

/// The texts the framework writes itself (`ContentUnavailableView::search`), as the system's strings in
/// SwiftUI: an app translated in a language gets them in it without entries of its own, which would win.
static FRAMEWORK: LazyLock<StringCatalog> = LazyLock::new(|| {
    StringCatalog::parse(include_str!("framework.vktrad")).expect("the framework's catalog reads")
});

/// A value put in a translated text.
#[derive(Clone, Debug, PartialEq)]
pub enum FormatArg {
    Int(i64),
    Float(f64),
    Text(String),
}

impl FormatArg {
    /// Its specifier in a key: `%lld`, `%lf`, `%@`.
    pub fn specifier(&self) -> &'static str {
        match self {
            FormatArg::Int(_) => "%lld",
            FormatArg::Float(_) => "%lf",
            FormatArg::Text(_) => "%@",
        }
    }

    fn number(&self) -> Option<f64> {
        match self {
            FormatArg::Int(i) => Some(*i as f64),
            FormatArg::Float(f) => Some(*f),
            FormatArg::Text(_) => None,
        }
    }
}

impl From<i64> for FormatArg {
    fn from(v: i64) -> Self {
        FormatArg::Int(v)
    }
}
impl From<i32> for FormatArg {
    fn from(v: i32) -> Self {
        FormatArg::Int(v.into())
    }
}
impl From<usize> for FormatArg {
    fn from(v: usize) -> Self {
        FormatArg::Int(v as i64)
    }
}
impl From<u32> for FormatArg {
    fn from(v: u32) -> Self {
        FormatArg::Int(v.into())
    }
}
impl From<f64> for FormatArg {
    fn from(v: f64) -> Self {
        FormatArg::Float(v)
    }
}
impl From<f32> for FormatArg {
    fn from(v: f32) -> Self {
        FormatArg::Float(v.into())
    }
}
impl From<&str> for FormatArg {
    fn from(v: &str) -> Self {
        FormatArg::Text(v.to_owned())
    }
}
impl From<String> for FormatArg {
    fn from(v: String) -> Self {
        FormatArg::Text(v)
    }
}

/// Puts `args` in `pattern`: `%@`, `%lld`, `%ld`, `%d`, `%lf`, `%f`, `%.2f`, `%1$@`… and `%%`.
pub fn format_pattern(pattern: &str, args: &[FormatArg], locale: &Locale) -> String {
    let mut out = String::with_capacity(pattern.len() + 16);
    let mut next = 0;
    let mut chars = pattern.char_indices().peekable();
    while let Some((_, c)) = chars.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        if chars.peek().is_some_and(|&(_, c)| c == '%') {
            chars.next();
            out.push('%');
            continue;
        }
        // `%1$…`: a position.
        let mut spec = String::new();
        while let Some(&(_, c)) = chars.peek() {
            spec.push(c);
            chars.next();
            if c.is_ascii_alphabetic() && c != 'l' || c == '@' {
                break;
            }
        }
        let (index, rest) = match spec.split_once('$') {
            Some((n, rest)) => (
                n.parse::<usize>().ok().map(|n| n.saturating_sub(1)),
                rest.to_owned(),
            ),
            None => (None, spec.clone()),
        };
        let i = index.unwrap_or_else(|| {
            next += 1;
            next - 1
        });
        let Some(arg) = args.get(i) else {
            out.push('%');
            out.push_str(&spec);
            continue;
        };
        let decimals = rest.split_once('.').and_then(|(_, d)| {
            d.trim_end_matches(|c: char| c.is_ascii_alphabetic())
                .parse::<usize>()
                .ok()
        });
        match arg {
            FormatArg::Text(t) => out.push_str(t),
            FormatArg::Int(n) => out.push_str(&crate::format::format_integer(*n, locale)),
            FormatArg::Float(f) => out.push_str(&crate::format::format_decimal(*f, decimals, locale)),
        }
    }
    out
}

thread_local! {
    static UNTRANSLATED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Runs `f` with no text translated: what it builds shows its texts as they are (the title of a
/// `Button(name)` worked out by the code, as SwiftUI's `Button(_: StringProtocol)`).
pub fn untranslated<R>(f: impl FnOnce() -> R) -> R {
    let before = UNTRANSLATED.with(|u| u.replace(true));
    let r = f();
    UNTRANSLATED.with(|u| u.set(before));
    r
}

/// The translation of `key` for the view being evaluated, `None` if no catalog has one.
pub fn translation(key: &str) -> Option<String> {
    if !has_string_catalogs() || UNTRANSLATED.with(std::cell::Cell::get) {
        return None;
    }
    let locale = current_locale();
    match find(key, &locale)? {
        Translation::Text(t) => Some(t),
        Translation::Plural(forms) => forms.get("other").cloned(),
    }
}

/// `key` translated for the view being evaluated, with `args` put in it (the plural form chosen by the
/// first number). Without a translation, `key` itself with the values.
pub fn localized_format(key: &str, args: &[FormatArg]) -> String {
    localized_format_in(key, args, &current_locale())
}

/// The same, in `locale`.
pub fn localized_format_in(key: &str, args: &[FormatArg], locale: &Locale) -> String {
    let pattern = match find(key, locale) {
        Some(Translation::Text(t)) => t,
        Some(Translation::Plural(forms)) => {
            let n = args.iter().find_map(FormatArg::number).unwrap_or(0.0);
            let cat = locale.plural_category(n);
            let exact = (n == 0.0).then(|| forms.get("zero")).flatten();
            exact
                .or_else(|| forms.get(cat.name()))
                .or_else(|| forms.get(PluralCategory::Other.name()))
                .cloned()
                .unwrap_or_else(|| key.to_owned())
        }
        None => key.to_owned(),
    };
    format_pattern(&pattern, args, locale)
}

/// A text to translate with values in it, as SwiftUI's interpolated `LocalizedStringKey`:
/// `Text(LocalizedStringKey::new("%lld files").arg(n))`.
#[derive(Clone, Debug, PartialEq)]
pub struct LocalizedStringKey {
    pub key: String,
    pub args: Vec<FormatArg>,
}

impl LocalizedStringKey {
    pub fn new(key: impl Into<String>) -> Self {
        LocalizedStringKey {
            key: key.into(),
            args: Vec::new(),
        }
    }

    /// Adds the next value (`%lld`, `%lf` or `%@` in the key).
    pub fn arg(mut self, value: impl Into<FormatArg>) -> Self {
        self.args.push(value.into());
        self
    }

    /// The text in the language of the view being evaluated.
    pub fn resolve(&self) -> String {
        localized_format(&self.key, &self.args)
    }
}

/// A text shown as it is, never translated, as SwiftUI's `Text(verbatim:)`: `Text(Verbatim(name))`.
#[derive(Clone, Debug, PartialEq)]
pub struct Verbatim<S>(pub S);

/// A text the framework itself shows, where the system would translate it: the app's catalogs first, then
/// the few translations Veka has.
pub(crate) fn system_string(key: &str) -> String {
    if let Some(t) = translation(key) {
        return t;
    }
    let french = match key {
        "Learn Spelling" => "Apprendre l’orthographe",
        "Ignore Spelling" => "Ignorer l’orthographe",
        "No Guesses Found" => "Aucune suggestion",
        _ => return key.to_owned(),
    };
    if current_locale().language_code() == "fr" {
        french.to_owned()
    } else {
        key.to_owned()
    }
}

/// `text` translated for the view being evaluated, or `text` itself.
pub(crate) fn localized(text: String) -> String {
    translation(&text).unwrap_or(text)
}

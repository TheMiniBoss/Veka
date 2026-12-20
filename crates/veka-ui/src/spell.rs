//! Spell checking of text fields (`.spell_checking(true)`): the app plugs in the checker of the system
//! (`NSSpellChecker`, `ISpellChecker`); the fields underline the words it does not know in red, and a
//! right click on one offers its corrections.

use std::cell::RefCell;
use std::collections::HashSet;
use std::ops::Range;
use std::rc::Rc;

/// A spell checker, for the language of the app.
pub trait SpellChecker {
    /// The byte ranges of the words of `text` not known in `language` (`"fr-FR"`, `"en"`).
    fn check(&self, text: &str, language: &str) -> Vec<Range<usize>>;
    /// Words `word` may have been meant to be, best first.
    fn suggestions(&self, word: &str, language: &str) -> Vec<String>;
    /// Adds `word` to the dictionary of the user.
    fn learn(&self, word: &str);
}

thread_local! {
    static CHECKER: RefCell<Option<Rc<dyn SpellChecker>>> = const { RefCell::new(None) };
    /// "Ignore Spelling": known for the rest of the session.
    static IGNORED: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    /// Changes when a word is learned or ignored: the fields check again.
    static GENERATION: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Changes when the checker or its words change.
pub fn generation() -> u64 {
    GENERATION.with(|g| g.get())
}

fn bump() {
    GENERATION.with(|g| g.set(g.get() + 1));
}

/// Plugs in the spell checker of this thread (`None`: none, the fields check nothing).
pub fn set_spell_checker(checker: Option<Rc<dyn SpellChecker>>) {
    CHECKER.with(|c| *c.borrow_mut() = checker);
    bump();
}

/// The spell checker plugged in.
pub fn spell_checker() -> Option<Rc<dyn SpellChecker>> {
    CHECKER.with(|c| c.borrow().clone())
}

/// The language the fields are checked in: the app's.
fn language() -> String {
    crate::locale::current_locale().identifier().to_owned()
}

/// The misspelled words of `text`, without the ignored ones; nothing without a checker.
pub fn misspelled(text: &str) -> Vec<Range<usize>> {
    let Some(checker) = spell_checker() else {
        return Vec::new();
    };
    let mut ranges = checker.check(text, &language());
    IGNORED.with(|i| {
        let i = i.borrow();
        ranges.retain(|r| text.get(r.clone()).is_some_and(|w| !i.contains(w)));
    });
    ranges
}

/// Corrections for `word`.
pub fn suggestions(word: &str) -> Vec<String> {
    spell_checker().map_or_else(Vec::new, |c| c.suggestions(word, &language()))
}

/// Adds `word` to the dictionary of the user.
pub fn learn_spelling(word: &str) {
    if let Some(c) = spell_checker() {
        c.learn(word);
    }
    // Known now, also when the system takes a while to learn it.
    ignore_spelling(word);
}

/// Stops underlining `word` until the app quits.
pub fn ignore_spelling(word: &str) {
    IGNORED.with(|i| i.borrow_mut().insert(word.to_owned()));
    bump();
}

/// A misspelled word under a right click, with what to do with it.
#[derive(Clone)]
pub struct SpellTarget {
    pub word: String,
    pub suggestions: Vec<String>,
    /// Puts a correction in place of the word, in the bound text.
    pub replace: Rc<dyn Fn(&str)>,
}

impl std::fmt::Debug for SpellTarget {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SpellTarget")
            .field("word", &self.word)
            .field("suggestions", &self.suggestions)
            .finish()
    }
}

/// How a field tells the menu of `.spell_checking` which word a right click was on.
#[derive(Clone)]
pub struct SpellMenu {
    /// Set at once: a misspelled word is under the click (the menu opens only then).
    pub hit: Rc<std::cell::Cell<bool>>,
    /// Called after the event with the word (`None`: none).
    pub target: Rc<dyn Fn(Option<SpellTarget>)>,
}

impl std::fmt::Debug for SpellMenu {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SpellMenu")
    }
}

impl PartialEq for SpellMenu {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.hit, &other.hit) && Rc::ptr_eq(&self.target, &other.target)
    }
}

/// A plain checker for the tests: the words of its list are known, the others are not.
#[derive(Debug, Default)]
pub struct WordListChecker {
    words: RefCell<HashSet<String>>,
}

impl WordListChecker {
    pub fn new<I, S>(words: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        WordListChecker {
            words: RefCell::new(words.into_iter().map(|w| w.into().to_lowercase()).collect()),
        }
    }
}

/// The words of `text` (letters and inner apostrophes), as byte ranges.
pub fn words(text: &str) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut start = None;
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        let next_is_letter = chars.peek().is_some_and(|(_, n)| n.is_alphabetic());
        let in_word = c.is_alphabetic() || (start.is_some() && (c == '\'' || c == '’') && next_is_letter);
        match (in_word, start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                out.push(s..i);
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start {
        out.push(s..text.len());
    }
    out
}

impl SpellChecker for WordListChecker {
    fn check(&self, text: &str, _language: &str) -> Vec<Range<usize>> {
        let words = self.words.borrow();
        self::words(text)
            .into_iter()
            .filter(|r| !words.contains(&text[r.clone()].to_lowercase()))
            .collect()
    }

    fn suggestions(&self, word: &str, _language: &str) -> Vec<String> {
        // The known words one letter away (changed, added, removed, or two swapped).
        let w: Vec<char> = word.to_lowercase().chars().collect();
        let near = |k: &[char]| {
            let (a, b) = if w.len() >= k.len() {
                (&w[..], k)
            } else {
                (k, &w[..])
            };
            if a.len() - b.len() > 1 {
                return false;
            }
            let p = a.iter().zip(b).take_while(|(x, y)| x == y).count();
            if a.len() == b.len() {
                let swapped =
                    p + 1 < a.len() && a[p] == b[p + 1] && a[p + 1] == b[p] && a[p + 2..] == b[p + 2..];
                swapped || a[p + 1..] == b[p + 1..]
            } else {
                a[p + 1..] == b[p..]
            }
        };
        let mut out: Vec<String> = self
            .words
            .borrow()
            .iter()
            .filter(|k| {
                let k: Vec<char> = k.chars().collect();
                k != w && near(&k)
            })
            .cloned()
            .collect();
        out.sort();
        out
    }

    fn learn(&self, word: &str) {
        self.words.borrow_mut().insert(word.to_lowercase());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_keep_inner_apostrophes() {
        let t = "L'été, don't stop… 42";
        let w: Vec<&str> = words(t).into_iter().map(|r| &t[r]).collect();
        assert_eq!(w, ["L'été", "don't", "stop"]);
    }

    #[test]
    fn the_list_checker_finds_and_corrects() {
        let c = WordListChecker::new(["hello", "world", "help"]);
        let t = "Hello wrold";
        assert_eq!(c.check(t, "en"), vec![6..11]);
        assert_eq!(c.suggestions("helo", "en"), ["hello", "help"]);
        assert_eq!(c.suggestions("wrold", "en"), ["world"]);
        c.learn("wrold");
        assert!(c.check(t, "en").is_empty());
    }
}

//! Spell checking with `NSSpellChecker`, in the language asked when the system has it.

use std::ops::Range;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool};
use objc2::{class, msg_send};
use objc2_foundation::{NSArray, NSNotFound, NSRange, NSString};

/// The strings of `array`.
fn strings(array: &NSArray<NSString>) -> Vec<String> {
    (0..array.count())
        .map(|i| array.objectAtIndex(i).to_string())
        .collect()
}

fn checker() -> Retained<AnyObject> {
    // SAFETY: a class method that gives the shared checker.
    unsafe { msg_send![class!(NSSpellChecker), sharedSpellChecker] }
}

/// The language of `NSSpellChecker` for `language` (`"fr-FR"` → `"fr_FR"`, else `"fr"`), if it has it.
fn ns_language(checker: &AnyObject, language: &str) -> Option<Retained<NSString>> {
    // SAFETY: an array of NSString.
    let available: Retained<NSArray<NSString>> = unsafe { msg_send![checker, availableLanguages] };
    let available = strings(&available);
    let full = language.replace('-', "_");
    let short = full.split('_').next().unwrap_or("").to_owned();
    [full, short]
        .into_iter()
        .find(|l| !l.is_empty() && available.contains(l))
        .map(|l| NSString::from_str(&l))
}

/// The byte of `text` at the UTF-16 offset `u`.
fn byte_at(text: &str, u: usize) -> usize {
    let mut units = 0;
    for (i, c) in text.char_indices() {
        if units >= u {
            return i;
        }
        units += c.len_utf16();
    }
    text.len()
}

/// The byte ranges of the words of `text` the system does not know in `language`.
pub fn spell_check(text: &str, language: &str) -> Vec<Range<usize>> {
    let checker = checker();
    let lang = ns_language(&checker, language);
    let ns = NSString::from_str(text);
    let total = ns.length();
    let mut out = Vec::new();
    let mut start = 0usize;
    while start < total {
        // SAFETY: a string and an offset within it; no wrap, so the ranges only go forward.
        let r: NSRange = unsafe {
            msg_send![
                &*checker,
                checkSpellingOfString: &*ns,
                startingAt: start as isize,
                language: lang.as_deref(),
                wrap: Bool::NO,
                inSpellDocumentWithTag: 0isize,
                wordCount: std::ptr::null_mut::<isize>()
            ]
        };
        if r.location == NSNotFound as usize || r.length == 0 || r.location < start {
            break;
        }
        out.push(byte_at(text, r.location)..byte_at(text, r.location + r.length));
        start = r.location + r.length;
    }
    out
}

/// Corrections the system offers for `word`.
pub fn spell_suggestions(word: &str, language: &str) -> Vec<String> {
    let checker = checker();
    let lang = ns_language(&checker, language);
    let ns = NSString::from_str(word);
    let range = NSRange::new(0, ns.length());
    // SAFETY: the range covers the whole string; the answer is an array of NSString (or nil).
    let guesses: Option<Retained<NSArray<NSString>>> = unsafe {
        msg_send![
            &*checker,
            guessesForWordRange: range,
            inString: &*ns,
            language: lang.as_deref(),
            inSpellDocumentWithTag: 0isize
        ]
    };
    guesses.map_or_else(Vec::new, |g| strings(&g))
}

/// Adds `word` to the dictionary of the user.
pub fn spell_learn(word: &str) {
    // SAFETY: a string.
    unsafe {
        let _: () = msg_send![&*checker(), learnWord: &*NSString::from_str(word)];
    }
}

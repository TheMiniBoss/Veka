//! Spell checking with `ISpellChecker` (Windows 8 and later), in the language asked when Windows has it.

use std::cell::RefCell;
use std::ops::Range;

use windows::Win32::Globalization::{
    CORRECTIVE_ACTION_NONE, ISpellChecker, ISpellCheckerFactory, ISpellingError, SpellCheckerFactory,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
use windows::core::{HSTRING, PWSTR};

thread_local! {
    /// The checker made for a language (`None`: Windows has none for it).
    static CHECKERS: RefCell<Vec<(String, Option<ISpellChecker>)>> = const { RefCell::new(Vec::new()) };
}

/// The checker of `language` (`"fr-FR"`, else `"fr"`), made once.
fn checker(language: &str) -> Option<ISpellChecker> {
    if let Some(found) = CHECKERS.with(|c| {
        c.borrow()
            .iter()
            .find(|(l, _)| l == language)
            .map(|(_, k)| k.clone())
    }) {
        return found;
    }
    // SAFETY: COM is started by the platform (`OleInitialize`); the strings live during the calls.
    let made = unsafe {
        CoCreateInstance::<_, ISpellCheckerFactory>(&SpellCheckerFactory, None, CLSCTX_INPROC_SERVER)
            .ok()
            .and_then(|factory| {
                let short = language.split('-').next().unwrap_or("");
                [language, short]
                    .into_iter()
                    .filter(|l| !l.is_empty())
                    .find(|l| factory.IsSupported(&HSTRING::from(*l)).is_ok_and(|b| b.as_bool()))
                    .and_then(|l| factory.CreateSpellChecker(&HSTRING::from(l)).ok())
            })
    };
    CHECKERS.with(|c| c.borrow_mut().push((language.to_owned(), made.clone())));
    made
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

/// Takes a string Windows allocated.
///
/// # Safety
/// `p` is null or a string of `CoTaskMemAlloc`.
unsafe fn take(p: PWSTR) -> Option<String> {
    if p.is_null() {
        return None;
    }
    // SAFETY: a NUL-terminated string, freed once read.
    unsafe {
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s
    }
}

/// The byte ranges of the words of `text` Windows does not know in `language`.
pub fn spell_check(text: &str, language: &str) -> Vec<Range<usize>> {
    let Some(checker) = checker(language) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    // SAFETY: the text lives during the call; the errors are read one by one until there are none.
    unsafe {
        let Ok(errors) = checker.Check(&HSTRING::from(text)) else {
            return out;
        };
        loop {
            let mut error: Option<ISpellingError> = None;
            if errors.Next(&mut error).is_err() {
                break;
            }
            let Some(error) = error else { break };
            if error
                .CorrectiveAction()
                .is_ok_and(|a| a == CORRECTIVE_ACTION_NONE)
            {
                continue;
            }
            let (Ok(start), Ok(len)) = (error.StartIndex(), error.Length()) else {
                continue;
            };
            out.push(byte_at(text, start as usize)..byte_at(text, (start + len) as usize));
        }
    }
    out
}

/// Corrections Windows offers for `word`.
pub fn spell_suggestions(word: &str, language: &str) -> Vec<String> {
    let Some(checker) = checker(language) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    // SAFETY: the word lives during the call; each string given is taken (and freed) once.
    unsafe {
        let Ok(list) = checker.Suggest(&HSTRING::from(word)) else {
            return out;
        };
        loop {
            let mut one = [PWSTR::null()];
            let mut fetched = 0u32;
            if list.Next(&mut one, Some(&mut fetched)).is_err() || fetched == 0 {
                break;
            }
            out.extend(take(one[0]));
        }
    }
    out
}

/// Adds `word` to the dictionary of the user.
pub fn spell_learn(word: &str, language: &str) {
    if let Some(checker) = checker(language) {
        // SAFETY: the word lives during the call.
        unsafe {
            let _ = checker.Add(&HSTRING::from(word));
        }
    }
}

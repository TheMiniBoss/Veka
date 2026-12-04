//! La coloration du code dans un `TextEditor` : `.code_highlighting(CodeSyntax::Vk)`.

use std::ops::Range;

use veka_foundation::{Color, ColorScheme};

/// Le langage du code à colorer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CodeSyntax {
    /// Le `.vk` de Veka (et, de près, le Swift de SwiftUI).
    Vk,
}

/// Ce qu'est un morceau de code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodeKind {
    Keyword,
    /// `@State`, `@Param`…
    Attribute,
    /// `Text`, `VStack`, `Color`…
    Type,
    /// Le nom qu'on déclare : `view App`, `func total`, `let x`…
    Declaration,
    /// Un appel : `.font(…)`, `.padding(…)`, `joinPath(…)`.
    Function,
    /// Une valeur ou une propriété : `.title`, `.infinity`, `liste.count`.
    Member,
    /// `+`, `==`, `..<`, `?`…
    Operator,
    String,
    Number,
    Comment,
}

/// Les mots-clés suivis du nom qu'ils déclarent.
const DECLARES: &[&str] = &[
    "view", "window", "theme", "func", "timeline", "let", "var", "event", "track",
];

/// Les caractères des opérateurs.
const OPERATORS: &[u8] = b"+-*/%=<>!&|?^~";

/// Les mots-clés du `.vk`.
const KEYWORDS: &[&str] = &[
    "view", "window", "theme", "func", "timeline", "import", "as", "let", "var", "if", "else", "in", "emit",
    "true", "false", "track", "event", "return",
];

/// La couleur d'un morceau (proche de Xcode, en clair et en sombre).
pub fn code_color(kind: CodeKind, scheme: ColorScheme) -> Color {
    let dark = scheme == ColorScheme::Dark;
    let hex = match (kind, dark) {
        (CodeKind::Keyword, false) => 0x9B2393,
        (CodeKind::Keyword, true) => 0xFC5FA3,
        (CodeKind::Attribute, false) => 0x815F03,
        (CodeKind::Attribute, true) => 0xFD8F3F,
        (CodeKind::Type, false) => 0x6C36A9,
        (CodeKind::Type, true) => 0xD0A8FF,
        (CodeKind::Declaration, false) => 0x0B4F79,
        (CodeKind::Declaration, true) => 0x5DD8FF,
        (CodeKind::Function, false) => 0x326D74,
        (CodeKind::Function, true) => 0x67B7A4,
        (CodeKind::Member, false) => 0x0F68A0,
        (CodeKind::Member, true) => 0x41A1C0,
        (CodeKind::Operator, false) => 0xB54708,
        (CodeKind::Operator, true) => 0xFFA14F,
        (CodeKind::String, false) => 0xC41A16,
        (CodeKind::String, true) => 0xFC6A5D,
        (CodeKind::Number, false) => 0x1C00CF,
        (CodeKind::Number, true) => 0xD0BF69,
        (CodeKind::Comment, false) => 0x5D6C79,
        (CodeKind::Comment, true) => 0x7F8C98,
    };
    Color::hex(hex)
}

/// Les morceaux à colorer, par plage d'octets (le reste garde la couleur du texte).
pub fn highlight(syntax: CodeSyntax, text: &str) -> Vec<(Range<usize>, CodeKind)> {
    match syntax {
        CodeSyntax::Vk => vk(text),
    }
}

/// Les couleurs des morceaux, prêtes pour l'éditeur.
pub fn highlight_colors(syntax: CodeSyntax, text: &str, scheme: ColorScheme) -> Vec<(Range<usize>, Color)> {
    highlight(syntax, text)
        .into_iter()
        .map(|(r, k)| (r, code_color(k, scheme)))
        .collect()
}

fn vk(text: &str) -> Vec<(Range<usize>, CodeKind)> {
    let mut out = Vec::new();
    vk_into(text, 0, text.len(), &mut out);
    out
}

/// Colore `text[from..to]` dans `out`.
fn vk_into(text: &str, from: usize, to: usize, out: &mut Vec<(Range<usize>, CodeKind)>) {
    let b = text.as_bytes();
    let mut i = from;
    let ident = |c: u8| c.is_ascii_alphanumeric() || c == b'_' || c >= 0x80;
    // Fin d'un identifiant (lettres, chiffres, `_` et lettres accentuées).
    let word_end = |mut j: usize| {
        while j < to && ident(b[j]) {
            j += 1;
        }
        j
    };
    // Le prochain identifiant est un nom déclaré (après `view`, `let`…).
    let mut declares = false;
    while i < to {
        let c = b[i];
        // Commentaires.
        if c == b'/' && b.get(i + 1) == Some(&b'/') {
            let end = text[i..to].find('\n').map_or(to, |n| i + n);
            out.push((i..end, CodeKind::Comment));
            i = end;
        } else if c == b'/' && b.get(i + 1) == Some(&b'*') {
            let end = text[i + 2..to].find("*/").map_or(to, |n| i + 2 + n + 2);
            out.push((i..end, CodeKind::Comment));
            i = end;
        } else if c == b'"' {
            i = string(text, i, to, out);
        } else if c == b'#' && b.get(i + 1).is_some_and(u8::is_ascii_hexdigit) {
            let mut j = i + 1;
            while j < to && b[j].is_ascii_hexdigit() {
                j += 1;
            }
            out.push((i..j, CodeKind::Number));
            i = j;
        } else if c.is_ascii_digit() && (i == 0 || !ident(b[i - 1])) {
            let mut j = i;
            while j < to && (b[j].is_ascii_digit() || b[j] == b'_') {
                j += 1;
            }
            // Une partie décimale, mais pas une plage (`0..<10`).
            if b.get(j) == Some(&b'.') && b.get(j + 1).is_some_and(u8::is_ascii_digit) {
                j += 1;
                while j < to && b[j].is_ascii_digit() {
                    j += 1;
                }
            }
            out.push((i..j, CodeKind::Number));
            i = j;
        } else if c == b'@' && b.get(i + 1).is_some_and(|&n| ident(n)) {
            let end = word_end(i + 1);
            out.push((i..end, CodeKind::Attribute));
            i = end;
        } else if c == b'.' && b.get(i + 1).is_some_and(|&n| ident(n) && !n.is_ascii_digit()) {
            let end = word_end(i + 1);
            let kind = if b.get(end) == Some(&b'(') {
                CodeKind::Function
            } else {
                CodeKind::Member
            };
            out.push((i..end, kind));
            i = end;
        } else if ident(c) && !c.is_ascii_digit() {
            let end = word_end(i);
            let w = &text[i..end];
            if KEYWORDS.contains(&w) {
                out.push((i..end, CodeKind::Keyword));
                i = end;
                declares = DECLARES.contains(&w);
                continue;
            } else if declares {
                out.push((i..end, CodeKind::Declaration));
            } else if w.starts_with(char::is_uppercase) {
                out.push((i..end, CodeKind::Type));
            } else if b.get(end) == Some(&b'(') {
                out.push((i..end, CodeKind::Function));
            }
            i = end;
        } else if (c == b'.' && b.get(i + 1) == Some(&b'.')) || OPERATORS.contains(&c) {
            // `..<`, `...`, `==`, `->`, `&&`… en un seul morceau.
            let mut j = i;
            while j < to
                && (OPERATORS.contains(&b[j]) || b[j] == b'.')
                && !(b[j] == b'/' && b.get(j + 1).is_some_and(|&n| n == b'/' || n == b'*'))
            {
                j += 1;
            }
            out.push((i..j, CodeKind::Operator));
            i = j;
        } else {
            // Un caractère, entier (UTF-8).
            i += text[i..].chars().next().map_or(1, char::len_utf8);
        }
        if !c.is_ascii_whitespace() {
            declares = false;
        }
    }
}

/// Une chaîne qui commence en `start` (au guillemet), jusqu'au guillemet qui n'est pas échappé (ou la fin de la
/// ligne). Le code des interpolations `\\(…)` est coloré comme du code. Rend la fin de la chaîne.
fn string(text: &str, start: usize, to: usize, out: &mut Vec<(Range<usize>, CodeKind)>) -> usize {
    let b = text.as_bytes();
    let mut piece = start;
    let mut j = start + 1;
    while j < to && b[j] != b'"' && b[j] != b'\n' {
        if b[j] == b'\\' && b.get(j + 1) == Some(&b'(') {
            // La fin de l'interpolation : la `)` qui équilibre.
            let mut depth = 0;
            let mut k = j + 1;
            while k < to && b[k] != b'\n' {
                match b[k] {
                    b'(' => depth += 1,
                    b')' => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
                k += 1;
            }
            out.push((piece..j + 2, CodeKind::String));
            vk_into(text, j + 2, k, out);
            piece = k.min(to);
            j = k;
            continue;
        }
        j += if b[j] == b'\\' { 2 } else { 1 };
    }
    let mut end = (j + 1).min(to);
    while !text.is_char_boundary(end) {
        end += 1;
    }
    if piece < end {
        out.push((piece..end, CodeKind::String));
    }
    end
}

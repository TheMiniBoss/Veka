//! Rich text: Markdown, joined texts, views in a text, the text and paragraph modifiers, links.

use std::ffi::{CStr, c_char, c_void};

use veka_ui::Element;
use veka_ui::views::{AttributedString, LinePattern, TextAlignment, Truncation};

use crate::gestures::with;
use crate::value::VekaColor;
use crate::{VekaContext, VekaElement, boxed, context, guard, string, take};

/// The look of an underline or a strikethrough.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaLinePattern {
    Solid,
    Dot,
    Dash,
    DashDot,
    DashDotDot,
}

impl From<VekaLinePattern> for LinePattern {
    fn from(p: VekaLinePattern) -> Self {
        match p {
            VekaLinePattern::Solid => LinePattern::Solid,
            VekaLinePattern::Dot => LinePattern::Dot,
            VekaLinePattern::Dash => LinePattern::Dash,
            VekaLinePattern::DashDot => LinePattern::DashDot,
            VekaLinePattern::DashDotDot => LinePattern::DashDotDot,
        }
    }
}

/// Where a text too long for its lines loses its characters for "…".
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaTruncation {
    Head,
    Middle,
    Tail,
}

/// Why content is hidden (`.redacted(reason:)`).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaRedactionReason {
    /// Nothing hidden.
    None,
    /// Every text and image shows a placeholder (`.placeholder`).
    Placeholder,
    /// Only the views marked `veka_privacy_sensitive` show a placeholder (`.privacy`).
    Privacy,
}

/// How the lines of a text are aligned with each other.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaTextAlignment {
    Leading,
    Center,
    Trailing,
}

/// A text read as Markdown: `**bold**`, `*italic*`, `~~struck~~`, `` `code` ``, `[link](url)`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_text_markdown(markdown: *const c_char) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let md = unsafe { string(markdown, "veka_text_markdown") }?;
        Ok(boxed(veka_ui::views::Text(AttributedString::markdown(md))))
    })
}

/// A page of Markdown: headings, lists, code blocks with Copy (` ```c tab ` blocks as tabs), tables and
/// callouts. `veka_on_open_url` around it decides what its links do. Put it in a scroll view.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_markdown_view(markdown: *const c_char) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let md = unsafe { string(markdown, "veka_markdown_view") }?;
        Ok(boxed(veka_ui::views::MarkdownView(md)))
    })
}

/// A view inside a text (a symbol), to join to other texts with `veka_text_concat`. `view` is consumed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_text_view(view: *mut VekaElement) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let v = unsafe { take(view) }?;
        Ok(boxed(veka_ui::views::Text(v)))
    })
}

/// `a + b`: one text whose pieces keep their attributes (texts and text modifiers); other views are put
/// side by side. Both are consumed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_text_concat(a: *mut VekaElement, b: *mut VekaElement) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API (both are consumed, even when one is NULL).
        let (a, b) = unsafe { (take(a), take(b)) };
        Ok(boxed(a? + b?))
    })
}

fn modify(element: *mut VekaElement, f: impl FnOnce(Element) -> Element) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe { with(element, f) }
}

/// Bold text.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_bold(element: *mut VekaElement) -> *mut VekaElement {
    modify(element, Element::bold)
}

/// Italic text (the family's italic, or slanted glyphs when it has none).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_italic(element: *mut VekaElement) -> *mut VekaElement {
    modify(element, Element::italic)
}

/// Shows the texts and images of `element` as placeholders (`.redacted(reason:)`); the views keep their
/// size and still react.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_redacted(
    element: *mut VekaElement,
    reason: VekaRedactionReason,
) -> *mut VekaElement {
    use veka_ui::views::RedactionReasons;
    let reason = match reason {
        VekaRedactionReason::None => RedactionReasons::NONE,
        VekaRedactionReason::Placeholder => RedactionReasons::PLACEHOLDER,
        VekaRedactionReason::Privacy => RedactionReasons::PRIVACY,
    };
    modify(element, move |e| e.redacted(reason))
}

/// Shows `element` as it is, even inside `veka_redacted` (`.unredacted()`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_unredacted(element: *mut VekaElement) -> *mut VekaElement {
    modify(element, Element::unredacted)
}

/// Hides `element` when the reason is `VEKA_REDACTION_REASON_PRIVACY` (`.privacySensitive()`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_privacy_sensitive(element: *mut VekaElement) -> *mut VekaElement {
    modify(element, Element::privacy_sensitive)
}

/// Text in the monospaced family.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_monospaced(element: *mut VekaElement) -> *mut VekaElement {
    modify(element, Element::monospaced)
}

/// The color of a line: `NULL` for the text's.
unsafe fn line_color(color: *const VekaColor) -> Option<veka_ui::Color> {
    // SAFETY: NULL or a valid color (contract of the API).
    unsafe { color.as_ref() }.map(|c| (*c).into())
}

/// Underlined text; `color` may be `NULL` (the text's color).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_underline(
    element: *mut VekaElement,
    pattern: VekaLinePattern,
    color: *const VekaColor,
) -> *mut VekaElement {
    // SAFETY: contract of the API.
    let color = unsafe { line_color(color) };
    modify(element, move |e| e.underline_styled(pattern.into(), color))
}

/// Struck-through text; `color` may be `NULL` (the text's color).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_strikethrough(
    element: *mut VekaElement,
    pattern: VekaLinePattern,
    color: *const VekaColor,
) -> *mut VekaElement {
    // SAFETY: contract of the API.
    let color = unsafe { line_color(color) };
    modify(element, move |e| e.strikethrough_styled(pattern.into(), color))
}

/// Extra space after each character, in points (also `kerning`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_tracking(element: *mut VekaElement, points: f32) -> *mut VekaElement {
    modify(element, move |e| e.tracking(points))
}

/// Raises the text (lowers it when negative), in points.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_baseline_offset(element: *mut VekaElement, points: f32) -> *mut VekaElement {
    modify(element, move |e| e.baseline_offset(points))
}

/// At most `max_lines` lines (0: no limit), taking at least the height of `min_lines` lines.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_line_limit(
    element: *mut VekaElement,
    max_lines: u32,
    min_lines: u32,
) -> *mut VekaElement {
    modify(element, move |e| {
        if max_lines == 0 {
            e.line_limit(None::<usize>)
        } else {
            e.line_limit(min_lines.min(max_lines) as usize..=max_lines as usize)
        }
    })
}

/// Where a text too long for its lines loses its characters.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_truncation_mode(
    element: *mut VekaElement,
    mode: VekaTruncation,
) -> *mut VekaElement {
    let mode = match mode {
        VekaTruncation::Head => Truncation::Head,
        VekaTruncation::Middle => Truncation::Middle,
        VekaTruncation::Tail => Truncation::Tail,
    };
    modify(element, move |e| e.truncation_mode(mode))
}

/// How the lines of a text are aligned with each other.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_multiline_text_alignment(
    element: *mut VekaElement,
    alignment: VekaTextAlignment,
) -> *mut VekaElement {
    let a = match alignment {
        VekaTextAlignment::Leading => TextAlignment::Leading,
        VekaTextAlignment::Center => TextAlignment::Center,
        VekaTextAlignment::Trailing => TextAlignment::Trailing,
    };
    modify(element, move |e| e.multiline_text_alignment(a))
}

/// Extra space between the lines of a text, in points.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_line_spacing(element: *mut VekaElement, points: f32) -> *mut VekaElement {
    modify(element, move |e| e.line_spacing(points))
}

/// The text may shrink down to `scale` (0 to 1) to fit before it is shortened.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_minimum_scale_factor(
    element: *mut VekaElement,
    scale: f32,
) -> *mut VekaElement {
    modify(element, move |e| e.minimum_scale_factor(scale))
}

/// Called with the URL (UTF-8, valid during the call) of a link clicked in a text.
pub type VekaOpenUrlFn =
    Option<unsafe extern "C" fn(cx: *mut VekaContext, url: *const c_char, user: *mut c_void)>;

/// What a click on a link of the texts of `element` does.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_on_open_url(
    element: *mut VekaElement,
    open: VekaOpenUrlFn,
    user: *mut c_void,
) -> *mut VekaElement {
    let user = user as usize;
    modify(element, move |e| match open {
        Some(f) => e.on_open_url(move |url| {
            let c = std::ffi::CString::new(url.replace('\0', "")).unwrap_or_default();
            let c: &CStr = &c;
            // SAFETY: function and `user` given by the C (contract of the API).
            unsafe { f(context(), c.as_ptr(), user as *mut c_void) }
        }),
        None => e,
    })
}

//! Web pages in C (`WebView`, `WebBrowser`): the browser engine of the system shows them in the windows of a
//! `VekaApp`. In a host (Unreal, Unity), the view says that it cannot.

use std::cell::RefCell;
use std::ffi::{CString, c_char, c_void};

use veka_ui::View;
use veka_ui::views;
use veka_ui::web::{WebPage, WebProfile};

use crate::{VekaElement, boxed, guard, string};

/// A web page: what it shows, where it goes. Opaque; freed with `veka_web_page_free`. The views that show it
/// keep it.
pub struct VekaWebPage {
    page: WebPage,
}

/// What `veka_web_page_text` gives.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaWebText {
    /// The address shown.
    Url = 0,
    Title = 1,
    /// Why the last page did not open; `""` if it did.
    Error = 2,
}

/// What `veka_web_page_go` does.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaWebAction {
    Reload = 0,
    Stop = 1,
    Back = 2,
    Forward = 3,
}

/// An extension of a profile. The texts are valid during the call.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaWebExtension {
    /// For `veka_web_extension_enable` and `veka_web_extension_remove`.
    pub id: *const c_char,
    pub name: *const c_char,
    pub version: *const c_char,
    /// Why the engine refused it; NULL if it did not.
    pub error: *const c_char,
    pub enabled: bool,
}

/// Gets the value of a script in JSON, or NULL and why it failed. The texts are valid during the call.
pub type VekaWebScriptFn =
    Option<unsafe extern "C" fn(json: *const c_char, error: *const c_char, user: *mut c_void)>;

/// Gets one extension.
pub type VekaWebExtensionFn =
    Option<unsafe extern "C" fn(extension: *const VekaWebExtension, user: *mut c_void)>;

/// Whether a page may go to `url` (valid during the call).
pub type VekaWebNavigateFn = Option<unsafe extern "C" fn(url: *const c_char, user: *mut c_void) -> bool>;

thread_local! {
    static TEXT: RefCell<CString> = RefCell::default();
}

fn c_text(s: impl AsRef<str>) -> CString {
    CString::new(s.as_ref().replace('\0', " ")).unwrap_or_default()
}

/// The profile of this name; the app's own one for NULL.
fn profile(name: *const c_char, what: &str) -> Result<WebProfile, String> {
    if name.is_null() {
        return Ok(WebProfile::default());
    }
    // SAFETY: a valid string (API contract).
    Ok(WebProfile::named(unsafe { string(name, what) }?))
}

fn page<'a>(p: *const VekaWebPage, what: &str) -> Result<&'a WebPage, String> {
    // SAFETY: a page of `veka_web_page_new`, not freed yet (API contract).
    unsafe { p.as_ref() }
        .map(|p| &p.page)
        .ok_or_else(|| format!("{what}: NULL page"))
}

/// An empty web page. `profile` names where its cookies and its extensions are kept from one launch to the
/// next (NULL: the app's own profile); two profiles share nothing. NULL on error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_web_page_new(profile: *const c_char) -> *mut VekaWebPage {
    guard(std::ptr::null_mut(), || {
        let page = WebPage::with_profile(self::profile(profile, "veka_web_page_new: profile")?);
        Ok(Box::into_raw(Box::new(VekaWebPage { page })))
    })
}

/// An empty web page that forgets everything once closed, without extensions.
#[unsafe(no_mangle)]
pub extern "C" fn veka_web_page_new_private() -> *mut VekaWebPage {
    guard(std::ptr::null_mut(), || {
        let page = WebPage::with_profile(WebProfile::private());
        Ok(Box::into_raw(Box::new(VekaWebPage { page })))
    })
}

/// Frees a page. It closes once no view shows it. NULL is accepted.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_web_page_free(page: *mut VekaWebPage) {
    if !page.is_null() {
        // SAFETY: a page of `veka_web_page_new`, freed once (API contract).
        drop(unsafe { Box::from_raw(page) });
    }
}

/// Opens an address. Without a scheme, it gets `https://`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_web_page_load(page: *mut VekaWebPage, url: *const c_char) {
    guard((), || {
        // SAFETY: a valid string (API contract).
        let url = unsafe { string(url, "veka_web_page_load: url") }?;
        self::page(page, "veka_web_page_load")?.load(url);
        Ok(())
    })
}

/// Shows a page written by the app.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_web_page_load_html(page: *mut VekaWebPage, html: *const c_char) {
    guard((), || {
        // SAFETY: a valid string (API contract).
        let html = unsafe { string(html, "veka_web_page_load_html: html") }?;
        self::page(page, "veka_web_page_load_html")?.load_html(html);
        Ok(())
    })
}

/// Reloads, stops, goes back or forward.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_web_page_go(page: *mut VekaWebPage, action: VekaWebAction) {
    guard((), || {
        let page = self::page(page, "veka_web_page_go")?;
        match action {
            VekaWebAction::Reload => page.reload(),
            VekaWebAction::Stop => page.stop(),
            VekaWebAction::Back => page.go_back(),
            VekaWebAction::Forward => page.go_forward(),
        }
        Ok(())
    })
}

/// A text of the page (UTF-8), valid until the next call. A view that reads it is drawn again when it changes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_web_page_text(page: *const VekaWebPage, text: VekaWebText) -> *const c_char {
    let value = guard(String::new(), || {
        let info = self::page(page, "veka_web_page_text")?.info();
        Ok(match text {
            VekaWebText::Url => info.url,
            VekaWebText::Title => info.title,
            VekaWebText::Error => info.error.unwrap_or_default(),
        })
    });
    TEXT.with(|t| {
        t.replace(c_text(value));
        t.borrow().as_ptr()
    })
}

/// Whether the page is loading. A view that reads it is drawn again when it changes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_web_page_is_loading(page: *const VekaWebPage) -> bool {
    guard(false, || {
        Ok(self::page(page, "veka_web_page_is_loading")?.is_loading())
    })
}

/// Whether there is a page before this one (`forward`: after it).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_web_page_can_go(page: *const VekaWebPage, forward: bool) -> bool {
    guard(false, || {
        let page = self::page(page, "veka_web_page_can_go")?;
        Ok(if forward {
            page.can_go_forward()
        } else {
            page.can_go_back()
        })
    })
}

/// Runs a script in the page; `done` (or NULL) gets its value, later, on the main thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_web_page_call_javascript(
    page: *mut VekaWebPage,
    script: *const c_char,
    done: VekaWebScriptFn,
    user: *mut c_void,
) {
    guard((), || {
        // SAFETY: a valid string (API contract).
        let script = unsafe { string(script, "veka_web_page_call_javascript: script") }?;
        self::page(page, "veka_web_page_call_javascript")?.call_javascript(script, move |result| {
            let Some(done) = done else { return };
            let (json, error) = match &result {
                Ok(json) => (Some(c_text(json)), None),
                Err(error) => (None, Some(c_text(error))),
            };
            let ptr = |t: &Option<CString>| t.as_ref().map_or(std::ptr::null(), |t| t.as_ptr());
            // SAFETY: the function of the app, with its pointer (API contract).
            unsafe { done(ptr(&json), ptr(&error), user) };
        });
        Ok(())
    })
}

/// Asks `allow` before the page goes to another address: `false` stops it. NULL allows them all.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_web_page_on_navigate(
    page: *mut VekaWebPage,
    allow: VekaWebNavigateFn,
    user: *mut c_void,
) {
    guard((), || {
        self::page(page, "veka_web_page_on_navigate")?.on_navigate(move |url| {
            let url = c_text(url);
            // SAFETY: the function of the app, with its pointer (API contract).
            allow.is_none_or(|allow| unsafe { allow(url.as_ptr(), user) })
        });
        Ok(())
    })
}

/// Shows a web page. It takes the space it is given. A page shows in one view at a time. The page stays the
/// app's.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_web_view(page: *const VekaWebPage) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        Ok(boxed(views::WebView(self::page(page, "veka_web_view")?)))
    })
}

/// Shows a web page under a bar: Back, Forward, Reload, the address, and the extensions of its profile
/// (`extensions`: shows their button). `search` is where the words typed in the bar are searched, an address
/// with `%s` in their place (NULL: the one of Veka).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_web_browser(
    page: *const VekaWebPage,
    search: *const c_char,
    extensions: bool,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        let mut view = views::WebBrowser(self::page(page, "veka_web_browser")?).extensions(extensions);
        if !search.is_null() {
            // SAFETY: a valid string (API contract).
            view = view.search_engine(unsafe { string(search, "veka_web_browser: search") }?);
        }
        Ok(boxed(view.into_element()))
    })
}

/// Installs a browser extension in a profile (NULL: the app's own): a folder, its `manifest.json`, a `.zip`, a
/// `.crx` or a `.xpi`. Veka copies it, in the background.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_web_extension_add(profile: *const c_char, path: *const c_char) {
    guard((), || {
        // SAFETY: a valid string (API contract).
        let path = unsafe { string(path, "veka_web_extension_add: path") }?;
        self::profile(profile, "veka_web_extension_add: profile")?.add_extension(path);
        Ok(())
    })
}

/// Turns an extension on or off.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_web_extension_enable(profile: *const c_char, id: *const c_char, enabled: bool) {
    guard((), || {
        // SAFETY: a valid string (API contract).
        let id = unsafe { string(id, "veka_web_extension_enable: id") }?;
        self::profile(profile, "veka_web_extension_enable: profile")?.set_extension_enabled(id, enabled);
        Ok(())
    })
}

/// Removes an extension, and Veka's copy of it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_web_extension_remove(profile: *const c_char, id: *const c_char) {
    guard((), || {
        // SAFETY: a valid string (API contract).
        let id = unsafe { string(id, "veka_web_extension_remove: id") }?;
        self::profile(profile, "veka_web_extension_remove: profile")?.remove_extension(id);
        Ok(())
    })
}

/// Calls `each` with every extension of a profile, now. A view that calls it is drawn again when they change.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_web_extensions(
    profile: *const c_char,
    each: VekaWebExtensionFn,
    user: *mut c_void,
) {
    guard((), || {
        let each = each.ok_or("veka_web_extensions: NULL function")?;
        for e in self::profile(profile, "veka_web_extensions: profile")?.extensions() {
            let (id, name, version) = (c_text(&e.id), c_text(&e.name), c_text(&e.version));
            let error = e.error.as_ref().map(c_text);
            let extension = VekaWebExtension {
                id: id.as_ptr(),
                name: name.as_ptr(),
                version: version.as_ptr(),
                error: error.as_ref().map_or(std::ptr::null(), |e| e.as_ptr()),
                enabled: e.enabled,
            };
            // SAFETY: the function of the app, with its pointer (API contract).
            unsafe { each(&raw const extension, user) };
        }
        Ok(())
    })
}

/// Forgets the cookies, the storage and the cache of a profile (NULL: the app's own). Its extensions stay.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_web_clear_data(profile: *const c_char) {
    guard((), || {
        self::profile(profile, "veka_web_clear_data: profile")?.clear_data();
        Ok(())
    })
}

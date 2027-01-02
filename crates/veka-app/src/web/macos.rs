//! WebKit: a `WKWebView` per page, under the view Veka draws in. AppKit gives it the pointer and the keyboard.
//! The classes of the extensions came with macOS 15.4, and those of the separate profiles with macOS 14: they are
//! looked for before they are used.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use block2::{DynBlock, RcBlock};
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool, NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{ClassType, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAlert, NSAlertFirstButtonReturn, NSModalResponseOK, NSOpenPanel, NSView, NSWindowOrderingMode,
};
use objc2_foundation::{
    NSArray, NSDate, NSError, NSJSONSerialization, NSJSONWritingOptions, NSKeyValueObservingOptions,
    NSObjectNSKeyValueObserverRegistration, NSPoint, NSRect, NSSize, NSString, NSURL, NSURLRequest, NSUUID,
    ns_string,
};
use objc2_web_kit::{
    WKFrameInfo, WKNavigation, WKNavigationAction, WKNavigationActionPolicy, WKNavigationDelegate,
    WKOpenPanelParameters, WKUIDelegate, WKWebExtension, WKWebExtensionContext,
    WKWebExtensionContextPermissionStatus, WKWebExtensionController, WKWebExtensionControllerConfiguration,
    WKWebView, WKWebViewConfiguration, WKWebsiteDataStore, WKWindowFeatures,
};
use raw_window_handle::RawWindowHandle;
use veka_foundation::{Key, Modifiers, Rect};
use veka_platform::{Point, WindowId};
use veka_platform_macos as platform;
use veka_ui::web::{ScriptResult, WeakWebPage, WebCommand, WebPage};

use super::picture::Picture;
use super::{Answer, Mouse, Record, Window, fail, key_of};
use crate::output::Output;

/// WebKit opens the settings of an extension only in a page made for it.
pub(super) const SCHEME: Option<&str> = None;
/// AppKit gives the events to the pages.
pub(super) const NEEDS_EVENTS: bool = false;

pub(super) fn buttons_held() -> bool {
    false
}

/// `NSURLErrorCancelled`, and WebKit's « frame load interrupted ».
const CANCELLED: [isize; 2] = [-999, 102];
/// `WKErrorJavaScriptResultTypeIsUnsupported`.
const NO_JSON: isize = 5;
/// `NSJSONWritingFragmentsAllowed`.
const FRAGMENTS: NSJSONWritingOptions = NSJSONWritingOptions(1 << 2);

/// What is observed of a page.
fn observed() -> [&'static NSString; 5] {
    [
        ns_string!("title"),
        ns_string!("URL"),
        ns_string!("loading"),
        ns_string!("canGoBack"),
        ns_string!("canGoForward"),
    ]
}

/// What WebKit said since the last event.
enum Event {
    Added {
        profile: String,
        id: String,
        result: Result<Retained<WKWebExtensionContext>, String>,
    },
}

#[derive(Clone, Default)]
struct Events(Rc<RefCell<Vec<Event>>>);

impl Events {
    fn push(&self, event: Event) {
        self.0.borrow_mut().push(event);
        veka_ui::run_on_main_thread(|| {});
    }
}

struct Layer {
    /// Veka's own view.
    veka: *mut c_void,
    /// The view around it, where the pages are.
    pages: Retained<NSView>,
}

struct Page {
    weak: WeakWebPage,
    profile: String,
    web: Retained<WKWebView>,
    delegate: Retained<Delegate>,
    window: Option<WindowId>,
    frame: Rect,
    /// For the materials over it.
    picture: Option<Picture>,
}

impl Drop for Page {
    fn drop(&mut self) {
        // SAFETY: the observer set when the page was made.
        unsafe {
            for key in observed() {
                self.web.removeObserver_forKeyPath(&self.delegate, key);
            }
            self.web.setNavigationDelegate(None);
            self.web.setUIDelegate(None);
            self.web.stopLoading();
        }
        self.web.removeFromSuperview();
    }
}

#[derive(Default)]
struct Profile {
    private: bool,
    store: Option<Retained<WKWebsiteDataStore>>,
    controller: Option<Retained<WKWebExtensionController>>,
    opened: bool,
    ready: bool,
    pending: usize,
    wanted: HashMap<String, (Record, PathBuf)>,
    loaded: HashMap<String, Retained<WKWebExtensionContext>>,
}

pub(super) struct Engine {
    events: Events,
    answers: Vec<Answer>,
    layers: HashMap<WindowId, Layer>,
    refused: HashMap<WindowId, String>,
    pages: HashMap<u64, Page>,
    profiles: HashMap<String, Profile>,
    focused: Option<u64>,
}

/// The id of a thing of the app, always the same for its name.
fn uuid(what: &str, key: &str) -> Retained<NSUUID> {
    let app = veka_ui::app_id().unwrap_or_default();
    let mut bytes = [0u8; 16];
    for (i, half) in bytes.chunks_exact_mut(8).enumerate() {
        let name = format!("{i}/{what}/{app}/{key}");
        let sum = name.bytes().fold(0xcbf29ce484222325u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
        });
        half.copy_from_slice(&sum.to_be_bytes());
    }
    // Version 8, « made by the app ».
    bytes[6] = (bytes[6] & 0x0f) | 0x80;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    NSUUID::from_bytes(bytes)
}

fn has_extensions() -> bool {
    AnyClass::get(c"WKWebExtensionController").is_some()
}

fn data_store(key: &str, private: bool, mtm: MainThreadMarker) -> Retained<WKWebsiteDataStore> {
    // SAFETY: on the main thread; the method is looked for first.
    unsafe {
        if private {
            return WKWebsiteDataStore::nonPersistentDataStore(mtm);
        }
        let named: bool =
            msg_send![WKWebsiteDataStore::class(), respondsToSelector: sel!(dataStoreForIdentifier:)];
        if named {
            WKWebsiteDataStore::dataStoreForIdentifier(&uuid("profile", key), mtm)
        } else if key == veka_ui::web::DEFAULT_PROFILE {
            WKWebsiteDataStore::defaultDataStore(mtm)
        } else {
            // Before macOS 14, only one is kept. Sharing it would mix the profiles.
            WKWebsiteDataStore::nonPersistentDataStore(mtm)
        }
    }
}

fn main_thread() -> Option<MainThreadMarker> {
    MainThreadMarker::new()
}

impl Engine {
    pub fn new(_: Option<PathBuf>) -> Self {
        Self {
            events: Events::default(),
            answers: Vec::new(),
            layers: HashMap::new(),
            refused: HashMap::new(),
            pages: HashMap::new(),
            profiles: HashMap::new(),
            focused: None,
        }
    }

    // --- Windows -----------------------------------------------------------------------------------

    /// Puts the view of Veka over the ones the pages get.
    pub fn open_window(
        &mut self,
        id: WindowId,
        handle: RawWindowHandle,
        output: &mut Output,
    ) -> Result<(), String> {
        let RawWindowHandle::AppKit(h) = handle else {
            return Err("not a window of macOS".into());
        };
        let veka = h.ns_view.as_ptr();
        output.see_through().map_err(|e| e.to_string())?;
        // SAFETY: the view of an open window.
        let pages = unsafe { platform::pages_view(veka) }.ok_or("the window is not open")?;
        self.layers.insert(id, Layer { veka, pages });
        Ok(())
    }

    pub fn refuse_window(&mut self, id: WindowId, why: String) {
        self.refused.insert(id, why);
    }

    pub fn closing(&mut self, id: WindowId) {
        for page in self.pages.values_mut().filter(|p| p.window == Some(id)) {
            page.hide();
        }
        self.pages.retain(|_, p| p.weak.upgrade().is_some());
        self.layers.remove(&id);
        self.refused.remove(&id);
    }

    pub fn window_moved(&mut self, _: WindowId) {}

    // --- Pages -------------------------------------------------------------------------------------

    pub fn sync(&mut self, windows: &[Window<'_>]) {
        let Some(mtm) = main_thread() else { return };
        self.read_events();
        self.pages.retain(|_, p| p.weak.upgrade().is_some());
        let pages = &self.pages;
        self.profiles
            .retain(|key, p| !p.private || pages.values().any(|page| page.profile == *key));
        for w in windows {
            for place in w.pages {
                let id = place.page.id();
                if let Some(why) = self.refused.get(&w.id) {
                    fail(&place.page, why);
                    continue;
                }
                if !self.pages.contains_key(&id) {
                    let page = self.open(&place.page, mtm);
                    self.pages.insert(id, page);
                }
                if let (Some(page), Some(layer)) = (self.pages.get_mut(&id), self.layers.get(&w.id)) {
                    page.place(w.id, layer, place.rect);
                    page.take_picture(place.covered, mtm);
                }
            }
        }
        for (id, page) in &mut self.pages {
            if !windows.iter().any(|w| w.pages.iter().any(|p| p.page.id() == *id)) {
                page.hide();
            }
        }
        for page in self.pages.values() {
            if let Some(p) = page.weak.upgrade()
                && self.profiles.get(&page.profile).is_some_and(|p| p.ready)
            {
                let failed = p.info().error.is_some();
                for command in p.take_commands() {
                    run(&p, &page.web, command, failed);
                }
            }
        }
        self.look_at_focus();
    }

    fn open(&mut self, page: &WebPage, mtm: MainThreadMarker) -> Page {
        let key = key_of(page.profile());
        self.open_store(&key, page.profile().is_private(), mtm);
        let profile = self.profiles.entry(key.clone()).or_default();
        // SAFETY: on the main thread; the controller exists only where its class does.
        let (web, delegate) = unsafe {
            let configuration = WKWebViewConfiguration::new(mtm);
            if let Some(store) = &profile.store {
                configuration.setWebsiteDataStore(store);
            }
            if let Some(controller) = &profile.controller {
                configuration.setWebExtensionController(Some(controller));
            }
            let web =
                WKWebView::initWithFrame_configuration(WKWebView::alloc(mtm), NSRect::ZERO, &configuration);
            web.setAllowsBackForwardNavigationGestures(true);
            web.setAllowsMagnification(true);
            let inspectable: bool = msg_send![&web, respondsToSelector: sel!(setInspectable:)];
            if inspectable {
                web.setInspectable(cfg!(debug_assertions));
            }
            let delegate = Delegate::new(mtm, page.downgrade());
            web.setNavigationDelegate(Some(ProtocolObject::from_ref(&*delegate)));
            web.setUIDelegate(Some(ProtocolObject::from_ref(&*delegate)));
            for key in observed() {
                web.addObserver_forKeyPath_options_context(
                    &delegate,
                    key,
                    NSKeyValueObservingOptions::New,
                    std::ptr::null_mut(),
                );
            }
            (web, delegate)
        };
        Page {
            weak: page.downgrade(),
            profile: key,
            web,
            delegate,
            window: None,
            frame: Rect::new(0.0, 0.0, 0.0, 0.0),
            picture: None,
        }
    }

    // --- Profiles ----------------------------------------------------------------------------------

    pub fn open_profile(&mut self, key: &str, extensions: Vec<(Record, PathBuf)>) {
        let wanted = extensions.into_iter().map(|e| (e.0.id.clone(), e)).collect();
        self.profiles.entry(key.to_owned()).or_default().wanted = wanted;
    }

    /// The store of the profile, and its extensions, before its first page.
    fn open_store(&mut self, key: &str, private: bool, mtm: MainThreadMarker) {
        let profile = self.profiles.entry(key.to_owned()).or_default();
        if std::mem::replace(&mut profile.opened, true) {
            return;
        }
        profile.private = private;
        let store = profile
            .store
            .get_or_insert_with(|| data_store(key, private, mtm))
            .clone();
        if !private && has_extensions() {
            // SAFETY: on the main thread, and the classes exist.
            profile.controller = Some(unsafe {
                let c = WKWebExtensionControllerConfiguration::configurationWithIdentifier(
                    &uuid("extensions", key),
                    mtm,
                );
                c.setDefaultWebsiteDataStore(Some(&store));
                WKWebExtensionController::initWithConfiguration(WKWebExtensionController::alloc(mtm), &c)
            });
        }
        let wanted: Vec<(Record, PathBuf)> =
            profile.wanted.values().filter(|e| e.0.enabled).cloned().collect();
        profile.pending = wanted.len();
        profile.ready = wanted.is_empty();
        for (record, folder) in wanted {
            self.load_extension(key, &record, &folder);
        }
    }

    pub fn add_extension(&mut self, key: &str, record: &Record, folder: PathBuf) {
        let p = self.profiles.entry(key.to_owned()).or_default();
        p.wanted
            .insert(record.id.clone(), (record.clone(), folder.clone()));
        if p.opened && p.ready && record.enabled {
            self.unload(key, &record.id);
            self.load_extension(key, record, &folder);
        }
    }

    fn load_extension(&mut self, key: &str, record: &Record, folder: &Path) {
        let (events, profile, id) = (self.events.clone(), key.to_owned(), record.id.clone());
        let Some(mtm) = main_thread() else { return };
        if !has_extensions() {
            return events.push(Event::Added {
                profile,
                id,
                result: Err("Browser extensions need macOS 15.4 or later.".into()),
            });
        }
        let done = RcBlock::new(move |extension: *mut WKWebExtension, error: *mut NSError| {
            // SAFETY: what WebKit gives: an extension, or why there is none.
            let result = unsafe {
                match (Retained::retain(extension), Retained::retain(error)) {
                    (Some(e), _) => Ok(context(&e, &id)),
                    (None, Some(e)) => Err(e.localizedDescription().to_string()),
                    (None, None) => Err("The extension could not be read.".to_owned()),
                }
            };
            events.push(Event::Added {
                profile: profile.clone(),
                id: id.clone(),
                result,
            });
        });
        let url = NSURL::fileURLWithPath_isDirectory(&NSString::from_str(&folder.to_string_lossy()), true);
        // SAFETY: on the main thread, and the class exists.
        unsafe { WKWebExtension::extensionWithResourceBaseURL_completionHandler(&url, &done, mtm) };
    }

    fn read_events(&mut self) {
        for event in std::mem::take(&mut *self.events.0.borrow_mut()) {
            let Event::Added {
                profile: key,
                id,
                result,
            } = event;
            let Some(p) = self.profiles.get_mut(&key) else {
                continue;
            };
            if !p.ready {
                p.pending = p.pending.saturating_sub(1);
                p.ready = p.pending == 0;
            }
            // Turned off or removed while it was read.
            let wanted = p.wanted.get(&id).is_some_and(|w| w.0.enabled);
            let result = result.and_then(|c| {
                if let Some(controller) = p.controller.as_ref().filter(|_| wanted) {
                    // SAFETY: a context made for this controller.
                    unsafe {
                        controller
                            .loadExtensionContext_error(&c)
                            .map_err(|e| e.localizedDescription().to_string())?;
                        if c.webExtension().hasBackgroundContent() {
                            c.loadBackgroundContentWithCompletionHandler(&RcBlock::new(|_: *mut NSError| {}));
                        }
                    }
                    p.loaded.insert(id.clone(), c);
                }
                Ok(id.clone())
            });
            self.answers.push(Answer::Extension {
                profile: key,
                id,
                result,
            });
        }
    }

    fn unload(&mut self, key: &str, id: &str) {
        let Some(p) = self.profiles.get_mut(key) else {
            return;
        };
        if let (Some(c), Some(controller)) = (p.loaded.remove(id), &p.controller) {
            // SAFETY: a context loaded in this controller.
            let _ = unsafe { controller.unloadExtensionContext_error(&c) };
        }
    }

    pub fn enable_extension(&mut self, key: &str, record: &Record) {
        let Some(p) = self.profiles.get_mut(key) else {
            return;
        };
        let Some((r, folder)) = p.wanted.get_mut(&record.id) else {
            return;
        };
        r.enabled = record.enabled;
        let (folder, opened) = (folder.clone(), p.opened);
        if !record.enabled {
            self.unload(key, &record.id);
        } else if opened && !p.loaded.contains_key(&record.id) {
            self.load_extension(key, record, &folder);
        }
    }

    pub fn remove_extension(&mut self, key: &str, record: &Record) {
        self.unload(key, &record.id);
        if let Some(p) = self.profiles.get_mut(key) {
            p.wanted.remove(&record.id);
        }
    }

    pub fn clear(&mut self, key: &str) {
        let Some(mtm) = main_thread() else { return };
        let p = self.profiles.entry(key.to_owned()).or_default();
        let store = p.store.get_or_insert_with(|| data_store(key, false, mtm));
        // SAFETY: on the main thread.
        unsafe {
            let types = WKWebsiteDataStore::allWebsiteDataTypes(mtm);
            let always = NSDate::distantPast();
            store.removeDataOfTypes_modifiedSince_completionHandler(&types, &always, &RcBlock::new(|| {}));
        }
    }

    pub fn take_answers(&mut self) -> Vec<Answer> {
        std::mem::take(&mut self.answers)
    }

    // --- Pointer and keyboard ----------------------------------------------------------------------

    pub fn mouse(&mut self, _: u64, _: Mouse, _: Point) {}

    pub fn show_cursor_of(&mut self, _: WindowId, _: Option<u64>) {}

    /// The pointer is over a page: what it does goes through the view of Veka.
    pub fn let_pointer_through(&mut self, window: WindowId, through: bool) {
        if let Some(layer) = self.layers.get(&window) {
            // SAFETY: the view of an open window.
            unsafe { platform::let_pointer_through(layer.veka, through) };
        }
    }

    /// AppKit moves the keyboard itself: looks at who has it.
    fn look_at_focus(&mut self) {
        let has = |p: &&Page| {
            let first = p.web.window().and_then(|w| w.firstResponder());
            first
                .and_then(|f| f.downcast::<NSView>().ok())
                .is_some_and(|v| v.isDescendantOf(&p.web))
        };
        let now = self.pages.iter().find(|(_, p)| has(p)).map(|(id, _)| *id);
        if now != self.focused {
            self.answers
                .extend(self.focused.map(|old| Answer::Focus(old, false)));
            self.answers.extend(now.map(|new| Answer::Focus(new, true)));
            self.focused = now;
            if now.is_none() {
                self.set_shortcuts(Vec::new());
            }
        }
    }

    pub fn focus(&mut self, _: u64) {}

    pub fn unfocus(&mut self, _: WindowId) {}

    pub fn set_shortcuts(&mut self, shortcuts: Vec<(Key, Modifiers)>) {
        let window = self
            .focused
            .and_then(|id| self.pages.get(&id))
            .and_then(|p| p.window);
        for (id, layer) in &self.layers {
            let keys = if Some(*id) == window {
                shortcuts.clone()
            } else {
                Vec::new()
            };
            // SAFETY: the view of an open window.
            unsafe { platform::set_page_shortcuts(layer.veka, keys) };
        }
    }
}

impl Page {
    fn place(&mut self, window: WindowId, layer: &Layer, rect: Rect) {
        if self.window != Some(window) {
            // SAFETY: the view of Veka is in this one.
            let veka = unsafe { &*layer.veka.cast::<NSView>() };
            layer
                .pages
                .addSubview_positioned_relativeTo(&self.web, NSWindowOrderingMode::Below, Some(veka));
            self.window = Some(window);
            self.frame = Rect::new(0.0, 0.0, 0.0, 0.0);
        }
        if self.frame != rect {
            self.frame = rect;
            self.web.setFrame(NSRect::new(
                NSPoint::new(f64::from(rect.x()), f64::from(rect.y())),
                NSSize::new(f64::from(rect.width()), f64::from(rect.height())),
            ));
        }
    }

    /// Keeps the picture of the page up to date while a material is over it.
    fn take_picture(&mut self, covered: bool, mtm: MainThreadMarker) {
        if !covered {
            if self.picture.take().is_some()
                && let Some(p) = self.weak.upgrade()
            {
                p.update_info(|i| i.picture = None);
            }
            return;
        }
        let picture = self.picture.get_or_insert_default();
        picture.update(&self.web, self.frame.width(), mtm);
        if let (Some(image), Some(p)) = (picture.image(), self.weak.upgrade()) {
            p.update_info(|i| i.picture = Some(image));
        }
    }

    /// Takes the page out of its window. It stays loaded.
    fn hide(&mut self) {
        if let Some(mtm) = main_thread() {
            self.take_picture(false, mtm);
        }
        if self.window.take().is_some() {
            self.web.removeFromSuperview();
        }
    }
}

/// The extension as the profile runs it, with what it asks for: the person who added it agreed.
///
/// # Safety
///
/// On the main thread, where the class exists.
unsafe fn context(extension: &WKWebExtension, id: &str) -> Retained<WKWebExtensionContext> {
    let granted = WKWebExtensionContextPermissionStatus::GrantedExplicitly;
    // SAFETY: guaranteed by the caller.
    unsafe {
        let c = WKWebExtensionContext::contextForExtension(extension);
        // Its storage is found again under this name.
        c.setUniqueIdentifier(&NSString::from_str(id));
        for p in extension.requestedPermissions().to_vec() {
            c.setPermissionStatus_forPermission(granted, &p);
        }
        for p in extension.allRequestedMatchPatterns().to_vec() {
            c.setPermissionStatus_forMatchPattern(granted, &p);
        }
        c
    }
}

fn said(key: &str) -> String {
    veka_ui::translation(&format!("web.{key}")).unwrap_or_else(|| key.to_owned())
}

fn run(page: &WebPage, web: &WKWebView, command: WebCommand, failed: bool) {
    let load = |url: &str| {
        let Some(address) = NSURL::URLWithString(&NSString::from_str(url)) else {
            return fail(page, "This is not an address.");
        };
        // SAFETY: an open page.
        unsafe {
            if address.isFileURL() {
                let folder = address
                    .URLByDeletingLastPathComponent()
                    .unwrap_or_else(|| address.clone());
                web.loadFileURL_allowingReadAccessToURL(&address, &folder);
            } else {
                web.loadRequest(&NSURLRequest::requestWithURL(&address));
            }
        }
    };
    // SAFETY: an open page.
    unsafe {
        match command {
            WebCommand::Load(url) => load(&url),
            WebCommand::LoadHtml(html) => {
                web.loadHTMLString_baseURL(&NSString::from_str(&html), None);
            }
            // WebKit forgot the address of a page that did not open.
            WebCommand::Reload if failed => load(&page.url()),
            WebCommand::Reload => {
                web.reload();
            }
            WebCommand::Stop => web.stopLoading(),
            WebCommand::GoBack => {
                web.goBack();
            }
            WebCommand::GoForward => {
                web.goForward();
            }
            WebCommand::Script(script, done) => {
                let done: RefCell<Option<ScriptResult>> = RefCell::new(Some(done));
                let block = RcBlock::new(move |value: *mut AnyObject, error: *mut NSError| {
                    let Some(done) = done.borrow_mut().take() else {
                        return;
                    };
                    let (value, error) = (value.as_ref(), error.as_ref());
                    done(match error {
                        Some(e) if e.code() == NO_JSON => Ok("null".into()),
                        Some(e) => Err(script_error(e)),
                        None => Ok(value.and_then(json).unwrap_or_else(|| "null".into())),
                    });
                    veka_ui::run_on_main_thread(|| {});
                });
                web.evaluateJavaScript_completionHandler(&NSString::from_str(&script), Some(&block));
            }
        }
    }
}

/// What the script threw, rather than « a JavaScript exception occurred ».
fn script_error(e: &NSError) -> String {
    let message = e
        .userInfo()
        .objectForKey(ns_string!("WKJavaScriptExceptionMessage"));
    let message = message.and_then(|m| m.downcast::<NSString>().ok());
    message.unwrap_or_else(|| e.localizedDescription()).to_string()
}

fn json(value: &AnyObject) -> Option<String> {
    let simple = value.downcast_ref::<NSString>().is_some()
        || value.downcast_ref::<objc2_foundation::NSNumber>().is_some();
    // SAFETY: an object JSON can write: a text, a number, or what it says itself that it can.
    unsafe {
        if !simple && !NSJSONSerialization::isValidJSONObject(value) {
            return None;
        }
        let data = NSJSONSerialization::dataWithJSONObject_options_error(value, FRAGMENTS).ok()?;
        String::from_utf8(data.to_vec()).ok()
    }
}

struct Ivars {
    page: WeakWebPage,
}

define_class!(
    // SAFETY: NSObject asks nothing of its subclasses; no `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "VekaWebDelegate"]
    #[ivars = Ivars]
    struct Delegate;

    impl Delegate {
        // `title`, `URL`, `loading`… changed.
        #[unsafe(method(observeValueForKeyPath:ofObject:change:context:))]
        fn observe(
            &self,
            _path: Option<&NSString>,
            object: Option<&AnyObject>,
            _change: Option<&AnyObject>,
            _context: *mut c_void,
        ) {
            if let Some(web) = object.and_then(|o| o.downcast_ref::<WKWebView>()) {
                self.read(web);
            }
        }
    }

    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl WKNavigationDelegate for Delegate {
        #[unsafe(method(webView:decidePolicyForNavigationAction:decisionHandler:))]
        unsafe fn decide(
            &self,
            web: &WKWebView,
            action: &WKNavigationAction,
            answer: &DynBlock<dyn Fn(WKNavigationActionPolicy)>,
        ) {
            // SAFETY: the action WebKit asks about.
            let (main, url) = unsafe {
                let main = action.targetFrame().is_some_and(|f| f.isMainFrame());
                (main, action.request().URL().and_then(|u| u.absoluteString()))
            };
            let url = url.map(|u| u.to_string()).unwrap_or_default();
            // A part of the page, or a new window: asked elsewhere.
            let allowed = !main || self.ivars().page.upgrade().is_none_or(|p| p.allows(&url));
            answer.call((if allowed {
                WKNavigationActionPolicy::Allow
            } else {
                WKNavigationActionPolicy::Cancel
            },));
            if !allowed {
                self.read(web);
            }
        }

        #[unsafe(method(webView:didStartProvisionalNavigation:))]
        unsafe fn started(&self, web: &WKWebView, _: Option<&WKNavigation>) {
            if let Some(p) = self.ivars().page.upgrade() {
                p.update_info(|i| i.error = None);
            }
            self.read(web);
        }

        #[unsafe(method(webView:didCommitNavigation:))]
        unsafe fn committed(&self, web: &WKWebView, _: Option<&WKNavigation>) {
            if let Some(p) = self.ivars().page.upgrade() {
                p.update_info(|i| i.is_ready = true);
            }
            self.read(web);
        }

        #[unsafe(method(webView:didFailProvisionalNavigation:withError:))]
        unsafe fn not_opened(&self, web: &WKWebView, _: Option<&WKNavigation>, error: &NSError) {
            if CANCELLED.contains(&error.code()) {
                return self.read(web);
            }
            if let Some(p) = self.ivars().page.upgrade() {
                p.update_info(|i| {
                    i.is_loading = false;
                    i.error = Some(error.localizedDescription().to_string());
                });
            }
        }

        #[unsafe(method(webViewWebContentProcessDidTerminate:))]
        unsafe fn died(&self, _: &WKWebView) {
            if let Some(p) = self.ivars().page.upgrade() {
                fail(&p, "The web page stopped working.");
            }
        }
    }

    unsafe impl WKUIDelegate for Delegate {
        #[unsafe(method_id(webView:createWebViewWithConfiguration:forNavigationAction:windowFeatures:))]
        unsafe fn new_window(
            &self,
            _: &WKWebView,
            _: &WKWebViewConfiguration,
            action: &WKNavigationAction,
            _: &WKWindowFeatures,
        ) -> Option<Retained<WKWebView>> {
            // SAFETY: the action WebKit asks about.
            let url = unsafe { action.request().URL() }.and_then(|u| u.absoluteString());
            if let (Some(p), Some(url)) = (self.ivars().page.upgrade(), url) {
                p.open_new_window(&url.to_string());
            }
            None
        }

        #[unsafe(method(webView:runJavaScriptAlertPanelWithMessage:initiatedByFrame:completionHandler:))]
        unsafe fn alert(&self, _: &WKWebView, message: &NSString, _: &WKFrameInfo, done: &DynBlock<dyn Fn()>) {
            self.ask(message, false);
            done.call(());
        }

        #[unsafe(method(webView:runJavaScriptConfirmPanelWithMessage:initiatedByFrame:completionHandler:))]
        unsafe fn confirm(&self, _: &WKWebView, message: &NSString, _: &WKFrameInfo, done: &DynBlock<dyn Fn(Bool)>) {
            done.call((Bool::new(self.ask(message, true)),));
        }

        #[unsafe(method(webView:runOpenPanelWithParameters:initiatedByFrame:completionHandler:))]
        unsafe fn choose_files(
            &self,
            _: &WKWebView,
            parameters: &WKOpenPanelParameters,
            _: &WKFrameInfo,
            done: &DynBlock<dyn Fn(*mut NSArray<NSURL>)>,
        ) {
            let panel = NSOpenPanel::openPanel(self.mtm());
            // SAFETY: what WebKit asks.
            unsafe {
                panel.setAllowsMultipleSelection(parameters.allowsMultipleSelection());
                panel.setCanChooseDirectories(parameters.allowsDirectories());
            }
            panel.setCanChooseFiles(true);
            if panel.runModal() == NSModalResponseOK {
                done.call((Retained::as_ptr(&panel.URLs()).cast_mut(),));
            } else {
                done.call((std::ptr::null_mut(),));
            }
        }
    }
);

impl Delegate {
    fn new(mtm: MainThreadMarker, page: WeakWebPage) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(Ivars { page });
        // SAFETY: the initializer of NSObject.
        unsafe { msg_send![super(this), init] }
    }

    /// Tells the page what WebKit knows of it.
    fn read(&self, web: &WKWebView) {
        let Some(p) = self.ivars().page.upgrade() else {
            return;
        };
        // SAFETY: an open page.
        unsafe {
            p.update_info(|i| {
                i.title = web.title().map(|t| t.to_string()).unwrap_or_default();
                if let Some(url) = web.URL().and_then(|u| u.absoluteString()) {
                    i.url = url.to_string();
                }
                i.is_loading = web.isLoading();
                i.can_go_back = web.canGoBack();
                i.can_go_forward = web.canGoForward();
            });
        }
    }

    /// The question of a page, in a dialog of the system.
    fn ask(&self, message: &NSString, cancel: bool) -> bool {
        let alert = NSAlert::new(self.mtm());
        let url = self.ivars().page.upgrade().map(|p| p.url()).unwrap_or_default();
        let site = url.split('/').nth(2).unwrap_or_default();
        alert.setMessageText(&NSString::from_str(site));
        alert.setInformativeText(message);
        alert.addButtonWithTitle(&NSString::from_str(&said("OK")));
        if cancel {
            alert.addButtonWithTitle(&NSString::from_str(&said("Cancel")));
        }
        alert.runModal() == NSAlertFirstButtonReturn
    }
}

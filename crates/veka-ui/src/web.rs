//! Web pages in the interface ([`WebView`](crate::views::WebView)): what the views and the app read and ask.
//! The app plugs in the browser engine of the system (`veka-app/src/web`): WebView2 on Windows, WebKit on
//! macOS. Without one (a game engine, a test), a page stays empty and its view says so.
//!
//! Main thread only, like the views.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::{Rc, Weak};

use crate::shared::Shared;

/// The answer of [`WebPage::call_javascript`]: the value in JSON, or why the script failed.
pub type ScriptResult = Box<dyn FnOnce(Result<String, String>)>;
/// Whether a page may go to an address ([`WebPage::on_navigate`]).
pub type NavigationHandler = Rc<dyn Fn(&str) -> bool>;
/// What to do with a link that asks for a window of its own ([`WebPage::on_new_window`]).
pub type NewWindowHandler = Rc<dyn Fn(&str)>;

/// What the engine is asked to do with a page.
pub enum WebCommand {
    Load(String),
    LoadHtml(String),
    Reload,
    Stop,
    GoBack,
    GoForward,
    Script(String, ScriptResult),
}

impl std::fmt::Debug for WebCommand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WebCommand::Load(url) => write!(f, "Load({url:?})"),
            WebCommand::LoadHtml(_) => f.write_str("LoadHtml"),
            WebCommand::Reload => f.write_str("Reload"),
            WebCommand::Stop => f.write_str("Stop"),
            WebCommand::GoBack => f.write_str("GoBack"),
            WebCommand::GoForward => f.write_str("GoForward"),
            WebCommand::Script(..) => f.write_str("Script"),
        }
    }
}

/// What is known of a page, kept up to date by the engine.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WebPageInfo {
    /// The address shown.
    pub url: String,
    pub title: String,
    pub is_loading: bool,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    /// Why the last page did not load.
    pub error: Option<String>,
    /// The engine shows the page: its view leaves it visible.
    pub is_ready: bool,
    /// What the page looks like, kept up to date by the engine while a material is over it
    /// ([`WebPlace::covered`](crate::WebPlace::covered)), which bends it. Never drawn itself.
    pub picture: Option<veka_graphics::Image>,
}

struct PageInner {
    id: u64,
    profile: WebProfile,
    info: Shared<WebPageInfo>,
    commands: RefCell<Vec<WebCommand>>,
    on_navigate: RefCell<Option<NavigationHandler>>,
    on_new_window: RefCell<Option<NewWindowHandler>>,
}

/// A web page, as `WebPage` of SwiftUI: what a [`WebView`](crate::views::WebView) shows, and what the app
/// asks of it. It lives as long as one of its clones: a page kept out of the views (another tab) stays
/// loaded.
///
/// ```
/// # use veka_ui::prelude::*;
/// # fn view() -> impl View {
/// let page = State::new_with(|| WebPage::with_url("https://veka.dev")).get();
/// let back = page.clone();
/// VStack![
///     Text(page.title()),
///     Button("Back", move || back.go_back()),
///     WebView(&page),
/// ]
/// # }
/// ```
#[derive(Clone)]
pub struct WebPage(Rc<PageInner>);

impl Drop for PageInner {
    fn drop(&mut self) {
        // Not at the end of the thread, where the count is gone.
        let _ = PAGES.try_with(|p| p.set(p.get() - 1));
        wake();
    }
}

impl PartialEq for WebPage {
    /// The same page (not the same address).
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl std::fmt::Debug for WebPage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let url = self.0.info.with_untracked(|i| i.url.clone());
        write!(f, "WebPage#{}({url:?})", self.0.id)
    }
}

impl Default for WebPage {
    fn default() -> Self {
        Self::new()
    }
}

impl WebPage {
    /// An empty page of the app's own profile: its cookies are kept.
    pub fn new() -> Self {
        Self::with_profile(WebProfile::default())
    }

    /// An empty page of `profile`, whose cookies and extensions it uses.
    pub fn with_profile(profile: WebProfile) -> Self {
        thread_local!(static NEXT: Cell<u64> = const { Cell::new(1) });
        PAGES.set(PAGES.get() + 1);
        WebPage(Rc::new(PageInner {
            id: NEXT.replace(NEXT.get() + 1),
            profile,
            info: Shared::default(),
            commands: RefCell::default(),
            on_navigate: RefCell::default(),
            on_new_window: RefCell::default(),
        }))
    }

    /// A page of the app's own profile that opens `url`.
    pub fn with_url(url: &str) -> Self {
        let page = Self::new();
        page.load(url);
        page
    }

    pub fn profile(&self) -> &WebProfile {
        &self.0.profile
    }

    /// What is known of the page, all at once.
    pub fn info(&self) -> WebPageInfo {
        self.0.info.get()
    }

    /// The address shown; empty before the first one.
    pub fn url(&self) -> String {
        self.0.info.with(|i| i.url.clone())
    }

    pub fn title(&self) -> String {
        self.0.info.with(|i| i.title.clone())
    }

    pub fn is_loading(&self) -> bool {
        self.0.info.with(|i| i.is_loading)
    }

    pub fn can_go_back(&self) -> bool {
        self.0.info.with(|i| i.can_go_back)
    }

    pub fn can_go_forward(&self) -> bool {
        self.0.info.with(|i| i.can_go_forward)
    }

    /// Opens `url`. An address without a scheme gets `https://` (see [`web_address`] for what people type).
    pub fn load(&self, url: &str) {
        let url = with_scheme(url.trim());
        if url.is_empty() {
            return;
        }
        self.0.info.update(|i| {
            i.url = url.clone();
            i.is_loading = true;
            i.error = None;
        });
        self.ask(WebCommand::Load(url));
    }

    /// Shows a page written by the app. It has no address of its own.
    pub fn load_html(&self, html: impl Into<String>) {
        self.ask(WebCommand::LoadHtml(html.into()));
    }

    pub fn reload(&self) {
        self.ask(WebCommand::Reload);
    }

    /// Stops what is loading.
    pub fn stop(&self) {
        self.ask(WebCommand::Stop);
    }

    pub fn go_back(&self) {
        self.ask(WebCommand::GoBack);
    }

    pub fn go_forward(&self) {
        self.ask(WebCommand::GoForward);
    }

    /// Runs `script` in the page; `done` gets its value in JSON (`"\"text\""`, `"3"`, `"null"`).
    pub fn call_javascript(
        &self,
        script: impl Into<String>,
        done: impl FnOnce(Result<String, String>) + 'static,
    ) {
        self.ask(WebCommand::Script(script.into(), Box::new(done)));
    }

    /// Asked before the page goes to another address: `false` stops it.
    pub fn on_navigate(&self, allow: impl Fn(&str) -> bool + 'static) {
        *self.0.on_navigate.borrow_mut() = Some(Rc::new(allow));
    }

    /// Called for a link that asks for a window or a tab of its own. Without it, the page opens it itself.
    pub fn on_new_window(&self, open: impl Fn(&str) + 'static) {
        *self.0.on_new_window.borrow_mut() = Some(Rc::new(open));
    }

    fn ask(&self, command: WebCommand) {
        self.0.commands.borrow_mut().push(command);
        wake();
    }

    // --- For the engine ----------------------------------------------------------------------------

    /// Its number, unique in the app.
    pub fn id(&self) -> u64 {
        self.0.id
    }

    /// What was asked since the last call, for the engine.
    pub fn take_commands(&self) -> Vec<WebCommand> {
        std::mem::take(&mut *self.0.commands.borrow_mut())
    }

    pub fn has_commands(&self) -> bool {
        !self.0.commands.borrow().is_empty()
    }

    /// Reads what is known of the page, without evaluating the view again when it changes.
    pub(crate) fn untracked_info<R>(&self, f: impl FnOnce(&WebPageInfo) -> R) -> R {
        self.0.info.with_untracked(f)
    }

    /// The engine learned something of the page. The views that read it are evaluated again if it changed.
    pub fn update_info(&self, f: impl FnOnce(&mut WebPageInfo)) {
        let before = self.0.info.with_untracked(Clone::clone);
        let mut after = before.clone();
        f(&mut after);
        if after != before {
            self.0.info.set(after);
            wake();
        }
    }

    /// The page wants to go to `url`: whether the app lets it.
    pub fn allows(&self, url: &str) -> bool {
        let handler = self.0.on_navigate.borrow().clone();
        handler.is_none_or(|h| h(url))
    }

    /// The page asks for a new window on `url`.
    pub fn open_new_window(&self, url: &str) {
        let handler = self.0.on_new_window.borrow().clone();
        match handler {
            Some(h) => {
                h(url);
                wake();
            }
            None => self.load(url),
        }
    }

    /// Notes the page without keeping it alive.
    pub fn downgrade(&self) -> WeakWebPage {
        WeakWebPage(Rc::downgrade(&self.0))
    }
}

/// A [`WebPage`] that may be gone.
#[derive(Clone)]
pub struct WeakWebPage(Weak<PageInner>);

impl WeakWebPage {
    pub fn upgrade(&self) -> Option<WebPage> {
        self.0.upgrade().map(WebPage)
    }
}

impl std::fmt::Debug for WeakWebPage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "WeakWebPage({:?})", self.upgrade())
    }
}

// --- Profiles ----------------------------------------------------------------------------------------

/// An extension installed in a [`WebProfile`].
#[derive(Clone, Debug, PartialEq)]
pub struct WebExtension {
    /// Its name among the extensions of the profile, for [`WebProfile::remove_extension`].
    pub id: String,
    pub name: String,
    pub version: String,
    pub enabled: bool,
    /// The address of its own settings, where the engine can open them in a page.
    pub settings_url: Option<String>,
    /// Why the engine refused it.
    pub error: Option<String>,
}

/// What a [`WebProfile`] asks of the app.
#[derive(Clone, Debug, PartialEq)]
pub enum ProfileCommand {
    /// Install the extension of this folder or file.
    AddExtension(PathBuf),
    EnableExtension(String, bool),
    RemoveExtension(String),
    ClearData,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct WebProfileInfo {
    pub extensions: Vec<WebExtension>,
    /// Extensions being copied and loaded.
    pub installing: usize,
    /// Why the last extension was not installed.
    pub error: Option<String>,
}

struct ProfileInner {
    id: u64,
    /// `None`: private.
    name: Option<String>,
    info: Shared<WebProfileInfo>,
    commands: RefCell<Vec<ProfileCommand>>,
}

/// Where pages keep their cookies, their storage and their extensions. Two profiles share nothing. The
/// same name is the same profile, in every window and the next time the app opens.
#[derive(Clone)]
pub struct WebProfile(Rc<ProfileInner>);

impl PartialEq for WebProfile {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl std::fmt::Debug for WebProfile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "WebProfile({:?})", self.0.name)
    }
}

/// The name of the profile of the pages that ask for none.
pub const DEFAULT_PROFILE: &str = "Default";

thread_local! {
    static PROFILES: RefCell<HashMap<String, WebProfile>> = RefCell::default();
    static ENGINE: Cell<bool> = const { Cell::new(false) };
    /// The pages that exist.
    static PAGES: Cell<usize> = const { Cell::new(0) };
}

impl Default for WebProfile {
    /// The app's own profile, kept from one launch to the next.
    fn default() -> Self {
        Self::named(DEFAULT_PROFILE)
    }
}

impl WebProfile {
    /// The profile `name` of the app (`"Work"`), kept from one launch to the next.
    pub fn named(name: &str) -> Self {
        PROFILES.with(|p| {
            p.borrow_mut()
                .entry(name.to_owned())
                .or_insert_with(|| Self::make(Some(name.to_owned())))
                .clone()
        })
    }

    /// A private profile: what its pages keep is forgotten with the last of them. It has no extension.
    pub fn private() -> Self {
        Self::make(None)
    }

    fn make(name: Option<String>) -> Self {
        thread_local!(static NEXT: Cell<u64> = const { Cell::new(1) });
        WebProfile(Rc::new(ProfileInner {
            id: NEXT.replace(NEXT.get() + 1),
            name,
            info: Shared::default(),
            commands: RefCell::default(),
        }))
    }

    /// Its name; `None` for a private one.
    pub fn name(&self) -> Option<&str> {
        self.0.name.as_deref()
    }

    /// Its number, unique in the app.
    pub fn id(&self) -> u64 {
        self.0.id
    }

    pub fn is_private(&self) -> bool {
        self.0.name.is_none()
    }

    /// The extensions installed. They are read once a page of the profile shows.
    pub fn extensions(&self) -> Vec<WebExtension> {
        self.0.info.with(|i| i.extensions.clone())
    }

    /// Whether an extension is being installed.
    pub fn is_installing(&self) -> bool {
        self.0.info.with(|i| i.installing > 0)
    }

    /// Why the last extension was not installed.
    pub fn error(&self) -> Option<String> {
        self.0.info.with(|i| i.error.clone())
    }

    pub fn dismiss_error(&self) {
        self.update_info(|i| i.error = None);
    }

    /// Installs a browser extension (an ad blocker…): its folder, its `manifest.json`, or a `.zip`, `.crx`
    /// or `.xpi`. Veka copies it, so the original can go. The pages already open use it once reloaded.
    pub fn add_extension(&self, path: impl Into<PathBuf>) {
        if self.is_private() {
            let error = "a private profile has no extension".to_owned();
            return self.update_info(|i| i.error = Some(error));
        }
        self.update_info(|i| i.error = None);
        self.ask(ProfileCommand::AddExtension(path.into()));
    }

    pub fn set_extension_enabled(&self, id: &str, enabled: bool) {
        self.update_info(|i| {
            if let Some(e) = i.extensions.iter_mut().find(|e| e.id == id) {
                e.enabled = enabled;
            }
        });
        self.ask(ProfileCommand::EnableExtension(id.to_owned(), enabled));
    }

    pub fn remove_extension(&self, id: &str) {
        self.ask(ProfileCommand::RemoveExtension(id.to_owned()));
    }

    /// Forgets the cookies, the storage and the cache of its pages. The extensions stay.
    pub fn clear_data(&self) {
        self.ask(ProfileCommand::ClearData);
    }

    fn ask(&self, command: ProfileCommand) {
        self.0.commands.borrow_mut().push(command);
        wake();
    }

    /// What was asked since the last call, for the engine.
    pub fn take_commands(&self) -> Vec<ProfileCommand> {
        std::mem::take(&mut *self.0.commands.borrow_mut())
    }

    pub fn has_commands(&self) -> bool {
        !self.0.commands.borrow().is_empty()
    }

    /// The engine learned something of the profile.
    pub fn update_info(&self, f: impl FnOnce(&mut WebProfileInfo)) {
        let before = self.0.info.with_untracked(Clone::clone);
        let mut after = before.clone();
        f(&mut after);
        if after != before {
            self.0.info.set(after);
            wake();
        }
    }

    /// The named profiles used so far, for the engine.
    pub fn all() -> Vec<WebProfile> {
        PROFILES.with(|p| p.borrow().values().cloned().collect())
    }
}

/// Wakes the app, which then reads the commands and draws what changed.
fn wake() {
    if has_web_engine() {
        crate::run_on_main_thread(|| {});
    }
}

/// The app shows web pages on this thread (`false`: a [`WebView`](crate::views::WebView) says it cannot).
pub fn set_web_engine(on: bool) {
    ENGINE.set(on);
}

pub fn has_web_engine() -> bool {
    ENGINE.try_with(Cell::get).unwrap_or(false)
}

/// Whether the app has a page or a profile: without one, the engine has nothing to do.
pub fn uses_web() -> bool {
    PAGES.get() > 0 || PROFILES.with(|p| !p.borrow().is_empty())
}

// --- Addresses ---------------------------------------------------------------------------------------

fn has_scheme(s: &str) -> bool {
    if ["about:", "data:", "blob:", "file:", "mailto:"]
        .iter()
        .any(|p| s.get(..p.len()).is_some_and(|h| h.eq_ignore_ascii_case(p)))
    {
        return true;
    }
    s.split_once("://").is_some_and(|(scheme, _)| {
        scheme.starts_with(|c: char| c.is_ascii_alphabetic())
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
    })
}

/// A computer of one's own: `localhost`, `127.0.0.1:8080`.
fn is_local(host: &str) -> bool {
    let name = host.rsplit_once(':').map_or(host, |(name, _)| name);
    name.eq_ignore_ascii_case("localhost") || name.parse::<std::net::Ipv4Addr>().is_ok()
}

fn host_of(s: &str) -> &str {
    s.split(['/', '?', '#']).next().unwrap_or(s)
}

fn with_scheme(s: &str) -> String {
    if s.is_empty() || has_scheme(s) {
        s.to_owned()
    } else if is_local(host_of(s)) {
        format!("http://{s}")
    } else {
        format!("https://{s}")
    }
}

/// The address for what someone typed in an address bar: an address (`veka.dev`, `localhost:3000`), or else a
/// search, on `search` with `%s` in place of the words.
pub fn web_address(typed: &str, search: &str) -> String {
    let typed = typed.trim();
    let host = host_of(typed);
    let dotted = host
        .split_once('.')
        .is_some_and(|(a, b)| !a.is_empty() && !b.is_empty() && !b.ends_with('.'));
    let address = !typed.contains(char::is_whitespace) && (dotted || is_local(host));
    if typed.is_empty() || address || (has_scheme(typed) && !typed.contains(' ')) {
        return with_scheme(typed);
    }
    let mut words = String::new();
    for b in typed.bytes() {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => words.push(b as char),
            _ => words.push_str(&format!("%{b:02X}")),
        }
    }
    search.replace("%s", &words)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_typed_is_an_address_or_a_search() {
        let go = |s| web_address(s, "https://search.example/?q=%s");
        assert_eq!(go("veka.dev/docs"), "https://veka.dev/docs");
        assert_eq!(go(" http://veka.dev "), "http://veka.dev");
        assert_eq!(go("localhost:3000/a"), "http://localhost:3000/a");
        assert_eq!(go("192.168.1.4"), "http://192.168.1.4");
        assert_eq!(go("about:blank"), "about:blank");
        assert_eq!(go("veka"), "https://search.example/?q=veka");
        assert_eq!(go("what is 3.5?"), "https://search.example/?q=what%20is%203.5%3F");
        assert_eq!(go("été"), "https://search.example/?q=%C3%A9t%C3%A9");
        assert_eq!(go(""), "");
    }

    #[test]
    fn a_name_is_one_profile_and_private_ones_are_apart() {
        assert_eq!(WebProfile::named("Work"), WebProfile::named("Work"));
        assert_ne!(WebProfile::named("Work"), WebProfile::default());
        assert_ne!(WebProfile::private(), WebProfile::private());
    }

    #[test]
    fn a_page_keeps_what_is_asked_until_the_engine_takes_it() {
        let page = WebPage::with_url("veka.dev");
        assert!(page.is_loading());
        page.reload();
        let asked: Vec<String> = page.take_commands().iter().map(|c| format!("{c:?}")).collect();
        assert_eq!(asked, ["Load(\"https://veka.dev\")", "Reload"]);
        assert!(page.take_commands().is_empty());
    }

    #[test]
    fn a_new_window_opens_in_the_page_unless_the_app_takes_it() {
        let page = WebPage::new();
        page.open_new_window("https://a.example/");
        assert_eq!(page.url(), "https://a.example/");
        let seen = Rc::new(RefCell::new(String::new()));
        let s = seen.clone();
        page.on_new_window(move |url| *s.borrow_mut() = url.to_owned());
        page.open_new_window("https://b.example/");
        assert_eq!(*seen.borrow(), "https://b.example/");
        assert_eq!(page.url(), "https://a.example/");
    }

    #[test]
    fn a_private_profile_refuses_extensions() {
        let p = WebProfile::private();
        p.add_extension("/tmp/blocker");
        assert!(p.error().is_some());
        assert!(!p.has_commands());
    }
}

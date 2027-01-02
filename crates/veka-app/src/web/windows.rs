//! WebView2, composed by the system: in each window that shows a page, a visual per page, and the one of Veka's
//! drawing in front of them. WebView2 has no window of its own there, so the pointer is given to it.
//!
//! The pages are visuals of `Windows.UI.Composition`, which the system can capture for the materials over them
//! ([`picture`](super::picture)). Veka's drawing is a visual of DirectComposition, which wgpu presents to.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;

use raw_window_handle::RawWindowHandle;
use veka_foundation::{Key, Modifiers};
use veka_platform::{MouseButton, Point, WindowId};
use veka_platform_windows as platform;
use veka_render_wgpu::gpu_views::NativeGpu;
use veka_ui::web::{WeakWebPage, WebCommand, WebPage};
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::*;
use windows::System::{DispatcherQueue, DispatcherQueueController};
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{Compositor, ContainerVisual};
use windows::Win32::Foundation::{E_INVALIDARG, ERROR_FILE_NOT_FOUND, HWND, POINT, RECT};
use windows::Win32::Graphics::DirectComposition::{
    DCompositionCreateDevice2, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual,
};
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::System::WinRT::{
    CreateDispatcherQueueController, DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT, DispatcherQueueOptions,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetDoubleClickTime, GetKeyState, SetFocus, VIRTUAL_KEY, VK_CONTROL, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON,
    VK_SHIFT, VK_XBUTTON1, VK_XBUTTON2,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, HWND_MESSAGE, SM_CXDOUBLECLK, SM_CYDOUBLECLK, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MBUTTONDBLCLK, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MOUSEHWHEEL, WM_MOUSEMOVE,
    WM_MOUSEWHEEL, WM_RBUTTONDBLCLK, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_XBUTTONDBLCLK, WM_XBUTTONDOWN,
    WM_XBUTTONUP,
};
use windows::core::{BOOL, Error, HSTRING, IUnknown, Interface, PWSTR, Result};
use windows_numerics::{Vector2, Vector3};

use super::picture::Picture;
use super::{Answer, Mouse, Record, Window, fail, key_of, pixels};
use crate::output::Output;

pub(super) const SCHEME: Option<&str> = Some("chrome-extension");
pub(super) const NEEDS_EVENTS: bool = true;

/// What WebView2 said since the last event.
enum Event {
    Environment(Result<ICoreWebView2Environment10>),
    Controller(u64, Result<ICoreWebView2CompositionController>),
    /// The hidden page of a profile that no window shows.
    Helper(String, Result<ICoreWebView2Controller>),
    Extensions(String, Vec<(String, ICoreWebView2BrowserExtension)>),
    Added {
        profile: String,
        id: String,
        result: Result<(String, ICoreWebView2BrowserExtension)>,
    },
    Cleared(String),
    Cursor(u64),
    /// The browser behind the page is gone.
    Died(u64),
    Answer(Answer),
}

#[derive(Clone, Default)]
struct Events(Rc<RefCell<Vec<Event>>>);

impl Events {
    fn push(&self, event: Event) {
        self.0.borrow_mut().push(event);
        veka_ui::run_on_main_thread(|| {});
    }

    fn take(&self) -> Vec<Event> {
        std::mem::take(&mut *self.0.borrow_mut())
    }
}

/// How a window is composed. Dropping the targets puts the window back as it was.
struct Layer {
    hwnd: HWND,
    /// Veka's drawing, in front.
    _target: IDCompositionTarget,
    veka: IDCompositionVisual,
    /// The pages, under it.
    _under: DesktopWindowTarget,
    pages: ContainerVisual,
    /// The GPU that draws the window.
    adapter: u64,
}

/// What makes the visuals of the pages. It needs a queue on its thread, which lives as long.
struct Composer {
    compositor: Compositor,
    _queue: Option<DispatcherQueueController>,
}

impl Composer {
    fn new() -> Result<Self> {
        let queue = match DispatcherQueue::GetForCurrentThread() {
            Ok(_) => None,
            // SAFETY: a structure of the right size.
            Err(_) => Some(unsafe {
                CreateDispatcherQueueController(DispatcherQueueOptions {
                    dwSize: size_of::<DispatcherQueueOptions>() as u32,
                    threadType: DQTYPE_THREAD_CURRENT,
                    apartmentType: DQTAT_COM_NONE,
                })
            }?),
        };
        Ok(Self {
            compositor: Compositor::new()?,
            _queue: queue,
        })
    }
}

enum Environment {
    None,
    Opening,
    Open(ICoreWebView2Environment10),
    Failed(String),
}

/// A page WebView2 shows.
struct View {
    composition: ICoreWebView2CompositionController,
    controller: ICoreWebView2Controller,
    web: ICoreWebView2,
}

impl Drop for View {
    fn drop(&mut self) {
        // SAFETY: the controller is open until here.
        let _ = unsafe { self.controller.Close() };
    }
}

#[derive(Default)]
struct Page {
    weak: Option<WeakWebPage>,
    profile: String,
    view: Option<View>,
    creating: bool,
    /// The window it shows in, and its visual there.
    shown: Option<(WindowId, ContainerVisual)>,
    bounds: [i32; 4],
    scale: f32,
    /// Its capture, for the materials over it, and the one that will replace it, at the new size.
    picture: Option<Picture>,
    next_picture: Option<Picture>,
}

#[derive(Default)]
struct Profile {
    private: bool,
    api: Option<ICoreWebView2Profile7>,
    /// Its extensions are loaded: its pages can go to their addresses.
    ready: bool,
    /// Extensions being loaded before that.
    pending: usize,
    wanted: HashMap<String, (Record, PathBuf)>,
    loaded: HashMap<String, ICoreWebView2BrowserExtension>,
    /// Removed while no page was open.
    removed: Vec<String>,
    /// A page without a window, for what is asked while none shows.
    helper: Option<ICoreWebView2Controller>,
    helper_asked: bool,
    clear: bool,
    clearing: bool,
}

impl Profile {
    /// Its page without a window did not open: what it was for is not done.
    fn give_up(&mut self) {
        (self.clear, self.helper_asked) = (false, false);
        self.removed.clear();
    }
}

pub(super) struct Engine {
    data: Option<PathBuf>,
    events: Events,
    answers: Vec<Answer>,
    environment: Environment,
    device: Option<IDCompositionDevice>,
    composer: Option<Composer>,
    layers: HashMap<WindowId, Layer>,
    refused: HashMap<WindowId, String>,
    /// The system does not capture the pages.
    no_picture: bool,
    pages: HashMap<u64, Page>,
    profiles: HashMap<String, Profile>,
    over: Option<(WindowId, u64)>,
    shortcuts: Rc<RefCell<Vec<(Key, Modifiers)>>>,
    /// The last press: its page, its button, when and where.
    press: Option<(u64, MouseButton, Instant, POINT)>,
}

fn held(key: VIRTUAL_KEY) -> bool {
    // SAFETY: no pointer.
    unsafe { GetKeyState(i32::from(key.0)) < 0 }
}

/// Whether a button of the mouse is down.
pub(super) fn buttons_held() -> bool {
    [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON, VK_XBUTTON1, VK_XBUTTON2]
        .into_iter()
        .any(held)
}

fn virtual_keys() -> COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS {
    let keys = [
        (VK_LBUTTON, 0x01),
        (VK_RBUTTON, 0x02),
        (VK_SHIFT, 0x04),
        (VK_CONTROL, 0x08),
        (VK_MBUTTON, 0x10),
        (VK_XBUTTON1, 0x20),
        (VK_XBUTTON2, 0x40),
    ];
    COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS(keys.into_iter().filter(|k| held(k.0)).map(|k| k.1).sum())
}

/// A text WebView2 gives: `get` fills it.
fn text(get: impl FnOnce(*mut PWSTR) -> Result<()>) -> String {
    let mut p = PWSTR::null();
    match get(&mut p) {
        Ok(()) if !p.is_null() => take_pwstr(p),
        _ => String::new(),
    }
}

fn flag(get: impl FnOnce(*mut BOOL) -> Result<()>) -> bool {
    let mut b = BOOL(0);
    get(&mut b).is_ok() && b.as_bool()
}

fn missing() -> Error {
    Error::from(E_INVALIDARG)
}

impl Engine {
    pub fn new(data: Option<PathBuf>) -> Self {
        Self {
            data,
            events: Events::default(),
            answers: Vec::new(),
            environment: Environment::None,
            device: None,
            composer: None,
            layers: HashMap::new(),
            refused: HashMap::new(),
            no_picture: false,
            pages: HashMap::new(),
            profiles: HashMap::new(),
            over: None,
            shortcuts: Rc::default(),
            press: None,
        }
    }

    // --- Windows -----------------------------------------------------------------------------------

    /// Composes the window `id`: Veka draws in a visual, over those of the pages.
    pub fn open_window(
        &mut self,
        id: WindowId,
        handle: RawWindowHandle,
        output: &mut Output,
    ) -> std::result::Result<(), String> {
        let RawWindowHandle::Win32(h) = handle else {
            return Err("not a window of Windows".into());
        };
        let hwnd = HWND(h.hwnd.get() as *mut _);
        let adapter = NativeGpu::of(output.gpu()).adapter_id;
        let layer = self.compose(hwnd, adapter).map_err(|e| e.to_string())?;
        // SAFETY: the visual lives in the layer, until the window closes.
        unsafe { output.move_to_visual(layer.veka.as_raw()) }.map_err(|e| e.to_string())?;
        self.layers.insert(id, layer);
        self.commit();
        Ok(())
    }

    fn compose(&mut self, hwnd: HWND, adapter: u64) -> Result<Layer> {
        // SAFETY: a window of this thread, and objects made here.
        unsafe {
            let device = match &self.device {
                Some(d) => d.clone(),
                None => {
                    // Only swapchains and pages are composed: no GPU device is needed.
                    let d: IDCompositionDevice = DCompositionCreateDevice2(None::<&IUnknown>)?;
                    self.device.insert(d).clone()
                }
            };
            let target = device.CreateTargetForHwnd(hwnd, true)?;
            let veka = device.CreateVisual()?;
            target.SetRoot(&veka)?;
            let composer = match &mut self.composer {
                Some(c) => c,
                none => none.insert(Composer::new()?),
            };
            let desktop: ICompositorDesktopInterop = composer.compositor.cast()?;
            let under = desktop.CreateDesktopWindowTarget(hwnd, false)?;
            let pages = composer.compositor.CreateContainerVisual()?;
            under.SetRoot(&pages)?;
            Ok(Layer {
                hwnd,
                _target: target,
                veka,
                _under: under,
                pages,
                adapter,
            })
        }
    }

    fn commit(&self) {
        if let Some(d) = &self.device {
            // SAFETY: a device of this thread.
            let _ = unsafe { d.Commit() };
        }
    }

    pub fn refuse_window(&mut self, id: WindowId, why: String) {
        self.refused.insert(id, why);
    }

    pub fn closing(&mut self, id: WindowId) {
        let ids: Vec<u64> = self.pages.keys().copied().collect();
        for page in ids {
            self.hide(page, Some(id));
        }
        self.forget_pages();
        self.layers.remove(&id);
        self.refused.remove(&id);
    }

    pub fn window_moved(&mut self, id: WindowId) {
        for view in self
            .pages
            .values()
            .filter(|p| p.is_in(id))
            .filter_map(|p| p.view.as_ref())
        {
            // Its menus open at the right place.
            // SAFETY: an open controller.
            let _ = unsafe { view.controller.NotifyParentWindowPositionChanged() };
        }
    }

    // --- Pages -------------------------------------------------------------------------------------

    pub fn sync(&mut self, windows: &[Window<'_>]) {
        self.read_events();
        self.forget_pages();
        for w in windows {
            for place in w.pages {
                let id = place.page.id();
                let page = self.pages.entry(id).or_insert_with(|| Page {
                    weak: Some(place.page.downgrade()),
                    profile: key_of(place.page.profile()),
                    ..Page::default()
                });
                let profile = self.profiles.entry(page.profile.clone()).or_default();
                profile.private = place.page.profile().is_private();
                if let Some(why) = self.refused.get(&w.id) {
                    fail(&place.page, why);
                    continue;
                }
                if let Err(e) = self.place(id, w, pixels(place.rect, w.scale)) {
                    fail(&place.page, &e.message());
                }
                self.take_picture(id, w.id, place.covered);
            }
        }
        let gone: Vec<u64> = self
            .pages
            .keys()
            .copied()
            .filter(|id| !windows.iter().any(|w| w.pages.iter().any(|p| p.page.id() == *id)))
            .collect();
        for id in gone {
            self.hide(id, None);
        }
        self.create(windows);
        self.run_commands();
        self.commit();
    }

    /// Puts the page at `bounds` in the window.
    fn place(&mut self, id: u64, w: &Window<'_>, bounds: [i32; 4]) -> Result<()> {
        let (Some(page), Some(layer), Some(composer)) = (
            self.pages.get_mut(&id),
            self.layers.get(&w.id),
            self.composer.as_ref(),
        ) else {
            return Ok(());
        };
        let Some(view) = &page.view else { return Ok(()) };
        // SAFETY: an open controller, and visuals of this thread.
        unsafe {
            let moved = !page.is_in(w.id);
            if moved {
                let visual = composer.compositor.CreateContainerVisual()?;
                layer.pages.Children()?.InsertAtTop(&visual)?;
                view.controller.SetParentWindow(layer.hwnd)?;
                view.composition.SetRootVisualTarget(&visual)?;
                if let Some((old, v)) = page.shown.replace((w.id, visual))
                    && let Some(old) = self.layers.get(&old)
                {
                    let _ = old.pages.Children().and_then(|c| c.Remove(&v));
                }
            }
            if moved || page.bounds != bounds || page.scale != w.scale {
                (page.bounds, page.scale) = (bounds, w.scale);
                if let Ok(c) = view.controller.cast::<ICoreWebView2Controller3>() {
                    let _ = c.SetRasterizationScale(f64::from(w.scale));
                }
                let [left, top, right, bottom] = bounds;
                view.controller.SetBounds(RECT {
                    left,
                    top,
                    right,
                    bottom,
                })?;
                if let Some((_, visual)) = &page.shown {
                    visual.SetOffset(Vector3::new(left as f32, top as f32, 0.0))?;
                    visual.SetSize(Vector2::new((right - left) as f32, (bottom - top) as f32))?;
                }
            }
            if moved {
                view.controller.SetIsVisible(true)?;
            }
        }
        Ok(())
    }

    /// Captures the page while a material is over it, and gives it its picture.
    fn take_picture(&mut self, id: u64, window: WindowId, covered: bool) {
        let (Some(page), Some(layer)) = (self.pages.get_mut(&id), self.layers.get(&window)) else {
            return;
        };
        let Some((_, visual)) = page.shown.as_ref().filter(|_| covered) else {
            return page.forget_picture();
        };
        let [left, top, right, bottom] = page.bounds;
        let size = ((right - left).max(1) as u32, (bottom - top).max(1) as u32);
        let last = page.next_picture.as_ref().or(page.picture.as_ref());
        if last.is_none_or(|p| p.size != size) && !self.no_picture {
            match visual
                .cast()
                .and_then(|v| Picture::start(&v, size, layer.adapter))
            {
                Ok(p) => page.next_picture = Some(p),
                Err(e) => {
                    self.no_picture = true;
                    eprintln!("Veka: the materials over a web page do not bend it: {e}");
                }
            }
        }
        // The one of the old size stays until the new one has a frame.
        if page.next_picture.as_ref().is_some_and(|p| p.image().is_some()) {
            page.picture = page.next_picture.take();
        }
        if let (Some(image), Some(p)) = (page.picture.as_ref().and_then(Picture::image), page.weak()) {
            p.update_info(|i| i.picture = Some(image));
        }
    }

    /// Takes the page out of its window (of `only`, if given). It stays loaded.
    fn hide(&mut self, id: u64, only: Option<WindowId>) {
        let Some(page) = self.pages.get_mut(&id) else {
            return;
        };
        if only.is_some_and(|w| !page.is_in(w)) {
            return;
        }
        let Some((window, visual)) = page.shown.take() else {
            return;
        };
        page.forget_picture();
        // SAFETY: an open controller, and visuals of this thread.
        unsafe {
            if let Some(view) = &page.view {
                let _ = view.controller.SetIsVisible(false);
                let _ = view.composition.SetRootVisualTarget(None::<&IUnknown>);
                // Its window may close: the page would close with it.
                let _ = view.controller.SetParentWindow(HWND_MESSAGE);
            }
            if let Some(layer) = self.layers.get(&window) {
                let _ = layer.pages.Children().and_then(|c| c.Remove(&visual));
            }
        }
    }

    fn forget_pages(&mut self) {
        let gone: Vec<u64> = self
            .pages
            .iter()
            .filter(|(_, p)| p.weak.as_ref().is_none_or(|w| w.upgrade().is_none()))
            .map(|(id, _)| *id)
            .collect();
        for id in gone {
            self.hide(id, None);
            self.pages.remove(&id);
        }
        // Without an open page, the browser ends: what it gave is no longer good.
        let pages = &self.pages;
        self.profiles.retain(|key, p| {
            let used = pages.values().any(|page| page.profile == *key);
            let open = pages
                .values()
                .any(|p| p.profile == *key && (p.creating || p.view.is_some()));
            if p.ready && !p.clearing {
                if let Some(c) = p.helper.take() {
                    p.helper_asked = false;
                    // SAFETY: an open page.
                    let _ = unsafe { c.Close() };
                }
                if !open {
                    (p.api, p.ready) = (None, false);
                    p.loaded.clear();
                }
            }
            used || !p.private
        });
    }

    /// Opens what the pages that show, and the profiles with something to do, still lack.
    fn create(&mut self, windows: &[Window<'_>]) {
        let shown = windows
            .iter()
            .flat_map(|w| w.pages.iter().map(move |p| (w.id, &p.page)));
        let wanted: Vec<(WindowId, WebPage)> = shown
            .filter(|(w, p)| {
                self.layers.contains_key(w)
                    && self
                        .pages
                        .get(&p.id())
                        .is_some_and(|p| p.view.is_none() && !p.creating)
            })
            // A page that failed waits to be asked again.
            .filter(|(_, p)| p.info().error.is_none() || p.has_commands())
            .map(|(w, p)| (w, p.clone()))
            .collect();
        let helpers: Vec<String> = self
            .profiles
            .iter()
            .filter(|(_, p)| (p.clear || !p.removed.is_empty()) && p.api.is_none() && !p.helper_asked)
            .filter(|(k, _)| {
                !self
                    .pages
                    .values()
                    .any(|p| p.profile == **k && (p.creating || p.view.is_some()))
            })
            .map(|(k, _)| k.clone())
            .collect();
        if wanted.is_empty() && helpers.is_empty() {
            return;
        }
        let environment = match &self.environment {
            Environment::Open(e) => e.clone(),
            Environment::Opening => return,
            Environment::Failed(why) => {
                for (_, page) in &wanted {
                    page.take_commands();
                    fail(page, why);
                }
                // « Try Again » looks for WebView2 again.
                if !wanted.is_empty() {
                    self.environment = Environment::None;
                }
                return;
            }
            Environment::None => {
                self.environment = Environment::Opening;
                if let Err(e) = self.open_environment() {
                    self.events.push(Event::Environment(Err(e)));
                }
                return;
            }
        };
        for (window, page) in wanted {
            let Some(layer) = self.layers.get(&window) else {
                continue;
            };
            let id = page.id();
            let Some(p) = self.pages.get_mut(&id) else {
                continue;
            };
            p.creating = true;
            let profile = self.profiles.entry(p.profile.clone()).or_default();
            let events = self.events.clone();
            let handler =
                CreateCoreWebView2CompositionControllerCompletedHandler::create(Box::new(move |r, c| {
                    events.push(Event::Controller(id, r.and_then(|()| c.ok_or_else(missing))));
                    Ok(())
                }));
            // SAFETY: a window of this thread.
            let asked = unsafe {
                options(&environment, &p.profile, profile.private).and_then(|o| {
                    environment.CreateCoreWebView2CompositionControllerWithOptions(layer.hwnd, &o, &handler)
                })
            };
            if let Err(e) = asked {
                self.events.push(Event::Controller(id, Err(e)));
            }
        }
        for key in helpers {
            if let Some(p) = self.profiles.get_mut(&key) {
                p.helper_asked = true;
            }
            let (events, name) = (self.events.clone(), key.clone());
            let handler = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(move |r, c| {
                events.push(Event::Helper(name, r.and_then(|()| c.ok_or_else(missing))));
                Ok(())
            }));
            // SAFETY: a page without a window.
            let asked = unsafe {
                options(&environment, &key, false).and_then(|o| {
                    environment.CreateCoreWebView2ControllerWithOptions(HWND_MESSAGE, &o, &handler)
                })
            };
            if let Err(e) = asked {
                self.events.push(Event::Helper(key, Err(e)));
            }
        }
    }

    fn open_environment(&self) -> Result<()> {
        let data = self.data.clone().ok_or_else(missing)?.join("Engine");
        let options = CoreWebView2EnvironmentOptions::default();
        let events = self.events.clone();
        // SAFETY: the options are not shared yet.
        unsafe {
            options.set_are_browser_extensions_enabled(true);
            let options: ICoreWebView2EnvironmentOptions = options.into();
            CreateCoreWebView2EnvironmentWithOptions(
                None,
                &HSTRING::from(data.as_path()),
                &options,
                &CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |r, e| {
                    let e = r.and_then(|()| e.ok_or_else(missing)).and_then(|e| e.cast());
                    events.push(Event::Environment(e));
                    Ok(())
                })),
            )
        }
    }

    fn run_commands(&mut self) {
        for page in self.pages.values() {
            let (Some(view), Some(p)) = (&page.view, page.weak.as_ref().and_then(WeakWebPage::upgrade))
            else {
                continue;
            };
            if !self.profiles.get(&page.profile).is_some_and(|p| p.ready) {
                continue;
            }
            for command in p.take_commands() {
                // SAFETY: an open page.
                if let Err(e) = unsafe { run(&view.web, command) } {
                    fail(&p, &e.message());
                }
            }
        }
    }

    // --- Answers of WebView2 -----------------------------------------------------------------------

    fn read_events(&mut self) {
        for event in self.events.take() {
            match event {
                Event::Environment(Ok(e)) => self.environment = Environment::Open(e),
                Event::Environment(Err(e)) => {
                    let why = if e.code() == ERROR_FILE_NOT_FOUND.to_hresult() {
                        "The Microsoft Edge WebView2 Runtime is not installed on this computer.".to_owned()
                    } else {
                        e.message()
                    };
                    for p in self.profiles.values_mut() {
                        p.give_up();
                    }
                    self.environment = Environment::Failed(why);
                }
                Event::Controller(id, result) => self.opened(id, result),
                Event::Helper(key, result) => {
                    let Some(p) = self.profiles.get_mut(&key) else {
                        continue;
                    };
                    match result {
                        Ok(c) => {
                            p.helper = Some(c.clone());
                            // SAFETY: an open page.
                            if let Ok(web) = unsafe { c.CoreWebView2() } {
                                self.attach(&key, &web);
                            }
                        }
                        Err(_) => p.give_up(),
                    }
                }
                Event::Extensions(key, list) => self.reconcile(&key, list),
                Event::Added { profile, id, result } => self.added(&profile, id, result),
                Event::Cleared(key) => {
                    if let Some(p) = self.profiles.get_mut(&key) {
                        p.clearing = false;
                    }
                }
                Event::Cursor(id) => {
                    if let Some((window, over)) = self.over
                        && over == id
                    {
                        self.show_cursor_of(window, Some(id));
                    }
                }
                Event::Died(id) => {
                    if let Some(page) = self.pages.get(&id) {
                        let key = page.profile.clone();
                        if let Some(p) = self.profiles.get_mut(&key) {
                            (p.api, p.ready, p.pending) = (None, false, 0);
                            p.loaded.clear();
                        }
                    }
                    self.hide(id, None);
                    if let Some(page) = self.pages.get_mut(&id) {
                        page.view = None;
                        if let Some(p) = page.weak.as_ref().and_then(WeakWebPage::upgrade) {
                            fail(&p, "The web page stopped working.");
                        }
                    }
                    self.environment = Environment::None;
                }
                Event::Answer(a) => self.answers.push(a),
            }
        }
    }

    pub fn take_answers(&mut self) -> Vec<Answer> {
        std::mem::take(&mut self.answers)
    }

    fn opened(&mut self, id: u64, result: Result<ICoreWebView2CompositionController>) {
        let Some(entry) = self.pages.get_mut(&id) else {
            // Gone meanwhile.
            if let Ok(c) = result.and_then(|c| c.cast::<ICoreWebView2Controller>()) {
                // SAFETY: an open page.
                let _ = unsafe { c.Close() };
            }
            return;
        };
        entry.creating = false;
        let Some(page) = entry.weak.as_ref().and_then(WeakWebPage::upgrade) else {
            return;
        };
        // SAFETY: an open page.
        match result.and_then(|c| unsafe { set_up(&page, c, &self.events, &self.shortcuts) }) {
            Ok(view) => {
                let (web, key) = (view.web.clone(), entry.profile.clone());
                entry.view = Some(view);
                // « Try Again » on a page that died: its address, not what was asked of the old one.
                if page.info().error.is_some() && !page.url().is_empty() {
                    page.take_commands();
                    page.load(&page.url());
                }
                self.attach(&key, &web);
            }
            Err(e) => fail(&page, &e.message()),
        }
    }

    // --- Profiles ----------------------------------------------------------------------------------

    pub fn open_profile(&mut self, key: &str, extensions: Vec<(Record, PathBuf)>) {
        let wanted = extensions.into_iter().map(|e| (e.0.id.clone(), e)).collect();
        self.profiles.entry(key.to_owned()).or_default().wanted = wanted;
    }

    /// The first page of a profile gives the profile: its extensions load before any address.
    fn attach(&mut self, key: &str, web: &ICoreWebView2) {
        let p = self.profiles.entry(key.to_owned()).or_default();
        if p.ready || p.api.is_some() {
            return;
        }
        // SAFETY: an open page.
        let api = unsafe { web.cast::<ICoreWebView2_13>().and_then(|w| w.Profile()) }
            .and_then(|p| p.cast::<ICoreWebView2Profile7>());
        let api = match api {
            Ok(api) if !p.private => api,
            // A private page, or a WebView2 from before the extensions.
            _ => {
                p.ready = true;
                return;
            }
        };
        p.api = Some(api.clone());
        let (events, name) = (self.events.clone(), key.to_owned());
        let handler = ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(move |_, list| {
            let list = list.map(|l| extensions_of(&l)).unwrap_or_default();
            events.push(Event::Extensions(name, list));
            Ok(())
        }));
        // SAFETY: an open profile.
        if unsafe { api.GetBrowserExtensions(&handler) }.is_err() {
            p.ready = true;
        }
        self.clear_now(key);
    }

    /// What WebView2 kept from the last launch, against what the profile has.
    fn reconcile(&mut self, key: &str, list: Vec<(String, ICoreWebView2BrowserExtension)>) {
        let Some(p) = self.profiles.get_mut(key) else {
            return;
        };
        let wanted: Vec<(Record, PathBuf)> = p.wanted.values().cloned().collect();
        for (id, e) in list {
            let record = wanted.iter().find(|(r, _)| r.engine.as_ref() == Some(&id));
            // SAFETY: an extension of an open profile.
            unsafe {
                match record {
                    Some((r, _)) => {
                        if flag(|b| e.IsEnabled(b)) != r.enabled {
                            let _ = e.Enable(r.enabled, &done());
                        }
                        p.loaded.insert(id, e);
                    }
                    None if p.removed.contains(&id) => {
                        let _ = e.Remove(&removed());
                    }
                    // WebView2 has some of its own.
                    None => {}
                }
            }
        }
        p.removed.clear();
        let missing: Vec<(Record, PathBuf)> = wanted
            .into_iter()
            .filter(|(r, _)| r.engine.as_ref().is_none_or(|id| !p.loaded.contains_key(id)))
            .collect();
        p.ready = missing.is_empty();
        p.pending = missing.len();
        for (record, folder) in missing {
            self.load_extension(key, &record, folder);
        }
    }

    pub fn add_extension(&mut self, key: &str, record: &Record, folder: PathBuf) {
        let p = self.profiles.entry(key.to_owned()).or_default();
        p.wanted
            .insert(record.id.clone(), (record.clone(), folder.clone()));
        if p.ready {
            self.load_extension(key, record, folder);
        }
    }

    fn load_extension(&mut self, key: &str, record: &Record, folder: PathBuf) {
        let Some(api) = self.profiles.get(key).and_then(|p| p.api.clone()) else {
            self.answers.push(Answer::Extension {
                profile: key.to_owned(),
                id: record.id.clone(),
                result: Err("This version of WebView2 has no extensions: update Microsoft Edge.".into()),
            });
            return;
        };
        let (events, profile, id) = (self.events.clone(), key.to_owned(), record.id.clone());
        let answer = move |result| events.push(Event::Added { profile, id, result });
        let handler = ProfileAddBrowserExtensionCompletedHandler::create(Box::new({
            let answer = answer.clone();
            move |r, e| {
                let e = r.and_then(|()| e.ok_or_else(missing));
                // SAFETY: the extension just added.
                answer(e.map(|e| (text(|p| unsafe { e.Id(p) }), e)));
                Ok(())
            }
        }));
        // SAFETY: an open profile.
        if let Err(e) = unsafe { api.AddBrowserExtension(&HSTRING::from(folder.as_path()), &handler) } {
            answer(Err(e));
        }
    }

    fn added(&mut self, key: &str, id: String, result: Result<(String, ICoreWebView2BrowserExtension)>) {
        let Some(p) = self.profiles.get_mut(key) else {
            return;
        };
        if !p.ready {
            p.pending = p.pending.saturating_sub(1);
            p.ready = p.pending == 0;
        }
        let result = result.map(|(engine, e)| {
            match p.wanted.get_mut(&id) {
                Some((r, _)) => {
                    r.engine = Some(engine.clone());
                    if !r.enabled {
                        // SAFETY: an extension of an open profile.
                        let _ = unsafe { e.Enable(false, &done()) };
                    }
                    p.loaded.insert(engine.clone(), e);
                }
                // Removed while it was loading.
                None => {
                    // SAFETY: as above.
                    let _ = unsafe { e.Remove(&removed()) };
                }
            }
            engine
        });
        self.answers.push(Answer::Extension {
            profile: key.to_owned(),
            id,
            result: result.map_err(|e| e.message()),
        });
    }

    pub fn enable_extension(&mut self, key: &str, record: &Record) {
        let Some(p) = self.profiles.get_mut(key) else {
            return;
        };
        if let Some((r, _)) = p.wanted.get_mut(&record.id) {
            r.enabled = record.enabled;
        }
        if let Some(e) = record.engine.as_ref().and_then(|id| p.loaded.get(id)) {
            // SAFETY: an extension of an open profile.
            let _ = unsafe { e.Enable(record.enabled, &done()) };
        }
    }

    pub fn remove_extension(&mut self, key: &str, record: &Record) {
        let Some(p) = self.profiles.get_mut(key) else {
            return;
        };
        p.wanted.remove(&record.id);
        let Some(id) = &record.engine else { return };
        match p.loaded.remove(id) {
            Some(e) => {
                // SAFETY: an extension of an open profile.
                let _ = unsafe { e.Remove(&removed()) };
            }
            None => p.removed.push(id.clone()),
        }
    }

    pub fn clear(&mut self, key: &str) {
        self.profiles.entry(key.to_owned()).or_default().clear = true;
        self.clear_now(key);
    }

    /// Clears the data of a profile that asks for it, once one of its pages is open.
    fn clear_now(&mut self, key: &str) {
        let Some(p) = self.profiles.get_mut(key) else {
            return;
        };
        let Some(api) = p.api.clone().filter(|_| p.clear) else {
            return;
        };
        (p.clear, p.clearing) = (false, true);
        let (events, name) = (self.events.clone(), key.to_owned());
        let handler = ClearBrowsingDataCompletedHandler::create(Box::new(move |_| {
            events.push(Event::Cleared(name));
            Ok(())
        }));
        // SAFETY: an open profile.
        let asked = unsafe {
            api.cast::<ICoreWebView2Profile2>()
                .and_then(|p| p.ClearBrowsingDataAll(&handler))
        };
        p.clearing = asked.is_ok();
    }

    // --- Pointer and keyboard ----------------------------------------------------------------------

    fn view(&self, id: u64) -> Option<(&Page, &View)> {
        let page = self.pages.get(&id)?;
        Some((page, page.view.as_ref()?))
    }

    pub fn mouse(&mut self, id: u64, mouse: Mouse, at: Point) {
        let Some((page, view)) = self.view(id) else { return };
        let (composition, scale) = (view.composition.clone(), page.scale);
        let point = POINT {
            x: (at.x * scale).round() as i32 - page.bounds[0],
            y: (at.y * scale).round() as i32 - page.bounds[1],
        };
        let mut keys = virtual_keys();
        let send = |kind: i32, keys, data: u32, point| {
            // SAFETY: an open page. The kinds are the window messages of the same events.
            let _ =
                unsafe { composition.SendMouseInput(COREWEBVIEW2_MOUSE_EVENT_KIND(kind), keys, data, point) };
        };
        match mouse {
            Mouse::Move => send(WM_MOUSEMOVE as i32, keys, 0, point),
            Mouse::Leave => {
                let none = COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_NONE;
                send(COREWEBVIEW2_MOUSE_EVENT_KIND_LEAVE.0, none, 0, POINT::default());
            }
            Mouse::Scroll(delta) => {
                let (x, y) = platform::wheel_units(delta);
                if x != 0 {
                    send(WM_MOUSEHWHEEL as i32, keys, x as u32, point);
                }
                if y != 0 {
                    send(WM_MOUSEWHEEL as i32, keys, y as u32, point);
                }
            }
            Mouse::Zoom(delta) => {
                keys.0 |= COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_CONTROL.0;
                send(
                    WM_MOUSEWHEEL as i32,
                    keys,
                    (delta * 1200.0).round() as i32 as u32,
                    point,
                );
            }
            Mouse::Button(button, pressed) => {
                let (down, up, double, data) = match button {
                    MouseButton::Primary => (WM_LBUTTONDOWN, WM_LBUTTONUP, WM_LBUTTONDBLCLK, 0),
                    MouseButton::Secondary => (WM_RBUTTONDOWN, WM_RBUTTONUP, WM_RBUTTONDBLCLK, 0),
                    MouseButton::Middle => (WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MBUTTONDBLCLK, 0),
                    MouseButton::Other(n) => (WM_XBUTTONDOWN, WM_XBUTTONUP, WM_XBUTTONDBLCLK, u32::from(n)),
                };
                let kind = match pressed {
                    true if self.is_double(id, button, point) => double,
                    true => down,
                    false => up,
                };
                send(kind as i32, keys, data, point);
            }
        }
    }

    /// Whether this press is the second of a double click.
    fn is_double(&mut self, id: u64, button: MouseButton, at: POINT) -> bool {
        // SAFETY: no pointer.
        let (time, w, h) = unsafe {
            (
                GetDoubleClickTime(),
                GetSystemMetrics(SM_CXDOUBLECLK),
                GetSystemMetrics(SM_CYDOUBLECLK),
            )
        };
        let double = self.press.take().is_some_and(|(page, b, when, p)| {
            page == id
                && b == button
                && when.elapsed().as_millis() <= u128::from(time)
                && (at.x - p.x).abs() <= w / 2
                && (at.y - p.y).abs() <= h / 2
        });
        if !double {
            self.press = Some((id, button, Instant::now(), at));
        }
        double
    }

    pub fn show_cursor_of(&mut self, window: WindowId, page: Option<u64>) {
        self.over = page.map(|p| (window, p));
        let Some(layer) = self.layers.get(&window) else {
            return;
        };
        let cursor = page.and_then(|p| self.view(p)).and_then(|(_, v)| {
            let mut cursor = Default::default();
            // SAFETY: an open page.
            unsafe { v.composition.Cursor(&mut cursor) }.ok()?;
            Some(cursor.0 as isize)
        });
        platform::set_page_cursor(layer.hwnd.0 as isize, cursor);
    }

    /// The pointer is given to the pages one event at a time.
    pub fn let_pointer_through(&mut self, _: WindowId, _: bool) {}

    pub fn focus(&mut self, id: u64) {
        if let Some((_, view)) = self.view(id) {
            // SAFETY: an open page.
            let _ = unsafe {
                view.controller
                    .MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC)
            };
        }
    }

    /// Gives the keyboard back to the window.
    pub fn unfocus(&mut self, window: WindowId) {
        if let Some(layer) = self.layers.get(&window) {
            // SAFETY: a window of this thread.
            let _ = unsafe { SetFocus(Some(layer.hwnd)) };
        }
    }

    /// The keys the app answers while a page has the keyboard.
    pub fn set_shortcuts(&mut self, shortcuts: Vec<(Key, Modifiers)>) {
        *self.shortcuts.borrow_mut() = shortcuts;
    }
}

impl Page {
    fn weak(&self) -> Option<WebPage> {
        self.weak.as_ref()?.upgrade()
    }

    fn forget_picture(&mut self) {
        self.next_picture = None;
        if self.picture.take().is_some()
            && let Some(p) = self.weak()
        {
            p.update_info(|i| i.picture = None);
        }
    }

    fn is_in(&self, window: WindowId) -> bool {
        self.shown.as_ref().is_some_and(|s| s.0 == window)
    }
}

/// A call whose end changes nothing.
fn done() -> ICoreWebView2BrowserExtensionEnableCompletedHandler {
    BrowserExtensionEnableCompletedHandler::create(Box::new(|_| Ok(())))
}

fn removed() -> ICoreWebView2BrowserExtensionRemoveCompletedHandler {
    BrowserExtensionRemoveCompletedHandler::create(Box::new(|_| Ok(())))
}

fn extensions_of(list: &ICoreWebView2BrowserExtensionList) -> Vec<(String, ICoreWebView2BrowserExtension)> {
    let mut count = 0;
    // SAFETY: a list WebView2 just gave.
    unsafe {
        let _ = list.Count(&mut count);
        (0..count)
            .filter_map(|i| list.GetValueAtIndex(i).ok())
            .map(|e| (text(|p| e.Id(p)), e))
            .collect()
    }
}

/// # Safety
///
/// An open environment.
unsafe fn options(
    environment: &ICoreWebView2Environment10,
    profile: &str,
    private: bool,
) -> Result<ICoreWebView2ControllerOptions> {
    // SAFETY: guaranteed by the caller.
    unsafe {
        let o = environment.CreateCoreWebView2ControllerOptions()?;
        o.SetProfileName(&HSTRING::from(profile))?;
        o.SetIsInPrivateModeEnabled(private)?;
        Ok(o)
    }
}

/// Listens to a page just open.
///
/// # Safety
///
/// An open page of this thread.
unsafe fn set_up(
    page: &WebPage,
    composition: ICoreWebView2CompositionController,
    events: &Events,
    shortcuts: &Rc<RefCell<Vec<(Key, Modifiers)>>>,
) -> Result<View> {
    let id = page.id();
    let weak = page.downgrade();
    let mut token = 0;
    /// What an event changes of the page, if it still exists.
    fn update(weak: &WeakWebPage, f: impl FnOnce(&mut veka_ui::web::WebPageInfo)) {
        if let Some(p) = weak.upgrade() {
            p.update_info(f);
        }
    }
    // SAFETY: guaranteed by the caller.
    unsafe {
        let controller: ICoreWebView2Controller = composition.cast()?;
        let web = controller.CoreWebView2()?;
        if let Ok(c) = controller.cast::<ICoreWebView2Controller3>() {
            c.SetShouldDetectMonitorScaleChanges(false)?;
        }
        let settings = web.Settings()?;
        // Veka says itself that a page did not open.
        settings.SetIsBuiltInErrorPageEnabled(false)?;
        settings.SetIsStatusBarEnabled(false)?;
        settings.SetAreDevToolsEnabled(cfg!(debug_assertions))?;

        let w = weak.clone();
        web.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                let (Some(args), Some(p)) = (args, w.upgrade()) else {
                    return Ok(());
                };
                let url = text(|t| args.Uri(t));
                if p.allows(&url) {
                    p.update_info(|i| {
                        i.is_loading = true;
                        i.error = None;
                        if !url.starts_with("data:text/html") {
                            i.url = url;
                        }
                    });
                } else {
                    args.SetCancel(true)?;
                }
                Ok(())
            })),
            &mut token,
        )?;
        let w = weak.clone();
        web.add_ContentLoading(
            &ContentLoadingEventHandler::create(Box::new(move |_, _| {
                update(&w, |i| i.is_ready = true);
                Ok(())
            })),
            &mut token,
        )?;
        let w = weak.clone();
        web.add_SourceChanged(
            &SourceChangedEventHandler::create(Box::new(move |web, _| {
                if let Some(web) = web {
                    update(&w, |i| i.url = text(|t| web.Source(t)));
                }
                Ok(())
            })),
            &mut token,
        )?;
        let w = weak.clone();
        web.add_HistoryChanged(
            &HistoryChangedEventHandler::create(Box::new(move |web, _| {
                if let Some(web) = web {
                    update(&w, |i| {
                        i.can_go_back = flag(|b| web.CanGoBack(b));
                        i.can_go_forward = flag(|b| web.CanGoForward(b));
                    });
                }
                Ok(())
            })),
            &mut token,
        )?;
        let w = weak.clone();
        web.add_DocumentTitleChanged(
            &DocumentTitleChangedEventHandler::create(Box::new(move |web, _| {
                if let Some(web) = web {
                    update(&w, |i| i.title = text(|t| web.DocumentTitle(t)));
                }
                Ok(())
            })),
            &mut token,
        )?;
        let w = weak.clone();
        web.add_NavigationCompleted(
            &NavigationCompletedEventHandler::create(Box::new(move |web, args| {
                let (Some(web), Some(args)) = (web, args) else {
                    return Ok(());
                };
                let ok = flag(|b| args.IsSuccess(b));
                let mut status = COREWEBVIEW2_WEB_ERROR_STATUS::default();
                args.WebErrorStatus(&mut status)?;
                update(&w, |i| {
                    i.is_loading = false;
                    if ok {
                        i.is_ready = true;
                    } else if status == COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED {
                        // Stopped, or refused by the app: the page before is still there.
                        i.url = text(|t| web.Source(t));
                    } else if let Some(why) = why(status) {
                        i.error = Some(why.to_owned());
                    }
                });
                Ok(())
            })),
            &mut token,
        )?;
        let w = weak.clone();
        web.add_NewWindowRequested(
            &NewWindowRequestedEventHandler::create(Box::new(move |_, args| {
                if let (Some(args), Some(p)) = (args, w.upgrade()) {
                    args.SetHandled(true)?;
                    p.open_new_window(&text(|t| args.Uri(t)));
                }
                Ok(())
            })),
            &mut token,
        )?;
        let (e, w) = (events.clone(), weak.clone());
        web.add_ProcessFailed(
            &ProcessFailedEventHandler::create(Box::new(move |_, args| {
                let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
                if let Some(args) = args {
                    args.ProcessFailedKind(&mut kind)?;
                }
                if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED {
                    e.push(Event::Died(id));
                } else if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED {
                    update(&w, |i| {
                        i.is_loading = false;
                        i.error = Some("The web page stopped working.".into());
                    });
                }
                Ok(())
            })),
            &mut token,
        )?;
        let e = events.clone();
        composition.add_CursorChanged(
            &CursorChangedEventHandler::create(Box::new(move |_, _| {
                e.push(Event::Cursor(id));
                Ok(())
            })),
            &mut token,
        )?;
        for on in [true, false] {
            let e = events.clone();
            let handler = FocusChangedEventHandler::create(Box::new(move |_, _| {
                e.push(Event::Answer(Answer::Focus(id, on)));
                Ok(())
            }));
            if on {
                controller.add_GotFocus(&handler, &mut token)?;
            } else {
                controller.add_LostFocus(&handler, &mut token)?;
            }
        }
        // ⇥ past the last link: back to the views.
        controller.add_MoveFocusRequested(
            &MoveFocusRequestedEventHandler::create(Box::new(move |c, args| {
                if let (Some(c), Some(args)) = (c, args) {
                    let mut hwnd = HWND::default();
                    c.ParentWindow(&mut hwnd)?;
                    let _ = SetFocus(Some(hwnd));
                    args.SetHandled(true)?;
                }
                Ok(())
            })),
            &mut token,
        )?;
        let (e, shortcuts) = (events.clone(), shortcuts.clone());
        controller.add_AcceleratorKeyPressed(
            &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                let (mut kind, mut key) = (COREWEBVIEW2_KEY_EVENT_KIND::default(), 0);
                args.KeyEventKind(&mut kind)?;
                args.VirtualKey(&mut key)?;
                let down = kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
                    || kind == COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN;
                let (key, modifiers) = (
                    platform::key_of(VIRTUAL_KEY(key as u16)),
                    platform::held_modifiers(),
                );
                if let Some(key) = key.filter(|_| down)
                    && shortcuts.borrow().contains(&(key, modifiers))
                {
                    args.SetHandled(true)?;
                    e.push(Event::Answer(Answer::Key(key, modifiers)));
                }
                Ok(())
            })),
            &mut token,
        )?;
        Ok(View {
            composition,
            controller,
            web,
        })
    }
}

/// # Safety
///
/// An open page of this thread.
unsafe fn run(web: &ICoreWebView2, command: WebCommand) -> Result<()> {
    // SAFETY: guaranteed by the caller.
    unsafe {
        match command {
            WebCommand::Load(url) => web.Navigate(&HSTRING::from(url)),
            WebCommand::LoadHtml(html) => web.NavigateToString(&HSTRING::from(html)),
            WebCommand::Reload => web.Reload(),
            WebCommand::Stop => web.Stop(),
            WebCommand::GoBack => web.GoBack(),
            WebCommand::GoForward => web.GoForward(),
            WebCommand::Script(script, done) => {
                let script = HSTRING::from(script);
                let Ok(web) = web.cast::<ICoreWebView2_21>() else {
                    // An older WebView2 does not tell a failure from `null`.
                    let handler = ExecuteScriptCompletedHandler::create(Box::new(move |r, value| {
                        done(r.map(|()| value).map_err(|e| e.message()));
                        veka_ui::run_on_main_thread(|| {});
                        Ok(())
                    }));
                    return web.ExecuteScript(&script, &handler);
                };
                let handler = ExecuteScriptWithResultCompletedHandler::create(Box::new(move |r, result| {
                    let result = r.and_then(|()| result.ok_or_else(missing));
                    done(match result {
                        Ok(r) if flag(|b| r.Succeeded(b)) => Ok(text(|t| r.ResultAsJson(t))),
                        Ok(r) => Err(r
                            .Exception()
                            .map_or_else(|e| e.message(), |e| text(|t| e.Message(t)))),
                        Err(e) => Err(e.message()),
                    });
                    veka_ui::run_on_main_thread(|| {});
                    Ok(())
                }));
                web.ExecuteScriptWithResult(&script, &handler)
            }
        }
    }
}

/// Why a page did not open. `None`: the page is there, with what the server answered.
fn why(status: COREWEBVIEW2_WEB_ERROR_STATUS) -> Option<&'static str> {
    Some(match status {
        COREWEBVIEW2_WEB_ERROR_STATUS_HOST_NAME_NOT_RESOLVED => "This site was not found.",
        COREWEBVIEW2_WEB_ERROR_STATUS_DISCONNECTED => "The computer is not connected to the Internet.",
        COREWEBVIEW2_WEB_ERROR_STATUS_TIMEOUT => "The site took too long to answer.",
        COREWEBVIEW2_WEB_ERROR_STATUS_CANNOT_CONNECT
        | COREWEBVIEW2_WEB_ERROR_STATUS_SERVER_UNREACHABLE
        | COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_ABORTED
        | COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_RESET => "The site does not answer.",
        COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_COMMON_NAME_IS_INCORRECT
        | COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_EXPIRED
        | COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_IS_INVALID
        | COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_REVOKED
        | COREWEBVIEW2_WEB_ERROR_STATUS_CLIENT_CERTIFICATE_CONTAINS_ERRORS => {
            "The connection to this site is not secure."
        }
        // 404 and the like: the server's own page shows.
        COREWEBVIEW2_WEB_ERROR_STATUS_UNKNOWN => return None,
        _ => "The page could not be loaded.",
    })
}

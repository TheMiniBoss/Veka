//! Launch windows have independent lifetimes. On Windows the splash owns a
//! separate message loop so opening a large project cannot stall its animation.
use crate::input::{completion_state, route_tab};
use std::{cell::Cell, rc::Rc};
use veka::lang::Program;
use veka_platform::{Key, Platform, PlatformApp, PlatformContext, PlatformEvent};
#[cfg(target_os = "macos")]
use veka_platform_macos::{self as native, MacPlatform as NativePlatform};
#[cfg(windows)]
use veka_platform_windows::{self as native, WindowsPlatform as NativePlatform};

struct Clipboard;
impl veka::ui::Clipboard for Clipboard {
    fn get(&self) -> Option<String> {
        native::clipboard_text()
    }
    fn set(&self, text: &str) {
        native::set_clipboard_text(text);
    }
}

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use veka::lang::Val;
use veka_platform::WindowId;

#[derive(Default)]
struct Gate {
    rendered: AtomicBool,
    #[cfg(windows)]
    closed: AtomicBool,
    #[cfg(windows)]
    wake: std::sync::OnceLock<veka_platform::Waker>,
}

/// Also release the main window if splash creation or rendering fails.
#[cfg(windows)]
struct Release(Arc<Gate>);
#[cfg(windows)]
impl Drop for Release {
    fn drop(&mut self) {
        self.0.closed.store(true, Ordering::Release);
        if let Some(wake) = self.0.wake.get() {
            wake();
        }
    }
}

/// One handshake per launch. No views or GPU handles cross UI threads.
pub struct Launch {
    ready: Arc<Gate>,
    #[cfg(windows)]
    started: std::sync::mpsc::Receiver<()>,
}

#[cfg(windows)]
struct Artwork;

#[cfg(windows)]
impl veka::lang::System for Artwork {
    fn call(&self, name: &str, args: &[Val]) -> Option<Result<Val, String>> {
        match name {
            "appVersion" => Some(Ok(Val::from(veka::version::display()))),
            _ => crate::launch_art(name, args),
        }
    }
}

impl Launch {
    pub fn start(title: &'static str) -> Self {
        let ready = Arc::new(Gate::default());
        #[cfg(windows)]
        {
            // Each Win32 thread has its own message queue. Keep animating even
            // while plugins, project files and the main renderer initialize.
            let (tx, started) = std::sync::mpsc::channel();
            let release = Release(ready.clone());
            let _ = std::thread::Builder::new()
                .name("Veka splash".into())
                .spawn(move || {
                    let mut app = veka::app::App::new()
                        .hot_reload(false)
                        .host_system(Rc::new(Artwork));
                    let splash = Splash::new(&mut app, title);
                    if let Err(e) = app.run_on(LaunchPlatform {
                        ready: release.0.clone(),
                        splash: Some(splash),
                        active: Rc::default(),
                        started: Some(tx),
                    }) {
                        eprintln!("Splash: {e}");
                    }
                    drop(release);
                });
            Self { ready, started }
        }
        #[cfg(target_os = "macos")]
        {
            let _ = title;
            Self { ready }
        }
    }

    pub fn run(self, app: veka::app::App, editor: Option<&Program>) -> Result<(), veka::app::AppError> {
        // App::run_on leaves these native services to its caller.
        veka::ui::set_clipboard(Rc::new(Clipboard));
        veka::app::install_open_url();
        #[cfg(windows)]
        let splash = {
            // Start the main loop after the splash registered its host, so the
            // editor owns the plugin refresher. A failed splash drops the sender.
            let _ = self.started.recv();
            None
        };
        #[cfg(target_os = "macos")]
        let (app, splash) = {
            // AppKit requires both windows to live on the main thread.
            let mut app = app;
            let splash = Splash::new(&mut app, crate::TITLE);
            (app, Some(splash))
        };
        app.run_on(LaunchPlatform {
            ready: self.ready,
            splash,
            active: editor.map(completion_state).unwrap_or_default(),
            #[cfg(windows)]
            started: None,
        })
    }
}

struct Splash {
    program: Program,
    title: &'static str,
    first_frame: Option<Instant>,
    skip: Rc<Cell<bool>>,
    finished: Rc<Cell<bool>>,
    fading: bool,
}

impl Splash {
    fn new(app: &mut veka::app::App, title: &'static str) -> Self {
        let source = [crate::AURORA_VK, crate::STARTUP_VK].join("\n");
        let program = app.window_vk_source(crate::floating_window(title, 660., 420.), &source, "Startup");
        let skip = Rc::new(Cell::new(false));
        let finished = Rc::new(Cell::new(false));
        let (shorten, close) = (skip.clone(), finished.clone());
        program.on_event(move |_, event, _| match event {
            "skip" => shorten.set(true),
            "finished" => close.set(true),
            _ => (),
        });
        program.set_model(Self::model(title, false));
        Self {
            program,
            title,
            first_frame: None,
            skip,
            finished,
            fading: false,
        }
    }

    fn model(title: &str, ready: bool) -> Val {
        Val::record([("title", Val::from(title)), ("ready", Val::Bool(ready))])
    }

    fn before_frame(&mut self, window: &dyn veka_platform::PlatformWindow, ready: bool) {
        #[cfg(windows)]
        float_splash(window);
        let Some(start) = self.first_frame else {
            #[cfg(target_os = "macos")]
            float_splash(window);
            return;
        };
        if !self.fading && ready && (self.skip.get() || start.elapsed() >= Duration::from_millis(1450)) {
            self.fading = true;
            self.program.set_model(Self::model(self.title, true));
        }
    }
}

struct LaunchPlatform {
    active: Rc<Cell<bool>>,
    ready: Arc<Gate>,
    splash: Option<Splash>,
    #[cfg(windows)]
    started: Option<std::sync::mpsc::Sender<()>>,
}

impl Platform for LaunchPlatform {
    fn run(self, app: Box<dyn PlatformApp>) -> veka_platform::Result<()> {
        NativePlatform::new().run(Box::new(LaunchEvents {
            app,
            launch: self,
            main: None,
            #[cfg(windows)]
            hidden: None,
        }))
    }
}

struct LaunchEvents {
    app: Box<dyn PlatformApp>,
    launch: LaunchPlatform,
    main: Option<WindowId>,
    #[cfg(windows)]
    hidden: Option<WindowId>,
}

fn float_splash(window: &dyn veka_platform::PlatformWindow) {
    let Ok(handle) = window.window_handle() else {
        return;
    };
    #[cfg(windows)]
    if let raw_window_handle::RawWindowHandle::Win32(win) = handle.as_raw() {
        use windows::Win32::{Foundation::HWND, UI::WindowsAndMessaging::*};
        // SAFETY: Veka owns this live window on the current UI thread.
        unsafe {
            let hwnd = HWND(win.hwnd.get() as _);
            if GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0 {
                return;
            }
            let _ = SetWindowPos(
                hwnd,
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
            );
        }
    }
    #[cfg(target_os = "macos")]
    if let raw_window_handle::RawWindowHandle::AppKit(mac) = handle.as_raw() {
        // SAFETY: the handle borrows Veka's NSView on the AppKit thread.
        let view = unsafe { mac.ns_view.cast::<objc2_app_kit::NSView>().as_ref() };
        if let Some(window) = view.window() {
            window.setLevel(objc2_app_kit::NSFloatingWindowLevel);
        }
    }
}

// Hide only the first native window while Veka builds its renderer. The
// underlying Windows context still owns all handles and processes its events.
#[cfg(windows)]
struct Preparing<'a> {
    ctx: &'a mut dyn PlatformContext,
    window: Option<WindowId>,
    splash: bool,
}

#[cfg(windows)]
fn show(window: &dyn veka_platform::PlatformWindow, visible: bool) {
    use windows::Win32::{Foundation::HWND, UI::WindowsAndMessaging::*};
    if let Ok(handle) = window.window_handle()
        && let raw_window_handle::RawWindowHandle::Win32(win) = handle.as_raw()
    {
        // SAFETY: this is the current thread's own live Veka window.
        unsafe {
            let _ = ShowWindow(HWND(win.hwnd.get() as _), if visible { SW_SHOW } else { SW_HIDE });
        }
    }
}

#[cfg(windows)]
impl PlatformContext for Preparing<'_> {
    fn create_window(&mut self, desc: veka_platform::WindowDesc) -> veka_platform::Result<WindowId> {
        if self.splash {
            let id = self.ctx.create_window(desc)?;
            float_splash(self.ctx.window(id));
            self.window = Some(id);
            return Ok(id);
        }
        if self.window.is_some() {
            return self.ctx.create_window(desc);
        }
        use windows::Win32::UI::{HiDpi::GetDpiForSystem, WindowsAndMessaging::*};
        // Veka calls ShowWindow during creation. Start beyond the virtual desktop
        // to avoid a flash of the empty frame before the renderer exists.
        let size = desc.size;
        // SAFETY: these system metric queries take no pointers.
        let (left, width, height) = unsafe {
            let scale = GetDpiForSystem().max(96) as f32 / 96.;
            (
                GetSystemMetrics(SM_XVIRTUALSCREEN) as f32,
                GetSystemMetrics(SM_CXSCREEN) as f32 / scale,
                GetSystemMetrics(SM_CYSCREEN) as f32 / scale,
            )
        };
        let origin = desc.position.unwrap_or_else(|| {
            veka_platform::Point::new(
                ((width - size.width) * 0.5).max(0.),
                ((height - size.height) * 0.5).max(36.),
            )
        });
        let staging = veka_platform::Point::new(left.min(0.) - size.width - 80., 0.);
        let id = self.ctx.create_window(desc.position(staging))?;
        let window = self.ctx.window(id);
        show(window, false);
        window.set_frame(veka_platform::Rect::new(
            origin.x,
            origin.y,
            size.width,
            size.height,
        ));
        self.window = Some(id);
        Ok(id)
    }
    fn close_window(&mut self, id: WindowId) {
        if self.window == Some(id) {
            self.window = None;
        }
        self.ctx.close_window(id)
    }
    fn window(&self, id: WindowId) -> &dyn veka_platform::PlatformWindow {
        self.ctx.window(id)
    }
    fn now(&self) -> veka_platform::Instant {
        self.ctx.now()
    }
    fn exit(&mut self) {
        self.ctx.exit()
    }
    fn appearance(&self) -> veka_platform::Appearance {
        self.ctx.appearance()
    }
    fn waker(&self) -> Option<veka_platform::Waker> {
        self.ctx.waker()
    }
    fn set_drop_accepted(&mut self, accepted: bool) {
        self.ctx.set_drop_accepted(accepted)
    }
}

impl PlatformApp for LaunchEvents {
    fn event(&mut self, ctx: &mut dyn PlatformContext, mut event: PlatformEvent) {
        #[cfg(windows)]
        if self.launch.splash.is_some() && matches!(event, PlatformEvent::Resumed) {
            let mut initial = Preparing {
                ctx,
                window: None,
                splash: true,
            };
            self.app.event(&mut initial, event);
            // Hidden launches do not receive WM_PAINT. Never hold the main
            // window hostage to an animation Windows cannot present.
            if let Some(window) = initial.window
                && let Ok(handle) = ctx.window(window).window_handle()
                && let raw_window_handle::RawWindowHandle::Win32(win) = handle.as_raw()
            {
                use windows::Win32::{Foundation::HWND, UI::WindowsAndMessaging::IsWindowVisible};
                // SAFETY: this is the native window just created by this thread.
                if !unsafe { IsWindowVisible(HWND(win.hwnd.get() as _)) }.as_bool() {
                    ctx.exit();
                }
            }
            if let Some(tx) = self.launch.started.take() {
                let _ = tx.send(());
            }
            return;
        }
        #[cfg(windows)]
        if self.launch.splash.is_none() {
            if matches!(event, PlatformEvent::Resumed)
                && let Some(wake) = ctx.waker()
            {
                let _ = self.launch.ready.wake.set(wake);
                let mut preparing = Preparing {
                    ctx,
                    window: None,
                    splash: false,
                };
                self.app.event(&mut preparing, event);
                self.hidden = preparing.window;
                if let Some(window) = self.hidden {
                    // Hidden HWNDs don't receive WM_PAINT. Render onAppear and
                    // the resulting layout explicitly, on the owning thread.
                    for _ in 0..2 {
                        self.app.event(ctx, PlatformEvent::RedrawRequested { window });
                    }
                    self.launch.ready.rendered.store(true, Ordering::Release);
                }
                event = PlatformEvent::Wake;
            }
            if self.launch.ready.closed.load(Ordering::Acquire)
                && let Some(id) = self.hidden.take()
            {
                show(ctx.window(id), true);
                ctx.window(id).request_redraw();
            }
        }
        if let PlatformEvent::Key {
            key,
            modifiers,
            pressed: true,
            repeat: false,
            ..
        } = &mut event
        {
            if *key == Key::Escape
                && let Some(splash) = &self.launch.splash
            {
                splash.skip.set(true);
            }
            route_tab(key, modifiers, self.launch.active.get());
        }
        let PlatformEvent::RedrawRequested { window } = event else {
            return self.app.event(ctx, event);
        };
        #[cfg(windows)]
        let is_splash = self.launch.splash.is_some();
        #[cfg(target_os = "macos")]
        let is_splash = self.launch.splash.is_some() && ctx.window(window).size().width < crate::MIN_SIZE.0;
        if is_splash && let Some(splash) = &mut self.launch.splash {
            splash.before_frame(
                ctx.window(window),
                self.launch.ready.rendered.load(Ordering::Acquire),
            );
            self.app.event(ctx, event);
            splash.first_frame.get_or_insert_with(Instant::now);
            if splash.finished.get() {
                self.launch.splash = None;
                self.app.event(ctx, PlatformEvent::CloseRequested { window });
            }
            return;
        }
        self.app.event(ctx, event);
        if !self.launch.ready.rendered.load(Ordering::Relaxed) {
            // The first pass runs onAppear (including opening launch files).
            // Present the resulting layout before permitting the fade.
            if self.main == Some(window) {
                self.launch.ready.rendered.store(true, Ordering::Release);
            } else if self.main.is_none() {
                self.main = Some(window);
                ctx.window(window).request_redraw();
            }
        }
    }
}

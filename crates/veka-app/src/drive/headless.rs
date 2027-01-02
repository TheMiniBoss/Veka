//! Windows without a screen, for a driven app where Veka has no platform (Linux: CI, a cloud machine). Drawn
//! by the off-screen renderer.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::{Arc, mpsc};
use std::time::Duration;

use raw_window_handle::{DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle};
use veka_platform::{
    Cursor, Instant, Platform, PlatformApp, PlatformContext, PlatformEvent, PlatformWindow, Point, Rect,
    Result, Screen, Size, Waker, WindowAction, WindowDesc, WindowId, WindowInfo, WindowRegion,
};

/// Pixels per point: as on a Retina screen.
const SCALE: f32 = 2.0;

pub(crate) struct Headless;

struct Window {
    id: WindowId,
    size: Cell<Size>,
    min_size: Size,
    /// Its content's top-left corner on the screen.
    at: Cell<Point>,
    visible: Cell<bool>,
    cursor: Cell<Cursor>,
    redraw: Rc<Cell<bool>>,
    /// Waits for the event in progress.
    events: mpsc::Sender<PlatformEvent>,
}

impl HasWindowHandle for Window {
    fn window_handle(&self) -> std::result::Result<WindowHandle<'_>, HandleError> {
        Err(HandleError::NotSupported)
    }
}

impl HasDisplayHandle for Window {
    fn display_handle(&self) -> std::result::Result<DisplayHandle<'_>, HandleError> {
        Err(HandleError::NotSupported)
    }
}

impl PlatformWindow for Window {
    fn id(&self) -> WindowId {
        self.id
    }
    fn size(&self) -> Size {
        self.size.get()
    }
    fn pixel_size(&self) -> (u32, u32) {
        let s = self.size.get();
        (
            (s.width * SCALE).round() as u32,
            (s.height * SCALE).round() as u32,
        )
    }
    fn scale(&self) -> f32 {
        SCALE
    }
    fn set_title(&self, _title: &str) {}
    fn request_redraw(&self) {
        self.redraw.set(true);
    }
    fn redraw_requester(&self) -> Box<dyn Fn() + 'static> {
        let redraw = self.redraw.clone();
        Box::new(move || redraw.set(true))
    }
    fn set_regions(&self, _regions: &[WindowRegion]) {}
    fn position(&self) -> Option<Point> {
        Some(self.at.get())
    }
    fn set_frame(&self, frame: Rect) {
        let size = Size::new(
            frame.width().max(self.min_size.width),
            frame.height().max(self.min_size.height),
        );
        self.at.set(frame.origin);
        self.size.set(size);
        let (width, height) = self.pixel_size();
        let _ = self.events.send(PlatformEvent::WindowResized {
            window: self.id,
            size,
            width,
            height,
        });
    }
    fn set_cursor(&self, cursor: Cursor) {
        self.cursor.set(cursor);
    }
    fn set_visible(&self, visible: bool) {
        self.visible.set(visible);
        self.redraw.set(self.redraw.get() || visible);
    }
    fn is_visible(&self) -> bool {
        self.visible.get()
    }
    fn info(&self) -> WindowInfo {
        WindowInfo::default()
    }
    fn perform(&self, action: WindowAction) {
        match action {
            WindowAction::Close => {
                let _ = self
                    .events
                    .send(PlatformEvent::CloseRequested { window: self.id });
            }
            WindowAction::Activate => self.set_visible(true),
            _ => {}
        }
    }
}

struct Ctx {
    windows: BTreeMap<WindowId, Window>,
    next: u64,
    start: std::time::Instant,
    events: mpsc::Sender<PlatformEvent>,
    exit: bool,
    /// `watch_presses`.
    watching: bool,
}

/// One screen, whose bottom is taken by a bar.
pub(crate) fn screens() -> Vec<Screen> {
    vec![Screen {
        id: "screen-1".into(),
        name: "Screen without a display".into(),
        frame: Rect::new(0.0, 0.0, 1440.0, 900.0),
        work_area: Rect::new(0.0, 0.0, 1440.0, 852.0),
        scale: SCALE,
        primary: true,
    }]
}

impl PlatformContext for Ctx {
    fn screens(&self) -> Vec<Screen> {
        screens()
    }
    fn create_window(&mut self, desc: WindowDesc) -> Result<WindowId> {
        self.next += 1;
        let id = WindowId(self.next);
        let window = Window {
            id,
            size: Cell::new(desc.size),
            min_size: desc.min_size.unwrap_or(Size::new(1.0, 1.0)),
            at: Cell::new(desc.position.unwrap_or(Point::ZERO)),
            visible: Cell::new(desc.visible),
            cursor: Cell::default(),
            redraw: Rc::new(Cell::new(true)),
            events: self.events.clone(),
        };
        self.windows.insert(id, window);
        Ok(id)
    }
    fn window(&self, id: WindowId) -> &dyn PlatformWindow {
        &self.windows[&id]
    }
    fn close_window(&mut self, id: WindowId) {
        self.windows.remove(&id);
    }
    fn now(&self) -> Instant {
        Instant::from_nanos(self.start.elapsed().as_nanos() as u64)
    }
    fn watch_presses(&mut self, watch: bool) {
        self.watching = watch;
    }
    fn exit(&mut self) {
        self.exit = true;
    }
    fn waker(&self) -> Option<Waker> {
        let events = self.events.clone();
        Some(Arc::new(move || {
            let _ = events.send(PlatformEvent::Wake);
        }))
    }
    fn post_event(&mut self, event: PlatformEvent) {
        let _ = self.events.send(event);
    }
}

impl Platform for Headless {
    fn run(self, mut app: Box<dyn PlatformApp>) -> Result<()> {
        let (events, received) = mpsc::channel();
        let mut ctx = Ctx {
            windows: BTreeMap::new(),
            next: 0,
            start: std::time::Instant::now(),
            events,
            exit: false,
            watching: false,
        };
        app.event(&mut ctx, PlatformEvent::Resumed);
        while !ctx.exit {
            // A frame at 60 Hz for the windows that asked for one; asleep at rest.
            let asked = ctx.windows.values().any(|w| w.visible.get() && w.redraw.get());
            let event = if asked {
                received.recv_timeout(Duration::from_millis(16)).ok()
            } else {
                received.recv().ok()
            };
            if let Some(event) = event {
                app.event(&mut ctx, event);
                continue;
            }
            let due: Vec<WindowId> = ctx
                .windows
                .values()
                .filter(|w| w.visible.get() && w.redraw.replace(false))
                .map(|w| w.id)
                .collect();
            for window in due {
                app.event(&mut ctx, PlatformEvent::RedrawRequested { window });
            }
        }
        Ok(())
    }
}

/// What a test does to the windows of an app.
#[cfg(test)]
type Steps = Box<dyn FnOnce(&mut Driven<'_>)>;

/// Runs a test instead of the loop.
#[cfg(test)]
pub(crate) struct Script(pub Steps);

#[cfg(test)]
pub(crate) struct Driven<'a> {
    app: &'a mut dyn PlatformApp,
    ctx: Ctx,
    received: mpsc::Receiver<PlatformEvent>,
}

#[cfg(test)]
impl Driven<'_> {
    /// Gives `event`, then what it causes, and draws the windows that asked for it.
    pub(crate) fn event(&mut self, event: PlatformEvent) {
        self.app.event(&mut self.ctx, event);
        for _ in 0..3 {
            while let Ok(event) = self.received.try_recv() {
                self.app.event(&mut self.ctx, event);
            }
            let ids: Vec<WindowId> = self.ctx.windows.keys().copied().collect();
            for window in ids {
                if self
                    .ctx
                    .windows
                    .get(&window)
                    .is_some_and(|w| w.redraw.replace(false))
                {
                    self.app
                        .event(&mut self.ctx, PlatformEvent::RedrawRequested { window });
                }
            }
        }
    }
    /// The windows open and where their content is, in the order they opened.
    pub(crate) fn windows(&self) -> Vec<(WindowId, Rect)> {
        let all = self.ctx.windows.iter();
        all.map(|(&id, w)| {
            (
                id,
                Rect {
                    origin: w.at.get(),
                    size: w.size.get(),
                },
            )
        })
        .collect()
    }
    /// The cursor the app shows over this window.
    pub(crate) fn cursor(&self, window: WindowId) -> Cursor {
        self.ctx.windows[&window].cursor.get()
    }
    /// Whether the app asked to know about the presses out of its windows.
    pub(crate) fn watches_presses(&self) -> bool {
        self.ctx.watching
    }
    pub(crate) fn set_frame(&mut self, window: WindowId, frame: Rect) {
        self.ctx.windows[&window].set_frame(frame);
        self.event(PlatformEvent::Wake);
    }
    pub(crate) fn move_window(&mut self, window: WindowId, position: Point) {
        self.ctx.windows[&window].at.set(position);
        self.event(PlatformEvent::WindowMoved { window, position });
    }
}

#[cfg(test)]
impl Platform for Script {
    fn run(self, mut app: Box<dyn PlatformApp>) -> Result<()> {
        let (events, received) = mpsc::channel();
        let ctx = Ctx {
            windows: BTreeMap::new(),
            next: 0,
            start: std::time::Instant::now(),
            events,
            exit: false,
            watching: false,
        };
        let mut driven = Driven {
            app: &mut *app,
            ctx,
            received,
        };
        driven.event(PlatformEvent::Resumed);
        (self.0)(&mut driven);
        Ok(())
    }
}

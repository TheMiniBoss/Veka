//! The size and the place of the windows, found again when they open next (`WindowDesc::restores_frame`).
//!
//! They are in `windows.json`, in the folder of the app's data, by the name of the window. Only a window that was
//! moved or resized is kept: the others follow the sizes written in the app.

use std::path::PathBuf;
use std::time::Duration;

use serde_json::{Value, json};
use veka_platform::{
    Chrome, PlatformContext, PlatformWindow, Point, Rect, Screen, Size, WindowDesc, WindowId,
};
use veka_ui::UserDefaults;

use crate::Host;

/// The title bar of the system, above the content.
const BAR: f32 = 28.0;
/// What must stay on the screen for the window to be caught and moved.
const GRIP: f32 = 80.0;
/// The window stays put that long before its place is written.
const PAUSE: Duration = Duration::from_millis(800);

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Saved {
    /// Its content, in the coordinates of `screen`, when it is not maximized.
    pub frame: Rect,
    pub maximized: bool,
    pub screen: Option<String>,
}

impl Saved {
    fn to_json(&self) -> Value {
        let f = self.frame;
        json!({
            "x": f.x(), "y": f.y(), "width": f.width(), "height": f.height(),
            "maximized": self.maximized, "screen": self.screen,
        })
    }

    fn from_json(v: &Value) -> Option<Self> {
        let n = |k: &str| {
            let n = v.get(k)?.as_f64()? as f32;
            n.is_finite().then_some(n)
        };
        let frame = Rect::new(n("x")?, n("y")?, n("width")?, n("height")?);
        (frame.width() >= 1.0 && frame.height() >= 1.0).then(|| Saved {
            frame,
            maximized: v.get("maximized").and_then(Value::as_bool).unwrap_or(false),
            screen: v.get("screen").and_then(Value::as_str).map(str::to_owned),
        })
    }
}

/// What a window keeps of its place.
pub(crate) struct Place {
    key: String,
    /// `None` where the platform does not know.
    now: Option<Saved>,
    changed: bool,
}

fn file() -> Option<PathBuf> {
    veka_ui::app_data_dir().map(|d| d.join("windows.json"))
}

fn read(key: &str) -> Option<Saved> {
    let path = file().filter(|p| p.exists())?;
    Saved::from_json(&UserDefaults::file(path).value(key)?)
}

/// The file is read again each time: another process of the app may have written the place of its windows.
fn write<'a>(places: impl Iterator<Item = (&'a str, &'a Saved)>) {
    let mut places = places.peekable();
    if places.peek().is_none() {
        return;
    }
    let Some(path) = file() else { return };
    let store = UserDefaults::file(path);
    for (key, saved) in places {
        store.set_value(key, saved.to_json());
    }
    store.flush();
}

/// Whether the window `desc` finds its place again. Unless the app says, an ordinary window does, and not one the
/// app places or a dock.
fn restores(desc: &WindowDesc) -> bool {
    desc.restores_frame.unwrap_or(
        desc.owner.is_none()
            && desc.position.is_none()
            && desc.activates
            && desc.level == veka_platform::WindowLevel::Normal,
    )
}

/// `saved` on the screens there are now: no larger than its screen, and where it can be caught. `None` for the place
/// when its screen is gone.
fn fit(saved: &Saved, desc: &WindowDesc, screens: &[Screen]) -> (Size, Option<Point>) {
    let f = saved.frame;
    let screen = match &saved.screen {
        Some(id) => screens.iter().find(|s| s.id == *id),
        None => Screen::at(screens, f.center(), None),
    };
    let bar = if desc.chrome == Chrome::System { BAR } else { 0.0 };
    let room = screen
        .or_else(|| screens.iter().find(|s| s.primary))
        .map(|s| s.work_area);
    let mut size = desc.size;
    if desc.resizable {
        size = f.size;
        if let Some(r) = room {
            size = Size::new(size.width.min(r.width()), size.height.min(r.height() - bar));
        }
        if let Some(min) = desc.min_size {
            size = Size::new(size.width.max(min.width), size.height.max(min.height));
        }
    }
    let at = screen.map(|s| {
        let r = s.work_area;
        let grip = GRIP.min(size.width);
        Point::new(
            f.x().min(r.max_x() - grip).max(r.x() + grip - size.width),
            f.y().min(r.max_y() - GRIP).max(r.y() + bar),
        )
    });
    (size, at)
}

/// Gives `desc` the place its window had; what to follow while it is open.
pub(crate) fn restore(desc: &mut WindowDesc, key: &str) -> Option<(Place, Option<Saved>)> {
    if !restores(desc) {
        return None;
    }
    let saved = read(key);
    if let Some(saved) = &saved {
        let (size, at) = fit(saved, desc, &veka_ui::window::screens());
        desc.size = size;
        // Documents open side by side, not one over the other.
        if !key.starts_with(DOCUMENT) {
            desc.position = at.or(desc.position);
        }
        desc.maximized |= saved.maximized && desc.resizable;
    }
    let place = Place {
        key: key.to_owned(),
        now: None,
        changed: false,
    };
    Some((place, saved))
}

/// The start of the name of a window of documents: they share their size.
pub(crate) const DOCUMENT: &str = "document";

impl Place {
    /// The window is open, where the system put it.
    pub(crate) fn opened(&mut self, window: &dyn PlatformWindow, desc: &WindowDesc, saved: Option<Saved>) {
        // Two screens of different scales may share a point: the window may be on the wrong one.
        if let (Some(at), Some(screen)) = (desc.position, saved.as_ref().and_then(|s| s.screen.as_deref()))
            && window.screen().is_some_and(|s| s != screen)
            && veka_ui::window::screens().iter().any(|s| s.id == screen)
        {
            window.set_frame_on(
                screen,
                Rect {
                    origin: at,
                    size: desc.size,
                },
            );
        }
        self.now = match saved {
            // Its normal size is unknown until it is no longer maximized.
            Some(s) if desc.maximized => Some(Saved { maximized: true, ..s }),
            _ => window.normal_frame().map(|frame| Saved {
                frame,
                maximized: false,
                screen: window.screen(),
            }),
        };
    }

    /// The window moved, or changed of size or of state. `true` if there is something new to write.
    fn moved(&mut self, window: &dyn PlatformWindow) -> bool {
        let now = match window.normal_frame() {
            Some(frame) => Some(Saved {
                frame,
                maximized: false,
                screen: window.screen(),
            }),
            None => {
                let info = window.info();
                self.now.clone().map(|s| Saved {
                    maximized: s.maximized || (info.maximized && !info.fullscreen),
                    ..s
                })
            }
        };
        if now.is_none() || now == self.now {
            return false;
        }
        self.now = now;
        self.changed = true;
        true
    }

    fn take_changed(&mut self) -> Option<(&str, &Saved)> {
        if !std::mem::take(&mut self.changed) {
            return None;
        }
        Some((&self.key, self.now.as_ref()?))
    }
}

impl Host {
    pub(crate) fn place_changed(&mut self, ctx: &mut dyn PlatformContext, id: WindowId) {
        let Some(place) = self.windows.get_mut(&id).and_then(|w| w.place.as_mut()) else {
            return;
        };
        if place.moved(ctx.window(id)) {
            let now = ctx.now();
            self.places_due = Some(now.0 + PAUSE.as_nanos() as u64);
            if let Some(waker) = ctx.waker() {
                self.places_timer.start(now.0, PAUSE, waker);
            }
        }
    }

    /// Writes the places that changed, once the windows stay put.
    pub(crate) fn write_places_if_due(&mut self, ctx: &mut dyn PlatformContext) {
        let Some(due) = self.places_due else { return };
        let now = ctx.now().0;
        if now >= due {
            self.write_places();
        } else if let Some(waker) = ctx.waker() {
            self.places_timer
                .start(now, Duration::from_nanos(due - now), waker);
        }
    }

    /// Writes the places that changed, now.
    pub(crate) fn write_places(&mut self) {
        if self.places_due.take().is_some() {
            let places = self.windows.values_mut().filter_map(|w| w.place.as_mut());
            write(places.filter_map(Place::take_changed));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(id: &str, x: f32, width: f32) -> Screen {
        Screen {
            id: id.into(),
            name: id.into(),
            frame: Rect::new(x, 0.0, width, 900.0),
            work_area: Rect::new(x, 0.0, width, 860.0),
            scale: 1.0,
            primary: x == 0.0,
        }
    }

    fn saved(frame: Rect, screen: &str) -> Saved {
        Saved {
            frame,
            maximized: false,
            screen: Some(screen.into()),
        }
    }

    #[test]
    fn a_place_stays_within_reach() {
        let screens = [screen("1", 0.0, 1400.0), screen("2", 1400.0, 1000.0)];
        let desc = WindowDesc::new("Notes").min_size(Size::new(300.0, 200.0));
        // Still there: nothing moves, even half out of the screen.
        let f = Rect::new(2000.0, 100.0, 600.0, 400.0);
        assert_eq!(fit(&saved(f, "2"), &desc, &screens), (f.size, Some(f.origin)));
        // The screen got smaller: the window fits in it, and its title bar shows.
        let far = Rect::new(3900.0, -50.0, 3000.0, 2000.0);
        let (size, at) = fit(&saved(far, "2"), &desc, &screens);
        assert_eq!(size, Size::new(1000.0, 860.0 - BAR));
        assert_eq!(at, Some(Point::new(2400.0 - GRIP, BAR)));
        // Its screen is gone: the system places it, at its size.
        assert_eq!(fit(&saved(f, "3"), &desc, &screens), (f.size, None));
        // A window that does not resize keeps the size of the app.
        let fixed = desc.clone().resizable(false);
        assert_eq!(fit(&saved(f, "2"), &fixed, &screens), (desc.size, Some(f.origin)));
    }

    #[test]
    fn only_ordinary_windows_are_restored() {
        let w = || WindowDesc::new("Notes");
        assert!(restores(&w()));
        assert!(!restores(&w().restores_frame(false)));
        assert!(!restores(&w().activates(false)));
        assert!(!restores(&w().level(veka_platform::WindowLevel::Floating)));
        let placed = w().position(Point::new(5.0, 5.0));
        assert!(!restores(&placed));
        assert!(restores(&placed.restores_frame(true)));
    }

    // The windows without a screen exist only where Veka has no platform.
    #[cfg(all(debug_assertions, not(any(windows, target_os = "macos"))))]
    #[test]
    fn a_window_opens_again_where_it_was_left() {
        use crate::App;
        use crate::drive::headless::{Driven, Script, screens};
        use std::{cell::Cell, rc::Rc};
        use veka_platform::PlatformEvent;
        use veka_ui::prelude::*;

        if veka_render_wgpu::Gpu::headless().is_err() {
            return;
        }
        veka_ui::window::set_screens(screens());
        let id = format!("veka-test-places-{}", std::process::id());
        let run = |size: Size, steps: Box<dyn FnOnce(&mut Driven<'_>)>| {
            App::new()
                .app_id(&id)
                .window_with(WindowDesc::new("Notes").size(size), || Text("Notes"))
                .run_on(Script(steps))
                .unwrap();
        };
        let small = Size::new(400.0, 300.0);
        // Left alone, the window follows the size written in the app.
        run(
            small,
            Box::new(|app| {
                let window = app.windows()[0].0;
                app.event(PlatformEvent::CloseRequested { window });
            }),
        );
        let moved = Rect::new(120.0, 90.0, 640.0, 480.0);
        run(
            Size::new(500.0, 300.0),
            Box::new(move |app| {
                let (window, frame) = app.windows()[0];
                assert_eq!(frame.size, Size::new(500.0, 300.0));
                app.set_frame(window, moved);
                app.event(PlatformEvent::CloseRequested { window });
            }),
        );
        let found = Rc::new(Cell::new(Rect::default()));
        let out = found.clone();
        run(small, Box::new(move |app| out.set(app.windows()[0].1)));
        if let Some(dir) = veka_ui::app_data_dir() {
            let _ = std::fs::remove_dir_all(dir);
        }
        assert_eq!(found.get(), moved);
    }
}

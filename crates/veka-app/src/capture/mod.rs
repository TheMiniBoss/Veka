//! `WindowDesc::capture_behind`: the screen behind a transparent window, captured by Veka, for its materials.
//!
//! One capture for a screen, shared by the windows on it, which are left out of it (else a window would see
//! itself). The system says when the screen changed. A frame is shown only when what is behind one of these
//! windows did: a still desktop draws nothing, and neither does a window that only redraws itself.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use raw_window_handle::RawWindowHandle;
use veka_graphics::Image;
use veka_platform::{Rect, Screen, WindowId};

#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod system;
#[cfg(windows)]
#[path = "windows.rs"]
mod system;
#[cfg(windows)]
pub(crate) use system::{Gpu, Kind};

#[cfg(not(any(windows, target_os = "macos")))]
mod system {
    //! No capture here: the materials see only the window.
    use super::*;

    pub(super) struct Capture;

    impl Capture {
        pub fn start(_: &str, _: (u32, u32), _: &Arc<Shared>, _: &[RawWindowHandle]) -> Option<Self> {
            None
        }
        pub fn set_windows(&self, _: &[RawWindowHandle]) {}
        pub fn moved(&self) {}
    }

    pub(super) fn leave_out(_: RawWindowHandle, _: bool) {}
}

/// Around a window, in pixels: a material bends a little past its edge.
const MARGIN: f32 = 64.0;

/// Left, top, right and bottom of a part of the screen, in pixels.
pub(crate) type Region = [u32; 4];

/// What the thread of a capture shares with the app.
#[derive(Default)]
pub(crate) struct Shared(Mutex<State>);

#[derive(Default)]
pub(crate) struct State {
    /// What is behind the windows.
    regions: Vec<Region>,
    /// The regions are not the ones of the last frame shown.
    moved: bool,
    stop: bool,
    image: Option<Image>,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The first frame is there: the windows can show `image`.
    #[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
    fn ready(&self, image: Image) {
        self.lock().image = Some(image);
        // Wakes the app, which places the image (`Host::event`).
        veka_ui::run_on_main_thread(|| {});
    }

    /// The capture ended: the windows go back to what they have without it.
    #[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
    fn gone(&self) {
        let shown = self.lock().image.take().is_some();
        if shown {
            veka_ui::run_on_main_thread(|| {});
        }
    }
}

/// The pixels of the regions in the last frame shown, to tell whether a new one changes anything.
#[derive(Default)]
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
pub(crate) struct Seen(Vec<u8>);

#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
impl Seen {
    /// Whether the rows of a frame, one region after the other, are not those of the last call.
    pub fn changed<'a>(&mut self, rows: impl Iterator<Item = &'a [u8]>) -> bool {
        let (mut at, mut changed) = (0, false);
        for row in rows {
            let end = at + row.len();
            if self.0.len() < end {
                self.0.resize(end, 0);
                changed = true;
            }
            if self.0[at..end] != *row {
                self.0[at..end].copy_from_slice(row);
                changed = true;
            }
            at = end;
        }
        changed |= self.0.len() != at;
        self.0.truncate(at);
        changed
    }
}

/// A window that asks for what is behind it.
pub(crate) struct Asking {
    pub id: WindowId,
    pub handle: RawWindowHandle,
    /// The id of its screen.
    pub screen: String,
    /// Its content, in points on the screen.
    pub frame: Rect,
}

struct OnScreen {
    capture: system::Capture,
    shared: Arc<Shared>,
    frame: Rect,
    scale: f32,
    windows: Vec<WindowId>,
}

impl Drop for OnScreen {
    fn drop(&mut self) {
        self.shared.lock().stop = true;
    }
}

/// The captures of an app, by screen.
#[derive(Default)]
pub(crate) struct Captures {
    screens: HashMap<String, OnScreen>,
    left_out: HashMap<WindowId, RawWindowHandle>,
    /// When a capture was refused: not asked again at every event.
    refused: Option<Instant>,
}

/// The user may have allowed it since.
const ASK_AGAIN: Duration = Duration::from_secs(5);

/// The part of the screen, `size` pixels, whose change shows in a window at `frame`.
fn region(frame: Rect, screen: Rect, scale: f32, size: (u32, u32)) -> Option<Region> {
    let px = |v: f32, max: u32| v.clamp(0.0, max as f32) as u32;
    let (x, y) = ((frame.x() - screen.x()) * scale, (frame.y() - screen.y()) * scale);
    let r = [
        px((x - MARGIN).floor(), size.0),
        px((y - MARGIN).floor(), size.1),
        px((x + frame.width() * scale + MARGIN).ceil(), size.0),
        px((y + frame.height() * scale + MARGIN).ceil(), size.1),
    ];
    (r[0] < r[2] && r[1] < r[3]).then_some(r)
}

impl Captures {
    pub fn is_idle(&self) -> bool {
        self.screens.is_empty() && self.left_out.is_empty()
    }

    /// Starts, moves and stops the captures for the windows that ask for one now.
    pub fn sync(&mut self, asking: &[Asking], screens: &[Screen]) {
        self.left_out.retain(|id, handle| {
            let keep = asking.iter().any(|a| a.id == *id);
            if !keep {
                system::leave_out(*handle, false);
            }
            keep
        });
        for a in asking {
            if self.left_out.insert(a.id, a.handle).is_none() {
                system::leave_out(a.handle, true);
            }
        }
        // A screen that is gone, that no window is on, or that changed size.
        self.screens.retain(|id, s| {
            asking.iter().any(|a| a.screen == *id)
                && screens
                    .iter()
                    .any(|now| now.id == *id && now.frame == s.frame && now.scale == s.scale)
        });
        for screen in screens {
            let here: Vec<&Asking> = asking.iter().filter(|a| a.screen == screen.id).collect();
            if here.is_empty() {
                continue;
            }
            let (f, scale) = (screen.frame, screen.scale);
            let size = (
                (f.width() * scale).round() as u32,
                (f.height() * scale).round() as u32,
            );
            let windows: Vec<WindowId> = here.iter().map(|a| a.id).collect();
            let handles: Vec<RawWindowHandle> = here.iter().map(|a| a.handle).collect();
            let regions: Vec<Region> = here
                .iter()
                .filter_map(|a| region(a.frame, f, scale, size))
                .collect();
            if let Some(s) = self.screens.get_mut(&screen.id) {
                let moved = {
                    let mut state = s.shared.lock();
                    let moved = state.regions != regions;
                    state.moved |= moved;
                    state.regions = regions;
                    moved
                };
                if s.windows != windows {
                    s.capture.set_windows(&handles);
                    s.windows = windows;
                }
                if moved {
                    s.capture.moved();
                }
                continue;
            }
            if self.refused.is_some_and(|t| t.elapsed() < ASK_AGAIN) {
                continue;
            }
            let shared = Arc::new(Shared::default());
            shared.lock().regions = regions;
            if let Some(capture) = system::Capture::start(&screen.id, size, &shared, &handles) {
                self.screens.insert(
                    screen.id.clone(),
                    OnScreen {
                        capture,
                        shared,
                        frame: f,
                        scale,
                        windows,
                    },
                );
                self.refused = None;
            } else {
                self.refused = Some(Instant::now());
            }
        }
    }

    /// The picture of what is behind the window `id`, and where it lies on the screen.
    pub fn behind(&self, id: WindowId) -> Option<(Image, Rect)> {
        let s = self.screens.values().find(|s| s.windows.contains(&id))?;
        let image = s.shared.lock().image.clone()?;
        Some((image, s.frame))
    }
}

/// Says once why there is no capture.
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
fn refused(why: &str) {
    static SAID: std::sync::Once = std::sync::Once::new();
    SAID.call_once(|| eprintln!("Veka: `capture_behind`: {why}"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_counts_when_it_changes_behind_a_window() {
        let mut seen = Seen::default();
        let frame = |v: u8| vec![vec![v; 8], vec![1; 4]];
        let mut changed = |f: &[Vec<u8>]| seen.changed(f.iter().map(Vec::as_slice));
        assert!(changed(&frame(0)));
        assert!(!changed(&frame(0)));
        assert!(changed(&frame(2)));
        // A window less: what remains is not the same picture.
        assert!(changed(&frame(2)[..1]));
        assert!(!changed(&frame(2)[..1]));
    }

    #[test]
    fn the_region_of_a_window_stays_on_its_screen() {
        let screen = Rect::new(1000.0, 0.0, 800.0, 600.0);
        let at = |x, y| region(Rect::new(x, y, 100.0, 50.0), screen, 2.0, (1600, 1200));
        assert_eq!(at(1200.0, 100.0), Some([336, 136, 664, 364]));
        assert_eq!(at(1000.0, 0.0), Some([0, 0, 264, 164]));
        assert_eq!(at(0.0, 0.0), None);
    }

    /// The real capture of the system, where the computer allows it (a session with a screen).
    #[cfg(windows)]
    #[test]
    fn the_main_screen_is_captured() {
        let screens = veka_platform_windows::screens();
        let Some(s) = screens.first() else { return };
        let px = |v: f32| (v * s.scale).round() as u32;
        let size = (px(s.frame.width()), px(s.frame.height()));
        let shared = Arc::new(Shared::default());
        shared.lock().regions = vec![[0, 0, size.0.min(64), size.1.min(64)]];
        let capture = system::Capture::start(&s.id, size, &shared, &[]);
        assert!(capture.is_some());
        let mut image = None;
        for _ in 0..50 {
            image = shared.lock().image.clone();
            if image.is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        shared.lock().stop = true;
        match image {
            Some(i) => assert_eq!((i.width, i.height), size),
            None => eprintln!("no capture on this computer: not tested"),
        }
    }
}

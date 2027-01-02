//! The test driver of development builds: with `VEKA_DRIVE=<folder>`, the app takes commands from that
//! folder (`cargo xtask drive click Save`), acts on its own windows as the mouse and the keyboard would, and
//! draws its own pictures. It needs no permission of the system, because it never leaves the process: it
//! cannot see nor touch another app.
//!
//! Not compiled without `debug_assertions`: a released Veka has no such door. See `Docs/TEST_DRIVER.md`.
//!
//! A command is a file `<n>.req` (a JSON list of words), its answer `<n>.res` (`{"ok": …, "text": …}`). A
//! thread reads them and hands the loop small jobs, one at a time, so that frames are drawn in between.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::time::{Duration, Instant};

use veka_foundation::{ColorScheme, Key, Modifiers, ScrollPhase, Vector, parse_shortcut_id};
use veka_platform::menu::{MenuBar, MenuItem};
use veka_platform::{
    DragData, DropOffer, DropOperations, MouseButton, PlatformContext, PlatformEvent, Point, Rect, Size,
    Waker, WindowAction, WindowId,
};

use crate::Host;

#[cfg(not(any(windows, target_os = "macos")))]
pub(crate) mod headless;
mod tree;

/// The time between two steps of a gesture: a frame at 60 Hz.
const FRAME: Duration = Duration::from_millis(16);
/// How long a command waits for the animations to end (the material of a pressed button moves for 4 s).
const SETTLE: Duration = Duration::from_secs(5);
/// How long a command waits for the views to stay in place.
const PLACED: Duration = Duration::from_secs(2);
/// How long the loop has to take a job.
const ANSWER: Duration = Duration::from_secs(10);

pub(crate) type Job = Box<dyn FnOnce(&mut Host, &mut dyn PlatformContext) + Send>;

/// The folder of the commands, when the app is driven.
pub(crate) fn folder() -> Option<PathBuf> {
    std::env::var_os("VEKA_DRIVE")
        .filter(|d| !d.is_empty())
        .map(PathBuf::from)
}

/// Starts to take commands; the loop runs the jobs it receives here at each `Wake`.
pub(crate) fn start(folder: PathBuf, waker: Waker) -> mpsc::Receiver<Job> {
    let (jobs, receiver) = mpsc::channel();
    let ready = folder.join("ready");
    let beat = move || {
        while !ENDED.load(Ordering::Acquire) && std::fs::write(&ready, std::process::id().to_string()).is_ok()
        {
            std::thread::sleep(Duration::from_millis(250));
        }
    };
    let driver = Driver {
        jobs,
        waker,
        window: None,
    };
    let spawn = |name: &str, run: Box<dyn FnOnce() + Send>| {
        if let Err(e) = std::thread::Builder::new().name(name.into()).spawn(run) {
            eprintln!("Veka drive: {e}");
        }
    };
    // The file kept fresh says the app is alive, also during a long command.
    spawn("veka-drive-alive", Box::new(beat));
    spawn("veka-drive", Box::new(move || driver.serve(&folder)));
    receiver
}

static ENDED: AtomicBool = AtomicBool::new(false);

/// The loop has ended: no command is taken any more.
pub(crate) fn ended() {
    if let Some(folder) = folder() {
        ENDED.store(true, Ordering::Release);
        let _ = std::fs::remove_file(folder.join("ready"));
    }
}

/// What the app asked with a system panel, and the answers waiting. A driven app never opens one: it
/// would wait for someone.
#[derive(Default)]
struct Panels {
    answers: VecDeque<Option<String>>,
    asked: Vec<String>,
}

static PANELS: Mutex<Panels> = Mutex::new(Panels {
    answers: VecDeque::new(),
    asked: Vec::new(),
});

/// The answer to a panel `what` (`Some(None)`: cancelled); `None` when the app is not driven.
pub(crate) fn panel(what: &str) -> Option<Option<String>> {
    folder()?;
    let mut panels = PANELS.lock().unwrap_or_else(PoisonError::into_inner);
    let answer = panels.answers.pop_front().flatten();
    panels
        .asked
        .push(format!("{what}: {}", answer.as_deref().unwrap_or("cancelled")));
    Some(answer)
}

struct Driver {
    jobs: mpsc::Sender<Job>,
    waker: Waker,
    /// The window of the command (`--window`), or else the last one opened.
    window: Option<String>,
}

type Answer = Result<String, String>;

impl Driver {
    fn serve(mut self, folder: &Path) {
        loop {
            let mut requests: Vec<PathBuf> = std::fs::read_dir(folder)
                .map(|d| d.flatten().map(|f| f.path()).collect())
                .unwrap_or_default();
            requests.retain(|p| p.extension().is_some_and(|e| e == "req"));
            requests.sort();
            for request in requests {
                let words: Result<Vec<String>, String> = std::fs::read_to_string(&request)
                    .map_err(|e| e.to_string())
                    .and_then(|t| serde_json::from_str(&t).map_err(|e| e.to_string()));
                let _ = std::fs::remove_file(&request);
                let answer = words.and_then(|w| self.command(&w));
                let (ok, text) = match &answer {
                    Ok(t) => (true, t),
                    Err(e) => (false, e),
                };
                // Written aside, then renamed: never read half written.
                let part = request.with_extension("part");
                let json = serde_json::json!({ "ok": ok, "text": text }).to_string();
                if std::fs::write(&part, json).is_ok() {
                    let _ = std::fs::rename(&part, request.with_extension("res"));
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Runs `job` on the loop and waits for what it gives.
    fn ask<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut Host, &mut dyn PlatformContext) -> T + Send + 'static,
    ) -> Result<T, String> {
        let (tx, rx) = mpsc::channel();
        let given_up = Arc::new(AtomicBool::new(false));
        let late = given_up.clone();
        let job: Job = Box::new(move |host, ctx| {
            if !late.load(Ordering::Acquire) {
                let _ = tx.send(job(host, ctx));
            }
        });
        self.jobs.send(job).map_err(|_| "the app has quit".to_string())?;
        (self.waker)();
        rx.recv_timeout(ANSWER).map_err(|_| {
            given_up.store(true, Ordering::Release);
            "the app did not answer in 10 s: it is stuck, or a panel of the system is open".to_string()
        })
    }

    fn post(&self, event: PlatformEvent) -> Result<(), String> {
        self.ask(move |_, ctx| ctx.post_event(event))
    }

    /// Draws the windows that need it; `true` when one still moves. Asked here because the system sends no
    /// frame to a hidden window or while the screen sleeps.
    fn frame(&self) -> Result<bool, String> {
        self.ask(|host, ctx| {
            let mut moving = false;
            for (&window, w) in &host.windows {
                if w.surface.needs_frame() {
                    moving = true;
                    ctx.post_event(PlatformEvent::RedrawRequested { window });
                }
            }
            moving
        })
    }

    /// Lets the animations end, for `limit` at most; `true` when nothing moves any more.
    fn settle(&self, limit: Duration) -> Result<bool, String> {
        let start = Instant::now();
        let mut still = 0;
        while still < 2 {
            if start.elapsed() > limit {
                return Ok(false);
            }
            still = if self.frame()? { 0 } else { still + 1 };
            std::thread::sleep(FRAME);
        }
        Ok(true)
    }

    /// The window the command is for.
    fn window(&self) -> Result<WindowId, String> {
        let wanted = self.window.clone();
        self.ask(move |host, _| match wanted {
            None => host
                .windows
                .iter()
                .filter(|(_, w)| w.floating.is_none())
                .map(|(&id, _)| id)
                .max()
                .ok_or_else(|| "no window is open".to_string()),
            Some(name) => host
                .windows
                .iter()
                .find(|(id, w)| id.0.to_string() == name || w.title == name)
                .map(|(&id, _)| id)
                .ok_or_else(|| format!("no window “{name}” (see `windows`)")),
        })?
    }

    /// The views of `window`, once they are the same for a few frames: a sheet has opened, a list has
    /// scrolled. The material may still move.
    fn views(&self, window: WindowId) -> Result<Vec<tree::View>, String> {
        let start = Instant::now();
        let mut before = None;
        let mut same = 0;
        loop {
            let moving = self.frame()?;
            let views = self.ask(move |host, _| {
                host.windows
                    .get(&window)
                    .map(|w| tree::views(&w.surface.accessibility_update()))
                    .ok_or_else(|| "the window was closed".to_string())
            })??;
            same = if before.as_ref() == Some(&views) {
                same + 1
            } else {
                0
            };
            if same >= if moving { 5 } else { 1 } || start.elapsed() > PLACED {
                return Ok(views);
            }
            before = Some(views);
            std::thread::sleep(FRAME);
        }
    }

    /// Where `target` is: `x,y`, or the middle of the view it names.
    fn locate(&self, window: WindowId, target: &str) -> Result<Point, String> {
        if let Some((x, y)) = pair(target, ',') {
            return Ok(Point::new(x, y));
        }
        let views = self.views(window)?;
        let rect = tree::find(&views, target)?.rect;
        let at = Point::new(rect.x() + rect.width() / 2.0, rect.y() + rect.height() / 2.0);
        let size = self.ask(move |_, ctx| ctx.window(window).size())?;
        if !Rect::new(0.0, 0.0, size.width, size.height).contains(at) {
            return Err(format!(
                "“{target}” is outside of the window, at {},{}: scroll to it first",
                at.x, at.y
            ));
        }
        Ok(at)
    }

    fn move_to(&self, window: WindowId, position: Point) -> Result<(), String> {
        self.post(PlatformEvent::PointerMoved { window, position })?;
        self.frame().map(drop)
    }

    fn button(
        &self,
        window: WindowId,
        position: Point,
        button: MouseButton,
        modifiers: Modifiers,
        pressed: bool,
    ) -> Result<(), String> {
        self.post(PlatformEvent::PointerButton {
            window,
            position,
            button,
            pressed,
            modifiers,
        })?;
        self.frame()?;
        std::thread::sleep(FRAME);
        Ok(())
    }

    /// A key pressed then released, with the character it writes, in the order the system sends them.
    fn key(&self, window: WindowId, key: Key, modifiers: Modifiers, ch: Option<char>) -> Result<(), String> {
        let event = |pressed| PlatformEvent::Key {
            window,
            key,
            modifiers,
            pressed,
            repeat: false,
        };
        self.post(event(true))?;
        if let Some(ch) = ch {
            self.post(PlatformEvent::Char { window, ch })?;
        }
        self.post(event(false))?;
        self.frame().map(drop)
    }

    fn command(&mut self, words: &[String]) -> Answer {
        let mut words: Vec<&str> = words.iter().map(String::as_str).collect();
        self.window = None;
        if words.first() == Some(&"--window") && words.len() > 2 {
            self.window = Some(words[1].to_string());
            words.drain(..2);
        }
        let Some((&name, args)) = words.split_first() else {
            return Err("no command".into());
        };
        let done = Ok(String::new());
        match (name, args) {
            ("windows", []) => self.ask(|host, ctx| {
                let mut ids: Vec<WindowId> = host.windows.keys().copied().collect();
                ids.sort();
                let lines = ids.iter().map(|id| {
                    let (w, pw) = (&host.windows[id], ctx.window(*id));
                    let (size, info) = (pw.size(), pw.info());
                    format!(
                        "{} “{}” {}×{} at scale {}{}{}{}{}",
                        id.0,
                        w.title,
                        size.width,
                        size.height,
                        pw.scale(),
                        pw.position()
                            .map_or(String::new(), |p| format!(", at {},{}", p.x, p.y)),
                        if info.active { ", active" } else { "" },
                        if w.floating.is_some() { ", floating" } else { "" },
                        if pw.is_visible() { "" } else { ", hidden" },
                    )
                });
                lines.collect::<Vec<_>>().join("\n")
            }),
            ("screens", []) => self.ask(|_, _| {
                let screens = veka_ui::window::screens();
                let lines = screens.iter().map(|s| {
                    let (f, w) = (s.frame, s.work_area);
                    format!(
                        "{} “{}” {}×{} at {},{} at scale {}, free {}×{} at {},{}{}",
                        s.id,
                        s.name,
                        f.width(),
                        f.height(),
                        f.x(),
                        f.y(),
                        s.scale,
                        w.width(),
                        w.height(),
                        w.x(),
                        w.y(),
                        if s.primary { ", main" } else { "" },
                    )
                });
                lines.collect::<Vec<_>>().join("\n")
            }),
            // As if these screens were the ones of the computer: `x,y,width,height,scale`, the main one first.
            ("screens", given) => {
                let screens = given
                    .iter()
                    .enumerate()
                    .map(|(i, text)| screen(i, text))
                    .collect::<Result<Vec<_>, _>>()?;
                self.ask(|_, ctx| ctx.post_event(PlatformEvent::ScreensChanged { screens }))?;
                self.settle(SETTLE)?;
                done
            }
            ("tree", []) => {
                let views = self.views(self.window()?)?;
                Ok(views
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("\n"))
            }
            ("click" | "double-click" | "right-click", [target, rest @ ..]) if rest.len() < 2 => {
                let modifiers = held(rest.first().copied())?;
                let window = self.window()?;
                let at = self.locate(window, target)?;
                let button = if name == "right-click" {
                    MouseButton::Secondary
                } else {
                    MouseButton::Primary
                };
                self.move_to(window, at)?;
                for _ in 0..if name == "double-click" { 2 } else { 1 } {
                    self.button(window, at, button, modifiers, true)?;
                    self.button(window, at, button, modifiers, false)?;
                }
                done
            }
            ("move", [target]) => {
                let window = self.window()?;
                self.move_to(window, self.locate(window, target)?)?;
                done
            }
            ("press" | "release", [target]) => {
                let window = self.window()?;
                let at = self.locate(window, target)?;
                self.move_to(window, at)?;
                self.button(window, at, MouseButton::Primary, Modifiers::NONE, name == "press")?;
                done
            }
            ("drag", [from, to, rest @ ..]) if rest.len() < 2 => {
                let ms: u64 = rest.first().map_or(Ok(300), |t| number(t))?;
                let window = self.window()?;
                let (a, b) = (self.locate(window, from)?, self.locate(window, to)?);
                self.move_to(window, a)?;
                self.button(window, a, MouseButton::Primary, Modifiers::NONE, true)?;
                let steps = (ms / FRAME.as_millis() as u64).max(2);
                for i in 1..=steps {
                    let t = i as f32 / steps as f32;
                    self.move_to(window, Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t))?;
                    std::thread::sleep(FRAME);
                }
                self.button(window, b, MouseButton::Primary, Modifiers::NONE, false)?;
                done
            }
            ("scroll", [target, dx, dy]) => {
                let delta = Vector::new(number(dx)?, number(dy)?);
                let window = self.window()?;
                let position = self.locate(window, target)?;
                self.move_to(window, position)?;
                self.post(PlatformEvent::Scroll {
                    window,
                    position,
                    delta,
                    phase: ScrollPhase::Wheel,
                })?;
                done
            }
            ("pinch", [target, delta]) => {
                let delta: f32 = number(delta)?;
                let window = self.window()?;
                let position = self.locate(window, target)?;
                for (delta, phase) in [
                    (0.0, ScrollPhase::Began),
                    (delta, ScrollPhase::Changed),
                    (0.0, ScrollPhase::Ended),
                ] {
                    self.post(PlatformEvent::Magnify {
                        window,
                        position,
                        delta,
                        phase,
                    })?;
                }
                done
            }
            ("rotate", [target, delta]) => {
                let delta: f32 = number(delta)?;
                let window = self.window()?;
                let position = self.locate(window, target)?;
                for (delta, phase) in [
                    (0.0, ScrollPhase::Began),
                    (delta, ScrollPhase::Changed),
                    (0.0, ScrollPhase::Ended),
                ] {
                    self.post(PlatformEvent::Rotate {
                        window,
                        position,
                        delta,
                        phase,
                    })?;
                }
                done
            }
            ("drop", [target, files @ ..]) if !files.is_empty() => {
                let window = self.window()?;
                let position = self.locate(window, target)?;
                let items: Vec<DragData> = files.iter().map(|f| DragData::File(f.into())).collect();
                // As the file manager of the system: a copy, a move or a link.
                let offer = DropOffer {
                    allowed: DropOperations::ALL,
                    requested: None,
                };
                self.post(PlatformEvent::DragOver {
                    window,
                    position,
                    items: items.clone(),
                    offer,
                })?;
                self.frame()?;
                self.post(PlatformEvent::Dropped {
                    window,
                    position,
                    items,
                    offer,
                })?;
                done
            }
            ("key", keys) if !keys.is_empty() => {
                let window = self.window()?;
                for text in keys {
                    let (key, modifiers) =
                        parse_shortcut_id(text).ok_or_else(|| format!("unknown key “{text}”"))?;
                    let ch = match key {
                        Key::Character(c) if modifiers.is_empty() => Some(c),
                        Key::Character(c) if modifiers == Modifiers::SHIFT => c.to_uppercase().next(),
                        _ => None,
                    };
                    self.key(window, key, modifiers, ch)?;
                }
                done
            }
            ("type", [text]) => {
                let window = self.window()?;
                for c in text.chars() {
                    let (key, ch) = match c {
                        '\n' => (Key::Enter, None),
                        '\t' => (Key::Tab, None),
                        c => (Key::Character(c.to_lowercase().next().unwrap_or(c)), Some(c)),
                    };
                    let modifiers = if c.is_uppercase() {
                        Modifiers::SHIFT
                    } else {
                        Modifiers::NONE
                    };
                    self.key(window, key, modifiers, ch)?;
                }
                done
            }
            ("resize", [size]) => {
                let (w, h) = pair(size, 'x').ok_or("write the size as 900x600")?;
                let window = self.window()?;
                self.ask(move |_, ctx| {
                    let w0 = ctx.window(window);
                    let at = w0.position().unwrap_or(Point::ZERO);
                    w0.set_frame(Rect::from_origin_size(at, Size::new(w, h)));
                })?;
                self.frame()?;
                let got = self.ask(move |_, ctx| ctx.window(window).size())?;
                let limited = (got.width - w).abs() > 1.0 || (got.height - h).abs() > 1.0;
                Ok(format!(
                    "{}×{}{}",
                    got.width,
                    got.height,
                    if limited {
                        ", not the size asked: limited by the screen or by the window"
                    } else {
                        ""
                    }
                ))
            }
            ("menu", []) => {
                let window = self.window()?;
                let bar = self.ask(move |host, _| menu_bar(host, window))??;
                let mut out = Vec::new();
                for m in &bar.menus {
                    menu_lines(&m.items, &m.title, &mut out);
                }
                Ok(out.join("\n"))
            }
            ("menu", [path]) => {
                let window = self.window()?;
                let path: Vec<String> = path.split('>').map(|p| p.trim().to_string()).collect();
                self.ask(move |host, ctx| {
                    let bar = menu_bar(host, window)?;
                    let id = menu_id(&bar, &path)?;
                    let w = host.windows.get_mut(&window).ok_or("the window was closed")?;
                    w.surface.set_now(ctx.now());
                    w.surface.perform_menu_item(id);
                    host.after_input(ctx, window);
                    Ok(String::new())
                })?
            }
            ("panel", []) => {
                let mut panels = PANELS.lock().unwrap_or_else(PoisonError::into_inner);
                Ok(std::mem::take(&mut panels.asked).join("\n"))
            }
            ("panel", [answer]) => {
                let answer = (*answer != "cancel").then(|| answer.to_string());
                let mut panels = PANELS.lock().unwrap_or_else(PoisonError::into_inner);
                panels.answers.push_back(answer);
                done
            }
            ("appearance", options) if !options.is_empty() => {
                let options: Vec<String> = options.iter().map(ToString::to_string).collect();
                self.ask(move |_, ctx| {
                    let mut appearance = ctx.appearance();
                    for o in &options {
                        match o.as_str() {
                            "light" => appearance.scheme = ColorScheme::Light,
                            "dark" => appearance.scheme = ColorScheme::Dark,
                            "reduce-motion" => appearance.reduce_motion = true,
                            "reduce-transparency" => appearance.reduce_transparency = true,
                            "increase-contrast" => appearance.increase_contrast = true,
                            _ => return Err(format!("unknown appearance “{o}”")),
                        }
                    }
                    ctx.post_event(PlatformEvent::AppearanceChanged { appearance });
                    Ok(String::new())
                })?
            }
            ("active", [on @ ("on" | "off")]) => {
                let active = *on == "on";
                let window = self.window()?;
                self.ask(move |_, ctx| {
                    let mut info = ctx.window(window).info();
                    info.active = active;
                    ctx.post_event(PlatformEvent::WindowStateChanged { window, info });
                })?;
                done
            }
            ("window", [action]) => {
                let action = match *action {
                    "front" => WindowAction::Activate,
                    "minimize" => WindowAction::Minimize,
                    "zoom" => WindowAction::ToggleMaximize,
                    "fullscreen" => WindowAction::ToggleFullscreen,
                    "close" => WindowAction::Close,
                    a => return Err(format!("unknown window action “{a}”")),
                };
                let window = self.window()?;
                self.ask(move |_, ctx| ctx.window(window).perform(action))?;
                done
            }
            ("wait", [ms]) => {
                let end = Instant::now() + Duration::from_millis(number(ms)?);
                while Instant::now() < end {
                    self.frame()?;
                    std::thread::sleep(FRAME);
                }
                done
            }
            ("settle", []) => {
                if self.settle(SETTLE * 2)? {
                    done
                } else {
                    Err("still moving after 10 s".into())
                }
            }
            ("shot", [file, rest @ ..]) if rest.is_empty() || rest == ["--now"] => {
                let window = self.window()?;
                let still = !rest.is_empty() || self.settle(SETTLE)?;
                let (width, height, pixels) = self.ask(move |host, _| {
                    let w = host.windows.get_mut(&window).ok_or("the window was closed")?;
                    Ok::<_, String>(w.renderer.capture(w.surface.draw_list()))
                })??;
                write_png(Path::new(file), width, height, &pixels)?;
                Ok(format!(
                    "{file} ({width}×{height}{})",
                    if still { "" } else { ", still moving" }
                ))
            }
            ("quit", []) => {
                self.ask(|host, ctx| {
                    host.quitting = true;
                    if host.windows.is_empty() {
                        ctx.exit();
                    }
                    for &window in host.windows.keys() {
                        ctx.post_event(PlatformEvent::CloseRequested { window });
                    }
                })?;
                done
            }
            _ => Err(format!(
                "unknown command, or wrong arguments: {}",
                words.join(" ")
            )),
        }
    }
}

fn number<T: std::str::FromStr>(text: &str) -> Result<T, String> {
    text.parse().map_err(|_| format!("“{text}” is not a number"))
}

/// `"120,45"` or `"900x600"`.
fn pair(text: &str, by: char) -> Option<(f32, f32)> {
    let (a, b) = text.split_once(by)?;
    Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
}

/// The keys held during a click: `"shift"`, `"cmd+shift"`.
fn held(text: Option<&str>) -> Result<Modifiers, String> {
    let Some(text) = text else {
        return Ok(Modifiers::NONE);
    };
    parse_shortcut_id(&format!("{text}+a"))
        .map(|(_, m)| m)
        .ok_or_else(|| format!("unknown modifier “{text}”"))
}

fn menu_bar(host: &mut Host, window: WindowId) -> Result<MenuBar, String> {
    let w = host.windows.get_mut(&window).ok_or("the window was closed")?;
    Ok(w.surface.menu_bar_for(cfg!(target_os = "macos")))
}

/// Every line of a menu: `File > Open… (cmd+o)`.
fn menu_lines(items: &[MenuItem], above: &str, out: &mut Vec<String>) {
    for item in items {
        match item {
            MenuItem::Action {
                title,
                shortcut,
                enabled,
                checked,
                ..
            } => {
                let mut line = format!("{above} > {title}");
                if let Some((k, m)) = shortcut {
                    line += &format!(" ({})", veka_foundation::shortcut_id(*k, *m));
                }
                if *checked == Some(true) {
                    line += " checked";
                }
                if !enabled {
                    line += " disabled";
                }
                out.push(line);
            }
            MenuItem::Submenu { title, items, .. } => menu_lines(items, &format!("{above} > {title}"), out),
            MenuItem::Header(_) | MenuItem::Separator => {}
        }
    }
}

/// The line at `path` (`["File", "Open…"]`), refused when it is disabled, as in a real menu.
fn menu_id(bar: &MenuBar, path: &[String]) -> Result<u32, String> {
    let shown = path.join(" > ");
    let missing = || format!("no menu line “{shown}” (see `menu`)");
    let (first, rest) = path.split_first().ok_or_else(missing)?;
    let mut items = &bar
        .menus
        .iter()
        .find(|m| m.title == *first)
        .ok_or_else(missing)?
        .items;
    for (i, step) in rest.iter().enumerate() {
        let last = i + 1 == rest.len();
        let mut inside = None;
        for item in items {
            match item {
                MenuItem::Action {
                    id, title, enabled, ..
                } if last && title == step => {
                    return enabled
                        .then_some(*id)
                        .ok_or_else(|| format!("“{shown}” is disabled"));
                }
                MenuItem::Submenu { title, items, .. } if !last && title == step => inside = Some(items),
                _ => {}
            }
        }
        items = inside.ok_or_else(missing)?;
    }
    Err(missing())
}

fn write_png(file: &Path, width: u32, height: u32, rgba: &[u8]) -> Result<(), String> {
    let out = std::fs::File::create(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let mut png = png::Encoder::new(std::io::BufWriter::new(out), width, height);
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    png.write_header()
        .and_then(|mut w| w.write_image_data(rgba))
        .map_err(|e| e.to_string())
}

/// The screen number `i`, given as `x,y,width,height,scale`.
fn screen(i: usize, text: &str) -> Result<veka_ui::Screen, String> {
    let numbers: Vec<f32> = text.split(',').filter_map(|n| n.trim().parse().ok()).collect();
    let [x, y, width, height, scale] = numbers[..] else {
        return Err(format!("“{text}”: a screen is x,y,width,height,scale"));
    };
    Ok(veka_ui::Screen {
        id: format!("screen-{}", i + 1),
        name: format!("Screen {}", i + 1),
        frame: Rect::new(x, y, width, height),
        work_area: Rect::new(x, y, width, height),
        scale,
        primary: i == 0,
    })
}

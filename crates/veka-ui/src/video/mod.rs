//! Videos: [`Video`] is one being played, shown by [`VideoPlayer`](crate::views::VideoPlayer) or
//! [`VideoView`](crate::views::VideoView).
//!
//! The core decodes nothing: it asks a [`VideoEngine`], as it asks a function to fetch an image. The app plugs in
//! the system's (Media Foundation on Windows, AVFoundation on macOS), and a test plugs in its own. The engine
//! plays the sound, gives an image that it fills with the part of the frames that the view shows
//! ([`VideoPicture`]), and tells what happens from any thread ([`VideoEvents`]).

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};
use std::sync::atomic::{AtomicU64, Ordering};

use veka_foundation::Size;
use veka_graphics::Image as ImageData;

use crate::shared::ObservationRegistrar;

mod mode;
mod subtitles;

pub use mode::{VideoLook, VideoMode, VideoPicture, VideoProjection, VideoStereo};
pub use subtitles::{Cue, parse_subtitles};

/// What plays videos.
pub trait VideoEngine {
    /// Opens `url` (a path, `file://`, `http://` or `https://`), paused at its start. What goes wrong is told
    /// by [`VideoEvent::Failed`], now or later.
    fn open(&self, url: &str, events: VideoEvents) -> Box<dyn VideoBackend>;
}

/// A video opened by a [`VideoEngine`]. Dropping it closes it.
pub trait VideoBackend {
    /// The image that shows it, at the size of its view.
    fn image(&self) -> ImageData;
    /// What the image shows.
    fn set_picture(&self, picture: VideoPicture);
    fn play(&self);
    fn pause(&self);
    /// Goes to `seconds`, then tells [`VideoEvent::Seeked`] with `id`. A new one replaces the one under way.
    fn seek(&self, seconds: f64, id: u64);
    fn set_rate(&self, rate: f64);
    /// 0 to 1; 0 when it is muted.
    fn set_volume(&self, volume: f64);
}

/// What an engine tells.
#[derive(Clone, Debug, PartialEq)]
pub enum VideoEvent {
    /// It can play. The size is in pixels; no duration for a live stream.
    Ready {
        width: u32,
        height: u32,
        duration: Option<f64>,
    },
    /// Where it is, in seconds: about ten times a second while it plays.
    Time(f64),
    /// The seek `id` is done.
    Seeked(u64),
    /// It waits for the network (`true`), or plays again.
    Waiting(bool),
    /// It reached its end, and stopped.
    Ended,
    /// It cannot be played: why, for the person.
    Failed(String),
    /// Subtitles found with it: their name and the text of their file (`.srt`, `.vtt`).
    Subtitles { name: String, text: String },
}

/// Where an engine tells what happens to a video, from any thread.
#[derive(Clone, Debug)]
pub struct VideoEvents {
    id: u64,
}

impl VideoEvents {
    pub fn send(&self, event: VideoEvent) {
        let id = self.id;
        crate::run_on_main_thread(move || {
            let video = VIDEOS.with(|v| v.borrow().get(&id).and_then(Weak::upgrade));
            if let Some(v) = video {
                Video(v).receive(event);
            }
        });
    }
}

thread_local! {
    static ENGINE: RefCell<Option<Rc<dyn VideoEngine>>> = const { RefCell::new(None) };
    static VIDEOS: RefCell<HashMap<u64, Weak<Inner>>> = RefCell::new(HashMap::new());
}

/// Plugs in what plays the videos on this thread.
pub fn set_video_engine(engine: Option<Rc<dyn VideoEngine>>) {
    ENGINE.with(|e| *e.borrow_mut() = engine);
}

/// Where a video is.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum VideoStatus {
    /// Not shown nor played yet: nothing is open.
    #[default]
    Idle,
    Loading,
    Ready,
    /// It cannot be played: why.
    Failed(String),
}

#[derive(Clone)]
struct Settings {
    status: VideoStatus,
    playing: bool,
    waiting: bool,
    ended: bool,
    loops: bool,
    muted: bool,
    volume: f64,
    rate: f64,
    size: Size,
    duration: Option<f64>,
    /// What the person or the app chose, over what the file says.
    projection: Option<VideoProjection>,
    stereo: Option<VideoStereo>,
    look: VideoLook,
    subtitles: Vec<(String, Rc<[Cue]>)>,
    subtitle: Option<usize>,
}

struct Inner {
    id: u64,
    url: String,
    backend: RefCell<Option<Box<dyn VideoBackend>>>,
    settings: RefCell<Settings>,
    time: Cell<f64>,
    /// The last seek asked, until it is done: where it is meanwhile is of no interest.
    seeking: Cell<Option<u64>>,
    seeks: Cell<u64>,
    /// How many times it told where it is: the clock of the controls that hide.
    beats: Cell<u64>,
    registrar: ObservationRegistrar,
    listeners: RefCell<Vec<(u64, Listener)>>,
}

/// What [`Video::on_change`] calls.
type Listener = Rc<dyn Fn(&Video)>;

/// The keys of the registrar: a view that reads the time alone is the only one evaluated as it goes.
const SETTINGS: Option<u32> = Some(0);
const TIME: Option<u32> = Some(1);
const LOOK: Option<u32> = Some(2);

impl Drop for Inner {
    fn drop(&mut self) {
        let _ = VIDEOS.try_with(|v| v.borrow_mut().remove(&self.id));
    }
}

/// A video: what plays, and how. Clones are the same video, which several views can show; it closes with the last
/// one.
///
/// ```
/// # use veka_ui::prelude::*;
/// # fn view() -> impl View {
/// component(|| {
///     let video = State::new_with(|| Video::new("Holiday_180_SBS.mp4")).get();
///     let again = video.clone();
///     VStack![
///         VideoPlayer(&video),
///         Button("Watch again", move || { again.seek(0.0); again.play() }),
///     ]
/// })
/// # }
/// ```
///
/// A view that reads it ([`time`](Self::time), [`is_playing`](Self::is_playing)…) is evaluated again when that
/// changes.
#[derive(Clone)]
pub struct Video(Rc<Inner>);

impl PartialEq for Video {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl std::fmt::Debug for Video {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Video({:?})", self.0.url)
    }
}

impl From<&Video> for Video {
    fn from(v: &Video) -> Video {
        v.clone()
    }
}

impl Video {
    /// The video at `url`: a path, `file://`, `http://` or `https://`. It opens when a view shows it, or when it
    /// plays.
    pub fn new(url: impl Into<String>) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let inner = Rc::new(Inner {
            id,
            url: url.into(),
            backend: RefCell::new(None),
            settings: RefCell::new(Settings {
                status: VideoStatus::Idle,
                playing: false,
                waiting: false,
                ended: false,
                loops: false,
                muted: false,
                volume: 1.0,
                rate: 1.0,
                size: Size::ZERO,
                duration: None,
                projection: None,
                stereo: None,
                look: VideoLook::default(),
                subtitles: Vec::new(),
                subtitle: None,
            }),
            time: Cell::new(0.0),
            seeking: Cell::new(None),
            seeks: Cell::new(0),
            beats: Cell::new(0),
            registrar: ObservationRegistrar::new(),
            listeners: RefCell::new(Vec::new()),
        });
        VIDEOS.with(|v| v.borrow_mut().insert(id, Rc::downgrade(&inner)));
        Video(inner)
    }

    pub fn url(&self) -> &str {
        &self.0.url
    }

    fn read<R>(&self, f: impl FnOnce(&Settings) -> R) -> R {
        self.0.registrar.access(SETTINGS);
        f(&self.0.settings.borrow())
    }

    fn change(&self, f: impl FnOnce(&mut Settings)) {
        f(&mut self.0.settings.borrow_mut());
        self.0.registrar.changed(SETTINGS);
        self.notify();
    }

    fn notify(&self) {
        let listeners: Vec<Listener> = self.0.listeners.borrow().iter().map(|l| l.1.clone()).collect();
        for l in listeners {
            l(self);
        }
    }

    /// Calls `f` after each change (it plays, stops, moves on…), instead of the one given with the same `key`.
    pub(crate) fn on_change(&self, key: u64, f: impl Fn(&Video) + 'static) {
        let mut l = self.0.listeners.borrow_mut();
        l.retain(|l| l.0 != key);
        l.push((key, Rc::new(f)));
    }

    /// What to do each time it reaches its end and stops there, instead of what was given before.
    pub fn on_ended(&self, action: Option<crate::element::Action>) {
        let ended = Cell::new(self.0.settings.borrow().ended);
        self.on_change(1, move |v| {
            let now = v.0.settings.borrow().ended;
            if let Some(a) = action.as_ref().filter(|_| now && !ended.replace(now)) {
                a.call();
            }
            ended.set(now);
        });
    }

    fn backend(&self, f: impl FnOnce(&dyn VideoBackend)) {
        if let Some(b) = self.0.backend.borrow().as_deref() {
            f(b);
        }
    }

    /// Opens it ahead of time: it is ready sooner when a view shows it.
    pub fn open(&self) {
        if self.0.settings.borrow().status != VideoStatus::Idle {
            return;
        }
        let Some(engine) = ENGINE.with(|e| e.borrow().clone()) else {
            self.fail("This system cannot play videos.");
            return;
        };
        self.0.settings.borrow_mut().status = VideoStatus::Loading;
        let backend = engine.open(&self.0.url, VideoEvents { id: self.0.id });
        let s = self.0.settings.borrow().clone();
        backend.set_volume(if s.muted { 0.0 } else { s.volume });
        backend.set_rate(s.rate);
        *self.0.backend.borrow_mut() = Some(backend);
        self.send_picture();
        if self.0.time.get() > 0.0 {
            self.seek(self.0.time.get());
        }
        if s.playing {
            self.backend(|b| b.play());
        }
        self.0.registrar.changed(SETTINGS);
    }

    /// Opens it again after a failure, from where it was.
    pub fn reload(&self) {
        *self.0.backend.borrow_mut() = None;
        self.0.seeking.set(None);
        self.0.settings.borrow_mut().status = VideoStatus::Idle;
        self.open();
    }

    fn fail(&self, why: &str) {
        *self.0.backend.borrow_mut() = None;
        self.change(|s| {
            s.status = VideoStatus::Failed(why.to_owned());
            s.playing = false;
            s.waiting = false;
        });
    }

    fn receive(&self, event: VideoEvent) {
        match event {
            VideoEvent::Ready {
                width,
                height,
                duration,
            } => {
                self.change(|s| {
                    s.status = VideoStatus::Ready;
                    s.size = Size::new(width as f32, height as f32);
                    s.duration = duration.filter(|d| d.is_finite() && *d > 0.0);
                });
                self.send_picture();
            }
            VideoEvent::Time(t) => {
                if self.0.seeking.get().is_none() && t.is_finite() {
                    self.0.beats.set(self.0.beats.get() + 1);
                    self.set_time(t);
                }
            }
            VideoEvent::Seeked(id) => {
                if self.0.seeking.get() == Some(id) {
                    self.0.seeking.set(None);
                }
            }
            VideoEvent::Waiting(w) => self.change(|s| s.waiting = w),
            VideoEvent::Ended => {
                if self.0.seeking.get().is_some() {
                    return;
                }
                let (loops, duration) = {
                    let s = self.0.settings.borrow();
                    (s.loops && s.playing, s.duration)
                };
                if loops {
                    self.seek(0.0);
                    self.backend(|b| b.play());
                    return;
                }
                if let Some(d) = duration {
                    self.set_time(d);
                }
                self.change(|s| {
                    s.playing = false;
                    s.ended = true;
                });
            }
            VideoEvent::Failed(why) => self.fail(&why),
            VideoEvent::Subtitles { name, text } => self.add_subtitles(name, &text),
        }
    }

    fn set_time(&self, t: f64) {
        self.0.time.set(t);
        self.0.registrar.changed(TIME);
        self.notify();
    }

    pub fn status(&self) -> VideoStatus {
        self.read(|s| s.status.clone())
    }

    /// Whether it plays, or will as soon as it can.
    pub fn is_playing(&self) -> bool {
        self.read(|s| s.playing)
    }

    /// Whether it played to its end, and stopped there.
    pub fn has_ended(&self) -> bool {
        self.read(|s| s.ended)
    }

    /// Whether it loads, or waits for the network.
    pub fn is_waiting(&self) -> bool {
        self.read(|s| s.status == VideoStatus::Loading || s.waiting && s.playing)
    }

    /// Plays, from the start again once it reached its end.
    pub fn play(&self) {
        self.open();
        let (ended, failed) = {
            let s = self.0.settings.borrow();
            (s.ended, matches!(s.status, VideoStatus::Failed(_)))
        };
        if failed {
            return;
        }
        if ended {
            self.seek(0.0);
        }
        self.change(|s| s.playing = true);
        self.backend(|b| b.play());
    }

    pub fn pause(&self) {
        self.change(|s| s.playing = false);
        self.backend(|b| b.pause());
    }

    pub fn toggle(&self) {
        if self.0.settings.borrow().playing {
            self.pause()
        } else {
            self.play()
        }
    }

    /// Where it is, in seconds.
    pub fn time(&self) -> f64 {
        self.0.registrar.access(TIME);
        self.0.time.get()
    }

    /// How long it lasts, in seconds (`None`: not known yet, or a live stream).
    pub fn duration(&self) -> Option<f64> {
        self.read(|s| s.duration)
    }

    /// Goes to `seconds`, within its length.
    pub fn seek(&self, seconds: f64) {
        if !seconds.is_finite() {
            return;
        }
        let end = self.0.settings.borrow().duration.unwrap_or(f64::MAX);
        let t = seconds.clamp(0.0, end);
        if self.0.settings.borrow().ended {
            self.change(|s| s.ended = false);
        }
        if self.0.backend.borrow().is_some() {
            let id = self.0.seeks.get() + 1;
            self.0.seeks.set(id);
            self.0.seeking.set(Some(id));
            self.backend(|b| b.seek(t, id));
        }
        self.set_time(t);
    }

    /// Goes `seconds` further, or back.
    pub fn skip(&self, seconds: f64) {
        self.seek(self.0.time.get() + seconds);
    }

    /// The size of its frames, in pixels (zero until it is ready).
    pub fn size(&self) -> Size {
        self.read(|s| s.size)
    }

    pub fn volume(&self) -> f64 {
        self.read(|s| s.volume)
    }

    /// 0 to 1.
    pub fn set_volume(&self, volume: f64) {
        if !volume.is_finite() {
            return;
        }
        self.change(|s| {
            s.volume = volume.clamp(0.0, 1.0);
            s.muted = false;
        });
        self.send_volume();
    }

    pub fn is_muted(&self) -> bool {
        self.read(|s| s.muted)
    }

    pub fn set_muted(&self, muted: bool) {
        self.change(|s| s.muted = muted);
        self.send_volume();
    }

    fn send_volume(&self) {
        let v = {
            let s = self.0.settings.borrow();
            if s.muted { 0.0 } else { s.volume }
        };
        self.backend(|b| b.set_volume(v));
    }

    /// 1: its own speed.
    pub fn rate(&self) -> f64 {
        self.read(|s| s.rate)
    }

    /// From 0.25 to 4.
    pub fn set_rate(&self, rate: f64) {
        if !rate.is_finite() {
            return;
        }
        let rate = rate.clamp(0.25, 4.0);
        self.change(|s| s.rate = rate);
        self.backend(|b| b.set_rate(rate));
    }

    pub fn loops(&self) -> bool {
        self.read(|s| s.loops)
    }

    /// Starts again at its end.
    pub fn set_loops(&self, loops: bool) {
        self.change(|s| s.loops = loops);
    }

    // --- The picture ---

    /// How its frames are read: what was chosen, or what its name and its size say.
    pub fn mode(&self) -> VideoMode {
        self.read(|_| ());
        self.mode_now()
    }

    fn mode_now(&self) -> VideoMode {
        let s = self.0.settings.borrow();
        let guess = VideoMode::guess(&self.0.url, s.size);
        let projection = s.projection.unwrap_or(guess.projection);
        let stereo = s.stereo.unwrap_or_else(|| {
            // Another projection than the name's: its shape alone tells.
            if projection == guess.projection {
                guess.stereo
            } else {
                VideoMode::stereo_of(projection, s.size)
            }
        });
        VideoMode { projection, stereo }
    }

    /// The projection chosen over that of the file (`None`: automatic).
    pub fn projection(&self) -> Option<VideoProjection> {
        self.read(|s| s.projection)
    }

    pub fn set_projection(&self, projection: Option<VideoProjection>) {
        self.change(|s| {
            s.projection = projection;
            s.look = VideoLook::default();
        });
        self.look_changed();
    }

    /// The place of the two eyes chosen over that of the file (`None`: automatic).
    pub fn stereo(&self) -> Option<VideoStereo> {
        self.read(|s| s.stereo)
    }

    pub fn set_stereo(&self, stereo: Option<VideoStereo>) {
        self.change(|s| s.stereo = stereo);
        self.look_changed();
    }

    /// Where one looks in it.
    pub fn look(&self) -> VideoLook {
        self.0.registrar.access(LOOK);
        self.0.settings.borrow().look
    }

    /// Looks elsewhere. The view keeps it inside the picture.
    pub fn set_look(&self, look: VideoLook) {
        if self.0.settings.borrow().look != look {
            self.0.settings.borrow_mut().look = look;
            self.look_changed();
        }
    }

    /// Looks straight ahead again, at the first size.
    pub fn recenter(&self) {
        self.set_look(VideoLook::default());
    }

    fn look_changed(&self) {
        self.send_picture();
        self.0.registrar.changed(LOOK);
    }

    /// What its views show.
    pub(crate) fn picture(&self) -> VideoPicture {
        let mode = self.mode_now();
        let s = self.0.settings.borrow();
        VideoPicture {
            mode,
            aspect: mode.aspect(s.size),
            look: s.look,
        }
    }

    fn send_picture(&self) {
        let p = self.picture();
        self.backend(|b| b.set_picture(p));
    }

    pub(crate) fn image(&self) -> Option<ImageData> {
        self.0.backend.borrow().as_deref().map(|b| b.image())
    }

    pub(crate) fn beats(&self) -> u64 {
        self.0.beats.get()
    }

    // --- Subtitles ---

    /// The names of its subtitles: those of the files beside it, and those added.
    pub fn subtitles(&self) -> Vec<String> {
        self.read(|s| s.subtitles.iter().map(|t| t.0.clone()).collect())
    }

    /// Adds subtitles: the text of a `.srt` or `.vtt` file.
    pub fn add_subtitles(&self, name: impl Into<String>, text: &str) {
        let cues = parse_subtitles(text);
        if !cues.is_empty() {
            self.change(|s| s.subtitles.push((name.into(), cues.into())));
        }
    }

    /// The subtitles shown, by their place in [`subtitles`](Self::subtitles).
    pub fn subtitle(&self) -> Option<usize> {
        self.read(|s| s.subtitle)
    }

    pub fn set_subtitle(&self, subtitle: Option<usize>) {
        self.change(|s| s.subtitle = subtitle.filter(|&i| i < s.subtitles.len()));
    }

    /// The text of the subtitles shown now.
    pub fn subtitle_text(&self) -> Option<String> {
        let cues = self.read(|s| s.subtitle.and_then(|i| s.subtitles.get(i)).map(|t| t.1.clone()))?;
        subtitles::text_at(&cues, self.time())
    }
}

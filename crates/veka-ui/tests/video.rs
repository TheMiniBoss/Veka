//! `VideoPlayer` and `VideoView`, with an engine that notes what it is asked.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::{Mutex, MutexGuard, PoisonError};

use veka_ui::prelude::*;
use veka_ui::views::{VideoOptions, video_from_options};
use veka_ui::{
    DrawList, InputEvent, PointerButton, VideoBackend, VideoEngine, VideoEvent, VideoEvents, VideoPicture,
    WindowInfo, run_main_thread, set_video_engine,
};

#[derive(Default)]
struct Log {
    calls: RefCell<Vec<String>>,
    picture: Cell<VideoPicture>,
    events: RefCell<Option<VideoEvents>>,
    open: Cell<usize>,
    /// The work given to the main thread is that of the whole process: one test at a time.
    _alone: Option<MutexGuard<'static, ()>>,
}

impl Log {
    fn take(&self) -> Vec<String> {
        std::mem::take(&mut self.calls.borrow_mut())
    }

    fn tell(&self, e: VideoEvent) {
        self.events.borrow().clone().expect("open").send(e);
        run_main_thread();
    }

    fn ready(&self, width: u32, height: u32) {
        self.tell(VideoEvent::Ready {
            width,
            height,
            duration: Some(100.0),
        });
        self.take();
    }
}

struct Engine(Rc<Log>);
struct Backend(Rc<Log>, ImageData);

impl VideoEngine for Engine {
    fn open(&self, url: &str, events: VideoEvents) -> Box<dyn VideoBackend> {
        self.0.calls.borrow_mut().push(format!("open {url}"));
        *self.0.events.borrow_mut() = Some(events);
        self.0.open.set(self.0.open.get() + 1);
        Box::new(Backend(self.0.clone(), ImageData::external(1, 1)))
    }
}

impl Drop for Backend {
    fn drop(&mut self) {
        self.0.open.set(self.0.open.get() - 1);
    }
}

impl Backend {
    fn log(&self, s: String) {
        self.0.calls.borrow_mut().push(s);
    }
}

impl VideoBackend for Backend {
    fn image(&self) -> ImageData {
        self.1.clone()
    }
    fn set_picture(&self, p: VideoPicture) {
        self.0.picture.set(p);
    }
    fn play(&self) {
        self.log("play".into());
    }
    fn pause(&self) {
        self.log("pause".into());
    }
    fn seek(&self, t: f64, id: u64) {
        self.log(format!("seek {t}"));
        self.0
            .events
            .borrow()
            .clone()
            .expect("open")
            .send(VideoEvent::Seeked(id));
    }
    fn set_rate(&self, r: f64) {
        self.log(format!("rate {r}"));
    }
    fn set_volume(&self, v: f64) {
        self.log(format!("volume {v:.2}"));
    }
}

fn engine() -> Rc<Log> {
    static ALONE: Mutex<()> = Mutex::new(());
    let log = Rc::new(Log {
        _alone: Some(ALONE.lock().unwrap_or_else(PoisonError::into_inner)),
        ..Default::default()
    });
    set_video_engine(Some(Rc::new(Engine(log.clone()))));
    log
}

fn surface(view: impl View + 'static) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(800.0, 450.0), 1.0);
    s.frame();
    s
}

fn player(url: &str) -> (Rc<Log>, Video, Surface) {
    let log = engine();
    let video = Video::new(url);
    let s = surface(VideoPlayer(&video));
    (log, video, s)
}

fn press(s: &mut Surface, p: Point) {
    s.handle(InputEvent::PointerMoved { position: p });
    s.handle(InputEvent::PointerDown {
        position: p,
        button: PointerButton::Primary,
    });
}

fn release(s: &mut Surface, p: Point) {
    s.handle(InputEvent::PointerUp {
        position: p,
        button: PointerButton::Primary,
    });
    s.frame();
}

fn click(s: &mut Surface, p: Point) {
    press(s, p);
    release(s, p);
}

fn key(s: &mut Surface, key: KeyEquivalent, modifiers: Modifiers) {
    s.handle(InputEvent::Key {
        key,
        modifiers,
        pressed: true,
        repeat: false,
    });
    s.frame();
}

fn images(list: &DrawList) -> usize {
    list.commands
        .iter()
        .filter(|c| matches!(c, veka_graphics::DrawCommand::Image { .. }))
        .count()
}

const MIDDLE: Point = Point { x: 400.0, y: 150.0 };

#[test]
fn a_video_opens_when_it_shows_and_closes_with_its_view() {
    let log = engine();
    let video = Video::new("a.mp4");
    assert_eq!((log.open.get(), video.status()), (0, VideoStatus::Idle));
    let mut s = surface(VideoPlayer(&video));
    assert_eq!(log.open.get(), 1);
    assert_eq!(s.rects_of("ProgressView").len(), 1, "it loads");
    assert!(s.rects_of("Slider").is_empty());
    log.ready(1920, 1080);
    s.frame();
    assert!(s.rects_of("ProgressView").is_empty());
    assert_eq!(s.rects_of("Slider").len(), 2, "{:?}", s.texts());
    assert!(s.texts().contains(&"1:40".to_owned()));
    assert_eq!(images(s.draw_list()), 1);
    drop(s);
    drop(video);
    assert_eq!(log.open.get(), 0);
}

#[test]
fn a_click_plays_a_drag_does_not() {
    let (log, video, mut s) = player("a.mp4");
    log.ready(1920, 1080);
    s.frame();
    click(&mut s, MIDDLE);
    assert!(video.is_playing());
    assert_eq!(log.take(), ["play"]);
    press(&mut s, MIDDLE);
    s.handle(InputEvent::PointerMoved {
        position: Point::new(500.0, 200.0),
    });
    release(&mut s, Point::new(500.0, 200.0));
    assert!(log.take().is_empty());
    assert_eq!(video.look(), VideoLook::default(), "a flat video at its size");
}

#[test]
fn the_pointer_looks_around_and_the_wheel_zooms() {
    let (log, video, mut s) = player("dive_180_SBS.mp4");
    log.ready(7680, 3840);
    s.frame();
    assert_eq!(
        video.mode(),
        VideoMode::new(VideoProjection::Vr180, VideoStereo::SideBySide)
    );
    press(&mut s, MIDDLE);
    for x in [420.0, 460.0, 500.0] {
        s.handle(InputEvent::PointerMoved {
            position: Point::new(x, 200.0),
        });
    }
    release(&mut s, Point::new(500.0, 200.0));
    let look = video.look();
    assert!(look.yaw < -5.0 && look.pitch > 3.0, "{look:?}");
    assert_eq!(log.picture.get().look, look, "the engine draws it");
    assert!(!video.is_playing());
    s.handle(InputEvent::Scroll {
        position: MIDDLE,
        delta: Vector::new(0.0, -100.0),
        phase: ScrollPhase::Wheel,
    });
    assert!(video.look().zoom > 1.2);
    s.handle(InputEvent::Magnify {
        position: MIDDLE,
        delta: -0.5,
        phase: ScrollPhase::Wheel,
    });
    assert!(video.look().zoom < 1.0);
    // Another way to read it: one looks ahead again.
    video.set_projection(Some(VideoProjection::Flat));
    assert_eq!(video.look(), VideoLook::default());
    assert_eq!(log.picture.get().mode.projection, VideoProjection::Flat);
}

#[test]
fn the_controls_hide_while_it_plays_until_the_pointer_moves() {
    let (log, _, mut s) = player("a.mp4");
    log.ready(1920, 1080);
    s.frame();
    click(&mut s, MIDDLE);
    let beat = |s: &mut Surface, from: u32, n: u32| {
        for i in from..from + n {
            log.tell(VideoEvent::Time(i as f64 * 0.1));
            s.frame();
        }
    };
    let shown = |s: &Surface| s.texts().contains(&"1:40".to_owned());
    beat(&mut s, 0, 5);
    assert!(shown(&s));
    beat(&mut s, 5, 40);
    for _ in 0..200 {
        s.frame();
    }
    assert!(!shown(&s), "{:?}", s.texts());
    s.handle(InputEvent::PointerMoved {
        position: Point::new(300.0, 100.0),
    });
    s.frame();
    assert!(shown(&s));
}

#[test]
fn keys_count_once_it_has_the_focus() {
    let (log, video, mut s) = player("a_360.mp4");
    log.ready(4096, 2048);
    s.frame();
    key(&mut s, KeyEquivalent::ArrowRight, Modifiers::NONE);
    assert!(log.take().is_empty());
    click(&mut s, MIDDLE);
    log.take();
    key(&mut s, KeyEquivalent::ArrowRight, Modifiers::NONE);
    assert_eq!(log.take(), ["seek 5"]);
    key(&mut s, KeyEquivalent::ArrowRight, Modifiers::SHIFT);
    assert!(video.look().yaw > 5.0);
    key(&mut s, KeyEquivalent::Character('0'), Modifiers::NONE);
    assert_eq!(video.look(), VideoLook::default());
    key(&mut s, KeyEquivalent::Character('m'), Modifiers::NONE);
    assert_eq!(log.take(), ["volume 0.00"]);
    key(&mut s, KeyEquivalent::Character(' '), Modifiers::NONE);
    assert_eq!(log.take(), ["pause"]);
}

#[test]
fn the_full_screen_covers_the_window_and_leaves_with_it() {
    let log = engine();
    let video = Video::new("a.mp4");
    let v = video.clone();
    let mut s = surface(component(move || {
        VStack![Text("Title"), VideoPlayer(&v).frame(400, 225)]
    }));
    log.ready(1920, 1080);
    s.frame();
    let whole = Rect::new(0.0, 0.0, 800.0, 450.0);
    let at = s.rects_of("VideoView")[0];
    assert!((at.width() - 400.0).abs() < 0.5, "{at:?}");
    let p = at.center();
    let top = Point::new(p.x, at.y() + 30.0);
    click(&mut s, top);
    click(&mut s, top);
    assert!(!video.is_playing(), "the two clicks of a double click");
    assert_eq!(s.take_window_actions(), [WindowAction::ToggleFullscreen]);
    let full = WindowInfo {
        fullscreen: true,
        ..Default::default()
    };
    s.set_window_info(full);
    for _ in 0..120 {
        s.frame();
    }
    assert_eq!(s.rects_of("VideoView"), [whole]);
    // Its controls work there.
    click(&mut s, Point::new(790.0, 10.0));
    assert!(video.is_playing());
    // The system left the full screen.
    s.set_window_info(WindowInfo::default());
    for _ in 0..120 {
        s.frame();
    }
    assert_eq!(s.rects_of("VideoView"), [at]);
    assert!(s.take_window_actions().is_empty());
    // Escape leaves it too.
    key(&mut s, KeyEquivalent::Character('f'), Modifiers::NONE);
    s.set_window_info(full);
    s.frame();
    s.take_window_actions();
    key(&mut s, KeyEquivalent::Escape, Modifiers::NONE);
    assert_eq!(s.take_window_actions(), [WindowAction::ToggleFullscreen]);
}

#[test]
fn the_end_a_loop_and_a_failure() {
    let (log, video, mut s) = player("a.mp4");
    log.ready(1920, 1080);
    video.play();
    log.take();
    log.tell(VideoEvent::Ended);
    assert!(!video.is_playing() && video.has_ended());
    assert_eq!(video.time(), 100.0);
    video.play();
    assert_eq!(log.take(), ["seek 0", "play"]);
    run_main_thread();
    video.set_loops(true);
    log.tell(VideoEvent::Ended);
    assert!(video.is_playing());
    log.tell(VideoEvent::Failed("No codec.".into()));
    s.frame();
    assert!(s.texts().contains(&"No codec.".to_owned()));
    assert_eq!(log.open.get(), 0);
    video.reload();
    assert_eq!(log.open.get(), 1);
    set_video_engine(None);
    let none = Video::new("b.mp4");
    none.play();
    assert!(matches!(none.status(), VideoStatus::Failed(_)) && !none.is_playing());
}

#[test]
fn where_it_was_before_a_seek_is_forgotten() {
    let (log, video, _s) = player("a.mp4");
    log.ready(1920, 1080);
    log.tell(VideoEvent::Time(3.0));
    video.seek(50.0);
    // Sent before the engine got there, and received after.
    let events = log.events.borrow().clone().unwrap();
    std::thread::spawn(move || events.send(VideoEvent::Time(60.0)))
        .join()
        .unwrap();
    run_main_thread();
    assert_eq!(video.time(), 60.0);
    video.seek(1e9);
    assert_eq!(video.time(), 100.0);
}

#[test]
fn subtitles_show_at_their_time() {
    let (log, video, mut s) = player("a.mp4");
    log.ready(1920, 1080);
    log.tell(VideoEvent::Subtitles {
        name: "English".into(),
        text: "1\n00:00:01,000 --> 00:00:02,000\nHello\n".into(),
    });
    assert_eq!(video.subtitles(), ["English"]);
    video.set_subtitle(Some(0));
    log.tell(VideoEvent::Time(1.5));
    s.frame();
    assert!(s.texts().contains(&"Hello".to_owned()));
    log.tell(VideoEvent::Time(2.5));
    s.frame();
    assert!(!s.texts().contains(&"Hello".to_owned()));
}

#[test]
fn a_video_view_keeps_its_proportions() {
    let log = engine();
    let video = Video::new("a.mp4");
    let mut s = surface(VideoView(&video));
    log.ready(1000, 1000);
    s.frame();
    let r = s.rects_of("VideoView")[0];
    assert_eq!((r.width(), r.height()), (450.0, 450.0));
}

#[test]
fn values_drive_a_video_both_ways() {
    let log = engine();
    let playing = Shared::new(false);
    let time = Shared::new(0.0f64);
    let ends = Rc::new(Cell::new(0));
    let (p, t, e) = (playing.clone(), time.clone(), ends.clone());
    let mut s = surface(component(move || {
        let (p1, p2, t1, t2, e) = (p.clone(), p.clone(), t.clone(), t.clone(), e.clone());
        video_from_options(
            VideoOptions {
                url: "a.mp4".into(),
                is_playing: Some(Bind::new(move || p1.get(), move |v| p2.set(v))),
                time: Some(Bind::new(move || t1.get(), move |v| t2.set(v))),
                on_ended: Some(veka_ui::Action::new(move || e.set(e.get() + 1))),
                ..Default::default()
            },
            true,
        )
    }));
    log.ready(1920, 1080);
    s.frame();
    playing.set(true);
    s.frame();
    assert_eq!(log.take(), ["play"]);
    log.tell(VideoEvent::Time(2.0));
    s.frame();
    assert_eq!(time.get(), 2.0);
    assert!(
        log.take().is_empty(),
        "what the video says does not come back to it"
    );
    click(&mut s, MIDDLE);
    assert!(!playing.get());
    s.frame();
    assert_eq!(log.take(), ["pause"]);
    time.set(30.0);
    s.frame();
    assert_eq!(log.take(), ["seek 30"]);
    run_main_thread();
    log.tell(VideoEvent::Ended);
    log.tell(VideoEvent::Time(100.0));
    assert_eq!(ends.get(), 1);
}

//! `VideoPlayer` and `VideoView` in `.vk`, with an engine that notes what it is asked.

use std::cell::RefCell;
use std::rc::Rc;

use veka_lang::Program;
use veka_ui::prelude::*;
use veka_ui::{
    ImageData, InputEvent, VideoBackend, VideoEngine, VideoEvent, VideoEvents, VideoPicture, run_main_thread,
    set_video_engine,
};

/// What it was asked, where it answers, and what it shows.
type Seen = (Vec<String>, Vec<VideoEvents>, VideoPicture);

#[derive(Clone, Default)]
struct Fake(Rc<RefCell<Seen>>);

impl Fake {
    fn log(&self, s: String) {
        self.0.borrow_mut().0.push(s);
    }
    fn take(&self) -> Vec<String> {
        std::mem::take(&mut self.0.borrow_mut().0)
    }
}

impl VideoEngine for Fake {
    fn open(&self, url: &str, events: VideoEvents) -> Box<dyn VideoBackend> {
        self.log(format!("open {url}"));
        self.0.borrow_mut().1.push(events);
        Box::new(self.clone())
    }
}

impl VideoBackend for Fake {
    fn image(&self) -> ImageData {
        ImageData::external(1, 1)
    }
    fn set_picture(&self, p: VideoPicture) {
        self.0.borrow_mut().2 = p;
    }
    fn play(&self) {
        self.log("play".into());
    }
    fn pause(&self) {
        self.log("pause".into());
    }
    fn seek(&self, t: f64, id: u64) {
        self.log(format!("seek {t}"));
        self.0.borrow().1.last().unwrap().send(VideoEvent::Seeked(id));
    }
    fn set_rate(&self, r: f64) {
        self.log(format!("rate {r}"));
    }
    fn set_volume(&self, v: f64) {
        self.log(format!("volume {v}"));
    }
}

const SOURCE: &str = r#"
view App {
    @State var playing = false
    @State var time = 0.0
    @State var duration = 0.0
    @State var ends = 0
    VStack {
        VideoView(url: "film.mp4", muted: true, projection: .vr180, isPlaying: $playing, time: $time, duration: $duration) {
            ends += 1
        }
        .frame(height: 200)
        Text("\(playing) \(time) of \(duration), ended \(ends)")
        Button("Play") { playing = !playing }
        Button("Middle") { time = duration / 2 }
    }
}
"#;

#[test]
fn a_vk_file_plays_a_video() {
    let fake = Fake::default();
    set_video_engine(Some(Rc::new(fake.clone())));
    let program = Program::new(SOURCE);
    assert!(program.errors().is_empty(), "{:?}", program.errors());
    program.set_source_dir(Some("/videos".into()));
    let mut s = Surface::new(program.view("App"));
    s.resize(Size::new(600.0, 500.0), 1.0);
    s.frame();
    let path = std::path::Path::new("/videos").join("film.mp4");
    assert_eq!(
        fake.take(),
        [
            format!("open {}", path.display()),
            "volume 0".into(),
            "rate 1".into()
        ]
    );
    assert_eq!(fake.0.borrow().2.mode.projection, VideoProjection::Vr180);
    let events = fake.0.borrow().1[0].clone();
    let tell = |s: &mut Surface, e| {
        events.send(e);
        run_main_thread();
        s.frame();
        s.texts().join("|")
    };
    let ready = VideoEvent::Ready {
        width: 4096,
        height: 2048,
        duration: Some(60.0),
    };
    let texts = tell(&mut s, ready);
    assert!(texts.contains("false 0.0 of 60.0, ended 0"), "{texts}");
    let press = |s: &mut Surface, button: usize| {
        let at = s.rects_of("Button")[button].center();
        s.handle(InputEvent::PointerMoved { position: at });
        for down in [true, false] {
            let button = veka_ui::PointerButton::Primary;
            s.handle(if down {
                InputEvent::PointerDown { position: at, button }
            } else {
                InputEvent::PointerUp { position: at, button }
            });
        }
        s.frame();
    };
    press(&mut s, 0);
    assert_eq!(fake.take(), ["play"]);
    press(&mut s, 1);
    assert_eq!(fake.take(), ["seek 30"]);
    run_main_thread();
    let texts = tell(&mut s, VideoEvent::Time(31.5));
    assert!(texts.contains("true 31.5 of 60.0, ended 0"), "{texts}");
    let texts = tell(&mut s, VideoEvent::Ended);
    assert!(texts.contains("false 60.0 of 60.0, ended 1"), "{texts}");
    assert!(fake.take().is_empty());
}

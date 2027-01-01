//! `VideoPlayer` and `VideoView`: a [`Video`](crate::Video) with its controls, as SwiftUI's `VideoPlayer`, or its
//! picture alone for a player of one's own.
//!
//! ```
//! # use veka_ui::prelude::*;
//! # fn view() -> impl View {
//! component(|| {
//!     let video = State::new_with(|| Video::new("https://example.com/dive_360_TB.mp4")).get();
//!     VideoPlayer(&video)
//! })
//! # }
//! ```
//!
//! In both, dragging looks around a VR video, and moves a flat one that is zoomed in; the wheel or a pinch zooms.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use veka_foundation::{Color, Cursor, Key, Modifiers, Point, Rect, Size, Vector, WindowAction};
use veka_graphics::Shape;

use crate::element::{Action, Element, component};
use crate::primitive::{
    EventCx, EventResult, LayoutCx, PaintCx, PointerEvent, Primitive, Proposal, TickResult,
};
use crate::state::State;
use crate::video::{Video, VideoProjection, VideoStatus, VideoStereo};
use crate::views::{
    Alignment2D, Bind, ButtonWith, ContentUnavailableView, KeyPress, KeyPressResult, Label, LabelStyle,
    MagnifyGesture, Material, MenuWithIcon, Picker, Slider, Spacer, Text, TextAlignment, Toggle,
};
use crate::{ColorScheme, Flex, Font, Spacing};

/// How far a click may move and stay a click, in points.
const CLICK_SLOP: f32 = 6.0;
/// The longest time between the two clicks of a double click, in seconds.
const DOUBLE_CLICK: f64 = 0.5;

/// A click on the picture.
type Click = Rc<dyn Fn()>;

/// The primitive of `VideoView`: the picture, and the pointer that moves it.
#[derive(Clone)]
pub struct VideoPrim {
    video: Video,
    /// It takes all the place it is given, with black around a flat picture.
    fills: bool,
    /// The pointer looks around and zooms.
    moves: bool,
    on_click: Option<Click>,
    on_double_click: Option<Click>,
}

impl std::fmt::Debug for VideoPrim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "VideoView({:?})", self.video.url())
    }
}

#[derive(Default)]
struct VideoState {
    /// Where the pointer was pressed, and where it was last.
    press: Option<(Point, Point)>,
    dragging: bool,
    last_click: Option<f64>,
}

impl VideoPrim {
    fn can_drag(&self) -> bool {
        let p = self.video.picture();
        self.moves && (p.mode.projection.is_immersive() || p.look.zoom > 1.0)
    }
}

impl Primitive for VideoPrim {
    fn name(&self) -> &'static str {
        "VideoView"
    }

    fn accessibility(&self, _: &dyn Any, _: &crate::env::Environment) -> Option<crate::access::AccessInfo> {
        Some(crate::access::AccessInfo::new(accesskit::Role::Video))
    }

    fn create_state(&self) -> Box<dyn Any> {
        Box::<VideoState>::default()
    }

    fn size_that_fits(&self, _: &mut LayoutCx<'_>, p: Proposal) -> Size {
        let picture = self.video.picture();
        let immersive = picture.mode.projection.is_immersive();
        // One looks at a VR video through a window of any shape.
        let aspect = if immersive {
            16.0 / 9.0
        } else {
            picture.aspect.max(0.01)
        };
        let (w, h) = (
            p.width.filter(|v| v.is_finite()),
            p.height.filter(|v| v.is_finite()),
        );
        match (w, h) {
            (Some(w), Some(h)) if self.fills || immersive => Size::new(w, h),
            (Some(w), Some(h)) => Size::new(w.min(h * aspect), h.min(w / aspect)),
            (Some(w), None) => Size::new(w, w / aspect),
            (None, Some(h)) => Size::new(h * aspect, h),
            (None, None) => Size::new(480.0, 480.0 / aspect),
        }
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        if self.fills {
            cx.list().fill(Shape::Rectangle, rect, Color::rgb(0.0, 0.0, 0.0));
        }
        if let Some(image) = self.video.image() {
            let whole = Rect::new(0.0, 0.0, 1.0, 1.0);
            cx.list().image(&image, rect, whole, 1.0);
        }
    }

    fn hit_shape(&self) -> Option<Shape> {
        (self.moves || self.on_click.is_some()).then_some(Shape::Rectangle)
    }

    fn cursor_at(&self, state: &dyn Any, rect: Rect, p: Point) -> Option<Cursor> {
        let dragging = state.downcast_ref::<VideoState>().is_some_and(|s| s.dragging);
        if dragging {
            Some(Cursor::ClosedHand)
        } else {
            (rect.contains(p) && self.can_drag()).then_some(Cursor::OpenHand)
        }
    }

    fn pointer(&self, cx: &mut EventCx<'_>, event: PointerEvent) -> EventResult {
        let (now, size) = (cx.now(), cx.rect().size);
        let can_drag = self.can_drag();
        let st = cx.state::<VideoState>();
        let mut r = EventResult::default();
        match event {
            PointerEvent::Down { position } => {
                st.press = Some((position, position));
                st.dragging = false;
                r.handled = true;
            }
            PointerEvent::Move { position, .. } => {
                let Some((start, last)) = st.press else {
                    return r;
                };
                r.handled = true;
                let moved = Vector::new(position.x - start.x, position.y - start.y);
                if !st.dragging && moved.x.hypot(moved.y) > CLICK_SLOP {
                    // A drag that moves nothing is no click either.
                    st.dragging = true;
                }
                if st.dragging && can_drag {
                    let by = Vector::new(position.x - last.x, position.y - last.y);
                    self.video
                        .set_look(self.video.picture().clamped(size).dragged(by, size));
                    r.repaint = true;
                    st.press = Some((start, position));
                }
            }
            PointerEvent::Up { inside, .. } => {
                let click = st.press.take().is_some() && !st.dragging && inside;
                st.dragging = false;
                r.handled = true;
                if click {
                    let double = st.last_click.is_some_and(|t| now - t <= DOUBLE_CLICK);
                    st.last_click = (!double).then_some(now);
                    let (one, two) = (self.on_click.clone(), self.on_double_click.clone());
                    r.action = Some(Action::new(move || {
                        if let Some(f) = &one {
                            f();
                        }
                        if let Some(f) = two.as_ref().filter(|_| double) {
                            f();
                        }
                    }));
                }
            }
            PointerEvent::Leave => {}
        }
        r
    }

    fn cancel_pointer(&self, cx: &mut EventCx<'_>) {
        let st = cx.state::<VideoState>();
        st.press = None;
        st.dragging = false;
    }
}

fn picture(prim: VideoPrim) -> Element {
    let (video, moves) = (prim.video.clone(), prim.moves);
    let e = Element::new(prim, Vec::new());
    if !moves {
        return e;
    }
    // A pinch: its magnification is since its start.
    let (from, size) = (Rc::new(Cell::new(1.0f32)), Rc::new(Cell::new(Size::ZERO)));
    let (f2, s2) = (from.clone(), size.clone());
    let (v3, s3) = (video.clone(), size.clone());
    e.on_scroll_wheel(move |w| {
        let by = (-w.delta.y * 0.003).clamp(-1.0, 1.0).exp();
        let view = s3.get();
        v3.set_look(v3.picture().clamped(view).zoomed(by, w.location, view));
    })
    .gesture(
        MagnifyGesture::new()
            .on_changed(move |v| {
                let by = v.magnification / from.replace(v.magnification).max(0.01);
                let view = size.get();
                video.set_look(video.picture().clamped(view).zoomed(by, v.start_location, view));
            })
            .on_ended(move |_| f2.set(1.0)),
    )
    .on_geometry_change(move |r| s2.set(r.size))
}

/// The picture of `video` alone: play it with its own functions. A flat one keeps its proportions in the place it
/// is given; a VR one fills it. The pointer looks around and zooms.
#[allow(non_snake_case)]
pub fn VideoView(video: impl Into<Video>) -> Element {
    VideoViewWith(video, true)
}

/// A [`VideoView`]; with `moves` false, the pointer and the wheel go through it.
#[allow(non_snake_case)]
pub fn VideoViewWith(video: impl Into<Video>, moves: bool) -> Element {
    let video = video.into();
    component(move || {
        video.open();
        // Evaluated again when its size, its mode or the look change.
        let _ = (video.status(), video.mode(), video.look());
        picture(VideoPrim {
            video: video.clone(),
            fills: false,
            moves,
            on_click: None,
            on_double_click: None,
        })
    })
}

// --- The player --------------------------------------------------------------------------------------

/// Holds the player: in its place, or over the whole window.
#[derive(Clone)]
struct StagePrim {
    full: bool,
    window: Rc<Window>,
    /// The window left the full screen by itself.
    on_left: Rc<dyn Fn()>,
}

/// What the player knows of its window, and how wide it is.
#[derive(Default)]
struct Window {
    fullscreen: Cell<bool>,
    /// The player put the window in full screen: it takes it out.
    ours: Cell<bool>,
    /// A menu of the player is open.
    menu: Cell<bool>,
}

#[derive(Default)]
struct StageState {
    was_full: bool,
    left: bool,
}

fn has_open_layer(tree: &crate::tree::Tree, id: crate::tree::NodeId) -> bool {
    tree.live_children_iter(id).any(|c| {
        let n = &tree.nodes[c];
        n.prim.is_overlay() && n.rect.width() > 0.0 && n.rect.height() > 0.0 || has_open_layer(tree, c)
    })
}

impl Primitive for StagePrim {
    fn name(&self) -> &'static str {
        "videoStage"
    }

    fn create_state(&self) -> Box<dyn Any> {
        Box::<StageState>::default()
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let fullscreen = cx.env().window.fullscreen;
        self.window.fullscreen.set(fullscreen);
        let full = self.full;
        let left = cx.state_and_text::<StageState, _>(|st, _, _| {
            st.left = full && st.was_full && !fullscreen;
            st.was_full = full && fullscreen;
            st.left
        });
        if left {
            cx.request_tick();
        }
        let to = if full { cx.window_rect() } else { rect };
        for c in cx.children() {
            cx.measure(c, Proposal::exact(to.size));
            cx.place(c, to);
        }
    }

    fn tick(&self, cx: &mut EventCx<'_>) -> TickResult {
        let left = std::mem::take(&mut cx.state::<StageState>().left);
        let f = self.on_left.clone();
        TickResult {
            action: left.then(|| Action::new(move || f())),
            ..Default::default()
        }
    }

    fn paint(&self, cx: &mut PaintCx<'_>, _: Rect) {
        let layer = cx.children().first().copied();
        self.window
            .menu
            .set(layer.is_some_and(|c| has_open_layer(cx.tree, c)));
        cx.paint_children();
    }
}

/// Over everything in the window, in full screen.
#[derive(Clone, Debug, PartialEq)]
struct StageLayer {
    full: bool,
}

impl Primitive for StageLayer {
    fn name(&self) -> &'static str {
        "videoStageLayer"
    }

    fn is_overlay(&self) -> bool {
        self.full
    }

    fn clips_hits(&self) -> bool {
        true
    }
}

/// How long the controls stay after the pointer stops, in beats of the video (ten a second).
const LINGER: u64 = 25;
/// Under this width, the controls leave out the volume slider, then the times.
const WIDE: f32 = 560.0;
const NARROW: f32 = 380.0;
const SPEEDS: [(f64, &str); 7] = [
    (0.25, "0.25×"),
    (0.5, "0.5×"),
    (0.75, "0.75×"),
    (1.0, "Normal"),
    (1.25, "1.25×"),
    (1.5, "1.5×"),
    (2.0, "2×"),
];

/// `62` is `1:02`, `3723` is `1:02:03`.
fn clock(seconds: f64) -> String {
    let s = seconds.max(0.0) as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

fn icon(title: &str, symbol: &str, action: impl Fn() + 'static) -> Element {
    ButtonWith(Label(title, symbol).label_style(LabelStyle::IconOnly), action).help(title)
}

/// The choices of a VR mode, and of the speed and the subtitles.
fn options(video: &Video) -> Element {
    let v = video.clone();
    let w = video.clone();
    let speed = Picker(
        "Speed",
        Bind::new(move || v.rate(), move |r| w.set_rate(r)),
        SPEEDS,
    );
    let mut items = vec![speed];
    let names = video.subtitles();
    if !names.is_empty() {
        let (v, w) = (video.clone(), video.clone());
        let choices = std::iter::once((None, "Off".to_owned()))
            .chain(names.into_iter().enumerate().map(|(i, n)| (Some(i), n)));
        items.push(Picker(
            "Subtitles",
            Bind::new(move || v.subtitle(), move |s| w.set_subtitle(s)),
            choices,
        ));
    }
    let (v, w) = (video.clone(), video.clone());
    items.push(Toggle(
        "Loop",
        Bind::new(move || v.loops(), move |l| w.set_loops(l)),
    ));
    items.push(crate::views::Divider());
    let (v, w) = (video.clone(), video.clone());
    items.push(Picker(
        "Projection",
        Bind::new(move || v.projection(), move |p| w.set_projection(p)),
        [
            (None, "Automatic"),
            (Some(VideoProjection::Flat), "Flat"),
            (Some(VideoProjection::Vr180), "180°"),
            (Some(VideoProjection::Vr360), "360°"),
            (Some(VideoProjection::Fisheye180), "Fisheye 180°"),
            (Some(VideoProjection::Fisheye190), "Fisheye 190°"),
            (Some(VideoProjection::Fisheye200), "Fisheye 200°"),
            (Some(VideoProjection::Fisheye220), "Fisheye 220°"),
        ],
    ));
    let (v, w) = (video.clone(), video.clone());
    items.push(Picker(
        "3D Layout",
        Bind::new(move || v.stereo(), move |s| w.set_stereo(s)),
        [
            (None, "Automatic"),
            (Some(VideoStereo::Mono), "2D"),
            (Some(VideoStereo::SideBySide), "Side by Side"),
            (Some(VideoStereo::TopBottom), "Top and Bottom"),
        ],
    ));
    MenuWithIcon("Options", "gearshape", items)
        .label_style(LabelStyle::IconOnly)
        .help("Options")
}

fn controls(video: &Video, width: f32, full: bool, toggle_full: Rc<dyn Fn()>) -> Element {
    let time = video.time();
    let duration = video.duration();
    let mut row = Vec::new();
    let v = video.clone();
    row.push(if video.is_playing() {
        icon("Pause", "pause.fill", move || v.toggle())
    } else {
        icon("Play", "play.fill", move || v.toggle())
    });
    let label = |t: String| Text(t).font(Font::Caption).numeric();
    match duration {
        Some(d) => {
            if width >= NARROW {
                row.push(label(clock(time)));
            }
            let (v, w) = (video.clone(), video.clone());
            let bar = Slider(Bind::new(move || v.time(), move |t| w.seek(t)), 0.0..=d);
            row.push(bar.accessibility_label("Position"));
            if width >= NARROW {
                row.push(label(clock(d)));
            }
        }
        None => {
            row.push(label(clock(time)));
            row.push(Spacer());
        }
    }
    let v = video.clone();
    let muted = video.is_muted() || video.volume() == 0.0;
    row.push(if muted {
        icon("Unmute", "speaker.slash", move || {
            if v.volume() == 0.0 {
                v.set_volume(1.0);
            }
            v.set_muted(false)
        })
    } else {
        icon("Mute", "speaker.wave.2", move || v.set_muted(true))
    });
    if width >= WIDE {
        let (v, w) = (video.clone(), video.clone());
        let get = move || if v.is_muted() { 0.0 } else { v.volume() };
        let volume = Slider(Bind::new(get, move |x| w.set_volume(x)), 0.0..=1.0);
        row.push(volume.frame_width(80.0).accessibility_label("Volume"));
    }
    row.push(options(video));
    if video.look() != crate::VideoLook::default() {
        let v = video.clone();
        row.push(icon("Recenter", "viewfinder", move || v.recenter()));
    }
    row.push(if full {
        icon(
            "Exit Full Screen",
            "arrow.down.right.and.arrow.up.left",
            move || toggle_full(),
        )
    } else {
        icon("Full Screen", "arrow.up.left.and.arrow.down.right", move || {
            toggle_full()
        })
    });
    crate::views::stack(crate::Axis::Horizontal, Spacing::Small, row)
        .padding_hv(Spacing::Small, Spacing::Small)
        .material(Material::regular().shape(Shape::Capsule))
}

/// What a key does to the player. Space or K plays, the arrows go back, further, louder and quieter; with Shift they
/// look around; + and − zoom, 0 recenters, M mutes, F is the full screen.
fn key(video: &Video, press: &KeyPress, full: bool, toggle_full: &Rc<dyn Fn()>) -> KeyPressResult {
    let shift = press.modifiers == Modifiers::SHIFT;
    if !press.modifiers.is_empty() && !shift {
        return KeyPressResult::Ignored;
    }
    // As a drag of a tenth of the view.
    let look = |x: f32, y: f32| {
        let view = Size::new(1600.0, 900.0);
        let p = video.picture().clamped(view);
        video.set_look(p.dragged(Vector::new(x * 160.0, y * 90.0), view));
    };
    let zoom = |by: f32| {
        let view = Size::new(1600.0, 900.0);
        let p = video.picture().clamped(view);
        video.set_look(p.zoomed(by, Point::new(800.0, 450.0), view));
    };
    match press.key {
        Key::ArrowLeft if shift => look(1.0, 0.0),
        Key::ArrowRight if shift => look(-1.0, 0.0),
        Key::ArrowUp if shift => look(0.0, 1.0),
        Key::ArrowDown if shift => look(0.0, -1.0),
        Key::ArrowLeft => video.skip(-5.0),
        Key::ArrowRight => video.skip(5.0),
        Key::ArrowUp => video.set_volume(video.volume() + 0.05),
        Key::ArrowDown => video.set_volume(video.volume() - 0.05),
        Key::Character('+' | '=') => zoom(1.25),
        Key::Character('-' | '_') => zoom(0.8),
        Key::Escape if full => toggle_full(),
        // One change for a key held.
        _ if press.repeat => return KeyPressResult::Ignored,
        Key::Character(' ' | 'k' | 'K') => video.toggle(),
        Key::Character('0') => video.recenter(),
        Key::Character('m' | 'M') => video.set_muted(!video.is_muted()),
        Key::Character('f' | 'F') => toggle_full(),
        _ => return KeyPressResult::Ignored,
    }
    KeyPressResult::Handled
}

/// A player for `video`, as SwiftUI's `VideoPlayer`: its picture on black, and controls that hide while it plays.
/// It fills the place it is given, and the whole screen on a double click.
///
/// The name of the file says how a VR video is made (`Dive_180_SBS.mp4`); the options correct it.
#[allow(non_snake_case)]
pub fn VideoPlayer(video: impl Into<Video>) -> Element {
    let video = video.into();
    component(move || {
        let full = State::new(false);
        let focused = State::new(false);
        let width = State::new(0.0f32);
        // The beat of the last move of the pointer.
        let moved = State::new(0u64);
        let window = State::new_with(|| Rc::new(Window::default())).get();
        video.open();

        let toggle_full: Rc<dyn Fn()> = {
            let window = window.clone();
            Rc::new(move || {
                let on = !full.get();
                full.set(on);
                let change = if on {
                    window.ours.set(!window.fullscreen.get());
                    window.ours.get()
                } else {
                    window.ours.take() && window.fullscreen.get()
                };
                if change {
                    crate::window::perform_window_action(WindowAction::ToggleFullscreen);
                }
            })
        };

        let status = video.status();
        let ready = status == VideoStatus::Ready;
        let playing = video.is_playing();
        let _ = (video.mode(), video.look());
        let recent = video.beats() < moved.get() + LINGER;
        let shown = ready && (!playing || recent || window.menu.get());
        if shown && playing {
            // Looked at again as it plays, to hide them in time.
            let _ = video.time();
        }

        let (click, double) = (video.clone(), toggle_full.clone());
        let image = picture(VideoPrim {
            video: video.clone(),
            fills: true,
            moves: ready,
            on_click: ready.then(|| Rc::new(move || click.toggle()) as Click),
            on_double_click: ready.then(|| Rc::new(move || double()) as Click),
        });

        let mut layers = vec![image];
        match &status {
            VideoStatus::Failed(why) => {
                let again = video.clone();
                layers.push(
                    ContentUnavailableView::new("The video cannot be played", "video.slash")
                        .description(why.clone())
                        .actions(vec![crate::views::Button("Try Again", move || again.reload())])
                        .into_element(),
                );
            }
            _ if video.is_waiting() => layers.push(crate::views::ProgressView()),
            _ => {}
        }
        let mut bottom = Vec::new();
        if let Some(text) = video.subtitle_text().filter(|_| ready) {
            bottom.push(
                Text(text)
                    .font(Font::Title3)
                    .multiline_text_alignment(TextAlignment::Center)
                    .foreground(Color::rgb(1.0, 1.0, 1.0))
                    .padding_hv(Spacing::Medium, Spacing::Xs)
                    .background(Color::rgba(0.0, 0.0, 0.0, 0.6))
                    .corner_radius(crate::Radius::Small)
                    .allows_hit_testing(false),
            );
        }
        if shown {
            bottom.push(
                controls(&video, width.get(), full.get(), toggle_full.clone())
                    .frame_flex(Flex::new().max(900.0), Flex::new())
                    .transition(crate::Transition::opacity()),
            );
        }
        layers.push(
            crate::views::stack(crate::Axis::Vertical, Spacing::Medium, bottom)
                .padding(Spacing::Medium)
                .animation(crate::Animation::default(), shown)
                .wrap(crate::layout::FlexFrame {
                    width: Flex::new().max(f32::INFINITY),
                    height: Flex::new().max(f32::INFINITY),
                    alignment: Alignment2D::BOTTOM,
                }),
        );

        let beats = video.clone();
        let left = window.clone();
        let keys = video.clone();
        let content = crate::views::stack(crate::Axis::Depth, 0.0, layers)
            .on_continuous_hover(move |_| {
                if moved.get() != beats.beats() || !shown {
                    moved.set(beats.beats());
                }
            })
            .color_scheme(ColorScheme::Dark)
            .wrap(StageLayer { full: full.get() })
            .wrap(StagePrim {
                full: full.get(),
                window: window.clone(),
                on_left: Rc::new(move || {
                    left.ours.set(false);
                    full.set(false);
                }),
            });
        content
            .on_geometry_change(move |r| {
                if width.get() != r.width() {
                    width.set(r.width());
                }
            })
            .focusable()
            .focused(focused)
            .on_any_key_press(move |press| {
                // Without the focus, the keys are those of the page.
                if !focused.get() && !full.get() {
                    return KeyPressResult::Ignored;
                }
                key(&keys, &press, full.get(), &toggle_full)
            })
    })
}

// --- From data (`.vk`, C) ------------------------------------------------------------------------------

/// A video described by values: what `.vk` gives to `VideoPlayer` and `VideoView`.
#[derive(Clone, Default)]
pub struct VideoOptions {
    pub url: String,
    pub autoplay: bool,
    pub loops: bool,
    pub muted: bool,
    /// `None`: what the file says.
    pub projection: Option<VideoProjection>,
    pub stereo: Option<VideoStereo>,
    /// Both ways: the app plays and pauses, and learns that the person did.
    pub is_playing: Option<Bind<bool>>,
    /// Both ways: writing it goes there.
    pub time: Option<Bind<f64>>,
    pub volume: Option<Bind<f64>>,
    pub rate: Option<Bind<f64>>,
    /// Only written by the video.
    pub duration: Option<Bind<f64>>,
    pub on_ended: Option<Action>,
}

/// The last values that the video and the app agreed on.
#[derive(Clone, Copy, Default)]
struct Agreed {
    playing: Option<bool>,
    time: Option<f64>,
    volume: Option<f64>,
    rate: Option<f64>,
    duration: Option<f64>,
}

/// The video of a view made from `VideoOptions`, kept between its evaluations.
struct Kept {
    video: Video,
    options: VideoOptions,
    agreed: Rc<RefCell<Agreed>>,
}

fn write<T: Copy + PartialEq>(
    bind: &Option<Bind<T>>,
    agreed: &RefCell<Agreed>,
    v: T,
    at: fn(&mut Agreed) -> &mut Option<T>,
) {
    let Some(b) = bind else { return };
    if at(&mut agreed.borrow_mut()).replace(v) != Some(v) {
        (b.set)(v);
    }
}

/// `f` with the value the app gave since the last time, if it changed it.
fn read<T: Copy + PartialEq>(
    bind: &Option<Bind<T>>,
    agreed: &RefCell<Agreed>,
    at: fn(&mut Agreed) -> &mut Option<T>,
    f: impl FnOnce(T),
) {
    let Some(b) = bind else { return };
    let v = (b.get)();
    let old = at(&mut agreed.borrow_mut()).replace(v);
    if old != Some(v) {
        f(v);
    }
}

/// A `VideoPlayer` (`controls`) or a `VideoView` from values.
pub fn video_from_options(options: VideoOptions, controls: bool) -> Element {
    component(move || {
        let kept = State::new_with(|| None::<Rc<Kept>>);
        let old = kept.get();
        let fresh = old.as_ref().is_none_or(|k| k.video.url() != options.url);
        let (video, agreed) = match &old {
            Some(k) if !fresh => (k.video.clone(), k.agreed.clone()),
            _ => (Video::new(options.url.clone()), Rc::default()),
        };
        let was = old.filter(|_| !fresh).map(|k| k.options.clone());
        // What the person changed in the player stays, until the app gives another value.
        if was.as_ref().is_none_or(|o| o.loops != options.loops) {
            video.set_loops(options.loops);
        }
        if was.as_ref().is_none_or(|o| o.muted != options.muted) {
            video.set_muted(options.muted);
        }
        if was.as_ref().is_none_or(|o| o.projection != options.projection) {
            video.set_projection(options.projection);
        }
        if was.as_ref().is_none_or(|o| o.stereo != options.stereo) {
            video.set_stereo(options.stereo);
        }
        read(
            &options.volume,
            &agreed,
            |a| &mut a.volume,
            |v| video.set_volume(v),
        );
        read(&options.rate, &agreed, |a| &mut a.rate, |v| video.set_rate(v));
        read(
            &options.time,
            &agreed,
            |a| &mut a.time,
            |v| {
                if !fresh || v > 0.0 {
                    video.seek(v)
                }
            },
        );
        read(
            &options.is_playing,
            &agreed,
            |a| &mut a.playing,
            |p| {
                if p {
                    video.play()
                } else if !fresh {
                    video.pause()
                }
            },
        );
        if fresh && options.autoplay {
            video.play();
        }
        let (o, a) = (options.clone(), agreed.clone());
        video.on_change(0, move |v| {
            write(&o.is_playing, &a, v.is_playing(), |a| &mut a.playing);
            write(&o.time, &a, v.time(), |a| &mut a.time);
            write(&o.volume, &a, v.volume(), |a| &mut a.volume);
            write(&o.rate, &a, v.rate(), |a| &mut a.rate);
            if let Some(d) = v.duration() {
                write(&o.duration, &a, d, |a| &mut a.duration);
            }
        });
        video.on_ended(options.on_ended.clone());
        kept.update_quietly(|k| {
            *k = Some(Rc::new(Kept {
                video: video.clone(),
                options: options.clone(),
                agreed,
            }))
        });
        if controls {
            VideoPlayer(video)
        } else {
            VideoView(video)
        }
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn times_read_as_on_a_clock() {
        assert_eq!(super::clock(62.9), "1:02");
        assert_eq!(super::clock(3723.0), "1:02:03");
        assert_eq!(super::clock(-1.0), "0:00");
    }
}

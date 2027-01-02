//! `AVPlayer`: it reads, decodes and plays the sound. Its objects live on the main thread; a thread of each video
//! takes the new frames (`AVPlayerItemVideoOutput` is made for it), which are shown where the system decoded them.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::ffi::c_void;
use std::path::PathBuf;
use std::ptr::NonNull;
use std::rc::{Rc, Weak};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use block2::RcBlock;
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyObject, Bool, NSObject, ProtocolObject};
use objc2::{Encode, Encoding, RefEncode, class, msg_send};
use objc2_foundation::{NSDictionary, NSError, NSNumber, NSSize, NSString, NSURL};
use objc2_io_surface::IOSurfaceRef;
use objc2_metal::{MTLDevice, MTLPixelFormat, MTLStorageMode, MTLTextureDescriptor, MTLTextureUsage};
use veka_render_wgpu::gpu_views::{GpuBackend, GpuFrame, GpuRedraw};
use veka_render_wgpu::{HostFormat, HostTextureUse};
use veka_ui::{VideoEvent, VideoEvents};

use super::{LINGER, LOOK, TELL};

/// The frames kept after the last one: the GPU may still read them, and the system would write over them.
const KEPT: usize = 3;
/// `kCVPixelFormatType_32BGRA`.
const BGRA: u32 = u32::from_be_bytes(*b"BGRA");
/// What a video says is its length and what it plays are not quite the same.
const NEAR_THE_END: f64 = 0.25;

/// `CMTime`.
#[repr(C)]
#[derive(Clone, Copy)]
struct Time {
    value: i64,
    timescale: i32,
    flags: u32,
    epoch: i64,
}

// SAFETY: the layout and the encoding of `CMTime`, whose structure has no name.
unsafe impl Encode for Time {
    const ENCODING: Encoding =
        Encoding::Struct("?", &[i64::ENCODING, i32::ENCODING, u32::ENCODING, i64::ENCODING]);
}

// SAFETY: a pointer to the structure above.
unsafe impl RefEncode for Time {
    const ENCODING_REF: Encoding = Encoding::Pointer(&Self::ENCODING);
}

impl Time {
    const ZERO: Time = Time {
        value: 0,
        timescale: 1,
        flags: 1,
        epoch: 0,
    };

    fn new(seconds: f64) -> Self {
        let scale = 90_000;
        Time {
            value: (seconds * f64::from(scale)).round() as i64,
            timescale: scale,
            ..Self::ZERO
        }
    }

    /// `None`: not known, or a live stream (`kCMTimeIndefinite`).
    fn seconds(self) -> Option<f64> {
        // Valid, without infinity nor indefinite.
        (self.flags & 1 != 0 && self.flags & 0b11100 == 0 && self.timescale > 0)
            .then(|| self.value as f64 / f64::from(self.timescale))
    }
}

/// `CGAffineTransform`.
#[repr(C)]
#[derive(Clone, Copy)]
struct Transform([f64; 6]);

// SAFETY: the layout and the encoding of `CGAffineTransform`: six `CGFloat`.
unsafe impl Encode for Transform {
    const ENCODING: Encoding = Encoding::Struct(
        "CGAffineTransform",
        &[
            f64::ENCODING,
            f64::ENCODING,
            f64::ENCODING,
            f64::ENCODING,
            f64::ENCODING,
            f64::ENCODING,
        ],
    );
}

/// What a `CVPixelBufferRef` points to.
#[repr(C)]
struct CvBuffer([u8; 0]);

// SAFETY: the encoding of a `CVPixelBufferRef`.
unsafe impl RefEncode for CvBuffer {
    const ENCODING_REF: Encoding = Encoding::Pointer(&Encoding::Struct("__CVBuffer", &[]));
}

#[link(name = "AVFoundation", kind = "framework")]
unsafe extern "C" {
    static AVVideoColorPropertiesKey: &'static NSString;
    static AVVideoColorPrimariesKey: &'static NSString;
    static AVVideoColorPrimaries_ITU_R_709_2: &'static NSString;
    static AVVideoTransferFunctionKey: &'static NSString;
    static AVVideoTransferFunction_ITU_R_709_2: &'static NSString;
    static AVVideoYCbCrMatrixKey: &'static NSString;
    static AVVideoYCbCrMatrix_ITU_R_709_2: &'static NSString;
    static AVMediaTypeVideo: &'static NSString;
}
#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(object: *const c_void);
}
#[link(name = "CoreVideo", kind = "framework")]
unsafe extern "C" {
    static kCVPixelBufferPixelFormatTypeKey: &'static NSString;
    static kCVPixelBufferMetalCompatibilityKey: &'static NSString;
    static kCVPixelBufferIOSurfacePropertiesKey: &'static NSString;
    fn CVPixelBufferGetIOSurface(buffer: *const c_void) -> *const IOSurfaceRef;
    fn CVPixelBufferGetWidth(buffer: *const c_void) -> usize;
    fn CVPixelBufferGetHeight(buffer: *const c_void) -> usize;
}
#[link(name = "QuartzCore", kind = "framework")]
unsafe extern "C" {
    safe fn CACurrentMediaTime() -> f64;
}

/// A frame of the system (a `CVPixelBuffer`), kept.
struct Pixels(NonNull<c_void>);

// SAFETY: a pixel buffer can be read and released from any thread.
unsafe impl Send for Pixels {}

impl Drop for Pixels {
    fn drop(&mut self) {
        // SAFETY: the reference that `copyPixelBuffer…` gave, given back once.
        unsafe { CFRelease(self.0.as_ptr()) };
    }
}

/// The last frame taken, until the view asks for it.
#[derive(Default)]
struct Latest {
    new: Option<Pixels>,
    /// The quarters of a turn to the right that the frames need, as a phone films.
    quarters: u32,
}

/// The frame on screen, on the device of the window.
#[derive(Default)]
struct Shown {
    texture: Option<(wgpu::Device, wgpu::Texture)>,
    kept: VecDeque<Pixels>,
}

#[derive(Clone, Default)]
pub(super) struct Frames {
    latest: Arc<Mutex<Latest>>,
    shown: Rc<RefCell<Shown>>,
}

impl Frames {
    pub fn last(&self, view: &GpuFrame) -> Result<Option<super::Ready>, String> {
        if view.native.backend != GpuBackend::Metal {
            return Err("Videos need Metal.".into());
        }
        let (new, quarters) = {
            let mut l = self.latest.lock().unwrap_or_else(PoisonError::into_inner);
            (l.new.take(), l.quarters)
        };
        let mut shown = self.shown.borrow_mut();
        if let Some(p) = new {
            shown.kept.push_back(p);
            while shown.kept.len() > KEPT {
                shown.kept.pop_front();
            }
            shown.texture = None;
        }
        let moved = shown.texture.as_ref().is_some_and(|(d, _)| *d != view.gpu.device);
        if (shown.texture.is_none() || moved)
            && let Some(p) = shown.kept.back()
        {
            let t = texture(view, p).ok_or("The window cannot show the video.")?;
            shown.texture = Some((view.gpu.device.clone(), t));
        }
        Ok(shown.texture.as_ref().map(|(_, t)| (t.clone(), quarters)))
    }
}

/// The memory of `pixels` as a texture of the window.
fn texture(view: &GpuFrame, pixels: &Pixels) -> Option<wgpu::Texture> {
    // SAFETY: a live pixel buffer, whose surface lives as long; the device of the window, borrowed for the call; a
    // texture of this size and format, which keeps the surface.
    unsafe {
        let surface = CVPixelBufferGetIOSurface(pixels.0.as_ptr()).as_ref()?;
        let (w, h) = (
            CVPixelBufferGetWidth(pixels.0.as_ptr()),
            CVPixelBufferGetHeight(pixels.0.as_ptr()),
        );
        let device: Retained<ProtocolObject<dyn MTLDevice>> = Retained::retain(view.native.device.cast())?;
        let d = MTLTextureDescriptor::texture2DDescriptorWithPixelFormat_width_height_mipmapped(
            MTLPixelFormat::BGRA8Unorm,
            w,
            h,
            false,
        );
        d.setUsage(MTLTextureUsage::ShaderRead);
        d.setStorageMode(MTLStorageMode::Shared);
        let t = device.newTextureWithDescriptor_iosurface_plane(&d, surface, 0)?;
        view.gpu
            .texture_from_native(
                Retained::as_ptr(&t).cast::<c_void>() as usize as u64,
                w as u32,
                h as u32,
                HostFormat::Bgra8Unorm,
                HostTextureUse::Sampled,
            )
            .ok()
    }
}

/// What the thread of a video is told.
struct Worker {
    stop: AtomicBool,
    playing: AtomicBool,
    /// It opens or seeks: the main thread has news to look for.
    busy: AtomicBool,
    /// A change: it looks for frames a little longer.
    changed: AtomicBool,
}

/// The output of the frames.
struct Output(Retained<NSObject>);

// SAFETY: `AVPlayerItemVideoOutput` is made to be asked for frames from another thread than the player's.
unsafe impl Send for Output {}

fn watch(key: u64, output: &Output, worker: &Worker, latest: &Mutex<Latest>, redraw: GpuRedraw) {
    let (mut until, mut told) = (Instant::now() + LINGER, Instant::now());
    while !worker.stop.load(Ordering::Acquire) {
        if worker.changed.swap(false, Ordering::AcqRel) {
            until = Instant::now() + LINGER;
        }
        let busy = worker.busy.load(Ordering::Acquire);
        if !busy && !worker.playing.load(Ordering::Acquire) && Instant::now() > until {
            // Nothing moves: until `wake`.
            std::thread::park();
            continue;
        }
        if let Some(p) = objc2::rc::autoreleasepool(|_| take(output)) {
            latest.lock().unwrap_or_else(PoisonError::into_inner).new = Some(p);
            redraw.request();
        }
        if told.elapsed() >= TELL {
            told = Instant::now();
            veka_ui::run_on_main_thread(move || with(key, |p| p.look()));
        }
        std::thread::sleep(LOOK);
    }
}

/// The frame to show now, if it was not taken yet.
fn take(output: &Output) -> Option<Pixels> {
    let none: *mut Time = std::ptr::null_mut();
    // SAFETY: the documented methods of `AVPlayerItemVideoOutput`; the last one gives a reference to release.
    unsafe {
        let at: Time = msg_send![&*output.0, itemTimeForHostTime: CACurrentMediaTime()];
        at.seconds()?;
        let new: bool = msg_send![&*output.0, hasNewPixelBufferForItemTime: at];
        if !new {
            return None;
        }
        let p: *mut CvBuffer =
            msg_send![&*output.0, copyPixelBufferForItemTime: at, itemTimeForDisplay: none];
        NonNull::new(p.cast()).map(Pixels)
    }
}

thread_local! {
    /// The players of the main thread, for what comes from others.
    static PLAYERS: RefCell<HashMap<u64, Weak<Inner>>> = RefCell::new(HashMap::new());
}

fn with(key: u64, f: impl FnOnce(&Inner)) {
    if let Some(p) = PLAYERS.with(|p| p.borrow().get(&key).and_then(Weak::upgrade)) {
        f(&p);
    }
}

struct Inner {
    key: u64,
    player: Retained<NSObject>,
    item: Retained<NSObject>,
    events: VideoEvents,
    latest: Arc<Mutex<Latest>>,
    worker: Arc<Worker>,
    thread: std::thread::Thread,
    ready: Cell<bool>,
    playing: Cell<bool>,
    waiting: Cell<bool>,
    rate: Cell<f64>,
    /// The next seek, and the one under way: only the last one asked counts.
    next: Cell<Option<(f64, u64)>>,
    under_way: Cell<Option<u64>>,
}

pub(super) struct Player(Option<Rc<Inner>>);

impl Player {
    pub fn open(
        url: &str,
        local: Option<PathBuf>,
        frames: Frames,
        redraw: GpuRedraw,
        events: VideoEvents,
    ) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let url = match &local {
            Some(p) => {
                // A path from the folder of the app is not one for the system.
                let p = std::path::absolute(p).unwrap_or_else(|_| p.clone());
                Some(NSURL::fileURLWithPath(&NSString::from_str(&p.to_string_lossy())))
            }
            None => NSURL::URLWithString(&NSString::from_str(url)),
        };
        let Some(url) = url else {
            events.send(VideoEvent::Failed(
                "The address of the video is not valid.".into(),
            ));
            return Self(None);
        };
        // SAFETY: the documented methods of AVFoundation, on the main thread.
        let (player, item, output) = unsafe {
            let item: Retained<NSObject> = msg_send![class!(AVPlayerItem), playerItemWithURL: &*url];
            let output: Allocated<NSObject> = msg_send![class!(AVPlayerItemVideoOutput), alloc];
            let output: Retained<NSObject> = msg_send![output, initWithOutputSettings: &*settings()];
            let () = msg_send![&*item, addOutput: &*output];
            let player: Retained<NSObject> = msg_send![class!(AVPlayer), playerWithPlayerItem: &*item];
            (player, item, output)
        };
        let key = NEXT.fetch_add(1, Ordering::Relaxed);
        let worker = Arc::new(Worker {
            stop: AtomicBool::new(false),
            playing: AtomicBool::new(false),
            busy: AtomicBool::new(true),
            changed: AtomicBool::new(false),
        });
        let (output, told, latest) = (Output(output), worker.clone(), frames.latest.clone());
        let started = std::thread::Builder::new()
            .name("veka-video".into())
            .spawn(move || watch(key, &output, &told, &latest, redraw));
        let Ok(thread) = started else {
            events.send(VideoEvent::Failed("The system is out of resources.".into()));
            return Self(None);
        };
        let inner = Rc::new(Inner {
            key,
            player,
            item,
            events,
            latest: frames.latest,
            worker,
            thread: thread.thread().clone(),
            ready: Cell::new(false),
            playing: Cell::new(false),
            waiting: Cell::new(false),
            rate: Cell::new(1.0),
            next: Cell::new(None),
            under_way: Cell::new(None),
        });
        PLAYERS.with(|p| p.borrow_mut().insert(key, Rc::downgrade(&inner)));
        Self(Some(inner))
    }

    fn with(&self, f: impl FnOnce(&Inner)) {
        if let Some(p) = &self.0 {
            f(p);
            p.wake();
        }
    }

    pub fn play(&self) {
        self.with(|p| {
            p.playing.set(true);
            p.worker.playing.store(true, Ordering::Release);
            p.run();
        });
    }

    pub fn pause(&self) {
        self.with(|p| {
            p.playing.set(false);
            p.worker.playing.store(false, Ordering::Release);
            p.waiting.set(false);
            // SAFETY: a method of `AVPlayer`, on the main thread.
            let () = unsafe { msg_send![&*p.player, pause] };
        });
    }

    pub fn seek(&self, seconds: f64, id: u64) {
        self.with(|p| {
            p.next.set(Some((seconds, id)));
            p.start_seek();
        });
    }

    pub fn set_rate(&self, rate: f64) {
        self.with(|p| {
            p.rate.set(rate);
            if p.playing.get() {
                p.run();
            }
        });
    }

    pub fn set_volume(&self, volume: f64) {
        self.with(|p| {
            // SAFETY: a method of `AVPlayer`, on the main thread.
            let () = unsafe { msg_send![&*p.player, setVolume: volume as f32] };
        });
    }
}

/// Frames in the colors of an ordinary screen, whatever those of the video, that Metal reads where they are.
fn settings() -> Retained<NSDictionary<NSString, AnyObject>> {
    // SAFETY: the constants of AVFoundation and Core Video.
    unsafe {
        let colors = NSDictionary::<NSString, NSString>::from_slices(
            &[
                AVVideoColorPrimariesKey,
                AVVideoTransferFunctionKey,
                AVVideoYCbCrMatrixKey,
            ],
            &[
                AVVideoColorPrimaries_ITU_R_709_2,
                AVVideoTransferFunction_ITU_R_709_2,
                AVVideoYCbCrMatrix_ITU_R_709_2,
            ],
        );
        let surface = NSDictionary::<NSString, AnyObject>::new();
        let (format, yes) = (NSNumber::new_u32(BGRA), NSNumber::new_bool(true));
        NSDictionary::from_slices(
            &[
                AVVideoColorPropertiesKey,
                kCVPixelBufferPixelFormatTypeKey,
                kCVPixelBufferMetalCompatibilityKey,
                kCVPixelBufferIOSurfacePropertiesKey,
            ],
            &[
                colors.as_ref() as &AnyObject,
                format.as_ref() as &AnyObject,
                yes.as_ref() as &AnyObject,
                surface.as_ref() as &AnyObject,
            ],
        )
    }
}

impl Inner {
    fn wake(&self) {
        self.worker.changed.store(true, Ordering::Release);
        self.thread.unpark();
    }

    fn run(&self) {
        // SAFETY: a method of `AVPlayer`, on the main thread: it plays at this speed.
        let () = unsafe { msg_send![&*self.player, setRate: self.rate.get() as f32] };
    }

    fn time(&self) -> Option<f64> {
        // SAFETY: a property of `AVPlayer`.
        let t: Time = unsafe { msg_send![&*self.player, currentTime] };
        t.seconds()
    }

    fn duration(&self) -> Option<f64> {
        // SAFETY: a property of `AVPlayerItem`.
        let t: Time = unsafe { msg_send![&*self.item, duration] };
        t.seconds()
    }

    /// Starts the last seek asked. Not before the video is ready: the system would refuse it.
    fn start_seek(&self) {
        if !self.ready.get() || self.under_way.get().is_some() {
            return;
        }
        let Some((seconds, id)) = self.next.take() else {
            return;
        };
        self.under_way.set(Some(id));
        self.worker.busy.store(true, Ordering::Release);
        let key = self.key;
        let done = RcBlock::new(move |_: Bool| {
            veka_ui::run_on_main_thread(move || with(key, |p| p.seeked(id)));
        });
        // SAFETY: a method of `AVPlayer`, with its arguments; the system copies the block.
        unsafe {
            let () = msg_send![
                &*self.player,
                seekToTime: Time::new(seconds),
                toleranceBefore: Time::ZERO,
                toleranceAfter: Time::ZERO,
                completionHandler: &*done
            ];
        }
    }

    fn seeked(&self, id: u64) {
        if self.under_way.get() != Some(id) {
            return;
        }
        self.under_way.set(None);
        self.worker.busy.store(false, Ordering::Release);
        self.events.send(VideoEvent::Seeked(id));
        self.start_seek();
        self.wake();
    }

    /// Looks at where the player is: a few times a second while something happens.
    fn look(&self) {
        // SAFETY: the documented properties of AVFoundation, on the main thread.
        let (status, state): (isize, isize) = unsafe {
            (
                msg_send![&*self.item, status],
                msg_send![&*self.player, timeControlStatus],
            )
        };
        // `AVPlayerItemStatusFailed`.
        if status == 2 {
            self.worker.busy.store(false, Ordering::Release);
            self.events.send(VideoEvent::Failed(self.why_it_failed()));
            return;
        }
        // `AVPlayerItemStatusReadyToPlay`.
        if status == 1 && !self.ready.replace(true) {
            self.worker.busy.store(false, Ordering::Release);
            self.events.send(self.describe());
            self.start_seek();
            self.wake();
        }
        if !self.ready.get() || !self.playing.get() {
            return;
        }
        // `AVPlayerTimeControlStatusWaitingToPlayAtSpecifiedRate`.
        let waiting = state == 1;
        if self.waiting.replace(waiting) != waiting {
            self.events.send(VideoEvent::Waiting(waiting));
        }
        if self.under_way.get().is_some() || self.next.get().is_some() {
            return;
        }
        let Some(time) = self.time() else {
            return;
        };
        // `AVPlayerTimeControlStatusPaused`: it stopped by itself.
        if state == 0 && self.duration().is_some_and(|d| time >= d - NEAR_THE_END) {
            self.playing.set(false);
            self.worker.playing.store(false, Ordering::Release);
            self.events.send(VideoEvent::Ended);
        } else {
            self.events.send(VideoEvent::Time(time));
        }
    }

    /// The size of the picture as it is shown, and its length. Notes how the frames are turned.
    fn describe(&self) -> VideoEvent {
        // SAFETY: the documented properties of AVFoundation, on the main thread.
        let size: NSSize = unsafe { msg_send![&*self.item, presentationSize] };
        // SAFETY: as above; the tracks are loaded once the item is ready.
        let turn: Option<Transform> = unsafe {
            let asset: Retained<NSObject> = msg_send![&*self.item, asset];
            let tracks: Retained<NSObject> = msg_send![&*asset, tracksWithMediaType: AVMediaTypeVideo];
            let track: Option<Retained<NSObject>> = msg_send![&*tracks, firstObject];
            track.map(|t| msg_send![&*t, preferredTransform])
        };
        if let Some(Transform([a, b, ..])) = turn {
            let quarters = (b.atan2(a) / std::f64::consts::FRAC_PI_2).round().rem_euclid(4.0) as u32;
            self.latest
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .quarters = quarters;
        }
        VideoEvent::Ready {
            width: size.width.max(0.0).round() as u32,
            height: size.height.max(0.0).round() as u32,
            duration: self.duration(),
        }
    }

    fn why_it_failed(&self) -> String {
        // SAFETY: a property of `AVPlayerItem`.
        let error: Option<Retained<NSError>> = unsafe { msg_send![&*self.item, error] };
        error.map_or_else(
            || "The video cannot be played.".into(),
            |e| {
                let why = e.localizedFailureReason();
                let mut text = e.localizedDescription().to_string();
                if let Some(why) = why {
                    text.push(' ');
                    text.push_str(&why.to_string());
                }
                text
            },
        )
    }
}

impl Drop for Inner {
    fn drop(&mut self) {
        self.worker.stop.store(true, Ordering::Release);
        self.thread.unpark();
        let none: Option<&NSObject> = None;
        // SAFETY: methods of `AVPlayer`, on the main thread: it plays and loads no more.
        unsafe {
            let () = msg_send![&*self.player, pause];
            let () = msg_send![&*self.player, replaceCurrentItemWithPlayerItem: none];
        }
        let _ = PLAYERS.try_with(|p| p.borrow_mut().remove(&self.key));
    }
}

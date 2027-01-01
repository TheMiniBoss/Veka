//! ScreenCaptureKit, found when it is first needed: it came with macOS 12.3, and Veka runs on macOS 11.

use std::ffi::{CStr, c_void};
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use block2::RcBlock;
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, AnyObject, AnyProtocol, NSObject};
use objc2::{AnyThread, ClassType, DefinedClass, Encode, Encoding, RefEncode, define_class, msg_send};
use objc2_foundation::{NSArray, NSError};
use objc2_io_surface::IOSurfaceRef;
use objc2_metal::{
    MTLBlitCommandEncoder, MTLCommandBuffer, MTLCommandEncoder, MTLCommandQueue,
    MTLCreateSystemDefaultDevice, MTLDevice, MTLPixelFormat, MTLStorageMode, MTLTexture,
    MTLTextureDescriptor, MTLTextureUsage,
};
use raw_window_handle::RawWindowHandle;
use veka_render_wgpu::HostFormat;
use veka_render_wgpu::live::LiveImage;

use super::{Seen, Shared, refused};

/// Filled in turn: the one on screen is never written.
const TEXTURES: usize = 3;
/// `SCStreamErrorUserDeclined`.
const USER_DECLINED: isize = -3801;
/// `SCStreamErrorUserStopped`.
const USER_STOPPED: isize = -3817;
/// Between two tries while the system gives nothing to capture, as when the screen sleeps.
const AGAIN: Duration = Duration::from_secs(2);
/// How many times a window that just opened is looked for, every 100 ms, before that.
const TRIES: u32 = 20;
/// `kCVPixelFormatType_32BGRA`.
const BGRA: u32 = u32::from_be_bytes(*b"BGRA");
const READ_ONLY: u32 = 1;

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

/// What a `CFStringRef` points to.
#[repr(C)]
struct CfString([u8; 0]);

// SAFETY: the encoding of a `CFStringRef`.
unsafe impl RefEncode for CfString {
    const ENCODING_REF: Encoding = Encoding::Pointer(&Encoding::Struct("__CFString", &[]));
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    static kCGColorSpaceSRGB: *const CfString;
    safe fn CGPreflightScreenCaptureAccess() -> bool;
    safe fn CGRequestScreenCaptureAccess() -> bool;
}
#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRetain(object: *const c_void) -> *const c_void;
    fn CFRelease(object: *const c_void);
}
#[link(name = "CoreMedia", kind = "framework")]
unsafe extern "C" {
    fn CMSampleBufferGetImageBuffer(sample: *const c_void) -> *const c_void;
}
#[link(name = "CoreVideo", kind = "framework")]
unsafe extern "C" {
    fn CVPixelBufferGetIOSurface(buffer: *const c_void) -> *const IOSurfaceRef;
}
#[link(name = "IOSurface", kind = "framework")]
unsafe extern "C" {
    fn IOSurfaceLock(surface: *const IOSurfaceRef, options: u32, seed: *mut u32) -> i32;
    fn IOSurfaceUnlock(surface: *const IOSurfaceRef, options: u32, seed: *mut u32) -> i32;
    fn IOSurfaceGetBaseAddress(surface: *const IOSurfaceRef) -> *const u8;
    fn IOSurfaceGetBytesPerRow(surface: *const IOSurfaceRef) -> usize;
    fn IOSurfaceGetWidth(surface: *const IOSurfaceRef) -> usize;
    fn IOSurfaceGetHeight(surface: *const IOSurfaceRef) -> usize;
}
unsafe extern "C" {
    fn dlopen(path: *const std::ffi::c_char, mode: i32) -> *mut c_void;
    fn dispatch_queue_create(label: *const std::ffi::c_char, attributes: *const c_void) -> *mut NSObject;
}

/// A frame of the system (a `CVPixelBuffer`), kept.
struct Frame(NonNull<c_void>);

// SAFETY: a pixel buffer can be read and released from any thread.
unsafe impl Send for Frame {}

impl Frame {
    /// # Safety
    ///
    /// `buffer` is a `CVPixelBuffer`, or NULL.
    unsafe fn keep(buffer: *const c_void) -> Option<Self> {
        let buffer = NonNull::new(buffer.cast_mut())?;
        // SAFETY: contract of the function.
        unsafe { CFRetain(buffer.as_ptr()) };
        Some(Self(buffer))
    }

    fn surface(&self) -> Option<&IOSurfaceRef> {
        // SAFETY: the surface lives as long as its pixel buffer, kept.
        unsafe { CVPixelBufferGetIOSurface(self.0.as_ptr()).as_ref() }
    }
}

impl Drop for Frame {
    fn drop(&mut self) {
        // SAFETY: the reference `keep` took, given back once.
        unsafe { CFRelease(self.0.as_ptr()) };
    }
}

type Texture = Retained<objc2::runtime::ProtocolObject<dyn MTLTexture>>;

/// The textures of the live image, filled from the frames of the system.
struct Frames {
    device: Retained<objc2::runtime::ProtocolObject<dyn MTLDevice>>,
    queue: Retained<objc2::runtime::ProtocolObject<dyn MTLCommandQueue>>,
    textures: Vec<Texture>,
    live: LiveImage,
    size: (u32, u32),
    seen: Seen,
    last: Option<Frame>,
    next: usize,
    shown: bool,
}

// SAFETY: the objects of Metal held here can be used from any thread, one at a time.
unsafe impl Send for Frames {}

fn descriptor(size: (u32, u32), storage: MTLStorageMode) -> Retained<MTLTextureDescriptor> {
    // SAFETY: a size that is not zero.
    let d = unsafe {
        MTLTextureDescriptor::texture2DDescriptorWithPixelFormat_width_height_mipmapped(
            MTLPixelFormat::BGRA8Unorm,
            size.0 as usize,
            size.1 as usize,
            false,
        )
    };
    d.setUsage(MTLTextureUsage::ShaderRead);
    d.setStorageMode(storage);
    d
}

impl Frames {
    fn new(size: (u32, u32)) -> Option<Self> {
        let device = MTLCreateSystemDefaultDevice()?;
        let queue = device.newCommandQueue()?;
        let d = descriptor(size, MTLStorageMode::Private);
        let textures: Vec<Texture> = (0..TEXTURES)
            .filter_map(|_| device.newTextureWithDescriptor(&d))
            .collect();
        let native: Vec<u64> = textures
            .iter()
            .map(|t| Retained::as_ptr(t).cast::<c_void>() as usize as u64)
            .collect();
        // SAFETY: textures of the default device, of this size and format, that a shader can read.
        let live = unsafe { LiveImage::from_native(&native, size.0, size.1, HostFormat::Bgra8Unorm) };
        Some(Self {
            live: live.map_err(|e| refused(&e.to_string())).ok()?,
            device,
            queue,
            textures,
            size,
            seen: Seen::default(),
            last: None,
            next: 0,
            shown: false,
        })
    }

    /// Shows `new`, or the last frame again once a window moved, if that changes what is behind a window.
    fn show(&mut self, new: Option<Frame>, shared: &Shared) {
        let (regions, moved) = {
            let mut state = shared.lock();
            if state.stop {
                return;
            }
            (state.regions.clone(), std::mem::take(&mut state.moved))
        };
        if new.is_some() {
            self.last = new;
        }
        let Some(surface) = self.last.as_ref().and_then(Frame::surface) else {
            // The windows are where they are at the first frame.
            return;
        };
        // SAFETY: a live surface; its rows are read while it is locked, inside its size.
        let changed = unsafe {
            if (IOSurfaceGetWidth(surface), IOSurfaceGetHeight(surface))
                != (self.size.0 as usize, self.size.1 as usize)
                || IOSurfaceLock(surface, READ_ONLY, std::ptr::null_mut()) != 0
            {
                return;
            }
            let (data, pitch) = (IOSurfaceGetBaseAddress(surface), IOSurfaceGetBytesPerRow(surface));
            let changed = self.seen.changed(regions.iter().flat_map(|r| {
                let (x, len) = (r[0] as usize * 4, (r[2] - r[0]) as usize * 4);
                (r[1] as usize..r[3] as usize)
                    .map(move |y| std::slice::from_raw_parts(data.add(y * pitch + x), len))
            }));
            IOSurfaceUnlock(surface, READ_ONLY, std::ptr::null_mut());
            changed
        };
        if (changed || moved || !self.shown) && self.copy(surface).is_some() {
            self.live.show(self.next);
            self.next = (self.next + 1) % TEXTURES;
            if !self.shown {
                self.shown = true;
                shared.ready(self.live.image());
            }
        }
    }

    /// The stream ended: the next one shows its first frame, even if it is the same picture.
    fn forget(&mut self) {
        self.last = None;
        self.shown = false;
    }

    /// Copies the surface in the next texture, and waits for it.
    fn copy(&self, surface: &IOSurfaceRef) -> Option<()> {
        let d = descriptor(self.size, MTLStorageMode::Shared);
        let from = self
            .device
            .newTextureWithDescriptor_iosurface_plane(&d, surface, 0)?;
        let commands = self.queue.commandBuffer()?;
        let blit = commands.blitCommandEncoder()?;
        // SAFETY: two textures of the same size and format.
        unsafe { blit.copyFromTexture_toTexture(&from, &self.textures[self.next]) };
        blit.endEncoding();
        commands.commit();
        commands.waitUntilCompleted();
        Some(())
    }
}

/// An object of ScreenCaptureKit.
struct Kept(Retained<NSObject>);

// SAFETY: a stream is started, changed and stopped from any thread.
unsafe impl Send for Kept {}

struct Inner {
    screen: u32,
    size: (u32, u32),
    shared: Arc<Shared>,
    frames: Mutex<Frames>,
    stream: Mutex<Option<Kept>>,
    /// The numbers of the windows left out.
    windows: Mutex<Vec<u32>>,
    /// A thread will try again.
    waiting: AtomicBool,
    /// The user stopped or refused it: it starts again only once a window asks anew (hidden then shown).
    ended_by_user: AtomicBool,
}

fn locked<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

define_class!(
    // SAFETY: NSObject has no subclassing requirement, and this class has no `Drop`.
    #[unsafe(super(NSObject))]
    #[name = "VekaCaptureOutput"]
    #[ivars = Arc<Inner>]
    struct Output;

    impl Output {
        #[unsafe(method(stream:didOutputSampleBuffer:ofType:))]
        fn output(&self, _stream: &AnyObject, sample: *const c_void, kind: isize) {
            // `SCStreamOutputTypeScreen`. Without pixels: the screen did not change.
            if kind != 0 || sample.is_null() {
                return;
            }
            let inner = self.ivars();
            // SAFETY: a sample of the system, alive during the call.
            if let Some(frame) = unsafe { Frame::keep(CMSampleBufferGetImageBuffer(sample)) } {
                locked(&inner.frames).show(Some(frame), &inner.shared);
            }
        }

        #[unsafe(method(stream:didStopWithError:))]
        fn stopped(&self, _stream: &AnyObject, error: &NSError) {
            ended(self.ivars(), error);
        }
    }
);

impl Output {
    fn new(inner: Arc<Inner>) -> Retained<Self> {
        let this = Self::alloc().set_ivars(inner);
        // SAFETY: `init` of NSObject.
        unsafe { msg_send![super(this), init] }
    }
}

fn class(name: &CStr) -> Option<&'static AnyClass> {
    AnyClass::get(name)
}

/// Loads ScreenCaptureKit, where the system has it.
fn load() -> bool {
    const LAZY: i32 = 1;
    let path = c"/System/Library/Frameworks/ScreenCaptureKit.framework/ScreenCaptureKit";
    // SAFETY: a framework of the system, which stays loaded.
    if unsafe { dlopen(path.as_ptr(), LAZY) }.is_null() || class(c"SCStream").is_none() {
        return false;
    }
    for name in [c"SCStreamOutput", c"SCStreamDelegate"] {
        if let Some(p) = AnyProtocol::get(name) {
            // SAFETY: the class answers the methods of these protocols that it needs (all are optional).
            unsafe {
                objc2::ffi::class_addProtocol(std::ptr::from_ref(Output::class()).cast_mut(), p);
            }
        }
    }
    true
}

/// The stream stopped, or did not start.
fn ended(inner: &Arc<Inner>, error: &NSError) {
    *locked(&inner.stream) = None;
    // An old picture would show a desktop that is no longer there.
    locked(&inner.frames).forget();
    inner.shared.gone();
    // The user stopped it from the menu bar: it stays so. Else (the screen sleeps), again.
    if [USER_DECLINED, USER_STOPPED].contains(&error.code()) {
        inner.ended_by_user.store(true, Ordering::Release);
    } else {
        again(inner);
    }
}

/// Asks once more in a while, until the capture is no longer wanted.
fn again(inner: &Arc<Inner>) {
    if inner.waiting.swap(true, Ordering::AcqRel) {
        return;
    }
    let waiting = inner.clone();
    let thread = std::thread::Builder::new().name("veka-capture".into());
    let started = thread.spawn(move || {
        std::thread::sleep(AGAIN);
        waiting.waiting.store(false, Ordering::Release);
        refresh(&waiting, TRIES);
    });
    if started.is_err() {
        inner.waiting.store(false, Ordering::Release);
    }
}

/// Asks the system for the screens and the windows, then starts the stream or changes what it leaves out.
fn refresh(inner: &Arc<Inner>, tries: u32) {
    if inner.shared.lock().stop || inner.ended_by_user.load(Ordering::Acquire) {
        return;
    }
    let Some(shareable) = class(c"SCShareableContent") else {
        return;
    };
    let inner = inner.clone();
    let found = RcBlock::new(move |content: *mut NSObject, error: *mut NSError| {
        // SAFETY: the objects of the system, alive during the call, or NULL.
        unsafe {
            let Some(content) = content.as_ref() else {
                if let Some(e) = error.as_ref() {
                    refused(&e.localizedDescription().to_string());
                    if e.code() == USER_DECLINED {
                        return;
                    }
                }
                again(&inner);
                return;
            };
            if set(&inner, content) {
                return;
            }
            if tries < TRIES {
                std::thread::sleep(Duration::from_millis(100));
                refresh(&inner, tries + 1);
            } else {
                again(&inner);
            }
        }
    });
    // SAFETY: a method of the class, with its arguments; the system copies the block.
    unsafe {
        let () = msg_send![
            shareable,
            getShareableContentExcludingDesktopWindows: false,
            onScreenWindowsOnly: false,
            completionHandler: &*found
        ];
    }
}

/// False when `content` has not the screen (it sleeps: the list is empty), or not yet a window to leave out.
///
/// # Safety
///
/// `content` is an `SCShareableContent`.
unsafe fn set(inner: &Arc<Inner>, content: &NSObject) -> bool {
    let wanted = locked(&inner.windows).clone();
    // SAFETY: the documented properties and methods of ScreenCaptureKit.
    unsafe {
        let displays: Retained<NSArray<NSObject>> = msg_send![content, displays];
        let Some(display) = displays.iter().find(|d| {
            let id: u32 = msg_send![&**d, displayID];
            id == inner.screen
        }) else {
            return false;
        };
        let windows: Retained<NSArray<NSObject>> = msg_send![content, windows];
        let out: Vec<Retained<NSObject>> = windows
            .iter()
            .filter(|w| {
                let id: u32 = msg_send![&**w, windowID];
                wanted.contains(&id)
            })
            .collect();
        if out.len() < wanted.len() {
            return false;
        }
        let out = NSArray::from_retained_slice(&out);
        let Some(filters) = class(c"SCContentFilter") else {
            return true;
        };
        let filter: Allocated<NSObject> = msg_send![filters, alloc];
        let filter: Retained<NSObject> =
            msg_send![filter, initWithDisplay: &*display, excludingWindows: &*out];

        let mut stream = locked(&inner.stream);
        if inner.shared.lock().stop {
            return true;
        }
        if let Some(s) = &*stream {
            let none: Option<&block2::Block<dyn Fn(*mut NSError)>> = None;
            let () = msg_send![&*s.0, updateContentFilter: &*filter, completionHandler: none];
            return true;
        }
        let (Some(configurations), Some(streams)) = (class(c"SCStreamConfiguration"), class(c"SCStream"))
        else {
            return true;
        };
        let c: Retained<NSObject> = msg_send![configurations, new];
        let () = msg_send![&*c, setWidth: inner.size.0 as usize];
        let () = msg_send![&*c, setHeight: inner.size.1 as usize];
        let () = msg_send![&*c, setPixelFormat: BGRA];
        let () = msg_send![&*c, setShowsCursor: false];
        // One is kept, to show it again when a window moves.
        let () = msg_send![&*c, setQueueDepth: 5isize];
        let () = msg_send![&*c, setColorSpaceName: kCGColorSpaceSRGB];
        let sixtieth = Time {
            value: 1,
            timescale: 60,
            flags: 1,
            epoch: 0,
        };
        let () = msg_send![&*c, setMinimumFrameInterval: sixtieth];
        let output = Output::new(inner.clone());
        let s: Allocated<NSObject> = msg_send![streams, alloc];
        let s: Retained<NSObject> =
            msg_send![s, initWithFilter: &*filter, configuration: &*c, delegate: &*output];
        let queue = dispatch_queue_create(c"veka-capture".as_ptr(), std::ptr::null());
        let mut error: *mut NSError = std::ptr::null_mut();
        let added: bool = msg_send![
            &*s,
            addStreamOutput: &*output,
            type: 0isize,
            sampleHandlerQueue: queue,
            error: &mut error
        ];
        if !added {
            refused("the system refused the output of the capture");
            return true;
        }
        let this = inner.clone();
        let started = RcBlock::new(move |error: *mut NSError| {
            // SAFETY: an error of the system, or NULL.
            if let Some(e) = error.as_ref() {
                refused(&e.localizedDescription().to_string());
                ended(&this, e);
            }
        });
        // Kept first: the answer comes on another thread, and takes it back if it is an error.
        *stream = Some(Kept(s.clone()));
        drop(stream);
        let () = msg_send![&*s, startCaptureWithCompletionHandler: &*started];
        // Stopped in between, it would go on alone.
        if inner.shared.lock().stop {
            let none: Option<&block2::Block<dyn Fn(*mut NSError)>> = None;
            let () = msg_send![&*s, stopCaptureWithCompletionHandler: none];
        }
    }
    true
}

/// The number of the window of an `NSView`, as the window server knows it.
fn number(window: &RawWindowHandle) -> Option<u32> {
    let RawWindowHandle::AppKit(w) = window else {
        return None;
    };
    // SAFETY: the view of an open window; the app calls this on the main thread.
    unsafe {
        let view = w.ns_view.cast::<NSObject>().as_ref();
        let window: Option<Retained<NSObject>> = msg_send![view, window];
        let number: isize = msg_send![&*window?, windowNumber];
        u32::try_from(number).ok().filter(|&n| n > 0)
    }
}

pub(super) struct Capture(Arc<Inner>);

impl Capture {
    pub fn start(
        screen: &str,
        size: (u32, u32),
        shared: &Arc<Shared>,
        windows: &[RawWindowHandle],
    ) -> Option<Self> {
        static ASKED: std::sync::Once = std::sync::Once::new();
        if !CGPreflightScreenCaptureAccess() {
            // The system shows its question once; the answer counts from the next launch of the app.
            ASKED.call_once(|| {
                CGRequestScreenCaptureAccess();
            });
            refused(
                "the user has not allowed this app to record the screen (System Settings, Privacy & Security)",
            );
            return None;
        }
        if !load() {
            refused("macOS 12.3 or later is needed");
            return None;
        }
        let inner = Arc::new(Inner {
            screen: screen.parse().ok()?,
            size,
            shared: shared.clone(),
            frames: Mutex::new(Frames::new(size)?),
            stream: Mutex::new(None),
            windows: Mutex::new(windows.iter().filter_map(number).collect()),
            waiting: AtomicBool::new(false),
            ended_by_user: AtomicBool::new(false),
        });
        refresh(&inner, 0);
        Some(Self(inner))
    }

    pub fn set_windows(&self, windows: &[RawWindowHandle]) {
        *locked(&self.0.windows) = windows.iter().filter_map(number).collect();
        refresh(&self.0, 0);
    }

    /// The pixels outside the old regions may have changed without being shown.
    pub fn moved(&self) {
        locked(&self.0.frames).show(None, &self.0.shared);
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        // `stop` is set: nothing starts it again.
        if let Some(s) = locked(&self.0.stream).take() {
            let none: Option<&block2::Block<dyn Fn(*mut NSError)>> = None;
            // SAFETY: a method of `SCStream`, with its argument.
            let () = unsafe { msg_send![&*s.0, stopCaptureWithCompletionHandler: none] };
        }
    }
}

/// The filter of the stream leaves the windows out, and only of this capture.
pub(super) fn leave_out(_: RawWindowHandle, _: bool) {}

#[cfg(test)]
mod tests {
    use objc2::sel;

    use super::*;

    /// The messages sent to ScreenCaptureKit exist: without the permission to record, as in the tests, none is
    /// sent, and a wrong name would show only in an app that has it.
    #[test]
    fn screen_capture_kit_knows_the_messages() {
        if !load() {
            eprintln!("no ScreenCaptureKit on this macOS: not tested");
            return;
        }
        let knows = |name: &CStr, selectors: &[objc2::runtime::Sel]| {
            let c = class(name).unwrap();
            for &s in selectors {
                assert!(c.instance_method(s).is_some(), "{name:?} has no {s}");
            }
        };
        knows(c"SCShareableContent", &[sel!(displays), sel!(windows)]);
        knows(c"SCDisplay", &[sel!(displayID)]);
        knows(c"SCWindow", &[sel!(windowID)]);
        knows(c"SCContentFilter", &[sel!(initWithDisplay:excludingWindows:)]);
        knows(
            c"SCStreamConfiguration",
            &[
                sel!(setWidth:),
                sel!(setHeight:),
                sel!(setPixelFormat:),
                sel!(setShowsCursor:),
                sel!(setQueueDepth:),
                sel!(setColorSpaceName:),
                sel!(setMinimumFrameInterval:),
            ],
        );
        knows(
            c"SCStream",
            &[
                sel!(initWithFilter:configuration:delegate:),
                sel!(addStreamOutput:type:sampleHandlerQueue:error:),
                sel!(startCaptureWithCompletionHandler:),
                sel!(stopCaptureWithCompletionHandler:),
                sel!(updateContentFilter:completionHandler:),
            ],
        );
        let content = class(c"SCShareableContent").unwrap();
        let ask = sel!(getShareableContentExcludingDesktopWindows:onScreenWindowsOnly:completionHandler:);
        assert!(content.class_method(ask).is_some());
    }
}

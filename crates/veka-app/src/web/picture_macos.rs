//! What a page looks like, for the materials of Veka over it: WebKit draws the page again in an image, a few
//! times a second while a material is over it, and less often while nothing changes. No permission is needed, unlike
//! a capture of the window.

use std::cell::RefCell;
use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::Rc;
use std::time::{Duration, Instant};

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{AnyThread, MainThreadMarker};
use objc2_app_kit::{NSBitmapImageRep, NSDeviceRGBColorSpace, NSGraphicsContext, NSImage};
use objc2_foundation::{NSError, NSNumber, NSPoint, NSRect, NSSize};
use objc2_metal::{
    MTLCreateSystemDefaultDevice, MTLDevice, MTLOrigin, MTLPixelFormat, MTLRegion, MTLSize, MTLStorageMode,
    MTLTexture, MTLTextureDescriptor, MTLTextureUsage,
};
use objc2_web_kit::{WKSnapshotConfiguration, WKWebView};
use veka_graphics::Image;
use veka_render_wgpu::HostFormat;
use veka_render_wgpu::live::LiveImage;

/// Filled in turn: the one on screen is never written.
const TEXTURES: usize = 3;
/// Between two pictures of a page that moves, and of one that does not.
const QUICK: Duration = Duration::from_millis(66);
const SLOW: Duration = Duration::from_millis(264);

/// The pictures of a page. They end when dropped.
#[derive(Default)]
pub(super) struct Picture(Rc<RefCell<State>>);

#[derive(Default)]
struct State {
    asked: bool,
    /// Not before.
    due: Option<Instant>,
    pause: Duration,
    /// The last one, to tell whether the page changed.
    seen: Vec<u8>,
    frames: Option<Frames>,
}

struct Frames {
    size: (usize, usize),
    textures: Vec<Retained<ProtocolObject<dyn MTLTexture>>>,
    live: LiveImage,
    next: usize,
}

impl Picture {
    /// Asks for a new picture of `web`, `width` points, if it is time.
    pub fn update(&self, web: &WKWebView, width: f32, mtm: MainThreadMarker) {
        {
            let mut s = self.0.borrow_mut();
            if s.asked || s.due.is_some_and(|d| Instant::now() < d) {
                return;
            }
            s.asked = true;
        }
        // One pixel a point is enough under a material, and four times less to read on a Retina screen.
        // SAFETY: on the main thread.
        let configuration = unsafe {
            let c = WKSnapshotConfiguration::new(mtm);
            c.setSnapshotWidth(Some(&NSNumber::new_f64(f64::from(width.round().max(1.0)))));
            c.setAfterScreenUpdates(false);
            c
        };
        let state = Rc::downgrade(&self.0);
        let done = RcBlock::new(move |image: *mut NSImage, _: *mut NSError| {
            let Some(state) = state.upgrade() else { return };
            // SAFETY: WebKit gives an image or nothing, for the time of the call.
            let changed = unsafe { image.as_ref() }.is_some_and(|i| state.borrow_mut().take(i));
            let mut s = state.borrow_mut();
            s.asked = false;
            s.pause = if changed {
                QUICK
            } else {
                (s.pause * 2).clamp(QUICK, SLOW)
            };
            s.due = Some(Instant::now() + s.pause);
            let pause = s.pause;
            drop(s);
            // The app wakes, and asks again if the page is still under a material.
            veka_ui::run_on_main_thread(|| {});
            std::thread::spawn(move || {
                std::thread::sleep(pause);
                veka_ui::run_on_main_thread(|| {});
            });
        });
        // SAFETY: on the main thread, where WebKit calls the block too.
        unsafe { web.takeSnapshotWithConfiguration_completionHandler(Some(&configuration), &done) };
    }

    /// The live image, once it holds a picture.
    pub fn image(&self) -> Option<Image> {
        self.0.borrow().frames.as_ref().map(|f| f.live.image())
    }
}

impl State {
    /// Shows `image`, unless it is the same as the last one.
    fn take(&mut self, image: &NSImage) -> bool {
        let s = image.size();
        let size = (
            s.width.round().max(1.0) as usize,
            s.height.round().max(1.0) as usize,
        );
        let Some(pixels) = pixels(image, size) else {
            return false;
        };
        if pixels == self.seen {
            return false;
        }
        if self.frames.as_ref().is_none_or(|f| f.size != size) {
            self.frames = Frames::new(size);
        }
        let Some(f) = &mut self.frames else { return false };
        let region = MTLRegion {
            origin: MTLOrigin { x: 0, y: 0, z: 0 },
            size: MTLSize {
                width: size.0,
                height: size.1,
                depth: 1,
            },
        };
        let bytes = NonNull::from(&pixels[..]).cast::<c_void>();
        // SAFETY: `pixels` holds the whole picture, four bytes a pixel.
        unsafe {
            f.textures[f.next].replaceRegion_mipmapLevel_withBytes_bytesPerRow(region, 0, bytes, size.0 * 4);
        }
        f.live.show(f.next);
        f.next = (f.next + 1) % TEXTURES;
        self.seen = pixels;
        true
    }
}

impl Frames {
    fn new(size: (usize, usize)) -> Option<Self> {
        let device = MTLCreateSystemDefaultDevice()?;
        // SAFETY: a size that is not zero.
        let d = unsafe {
            MTLTextureDescriptor::texture2DDescriptorWithPixelFormat_width_height_mipmapped(
                MTLPixelFormat::RGBA8Unorm,
                size.0,
                size.1,
                false,
            )
        };
        d.setUsage(MTLTextureUsage::ShaderRead);
        d.setStorageMode(MTLStorageMode::Shared);
        let textures: Vec<_> = (0..TEXTURES)
            .filter_map(|_| device.newTextureWithDescriptor(&d))
            .collect();
        if textures.len() < TEXTURES {
            return None;
        }
        let native: Vec<u64> = textures
            .iter()
            .map(|t| Retained::as_ptr(t).cast::<c_void>() as usize as u64)
            .collect();
        let (w, h) = (size.0 as u32, size.1 as u32);
        // SAFETY: textures of the default device, of this size and format, that a shader can read.
        let live = unsafe { LiveImage::from_native(&native, w, h, HostFormat::Rgba8Unorm) }.ok()?;
        Some(Self {
            size,
            textures,
            live,
            next: 0,
        })
    }
}

/// `image` drawn at `size`, in RGBA, the top row first.
fn pixels(image: &NSImage, size: (usize, usize)) -> Option<Vec<u8>> {
    let row = size.0 * 4;
    // SAFETY: AppKit allocates the pixels; they are read while the bitmap lives.
    unsafe {
        let bitmap = NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),
            std::ptr::null_mut(),
            size.0 as isize,
            size.1 as isize,
            8,
            4,
            true,
            false,
            NSDeviceRGBColorSpace,
            row as isize,
            32,
        )?;
        let context = NSGraphicsContext::graphicsContextWithBitmapImageRep(&bitmap)?;
        NSGraphicsContext::saveGraphicsState_class();
        NSGraphicsContext::setCurrentContext(Some(&context));
        image.drawInRect(NSRect::new(
            NSPoint::new(0.0, 0.0),
            NSSize::new(size.0 as f64, size.1 as f64),
        ));
        context.flushGraphics();
        NSGraphicsContext::restoreGraphicsState_class();
        let data = bitmap.bitmapData();
        (!data.is_null()).then(|| std::slice::from_raw_parts(data, row * size.1).to_vec())
    }
}

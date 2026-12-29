//! GPU views: drawings made by someone else (a plugin, a Rust app) into textures Veka owns, shown without
//! copy by the window that composes them (see `Docs/PLUGINS.md`, « GPU views »).
//!
//! - [`GpuView::new`] registers a [`GpuDrawing`] and gives an external [`Image`]: an `Image` element that
//!   shows it takes the space the layout gives it.
//! - Before it draws a frame, [`WindowRenderer`](crate::WindowRenderer) calls [`prepare`]: for each drawing
//!   on screen, it gives two textures of the right size (physical pixels) on its own device, alternates
//!   them, and calls [`GpuDrawing::render`] when a frame is needed. The drawing submits its GPU work on the
//!   window's queue before returning, so Veka's composition, submitted after on the same queue, sees it:
//!   no fence, no CPU wait, no copy.
//! - D3D12: the textures are made with `ALLOW_SIMULTANEOUS_ACCESS` (they decay to `COMMON` after each
//!   `ExecuteCommandLists` and are promoted implicitly), so the drawing's barriers may start from `COMMON`
//!   and leave any state. Metal: the textures are tracked, the drawing commits on the window's queue.
//! - Dropping the last [`GpuView`] waits for the GPU once, calls [`GpuDrawing::release`], then frees the
//!   textures.
//!
//! Everything happens on the UI thread, except [`GpuRedraw::request`] (any thread).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use veka_graphics::{DrawCommand, DrawList, Image};

use crate::{Gpu, Painter};

/// [`GpuDrawing::render`] wrote a new frame into the texture (without it, the previous one stays).
pub const DREW: u32 = 1;
/// [`GpuDrawing::render`] wants another frame at the next vsync (an animation).
pub const AGAIN: u32 = 2;

/// The native API of the window's GPU.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum GpuBackend {
    /// No native objects are given (Vulkan, OpenGL, WebGPU): only [`GpuFrame::texture`] (wgpu).
    Other = 0,
    /// `ID3D12Device*`, `ID3D12CommandQueue*`, `ID3D12Resource*`.
    D3d12 = 1,
    /// `id<MTLDevice>`, `id<MTLCommandQueue>`, `id<MTLTexture>`.
    Metal = 2,
}

/// The native objects of the window's GPU, borrowed for the time of a call.
#[derive(Clone, Copy, Debug)]
pub struct NativeGpu {
    pub backend: GpuBackend,
    pub device: *mut c_void,
    pub queue: *mut c_void,
    /// D3D12: the adapter's LUID; Metal: the device's `registryID`. 0 otherwise.
    pub adapter_id: u64,
}

impl NativeGpu {
    /// The native objects of `gpu` (all null for [`GpuBackend::Other`]).
    pub fn of(gpu: &Gpu) -> NativeGpu {
        let none = NativeGpu {
            backend: GpuBackend::Other,
            device: std::ptr::null_mut(),
            queue: std::ptr::null_mut(),
            adapter_id: 0,
        };
        #[cfg(windows)]
        if let Some(n) = native::d3d12_gpu(gpu) {
            return n;
        }
        #[cfg(target_vendor = "apple")]
        if let Some(n) = native::metal_gpu(gpu) {
            return n;
        }
        let _ = gpu;
        none
    }
}

/// One frame to draw, valid for the time of [`GpuDrawing::render`].
pub struct GpuFrame<'a> {
    /// The window's GPU (in-process Rust drawings use it directly).
    pub gpu: &'a Gpu,
    /// The texture to draw into: `Bgra8Unorm`, values sRGB-encoded, alpha premultiplied.
    pub texture: &'a wgpu::Texture,
    /// The native objects of the GPU.
    pub native: NativeGpu,
    /// The native texture (`ID3D12Resource*`, `id<MTLTexture>`), null for [`GpuBackend::Other`].
    pub native_texture: *mut c_void,
    /// Physical pixels.
    pub width: u32,
    pub height: u32,
    /// Display scale of the window.
    pub scale: f32,
    /// Increases by 1 for each call.
    pub frame: u64,
    /// Seconds, the window's frame clock.
    pub time: f64,
}

/// What draws a GPU view.
pub trait GpuDrawing {
    /// Draws into `frame.texture` and submits the work on the window's queue before returning. Returns
    /// [`DREW`] and/or [`AGAIN`].
    fn render(&mut self, frame: &GpuFrame) -> u32;
    /// The view is gone and the GPU is done with its frames: free the drawing's own GPU objects.
    fn release(&mut self) {}
}

/// The format of the textures of GPU views.
pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8Unorm;

struct Texture {
    texture: wgpu::Texture,
    native: *mut c_void,
    view: wgpu::TextureView,
}

struct Entry {
    drawing: Box<dyn GpuDrawing>,
    /// Two textures, alternated; empty until the first frame on screen.
    textures: Vec<Texture>,
    /// The texture of the last frame drawn (shown), and the one to draw next.
    shown: Option<usize>,
    next: usize,
    size: (u32, u32),
    /// The device the textures belong to (its address), and a handle to wait for it when released.
    device: Option<wgpu::Device>,
    /// The texture the painter of each window shows for this drawing (window → index).
    bound: HashMap<usize, usize>,
    /// The windows whose last frame showed it.
    windows: HashSet<usize>,
    needs_frame: bool,
    again: bool,
    frame: u64,
}

thread_local! {
    static DRAWINGS: RefCell<HashMap<u64, Entry>> = RefCell::new(HashMap::new());
}

/// Requests from any thread ([`GpuRedraw`]), and how to wake the UI thread.
#[derive(Default)]
struct Requests {
    ids: HashSet<u64>,
    waker: Option<Arc<dyn Fn() + Send + Sync>>,
}

static REQUESTS: Mutex<Option<Requests>> = Mutex::new(None);

fn with_requests<R>(f: impl FnOnce(&mut Requests) -> R) -> R {
    let mut r = REQUESTS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    f(r.get_or_insert_with(Requests::default))
}

static PREFER_NATIVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Windows: the windows opened after this use D3D12 when the system has it (instead of the first backend
/// wgpu finds), so GPU views get native D3D12 objects. Set when a plugin that provides GPU views loads.
pub fn prefer_native_backend() {
    PREFER_NATIVE.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// Whether [`prefer_native_backend`] was called.
pub fn prefers_native_backend() -> bool {
    PREFER_NATIVE.load(std::sync::atomic::Ordering::Relaxed)
}

/// How [`GpuRedraw::request`] wakes the UI thread (set by the app, once its event loop runs).
pub fn set_waker(waker: Arc<dyn Fn() + Send + Sync>) {
    with_requests(|r| r.waker = Some(waker));
}

/// Wakes the UI thread.
pub(crate) fn wake() {
    if let Some(w) = with_requests(|r| r.waker.clone()) {
        w();
    }
}

/// Whether a GPU view on screen wants a frame (an animation, or a request): the window draws again. A view
/// that no window shows waits until one does: nothing would answer it, and the windows would draw for nothing.
pub fn wants_frame() -> bool {
    let requested = with_requests(|r| r.ids.clone());
    DRAWINGS.with(|d| {
        d.borrow().iter().any(|(id, e)| {
            !e.windows.is_empty()
                && (e.again || e.needs_frame && !e.textures.is_empty() || requested.contains(id))
        })
    })
}

/// The window is gone: it no longer shows any drawing.
pub(crate) fn window_closed(window: usize) {
    // The thread may be ending, its drawings already gone.
    let _ = DRAWINGS.try_with(|d| {
        for e in d.borrow_mut().values_mut() {
            e.windows.remove(&window);
            e.bound.remove(&window);
        }
    });
}

/// A drawing shown by `Image(view.image())`: its textures and its [`GpuDrawing`] live as long as a clone of
/// it does.
#[derive(Clone)]
pub struct GpuView {
    inner: Rc<Handle>,
}

struct Handle {
    image: Image,
}

impl Drop for Handle {
    fn drop(&mut self) {
        let id = self.image.id;
        let entry = DRAWINGS.with(|d| d.borrow_mut().remove(&id));
        with_requests(|r| r.ids.remove(&id));
        if let Some(mut e) = entry {
            // The last frames read the textures: the GPU is done with them before the drawing frees its own
            // objects (once, when the view goes away).
            if let Some(device) = &e.device {
                let _ = device.poll(wgpu::PollType::wait_indefinitely());
            }
            e.drawing.release();
            drop(e.textures);
        }
    }
}

impl std::fmt::Debug for GpuView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GpuView")
            .field("id", &self.inner.image.id)
            .finish()
    }
}

impl GpuView {
    /// Registers `drawing`: it is called when the image is on screen and needs a frame.
    pub fn new(drawing: Box<dyn GpuDrawing>) -> GpuView {
        let image = Image::external(1, 1);
        DRAWINGS.with(|d| {
            d.borrow_mut().insert(
                image.id,
                Entry {
                    drawing,
                    textures: Vec::new(),
                    shown: None,
                    next: 0,
                    size: (0, 0),
                    device: None,
                    bound: HashMap::new(),
                    windows: HashSet::new(),
                    needs_frame: true,
                    again: false,
                    frame: 0,
                },
            );
        });
        GpuView {
            inner: Rc::new(Handle { image }),
        }
    }

    /// The image to show (`Image(…).resizable()`): it takes the space the layout gives it.
    pub fn image(&self) -> Image {
        self.inner.image.clone()
    }

    /// Replaces the drawing; the old one is released (its frames are done) and the new one draws the next
    /// frame.
    pub fn replace(&self, drawing: Box<dyn GpuDrawing>) {
        let id = self.inner.image.id;
        let old = DRAWINGS.with(|d| {
            let mut d = d.borrow_mut();
            let e = d.get_mut(&id)?;
            e.needs_frame = true;
            e.again = false;
            Some((std::mem::replace(&mut e.drawing, drawing), e.device.clone()))
        });
        if let Some((mut old, device)) = old {
            if let Some(device) = device {
                let _ = device.poll(wgpu::PollType::wait_indefinitely());
            }
            old.release();
        }
    }

    /// Asks for a frame from the UI thread.
    pub fn redraw(&self) {
        let id = self.inner.image.id;
        DRAWINGS.with(|d| {
            if let Some(e) = d.borrow_mut().get_mut(&id) {
                e.needs_frame = true;
            }
        });
    }

    /// A handle to ask for a frame from any thread.
    pub fn redraw_handle(&self) -> GpuRedraw {
        GpuRedraw {
            id: self.inner.image.id,
        }
    }
}

/// Asks for a frame of a [`GpuView`] from any thread ([`GpuView::redraw_handle`]).
#[derive(Clone, Copy, Debug)]
pub struct GpuRedraw {
    id: u64,
}

impl GpuRedraw {
    /// The handle of the view whose [`GpuRedraw::id`] is `id` (a view gone ignores requests).
    pub fn from_id(id: u64) -> GpuRedraw {
        GpuRedraw { id }
    }

    /// Identifies the view (to cross a C interface).
    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn request(&self) {
        let waker = with_requests(|r| {
            r.ids.insert(self.id);
            r.waker.clone()
        });
        if let Some(w) = waker {
            w();
        }
    }
}

/// The physical size of each drawing of `list` (the largest rectangle that shows it), at `scale`.
fn sizes_on_screen(list: &DrawList, scale: f32) -> HashMap<u64, (u32, u32)> {
    let mut out: HashMap<u64, (u32, u32)> = HashMap::new();
    let known: HashSet<u64> = DRAWINGS.with(|d| d.borrow().keys().copied().collect());
    if known.is_empty() {
        return out;
    }
    for c in &list.commands {
        if let DrawCommand::Image { image, rect, .. } = c
            && image.external
            && known.contains(&image.id)
        {
            let px = |v: f32| ((v * scale).ceil().max(1.0) as u32).min(8192);
            let size = (px(rect.size.width), px(rect.size.height));
            let e = out.entry(image.id).or_insert(size);
            *e = (e.0.max(size.0), e.1.max(size.1));
        }
    }
    out
}

/// Before a frame of a window: gives each drawing of `list` its textures, calls the drawings that need a
/// frame, and shows their last frame in `painter` (`window` tells the painters of several windows apart).
pub fn prepare(gpu: &Gpu, painter: &mut Painter, window: usize, list: &DrawList, scale: f32, time: f64) {
    let sizes = sizes_on_screen(list, scale);
    DRAWINGS.with(|d| {
        for (id, e) in d.borrow_mut().iter_mut() {
            if sizes.contains_key(id) {
                e.windows.insert(window);
            } else {
                e.windows.remove(&window);
            }
        }
    });
    if sizes.is_empty() {
        return;
    }
    let requested: HashSet<u64> = with_requests(|r| {
        let ids: HashSet<u64> = sizes.keys().filter(|id| r.ids.contains(id)).copied().collect();
        r.ids.retain(|id| !ids.contains(id));
        ids
    });
    let native = NativeGpu::of(gpu);
    let device_key = device_key(gpu);
    for (id, size) in sizes {
        // The drawing is taken out while it draws: it may create or drop other views.
        let Some(mut e) = DRAWINGS.with(|d| d.borrow_mut().remove(&id)) else {
            continue;
        };
        let same_device = e.device.as_ref().is_some_and(|d| device_key_of(d) == device_key);
        if e.textures.is_empty() || e.size != size || !same_device {
            e.textures = (0..2).filter_map(|_| make_texture(gpu, size)).collect();
            e.size = size;
            e.device = Some(gpu.device.clone());
            e.shown = None;
            e.next = 0;
            e.bound.clear();
            e.needs_frame = true;
        }
        if !e.textures.is_empty() && (e.needs_frame || e.again || requested.contains(&id)) {
            let i = e.next % e.textures.len();
            let t = &e.textures[i];
            let frame = GpuFrame {
                gpu,
                texture: &t.texture,
                native,
                native_texture: t.native,
                width: size.0,
                height: size.1,
                scale,
                frame: e.frame,
                time,
            };
            let r = e.drawing.render(&frame);
            e.frame += 1;
            e.needs_frame = false;
            e.again = r & AGAIN != 0;
            if r & DREW != 0 {
                e.shown = Some(i);
                e.next = i + 1;
            }
        }
        if let Some(i) = e.shown
            && e.bound.get(&window) != Some(&i)
        {
            painter.set_texture(&gpu.device, id, &e.textures[i].view);
            e.bound.insert(window, i);
        }
        DRAWINGS.with(|d| d.borrow_mut().insert(id, e));
    }
}

fn device_key(gpu: &Gpu) -> usize {
    device_key_of(&gpu.device)
}

fn device_key_of(device: &wgpu::Device) -> usize {
    // Two clones of one device compare equal; a new device does not.
    let mut h = std::collections::hash_map::DefaultHasher::new();
    std::hash::Hash::hash(device, &mut h);
    std::hash::Hasher::finish(&h) as usize
}

/// Clears a new texture through wgpu, before any drawing. wgpu zero-fills a texture it has never seen
/// written before its first use, and it does not see what a drawing writes through the native objects: the
/// frame would be erased when Veka shows it.
fn initialize(gpu: &Gpu, view: &wgpu::TextureView) {
    let mut encoder = gpu
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("veka gpu view clear"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                store: wgpu::StoreOp::Store,
            },
        })],
        ..Default::default()
    });
    gpu.queue.submit([encoder.finish()]);
}

/// A texture of `size` for a drawing, on the window's device.
fn make_texture(gpu: &Gpu, (width, height): (u32, u32)) -> Option<Texture> {
    #[cfg(windows)]
    if let Some(t) = native::d3d12_texture(gpu, width, height) {
        return Some(t);
    }
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("veka gpu view"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::COPY_DST
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    #[cfg(target_vendor = "apple")]
    let raw = native::metal_texture(&texture);
    #[cfg(not(target_vendor = "apple"))]
    let raw = std::ptr::null_mut();
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    initialize(gpu, &view);
    Some(Texture {
        texture,
        native: raw,
        view,
    })
}

#[cfg(any(windows, target_vendor = "apple"))]
mod native {
    use super::*;

    #[cfg(windows)]
    pub(super) fn d3d12_gpu(gpu: &Gpu) -> Option<NativeGpu> {
        use wgpu::hal::api::Dx12;
        use windows::core::Interface;
        // SAFETY: the raw objects are only borrowed, for the time of the call that gets them.
        unsafe {
            let device = gpu.device.as_hal::<Dx12>()?;
            let queue = gpu.queue.as_hal::<Dx12>()?;
            let luid = device.raw_device().GetAdapterLuid();
            Some(NativeGpu {
                backend: GpuBackend::D3d12,
                device: device.raw_device().as_raw(),
                queue: queue.as_raw().as_raw(),
                adapter_id: (u64::from(luid.HighPart as u32) << 32) | u64::from(luid.LowPart),
            })
        }
    }

    /// A texture the drawing writes with its own D3D12 work: `ALLOW_SIMULTANEOUS_ACCESS`, so its state
    /// decays to `COMMON` after each submission and is promoted implicitly (by the drawing's work and by
    /// Veka's), whatever state each side believes it is in.
    #[cfg(windows)]
    pub(super) fn d3d12_texture(gpu: &Gpu, width: u32, height: u32) -> Option<Texture> {
        use wgpu::hal::api::Dx12;
        use windows::Win32::Graphics::Direct3D12::*;
        use windows::Win32::Graphics::Dxgi::Common::*;
        use windows::core::Interface;
        // SAFETY: a texture made on Veka's own device, wrapped by wgpu, which keeps it alive.
        unsafe {
            let device = gpu.device.as_hal::<Dx12>()?;
            let heap = D3D12_HEAP_PROPERTIES {
                Type: D3D12_HEAP_TYPE_DEFAULT,
                ..Default::default()
            };
            let desc = D3D12_RESOURCE_DESC {
                Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
                Alignment: 0,
                Width: u64::from(width),
                Height: height,
                DepthOrArraySize: 1,
                MipLevels: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
                Flags: D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET
                    | D3D12_RESOURCE_FLAG_ALLOW_SIMULTANEOUS_ACCESS,
            };
            let mut out: Option<ID3D12Resource> = None;
            device
                .raw_device()
                .CreateCommittedResource(
                    &heap,
                    D3D12_HEAP_FLAG_NONE,
                    &desc,
                    D3D12_RESOURCE_STATE_COMMON,
                    None,
                    &mut out,
                )
                .ok()?;
            let resource = out?;
            let native = resource.as_raw();
            let size = wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            };
            let hal = wgpu::hal::dx12::Device::texture_from_raw(
                resource,
                FORMAT,
                wgpu::TextureDimension::D2,
                size,
                1,
                1,
            );
            drop(device);
            let texture = gpu.device.create_texture_from_hal::<Dx12>(
                hal,
                &wgpu::TextureDescriptor {
                    label: Some("veka gpu view"),
                    size,
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: FORMAT,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                },
                wgpu::TextureUses::UNINITIALIZED,
            );
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            Some(Texture {
                texture,
                native,
                view,
            })
        }
    }

    #[cfg(target_vendor = "apple")]
    pub(super) fn metal_gpu(gpu: &Gpu) -> Option<NativeGpu> {
        use objc2_metal::MTLDevice;
        use wgpu::hal::api::Metal;
        // SAFETY: the raw objects are only borrowed, for the time of the call that gets them.
        unsafe {
            let device = gpu.device.as_hal::<Metal>()?;
            let queue = gpu.queue.as_hal::<Metal>()?;
            let raw = device.raw_device();
            Some(NativeGpu {
                backend: GpuBackend::Metal,
                device: objc2::rc::Retained::as_ptr(raw).cast_mut().cast(),
                queue: std::ptr::from_ref(queue.as_raw()).cast_mut().cast(),
                adapter_id: raw.registryID(),
            })
        }
    }

    #[cfg(target_vendor = "apple")]
    pub(super) fn metal_texture(texture: &wgpu::Texture) -> *mut c_void {
        use wgpu::hal::api::Metal;
        // SAFETY: borrowed; the wgpu texture keeps it alive.
        unsafe { texture.as_hal::<Metal>() }.map_or(std::ptr::null_mut(), |t| {
            std::ptr::from_ref(t.raw_handle()).cast_mut().cast()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    struct Counting(Rc<Cell<u32>>);
    impl GpuDrawing for Counting {
        fn render(&mut self, _: &GpuFrame) -> u32 {
            DREW
        }
        fn release(&mut self) {
            self.0.set(self.0.get() + 1);
        }
    }

    #[test]
    fn released_once_when_the_last_view_goes() {
        let released = Rc::new(Cell::new(0));
        let v = GpuView::new(Box::new(Counting(released.clone())));
        let copy = v.clone();
        drop(v);
        assert_eq!(released.get(), 0);
        copy.replace(Box::new(Counting(released.clone())));
        assert_eq!(released.get(), 1, "the replaced drawing is released");
        drop(copy);
        assert_eq!(released.get(), 2);
        assert!(DRAWINGS.with(|d| d.borrow().is_empty()));
    }

    #[test]
    fn sizes_are_physical_pixels_of_the_largest_rectangle() {
        let v = GpuView::new(Box::new(Counting(Rc::default())));
        let mut list = DrawList::new();
        let r = |w: f32, h: f32| veka_foundation::Rect::new(0.0, 0.0, w, h);
        list.image(&v.image(), r(100.0, 50.5), r(1.0, 1.0), 1.0);
        list.image(&v.image(), r(80.0, 60.0), r(1.0, 1.0), 1.0);
        list.image(&Image::external(5, 5), r(10.0, 10.0), r(1.0, 1.0), 1.0);
        let sizes = sizes_on_screen(&list, 2.0);
        assert_eq!(sizes.len(), 1);
        assert_eq!(sizes[&v.image().id], (200, 120));
        // A request from another thread makes the window that shows the view draw again.
        v.redraw_handle().request();
        assert!(!wants_frame(), "no window shows it");
        DRAWINGS.with(|d| {
            let mut d = d.borrow_mut();
            d.get_mut(&v.image().id).unwrap().windows.insert(3);
        });
        assert!(wants_frame());
        window_closed(3);
        assert!(!wants_frame(), "its window is closed");
        drop(v);
        assert!(!wants_frame());
    }
}

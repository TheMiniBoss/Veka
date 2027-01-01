//! Live images: textures filled by other code (a capture of a window, a video, a camera), shown by the windows
//! of an `App` without copy.
//!
//! - [`LiveImage::from_native`] takes the native textures and gives an [`Image`] to show in the views.
//! - The code that fills them calls [`LiveImage::show`] after each frame, from any thread: only the windows
//!   whose last frame showed the image draw again.
//! - The windows do not all share one GPU device (on Windows, a transparent one has its own), so each
//!   renderer opens the textures it shows on its own device ([`Shown`]).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use veka_graphics::{DrawCommand, DrawList, Image};
use veka_render::RenderError;

use crate::{Gpu, HostFormat, HostTextureUse, Painter};

/// A handle of the system that lives as long as the image.
#[derive(Debug)]
struct Native(u64);

#[cfg(windows)]
impl Native {
    fn keep(handle: u64) -> Result<Self, RenderError> {
        use windows::Win32::Foundation::{DUPLICATE_SAME_ACCESS, DuplicateHandle, HANDLE};
        use windows::Win32::System::Threading::GetCurrentProcess;
        let mut own = HANDLE::default();
        // SAFETY: a handle of this process (contract of `from_native`); the system refuses a wrong one.
        unsafe {
            DuplicateHandle(
                GetCurrentProcess(),
                HANDLE(handle as usize as *mut _),
                GetCurrentProcess(),
                &mut own,
                0,
                false,
                DUPLICATE_SAME_ACCESS,
            )
        }
        .map_err(|e| RenderError::Other(format!("live image: {e}")))?;
        Ok(Self(own.0 as usize as u64))
    }
}

#[cfg(windows)]
impl Drop for Native {
    fn drop(&mut self) {
        // SAFETY: the handle `keep` made, closed once.
        let _ = unsafe {
            windows::Win32::Foundation::CloseHandle(windows::Win32::Foundation::HANDLE(
                self.0 as usize as *mut _,
            ))
        };
    }
}

#[cfg(target_vendor = "apple")]
impl Native {
    fn keep(texture: u64) -> Result<Self, RenderError> {
        use objc2::{rc::Retained, runtime::NSObject};
        // SAFETY: an `id<MTLTexture>` (contract of `from_native`), kept until `drop`.
        let kept = unsafe { Retained::<NSObject>::retain(texture as usize as *mut NSObject) }
            .ok_or_else(|| RenderError::Other("live image: NULL texture".into()))?;
        Ok(Self(Retained::into_raw(kept) as usize as u64))
    }
}

#[cfg(target_vendor = "apple")]
impl Drop for Native {
    fn drop(&mut self) {
        use objc2::{rc::Retained, runtime::NSObject};
        // SAFETY: the reference `keep` took, given back once.
        drop(unsafe { Retained::<NSObject>::from_raw(self.0 as usize as *mut NSObject) });
    }
}

#[cfg(not(any(windows, target_vendor = "apple")))]
impl Native {
    fn keep(image: u64) -> Result<Self, RenderError> {
        Ok(Self(image))
    }
}

struct Source {
    textures: Vec<Native>,
    format: HostFormat,
    /// The texture to show, and the number of the frame it holds (0: none yet).
    current: usize,
    frame: u64,
    error: Option<String>,
}

/// The live images that exist, by the `id` of their [`Image`].
static SOURCES: Mutex<Option<HashMap<u64, Source>>> = Mutex::new(None);

fn sources<R>(f: impl FnOnce(&mut HashMap<u64, Source>) -> R) -> R {
    let mut s = SOURCES.lock().unwrap_or_else(PoisonError::into_inner);
    f(s.get_or_insert_with(HashMap::new))
}

struct Handle {
    image: Image,
}

impl Drop for Handle {
    fn drop(&mut self) {
        let source = sources(|s| s.remove(&self.image.id));
        drop(source);
        // The windows that showed it forget it.
        crate::gpu_views::wake();
    }
}

/// An image whose pixels are in textures that other code fills, as often as it likes: a capture of a window, a
/// video. Its views are not evaluated again: a new frame costs one drawing of the windows that show it.
///
/// Clones are the same image, and can go to other threads. The textures are let go with the last clone; the
/// views that still show [`LiveImage::image`] draw nothing then. For another size, make another one.
///
/// Give two or three textures, filled in turn, so that none is written while a window reads it.
#[derive(Clone)]
pub struct LiveImage(Arc<Handle>);

impl std::fmt::Debug for LiveImage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("LiveImage").field(&self.0.image).finish()
    }
}

impl PartialEq for LiveImage {
    fn eq(&self, other: &Self) -> bool {
        self.0.image == other.0.image
    }
}

impl LiveImage {
    /// An image of `width` × `height` pixels from native textures of that size, one mip level, one sample,
    /// alpha premultiplied:
    ///
    /// - Windows: NT handles of shared textures. Direct3D 11: made with `D3D11_RESOURCE_MISC_SHARED |
    ///   D3D11_RESOURCE_MISC_SHARED_NTHANDLE` (without keyed mutex) and `D3D11_BIND_SHADER_RESOURCE |
    ///   D3D11_BIND_RENDER_TARGET`, then `IDXGIResource1::CreateSharedHandle`. Direct3D 12: made with
    ///   `D3D12_HEAP_FLAG_SHARED` and `D3D12_RESOURCE_FLAG_ALLOW_SIMULTANEOUS_ACCESS`, then
    ///   `ID3D12Device::CreateSharedHandle`. Veka keeps its own copies of the handles: close yours when you like.
    /// - macOS: `id<MTLTexture>` of the system's default device, that a shader can read. Veka retains them.
    /// - Elsewhere: `VkImage` of the renderer's own device, readable by a shader, kept by the caller.
    ///
    /// Nothing is drawn until the first [`LiveImage::show`].
    ///
    /// # Safety
    ///
    /// Each handle is one of those, of this size and format.
    pub unsafe fn from_native(
        textures: &[u64],
        width: u32,
        height: u32,
        format: HostFormat,
    ) -> Result<Self, RenderError> {
        if textures.is_empty() || width == 0 || height == 0 {
            return Err(RenderError::Other(
                "live image: no texture, or an empty one".into(),
            ));
        }
        // The windows opened from now on use Direct3D 12, whatever `WGPU_BACKEND` says.
        #[cfg(windows)]
        crate::gpu_views::prefer_native_backend();
        let source = Source {
            textures: textures
                .iter()
                .map(|&t| Native::keep(t))
                .collect::<Result<_, _>>()?,
            format,
            current: 0,
            frame: 0,
            error: None,
        };
        let image = Image::external(width, height);
        sources(|s| s.insert(image.id, source));
        Ok(Self(Arc::new(Handle { image })))
    }

    /// The image to show: `Image(live.image()).resizable()`.
    pub fn image(&self) -> Image {
        self.0.image.clone()
    }

    /// Texture number `texture` holds a new frame: the windows that show the image draw it. From any thread.
    ///
    /// The GPU must be done writing it: wait for your fence, or for a `D3D11_QUERY_EVENT`, before the call.
    pub fn show(&self, texture: usize) {
        let known = sources(|s| match s.get_mut(&self.0.image.id) {
            Some(source) if texture < source.textures.len() => {
                source.current = texture;
                source.frame += 1;
                true
            }
            _ => false,
        });
        if known {
            crate::gpu_views::wake();
        }
    }

    /// Why a window could not show the textures: made on another GPU than the window's, for example.
    pub fn error(&self) -> Option<String> {
        sources(|s| s.get(&self.0.image.id).and_then(|s| s.error.clone()))
    }
}

/// Opens a texture of a live image on the device of a renderer.
fn open(
    gpu: &Gpu,
    native: &Native,
    image: &Image,
    format: HostFormat,
) -> Result<wgpu::TextureView, RenderError> {
    #[cfg(windows)]
    const BACKEND: wgpu::Backend = wgpu::Backend::Dx12;
    #[cfg(target_vendor = "apple")]
    const BACKEND: wgpu::Backend = wgpu::Backend::Metal;
    #[cfg(not(any(windows, target_vendor = "apple")))]
    const BACKEND: wgpu::Backend = wgpu::Backend::Vulkan;
    let backend = gpu.adapter.get_info().backend;
    if backend != BACKEND {
        return Err(RenderError::Other(format!(
            "live image: the window is drawn with {backend:?}, not {BACKEND:?}"
        )));
    }
    // SAFETY: contract of `LiveImage::from_native`.
    let texture = unsafe {
        gpu.texture_from_native(
            native.0,
            image.width,
            image.height,
            format,
            HostTextureUse::Sampled,
        )
    }?;
    Ok(texture.create_view(&wgpu::TextureViewDescriptor::default()))
}

struct Bound {
    /// The textures opened on this renderer's device, by their number.
    views: HashMap<usize, wgpu::TextureView>,
    /// The texture the painter has, and its frame.
    current: Option<usize>,
    frame: u64,
}

/// The live images the last frame of a renderer showed.
#[derive(Default)]
pub(crate) struct Shown {
    images: HashMap<u64, Bound>,
}

impl Shown {
    /// Before a frame: gives `painter` the current texture of each live image of `list`.
    pub fn prepare(&mut self, gpu: &Gpu, painter: &mut Painter, list: &DrawList) {
        sources(|sources| {
            if sources.is_empty() && self.images.is_empty() {
                return;
            }
            let mut on_screen: HashMap<u64, &Image> = HashMap::new();
            let drawn = list.commands.iter().filter_map(|c| match c {
                DrawCommand::Image { image, .. } => Some(image),
                _ => None,
            });
            for image in drawn.chain(list.behind.as_ref().map(|b| &b.image)) {
                if image.external && sources.contains_key(&image.id) {
                    on_screen.insert(image.id, image);
                }
            }
            // Gone, or no longer shown: its textures are let go.
            self.images.retain(|id, _| {
                let keep = on_screen.contains_key(id);
                if !keep {
                    painter.remove_texture(*id);
                }
                keep
            });
            for (id, image) in on_screen {
                let Some(source) = sources.get_mut(&id) else {
                    continue;
                };
                let bound = self.images.entry(id).or_insert_with(|| Bound {
                    views: HashMap::new(),
                    current: None,
                    frame: 0,
                });
                if source.frame == 0 {
                    continue;
                }
                bound.frame = source.frame;
                let i = source.current;
                if bound.current == Some(i) {
                    continue;
                }
                let view = match bound.views.get(&i) {
                    Some(v) => v,
                    None => match open(gpu, &source.textures[i], image, source.format) {
                        Ok(v) => bound.views.entry(i).or_insert(v),
                        Err(e) => {
                            if source.error.is_none() {
                                eprintln!("Veka: {e}");
                            }
                            source.error = Some(e.to_string());
                            continue;
                        }
                    },
                };
                painter.set_texture(&gpu.device, id, view);
                bound.current = Some(i);
            }
        });
    }

    /// Whether an image of the last frame has a new one, or is gone.
    pub fn wants_frame(&self) -> bool {
        !self.images.is_empty()
            && sources(|s| {
                self.images
                    .iter()
                    .any(|(id, b)| s.get(id).is_none_or(|s| s.frame != b.frame))
            })
    }
}

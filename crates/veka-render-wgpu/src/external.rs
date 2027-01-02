//! Host mode: Veka on the host's own GPU objects, and the host's textures inside Veka.
//!
//! - Vulkan: [`Gpu::from_vulkan`] wraps the host's instance, physical device, device and queue.
//! - Metal: [`Gpu::from_metal`] wraps the host's `MTLDevice` and `MTLCommandQueue`.
//! - D3D12: [`Gpu::from_d3d12`] makes Veka's own device on the host's adapter; textures are shared by NT handle.
//! - OpenGL: [`Gpu::from_opengl`] uses the host's current OpenGL context (Windows, Linux; not macOS).
//! - [`Gpu::texture_from_vulkan`], [`Gpu::texture_from_metal`], [`Gpu::texture_from_opengl`]: a texture of
//!   the host, without copy.
//!
//! The host keeps ownership of everything: Veka never destroys these objects.

use crate::Gpu;
use veka_render::RenderError;

/// The pixel formats a host texture may have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostFormat {
    Rgba8Unorm,
    Rgba8UnormSrgb,
    Bgra8Unorm,
    Bgra8UnormSrgb,
    Rgba16Float,
}

impl HostFormat {
    pub fn wgpu(self) -> wgpu::TextureFormat {
        match self {
            HostFormat::Rgba8Unorm => wgpu::TextureFormat::Rgba8Unorm,
            HostFormat::Rgba8UnormSrgb => wgpu::TextureFormat::Rgba8UnormSrgb,
            HostFormat::Bgra8Unorm => wgpu::TextureFormat::Bgra8Unorm,
            HostFormat::Bgra8UnormSrgb => wgpu::TextureFormat::Bgra8UnormSrgb,
            HostFormat::Rgba16Float => wgpu::TextureFormat::Rgba16Float,
        }
    }
}

/// What the host's texture is for: drawn into by Veka (a target), or shown by Veka (an image).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostTextureUse {
    /// Veka draws into it. Vulkan: in `COLOR_ATTACHMENT_OPTIMAL` layout when given to Veka, and left so.
    Target,
    /// Veka samples it. Vulkan: in `SHADER_READ_ONLY_OPTIMAL` layout, and left so.
    Sampled,
}

impl HostTextureUse {
    fn wgpu(self) -> wgpu::TextureUsages {
        match self {
            // Read back too (tests, screenshots); the host creates its texture with that usage if it reads.
            HostTextureUse::Target => wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            HostTextureUse::Sampled => wgpu::TextureUsages::TEXTURE_BINDING,
        }
    }

    #[allow(dead_code)]
    fn state(self) -> wgpu::TextureUses {
        match self {
            HostTextureUse::Target => wgpu::TextureUses::COLOR_TARGET,
            HostTextureUse::Sampled => wgpu::TextureUses::RESOURCE,
        }
    }
}

#[allow(dead_code)]
fn texture_desc(
    width: u32,
    height: u32,
    format: HostFormat,
    usage: HostTextureUse,
) -> wgpu::TextureDescriptor<'static> {
    wgpu::TextureDescriptor {
        label: Some("veka host texture"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: format.wgpu(),
        usage: usage.wgpu(),
        view_formats: &[],
    }
}

#[allow(dead_code)]
#[cfg(not(target_arch = "wasm32"))]
fn hal_desc(
    width: u32,
    height: u32,
    format: HostFormat,
    usage: HostTextureUse,
) -> wgpu::hal::TextureDescriptor<'static> {
    wgpu::hal::TextureDescriptor {
        label: Some("veka host texture"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: format.wgpu(),
        usage: usage.state(),
        memory_flags: wgpu::hal::MemoryFlags::empty(),
        view_formats: Vec::new(),
    }
}

impl Gpu {
    /// A texture of the host by its native handle, for the backend of this GPU: a `VkImage` (Vulkan), an
    /// NT shared handle (D3D12), an `id<MTLTexture>` (Metal), a texture name (OpenGL). Without copy; the host keeps it alive as long as Veka uses it.
    ///
    /// # Safety
    /// As [`Gpu::texture_from_vulkan`] or [`Gpu::texture_from_metal`].
    pub unsafe fn texture_from_native(
        &self,
        handle: u64,
        width: u32,
        height: u32,
        format: HostFormat,
        usage: HostTextureUse,
    ) -> Result<wgpu::Texture, RenderError> {
        let _ = (handle, width, height, format, usage);
        match self.adapter.get_info().backend {
            #[cfg(all(not(target_vendor = "apple"), not(target_arch = "wasm32")))]
            wgpu::Backend::Vulkan => unsafe {
                use ash::vk::Handle;
                self.texture_from_vulkan(ash::vk::Image::from_raw(handle), width, height, format, usage)
            },
            #[cfg(windows)]
            wgpu::Backend::Dx12 => unsafe {
                self.texture_from_d3d12_shared(
                    handle as usize as *mut std::ffi::c_void,
                    width,
                    height,
                    format,
                    usage,
                )
            },
            #[cfg(target_vendor = "apple")]
            wgpu::Backend::Metal => unsafe {
                self.texture_from_metal(
                    handle as usize as *mut std::ffi::c_void,
                    width,
                    height,
                    format,
                    usage,
                )
            },
            #[cfg(all(
                feature = "opengl",
                any(windows, target_os = "linux", target_os = "android", target_os = "freebsd")
            ))]
            wgpu::Backend::Gl => unsafe {
                self.texture_from_opengl(handle as u32, width, height, format, usage)
            },
            b => Err(RenderError::Other(format!(
                "host textures are not supported on {b:?} yet"
            ))),
        }
    }
}

#[cfg(not(all(
    feature = "opengl",
    any(windows, target_os = "linux", target_os = "android", target_os = "freebsd")
)))]
impl Gpu {
    /// OpenGL host only (not on this platform): runs `f`.
    pub fn opengl_scope<R>(&self, f: impl FnOnce() -> R) -> R {
        let _ = self.opengl_vao;
        f()
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn limits_for(adapter: &wgpu::Adapter) -> wgpu::Limits {
    wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits())
}

#[cfg(all(not(target_vendor = "apple"), not(target_arch = "wasm32")))]
pub use self::vulkan::VulkanDevice;

#[cfg(all(not(target_vendor = "apple"), not(target_arch = "wasm32")))]
mod vulkan {
    use super::*;
    use ash::vk;
    use std::ffi::CStr;
    use wgpu::hal::api::Vulkan;

    /// The host's Vulkan objects. Veka uses them and never destroys them.
    ///
    /// The device must have been created on `queue_family_index` with at least the extensions Veka needs
    /// (`Gpu::vulkan_required_device_extensions`), listed in `device_extensions`.
    #[derive(Clone, Debug)]
    pub struct VulkanDevice {
        pub get_instance_proc_addr: vk::PFN_vkGetInstanceProcAddr,
        pub instance: vk::Instance,
        /// The `apiVersion` the instance was created with (`VK_API_VERSION_1_x`).
        pub api_version: u32,
        pub instance_extensions: Vec<&'static CStr>,
        pub physical_device: vk::PhysicalDevice,
        pub device: vk::Device,
        pub device_extensions: Vec<&'static CStr>,
        pub queue_family_index: u32,
        pub queue_index: u32,
    }

    fn not_owned() -> Option<wgpu::hal::DropCallback> {
        Some(Box::new(|| {}))
    }

    impl Gpu {
        /// Wraps the host's Vulkan device. Veka submits its work to the host's queue.
        ///
        /// # Safety
        /// The objects must be valid, created as [`VulkanDevice`] says, and outlive the [`Gpu`] and
        /// everything made with it. The queue is used from the thread that calls Veka.
        pub unsafe fn from_vulkan(host: &VulkanDevice) -> Result<Gpu, RenderError> {
            let err = |e: &dyn std::fmt::Display| RenderError::Other(format!("Vulkan: {e}"));
            // SAFETY: the function pointers come from the host's loader (contract of this function).
            let entry = unsafe {
                ash::Entry::from_static_fn(ash::StaticFn {
                    get_instance_proc_addr: host.get_instance_proc_addr,
                })
            };
            let instance = unsafe { ash::Instance::load(entry.static_fn(), host.instance) };
            let device = unsafe { ash::Device::load(instance.fp_v1_0(), host.device) };
            let hal_instance = unsafe {
                wgpu::hal::vulkan::Instance::from_raw(
                    entry,
                    instance,
                    host.api_version,
                    0,
                    None,
                    host.instance_extensions.clone(),
                    wgpu::InstanceFlags::empty(),
                    wgpu::MemoryBudgetThresholds::default(),
                    false,
                    not_owned(),
                )
            }
            .map_err(|e| err(&e))?;
            let exposed = hal_instance
                .expose_adapter(host.physical_device)
                .ok_or_else(|| err(&"the physical device is not usable by Veka"))?;
            let features = wgpu::Features::empty();
            let limits = wgpu::Limits::downlevel_defaults();
            let open = unsafe {
                exposed.adapter.device_from_raw(
                    device,
                    not_owned(),
                    &host.device_extensions,
                    features,
                    &limits,
                    &wgpu::MemoryHints::default(),
                    host.queue_family_index,
                    host.queue_index,
                )
            }
            .map_err(|e| err(&e))?;
            let instance = unsafe { wgpu::Instance::from_hal::<Vulkan>(hal_instance) };
            let adapter = unsafe { instance.create_adapter_from_hal(exposed) };
            let required_limits = limits_for(&adapter);
            let (device, queue) = unsafe {
                adapter.create_device_from_hal(
                    open,
                    &wgpu::DeviceDescriptor {
                        label: Some("veka host"),
                        required_features: features,
                        required_limits,
                        ..Default::default()
                    },
                )
            }
            .map_err(|e| err(&e))?;
            Ok(Gpu {
                instance,
                adapter,
                device,
                queue,
                opengl_vao: 0,
            })
        }

        /// The device extensions Veka needs on `physical_device` (the host enables them on its device).
        ///
        /// # Safety
        /// As [`Gpu::from_vulkan`], for the instance and physical device.
        pub unsafe fn vulkan_required_device_extensions(host: &VulkanDevice) -> Vec<&'static CStr> {
            let entry = unsafe {
                ash::Entry::from_static_fn(ash::StaticFn {
                    get_instance_proc_addr: host.get_instance_proc_addr,
                })
            };
            let instance = unsafe { ash::Instance::load(entry.static_fn(), host.instance) };
            let Ok(hal_instance) = (unsafe {
                wgpu::hal::vulkan::Instance::from_raw(
                    entry,
                    instance,
                    host.api_version,
                    0,
                    None,
                    host.instance_extensions.clone(),
                    wgpu::InstanceFlags::empty(),
                    wgpu::MemoryBudgetThresholds::default(),
                    false,
                    not_owned(),
                )
            }) else {
                return Vec::new();
            };
            hal_instance
                .expose_adapter(host.physical_device)
                .map(|e| e.adapter.required_device_extensions(wgpu::Features::empty()))
                .unwrap_or_default()
        }

        /// A `VkImage` of the host as a texture of this GPU (made by [`Gpu::from_vulkan`]), without copy.
        /// 2D, one mip level, one sample. The host keeps it alive as long as Veka uses it.
        ///
        /// # Safety
        /// `image` is valid, of this size and format, created with the usage `usage` needs
        /// (`COLOR_ATTACHMENT` or `SAMPLED`) and in the layout [`HostTextureUse`] gives.
        pub unsafe fn texture_from_vulkan(
            &self,
            image: vk::Image,
            width: u32,
            height: u32,
            format: HostFormat,
            usage: HostTextureUse,
        ) -> Result<wgpu::Texture, RenderError> {
            let hal = unsafe {
                let device = self
                    .device
                    .as_hal::<Vulkan>()
                    .ok_or_else(|| RenderError::Other("not a Vulkan GPU".into()))?;
                device.texture_from_raw(
                    image,
                    &hal_desc(width, height, format, usage),
                    not_owned(),
                    wgpu::hal::vulkan::TextureMemory::External,
                )
            };
            Ok(unsafe {
                self.device.create_texture_from_hal::<Vulkan>(
                    hal,
                    &texture_desc(width, height, format, usage),
                    usage.state(),
                )
            })
        }
    }
}

#[cfg(windows)]
mod dx12 {
    use super::*;
    use wgpu::hal::api::Dx12;
    use windows::Win32::Foundation::{HANDLE, LUID};
    use windows::Win32::Graphics::Direct3D12::{ID3D12Device, ID3D12Resource};
    use windows::core::Interface;

    impl Gpu {
        /// Veka on the same GPU as the host's `ID3D12Device`. wgpu cannot take over a D3D12 device, so
        /// Veka opens its own device on the host's adapter (same LUID: same GPU, same memory), and the
        /// two exchange textures through NT shared handles ([`Gpu::texture_from_d3d12_shared`]).
        ///
        /// # Safety
        /// `device` is a valid `ID3D12Device*` (only read here).
        pub unsafe fn from_d3d12(device: *mut std::ffi::c_void) -> Result<Gpu, RenderError> {
            let err = |e: &dyn std::fmt::Display| RenderError::Other(format!("D3D12: {e}"));
            // SAFETY: a valid `ID3D12Device*` (contract of this function); borrowed, not released.
            let host =
                unsafe { ID3D12Device::from_raw_borrowed(&device) }.ok_or_else(|| err(&"NULL device"))?;
            let luid: LUID = unsafe { host.GetAdapterLuid() };
            let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
                backends: wgpu::Backends::DX12,
                ..wgpu::InstanceDescriptor::new_without_display_handle()
            });
            let adapters = pollster::block_on(instance.enumerate_adapters(wgpu::Backends::DX12));
            let adapter = adapters
                .into_iter()
                .find(|a| {
                    unsafe { a.as_hal::<Dx12>() }.is_some_and(|h| {
                        unsafe { h.raw_adapter().GetDesc2() }.is_ok_and(|d| {
                            d.AdapterLuid.LowPart == luid.LowPart && d.AdapterLuid.HighPart == luid.HighPart
                        })
                    })
                })
                .ok_or_else(|| err(&"the host's adapter is not among the system's"))?;
            let required_limits = limits_for(&adapter);
            let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                label: Some("veka host"),
                required_limits,
                ..Default::default()
            }))
            .map_err(|e| err(&e))?;
            Ok(Gpu {
                instance,
                adapter,
                device,
                queue,
                opengl_vao: 0,
            })
        }

        /// A texture the host shared (`ID3D12Device::CreateSharedHandle` on a resource made with
        /// `D3D12_HEAP_FLAG_SHARED`), opened on Veka's device: same memory, no copy. The host keeps the
        /// handle open while Veka uses it, and finishes its own GPU work on the texture before Veka draws
        /// with it (Veka waits for its own work before it returns from a render).
        ///
        /// # Safety
        /// `handle` is an NT handle to a 2D texture of this size and format, with the usage `usage`
        /// needs (`ALLOW_RENDER_TARGET` for a target).
        pub unsafe fn texture_from_d3d12_shared(
            &self,
            handle: *mut std::ffi::c_void,
            width: u32,
            height: u32,
            format: HostFormat,
            usage: HostTextureUse,
        ) -> Result<wgpu::Texture, RenderError> {
            let err = |e: &dyn std::fmt::Display| RenderError::Other(format!("D3D12: {e}"));
            let resource: ID3D12Resource = unsafe {
                let device = self
                    .device
                    .as_hal::<Dx12>()
                    .ok_or_else(|| err(&"not a D3D12 GPU"))?;
                let mut out: Option<ID3D12Resource> = None;
                device
                    .raw_device()
                    .OpenSharedHandle(HANDLE(handle), &mut out)
                    .map_err(|e| err(&e))?;
                out.ok_or_else(|| err(&"OpenSharedHandle gave nothing"))?
            };
            let hal = unsafe {
                wgpu::hal::dx12::Device::texture_from_raw(
                    resource,
                    format.wgpu(),
                    wgpu::TextureDimension::D2,
                    wgpu::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                    1,
                    1,
                )
            };
            // D3D12 shared resources start in the COMMON state.
            Ok(unsafe {
                self.device.create_texture_from_hal::<Dx12>(
                    hal,
                    &texture_desc(width, height, format, usage),
                    wgpu::TextureUses::UNINITIALIZED,
                )
            })
        }
    }
}

#[cfg(target_vendor = "apple")]
mod metal {
    use super::*;
    use objc2::rc::Retained;
    use objc2::runtime::ProtocolObject;
    use objc2_metal::{MTLCommandQueue, MTLDevice, MTLTexture, MTLTextureType};
    use wgpu::hal::api::Metal;

    impl Gpu {
        /// Wraps the host's Metal device and command queue (`id<MTLDevice>`, `id<MTLCommandQueue>`).
        ///
        /// # Safety
        /// `device` and `queue` are valid Objective-C objects of these protocols. Veka retains them.
        pub unsafe fn from_metal(
            device: *mut std::ffi::c_void,
            queue: *mut std::ffi::c_void,
        ) -> Result<Gpu, RenderError> {
            let err = |e: &dyn std::fmt::Display| RenderError::Other(format!("Metal: {e}"));
            let device: Retained<ProtocolObject<dyn MTLDevice>> =
                unsafe { Retained::retain(device.cast()) }.ok_or_else(|| err(&"NULL device"))?;
            let queue: Retained<ProtocolObject<dyn MTLCommandQueue>> =
                unsafe { Retained::retain(queue.cast()) }.ok_or_else(|| err(&"NULL queue"))?;
            let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
                backends: wgpu::Backends::METAL,
                ..wgpu::InstanceDescriptor::new_without_display_handle()
            });
            // The adapter of wgpu that is the host's device.
            let id = device.registryID();
            let adapters = pollster::block_on(instance.enumerate_adapters(wgpu::Backends::METAL));
            let adapter = adapters
                .into_iter()
                .find(|a| unsafe { a.as_hal::<Metal>() }.is_some_and(|h| h.raw_device().registryID() == id))
                .ok_or_else(|| err(&"the host's device is not among the system's"))?;
            let features = wgpu::Features::empty();
            let limits = limits_for(&adapter);
            let open = wgpu::hal::OpenDevice::<Metal> {
                device: unsafe { wgpu::hal::metal::Device::device_from_raw(device, features, &limits) },
                queue: unsafe { wgpu::hal::metal::Queue::queue_from_raw(queue, 1.0) },
            };
            let (device, queue) = unsafe {
                adapter.create_device_from_hal(
                    open,
                    &wgpu::DeviceDescriptor {
                        label: Some("veka host"),
                        required_features: features,
                        required_limits: limits,
                        ..Default::default()
                    },
                )
            }
            .map_err(|e| err(&e))?;
            Ok(Gpu {
                instance,
                adapter,
                device,
                queue,
                opengl_vao: 0,
            })
        }

        /// An `id<MTLTexture>` of the host as a texture of this GPU, without copy. 2D, one mip level.
        ///
        /// # Safety
        /// `texture` is a valid `MTLTexture` of this device, size and format, with the usage `usage`
        /// needs (`RenderTarget` or `ShaderRead`). Veka retains it.
        pub unsafe fn texture_from_metal(
            &self,
            texture: *mut std::ffi::c_void,
            width: u32,
            height: u32,
            format: HostFormat,
            usage: HostTextureUse,
        ) -> Result<wgpu::Texture, RenderError> {
            let raw: Retained<ProtocolObject<dyn MTLTexture>> =
                unsafe { Retained::retain(texture.cast()) }
                    .ok_or_else(|| RenderError::Other("Metal: NULL texture".into()))?;
            let hal = unsafe {
                wgpu::hal::metal::Device::texture_from_raw(
                    raw,
                    format.wgpu(),
                    MTLTextureType::Type2D,
                    1,
                    1,
                    wgpu::hal::CopyExtent {
                        width,
                        height,
                        depth: 1,
                    },
                    None,
                )
            };
            Ok(unsafe {
                self.device.create_texture_from_hal::<Metal>(
                    hal,
                    &texture_desc(width, height, format, usage),
                    usage.state(),
                )
            })
        }
    }
}

#[cfg(all(
    feature = "opengl",
    any(windows, target_os = "linux", target_os = "android", target_os = "freebsd")
))]
mod opengl {
    use super::*;
    use glow::HasContext;
    use std::ffi::c_void;
    use std::num::NonZeroU32;
    use wgpu::hal::api::Gles;

    /// The host's OpenGL state around Veka's work (`Gpu::opengl_scope`).
    struct SavedGl {
        vao: u32,
        draw_fbo: u32,
        read_fbo: u32,
        program: u32,
        array_buffer: u32,
        active_texture: u32,
        unpack: i32,
        pack: i32,
        viewport: [i32; 4],
        blend: bool,
        scissor: bool,
        cull: bool,
        depth: bool,
        stencil: bool,
        srgb: Option<bool>,
        /// Per texture unit (the first [`UNITS`]): the sampler object and the 2D texture bound.
        units: [(u32, u32); UNITS],
    }

    /// The texture units whose bindings Veka saves (wgpu uses the first ones, one per texture binding).
    const UNITS: usize = 8;

    impl Gpu {
        /// Uses the host's OpenGL context, which must be current on this thread now and each time Veka
        /// is called. `get_proc_address` gives the OpenGL functions (`wglGetProcAddress` and
        /// `opengl32.dll` on Windows, `eglGetProcAddress` or `glXGetProcAddress` on Linux; SFML:
        /// `sf::Context::getFunction`).
        ///
        /// Veka changes the OpenGL state (bound framebuffer, program, textures, blending…): the host
        /// restores its own after each Veka call (SFML: `resetGLStates()`).
        ///
        /// # Safety
        /// The context is current and stays alive as long as the [`Gpu`] and everything made with it.
        pub unsafe fn from_opengl(
            mut get_proc_address: impl FnMut(&str) -> *const c_void,
        ) -> Result<Gpu, RenderError> {
            let err = |e: &dyn std::fmt::Display| RenderError::Other(format!("OpenGL: {e}"));
            // Opening the device binds wgpu's vertex array object and sets the pixel alignment: the host
            // gets its own state back afterwards.
            let host_gl = unsafe { glow::Context::from_loader_function(&mut get_proc_address) };
            let (host_vao, host_unpack, host_pack) = unsafe {
                (
                    host_gl.get_parameter_i32(glow::VERTEX_ARRAY_BINDING) as u32,
                    host_gl.get_parameter_i32(glow::UNPACK_ALIGNMENT),
                    host_gl.get_parameter_i32(glow::PACK_ALIGNMENT),
                )
            };
            let exposed = unsafe {
                wgpu::hal::gles::Adapter::new_external(
                    &mut get_proc_address,
                    wgpu::GlBackendOptions::default(),
                )
            }
            .ok_or_else(|| {
                err(&"the current context is not usable by Veka (OpenGL 3.3 or OpenGL ES 3.0 needed)")
            })?;
            // The adapter comes from the host's context: the instance itself opens no backend.
            let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
                backends: wgpu::Backends::empty(),
                ..wgpu::InstanceDescriptor::new_without_display_handle()
            });
            let adapter = unsafe { instance.create_adapter_from_hal::<Gles>(exposed) };
            let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                label: Some("veka host"),
                required_features: wgpu::Features::empty(),
                required_limits: limits_for(&adapter),
                ..Default::default()
            }))
            .map_err(|e| err(&e))?;
            // Opening the device bound wgpu's vertex array object: Veka binds it again around its work.
            let opengl_vao = unsafe {
                let hal = device
                    .as_hal::<Gles>()
                    .ok_or_else(|| err(&"not an OpenGL device"))?;
                let gl = hal.context().lock();
                gl.get_parameter_i32(glow::VERTEX_ARRAY_BINDING) as u32
            };
            unsafe {
                host_gl.bind_vertex_array(NonZeroU32::new(host_vao).map(glow::NativeVertexArray));
                host_gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, host_unpack);
                host_gl.pixel_store_i32(glow::PACK_ALIGNMENT, host_pack);
            }
            Ok(Gpu {
                instance,
                adapter,
                device,
                queue,
                opengl_vao,
            })
        }

        /// OpenGL host: saves the host's state that wgpu relies on or changes, sets wgpu's (its vertex
        /// array object, pixel alignment 1, sRGB writes), runs `f`, and puts the host's state back.
        /// Other backends: runs `f`.
        pub fn opengl_scope<R>(&self, f: impl FnOnce() -> R) -> R {
            let Some(vao) = NonZeroU32::new(self.opengl_vao) else {
                return f();
            };
            let Some(hal) = (unsafe { self.device.as_hal::<Gles>() }) else {
                return f();
            };
            let saved = {
                let gl = hal.context().lock();
                // SAFETY: the host's context is current (contract of `from_opengl`).
                unsafe {
                    let desktop = !gl.version().is_embedded;
                    let mut viewport = [0i32; 4];
                    gl.get_parameter_i32_slice(glow::VIEWPORT, &mut viewport);
                    let saved = SavedGl {
                        vao: gl.get_parameter_i32(glow::VERTEX_ARRAY_BINDING) as u32,
                        draw_fbo: gl.get_parameter_i32(glow::DRAW_FRAMEBUFFER_BINDING) as u32,
                        read_fbo: gl.get_parameter_i32(glow::READ_FRAMEBUFFER_BINDING) as u32,
                        program: gl.get_parameter_i32(glow::CURRENT_PROGRAM) as u32,
                        array_buffer: gl.get_parameter_i32(glow::ARRAY_BUFFER_BINDING) as u32,
                        active_texture: gl.get_parameter_i32(glow::ACTIVE_TEXTURE) as u32,
                        unpack: gl.get_parameter_i32(glow::UNPACK_ALIGNMENT),
                        pack: gl.get_parameter_i32(glow::PACK_ALIGNMENT),
                        viewport,
                        blend: gl.is_enabled(glow::BLEND),
                        scissor: gl.is_enabled(glow::SCISSOR_TEST),
                        cull: gl.is_enabled(glow::CULL_FACE),
                        depth: gl.is_enabled(glow::DEPTH_TEST),
                        stencil: gl.is_enabled(glow::STENCIL_TEST),
                        srgb: desktop.then(|| gl.is_enabled(glow::FRAMEBUFFER_SRGB)),
                        units: std::array::from_fn(|i| {
                            gl.active_texture(glow::TEXTURE0 + i as u32);
                            (
                                gl.get_parameter_i32(glow::SAMPLER_BINDING) as u32,
                                gl.get_parameter_i32(glow::TEXTURE_BINDING_2D) as u32,
                            )
                        }),
                    };
                    gl.bind_vertex_array(Some(glow::NativeVertexArray(vao)));
                    gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
                    gl.pixel_store_i32(glow::PACK_ALIGNMENT, 1);
                    if desktop {
                        gl.enable(glow::FRAMEBUFFER_SRGB);
                    }
                    saved
                }
            };
            let r = f();
            let gl = hal.context().lock();
            // SAFETY: as above; the names were the host's, 0 for none.
            unsafe {
                let set = |cap, on: bool| if on { gl.enable(cap) } else { gl.disable(cap) };
                gl.bind_vertex_array(NonZeroU32::new(saved.vao).map(glow::NativeVertexArray));
                gl.bind_framebuffer(
                    glow::DRAW_FRAMEBUFFER,
                    NonZeroU32::new(saved.draw_fbo).map(glow::NativeFramebuffer),
                );
                gl.bind_framebuffer(
                    glow::READ_FRAMEBUFFER,
                    NonZeroU32::new(saved.read_fbo).map(glow::NativeFramebuffer),
                );
                gl.use_program(NonZeroU32::new(saved.program).map(glow::NativeProgram));
                gl.bind_buffer(
                    glow::ARRAY_BUFFER,
                    NonZeroU32::new(saved.array_buffer).map(glow::NativeBuffer),
                );
                // wgpu's sampler objects would override the host's texture parameters (and make its
                // textures without mipmaps incomplete).
                for (i, (sampler, texture)) in saved.units.iter().enumerate() {
                    gl.active_texture(glow::TEXTURE0 + i as u32);
                    gl.bind_sampler(i as u32, NonZeroU32::new(*sampler).map(glow::NativeSampler));
                    gl.bind_texture(
                        glow::TEXTURE_2D,
                        NonZeroU32::new(*texture).map(glow::NativeTexture),
                    );
                }
                gl.active_texture(saved.active_texture);
                gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, saved.unpack);
                gl.pixel_store_i32(glow::PACK_ALIGNMENT, saved.pack);
                let [x, y, w, h] = saved.viewport;
                gl.viewport(x, y, w, h);
                set(glow::BLEND, saved.blend);
                set(glow::SCISSOR_TEST, saved.scissor);
                set(glow::CULL_FACE, saved.cull);
                set(glow::DEPTH_TEST, saved.depth);
                set(glow::STENCIL_TEST, saved.stencil);
                if let Some(srgb) = saved.srgb {
                    set(glow::FRAMEBUFFER_SRGB, srgb);
                }
            }
            r
        }

        /// An OpenGL texture of the host (its name, `GL_TEXTURE_2D`) as a texture of this GPU (made by
        /// [`Gpu::from_opengl`]), without copy. The host keeps it alive as long as Veka uses it.
        ///
        /// Rows go from the top as in the other backends: an image the host drew with OpenGL is upside
        /// down (`Image::region` with `v0 > v1`, or the host flips it when it shows Veka's picture).
        ///
        /// # Safety
        /// `name` is a texture of the host's context, of this size and format, with storage allocated.
        pub unsafe fn texture_from_opengl(
            &self,
            name: u32,
            width: u32,
            height: u32,
            format: HostFormat,
            usage: HostTextureUse,
        ) -> Result<wgpu::Texture, RenderError> {
            let name =
                NonZeroU32::new(name).ok_or_else(|| RenderError::Other("OpenGL: texture name 0".into()))?;
            let hal = unsafe {
                let device = self
                    .device
                    .as_hal::<Gles>()
                    .ok_or_else(|| RenderError::Other("not an OpenGL GPU".into()))?;
                device.texture_from_raw(
                    name,
                    &hal_desc(width, height, format, usage),
                    Some(Box::new(|| {})),
                )
            };
            Ok(unsafe {
                self.device.create_texture_from_hal::<Gles>(
                    hal,
                    &texture_desc(width, height, format, usage),
                    usage.state(),
                )
            })
        }
    }
}

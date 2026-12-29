//! Live images: textures filled by other code, shown without copy, drawn again when a new frame is said.
//!
//! Without a GPU (not even a software one) the tests stop without failing.

use veka_foundation::Rect;
use veka_graphics::{DrawList, Image};
use veka_render_wgpu::live::LiveImage;
use veka_render_wgpu::{FrameInfo, Gpu, HostFormat, OffscreenRenderer};

const W: u32 = 16;

/// The color in the middle of a picture that shows `image`.
fn shown(r: &mut OffscreenRenderer, image: &Image) -> [u8; 4] {
    let mut list = DrawList::new();
    let whole = Rect::new(0.0, 0.0, 1.0, 1.0);
    list.image(image, Rect::new(0.0, 0.0, W as f32, W as f32), whole, 1.0);
    let px = r.render_rgba(
        &list,
        FrameInfo {
            width: W,
            height: W,
            scale: 1.0,
        },
    );
    let i = ((W / 2 * W + W / 2) * 4) as usize;
    [px[i], px[i + 1], px[i + 2], px[i + 3]]
}

const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const NOTHING: [u8; 4] = [0; 4];

/// What every platform does with two textures `fill` paints.
fn two_textures(gpu: Gpu, handles: [u64; 2], mut fill: impl FnMut(usize, [u8; 4])) {
    let mut r = OffscreenRenderer::new(gpu.clone());
    // SAFETY: the textures of this test, of this size and format.
    let live = unsafe { LiveImage::from_native(&handles, W, W, HostFormat::Bgra8Unorm) }.unwrap();
    let image = live.image();
    assert_eq!(shown(&mut r, &image), NOTHING);

    fill(0, RED);
    live.show(0);
    assert!(r.wants_frame());
    assert_eq!(shown(&mut r, &image), RED, "{:?}", live.error());
    assert!(!r.wants_frame());

    // From another thread, into the other texture.
    fill(1, GREEN);
    let there = live.clone();
    std::thread::spawn(move || there.show(1)).join().unwrap();
    assert!(r.wants_frame());
    assert_eq!(shown(&mut r, &image), GREEN);

    // The first one again: the same texture, another frame.
    fill(0, BLUE);
    live.show(0);
    assert_eq!(shown(&mut r, &image), BLUE);
    fill(0, RED);
    live.show(0);
    assert!(r.wants_frame());
    assert_eq!(shown(&mut r, &image), RED);
    live.show(2);
    assert!(!r.wants_frame());

    // A renderer on another device of the same GPU, as the transparent windows of Windows.
    #[cfg(windows)]
    {
        let other = pollster::block_on(Gpu::new(gpu.instance.clone(), None)).unwrap();
        let mut second = OffscreenRenderer::new(other);
        assert_eq!(shown(&mut second, &image), RED, "{:?}", live.error());
    }

    // Let go: the views that still show it draw nothing.
    drop(live);
    assert!(r.wants_frame());
    assert_eq!(shown(&mut r, &image), NOTHING);
    assert!(!r.wants_frame());
}

/// Textures of the renderer's own device: a `VkImage` or an `id<MTLTexture>`.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn a_texture_of_the_same_device_is_shown_live() {
    #[cfg(target_os = "linux")]
    const BACKEND: wgpu::Backend = wgpu::Backend::Vulkan;
    #[cfg(target_os = "macos")]
    const BACKEND: wgpu::Backend = wgpu::Backend::Metal;
    let gpu = match Gpu::headless() {
        Ok(gpu) if gpu.adapter.get_info().backend == BACKEND => gpu,
        _ => {
            eprintln!("no {BACKEND:?}, test skipped");
            return;
        }
    };
    let textures = [(); 2].map(|_| {
        gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("live"),
            size: wgpu::Extent3d {
                width: W,
                height: W,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Bgra8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
    });
    let handles = textures.each_ref().map(|t| {
        // SAFETY: only read, the texture outlives the test.
        #[cfg(target_os = "linux")]
        unsafe {
            use ash::vk::Handle;
            t.as_hal::<wgpu::hal::api::Vulkan>()
                .unwrap()
                .raw_handle()
                .as_raw()
        }
        // SAFETY: as above.
        #[cfg(target_os = "macos")]
        unsafe {
            let texture = t.as_hal::<wgpu::hal::api::Metal>().unwrap();
            std::ptr::from_ref(texture.raw_handle()).cast::<()>() as usize as u64
        }
    });
    let fill = |i: usize, c: [u8; 4]| {
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        drop(enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("producer"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &textures[i].create_view(&Default::default()),
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: f64::from(c[0]) / 255.0,
                        g: f64::from(c[1]) / 255.0,
                        b: f64::from(c[2]) / 255.0,
                        a: 1.0,
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        }));
        enc.transition_resources(
            std::iter::empty(),
            std::iter::once(wgpu::wgt::TextureTransition {
                texture: &textures[i],
                selector: None,
                state: wgpu::TextureUses::RESOURCE,
            }),
        );
        gpu.queue.submit([enc.finish()]);
    };
    two_textures(gpu.clone(), handles, fill);
}

/// As a capture of a window does it: a Direct3D 11 device of its own, whose textures Veka opens on Direct3D 12.
#[cfg(windows)]
#[test]
fn a_direct3d_11_texture_is_shown_live() {
    use wgpu::hal::api::Dx12;
    use windows::Win32::Foundation::{CloseHandle, HMODULE};
    use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_UNKNOWN;
    use windows::Win32::Graphics::Direct3D11::*;
    use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
    use windows::Win32::Graphics::Dxgi::{DXGI_SHARED_RESOURCE_READ, IDXGIAdapter, IDXGIResource1};
    use windows::core::{Interface, PCWSTR};

    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::DX12,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let Ok(gpu) = pollster::block_on(Gpu::new(instance, None)) else {
        eprintln!("no D3D12, test skipped");
        return;
    };
    // SAFETY: calls of Direct3D on objects made here.
    unsafe {
        let adapter: IDXGIAdapter = gpu
            .adapter
            .as_hal::<Dx12>()
            .unwrap()
            .raw_adapter()
            .cast()
            .unwrap();
        let (mut device, mut context) = (None, None);
        D3D11CreateDevice(
            &adapter,
            D3D_DRIVER_TYPE_UNKNOWN,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            Some(&mut context),
        )
        .unwrap();
        let (device, context) = (device.unwrap(), context.unwrap());
        let targets = [(); 2].map(|_| {
            let desc = D3D11_TEXTURE2D_DESC {
                Width: W,
                Height: W,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32,
                CPUAccessFlags: 0,
                MiscFlags: (D3D11_RESOURCE_MISC_SHARED.0 | D3D11_RESOURCE_MISC_SHARED_NTHANDLE.0) as u32,
            };
            let mut texture = None;
            device.CreateTexture2D(&desc, None, Some(&mut texture)).unwrap();
            let texture = texture.unwrap();
            let handle = texture
                .cast::<IDXGIResource1>()
                .unwrap()
                .CreateSharedHandle(None, DXGI_SHARED_RESOURCE_READ.0, PCWSTR::null())
                .unwrap();
            let mut view = None;
            device
                .CreateRenderTargetView(&texture, None, Some(&mut view))
                .unwrap();
            (view.unwrap(), handle)
        });
        let mut done = None;
        let query = D3D11_QUERY_DESC {
            Query: D3D11_QUERY_EVENT,
            MiscFlags: 0,
        };
        device.CreateQuery(&query, Some(&mut done)).unwrap();
        let done = done.unwrap();
        let mut first = true;
        let fill = |i: usize, c: [u8; 4]| {
            // Closed as soon as the image has them: it keeps its own.
            if std::mem::take(&mut first) {
                for (_, handle) in &targets {
                    CloseHandle(*handle).unwrap();
                }
            }
            context.ClearRenderTargetView(&targets[i].0, &c.map(|v| f32::from(v) / 255.0));
            context.End(&done);
            context.Flush();
            // `S_FALSE` until the GPU is done.
            let mut over = windows::core::BOOL(0);
            while !over.as_bool() {
                context
                    .GetData(&done, Some((&raw mut over).cast()), size_of_val(&over) as u32, 0)
                    .unwrap();
                std::thread::yield_now();
            }
        };
        let handles = targets.each_ref().map(|(_, h)| h.0 as usize as u64);
        two_textures(gpu, handles, fill);
    }
}

#[test]
fn a_live_image_without_a_texture_is_refused() {
    // SAFETY: no texture is given.
    let none = unsafe { LiveImage::from_native(&[], W, W, HostFormat::Bgra8Unorm) };
    assert!(none.is_err());
}

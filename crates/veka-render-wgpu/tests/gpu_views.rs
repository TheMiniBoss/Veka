//! A GPU view whose drawing writes into its texture through the native objects, as a plugin does: what it
//! drew is shown, from the first frame of each texture.
//!
//! Metal and Vulkan (Linux) only: on D3D12 the textures are made natively. Without such a GPU, the test
//! stops without failing.

#![cfg(any(target_vendor = "apple", target_os = "linux"))]

use veka_foundation::Rect;
use veka_graphics::DrawList;
use veka_render_wgpu::gpu_views::{self, DREW, GpuDrawing, GpuFrame, GpuView};
use veka_render_wgpu::{FrameInfo, Gpu, Painter, read_back};

/// The frame's texture wrapped again from its native handle: a `wgpu::Texture` Veka's own knows nothing
/// about, like the one a plugin draws into.
fn wrap(frame: &GpuFrame) -> Option<wgpu::Texture> {
    let desc = wgpu::TextureDescriptor {
        label: Some("native alias"),
        size: wgpu::Extent3d {
            width: frame.width,
            height: frame.height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: gpu_views::FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    };
    match frame.gpu.adapter.get_info().backend {
        // SAFETY: the texture is alive for the call and retained by the wrapper.
        #[cfg(target_vendor = "apple")]
        wgpu::Backend::Metal => unsafe {
            use objc2::{rc::Retained, runtime::ProtocolObject};
            use objc2_metal::{MTLTexture, MTLTextureType};
            let raw = Retained::<ProtocolObject<dyn MTLTexture>>::retain(frame.native_texture.cast())?;
            let hal = wgpu::hal::metal::Device::texture_from_raw(
                raw,
                desc.format,
                MTLTextureType::Type2D,
                1,
                1,
                desc.size.into(),
                None,
            );
            Some(frame.gpu.device.create_texture_from_hal::<wgpu::hal::api::Metal>(
                hal,
                &desc,
                wgpu::TextureUses::UNINITIALIZED,
            ))
        },
        // SAFETY: the image belongs to the frame's texture, which outlives the wrapper; the drop callback
        // keeps wgpu from destroying it.
        #[cfg(target_os = "linux")]
        wgpu::Backend::Vulkan => unsafe {
            use wgpu::hal::api::Vulkan;
            let image = frame.texture.as_hal::<Vulkan>()?.raw_handle();
            let hal = frame.gpu.device.as_hal::<Vulkan>()?.texture_from_raw(
                image,
                &wgpu::hal::TextureDescriptor {
                    label: None,
                    size: desc.size,
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: desc.dimension,
                    format: desc.format,
                    usage: wgpu::TextureUses::COLOR_TARGET,
                    memory_flags: wgpu::hal::MemoryFlags::empty(),
                    view_formats: Vec::new(),
                },
                Some(Box::new(|| {})),
                wgpu::hal::vulkan::TextureMemory::External,
            );
            Some(frame.gpu.device.create_texture_from_hal::<Vulkan>(
                hal,
                &desc,
                wgpu::TextureUses::UNINITIALIZED,
            ))
        },
        _ => None,
    }
}

/// Fills the frame with red through the native texture.
struct Red;

impl GpuDrawing for Red {
    fn render(&mut self, frame: &GpuFrame) -> u32 {
        let texture = wrap(frame).expect("the native texture");
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = frame
            .gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::RED),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        frame.gpu.queue.submit([encoder.finish()]);
        DREW
    }
}

#[test]
fn a_frame_drawn_natively_is_shown_from_the_first_one() {
    let gpu = match Gpu::headless() {
        Ok(gpu) => gpu,
        Err(e) => {
            eprintln!("no GPU, test skipped: {e:?}");
            return;
        }
    };
    let backend = gpu.adapter.get_info().backend;
    let native = if cfg!(target_vendor = "apple") {
        wgpu::Backend::Metal
    } else {
        wgpu::Backend::Vulkan
    };
    if backend != native {
        eprintln!("{backend:?}, test skipped");
        return;
    }
    const SIZE: u32 = 32;
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("target"),
        size: wgpu::Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let target_view = target.create_view(&wgpu::TextureViewDescriptor::default());
    let view = GpuView::new(Box::new(Red));
    let mut list = DrawList::new();
    let rect = |side: f32| Rect::new(0.0, 0.0, side, side);
    list.image(&view.image(), rect(SIZE as f32), rect(1.0), 1.0);
    let mut painter = Painter::new(&gpu.device, format);
    let info = FrameInfo {
        width: SIZE,
        height: SIZE,
        scale: 1.0,
    };
    // A view alternates two textures: each is shown once right after its very first frame.
    for n in 0..2 {
        view.redraw();
        gpu_views::prepare(&gpu, &mut painter, 0, &list, 1.0, 0.0);
        painter.draw(&gpu.device, &gpu.queue, &list, info, &target_view);
        let pixels = read_back(&gpu, &target, SIZE, SIZE);
        let centre = ((SIZE / 2 * SIZE + SIZE / 2) * 4) as usize;
        assert_eq!(&pixels[centre..centre + 4], [255, 0, 0, 255], "frame {n}");
    }
}

#[test]
fn a_view_that_no_window_shows_does_not_make_them_draw() {
    let Ok(gpu) = Gpu::headless() else {
        eprintln!("no GPU, test skipped");
        return;
    };
    struct Animated;
    impl GpuDrawing for Animated {
        fn render(&mut self, _: &GpuFrame) -> u32 {
            DREW | gpu_views::AGAIN
        }
    }
    let view = GpuView::new(Box::new(Animated));
    let mut shown = DrawList::new();
    let rect = |side: f32| Rect::new(0.0, 0.0, side, side);
    shown.image(&view.image(), rect(32.0), rect(1.0), 1.0);
    let mut painter = Painter::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
    let mut frame = |list: &DrawList| gpu_views::prepare(&gpu, &mut painter, 7, list, 1.0, 0.0);
    frame(&shown);
    assert!(gpu_views::wants_frame(), "an animation on screen");
    frame(&DrawList::new());
    assert!(!gpu_views::wants_frame(), "the animation is hidden");
    view.redraw_handle().request();
    assert!(!gpu_views::wants_frame(), "a request of a hidden view waits");
    frame(&shown);
    assert!(gpu_views::wants_frame(), "back on screen");
}

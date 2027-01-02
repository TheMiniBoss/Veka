//! Host mode on the GPU: drawing into the host's target (cleared, or over what it holds), the host's
//! textures shown by `Image` (whole, a region, flipped), and, with Vulkan, Veka on the host's own device.
//!
//! Without a GPU (not even a software one) the tests stop without failing.

use veka_app::host::{Gpu, Host};
use veka_render_wgpu::read_back;
use veka_ui::Size;
use veka_ui::prelude::*;

const W: u32 = 64;

fn target(gpu: &Gpu, format: wgpu::TextureFormat) -> wgpu::Texture {
    gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("host target"),
        size: wgpu::Extent3d {
            width: W,
            height: W,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

/// The host paints its target in one color (its "game").
fn clear(gpu: &Gpu, texture: &wgpu::Texture, color: wgpu::Color) {
    let view = texture.create_view(&Default::default());
    let mut enc = gpu.device.create_command_encoder(&Default::default());
    drop(enc.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("host game"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: &view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(color),
                store: wgpu::StoreOp::Store,
            },
        })],
        ..Default::default()
    }));
    gpu.queue.submit([enc.finish()]);
}

fn px(img: &[u8], x: u32, y: u32) -> [u8; 4] {
    let i = ((y * W + x) * 4) as usize;
    [img[i], img[i + 1], img[i + 2], img[i + 3]]
}

fn near(a: [u8; 4], b: [u8; 4]) -> bool {
    a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= 3)
}

/// A square in the middle, the rest empty.
fn square() -> impl View {
    Rectangle().fill(Color::rgb(0.0, 0.0, 1.0)).frame(32, 32)
}

fn host(view: impl View) -> Option<Host> {
    match Host::headless(view) {
        Ok(mut h) => {
            h.resize(Size::new(W as f32, W as f32), 1.0);
            Some(h)
        }
        Err(e) => {
            eprintln!("no GPU, test skipped: {e}");
            None
        }
    }
}

#[test]
fn drawing_into_the_host_target_is_the_same_as_the_pixel_fallback() {
    let Some(mut h) = host(component(square)) else {
        return;
    };
    let pixels = h.render_rgba(0.0).expect("a picture").pixels;
    h.surface().invalidate();
    let t = target(h.gpu(), wgpu::TextureFormat::Rgba8UnormSrgb);
    assert!(h.render(0.0, &t, false));
    let drawn = read_back(h.gpu(), &t, W, W);
    assert_eq!(drawn, pixels);
    // At rest, a cleared target is not drawn again.
    assert!(!h.render(1.0, &t, false));
}

/// A host target without sRGB (most game back buffers, SFML textures) holds sRGB bytes, like the pixel
/// fallback: mid tones and transparency included.
#[test]
fn a_target_without_srgb_gets_srgb_bytes() {
    let Some(mut h) = host(component(|| {
        ZStack![
            Rectangle().fill(Color::rgb(0.5, 0.25, 0.75)).frame(40, 40),
            Rectangle().fill(Color::rgba(1.0, 1.0, 1.0, 0.5)).frame(20, 20),
        ]
    })) else {
        return;
    };
    let pixels = h.render_rgba(0.0).expect("a picture").pixels;
    h.surface().invalidate();
    let t = target(h.gpu(), wgpu::TextureFormat::Rgba8Unorm);
    assert!(h.render(0.0, &t, false));
    let drawn = read_back(h.gpu(), &t, W, W);
    // Opaque and empty pixels are the same; on the antialiased edges, the copy encodes the color before
    // premultiplying (right for a host that composites sRGB bytes), the pixel fallback after.
    let mut worst = 0;
    for (a, b) in drawn.chunks_exact(4).zip(pixels.chunks_exact(4)) {
        if b[3] == 255 || b[3] == 0 {
            worst = worst.max(a.iter().zip(b).map(|(x, y)| x.abs_diff(*y)).max().unwrap_or(0));
        }
    }
    assert!(worst <= 2, "worst difference {worst}");
    assert!(near(px(&drawn, 12, 12), px(&pixels, 12, 12)));
    assert!(px(&drawn, 32, 32)[0] > 150, "{:?}", px(&drawn, 32, 32));
}

#[test]
fn drawing_over_the_host_target_keeps_the_game_around() {
    let Some(mut h) = host(component(square)) else {
        return;
    };
    let t = target(h.gpu(), wgpu::TextureFormat::Rgba8UnormSrgb);
    for frame in 0..2 {
        // Each frame the host repaints its game, and Veka draws over it, even at rest.
        clear(h.gpu(), &t, wgpu::Color::RED);
        assert!(h.render(f64::from(frame), &t, true));
        let img = read_back(h.gpu(), &t, W, W);
        assert!(near(px(&img, 2, 2), [255, 0, 0, 255]), "{:?}", px(&img, 2, 2));
        assert!(near(px(&img, 32, 32), [0, 0, 255, 255]), "{:?}", px(&img, 32, 32));
    }
}

/// A 2 × 1 texture of the host: red on the left, green on the right.
fn host_texture(gpu: &Gpu) -> wgpu::Texture {
    let t = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("host texture"),
        size: wgpu::Extent3d {
            width: 2,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    gpu.queue.write_texture(
        t.as_image_copy(),
        &[255, 0, 0, 255, 0, 255, 0, 255],
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(8),
            rows_per_image: Some(1),
        },
        wgpu::Extent3d {
            width: 2,
            height: 1,
            depth_or_array_layers: 1,
        },
    );
    t
}

#[test]
fn a_host_texture_shows_whole_and_flipped() {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;
    let image: Rc<RefCell<Option<ImageData>>> = Rc::default();
    let flipped = Rc::new(Cell::new(false));
    let version: Rc<Cell<Option<State<u32>>>> = Rc::default();
    let Some(mut h) = host(component({
        let (image, flipped, version) = (image.clone(), flipped.clone(), version.clone());
        move || {
            let v = State::new(0u32);
            version.set(Some(v));
            let _ = v.get();
            match image.borrow().clone() {
                Some(img) => {
                    let e = Image(img).resizable();
                    let e = if flipped.get() {
                        e.image_region(1.0, 0.0, 0.0, 1.0)
                    } else {
                        e
                    };
                    e.frame(64, 64)
                }
                None => Text("").into_element(),
            }
        }
    })) else {
        return;
    };
    let texture = host_texture(h.gpu());
    *image.borrow_mut() = Some(h.add_texture(&texture));
    let bump = |version: &Rc<Cell<Option<State<u32>>>>| {
        let mut v = version.get().expect("the view ran");
        v += 1;
    };
    bump(&version);
    let t = target(h.gpu(), wgpu::TextureFormat::Rgba8UnormSrgb);
    assert!(h.render(0.0, &t, false));
    let img = read_back(h.gpu(), &t, W, W);
    assert!(near(px(&img, 4, 32), [255, 0, 0, 255]), "{:?}", px(&img, 4, 32));
    assert!(near(px(&img, 60, 32), [0, 255, 0, 255]), "{:?}", px(&img, 60, 32));
    // Flipped left to right (`u0 > u1`): green on the left.
    flipped.set(true);
    bump(&version);
    assert!(h.render(1.0, &t, false));
    let img = read_back(h.gpu(), &t, W, W);
    assert!(near(px(&img, 4, 32), [0, 255, 0, 255]), "{:?}", px(&img, 4, 32));
    assert!(near(px(&img, 60, 32), [255, 0, 0, 255]), "{:?}", px(&img, 60, 32));
    // The host changed the texture: Veka draws again.
    assert!(!h.render(2.0, &t, false));
    h.texture_changed();
    assert!(h.render(3.0, &t, false));
}

/// A host texture without sRGB format holds sRGB bytes (an SFML texture): shown on a target without
/// sRGB, the bytes come out as they went in.
#[test]
fn a_host_texture_without_srgb_keeps_its_bytes() {
    use std::cell::RefCell;
    use std::rc::Rc;
    let image: Rc<RefCell<Option<ImageData>>> = Rc::default();
    let Some(mut h) = host(component({
        let image = image.clone();
        move || match image.borrow().clone() {
            Some(img) => Image(img).resizable().frame(64, 64),
            None => Text("").into_element(),
        }
    })) else {
        return;
    };
    let texture = h.gpu().device.create_texture(&wgpu::TextureDescriptor {
        label: Some("host bytes"),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let bytes = [128, 64, 200, 255];
    h.gpu().queue.write_texture(
        texture.as_image_copy(),
        &bytes,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4),
            rows_per_image: Some(1),
        },
        wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
    );
    *image.borrow_mut() = Some(h.add_texture(&texture));
    h.refresh();
    let t = target(h.gpu(), wgpu::TextureFormat::Rgba8Unorm);
    assert!(h.render(0.0, &t, false));
    let img = read_back(h.gpu(), &t, W, W);
    assert!(near(px(&img, 32, 32), bytes), "{:?}", px(&img, 32, 32));
}

/// Veka on a Vulkan device it did not create: here the "host" is a wgpu device, whose raw objects are
/// handed to `Gpu::from_vulkan` as an engine would hand its own.
#[cfg(all(not(target_vendor = "apple"), not(target_arch = "wasm32")))]
#[test]
fn veka_draws_with_the_host_vulkan_device() {
    use veka_app::host::{HostFormat, HostTextureUse, VulkanDevice};
    use wgpu::hal::api::Vulkan;

    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::VULKAN,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let Ok(host_gpu) = pollster::block_on(Gpu::new(instance, None)) else {
        eprintln!("no Vulkan, test skipped");
        return;
    };
    // The host's game target, already drawn (so in COLOR_ATTACHMENT_OPTIMAL layout).
    let game = target(&host_gpu, wgpu::TextureFormat::Rgba8UnormSrgb);
    clear(&host_gpu, &game, wgpu::Color::RED);
    host_gpu
        .device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("GPU");

    let handles = unsafe {
        let inst = host_gpu.instance.as_hal::<Vulkan>().expect("Vulkan instance");
        let shared = inst.shared_instance();
        let dev = host_gpu.device.as_hal::<Vulkan>().expect("Vulkan device");
        VulkanDevice {
            get_instance_proc_addr: shared.entry().static_fn().get_instance_proc_addr,
            instance: shared.raw_instance().handle(),
            api_version: shared.instance_api_version(),
            instance_extensions: shared.extensions().to_vec(),
            physical_device: dev.raw_physical_device(),
            device: dev.raw_device().handle(),
            device_extensions: dev.enabled_device_extensions().to_vec(),
            queue_family_index: dev.queue_family_index(),
            queue_index: dev.queue_index(),
        }
    };
    let image = unsafe { game.as_hal::<Vulkan>().expect("Vulkan texture").raw_handle() };

    let gpu = unsafe { Gpu::from_vulkan(&handles) }.expect("Veka on the host's device");
    let mut h = Host::new(gpu, component(square));
    h.resize(Size::new(W as f32, W as f32), 1.0);
    let t = unsafe {
        h.gpu()
            .texture_from_vulkan(image, W, W, HostFormat::Rgba8UnormSrgb, HostTextureUse::Target)
    }
    .expect("the host's image");
    assert!(h.render(0.0, &t, true));
    h.gpu()
        .device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("GPU");
    // Read back through the host's own device: the game around, Veka's square in the middle.
    let img = read_back(&host_gpu, &game, W, W);
    assert!(near(px(&img, 2, 2), [255, 0, 0, 255]), "{:?}", px(&img, 2, 2));
    assert!(near(px(&img, 32, 32), [0, 0, 255, 255]), "{:?}", px(&img, 32, 32));
}

/// Veka on the host's Metal device and queue (here those of a wgpu device, as an engine would give its
/// own), drawing into the host's `MTLTexture`.
#[cfg(target_vendor = "apple")]
#[test]
fn veka_draws_with_the_host_metal_device() {
    use veka_app::host::{HostFormat, HostTextureUse};
    use wgpu::hal::api::Metal;

    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::METAL,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let Ok(host_gpu) = pollster::block_on(Gpu::new(instance, None)) else {
        eprintln!("no Metal, test skipped");
        return;
    };
    let game = target(&host_gpu, wgpu::TextureFormat::Rgba8UnormSrgb);
    clear(&host_gpu, &game, wgpu::Color::RED);
    host_gpu
        .device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("GPU");
    let (device, queue, texture) = unsafe {
        let dev = host_gpu.device.as_hal::<Metal>().expect("Metal device");
        let queue = host_gpu.queue.as_hal::<Metal>().expect("Metal queue");
        let tex = game.as_hal::<Metal>().expect("Metal texture");
        (
            std::ptr::from_ref(&**dev.raw_device()) as *mut std::ffi::c_void,
            std::ptr::from_ref(queue.as_raw()) as *mut std::ffi::c_void,
            std::ptr::from_ref(tex.raw_handle()) as *mut std::ffi::c_void,
        )
    };
    let gpu = unsafe { Gpu::from_metal(device, queue) }.expect("Veka on the host's device");
    let mut h = Host::new(gpu, component(square));
    h.resize(Size::new(W as f32, W as f32), 1.0);
    let t = unsafe {
        h.gpu()
            .texture_from_metal(texture, W, W, HostFormat::Rgba8UnormSrgb, HostTextureUse::Target)
    }
    .expect("the host's texture");
    assert!(h.render(0.0, &t, true));
    h.gpu()
        .device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("GPU");
    let img = read_back(&host_gpu, &game, W, W);
    assert!(near(px(&img, 2, 2), [255, 0, 0, 255]), "{:?}", px(&img, 2, 2));
    assert!(near(px(&img, 32, 32), [0, 0, 255, 255]), "{:?}", px(&img, 32, 32));
}

/// D3D12: Veka opens its own device on the host's adapter, and draws into a texture the host shared
/// with an NT handle. Here the "host" device is a wgpu one, as an engine's would be.
#[cfg(windows)]
#[test]
fn veka_draws_into_a_texture_the_d3d12_host_shared() {
    use veka_app::host::{HostFormat, HostTextureUse};
    use wgpu::hal::api::Dx12;
    use windows::Win32::Graphics::Direct3D12::*;
    use windows::Win32::Graphics::Dxgi::Common::*;
    use windows::core::Interface;

    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::DX12,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let Ok(host_gpu) = pollster::block_on(Gpu::new(instance, None)) else {
        eprintln!("no D3D12, test skipped");
        return;
    };
    let (device_ptr, handle) = unsafe {
        let dev = host_gpu.device.as_hal::<Dx12>().expect("D3D12 device");
        let device = dev.raw_device();
        let heap = D3D12_HEAP_PROPERTIES {
            Type: D3D12_HEAP_TYPE_DEFAULT,
            ..Default::default()
        };
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Width: u64::from(W),
            Height: W,
            DepthOrArraySize: 1,
            MipLevels: 1,
            Format: DXGI_FORMAT_R8G8B8A8_UNORM_SRGB,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
            Flags: D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET | D3D12_RESOURCE_FLAG_ALLOW_SIMULTANEOUS_ACCESS,
            ..Default::default()
        };
        let mut resource: Option<ID3D12Resource> = None;
        device
            .CreateCommittedResource(
                &heap,
                D3D12_HEAP_FLAG_SHARED,
                &desc,
                D3D12_RESOURCE_STATE_COMMON,
                None,
                &mut resource,
            )
            .expect("a shared texture");
        let resource = resource.expect("resource");
        let handle = device
            .CreateSharedHandle(&resource, None, 0x1000_0000, None)
            .expect("a shared handle");
        (device.as_raw(), handle)
    };
    let gpu = unsafe { Gpu::from_d3d12(device_ptr) }.expect("Veka on the host's adapter");
    let mut h = Host::new(gpu, component(square));
    h.resize(Size::new(W as f32, W as f32), 1.0);
    let t = unsafe {
        h.gpu()
            .texture_from_d3d12_shared(handle.0, W, W, HostFormat::Rgba8UnormSrgb, HostTextureUse::Target)
    }
    .expect("the shared texture");
    assert!(h.render(0.0, &t, false));
    let img = read_back(h.gpu(), &t, W, W);
    assert_eq!(px(&img, 2, 2)[3], 0, "{:?}", px(&img, 2, 2));
    assert!(near(px(&img, 32, 32), [0, 0, 255, 255]), "{:?}", px(&img, 32, 32));
}

/// Veka in the host's OpenGL context (as SFML would give it), drawing into the host's OpenGL texture.
/// The "host" here is a desktop OpenGL 3.3 context made with EGL, without window.
#[cfg(all(feature = "opengl", target_os = "linux"))]
#[test]
fn veka_draws_into_the_host_opengl_texture() {
    use glow::HasContext;
    use khronos_egl as egl;
    use veka_app::host::{HostFormat, HostTextureUse};

    // The host's context.
    let Ok(lib) = (unsafe { egl::DynamicInstance::<egl::EGL1_5>::load_required() }) else {
        eprintln!("no EGL 1.5, test skipped");
        return;
    };
    const PLATFORM_SURFACELESS_MESA: egl::Enum = 0x31DD;
    let Ok(display) = (unsafe {
        lib.get_platform_display(
            PLATFORM_SURFACELESS_MESA,
            egl::DEFAULT_DISPLAY,
            &[egl::ATTRIB_NONE],
        )
    }) else {
        eprintln!("no surfaceless EGL display, test skipped");
        return;
    };
    if lib.initialize(display).is_err() || lib.bind_api(egl::OPENGL_API).is_err() {
        eprintln!("no desktop OpenGL through EGL, test skipped");
        return;
    }
    let config = lib.choose_first_config(
        display,
        &[
            egl::SURFACE_TYPE,
            egl::PBUFFER_BIT,
            egl::RENDERABLE_TYPE,
            egl::OPENGL_BIT,
            egl::NONE,
        ],
    );
    let Ok(Some(config)) = config else {
        eprintln!("no EGL config, test skipped");
        return;
    };
    let Ok(context) = lib.create_context(
        display,
        config,
        None,
        &[
            egl::CONTEXT_MAJOR_VERSION,
            3,
            egl::CONTEXT_MINOR_VERSION,
            3,
            egl::CONTEXT_OPENGL_PROFILE_MASK,
            egl::CONTEXT_OPENGL_CORE_PROFILE_BIT,
            egl::NONE,
        ],
    ) else {
        eprintln!("no OpenGL 3.3 context, test skipped");
        return;
    };
    lib.make_current(display, None, None, Some(context))
        .expect("context current");
    let load = |name: &str| {
        lib.get_proc_address(name)
            .map_or(std::ptr::null(), |f| f as *const std::ffi::c_void)
    };
    let gl = unsafe { glow::Context::from_loader_function(load) };

    // The host's game texture: RGBA8, painted red (its "game").
    let (texture, fbo) = unsafe {
        let t = gl.create_texture().expect("texture");
        gl.bind_texture(glow::TEXTURE_2D, Some(t));
        gl.tex_storage_2d(glow::TEXTURE_2D, 1, glow::RGBA8, W as i32, W as i32);
        let fbo = gl.create_framebuffer().expect("framebuffer");
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
        gl.framebuffer_texture_2d(
            glow::FRAMEBUFFER,
            glow::COLOR_ATTACHMENT0,
            glow::TEXTURE_2D,
            Some(t),
            0,
        );
        gl.clear_color(1.0, 0.0, 0.0, 1.0);
        gl.clear(glow::COLOR_BUFFER_BIT);
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        (t, fbo)
    };

    let gpu = unsafe { Gpu::from_opengl(load) }.expect("Veka in the host's context");
    assert_eq!(gpu.adapter.get_info().backend, wgpu::Backend::Gl);
    // A blue bar along the top: rows go from the top, as with the other backends.
    let mut h = Host::new(
        gpu,
        component(|| {
            VStack![spacing: 0;
                Rectangle().fill(Color::rgb(0.0, 0.0, 1.0)).frame(64, 16),
                Spacer(),
            ]
        }),
    );
    h.resize(Size::new(W as f32, W as f32), 1.0);
    let t = unsafe {
        h.gpu().texture_from_opengl(
            texture.0.get(),
            W,
            W,
            HostFormat::Rgba8Unorm,
            HostTextureUse::Target,
        )
    }
    .expect("the host's texture");
    // The host has its own vertex array object and framebuffer bound: Veka uses its own and gives the
    // host's back.
    let host_vao = unsafe {
        let vao = gl.create_vertex_array().expect("vertex array");
        gl.bind_vertex_array(Some(vao));
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
        vao
    };
    for frame in 0..2 {
        assert!(h.render(f64::from(frame), &t, true));
        unsafe {
            assert_eq!(
                gl.get_parameter_i32(glow::VERTEX_ARRAY_BINDING) as u32,
                host_vao.0.get()
            );
            assert_eq!(
                gl.get_parameter_i32(glow::DRAW_FRAMEBUFFER_BINDING) as u32,
                fbo.0.get()
            );
        }
    }

    // Read back by the host itself, with OpenGL.
    let mut img = vec![0u8; (W * W * 4) as usize];
    unsafe {
        gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(fbo));
        gl.read_pixels(
            0,
            0,
            W as i32,
            W as i32,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelPackData::Slice(Some(&mut img)),
        );
    }
    // glReadPixels gives the rows in memory order: the first one is the top of Veka's picture.
    assert!(near(px(&img, 32, 2), [0, 0, 255, 255]), "{:?}", px(&img, 32, 2));
    assert!(near(px(&img, 32, 40), [255, 0, 0, 255]), "{:?}", px(&img, 32, 40));
    drop(h);
    lib.make_current(display, None, None, None).ok();
    lib.destroy_context(display, context).ok();
}

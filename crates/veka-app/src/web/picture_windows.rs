//! What a page looks like, for the materials of Veka over it: the system captures the visual of the page, which
//! holds nothing of Veka's own, without a frame around it nor a question to the user. A page that does not move
//! gives no frame.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use veka_graphics::Image;
use veka_render_wgpu::HostFormat;
use veka_render_wgpu::live::LiveImage;
use windows::Foundation::TypedEventHandler;
use windows::Graphics::Capture::{Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession};
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Graphics::SizeInt32;
use windows::UI::Composition::Visual;
use windows::Win32::Foundation::{CloseHandle, E_FAIL, HANDLE, LUID};
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, DXGI_SHARED_RESOURCE_READ, IDXGIAdapter1, IDXGIDevice, IDXGIFactory4, IDXGIResource1,
};
use windows::Win32::System::WinRT::Direct3D11::{
    CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess,
};
use windows::core::{Error, Interface, PCWSTR, Result};

use crate::capture::{Gpu, Kind};

/// Filled in turn: the one on screen is never written.
const TEXTURES: usize = 3;

/// The capture of a page. It ends when dropped.
pub(super) struct Picture {
    pub size: (u32, u32),
    live: LiveImage,
    filled: Arc<AtomicBool>,
    session: GraphicsCaptureSession,
    pool: Direct3D11CaptureFramePool,
}

/// What the frames need: used by one of them at a time.
struct Work {
    gpu: Gpu,
    textures: Vec<ID3D11Texture2D>,
    live: LiveImage,
    next: usize,
}

// SAFETY: made for this capture alone, and behind a lock.
unsafe impl Send for Work {}

impl Picture {
    /// Captures `visual`, `size` pixels, on the GPU `adapter` (the one that draws the window).
    pub fn start(visual: &Visual, size: (u32, u32), adapter: u64) -> Result<Self> {
        let pixels = SizeInt32 {
            Width: size.0 as i32,
            Height: size.1 as i32,
        };
        // SAFETY: objects made here; the handles are closed once, after Veka took its own.
        unsafe {
            let factory: IDXGIFactory4 = CreateDXGIFactory1()?;
            let adapter: IDXGIAdapter1 = factory.EnumAdapterByLuid(LUID {
                LowPart: adapter as u32,
                HighPart: (adapter >> 32) as i32,
            })?;
            let gpu = Gpu::new(&adapter)?;
            let (mut textures, mut handles) = (Vec::new(), Vec::<HANDLE>::new());
            for _ in 0..TEXTURES {
                let t = gpu.texture(size, Kind::Shared)?;
                let resource: IDXGIResource1 = t.cast()?;
                handles.push(resource.CreateSharedHandle(
                    None,
                    DXGI_SHARED_RESOURCE_READ.0,
                    PCWSTR::null(),
                )?);
                textures.push(t);
            }
            let native: Vec<u64> = handles.iter().map(|h| h.0 as usize as u64).collect();
            let live = LiveImage::from_native(&native, size.0, size.1, HostFormat::Bgra8Unorm);
            for h in handles {
                let _ = CloseHandle(h);
            }
            let live = live.map_err(|e| Error::new(E_FAIL, e.to_string()))?;

            let device: IDirect3DDevice =
                CreateDirect3D11DeviceFromDXGIDevice(&gpu.device.cast::<IDXGIDevice>()?)?.cast()?;
            let item = GraphicsCaptureItem::CreateFromVisual(visual)?;
            let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
                &device,
                DirectXPixelFormat::B8G8R8A8UIntNormalized,
                2,
                pixels,
            )?;
            let filled = Arc::new(AtomicBool::new(false));
            let (work, first) = (
                Mutex::new(Work {
                    gpu,
                    textures,
                    live: live.clone(),
                    next: 0,
                }),
                filled.clone(),
            );
            pool.FrameArrived(&TypedEventHandler::new(
                move |pool: windows::core::Ref<'_, Direct3D11CaptureFramePool>, _| {
                    let Some(pool) = pool.as_ref() else { return Ok(()) };
                    let mut work = work.lock().unwrap_or_else(PoisonError::into_inner);
                    work.take(pool)?;
                    if !first.swap(true, Ordering::AcqRel) {
                        // Wakes the app, which gives the picture to the page.
                        veka_ui::run_on_main_thread(|| {});
                    }
                    Ok(())
                },
            ))?;
            let session = pool.CreateCaptureSession(&item)?;
            // Not there before Windows 10 2004; the pointer is then in the picture.
            let _ = session.SetIsCursorCaptureEnabled(false);
            session.StartCapture()?;
            Ok(Self {
                size,
                live,
                filled,
                session,
                pool,
            })
        }
    }

    /// The live image, once it holds a frame.
    pub fn image(&self) -> Option<Image> {
        self.filled.load(Ordering::Acquire).then(|| self.live.image())
    }
}

impl Drop for Picture {
    fn drop(&mut self) {
        let _ = self.session.Close();
        let _ = self.pool.Close();
    }
}

impl Work {
    /// Shows the last frame of `pool`.
    fn take(&mut self, pool: &Direct3D11CaptureFramePool) -> Result<()> {
        let mut last = None;
        while let Ok(frame) = pool.TryGetNextFrame() {
            last = Some(frame);
        }
        let Some(frame) = last else { return Ok(()) };
        let access: IDirect3DDxgiInterfaceAccess = frame.Surface()?.cast()?;
        // SAFETY: the frame and the textures have the size and the format of the pool.
        unsafe {
            let texture: ID3D11Texture2D = access.GetInterface()?;
            self.gpu.context.CopyResource(&self.textures[self.next], &texture);
            self.gpu.finish();
        }
        let _ = frame.Close();
        self.live.show(self.next);
        self.next = (self.next + 1) % TEXTURES;
        Ok(())
    }
}

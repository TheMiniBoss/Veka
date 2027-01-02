//! Desktop Duplication: the screen as the system composes it, without a frame around it nor a question to the
//! user. The windows that ask are left out with their display affinity.

use std::sync::Arc;
use std::time::Duration;

use raw_window_handle::RawWindowHandle;
use veka_render_wgpu::HostFormat;
use veka_render_wgpu::live::LiveImage;
use windows::Win32::Foundation::{CloseHandle, HANDLE, HMODULE, HWND, RECT};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_UNKNOWN;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE, D3D11_BOX, D3D11_CPU_ACCESS_READ,
    D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_MAP_READ, D3D11_MAPPED_SUBRESOURCE, D3D11_QUERY_DESC,
    D3D11_QUERY_EVENT, D3D11_RESOURCE_MISC_SHARED, D3D11_RESOURCE_MISC_SHARED_NTHANDLE, D3D11_SDK_VERSION,
    D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT, D3D11_USAGE_STAGING, D3D11CreateDevice, ID3D11Device,
    ID3D11DeviceContext, ID3D11Query, ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_MODE_ROTATION_IDENTITY, DXGI_MODE_ROTATION_UNSPECIFIED, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, DXGI_ERROR_UNSUPPORTED, DXGI_ERROR_WAIT_TIMEOUT, DXGI_OUTDUPL_FRAME_INFO,
    DXGI_OUTDUPL_MOVE_RECT, DXGI_SHARED_RESOURCE_READ, IDXGIAdapter1, IDXGIFactory1, IDXGIOutput1,
    IDXGIOutputDuplication, IDXGIResource, IDXGIResource1,
};
use windows::Win32::UI::WindowsAndMessaging::{SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE, WDA_NONE};
use windows::core::{Interface, PCWSTR, Result};

use super::{Region, Seen, Shared, refused};

/// Filled in turn: the one on screen is never written.
const TEXTURES: usize = 3;

/// How long the thread sleeps at most when the screen does not change: it must see that it has to stop.
const WAIT_MS: u32 = 100;

pub(super) struct Capture;

impl Capture {
    pub fn start(
        screen: &str,
        size: (u32, u32),
        shared: &Arc<Shared>,
        _: &[RawWindowHandle],
    ) -> Option<Self> {
        let (screen, shared) = (screen.to_owned(), shared.clone());
        std::thread::Builder::new()
            .name("veka-capture".into())
            .spawn(move || {
                // SAFETY: this thread makes all the objects it uses.
                if let Err(e) = unsafe { run(&screen, size, &shared) } {
                    refused(&e.to_string());
                }
                // An old picture would show a desktop that is no longer there.
                shared.gone();
            })
            .ok()
            .map(|_| Self)
    }

    /// The affinity of the windows is enough.
    pub fn set_windows(&self, _: &[RawWindowHandle]) {}

    /// Moving a window changes the screen: the thread wakes.
    pub fn moved(&self) {}
}

/// Leaves the window out of every capture of the screen, or puts it back.
pub(super) fn leave_out(window: RawWindowHandle, out: bool) {
    if let RawWindowHandle::Win32(w) = window {
        let affinity = if out { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE };
        // SAFETY: a window of this process; the system refuses one that is closed.
        let _ = unsafe { SetWindowDisplayAffinity(HWND(w.hwnd.get() as *mut _), affinity) };
    }
}

/// The screen `name` (`\\.\DISPLAY1`) and the GPU it is plugged in.
unsafe fn output(name: &str) -> Result<Option<(IDXGIAdapter1, IDXGIOutput1)>> {
    // SAFETY: calls without pointers.
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1()?;
        let mut a = 0;
        while let Ok(adapter) = factory.EnumAdapters1(a) {
            a += 1;
            let mut o = 0;
            while let Ok(output) = adapter.EnumOutputs(o) {
                o += 1;
                let desc = output.GetDesc()?;
                let end = desc.DeviceName.iter().position(|&c| c == 0).unwrap_or(32);
                if String::from_utf16_lossy(&desc.DeviceName[..end]) != name {
                    continue;
                }
                // The system gives a turned screen as its panel is: not the picture that is on it.
                if ![DXGI_MODE_ROTATION_IDENTITY, DXGI_MODE_ROTATION_UNSPECIFIED].contains(&desc.Rotation) {
                    return Ok(None);
                }
                return Ok(Some((adapter, output.cast()?)));
            }
        }
        Ok(None)
    }
}

/// A Direct3D 11 device that fills textures for Veka.
pub(crate) struct Gpu {
    pub device: ID3D11Device,
    pub context: ID3D11DeviceContext,
    done: ID3D11Query,
}

impl Gpu {
    pub unsafe fn new(adapter: &IDXGIAdapter1) -> Result<Self> {
        let (mut device, mut context, mut done) = (None, None, None);
        // SAFETY: pointers to local variables.
        unsafe {
            D3D11CreateDevice(
                adapter,
                D3D_DRIVER_TYPE_UNKNOWN,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )?;
            let device: ID3D11Device = device.ok_or(DXGI_ERROR_UNSUPPORTED)?;
            let query = D3D11_QUERY_DESC {
                Query: D3D11_QUERY_EVENT,
                MiscFlags: 0,
            };
            device.CreateQuery(&query, Some(&mut done))?;
            Ok(Self {
                device,
                context: context.ok_or(DXGI_ERROR_UNSUPPORTED)?,
                done: done.ok_or(DXGI_ERROR_UNSUPPORTED)?,
            })
        }
    }

    pub unsafe fn texture(&self, size: (u32, u32), kind: Kind) -> Result<ID3D11Texture2D> {
        let (usage, bind, cpu, misc) = match kind {
            Kind::Shared => (
                D3D11_USAGE_DEFAULT,
                D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0,
                0,
                D3D11_RESOURCE_MISC_SHARED.0 | D3D11_RESOURCE_MISC_SHARED_NTHANDLE.0,
            ),
            Kind::Kept => (D3D11_USAGE_DEFAULT, D3D11_BIND_SHADER_RESOURCE.0, 0, 0),
            Kind::Read => (D3D11_USAGE_STAGING, 0, D3D11_CPU_ACCESS_READ.0, 0),
        };
        let desc = D3D11_TEXTURE2D_DESC {
            Width: size.0,
            Height: size.1,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: usage,
            BindFlags: bind as u32,
            CPUAccessFlags: cpu as u32,
            MiscFlags: misc as u32,
        };
        let mut texture = None;
        // SAFETY: pointers to local variables.
        unsafe { self.device.CreateTexture2D(&desc, None, Some(&mut texture)) }?;
        texture.ok_or_else(|| DXGI_ERROR_UNSUPPORTED.into())
    }

    /// Waits until the GPU did what it was told.
    pub unsafe fn finish(&self) {
        // SAFETY: the objects of this thread.
        unsafe {
            self.context.End(&self.done);
            self.context.Flush();
            // `S_FALSE` (not done yet) leaves the value at 0. A lost device answers an error.
            let mut done = 0i32;
            while self
                .context
                .GetData(&self.done, Some((&raw mut done).cast()), 4, 0)
                .is_ok()
                && done == 0
            {
                std::thread::sleep(Duration::from_micros(500));
            }
        }
    }

    /// Whether `frame` differs, in `regions`, from the last one seen.
    unsafe fn changed(
        &self,
        frame: &ID3D11Texture2D,
        read: &ID3D11Texture2D,
        regions: &[Region],
        seen: &mut Seen,
    ) -> Result<bool> {
        // SAFETY: the regions are inside the textures, which have the same size; the rows are read while mapped.
        unsafe {
            for r in regions {
                let part = D3D11_BOX {
                    left: r[0],
                    top: r[1],
                    front: 0,
                    right: r[2],
                    bottom: r[3],
                    back: 1,
                };
                self.context
                    .CopySubresourceRegion(read, 0, r[0], r[1], 0, frame, 0, Some(&part));
            }
            // `Map` would wait for the GPU with the processor at full speed.
            self.finish();
            let mut map = D3D11_MAPPED_SUBRESOURCE::default();
            self.context.Map(read, 0, D3D11_MAP_READ, 0, Some(&mut map))?;
            let (data, pitch) = (map.pData.cast::<u8>().cast_const(), map.RowPitch as usize);
            let changed = seen.changed(regions.iter().flat_map(|r| {
                let (x, len) = (r[0] as usize * 4, (r[2] - r[0]) as usize * 4);
                (r[1] as usize..r[3] as usize)
                    .map(move |y| std::slice::from_raw_parts(data.add(y * pitch + x), len))
            }));
            self.context.Unmap(read, 0);
            Ok(changed)
        }
    }
}

/// Whether the frame just acquired may have changed something in `regions`: the system lists what it drew again.
/// Most changes are elsewhere on the screen, and reading the pixels to compare them is what costs.
unsafe fn touches(d: &IDXGIOutputDuplication, info: &DXGI_OUTDUPL_FRAME_INFO, regions: &[Region]) -> bool {
    let room = info.TotalMetadataBufferSize as usize;
    if room == 0 {
        return true;
    }
    let mut moves = vec![DXGI_OUTDUPL_MOVE_RECT::default(); room / size_of::<DXGI_OUTDUPL_MOVE_RECT>() + 1];
    let mut dirty = vec![RECT::default(); room / size_of::<RECT>() + 1];
    let (mut moved, mut drawn) = (0, 0);
    // SAFETY: each list has room for all that the system keeps for this frame.
    let read = unsafe {
        d.GetFrameMoveRects(size_of_val(&moves[..]) as u32, moves.as_mut_ptr(), &mut moved)
            .and_then(|()| {
                d.GetFrameDirtyRects(size_of_val(&dirty[..]) as u32, dirty.as_mut_ptr(), &mut drawn)
            })
    };
    if read.is_err() {
        return true;
    }
    moves.truncate(moved as usize / size_of::<DXGI_OUTDUPL_MOVE_RECT>());
    dirty.truncate(drawn as usize / size_of::<RECT>());
    moves
        .iter()
        .map(|m| &m.DestinationRect)
        .chain(&dirty)
        .any(|r| regions.iter().any(|region| overlap(r, region)))
}

fn overlap(r: &RECT, region: &Region) -> bool {
    let [left, top, right, bottom] = region.map(|v| v as i32);
    r.left < right && r.right > left && r.top < bottom && r.bottom > top
}

pub(crate) enum Kind {
    /// Opened by the renderer of Veka.
    Shared,
    Kept,
    Read,
}

unsafe fn run(screen: &str, size: (u32, u32), shared: &Shared) -> Result<()> {
    // SAFETY: the objects are made here and used only by this thread; the handles are closed once, after
    // Veka took its own.
    unsafe {
        let Some((adapter, output)) = output(screen)? else {
            refused("a turned screen cannot be captured: the window keeps the blur of the system");
            return Ok(());
        };
        let gpu = Gpu::new(&adapter)?;
        let mut textures = Vec::new();
        let mut handles: Vec<HANDLE> = Vec::new();
        for _ in 0..TEXTURES {
            let t = gpu.texture(size, Kind::Shared)?;
            let resource: IDXGIResource1 = t.cast()?;
            handles.push(resource.CreateSharedHandle(None, DXGI_SHARED_RESOURCE_READ.0, PCWSTR::null())?);
            textures.push(t);
        }
        let native: Vec<u64> = handles.iter().map(|h| h.0 as usize as u64).collect();
        let live = LiveImage::from_native(&native, size.0, size.1, HostFormat::Bgra8Unorm);
        for h in handles {
            let _ = CloseHandle(h);
        }
        let live = match live {
            Ok(l) => l,
            Err(e) => {
                refused(&e.to_string());
                return Ok(());
            }
        };
        let (last, read) = (gpu.texture(size, Kind::Kept)?, gpu.texture(size, Kind::Read)?);
        let mut seen = Seen::default();
        let (mut captured, mut shown, mut next) = (false, false, 0);
        let mut duplication: Option<IDXGIOutputDuplication> = None;
        loop {
            let (regions, moved) = {
                let mut state = shared.lock();
                if state.stop {
                    return Ok(());
                }
                (state.regions.clone(), std::mem::take(&mut state.moved))
            };
            let Some(d) = &duplication else {
                match output.DuplicateOutput(&gpu.device) {
                    Ok(d) => duplication = Some(d),
                    Err(e) if e.code() == DXGI_ERROR_UNSUPPORTED => return Err(e),
                    // A change of mode, the secure desktop, or the capture before this one that is ending.
                    Err(_) => std::thread::sleep(Duration::from_millis(250)),
                }
                continue;
            };
            let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
            let mut resource: Option<IDXGIResource> = None;
            let mut fresh = false;
            match d.AcquireNextFrame(WAIT_MS, &mut info, &mut resource) {
                Ok(()) => {
                    // 0: only the pointer moved, which is not in the picture.
                    if (info.LastPresentTime != 0 || !captured)
                        && let Some(frame) = resource.and_then(|r| r.cast::<ID3D11Texture2D>().ok())
                    {
                        let mut desc = D3D11_TEXTURE2D_DESC::default();
                        frame.GetDesc(&mut desc);
                        if (desc.Width, desc.Height) == size {
                            gpu.context.CopyResource(&last, &frame);
                            fresh = !captured || touches(d, &info, &regions);
                            captured = true;
                        }
                    }
                    let _ = d.ReleaseFrame();
                }
                Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => {}
                Err(_) => {
                    duplication = None;
                    continue;
                }
            }
            if !captured || !(fresh || moved) {
                continue;
            }
            if !(gpu.changed(&last, &read, &regions, &mut seen)? || moved) {
                continue;
            }
            gpu.context.CopyResource(&textures[next], &last);
            gpu.finish();
            live.show(next);
            next = (next + 1) % TEXTURES;
            if !shown {
                shown = true;
                shared.ready(live.image());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_elsewhere_on_the_screen_does_not_count() {
        let r = |left, top, right, bottom| RECT {
            left,
            top,
            right,
            bottom,
        };
        let region = [100, 100, 200, 200];
        assert!(overlap(&r(0, 0, 101, 101), &region));
        assert!(overlap(&r(150, 150, 160, 160), &region));
        assert!(!overlap(&r(0, 0, 100, 300), &region));
        assert!(!overlap(&r(0, 200, 300, 300), &region));
    }
}

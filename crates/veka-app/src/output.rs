//! Where a window is drawn: on the screen, or in memory for the windows without a screen of the test driver.

use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use veka_graphics::DrawList;
use veka_render::{FrameInfo, RenderError, Renderer};
#[cfg(debug_assertions)]
use veka_render_wgpu::OffscreenRenderer;
use veka_render_wgpu::{Gpu, SurfaceOptions, WindowRenderer};

pub(crate) enum Output {
    Screen(Box<WindowRenderer>),
    #[cfg(debug_assertions)]
    Memory(Box<OffscreenRenderer>, FrameInfo),
}

impl Output {
    /// # Safety
    ///
    /// The window must outlive the output.
    pub unsafe fn open<W: HasWindowHandle + HasDisplayHandle + ?Sized>(
        window: &W,
        frame: FrameInfo,
        options: SurfaceOptions,
    ) -> Result<Self, RenderError> {
        #[cfg(debug_assertions)]
        if (cfg!(test) || crate::drive::folder().is_some()) && window.window_handle().is_err() {
            let renderer = OffscreenRenderer::new(Gpu::headless()?);
            return Ok(Self::Memory(Box::new(renderer), frame));
        }
        // SAFETY: guaranteed by the caller.
        let renderer = unsafe { WindowRenderer::with_options(window, frame, options) }?;
        Ok(Self::Screen(Box::new(renderer)))
    }

    /// Draws in a visual of the system from now on, over others. The old surface stays if this fails.
    ///
    /// # Safety
    ///
    /// `visual` is a valid `IDCompositionVisual`.
    #[cfg(windows)]
    pub unsafe fn move_to_visual(&mut self, visual: *mut std::ffi::c_void) -> Result<(), RenderError> {
        match self {
            Self::Screen(r) => {
                // SAFETY: guaranteed by the caller.
                **r = unsafe { WindowRenderer::on_visual(visual, r.frame()) }?;
                Ok(())
            }
            #[cfg(debug_assertions)]
            Self::Memory(..) => Ok(()),
        }
    }

    /// What is not drawn lets the views of the system under the window's own show.
    #[cfg(target_os = "macos")]
    pub fn see_through(&mut self) -> Result<(), RenderError> {
        match self {
            Self::Screen(r) => r.see_through(),
            #[cfg(debug_assertions)]
            Self::Memory(..) => Ok(()),
        }
    }

    pub fn resize(&mut self, frame: FrameInfo) {
        match self {
            Self::Screen(r) => r.resize(frame),
            #[cfg(debug_assertions)]
            Self::Memory(_, f) => *f = frame,
        }
    }

    pub fn gpu(&self) -> &Gpu {
        match self {
            Self::Screen(r) => r.gpu(),
            #[cfg(debug_assertions)]
            Self::Memory(r, _) => r.gpu(),
        }
    }

    /// Whether a live image it shows has a new frame.
    pub fn wants_frame(&self) -> bool {
        match self {
            Self::Screen(r) => r.wants_frame(),
            // Drawn only when a picture is asked.
            #[cfg(debug_assertions)]
            Self::Memory(..) => false,
        }
    }

    /// The time of the frame about to be drawn, given to GPU views.
    pub fn set_time(&mut self, time: f64) {
        match self {
            Self::Screen(r) => r.set_time(time),
            #[cfg(debug_assertions)]
            Self::Memory(..) => {}
        }
    }

    pub fn render(&mut self, list: &DrawList) -> Result<(), RenderError> {
        match self {
            Self::Screen(r) => r.render(list),
            // Drawn only when a picture is asked.
            #[cfg(debug_assertions)]
            Self::Memory(..) => Ok(()),
        }
    }

    /// The window's picture: its width, its height and its RGBA pixels.
    #[cfg(debug_assertions)]
    pub fn capture(&mut self, list: &DrawList) -> (u32, u32, Vec<u8>) {
        match self {
            Self::Screen(r) => r.capture(list),
            Self::Memory(r, f) => (f.width, f.height, r.render_rgba(list, *f)),
        }
    }
}

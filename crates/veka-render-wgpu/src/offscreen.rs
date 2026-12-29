//! An off-screen renderer that keeps its painter and target between frames, and reads the picture back
//! as RGBA pixels. This is the universal fallback of host mode: a host without any GPU API Veka can
//! plug into gets pixels to upload itself.

use veka_graphics::DrawList;
use veka_render::FrameInfo;

use crate::{Gpu, Painter};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// Draws lists into a texture it owns and returns the pixels (sRGB, row by row, straight from the top).
pub struct OffscreenRenderer {
    gpu: Gpu,
    painter: Painter,
    target: Option<(wgpu::Texture, u32, u32)>,
    live: crate::live::Shown,
}

impl std::fmt::Debug for OffscreenRenderer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OffscreenRenderer")
            .field("gpu", &self.gpu)
            .finish()
    }
}

impl OffscreenRenderer {
    pub fn new(gpu: Gpu) -> Self {
        let painter = Painter::new(&gpu.device, FORMAT);
        Self {
            gpu,
            painter,
            target: None,
            live: Default::default(),
        }
    }

    /// Host mode: the host texture drawn for the `Image::external` whose id is `id`.
    pub fn set_texture(&mut self, id: u64, view: &wgpu::TextureView) {
        self.painter.set_texture(&self.gpu.device, id, view);
    }

    pub fn remove_texture(&mut self, id: u64) {
        self.painter.remove_texture(id);
    }

    /// Whether a [`LiveImage`](crate::live::LiveImage) of its last picture has a new frame.
    pub fn wants_frame(&self) -> bool {
        self.live.wants_frame()
    }

    pub fn gpu(&self) -> &Gpu {
        &self.gpu
    }

    /// Draws `list` and returns `frame.width * frame.height * 4` bytes of RGBA.
    pub fn render_rgba(&mut self, list: &DrawList, frame: FrameInfo) -> Vec<u8> {
        let (w, h) = (frame.width.max(1), frame.height.max(1));
        let frame = FrameInfo {
            width: w,
            height: h,
            ..frame
        };
        let device = &self.gpu.device;
        if self
            .target
            .as_ref()
            .is_none_or(|(_, tw, th)| (*tw, *th) != (w, h))
        {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("veka host"),
                size: wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            self.target = Some((texture, w, h));
        }
        let (texture, _, _) = self.target.as_ref().expect("target");
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.live.prepare(&self.gpu, &mut self.painter, list);
        self.painter.draw(device, &self.gpu.queue, list, frame, &view);
        crate::read_back(&self.gpu, texture, w, h)
    }
}

//! Draws the frames of a video in a view: flat, or from inside a sphere (VR).

use wgpu::util::DeviceExt as _;

use crate::Gpu;
use crate::gpu_views::FORMAT;

/// How a picture is projected.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum VideoLens {
    Flat {
        /// The size of the picture on screen over that of the view.
        size: [f32; 2],
        /// What is in the middle of the view: 0.5, 0.5 is the middle of the picture.
        center: [f32; 2],
    },
    /// One looks from the middle of a sphere.
    Sphere {
        kind: VideoSphere,
        /// Half the height of the view, one unit away.
        half_height: f32,
        /// To the right, and up, in radians.
        yaw: f32,
        pitch: f32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum VideoSphere {
    /// Equirectangular, in front only.
    Half,
    /// Equirectangular, all around.
    Whole,
    /// A lens that sees this angle, in radians.
    Fisheye(f32),
}

/// Draws the frames of one video, on one device.
#[derive(Debug)]
pub struct VideoPainter {
    pipeline: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
}

impl VideoPainter {
    pub fn new(gpu: &Gpu) -> Self {
        let device = &gpu.device;
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("veka video"),
            source: wgpu::ShaderSource::Wgsl(include_str!("video.wgsl").into()),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("veka video"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vertex"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fragment"),
                compilation_options: Default::default(),
                targets: &[Some(FORMAT.into())],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("veka video"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self { pipeline, sampler }
    }

    /// Draws `frame` all over `target` (a texture of [`FORMAT`]) and submits it. `eye` is the part of the frame
    /// that holds the picture (x, y, width, height, from 0 to 1); around the picture, it is black. `quarters`:
    /// how many quarters of a turn to the right the frame needs to stand upright, as a phone films.
    pub fn draw(
        &self,
        gpu: &Gpu,
        frame: &wgpu::Texture,
        quarters: u32,
        eye: [f32; 4],
        lens: VideoLens,
        target: &wgpu::Texture,
    ) {
        let (w, h) = (target.width() as f32, target.height() as f32);
        let (window, turn, kind) = match lens {
            VideoLens::Flat { size, center } => (
                [
                    1.0 / size[0].max(1e-6),
                    1.0 / size[1].max(1e-6),
                    center[0],
                    center[1],
                ],
                [1.0, 0.0, 1.0, 0.0],
                [0.0, 0.0],
            ),
            VideoLens::Sphere {
                kind,
                half_height,
                yaw,
                pitch,
            } => (
                [half_height * w / h, half_height, 0.0, 0.0],
                [yaw.cos(), yaw.sin(), pitch.cos(), pitch.sin()],
                match kind {
                    VideoSphere::Half => [1.0, 0.0],
                    VideoSphere::Whole => [2.0, 0.0],
                    VideoSphere::Fisheye(angle) => [3.0, (angle * 0.5).max(0.01)],
                },
            ),
        };
        let sizes = [frame.width() as f32, frame.height() as f32, w, h];
        let values = [
            eye,
            window,
            turn,
            sizes,
            [kind[0], kind[1], (quarters % 4) as f32, 0.0],
        ];
        let bytes: Vec<u8> = values.iter().flatten().flat_map(|v| v.to_ne_bytes()).collect();
        let uniforms = gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("veka video"),
            contents: &bytes,
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("veka video"),
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniforms.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&frame.create_view(&Default::default())),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("veka video"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target.create_view(&Default::default()),
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
        }
        gpu.queue.submit([encoder.finish()]);
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::PI;

    use super::*;

    const WHOLE: [f32; 4] = [0.0, 0.0, 1.0, 1.0];

    fn texture(gpu: &Gpu, w: u32, h: u32, usage: wgpu::TextureUsages) -> wgpu::Texture {
        gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage,
            view_formats: &[],
        })
    }

    /// A frame whose red is the place from left to right, and green from top to bottom.
    fn frame(gpu: &Gpu, w: u32, h: u32) -> wgpu::Texture {
        use wgpu::TextureUsages as U;
        let t = texture(gpu, w, h, U::TEXTURE_BINDING | U::COPY_DST);
        let at = |i: u32, n: u32| ((i as f32 + 0.5) / n as f32 * 255.0).round() as u8;
        let data: Vec<u8> = (0..h)
            .flat_map(|y| (0..w).flat_map(move |x| [255, at(y, h), at(x, w), 255]))
            .collect();
        gpu.queue.write_texture(
            t.as_image_copy(),
            &data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(w * 4),
                rows_per_image: None,
            },
            t.size(),
        );
        t
    }

    /// Where the frame is read at each point of the view asked (x and y, from 0 to 1); `None` where it is black.
    fn read(gpu: &Gpu, eye: [f32; 4], lens: VideoLens, at: &[[f32; 2]]) -> Vec<Option<[f32; 2]>> {
        turned(gpu, 0, eye, lens, at)
    }

    fn turned(
        gpu: &Gpu,
        quarters: u32,
        eye: [f32; 4],
        lens: VideoLens,
        at: &[[f32; 2]],
    ) -> Vec<Option<[f32; 2]>> {
        use wgpu::TextureUsages as U;
        let (w, h) = (200, 100);
        let target = texture(gpu, w, h, U::RENDER_ATTACHMENT | U::COPY_SRC);
        VideoPainter::new(gpu).draw(gpu, &frame(gpu, 256, 256), quarters, eye, lens, &target);
        let px = crate::read_back(gpu, &target, w, h);
        at.iter()
            .map(|p| {
                let (x, y) = ((p[0] * w as f32) as usize, (p[1] * h as f32) as usize);
                let i = (y.min(h as usize - 1) * w as usize + x.min(w as usize - 1)) * 4;
                // Blue is full in the frame, and zero around it.
                (px[i] > 200).then(|| [f32::from(px[i + 2]) / 255.0, f32::from(px[i + 1]) / 255.0])
            })
            .collect()
    }

    fn near(a: Option<[f32; 2]>, b: [f32; 2]) {
        let p = a.unwrap_or_else(|| panic!("black instead of {b:?}"));
        assert!(
            (p[0] - b[0]).abs() < 0.02 && (p[1] - b[1]).abs() < 0.02,
            "{p:?} instead of {b:?}"
        );
    }

    fn sphere(kind: VideoSphere, yaw: f32, pitch: f32) -> VideoLens {
        VideoLens::Sphere {
            kind,
            half_height: 0.5,
            yaw,
            pitch,
        }
    }

    #[test]
    fn a_frame_is_seen_flat_and_from_inside() {
        let Ok(gpu) = Gpu::headless() else {
            eprintln!("no GPU: not tested");
            return;
        };
        // Flat, on a view twice as wide: black on both sides.
        let flat = VideoLens::Flat {
            size: [0.5, 1.0],
            center: [0.5, 0.5],
        };
        let r = read(
            &gpu,
            WHOLE,
            flat,
            &[[0.1, 0.5], [0.5, 0.5], [0.375, 0.2], [0.9, 0.5]],
        );
        assert!(r[0].is_none() && r[3].is_none());
        near(r[1], [0.5, 0.5]);
        near(r[2], [0.25, 0.2]);
        // Twice as large, moved to the right; the left eye only.
        let zoomed = VideoLens::Flat {
            size: [2.0, 2.0],
            center: [0.75, 0.5],
        };
        near(
            read(&gpu, [0.0, 0.0, 0.5, 1.0], zoomed, &[[0.5, 0.5]])[0],
            [0.375, 0.5],
        );

        // Turned a quarter to the right, what was at the bottom left is at the top left.
        let whole = VideoLens::Flat {
            size: [1.0, 1.0],
            center: [0.5, 0.5],
        };
        for (quarters, place) in [(1, [0.1, 0.9]), (2, [0.9, 0.9]), (3, [0.9, 0.1])] {
            near(turned(&gpu, quarters, WHOLE, whole, &[[0.1, 0.1]])[0], place);
        }

        let middle = [[0.5, 0.5]];
        for (kind, turn, at) in [
            (VideoSphere::Half, [0.0, 0.0], [0.5, 0.5]),
            (VideoSphere::Half, [PI / 4.0, 0.0], [0.75, 0.5]),
            (VideoSphere::Half, [0.0, PI / 4.0], [0.5, 0.25]),
            (VideoSphere::Whole, [PI / 2.0, -PI / 4.0], [0.75, 0.75]),
            (VideoSphere::Fisheye(PI), [PI / 4.0, 0.0], [0.75, 0.5]),
            (
                VideoSphere::Fisheye(PI * 200.0 / 180.0),
                [0.0, PI / 4.0],
                [0.5, 0.275],
            ),
        ] {
            let r = read(&gpu, WHOLE, sphere(kind, turn[0], turn[1]), &middle);
            near(r[0], at);
        }
        // To the right of the view is to the right of the picture, one unit away: 45°.
        let edge = read(&gpu, WHOLE, sphere(VideoSphere::Half, 0.0, 0.0), &[[0.9999, 0.5]]);
        near(edge[0], [0.75, 0.5]);
        // Nothing was filmed behind.
        for kind in [VideoSphere::Half, VideoSphere::Fisheye(PI)] {
            assert!(read(&gpu, WHOLE, sphere(kind, PI, 0.0), &middle)[0].is_none());
        }
    }
}

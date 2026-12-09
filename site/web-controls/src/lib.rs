//! Veka paints the controls. The web page owns their links, accessible names, and actions.

#![cfg(target_arch = "wasm32")]

use std::cell::Cell;
use std::rc::Rc;

use js_sys::Promise;
use veka_foundation::Instant;
use veka_render_wgpu::{FrameInfo, Gpu, Painter};
use veka_ui::prelude::*;
use veka_ui::{ControlStyle, InputEvent, PointerButton};
use wasm_bindgen::Clamped;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, future_to_promise};
use web_sys::ImageData;

const INSET: f32 = 5.0;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

#[wasm_bindgen]
#[derive(Clone, Copy)]
pub enum ControlKind {
    Button,
    Prominent,
    Toggle,
}

#[wasm_bindgen]
pub enum PointerPhase {
    Move,
    Down,
    Up,
    Leave,
    Cancel,
}

#[wasm_bindgen]
pub struct ControlsRenderer {
    gpu: Gpu,
}

#[wasm_bindgen]
impl ControlsRenderer {
    pub async fn start() -> Result<ControlsRenderer, JsValue> {
        let gpu = Gpu::new(Gpu::default_instance(), None).await.map_err(js_error)?;
        Ok(Self { gpu })
    }

    pub fn mount(&self, kind: ControlKind) -> WebControl {
        let dark = Rc::new(Cell::new(false));
        let mut surface = Surface::new(view(kind, Size::ZERO, &dark));
        let mut env = surface.environment().clone();
        env.background = Color::Clear.into();
        surface.set_environment(env);
        surface.set_control_style(ControlStyle::AbstractWaves);
        WebControl {
            painter: Painter::new(&self.gpu.device, FORMAT),
            gpu: self.gpu.clone(),
            target: None,
            surface,
            kind,
            dark,
            stroke: false,
            last_size: Size::ZERO,
        }
    }
}

#[wasm_bindgen]
pub struct WebControl {
    gpu: Gpu,
    painter: Painter,
    target: Option<RenderTarget>,
    surface: Surface,
    kind: ControlKind,
    dark: Rc<Cell<bool>>,
    stroke: bool,
    last_size: Size,
}

#[wasm_bindgen]
impl WebControl {
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        let size = Size::new(width, height);
        if self.last_size != size {
            self.last_size = size;
            self.surface.set_root(view(self.kind, size, &self.dark));
        }
        self.surface.resize(size, scale);
        let frame = FrameInfo {
            width: (width * scale).round().max(1.0) as u32,
            height: (height * scale).round().max(1.0) as u32,
            scale,
        };
        match &mut self.target {
            Some(target) if target.frame.width == frame.width && target.frame.height == frame.height => {
                target.frame = frame;
            }
            _ => self.target = Some(RenderTarget::new(&self.gpu.device, frame)),
        }
        self.surface.refresh();
    }

    pub fn set_appearance(&mut self, dark: bool, reduce_motion: bool) {
        let scheme = if dark {
            ColorScheme::Dark
        } else {
            ColorScheme::Light
        };
        self.dark.set(dark);
        self.surface.set_system_appearance(scheme, None);
        self.surface.set_reduce_motion(reduce_motion);
        self.surface.refresh();
    }

    pub fn pointer(&mut self, phase: PointerPhase, x: f32, y: f32, milliseconds: f64) {
        self.surface.set_now(instant(milliseconds));
        let position = Point::new(x, y);
        let button = PointerButton::Primary;
        let event = match phase {
            PointerPhase::Move => InputEvent::PointerMoved { position },
            PointerPhase::Down => {
                self.stroke = true;
                InputEvent::PointerDown { position, button }
            }
            PointerPhase::Up if self.stroke => {
                self.stroke = false;
                InputEvent::PointerUp { position, button }
            }
            PointerPhase::Cancel if self.stroke => {
                self.stroke = false;
                InputEvent::PointerUp {
                    position: Point::new(-1.0, -1.0),
                    button,
                }
            }
            PointerPhase::Leave => InputEvent::PointerLeft,
            PointerPhase::Up | PointerPhase::Cancel => return,
        };
        self.surface.handle(event);
    }

    pub fn needs_frame(&self) -> bool {
        self.surface.needs_frame()
    }

    /// Resolves to the next frame as ImageData. The host allows one pending frame per control.
    pub fn draw(&mut self, milliseconds: f64) -> Option<Promise> {
        let target = self.target.as_ref().filter(|_| self.surface.needs_frame())?;
        self.painter.draw(
            &self.gpu.device,
            &self.gpu.queue,
            self.surface.frame_at(instant(milliseconds)),
            target.frame,
            &target.view,
        );
        Some(target.read(&self.gpu))
    }
}

struct RenderTarget {
    frame: FrameInfo,
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    buffer: wgpu::Buffer,
    stride: u32,
}

impl RenderTarget {
    fn new(device: &wgpu::Device, frame: FrameInfo) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Veka web control"),
            size: extent(frame),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let alignment = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let stride = (frame.width * 4).div_ceil(alignment) * alignment;
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Veka web control pixels"),
            size: u64::from(stride) * u64::from(frame.height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        Self {
            frame,
            texture,
            view,
            buffer,
            stride,
        }
    }

    fn read(&self, gpu: &Gpu) -> Promise {
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            self.texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &self.buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(self.stride),
                    rows_per_image: None,
                },
            },
            extent(self.frame),
        );
        gpu.queue.submit([encoder.finish()]);
        let ready = Promise::new(&mut |resolve, reject| {
            self.buffer
                .slice(..)
                .map_async(wgpu::MapMode::Read, move |result| {
                    let context = JsValue::UNDEFINED;
                    let _ = match result {
                        Ok(()) => resolve.call0(&context),
                        Err(error) => reject.call1(&context, &js_error(error)),
                    };
                });
        });
        let buffer = self.buffer.clone();
        let FrameInfo { width, height, .. } = self.frame;
        let stride = self.stride as usize;
        future_to_promise(async move {
            JsFuture::from(ready).await?;
            let data = buffer.slice(..).get_mapped_range().map_err(js_error)?;
            let row_bytes = width as usize * 4;
            let mut pixels = Vec::with_capacity(row_bytes * height as usize);
            for row in data.chunks_exact(stride) {
                for pixel in row[..row_bytes].chunks_exact(4) {
                    // Veka produces premultiplied sRGB. ImageData takes straight sRGB.
                    let alpha = u32::from(pixel[3]);
                    let straight =
                        |channel: u8| ((u32::from(channel) * 255 + alpha / 2) / alpha.max(1)).min(255) as u8;
                    pixels.extend_from_slice(&[
                        straight(pixel[0]),
                        straight(pixel[1]),
                        straight(pixel[2]),
                        pixel[3],
                    ]);
                }
            }
            drop(data);
            buffer.unmap();
            ImageData::new_with_u8_clamped_array_and_sh(Clamped(&pixels), width, height).map(Into::into)
        })
    }
}

fn extent(frame: FrameInfo) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width: frame.width,
        height: frame.height,
        depth_or_array_layers: 1,
    }
}

fn view(kind: ControlKind, size: Size, dark: &Rc<Cell<bool>>) -> Element {
    match kind {
        ControlKind::Toggle => {
            let state = dark.clone();
            Toggle("", Bind::new(move || state.get(), |_| {}))
        }
        ControlKind::Button | ControlKind::Prominent => {
            // Reserve room for the real button's padding and for its pressed shape to swell.
            let label = Rectangle().fill(Color::Clear).frame(
                (size.width - 2.0 * INSET - 32.0).max(0.0),
                (size.height - 2.0 * INSET - 16.0).max(0.0),
            );
            let style = match kind {
                ControlKind::Prominent => ButtonStyle::Prominent,
                _ => ButtonStyle::Automatic,
            };
            ButtonWith(label, || {}).button_style(style)
        }
    }
}

fn instant(milliseconds: f64) -> Instant {
    Instant::from_nanos((milliseconds.max(0.0) * 1_000_000.0) as u64)
}

fn js_error(error: impl std::fmt::Display) -> JsValue {
    JsValue::from_str(&error.to_string())
}

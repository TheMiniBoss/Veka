//! Veka paints the controls. The web page owns their links, accessible names, and actions.

#![cfg(target_arch = "wasm32")]

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use js_sys::{Promise, Uint8ClampedArray};
use veka_foundation::Instant;
use veka_render_wgpu::{FrameInfo, Gpu, Painter};
use veka_ui::prelude::*;
use veka_ui::views::{AbstractWaves, Presentation, PresentationLayer};
use veka_ui::{ControlStyle, InputEvent, PointerButton};
use veka_ui::{LayoutCx, Primitive, Proposal};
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
    Segmented,
    Field,
    Sheet,
    Popover,
    Material,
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
    painter: Rc<RefCell<Painter>>,
}

#[wasm_bindgen]
impl ControlsRenderer {
    pub async fn start() -> Result<ControlsRenderer, JsValue> {
        let gpu = Gpu::new(Gpu::default_instance(), None).await.map_err(js_error)?;
        let painter = Rc::new(RefCell::new(Painter::new(&gpu.device, FORMAT)));
        Ok(Self { gpu, painter })
    }

    pub fn mount(&self, kind: ControlKind, segments: u32) -> WebControl {
        let dark = Rc::new(Cell::new(false));
        let selected = Rc::new(Cell::new(0));
        let mut surface = Surface::new(Rectangle().fill(Color::Clear));
        let mut env = surface.environment().clone();
        env.background = Color::Clear.into();
        surface.set_environment(env);
        surface.set_control_style(ControlStyle::AbstractWaves);
        WebControl {
            painter: self.painter.clone(),
            gpu: self.gpu.clone(),
            target: None,
            surface,
            kind,
            dark,
            segments,
            selected,
            focus: Rc::new(FieldFocus::default()),
            stroke: false,
            last_size: Size::ZERO,
        }
    }
}

#[wasm_bindgen]
pub struct WebControl {
    gpu: Gpu,
    painter: Rc<RefCell<Painter>>,
    target: Option<RenderTarget>,
    surface: Surface,
    kind: ControlKind,
    dark: Rc<Cell<bool>>,
    segments: u32,
    selected: Rc<Cell<u32>>,
    focus: Rc<FieldFocus>,
    stroke: bool,
    last_size: Size,
}

#[wasm_bindgen]
impl WebControl {
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        let size = Size::new(width, height);
        if self.last_size != size {
            self.last_size = size;
            self.surface.set_root(self.view(size));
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

    pub fn set_appearance(&mut self, dark: bool, reduce_motion: bool, reduce_transparency: bool) {
        let scheme = if dark {
            ColorScheme::Dark
        } else {
            ColorScheme::Light
        };
        self.dark.set(dark);
        self.surface.set_system_appearance(scheme, None);
        self.surface.set_reduce_motion(reduce_motion);
        self.surface.set_reduce_transparency(reduce_transparency);
        self.surface.refresh();
    }

    pub fn set_selected(&mut self, index: u32) {
        if self.selected.replace(index) != index {
            self.surface.refresh();
        }
    }

    pub fn set_focused(&mut self, focused: bool) {
        self.focus.requested.set(focused);
        if let Some(state) = self.focus.state.get()
            && state.is_alive()
            && state.get() != focused
        {
            state.set(focused);
        }
    }

    pub fn pointer(&mut self, phase: PointerPhase, x: f32, y: f32, milliseconds: f64) -> i32 {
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
            PointerPhase::Up | PointerPhase::Cancel => return -1,
        };
        let previous = self.selected.get();
        self.surface.handle(event);
        if matches!(phase, PointerPhase::Cancel) {
            self.set_selected(previous);
            return -1;
        }
        let selected = self.selected.get();
        if selected == previous { -1 } else { selected as i32 }
    }

    pub fn needs_frame(&self) -> bool {
        self.surface.needs_frame()
    }

    /// Resolves to the next frame as ImageData. The host allows one pending frame per control.
    pub fn draw(&mut self, milliseconds: f64) -> Option<Promise> {
        let target = self.target.as_ref().filter(|_| self.surface.needs_frame())?;
        self.painter.borrow_mut().draw(
            &self.gpu.device,
            &self.gpu.queue,
            self.surface.frame_at(instant(milliseconds)),
            target.frame,
            &target.view,
        );
        Some(target.read(&self.gpu))
    }
}

impl WebControl {
    fn view(&self, size: Size) -> Element {
        let width = (size.width - 2.0 * INSET).max(0.0);
        let height = (size.height - 2.0 * INSET).max(0.0);
        let empty = || Rectangle().fill(Color::Clear);
        match self.kind {
            ControlKind::Toggle => {
                let dark = self.dark.clone();
                Toggle("", Bind::new(move || dark.get(), |_| {}))
            }
            ControlKind::Button | ControlKind::Prominent => {
                let label = empty().frame((width - 32.0).max(0.0), (height - 16.0).max(0.0));
                let style = match self.kind {
                    ControlKind::Prominent => ButtonStyle::Prominent,
                    _ => ButtonStyle::Automatic,
                };
                ButtonWith(label, || {}).button_style(style)
            }
            ControlKind::Segmented => {
                let read = self.selected.clone();
                let write = self.selected.clone();
                let selection = Bind::new(move || read.get(), move |index| write.set(index));
                // The native TabView also uses this Picker to draw its Abstract Waves tab strip.
                Picker("", selection, (0..self.segments).map(|index| (index, ""))).wrap(ControlFrame)
            }
            ControlKind::Field => {
                let focus = self.focus.clone();
                component(move || {
                    let state = State::new(focus.requested.get());
                    let text = State::new(String::new());
                    focus.state.set(Some(state));
                    TextField("", text)
                        .read_only(true)
                        .wrap(ControlFrame)
                        .focused(state)
                })
            }
            ControlKind::Sheet => {
                // The browser clips at the panel edge. Leave room for Veka's presentation margins.
                const MARGIN: f32 = 48.0;
                let panel = empty().frame(
                    (size.width - 2.0 * MARGIN).max(1.0),
                    (size.height - 2.0 * MARGIN).max(1.0),
                );
                empty().sheet(Bind::new(|| true, |_| {}), panel)
            }
            ControlKind::Popover => Element::new(
                PresentationLayer {
                    kind: Presentation::Popover,
                    beside: false,
                },
                vec![empty()],
            )
            .wrap(ControlFrame),
            ControlKind::Material => material_sample(size),
        }
    }
}

/// Draw the backdrop in the same Veka surface as the material so it can actually refract it.
fn material_sample(size: Size) -> Element {
    let (w, h) = (size.width, size.height);
    let unit = w.min(h);
    let backdrop = LinearGradient::new([Color::hex(0x10192e), Color::hex(0x173758)]);
    let spectrum = LinearGradient::new([Color::hex(0x3979fc), Color::hex(0x36d6c6), Color::hex(0xa6f1c5)]);
    let material = AbstractWaves::default()
        .shape(Shape::Capsule)
        .spectrum(spectrum)
        .speed(0.0)
        .intensity(1.05)
        .wave_size(unit * 0.32)
        .refraction(3.0);
    ZStack![
        Rectangle().fill(backdrop).frame(w, h),
        Circle()
            .fill(Color::hex(0x194485))
            .frame(unit * 1.32, unit * 1.32)
            .offset(-w * 0.35, h * 0.35),
        Circle()
            .stroke(Color::hex(0x819bc1).with_alpha(0.5), 1.0)
            .frame(unit * 1.32, unit * 1.32)
            .offset(-w * 0.35, h * 0.35),
        Circle()
            .fill(Color::hex(0x247b83))
            .frame(unit * 1.08, unit * 1.08)
            .offset(w * 0.37, -h * 0.35),
        Circle()
            .stroke(Color::hex(0x8fe6d7).with_alpha(0.5), 1.0)
            .frame(unit * 0.84, unit * 0.84)
            .offset(w * 0.37, -h * 0.35),
        Rectangle()
            .fill(Color::hex(0xbde3f7).with_alpha(0.38))
            .frame(w * 1.2, 1.0)
            .rotation_effect(-19.0)
            .offset(0.0, -h * 0.14),
        Rectangle()
            .fill(Color::hex(0xbde3f7).with_alpha(0.32))
            .frame(w * 1.2, 1.0)
            .rotation_effect(-19.0)
            .offset(0.0, h * 0.14),
        Capsule()
            .fill(Color::Clear)
            .frame(w * 0.67, h * 0.36)
            .material(material)
            .rotation_effect(-19.0),
    ]
    .frame(w, h)
}

#[derive(Default)]
struct FieldFocus {
    requested: Cell<bool>,
    state: Cell<Option<State<bool>>>,
}

/// Place the native control in the same bounds as its HTML hit target.
struct ControlFrame;

impl Primitive for ControlFrame {
    fn name(&self) -> &'static str {
        "WebControlFrame"
    }

    fn size_that_fits(&self, _cx: &mut LayoutCx<'_>, proposal: Proposal) -> Size {
        Size::new(proposal.width.unwrap_or(0.0), proposal.height.unwrap_or(0.0))
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let inner = rect.inset(Insets::all(INSET));
        if let Some(&child) = cx.children().first() {
            cx.measure(child, Proposal::exact(inner.size));
            cx.place(child, inner);
        }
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
            // ImageData retains its array. Copy the pixels into JS-owned storage before the Rust Vec drops.
            let pixels = Uint8ClampedArray::new_from_slice(&pixels);
            ImageData::new_with_js_u8_clamped_array_and_sh(&pixels, width, height).map(Into::into)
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

fn instant(milliseconds: f64) -> Instant {
    Instant::from_nanos((milliseconds.max(0.0) * 1_000_000.0) as u64)
}

fn js_error(error: impl std::fmt::Display) -> JsValue {
    JsValue::from_str(&error.to_string())
}

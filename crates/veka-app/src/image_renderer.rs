//! `ImageRenderer`, as SwiftUI's: a view drawn off screen, as a PDF (vector, for « Export as PDF » and
//! printing) or as pixels.

use veka_foundation::{Color, ColorScheme, Instant, Rect, Size, Transform2D};
use veka_graphics::{DrawCommand, DrawList, Shape};
use veka_ui::{Element, Surface, View};

/// A view drawn off screen: `ImageRenderer::new(view).pdf()`.
///
/// By default the view takes its ideal size; `proposed_size` gives it a width (a page), or a whole size.
pub struct ImageRenderer {
    view: Element,
    proposed: (Option<f32>, Option<f32>),
    scale: f32,
    scheme: ColorScheme,
    opaque: bool,
}

impl std::fmt::Debug for ImageRenderer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ImageRenderer({:?}, ×{})", self.proposed, self.scale)
    }
}

/// The size of a sheet of paper, in points (1/72 inch).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaperSize;

impl PaperSize {
    /// 210 × 297 mm.
    pub const A4: Size = Size::new(595.0, 842.0);
    /// 8.5 × 11 inches.
    pub const LETTER: Size = Size::new(612.0, 792.0);
}

impl ImageRenderer {
    pub fn new(view: impl View) -> Self {
        ImageRenderer {
            view: view.into_element(),
            proposed: (None, None),
            scale: 1.0,
            scheme: ColorScheme::Light,
            opaque: true,
        }
    }

    /// Whether the view stands on a window's background (the default), as `isOpaque` of SwiftUI. `false`
    /// leaves clear what the view doesn't draw: the alpha of [`rgba`](Self::rgba).
    pub fn is_opaque(mut self, opaque: bool) -> Self {
        self.opaque = opaque;
        self
    }

    /// The width and height offered to the view (`None`: its ideal), as `proposedSize`.
    pub fn proposed_size(mut self, width: Option<f32>, height: Option<f32>) -> Self {
        self.proposed = (width, height);
        self
    }

    /// Pixels per point of [`rgba`](Self::rgba) (2: Retina).
    pub fn scale(mut self, scale: f32) -> Self {
        self.scale = scale.max(0.01);
        self
    }

    /// Light (the default, as on paper) or dark.
    pub fn color_scheme(mut self, scheme: ColorScheme) -> Self {
        self.scheme = scheme;
        self
    }

    /// The view laid out: its size and what it draws.
    pub fn draw_list(&self) -> (Size, DrawList) {
        // Pictures and PDFs made without a window draw every script too.
        crate::install_system_fonts();
        let mut surface = Surface::new(self.view.clone());
        surface.set_system_appearance(self.scheme, None);
        if !self.opaque {
            let mut env = surface.environment().clone();
            env.background = Color::Clear.into();
            surface.set_environment(env);
        }
        let start = self.proposed;
        surface.resize(
            Size::new(start.0.unwrap_or(1000.0), start.1.unwrap_or(1000.0)),
            1.0,
        );
        surface.frame_at(Instant::from_nanos(0));
        let size = match start {
            (Some(w), Some(h)) => Size::new(w, h),
            (w, h) => {
                let fit = surface.size_that_fits(veka_ui::prelude::Proposal::new(w, h));
                Size::new(
                    w.unwrap_or(fit.width).ceil().max(1.0),
                    h.unwrap_or(fit.height).ceil().max(1.0),
                )
            }
        };
        surface.resize(size, 1.0);
        // Twice: animations started by the first frame land at their end.
        surface.frame_at(Instant::from_nanos(0));
        let list = surface.frame_at(Instant::from_nanos(10_000_000_000)).clone();
        (size, list)
    }

    /// The view as a one-page PDF of its size.
    pub fn pdf(&self) -> Vec<u8> {
        let (size, list) = self.draw_list();
        let mut pdf = veka_pdf::Pdf::new();
        pdf.page(size, &list);
        pdf.finish()
    }

    /// The view on pages of `paper` (`PaperSize::A4`) with `margin` points around: laid out at the width
    /// of a page, then cut into as many pages as its height needs.
    pub fn pages(&self, paper: Size, margin: f32) -> Vec<DrawList> {
        let inner = Size::new(
            (paper.width - 2.0 * margin).max(1.0),
            (paper.height - 2.0 * margin).max(1.0),
        );
        let (size, list) = ImageRenderer {
            view: self.view.clone(),
            proposed: (Some(inner.width), None),
            scale: self.scale,
            scheme: self.scheme,
            opaque: self.opaque,
        }
        .draw_list();
        let count = (size.height / inner.height).ceil().max(1.0) as usize;
        (0..count)
            .map(|i| {
                let mut page = DrawList {
                    glyphs: list.glyphs.clone(),
                    fonts: list.fonts.clone(),
                    ..DrawList::new()
                };
                page.push(DrawCommand::PushClip {
                    shape: Shape::Rectangle,
                    rect: Rect::new(margin, margin, inner.width, inner.height),
                });
                page.push(DrawCommand::PushTransform(Transform2D::translation(
                    margin,
                    margin - i as f32 * inner.height,
                )));
                page.commands.extend(list.commands.iter().cloned());
                page.push(DrawCommand::PopTransform);
                page.push(DrawCommand::PopClip);
                page
            })
            .collect()
    }

    /// [`pages`](Self::pages) as a PDF.
    pub fn pdf_pages(&self, paper: Size, margin: f32) -> Vec<u8> {
        let mut pdf = veka_pdf::Pdf::new();
        for page in self.pages(paper, margin) {
            pdf.page(paper, &page);
        }
        pdf.finish()
    }

    /// The view as RGBA pixels (8 bits, not premultiplied), drawn on the GPU (a software one works).
    pub fn rgba(&self) -> Result<(u32, u32, Vec<u8>), String> {
        let (size, list) = self.draw_list();
        let gpu = veka_render_wgpu::Gpu::headless().map_err(|e| format!("{e:?}"))?;
        Ok(rasterize(&gpu, &list, size, self.scale))
    }
}

/// `list` of `size` points drawn at `scale` pixels per point.
pub(crate) fn rasterize(
    gpu: &veka_render_wgpu::Gpu,
    list: &DrawList,
    size: Size,
    scale: f32,
) -> (u32, u32, Vec<u8>) {
    let (w, h) = (
        (size.width * scale).round().max(1.0) as u32,
        (size.height * scale).round().max(1.0) as u32,
    );
    let pixels = veka_render_wgpu::render_to_rgba(
        gpu,
        list,
        veka_render::FrameInfo {
            width: w,
            height: h,
            scale,
        },
    );
    (w, h, pixels)
}

/// How a view is printed.
#[derive(Clone, Debug, PartialEq)]
pub struct PrintOptions {
    /// The name of the job in the printer's queue.
    pub job_name: String,
    /// The sheet, in points (`PaperSize::A4`).
    pub paper: Size,
    /// The white around the content, in points.
    pub margin: f32,
}

impl Default for PrintOptions {
    fn default() -> Self {
        PrintOptions {
            job_name: "Veka".into(),
            paper: PaperSize::A4,
            margin: 36.0,
        }
    }
}

/// Prints `view` with the print dialog of the system, as many pages as it needs. Returns `Ok(false)` when
/// the user cancels. On macOS the pages go to the printer as a vector PDF; on Windows they are drawn at the
/// printer's resolution (600 dpi at most).
pub fn print(view: impl View, options: PrintOptions) -> Result<bool, String> {
    let renderer = ImageRenderer::new(view);
    #[cfg(target_os = "macos")]
    {
        let pdf = renderer.pdf_pages(options.paper, options.margin);
        veka_platform_macos::print_pdf(&pdf, &options.job_name)
    }
    #[cfg(windows)]
    {
        let pages = renderer.pages(options.paper, options.margin);
        let gpu = veka_render_wgpu::Gpu::headless().map_err(|e| format!("{e:?}"))?;
        let paper = options.paper;
        veka_platform_windows::print_bitmaps(&options.job_name, pages.len(), &mut |i, dpi| {
            // A texture is at most 8192 pixels wide.
            let scale = (dpi.min(600) as f32 / 72.0).min(8192.0 / paper.width.max(paper.height));
            pages.get(i).map(|p| rasterize(&gpu, p, paper, scale))
        })
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        let _ = (renderer, options);
        Err("printing is available on macOS and Windows".into())
    }
}

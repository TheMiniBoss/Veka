//! `Image`, avec les noms de SwiftUI : une image PNG ou JPEG (ou des pixels RGBA) dans la vue.
//!
//! ```
//! # use veka_ui::prelude::*;
//! # fn vue(octets: &[u8]) -> impl View {
//! let logo = ImageData::decode(octets).unwrap();
//! Image(logo).resizable().scaled_to_fit().frame(120, 120)
//! # }
//! ```
//!
//! Sans `.resizable()`, l'image garde sa taille (un pixel = un point). Avec, elle prend la place
//! proposée : étirée, ou (`.scaled_to_fit()`, `.scaled_to_fill()`, `.aspect_ratio(…)`) en gardant ses
//! proportions.

use veka_foundation::{Rect, Size};
use veka_graphics::Image as ImageData;
pub use veka_graphics::ImageFilter;

use crate::element::Element;
use crate::primitive::{LayoutCx, PaintCx, Primitive, Proposal};

/// Comment une image redimensionnée remplit sa place, comme `ContentMode` de SwiftUI.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ContentMode {
    /// Toute l'image, dans la place (des marges de côté si les proportions diffèrent).
    #[default]
    Fit,
    /// Toute la place, remplie (l'image est coupée si les proportions diffèrent).
    Fill,
}

/// Une image dans une vue.
#[allow(non_snake_case)]
pub fn Image(image: ImageData) -> Element {
    ImageScaled(image, 1.0)
}

/// An image whose pixels are `scale` to a point, as `Image(_:scale:)` of SwiftUI: a picture made for a
/// Retina screen (`2.0`) keeps the size of its 1x version.
#[allow(non_snake_case)]
pub fn ImageScaled(image: ImageData, scale: f32) -> Element {
    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    Element::new(
        ImagePrim {
            image,
            scale,
            resizable: false,
            mode: None,
            region: Rect::new(0.0, 0.0, 1.0, 1.0),
            filter: ImageFilter::Linear,
        },
        Vec::new(),
    )
}

/// Le primitive de `Image`.
#[derive(Clone, Debug, PartialEq)]
pub struct ImagePrim {
    pub image: ImageData,
    /// Pixels to a point (`ImageScaled`): its size without `.resizable()` is its pixels over it.
    pub scale: f32,
    /// `.resizable()` : l'image prend la place proposée.
    pub resizable: bool,
    /// Les proportions : `None` étire l'image.
    pub mode: Option<ContentMode>,
    /// The part of the image shown, in texture coordinates (0 to 1). A negative width or height flips
    /// the image (`.region(u0, v0, u1, v1)` with `u0 > u1` or `v0 > v1`).
    pub region: Rect,
    /// How its pixels are sampled when it is drawn at another size (`.interpolation(…)`).
    pub filter: ImageFilter,
}

impl ImagePrim {
    fn intrinsic(&self) -> Size {
        Size::new(
            self.image.width as f32 * self.region.width().abs() / self.scale,
            self.image.height as f32 * self.region.height().abs() / self.scale,
        )
    }

    fn aspect(&self) -> f32 {
        let i = self.intrinsic();
        if i.height > 0.0 { i.width / i.height } else { 1.0 }
    }

    /// La taille d'une image qui garde ses proportions dans `p`.
    fn proportional(&self, p: Proposal, mode: ContentMode) -> Size {
        let i = self.intrinsic();
        let (w, h) = (
            p.width.filter(|v| v.is_finite()),
            p.height.filter(|v| v.is_finite()),
        );
        match (w, h) {
            (Some(w), Some(h)) => match mode {
                ContentMode::Fit => {
                    let k = (w / i.width).min(h / i.height);
                    Size::new(i.width * k, i.height * k)
                }
                ContentMode::Fill => Size::new(w, h),
            },
            (Some(w), None) => Size::new(w, w / self.aspect()),
            (None, Some(h)) => Size::new(h * self.aspect(), h),
            (None, None) => i,
        }
    }
}

impl Primitive for ImagePrim {
    fn local_layout(&self) -> bool {
        true
    }

    fn same_layout(&self, new: &dyn Primitive) -> bool {
        crate::primitive::same(self, new)
    }

    fn accessibility(
        &self,
        _: &dyn std::any::Any,
        _: &crate::env::Environment,
    ) -> Option<crate::access::AccessInfo> {
        Some(crate::access::AccessInfo::new(accesskit::Role::Image))
    }

    fn name(&self) -> &'static str {
        "Image"
    }

    fn size_that_fits(&self, _cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        if !self.resizable {
            return self.intrinsic();
        }
        match self.mode {
            None => {
                let i = self.intrinsic();
                Size::new(
                    p.width.filter(|v| v.is_finite()).unwrap_or(i.width),
                    p.height.filter(|v| v.is_finite()).unwrap_or(i.height),
                )
            }
            Some(mode) => self.proportional(p, mode),
        }
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        if super::is_redacted(cx.env()) {
            return super::paint_placeholder(cx, rect);
        }
        let whole = Rect::new(0.0, 0.0, 1.0, 1.0);
        let (dest, source) = match (self.resizable, self.mode) {
            (false, _) => (rect.centered(self.intrinsic()), whole),
            (true, None) => (rect, whole),
            (true, Some(ContentMode::Fit)) => {
                let i = self.intrinsic();
                let k = (rect.width() / i.width).min(rect.height() / i.height);
                (rect.centered(Size::new(i.width * k, i.height * k)), whole)
            }
            (true, Some(ContentMode::Fill)) => {
                // La partie de l'image qui remplit le rectangle, au centre.
                let i = self.intrinsic();
                let k = (rect.width() / i.width).max(rect.height() / i.height);
                let (vw, vh) = (rect.width() / k / i.width, rect.height() / k / i.height);
                (rect, Rect::new((1.0 - vw) * 0.5, (1.0 - vh) * 0.5, vw, vh))
            }
        };
        // `source` is in the region's coordinates: back to the whole texture's.
        let r = self.region;
        let source = Rect::new(
            r.x() + source.x() * r.width(),
            r.y() + source.y() * r.height(),
            source.width() * r.width(),
            source.height() * r.height(),
        );
        cx.list()
            .image_filtered(&self.image, dest, source, 1.0, self.filter);
    }
}

impl Element {
    /// L'image prend la place proposée, comme `.resizable()` de SwiftUI (étirée, tant qu'on ne demande pas
    /// de garder ses proportions).
    pub fn resizable(self) -> Element {
        self.map_primitive(|p: ImagePrim| ImagePrim { resizable: true, ..p })
            .or_else(|e| {
                e.map_primitive(|p: crate::views::SymbolPrim| crate::views::SymbolPrim {
                    resizable: true,
                    ..p
                })
            })
            .unwrap_or_else(|e| e)
    }

    /// Shows only a part of the image, in texture coordinates from 0 to 1 (a sprite of an atlas).
    /// `u0 > u1` or `v0 > v1` flips the image (OpenGL renders are upside down).
    pub fn image_region(self, u0: f32, v0: f32, u1: f32, v1: f32) -> Element {
        self.map_primitive(move |p: ImagePrim| ImagePrim {
            region: Rect::new(u0, v0, u1 - u0, v1 - v0),
            ..p
        })
        .unwrap_or_else(|e| e)
    }

    /// How the image's pixels are sampled when it is drawn at another size, like `.interpolation(…)` of
    /// SwiftUI: [`ImageFilter::Nearest`] for sharp pixels (pixel art, a game viewport), `Auto` for smooth
    /// when reduced and sharp at 100 % or more.
    pub fn interpolation(self, filter: ImageFilter) -> Element {
        self.map_primitive(move |p: ImagePrim| ImagePrim { filter, ..p })
            .unwrap_or_else(|e| e)
    }

    /// The image this view shows, when it is an [`Image`].
    pub fn image(self) -> Option<ImageData> {
        let mut image = None;
        let _ = self.map_primitive(|p: ImagePrim| {
            image = Some(p.image.clone());
            p
        });
        image
    }

    /// Garde les proportions de l'image dans la place proposée, comme `.aspectRatio(contentMode:)`.
    pub fn aspect_ratio(self, mode: ContentMode) -> Element {
        self.map_primitive(move |p: ImagePrim| ImagePrim {
            mode: Some(mode),
            ..p
        })
        .unwrap_or_else(|e| e)
    }

    /// `.resizable()` puis toute l'image dans la place, comme `.scaledToFit()`.
    pub fn scaled_to_fit(self) -> Element {
        self.resizable().aspect_ratio(ContentMode::Fit)
    }

    /// `.resizable()` puis la place remplie, comme `.scaledToFill()`.
    pub fn scaled_to_fill(self) -> Element {
        self.resizable().aspect_ratio(ContentMode::Fill)
    }
}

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
    Element::new(
        ImagePrim {
            image,
            resizable: false,
            mode: None,
        },
        Vec::new(),
    )
}

/// Le primitive de `Image`.
#[derive(Clone, Debug, PartialEq)]
pub struct ImagePrim {
    pub image: ImageData,
    /// `.resizable()` : l'image prend la place proposée.
    pub resizable: bool,
    /// Les proportions : `None` étire l'image.
    pub mode: Option<ContentMode>,
}

impl ImagePrim {
    fn intrinsic(&self) -> Size {
        Size::new(self.image.width as f32, self.image.height as f32)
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
            (Some(w), None) => Size::new(w, w / self.image.aspect()),
            (None, Some(h)) => Size::new(h * self.image.aspect(), h),
            (None, None) => i,
        }
    }
}

impl Primitive for ImagePrim {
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
        let whole = Rect::new(0.0, 0.0, 1.0, 1.0);
        let (dest, source) = match (self.resizable, self.mode) {
            (false, _) => (rect.centered(self.intrinsic()), whole),
            (true, None) => (rect, whole),
            (true, Some(ContentMode::Fit)) => {
                let k =
                    (rect.width() / self.image.width as f32).min(rect.height() / self.image.height as f32);
                (
                    rect.centered(Size::new(
                        self.image.width as f32 * k,
                        self.image.height as f32 * k,
                    )),
                    whole,
                )
            }
            (true, Some(ContentMode::Fill)) => {
                // La partie de l'image qui remplit le rectangle, au centre.
                let k =
                    (rect.width() / self.image.width as f32).max(rect.height() / self.image.height as f32);
                let (vw, vh) = (
                    rect.width() / k / self.image.width as f32,
                    rect.height() / k / self.image.height as f32,
                );
                (rect, Rect::new((1.0 - vw) * 0.5, (1.0 - vh) * 0.5, vw, vh))
            }
        };
        cx.list().image(&self.image, dest, source, 1.0);
    }
}

impl Element {
    /// L'image prend la place proposée, comme `.resizable()` de SwiftUI (étirée, tant qu'on ne demande pas
    /// de garder ses proportions).
    pub fn resizable(self) -> Element {
        self.map_primitive(|p: ImagePrim| ImagePrim { resizable: true, ..p })
            .unwrap_or_else(|e| e)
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

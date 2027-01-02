//! `AsyncImage`, as in SwiftUI: an image fetched from a web address, with a wheel while it loads.
//!
//! ```
//! # use veka_ui::prelude::*;
//! # fn view() -> impl View {
//! VStack![
//!     // The image at its size, a wheel until it is there.
//!     AsyncImage("https://example.com/logo.png").scale(2.0),
//!     // The image fitted in 120 points, a grey square until then.
//!     AsyncImage("https://example.com/photo.jpg")
//!         .content(|image| image.resizable().scaled_to_fit())
//!         .placeholder(Rectangle().fill(Color::rgb(0.85, 0.85, 0.85)))
//!         .into_element()
//!         .frame(120, 120),
//!     // Each phase drawn by hand, the image fading in.
//!     AsyncImage("https://example.com/avatar.png")
//!         .animation(Animation::default())
//!         .phases(|phase| match phase {
//!             AsyncImagePhase::Empty => ProgressView(),
//!             AsyncImagePhase::Success(image) => image.clone().resizable().transition(Transition::opacity()),
//!             AsyncImagePhase::Failure(_) => SystemImage("exclamationmark.triangle"),
//!         }),
//! ]
//! # }
//! ```
//!
//! The images are fetched by the system (see [`set_image_fetcher`](crate::set_image_fetcher)), kept in
//! memory and shared by every view of the same address.

use std::rc::Rc;

use veka_anima::{Animation, Transition};

use crate::element::{Element, View, component};
use crate::image_loading::{ImageLoad, load_image};

/// Where an `AsyncImage` is, as `AsyncImagePhase` of SwiftUI.
#[derive(Clone)]
pub enum AsyncImagePhase {
    /// Not loaded yet (or no address).
    Empty,
    /// Loaded: the image, at the scale of the `AsyncImage`.
    Success(Element),
    /// It could not be loaded: why.
    Failure(String),
}

impl std::fmt::Debug for AsyncImagePhase {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AsyncImagePhase::Empty => write!(f, "Empty"),
            AsyncImagePhase::Success(_) => write!(f, "Success"),
            AsyncImagePhase::Failure(e) => write!(f, "Failure({e:?})"),
        }
    }
}

impl AsyncImagePhase {
    /// The image, once loaded.
    pub fn image(&self) -> Option<Element> {
        match self {
            AsyncImagePhase::Success(i) => Some(i.clone()),
            _ => None,
        }
    }

    /// Why it failed.
    pub fn error(&self) -> Option<&str> {
        match self {
            AsyncImagePhase::Failure(e) => Some(e),
            _ => None,
        }
    }
}

type ContentFn = Rc<dyn Fn(Element) -> Element>;
type PhasesFn = Rc<dyn Fn(&AsyncImagePhase) -> Element>;

#[derive(Clone)]
enum Content {
    /// The image at its size, a wheel while it loads, a picture symbol when it failed.
    Default,
    /// `.content(…)` and `.placeholder(…)`: the placeholder until the image is there, and when it failed.
    Image {
        content: Option<ContentFn>,
        placeholder: Option<Element>,
    },
    /// `.phases(…)`: every phase by hand.
    Phases(PhasesFn),
}

/// An `AsyncImage` being built: `.scale(…)`, `.animation(…)`, `.content(…)`, `.placeholder(…)` or
/// `.phases(…)`, then used as a view.
#[derive(Clone)]
pub struct AsyncImageView {
    url: String,
    scale: f32,
    animation: Option<Animation>,
    content: Content,
}

/// An image fetched from `url`, as `AsyncImage(url:)` of SwiftUI: a wheel until it is there, then the
/// image at its size. An empty address shows the wheel and fetches nothing.
#[allow(non_snake_case)]
pub fn AsyncImage(url: impl Into<String>) -> AsyncImageView {
    AsyncImageView {
        url: url.into(),
        scale: 1.0,
        animation: None,
        content: Content::Default,
    }
}

impl AsyncImageView {
    /// Pixels to a point: `2.0` for a picture made for a Retina screen (`AsyncImage(url:scale:)`).
    pub fn scale(mut self, scale: f32) -> Self {
        self.scale = if scale.is_finite() && scale > 0.0 {
            scale
        } else {
            1.0
        };
        self
    }

    /// The animation of the image's arrival (`AsyncImage(url:transaction:)`): the default content then
    /// fades it in. With `.phases(…)`, give the image a `.transition(…)`.
    pub fn animation(mut self, animation: Animation) -> Self {
        self.animation = Some(animation);
        self
    }

    /// The view made of the loaded image (`AsyncImage(url:content:placeholder:)`): `|image|
    /// image.resizable().scaled_to_fit()`.
    pub fn content(mut self, content: impl Fn(Element) -> Element + 'static) -> Self {
        let placeholder = match self.content {
            Content::Image { placeholder, .. } => placeholder,
            _ => None,
        };
        self.content = Content::Image {
            content: Some(Rc::new(content)),
            placeholder,
        };
        self
    }

    /// What is shown until the image is there, and when it could not be loaded (a wheel at first).
    pub fn placeholder(mut self, placeholder: impl View) -> Self {
        let content = match self.content {
            Content::Image { content, .. } => content,
            _ => None,
        };
        self.content = Content::Image {
            content,
            placeholder: Some(placeholder.into_element()),
        };
        self
    }

    /// Every phase by hand (`AsyncImage(url:scale:transaction:content:)`).
    pub fn phases(mut self, content: impl Fn(&AsyncImagePhase) -> Element + 'static) -> Self {
        self.content = Content::Phases(Rc::new(content));
        self
    }

    fn phase(&self) -> AsyncImagePhase {
        if self.url.trim().is_empty() {
            return AsyncImagePhase::Empty;
        }
        match load_image(&self.url, self.animation) {
            ImageLoad::Loading => AsyncImagePhase::Empty,
            ImageLoad::Loaded(image) => AsyncImagePhase::Success(super::ImageScaled(image, self.scale)),
            ImageLoad::Failed(e) => AsyncImagePhase::Failure(e),
        }
    }

    fn arriving(&self, image: Element) -> Element {
        if self.animation.is_some() {
            image.transition(Transition::opacity())
        } else {
            image
        }
    }

    fn body(&self) -> Element {
        let phase = self.phase();
        match &self.content {
            Content::Phases(f) => f(&phase),
            Content::Default => match phase {
                AsyncImagePhase::Empty => super::ProgressView(),
                AsyncImagePhase::Success(image) => self.arriving(image),
                AsyncImagePhase::Failure(_) => super::SystemImage("photo"),
            },
            Content::Image { content, placeholder } => match phase {
                AsyncImagePhase::Success(image) => {
                    let image = match content {
                        Some(f) => f(image),
                        None => image,
                    };
                    self.arriving(image)
                }
                _ => placeholder.clone().unwrap_or_else(super::ProgressView),
            },
        }
    }
}

impl View for AsyncImageView {
    fn into_element(self) -> Element {
        component(move || self.body())
    }
}

impl From<AsyncImageView> for Element {
    fn from(v: AsyncImageView) -> Element {
        v.into_element()
    }
}

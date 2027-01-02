//! `ShareLink`: a button that opens the system's share sheet, as in SwiftUI.
//!
//! ```
//! # use veka_ui::prelude::*;
//! # fn view() -> impl View {
//! ShareLink("https://veka.dev").subject("Veka")
//! # }
//! ```

use std::cell::Cell;
use std::rc::Rc;

use veka_foundation::Rect;

use crate::element::{Element, View};
use crate::share::{ShareItem, ShareRequest};
use crate::state::State;

/// A share button being built: `.subject(…)`, `.message(…)`, `.label(…)`, then used as a view.
#[derive(Clone)]
pub struct ShareLinkView {
    items: Vec<ShareItem>,
    subject: Option<String>,
    message: Option<String>,
    label: Option<Element>,
}

/// A button that shares `item` (a text, an address or a file), as `ShareLink(item:)` of SwiftUI. Its label
/// is « Share » with the `square.and.arrow.up` symbol.
#[allow(non_snake_case)]
pub fn ShareLink(item: impl Into<ShareItem>) -> ShareLinkView {
    ShareLinkItems(vec![item.into()])
}

/// A button that shares several items at once, as `ShareLink(items:)`.
#[allow(non_snake_case)]
pub fn ShareLinkItems(items: Vec<ShareItem>) -> ShareLinkView {
    ShareLinkView {
        items,
        subject: None,
        message: None,
        label: None,
    }
}

impl ShareLinkView {
    /// A title for mail and messages.
    pub fn subject(mut self, subject: impl Into<String>) -> Self {
        self.subject = Some(subject.into());
        self
    }

    /// A message that goes with the items.
    pub fn message(mut self, message: impl Into<String>) -> Self {
        self.message = Some(message.into());
        self
    }

    /// The label of the button: a title (`"Partager"`), with the share symbol.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.label = Some(super::Label(title, "square.and.arrow.up"));
        self
    }

    /// The label of the button: any view.
    pub fn label(mut self, label: impl View) -> Self {
        self.label = Some(label.into_element());
        self
    }
}

impl View for ShareLinkView {
    fn into_element(self) -> Element {
        crate::element::component(move || self.body())
    }
}

impl ShareLinkView {
    fn body(&self) -> Element {
        // Kept between evaluations: `on_geometry_change` only calls when the rectangle changes.
        let anchor = State::new(Rc::new(Cell::new(Rect::default()))).get();
        let at = anchor.clone();
        let request = ShareRequest {
            items: self.items.clone(),
            subject: self.subject.clone(),
            message: self.message.clone(),
            anchor: Rect::default(),
        };
        let label = self
            .label
            .clone()
            .unwrap_or_else(|| super::Label("Share", "square.and.arrow.up"));
        super::ButtonWith(label, move || {
            let mut r = request.clone();
            r.anchor = at.get();
            crate::share::share(&r);
        })
        .on_geometry_change(move |rect| anchor.set(rect))
    }
}

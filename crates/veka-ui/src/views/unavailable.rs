//! `ContentUnavailableView` and `.inspector`, as in SwiftUI: an empty state with its symbol, title,
//! description and actions, and a panel on the trailing side of a view (Veka Guidelines, « Components »
//! and « Empty, loading and error states »).

use veka_colora::Token;
use veka_text::Weight;

use crate::element::{Element, component};
use crate::env::Font;
use crate::layout::{Alignment, Axis, Flex};
use crate::localization::{FormatArg, localized_format};
use crate::views::{Bind, Divider, SystemImage, Text, TextAlignment, stack, stack_aligned};

/// Space taken from the window by the inspector, in points (SwiftUI's default ideal width).
pub const INSPECTOR_WIDTH: f32 = 270.0;

/// An empty state, as `ContentUnavailableView(_:systemImage:description:)` of SwiftUI: a large symbol, a
/// title and a description, centered in the place offered, for an empty list, no search results or a
/// missing selection. `ContentUnavailableView::new("No Mail", "tray").description("New mail appears
/// here.")`, and `.actions(…)` for buttons under it.
#[derive(Clone)]
pub struct ContentUnavailableView {
    title: String,
    system_image: String,
    description: Option<String>,
    actions: Vec<Element>,
}

impl ContentUnavailableView {
    pub fn new(title: impl Into<String>, system_image: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            system_image: system_image.into(),
            description: None,
            actions: Vec::new(),
        }
    }

    /// No results for `text`, as `ContentUnavailableView.search(text:)`.
    pub fn search(text: impl Into<String>) -> Self {
        let text = text.into();
        // A title with the text in it is not a literal the catalogs could look up: its pattern is.
        let (title, description) = if text.is_empty() {
            (
                "No Results".to_string(),
                "Check the spelling or try a new search.".to_string(),
            )
        } else {
            let text = [FormatArg::from(text)];
            (
                localized_format("No Results for “%@”", &text),
                localized_format("Check the spelling or try a new search for “%@”.", &text),
            )
        };
        Self::new(title, "magnifyingglass").description(description)
    }

    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Buttons under the description (one action, usually: « New Note », « Retry »).
    pub fn actions(mut self, actions: Vec<Element>) -> Self {
        self.actions = actions;
        self
    }

    pub fn into_element(self) -> Element {
        let mut items = vec![
            SystemImage(self.system_image)
                .font(Font::System {
                    size: 44.0,
                    weight: Weight::Regular,
                })
                .foreground(Token::Foreground.secondary()),
            Text(self.title)
                .font(Font::Title2)
                .bold()
                .multiline_text_alignment(TextAlignment::Center),
        ];
        if let Some(d) = self.description {
            items.push(
                Text(d)
                    .font(Font::Callout)
                    .foreground(Token::Foreground.secondary())
                    .multiline_text_alignment(TextAlignment::Center),
            );
        }
        if !self.actions.is_empty() {
            items.push(stack(Axis::Horizontal, None, self.actions).padding_insets(
                veka_foundation::Insets::new(crate::Spacing::Small.fallback(), 0.0, 0.0, 0.0),
            ));
        }
        stack_aligned(
            Axis::Vertical,
            Alignment::Center,
            Some(crate::Spacing::Small.fallback()),
            items,
        )
        // At most 360 points: in a narrow pane, such as an inspector, the text wraps instead of being cut.
        .frame_flex(Flex::new().max(360.0), Flex::new())
        .padding(crate::Spacing::Xl)
        .frame_flex(Flex::new().max(f32::INFINITY), Flex::new().max(f32::INFINITY))
    }
}

impl From<ContentUnavailableView> for Element {
    fn from(v: ContentUnavailableView) -> Element {
        v.into_element()
    }
}

impl Element {
    /// A panel on the trailing side while `is_presented` is true, as `.inspector(isPresented:content:)`
    /// of SwiftUI: the details of the selection beside the content, which keeps the rest of the place.
    /// It comes out of the button marked `.matched_transition_source("inspector")`, and goes back into it.
    pub fn inspector(self, is_presented: impl Into<Bind<bool>>, content: Element) -> Element {
        let is_presented = is_presented.into();
        component(move || {
            let main = self
                .clone()
                .frame_flex(Flex::new().max(f32::INFINITY), Flex::new().max(f32::INFINITY));
            // The content stays the first view of the same stack, so it keeps its state (text being
            // typed, undo history, scroll position) when the panel comes and goes.
            let mut row = vec![main];
            if (is_presented.get)() {
                let panel = content
                    .clone()
                    .frame_flex(
                        Flex::new().min(INSPECTOR_WIDTH).max(INSPECTOR_WIDTH),
                        Flex::new().max(f32::INFINITY),
                    )
                    .background(Token::Background)
                    .transition(veka_anima::Transition::zoom("inspector"));
                row.extend([Divider(), panel]);
            }
            stack(Axis::Horizontal, Some(0.0), row)
                .animation(veka_anima::Animation::snappy(), (is_presented.get)())
        })
    }
}

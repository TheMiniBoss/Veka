//! The stacks: `VStack![…]`, `HStack![…]`, `ZStack![…]`, with an optional `spacing: n;`.
//!
//! ```
//! # use veka_ui::prelude::*;
//! let e = VStack![spacing: 12;
//!     Text("Un"),
//!     HStack![Text("Deux"), Spacer(), Text("Trois")],
//! ];
//! ```

#[doc(hidden)]
#[macro_export]
macro_rules! __veka_stack {
    ($axis:ident; alignment: $a:expr, spacing: $s:expr; $($child:expr),* $(,)?) => {
        $crate::views::stack_aligned(
            $crate::Axis::$axis,
            $a,
            $s,
            ::std::vec![$($crate::View::into_element($child)),*],
        )
    };
    ($axis:ident; alignment: $a:expr; $($child:expr),* $(,)?) => {
        $crate::views::stack_aligned(
            $crate::Axis::$axis,
            $a,
            ::core::option::Option::None,
            ::std::vec![$($crate::View::into_element($child)),*],
        )
    };
    ($axis:ident; spacing: $s:expr; $($child:expr),* $(,)?) => {
        $crate::views::stack(
            $crate::Axis::$axis,
            $s,
            ::std::vec![$($crate::View::into_element($child)),*],
        )
    };
    ($axis:ident; $($child:expr),* $(,)?) => {
        $crate::views::stack(
            $crate::Axis::$axis,
            ::core::option::Option::None,
            ::std::vec![$($crate::View::into_element($child)),*],
        )
    };
}

/// Pile verticale.
#[macro_export]
macro_rules! VStack {
    ($($t:tt)*) => { $crate::__veka_stack!(Vertical; $($t)*) };
}

/// Pile horizontale.
#[macro_export]
macro_rules! HStack {
    ($($t:tt)*) => { $crate::__veka_stack!(Horizontal; $($t)*) };
}

/// Children on top of one another.
#[macro_export]
macro_rules! ZStack {
    ($($t:tt)*) => { $crate::__veka_stack!(Depth; $($t)*) };
}

/// Panels side by side, separated by handles that can be dragged: `HSplitView![left, right]`.
#[macro_export]
macro_rules! HSplitView {
    ($($child:expr),* $(,)?) => {
        $crate::views::split_view(
            $crate::Axis::Horizontal,
            ::std::vec![$($crate::View::into_element($child)),*],
        )
    };
}

/// Panels one under the other, separated by handles that can be dragged: `VSplitView![top, bottom]`.
#[macro_export]
macro_rules! VSplitView {
    ($($child:expr),* $(,)?) => {
        $crate::views::split_view(
            $crate::Axis::Vertical,
            ::std::vec![$($crate::View::into_element($child)),*],
        )
    };
}

/// A view that scrolls, as SwiftUI's `ScrollView`: `ScrollView![content]` (vertical),
/// `ScrollView![.horizontal; content]` or `ScrollView![ScrollAxes::BOTH; content]`.
#[macro_export]
macro_rules! ScrollView {
    (.horizontal; $child:expr $(,)?) => {
        $crate::views::scroll_view(
            $crate::views::ScrollAxes::HORIZONTAL,
            $crate::View::into_element($child),
        )
    };
    (.vertical; $child:expr $(,)?) => {
        $crate::views::scroll_view(
            $crate::views::ScrollAxes::VERTICAL,
            $crate::View::into_element($child),
        )
    };
    ($axes:expr; $child:expr $(,)?) => {
        $crate::views::scroll_view($axes, $crate::View::into_element($child))
    };
    ($child:expr $(,)?) => {
        $crate::views::scroll_view(
            $crate::views::ScrollAxes::VERTICAL,
            $crate::View::into_element($child),
        )
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __veka_lazy {
    ($axis:ident; alignment: $a:expr, spacing: $s:expr; $($child:expr),* $(,)?) => {
        $crate::views::lazy_stack(
            $crate::Axis::$axis,
            $s,
            $a,
            ::std::vec![$($crate::views::IntoRows::into_rows($child)),*],
        )
    };
    ($axis:ident; alignment: $a:expr; $($child:expr),* $(,)?) => {
        $crate::views::lazy_stack(
            $crate::Axis::$axis,
            ::core::option::Option::None,
            $a,
            ::std::vec![$($crate::views::IntoRows::into_rows($child)),*],
        )
    };
    ($axis:ident; spacing: $s:expr; $($child:expr),* $(,)?) => {
        $crate::views::lazy_stack(
            $crate::Axis::$axis,
            $s,
            $crate::Alignment::Center,
            ::std::vec![$($crate::views::IntoRows::into_rows($child)),*],
        )
    };
    ($axis:ident; $($child:expr),* $(,)?) => {
        $crate::views::lazy_stack(
            $crate::Axis::$axis,
            ::core::option::Option::None,
            $crate::Alignment::Center,
            ::std::vec![$($crate::views::IntoRows::into_rows($child)),*],
        )
    };
}

/// Lazy vertical stack, as SwiftUI's `LazyVStack`: in a `ScrollView`, only the rows near the visible area are
/// built. `LazyVStack![ForEach(0..100_000, |i| row(*i))]`.
#[macro_export]
macro_rules! LazyVStack {
    ($($t:tt)*) => { $crate::__veka_lazy!(Vertical; $($t)*) };
}

/// Lazy horizontal stack, as SwiftUI's `LazyHStack`.
#[macro_export]
macro_rules! LazyHStack {
    ($($t:tt)*) => { $crate::__veka_lazy!(Horizontal; $($t)*) };
}

/// A list, as SwiftUI's `List`: lazy rows in a view that scrolls, with separators, sections and selection.
/// `List![ForEach(…)]`, `List![selection: choice; Section![…], …]`.
#[macro_export]
macro_rules! List {
    (selection: $sel:expr; $($part:expr),* $(,)?) => {
        $crate::views::list(
            ::core::convert::From::from($sel),
            {
                let mut parts = ::std::vec::Vec::new();
                $(parts.extend($crate::views::IntoListPart::into_list_parts($part));)*
                parts
            },
        )
    };
    ($($part:expr),* $(,)?) => {
        $crate::views::list(
            $crate::views::ListSelection::None,
            {
                let mut parts = ::std::vec::Vec::new();
                $(parts.extend($crate::views::IntoListPart::into_list_parts($part));)*
                parts
            },
        )
    };
}

/// A section of a list with its title: `Section!["Fruits"; ForEach(…)]`.
#[macro_export]
macro_rules! Section {
    ($title:expr; $($rows:expr),* $(,)?) => {
        $crate::views::Section(
            $title,
            ::std::vec![$($crate::views::IntoRows::into_rows($rows)),*],
        )
    };
}

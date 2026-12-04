//! Les piles : `VStack![…]`, `HStack![…]`, `ZStack![…]`, avec `spacing: n;` en option.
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
            ::core::option::Option::Some(($s) as f32),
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
            ::core::option::Option::Some(($s) as f32),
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

/// Enfants superposés.
#[macro_export]
macro_rules! ZStack {
    ($($t:tt)*) => { $crate::__veka_stack!(Depth; $($t)*) };
}

/// Des panneaux côte à côte, séparés par des poignées glissables : `HSplitView![gauche, droite]`.
#[macro_export]
macro_rules! HSplitView {
    ($($child:expr),* $(,)?) => {
        $crate::views::split_view(
            $crate::Axis::Horizontal,
            ::std::vec![$($crate::View::into_element($child)),*],
        )
    };
}

/// Des panneaux l'un sous l'autre, séparés par des poignées glissables : `VSplitView![haut, bas]`.
#[macro_export]
macro_rules! VSplitView {
    ($($child:expr),* $(,)?) => {
        $crate::views::split_view(
            $crate::Axis::Vertical,
            ::std::vec![$($crate::View::into_element($child)),*],
        )
    };
}

/// Une vue qui défile, comme `ScrollView` de SwiftUI : `ScrollView![contenu]` (vertical),
/// `ScrollView![.horizontal; contenu]` ou `ScrollView![ScrollAxes::BOTH; contenu]`.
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
            ::core::option::Option::Some(($s) as f32),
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
            ::core::option::Option::Some(($s) as f32),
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

/// Pile verticale paresseuse, comme `LazyVStack` de SwiftUI : dans une `ScrollView`, seules les lignes
/// proches de la zone visible sont construites. `LazyVStack![ForEach(0..100_000, |i| ligne(*i))]`.
#[macro_export]
macro_rules! LazyVStack {
    ($($t:tt)*) => { $crate::__veka_lazy!(Vertical; $($t)*) };
}

/// Pile horizontale paresseuse, comme `LazyHStack` de SwiftUI.
#[macro_export]
macro_rules! LazyHStack {
    ($($t:tt)*) => { $crate::__veka_lazy!(Horizontal; $($t)*) };
}

/// Une liste, comme `List` de SwiftUI : des lignes paresseuses dans une vue qui défile, avec
/// séparateurs, sections et sélection. `List![ForEach(…)]`, `List![selection: choix; Section![…], …]`.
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

/// Une section de liste avec son titre : `Section!["Fruits"; ForEach(…)]`.
#[macro_export]
macro_rules! Section {
    ($title:expr; $($rows:expr),* $(,)?) => {
        $crate::views::Section(
            $title,
            ::std::vec![$($crate::views::IntoRows::into_rows($rows)),*],
        )
    };
}

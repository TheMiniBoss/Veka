//! The mouse cursor a view asks for.

/// The shape of the mouse cursor. A window of Veka applies it; a host app reads it with
/// `Surface::cursor`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Cursor {
    /// The normal arrow.
    #[default]
    Arrow,
    /// Over editable text (I-beam).
    Text,
    /// Over something that opens or follows (a link).
    PointingHand,
    /// The handle of a vertical divider: left-right arrows.
    ResizeHorizontal,
    /// The handle of a horizontal divider: up-down arrows.
    ResizeVertical,
    /// Something that can be grabbed.
    OpenHand,
    /// Something being dragged.
    ClosedHand,
    /// The action is not possible here.
    NotAllowed,
    /// Moves in every direction (a free move or scale handle): four arrows.
    ResizeAll,
    /// A diagonal from the top left to the bottom right (a corner handle).
    ResizeNwse,
    /// A diagonal from the top right to the bottom left (a corner handle).
    ResizeNesw,
    /// A precise point (a picker, a crosshair).
    Crosshair,
}

impl Cursor {
    /// The names of the cursors in the `.vk`, in the order of [`Cursor::named`].
    pub const NAMES: &[&str] = &[
        "arrow",
        "text",
        "pointingHand",
        "resizeHorizontal",
        "resizeVertical",
        "openHand",
        "closedHand",
        "notAllowed",
        "resizeAll",
        "resizeNwse",
        "resizeNesw",
        "crosshair",
    ];

    pub fn named(name: &str) -> Option<Self> {
        Some(match name {
            "arrow" => Cursor::Arrow,
            "text" => Cursor::Text,
            "pointingHand" => Cursor::PointingHand,
            "resizeHorizontal" => Cursor::ResizeHorizontal,
            "resizeVertical" => Cursor::ResizeVertical,
            "openHand" => Cursor::OpenHand,
            "closedHand" => Cursor::ClosedHand,
            "notAllowed" => Cursor::NotAllowed,
            "resizeAll" => Cursor::ResizeAll,
            "resizeNwse" => Cursor::ResizeNwse,
            "resizeNesw" => Cursor::ResizeNesw,
            "crosshair" => Cursor::Crosshair,
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_is_a_cursor() {
        let all: std::collections::HashSet<Cursor> =
            Cursor::NAMES.iter().filter_map(|n| Cursor::named(n)).collect();
        assert_eq!(all.len(), Cursor::NAMES.len());
    }
}

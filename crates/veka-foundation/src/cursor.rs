//! The mouse cursor a view asks for.

/// The shape of the mouse cursor. The host applies it (`Surface::cursor`).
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

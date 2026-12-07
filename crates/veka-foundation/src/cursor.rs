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
}

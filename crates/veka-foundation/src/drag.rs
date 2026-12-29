//! What a drop does with what is dragged.

use std::ops::BitOr;

use crate::Modifiers;

/// What a drop does with what is dragged: `Copy` leaves it where it was, `Move` takes it from there, `Link`
/// makes a reference to it (a shortcut, an alias).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DropOperation {
    #[default]
    Copy,
    Move,
    Link,
}

impl DropOperation {
    pub const ALL: [DropOperation; 3] = [DropOperation::Copy, DropOperation::Move, DropOperation::Link];

    /// `"copy"`, `"move"`, `"link"`.
    pub fn name(self) -> &'static str {
        match self {
            DropOperation::Copy => "copy",
            DropOperation::Move => "move",
            DropOperation::Link => "link",
        }
    }

    pub fn from_name(name: &str) -> Option<DropOperation> {
        DropOperation::ALL.into_iter().find(|o| o.name() == name)
    }

    /// What the keys held ask for, as in the file manager of the system. Ctrl copies, Shift moves, and Alt or
    /// Ctrl+Shift links. On macOS, ⌥ copies, ⌘ moves, and ⌃ or ⌥⌘ links. `None`: nothing in particular.
    pub fn requested(modifiers: Modifiers) -> Option<DropOperation> {
        Self::requested_as(modifiers, cfg!(target_os = "macos"))
    }

    fn requested_as(m: Modifiers, mac: bool) -> Option<DropOperation> {
        let held = |k| m.contains(k);
        let (copy, moves, link) = if mac {
            let (option, command) = (held(Modifiers::ALT), held(Modifiers::META));
            (option, command, held(Modifiers::CONTROL) || (option && command))
        } else {
            let (control, shift) = (held(Modifiers::CONTROL), held(Modifiers::SHIFT));
            (control, shift, held(Modifiers::ALT) || (control && shift))
        };
        match (link, copy, moves) {
            (true, ..) => Some(DropOperation::Link),
            (_, true, _) => Some(DropOperation::Copy),
            (.., true) => Some(DropOperation::Move),
            _ => None,
        }
    }
}

/// A set of [`DropOperation`]: `DropOperation::Copy | DropOperation::Move`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct DropOperations(u8);

impl DropOperations {
    pub const NONE: DropOperations = DropOperations(0);
    pub const ALL: DropOperations = DropOperations(7);

    const fn bit(o: DropOperation) -> u8 {
        match o {
            DropOperation::Copy => 1,
            DropOperation::Move => 2,
            DropOperation::Link => 4,
        }
    }

    pub const fn contains(self, o: DropOperation) -> bool {
        self.0 & Self::bit(o) != 0
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Copy 1, move 2, link 4.
    pub const fn bits(self) -> u8 {
        self.0
    }

    pub const fn from_bits(bits: u8) -> DropOperations {
        DropOperations(bits & 7)
    }

    pub fn iter(self) -> impl Iterator<Item = DropOperation> {
        DropOperation::ALL.into_iter().filter(move |o| self.contains(*o))
    }
}

impl From<DropOperation> for DropOperations {
    fn from(o: DropOperation) -> Self {
        DropOperations(Self::bit(o))
    }
}

impl FromIterator<DropOperation> for DropOperations {
    fn from_iter<T: IntoIterator<Item = DropOperation>>(ops: T) -> Self {
        DropOperations(ops.into_iter().fold(0, |b, o| b | Self::bit(o)))
    }
}

impl BitOr for DropOperation {
    type Output = DropOperations;
    fn bitor(self, o: DropOperation) -> DropOperations {
        DropOperations::from(self) | o
    }
}

impl BitOr<DropOperation> for DropOperations {
    type Output = DropOperations;
    fn bitor(self, o: DropOperation) -> DropOperations {
        DropOperations(self.0 | Self::bit(o))
    }
}

/// What the source of a drag lets a drop do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DropOffer {
    pub allowed: DropOperations,
    /// What the person asks for with the keys held, if anything.
    pub requested: Option<DropOperation>,
}

impl Default for DropOffer {
    /// A copy.
    fn default() -> Self {
        Self {
            allowed: DropOperation::Copy.into(),
            requested: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_keys_ask_for_an_operation_as_the_file_manager_does() {
        let (shift, control, alt, meta) = (
            Modifiers::SHIFT,
            Modifiers::CONTROL,
            Modifiers::ALT,
            Modifiers::META,
        );
        let pc = |m| DropOperation::requested_as(m, false).map(DropOperation::name);
        let mac = |m| DropOperation::requested_as(m, true).map(DropOperation::name);
        assert_eq!(pc(Modifiers::NONE), None);
        assert_eq!(pc(control), Some("copy"));
        assert_eq!(pc(shift), Some("move"));
        assert_eq!(pc(control | shift), Some("link"));
        assert_eq!(pc(alt), Some("link"));
        assert_eq!(mac(shift), None);
        assert_eq!(mac(alt), Some("copy"));
        assert_eq!(mac(meta), Some("move"));
        assert_eq!(mac(alt | meta), Some("link"));
        assert_eq!(mac(control), Some("link"));
    }

    #[test]
    fn a_set_of_operations() {
        let s = DropOperation::Copy | DropOperation::Link;
        assert!(s.contains(DropOperation::Link) && !s.contains(DropOperation::Move));
        assert_eq!(s.bits(), 5);
        assert_eq!(s, s.iter().collect());
        assert_eq!(DropOperations::from_bits(255), DropOperations::ALL);
    }
}

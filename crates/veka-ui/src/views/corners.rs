//! One scale for the round corners of every component, by size: rows and small surfaces (8 points), what opens
//! over the window (12), panels, sheets and cards (16). One-line controls are capsules. A shape inside another
//! follows its corners ([`nested`]).

use veka_foundation::Rect;

use crate::env::Environment;

/// A row, a tooltip, a text field of several lines.
pub(crate) const SMALL: f32 = 8.0;
/// A menu, a popover, a list of suggestions.
pub(crate) const MEDIUM: f32 = 12.0;
/// A panel, a sidebar, a sheet. A card takes the theme's `radius.large`, the same by default: see [`card`].
pub(crate) const LARGE: f32 = 16.0;

/// The corners of a card in the page: a `GroupBox`, a group of a form, of an inset list, a tip.
pub(crate) fn card(env: &Environment) -> f32 {
    crate::Radius::Large.resolve(env.palette().theme)
}

/// The corners of `rect`, `inset` points inside corners of `outer`: the gap between both is the same all
/// around. Never sharper than 4 points, nor rounder than a capsule.
pub(crate) fn nested(outer: f32, inset: f32, rect: Rect) -> f32 {
    fit((outer - inset).max(4.0), rect)
}

/// `radius`, at most a capsule in `rect`.
pub(crate) fn fit(radius: f32, rect: Rect) -> f32 {
    radius.min(rect.width().min(rect.height()) * 0.5).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shape_inside_another_follows_its_corners() {
        let row = Rect::new(4.0, 4.0, 120.0, 28.0);
        assert_eq!(nested(MEDIUM, 4.0, row), SMALL);
        assert_eq!(nested(LARGE, 4.0, row), MEDIUM);
        // Never sharp, and never rounder than a capsule.
        assert_eq!(nested(SMALL, 20.0, row), 4.0);
        assert_eq!(nested(LARGE, 0.0, row), 14.0);
    }

    #[test]
    fn a_card_takes_the_corners_of_a_panel_by_default() {
        assert_eq!(card(&Environment::default()), LARGE);
    }
}

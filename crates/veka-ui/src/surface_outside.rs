//! The menus and popovers that do not fit in their window: the host shows each of them in a small window of the
//! system. They stay in the tree of their surface, which places them, draws them apart and gets their events.

use super::*;
use veka_foundation::{Transform2D, Vector};

/// Around a layer, for its shadow.
const MARGIN: f32 = 28.0;

/// A menu or a popover to show out of the window, as large as it needs (see [`Surface::outside`]).
#[derive(Debug)]
pub struct Outside {
    pub(super) node: NodeId,
    frame: Rect,
    list: DrawList,
}

impl Outside {
    /// The same number as long as the layer is open.
    pub fn id(&self) -> u64 {
        use slotmap::Key;
        self.node.data().as_ffi()
    }

    /// Where its picture goes, shadow included, in the coordinates of the window it belongs to. An event at `p` in
    /// the window that shows it goes to the surface at `p + frame().origin`.
    pub fn frame(&self) -> Rect {
        self.frame
    }

    /// What it draws, from the corner of its frame.
    pub fn draw_list(&self) -> &DrawList {
        &self.list
    }
}

impl Surface {
    /// Where the host can show a menu or a popover that does not fit in the window: the free area of its screen, in
    /// the coordinates of the window. `None` (at first): nowhere, they are cut or scroll in the window.
    pub fn set_overlay_area(&mut self, area: Option<Rect>) {
        if self.tree.overlay_area != area {
            self.tree.overlay_area = area;
            if !self.open_overlays().is_empty() {
                self.needs_layout = true;
                self.tree.layout_all = true;
            }
        }
    }

    /// The menus and popovers of the last frame that the host has to show out of the window, the one in front last.
    pub fn outside(&self) -> &[Outside] {
        &self.outside
    }

    /// Closes the menus and popovers shown out of the window, after a click in another app for example. The ones
    /// with `.interactive_dismiss_disabled` stay.
    pub fn dismiss_outside(&mut self) {
        let mut actions = Vec::new();
        let open: Vec<NodeId> = self.outside.iter().rev().map(|o| o.node).collect();
        for node in open {
            if self.tree.nodes.contains_key(node) && !self.dismiss_disabled(node) {
                let parent = self.tree.nodes[node].parent;
                self.send_message(parent, &crate::primitive::DismissOverlay, &mut actions);
            }
        }
        for a in actions {
            a.call();
        }
    }

    pub(super) fn is_outside(&self, overlay: NodeId) -> bool {
        let win = Rect::from_origin_size(Point::ZERO, self.size);
        self.tree.leaves(win, self.tree.nodes[overlay].rect)
    }

    /// Draws the layers that leave the window, each in its own list. `behind`: the picture of what is behind the
    /// window, if there is one.
    pub(super) fn paint_outside(&mut self, layers: Vec<NodeId>, behind: Option<&veka_graphics::Behind>) {
        self.outside.clear();
        let Some(area) = self.tree.overlay_area else {
            return;
        };
        for node in layers {
            let around = self.tree.nodes[node]
                .rect
                .inset(veka_foundation::Insets::all(-MARGIN));
            let Some(frame) = around.intersection(&area) else {
                continue;
            };
            // Whole points: the texts are as sharp as in the window.
            let frame = Rect::new(
                frame.x().floor(),
                frame.y().floor(),
                frame.width().ceil(),
                frame.height().ceil(),
            );
            let mut list = DrawList::new();
            list.waves = self.list.waves;
            list.waves.animated = false;
            list.waves.flowing = false;
            list.waves.drifting = false;
            list.waves.settling_until = 0.0;
            let back = Vector::new(-frame.x(), -frame.y());
            list.push(DrawCommand::PushTransform(Transform2D::translation(
                back.x, back.y,
            )));
            tree::paint_overlay(&self.tree, &mut list, node);
            tree::drain_above(&self.tree, &mut list);
            list.push(DrawCommand::PopTransform);
            // Nothing of the window is under it: without a picture of the screen, its matter is solid.
            list.behind = Some(match behind {
                Some(b) => veka_graphics::Behind {
                    image: b.image.clone(),
                    rect: b.rect.translate(back),
                    around: b.around,
                },
                None => veka_graphics::Behind {
                    image: crate::views::web_backing(
                        self.tree.nodes[node]
                            .env
                            .color(&veka_colora::Token::WindowBackground.into()),
                    ),
                    rect: Rect::from_origin_size(Point::ZERO, frame.size),
                    around: None,
                },
            });
            // The window draws the next frames.
            let (waves, of) = (&mut self.list.waves, &list.waves);
            waves.animated |= of.animated;
            waves.flowing |= of.flowing;
            waves.drifting |= of.drifting;
            waves.settling_until = waves.settling_until.max(of.settling_until);
            self.outside.push(Outside { node, frame, list });
        }
    }

    /// The field of the waves and the pointer, which move without the layers being drawn again.
    pub(super) fn follow_outside(&mut self) {
        for o in &mut self.outside {
            let back = Vector::new(-o.frame.x(), -o.frame.y());
            let field = self.list.waves;
            o.list.pointer = self.pointer.map(|p| p + back);
            o.list.waves = veka_graphics::WaveField {
                pulse_origin: field.pulse_origin + back,
                previous_origin: field.previous_origin + back,
                ..field
            };
        }
    }
}

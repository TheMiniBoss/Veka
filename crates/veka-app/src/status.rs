//! `MenuBarExtra`, as SwiftUI's: the icon of the app in the menu bar of macOS or the notification area of
//! Windows, with a menu made of views (`Button`, `Toggle`, `Divider`, `Menu`).

use std::rc::Rc;

use swash::zeno::{Cap, Command, Fill, Join, Mask, Stroke, Transform, Vector};
use veka_platform::menu::{Menu, MenuRole};
use veka_platform::{StatusIcon, StatusItem};
use veka_ui::{Element, Surface, component};

/// What `App::menu_bar_extra` was given.
#[derive(Clone)]
pub(crate) struct ExtraSpec {
    pub title: String,
    pub system_image: String,
    pub content: Rc<dyn Fn() -> Vec<Element>>,
}

/// The status item of a running app: its views live in a surface of their own, never shown, which
/// builds its menu and runs its lines.
pub(crate) struct Extra {
    title: String,
    icon: Option<StatusIcon>,
    surface: Surface,
    shown: Option<StatusItem>,
    /// A line ran: the menu is read again (its frame already took what the views had to redo).
    stale: bool,
}

impl Extra {
    pub fn new(spec: &ExtraSpec) -> Self {
        let content = spec.content.clone();
        let title = spec.title.clone();
        let menu_title = title.clone();
        let root = component(move || {
            veka_ui::views::Text(veka_ui::Verbatim(""))
                .commands(vec![veka_ui::views::CommandMenu(menu_title.clone(), content())])
        });
        let mut surface = Surface::new(root);
        surface.resize(veka_ui::prelude::Size::new(1.0, 1.0), 1.0);
        Extra {
            icon: symbol_icon(&spec.system_image, 36),
            title,
            surface,
            shown: None,
            stale: false,
        }
    }

    /// The item as it should be now, or `None` when it has not changed.
    pub fn changed(&mut self) -> Option<StatusItem> {
        let bar = self.surface.menu_bar_for(cfg!(target_os = "macos"));
        let menu = bar
            .menus
            .into_iter()
            .rev()
            .find(|m| m.role == MenuRole::Custom)
            .unwrap_or(Menu {
                title: self.title.clone(),
                role: MenuRole::Custom,
                items: Vec::new(),
            });
        self.stale = false;
        let item = StatusItem {
            title: self.title.clone(),
            icon: self.icon.clone(),
            menu,
        };
        if self.shown.as_ref() == Some(&item) {
            return None;
        }
        self.shown = Some(item.clone());
        Some(item)
    }

    /// Gives the item to the platform again at the next update (its look may depend on the theme).
    pub fn forget_shown(&mut self) {
        self.shown = None;
    }

    /// Whether a state its views read changed, or the item must be given again.
    pub fn needs_update(&self) -> bool {
        self.shown.is_none() || self.stale || self.surface.needs_frame()
    }

    /// Runs the line `id` of its menu. True when it asked to quit the app.
    pub fn perform(&mut self, id: u32) -> bool {
        self.surface.perform_menu_item(id);
        self.surface.frame();
        self.stale = true;
        self.surface
            .take_app_commands()
            .contains(&veka_platform::menu::StandardCommand::Quit)
    }
}

/// The symbol `name` drawn in black on `size` × `size` pixels, for a status item.
pub(crate) fn symbol_icon(name: &str, size: u32) -> Option<StatusIcon> {
    let glyph = veka_symbols::glyph(name, Default::default())?;
    let k = size as f32 / veka_symbols::GRID;
    let width = veka_symbols::stroke_width(400.0);
    let mut alpha = vec![0u8; (size * size) as usize];
    for layer in &glyph.layers {
        let width = width * layer.thickness;
        let mut cmds = Vec::new();
        for e in &layer.path.elements {
            let v = |p: veka_foundation::Point| Vector::new(p.x, p.y);
            cmds.push(match *e {
                veka_graphics::PathEl::MoveTo(p) => Command::MoveTo(v(p)),
                veka_graphics::PathEl::LineTo(p) => Command::LineTo(v(p)),
                veka_graphics::PathEl::QuadTo(c, p) => Command::QuadTo(v(c), v(p)),
                veka_graphics::PathEl::CubicTo(a, b, p) => Command::CurveTo(v(a), v(b), v(p)),
                veka_graphics::PathEl::Close => Command::Close,
            });
        }
        let mut draw = |stroke: Option<f32>, erase: bool| {
            let mut mask = Mask::new(&cmds[..]);
            mask.size(size, size).transform(Some(Transform::scale(k, k)));
            match stroke {
                Some(w) => {
                    let mut s = Stroke::new(w);
                    s.join(Join::Round).cap(Cap::Round);
                    mask.style(s);
                }
                None => {
                    mask.style(Fill::NonZero);
                }
            }
            let (coverage, place) = mask.render();
            for y in 0..place.height {
                for x in 0..place.width {
                    let (px, py) = (place.left + x as i32, place.top + y as i32);
                    if px < 0 || py < 0 || px >= size as i32 || py >= size as i32 {
                        continue;
                    }
                    let c = coverage[(y * place.width + x) as usize];
                    let a = &mut alpha[(py as u32 * size + px as u32) as usize];
                    *a = if erase { a.saturating_sub(c) } else { (*a).max(c) };
                }
            }
        };
        match layer.style {
            veka_symbols::LayerStyle::Stroke => draw(Some(width), layer.knockout),
            veka_symbols::LayerStyle::Fill => draw(None, layer.knockout),
            veka_symbols::LayerStyle::FillAndStroke => {
                draw(None, layer.knockout);
                draw(Some(width), layer.knockout);
            }
            veka_symbols::LayerStyle::Gap { extra } => draw(Some(width + extra * 2.0), true),
        }
    }
    let rgba = alpha.iter().flat_map(|a| [0, 0, 0, *a]).collect();
    Some(StatusIcon {
        width: size,
        height: size,
        rgba,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use veka_ui::prelude::*;

    #[test]
    fn a_symbol_becomes_an_icon() {
        let icon = symbol_icon("bolt", 36).unwrap();
        assert_eq!(icon.rgba.len(), 36 * 36 * 4);
        let ink = icon.rgba.chunks(4).filter(|p| p[3] > 128).count();
        assert!(ink > 50 && ink < 36 * 36 / 2, "{ink}");
        assert!(symbol_icon("no.such.symbol", 36).is_none());
    }

    #[test]
    fn the_menu_is_made_of_views_and_runs_them() {
        let spec = ExtraSpec {
            title: "Veka".into(),
            system_image: "bolt".into(),
            content: Rc::new(move || {
                let count = State::new(0);
                vec![
                    Button(format!("Clicked {}", count.get()), move || {
                        count.set(count.get() + 1)
                    }),
                    Divider(),
                    Button("Quit", || {}),
                ]
            }),
        };
        let mut extra = Extra::new(&spec);
        let item = extra.changed().unwrap();
        assert!(extra.changed().is_none());
        let veka_platform::menu::MenuItem::Action { id, title, .. } = &item.menu.items[0] else {
            panic!("{:?}", item.menu.items)
        };
        assert_eq!(title, "Clicked 0");
        assert_eq!(item.menu.items.len(), 3);
        extra.perform(*id);
        // What the app asks before reading the menu again.
        assert!(extra.needs_update());
        let item = extra.changed().unwrap();
        let veka_platform::menu::MenuItem::Action { title, .. } = &item.menu.items[0] else {
            panic!()
        };
        assert_eq!(title, "Clicked 1");
        // Nothing to give again until something changes, or the theme does.
        assert!(!extra.needs_update());
        extra.forget_shown();
        assert!(extra.needs_update());
        assert!(extra.changed().is_some());
    }
}

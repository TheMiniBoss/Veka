//! The menu bar of an app, as data: what `.commands` gives, for the system to show (the menu bar of
//! macOS) or for a host to show itself (through the C API, as JSON).

use crate::{Key, Modifiers, shortcut_id};

/// A command of the system's own menus. Where the system knows it (macOS), the platform runs it
/// itself; elsewhere the app does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StandardCommand {
    About,
    Services,
    Hide,
    HideOthers,
    ShowAll,
    Quit,
    CloseWindow,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    Delete,
    SelectAll,
    ToggleFullScreen,
    Minimize,
    Zoom,
    BringAllToFront,
}

impl StandardCommand {
    /// The name in the JSON of the menu bar.
    pub fn id(self) -> &'static str {
        match self {
            Self::About => "about",
            Self::Services => "services",
            Self::Hide => "hide",
            Self::HideOthers => "hideOthers",
            Self::ShowAll => "showAll",
            Self::Quit => "quit",
            Self::CloseWindow => "closeWindow",
            Self::Undo => "undo",
            Self::Redo => "redo",
            Self::Cut => "cut",
            Self::Copy => "copy",
            Self::Paste => "paste",
            Self::Delete => "delete",
            Self::SelectAll => "selectAll",
            Self::ToggleFullScreen => "toggleFullScreen",
            Self::Minimize => "minimize",
            Self::Zoom => "zoom",
            Self::BringAllToFront => "bringAllToFront",
        }
    }

    /// The commands of text editing: they go to the view that has the focus, as their shortcut would.
    pub fn is_editing(self) -> bool {
        matches!(
            self,
            Self::Undo | Self::Redo | Self::Cut | Self::Copy | Self::Paste | Self::Delete | Self::SelectAll
        )
    }
}

/// Which menu of the bar it is: the system puts some of them in their own place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MenuRole {
    /// The menu of the app, named after it (macOS).
    App,
    File,
    Edit,
    View,
    /// A menu of the app (`CommandMenu`).
    Custom,
    /// The Window menu: macOS adds the list of the windows.
    Window,
    /// The Help menu: macOS adds its search field.
    Help,
}

impl MenuRole {
    pub fn id(self) -> &'static str {
        match self {
            Self::App => "app",
            Self::File => "file",
            Self::Edit => "edit",
            Self::View => "view",
            Self::Custom => "custom",
            Self::Window => "window",
            Self::Help => "help",
        }
    }
}

/// A line of a menu.
#[derive(Clone, Debug, PartialEq)]
pub enum MenuItem {
    /// A line that is chosen: `id` goes back to the app (`Surface::perform_menu_item`).
    Action {
        id: u32,
        title: String,
        shortcut: Option<(Key, Modifiers)>,
        enabled: bool,
        /// A check before the title (`Some(false)`: a line that can be checked, unchecked now).
        checked: Option<bool>,
        /// A command of the system, which the platform may run itself.
        standard: Option<StandardCommand>,
    },
    /// A line that opens another menu.
    Submenu {
        title: String,
        enabled: bool,
        items: Vec<MenuItem>,
    },
    /// A title of a group of lines, not chosen.
    Header(String),
    Separator,
}

/// A menu of the bar.
#[derive(Clone, Debug, PartialEq)]
pub struct Menu {
    pub title: String,
    pub role: MenuRole,
    pub items: Vec<MenuItem>,
}

/// The menus of the bar, from left to right.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MenuBar {
    pub menus: Vec<Menu>,
}

impl MenuBar {
    /// The line `id`, wherever it is.
    pub fn item(&self, id: u32) -> Option<&MenuItem> {
        fn find(items: &[MenuItem], id: u32) -> Option<&MenuItem> {
            items.iter().find_map(|i| match i {
                MenuItem::Action { id: x, .. } if *x == id => Some(i),
                MenuItem::Submenu { items, .. } => find(items, id),
                _ => None,
            })
        }
        self.menus.iter().find_map(|m| find(&m.items, id))
    }

    /// The menu bar as JSON, for a host that shows it itself:
    /// `{"menus":[{"title":"File","role":"file","items":[…]}]}`. A line is
    /// `{"type":"action","id":3,"title":"Open…","shortcut":"ctrl+o","enabled":true,"checked":null,"standard":null}`,
    /// `{"type":"submenu","title":…,"enabled":…,"items":[…]}`, `{"type":"header","title":…}` or
    /// `{"type":"separator"}`. A shortcut is written as [`shortcut_id`] writes it.
    pub fn to_json(&self) -> String {
        let mut out = String::from("{\"menus\":[");
        for (i, m) in self.menus.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str("{\"title\":");
            json_string(&mut out, &m.title);
            out.push_str(",\"role\":\"");
            out.push_str(m.role.id());
            out.push_str("\",\"items\":");
            json_items(&mut out, &m.items);
            out.push('}');
        }
        out.push_str("]}");
        out
    }
}

fn json_items(out: &mut String, items: &[MenuItem]) {
    out.push('[');
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        match item {
            MenuItem::Action {
                id,
                title,
                shortcut,
                enabled,
                checked,
                standard,
            } => {
                out.push_str(&format!("{{\"type\":\"action\",\"id\":{id},\"title\":"));
                json_string(out, title);
                out.push_str(",\"shortcut\":");
                match shortcut {
                    Some((k, m)) => json_string(out, &shortcut_id(*k, *m)),
                    None => out.push_str("null"),
                }
                out.push_str(&format!(",\"enabled\":{enabled},\"checked\":"));
                match checked {
                    Some(c) => out.push_str(if *c { "true" } else { "false" }),
                    None => out.push_str("null"),
                }
                out.push_str(",\"standard\":");
                match standard {
                    Some(s) => {
                        out.push('"');
                        out.push_str(s.id());
                        out.push('"');
                    }
                    None => out.push_str("null"),
                }
                out.push('}');
            }
            MenuItem::Submenu {
                title,
                enabled,
                items,
            } => {
                out.push_str("{\"type\":\"submenu\",\"title\":");
                json_string(out, title);
                out.push_str(&format!(",\"enabled\":{enabled},\"items\":"));
                json_items(out, items);
                out.push('}');
            }
            MenuItem::Header(title) => {
                out.push_str("{\"type\":\"header\",\"title\":");
                json_string(out, title);
                out.push('}');
            }
            MenuItem::Separator => out.push_str("{\"type\":\"separator\"}"),
        }
    }
    out.push(']');
}

fn json_string(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_json_de_la_barre() {
        let bar = MenuBar {
            menus: vec![Menu {
                title: "File \"A\"".into(),
                role: MenuRole::File,
                items: vec![
                    MenuItem::Action {
                        id: 1,
                        title: "Open…".into(),
                        shortcut: Some((Key::Character('o'), Modifiers::CONTROL)),
                        enabled: true,
                        checked: None,
                        standard: None,
                    },
                    MenuItem::Separator,
                    MenuItem::Submenu {
                        title: "Recent".into(),
                        enabled: false,
                        items: vec![MenuItem::Header("None".into())],
                    },
                ],
            }],
        };
        assert_eq!(
            bar.to_json(),
            "{\"menus\":[{\"title\":\"File \\\"A\\\"\",\"role\":\"file\",\"items\":[{\"type\":\"action\",\"id\":1,\
             \"title\":\"Open…\",\"shortcut\":\"ctrl+o\",\"enabled\":true,\"checked\":null,\"standard\":null},\
             {\"type\":\"separator\"},{\"type\":\"submenu\",\"title\":\"Recent\",\"enabled\":false,\"items\":\
             [{\"type\":\"header\",\"title\":\"None\"}]}]}]}"
        );
        assert!(matches!(bar.item(1), Some(MenuItem::Action { title, .. }) if title == "Open…"));
        assert!(bar.item(2).is_none());
    }
}

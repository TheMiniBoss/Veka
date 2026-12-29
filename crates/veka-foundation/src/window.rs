//! Les notions de fenêtre partagées par l'interface et les plateformes (données seulement).

use crate::{Point, Rect};

/// Un bouton de fenêtre qu'une vue Veka peut jouer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WindowControl {
    Close,
    Minimize,
    Maximize,
    Fullscreen,
}

impl WindowControl {
    /// L'action déclenchée par ce bouton.
    pub fn action(self) -> WindowAction {
        match self {
            WindowControl::Close => WindowAction::Close,
            WindowControl::Minimize => WindowAction::Minimize,
            WindowControl::Maximize => WindowAction::ToggleMaximize,
            WindowControl::Fullscreen => WindowAction::ToggleFullscreen,
        }
    }

    /// Nom dans le schéma (`"close"`, `"minimize"`…).
    pub fn name(self) -> &'static str {
        match self {
            WindowControl::Close => "close",
            WindowControl::Minimize => "minimize",
            WindowControl::Maximize => "maximize",
            WindowControl::Fullscreen => "fullscreen",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "close" => WindowControl::Close,
            "minimize" => WindowControl::Minimize,
            "maximize" => WindowControl::Maximize,
            "fullscreen" => WindowControl::Fullscreen,
            _ => return None,
        })
    }
}

/// Une action sur la fenêtre.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WindowAction {
    Minimize,
    /// Agrandit, ou restaure si la fenêtre est déjà agrandie.
    ToggleMaximize,
    /// Demande la fermeture (comme le bouton du système : l'application peut refuser).
    Close,
    ToggleFullscreen,
    /// Passe la fenêtre devant les autres (et la ressort du Dock ou de la barre des tâches).
    Activate,
}

/// Ce que représente une zone de la fenêtre pour le système.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RegionKind {
    /// La zone déplace la fenêtre (double-clic = agrandir).
    Drag,
    /// La zone est un bouton de fenêtre (`Maximize` garde les Snap Layouts de Windows 11).
    Control(WindowControl),
    /// Une vue interactive posée sur une zone de déplacement : elle garde le pointeur.
    Client,
}

/// Une zone de la fenêtre, en points. Les dernières de la liste sont au-dessus.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowRegion {
    pub rect: Rect,
    pub kind: RegionKind,
}

/// Where a window stands among the windows of every app, as SwiftUI's `WindowLevel`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum WindowLevel {
    /// Behind the windows of every app, over the desktop.
    Desktop,
    /// Among the other windows: the one used last is in front.
    #[default]
    Normal,
    /// In front of the ordinary windows of every app: a dock, a bar, a palette.
    Floating,
}

/// L'état d'une fenêtre, tel que les vues peuvent le lire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WindowInfo {
    pub maximized: bool,
    pub fullscreen: bool,
    /// La fenêtre est au premier plan (elle reçoit le clavier).
    pub active: bool,
    /// The window can be resized (and so maximized): the zoom button is disabled otherwise.
    pub resizable: bool,
}

impl Default for WindowInfo {
    fn default() -> Self {
        Self {
            maximized: false,
            fullscreen: false,
            active: true,
            resizable: true,
        }
    }
}

/// A screen of the computer.
///
/// Its rectangles are in points on the desktop, from the top-left corner of the main screen, y down: the
/// coordinates of a window's position. On Windows, where each screen has its own scale, they are the pixels
/// of the desktop divided by the scale of **this** screen, so the rectangles of two screens of different
/// scales may leave a gap or overlap: place a window with the screen it goes to.
#[derive(Debug, Clone, PartialEq)]
pub struct Screen {
    /// What the system calls it (`\\\\.\\DISPLAY1` on Windows, the number of the display on macOS).
    pub id: String,
    /// Its name for the user.
    pub name: String,
    /// The whole screen.
    pub frame: Rect,
    /// What the system's own bars (taskbar, menu bar, Dock) leave free.
    pub work_area: Rect,
    /// Pixels per point.
    pub scale: f32,
    /// The main screen: the one of the taskbar, or of the menu bar.
    pub primary: bool,
}

impl Screen {
    /// The screen a point belongs to. Where the rectangles of two screens overlap (see [`Screen`]),
    /// `current` wins, then the main screen.
    pub fn at<'a>(screens: &'a [Screen], point: Point, current: Option<&str>) -> Option<&'a Screen> {
        screens
            .iter()
            .filter(|s| s.frame.contains(point))
            .max_by_key(|s| (current == Some(s.id.as_str()), s.primary))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(id: &str, frame: Rect, scale: f32, primary: bool) -> Screen {
        Screen {
            id: id.into(),
            name: id.into(),
            frame,
            work_area: frame,
            scale,
            primary,
        }
    }

    #[test]
    fn a_point_belongs_to_the_screen_that_holds_it() {
        // 3840 x 2160 at 200 %, then 1920 x 1080 at 100 % to its left, then one at 150 % to its right,
        // whose points begin at 2560 and end at 3840.
        let screens = [
            screen("left", Rect::new(-1920.0, 0.0, 1920.0, 1080.0), 1.0, false),
            screen("main", Rect::new(0.0, 0.0, 1920.0, 1080.0), 2.0, true),
            screen("right", Rect::new(2560.0, 0.0, 1280.0, 720.0), 1.5, false),
            screen("above", Rect::new(1000.0, 0.0, 1000.0, 500.0), 1.0, false),
        ];
        let at = |x, current| Screen::at(&screens, Point::new(x, 100.0), current).map(|s| s.id.as_str());
        assert_eq!(at(-10.0, None), Some("left"));
        assert_eq!(at(3000.0, None), Some("right"));
        assert_eq!(at(2200.0, None), None);
        assert_eq!(at(1500.0, None), Some("main"));
        assert_eq!(at(1500.0, Some("above")), Some("above"));
    }
}

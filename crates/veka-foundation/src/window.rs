//! The window notions shared by the interface and the platforms (data only).

use crate::{Point, Rect};

/// A window button that a Veka view can play.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WindowControl {
    Close,
    Minimize,
    Maximize,
    Fullscreen,
}

impl WindowControl {
    /// The action triggered by this button.
    pub fn action(self) -> WindowAction {
        match self {
            WindowControl::Close => WindowAction::Close,
            WindowControl::Minimize => WindowAction::Minimize,
            WindowControl::Maximize => WindowAction::ToggleMaximize,
            WindowControl::Fullscreen => WindowAction::ToggleFullscreen,
        }
    }

    /// Name in the schema (`"close"`, `"minimize"`…).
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

/// An action on the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WindowAction {
    Minimize,
    /// Maximizes, or restores if the window is maximized already.
    ToggleMaximize,
    /// Asks to close (as the button of the system: the application may refuse).
    Close,
    ToggleFullscreen,
    /// Brings the window in front of the others (and back from the Dock or the taskbar).
    Activate,
}

/// What an area of the window is for the system.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RegionKind {
    /// The area moves the window (double-click = zoom).
    Drag,
    /// The area is a window button (`Maximize` keeps the Snap Layouts of Windows 11).
    Control(WindowControl),
    /// An interactive view placed on a drag area: it keeps the pointer.
    Client,
}

/// An area of the window, in points. The last ones of the list are on top.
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

/// The state of a window, as views can read it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WindowInfo {
    pub maximized: bool,
    pub fullscreen: bool,
    /// The window is in the foreground (it receives the keyboard).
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

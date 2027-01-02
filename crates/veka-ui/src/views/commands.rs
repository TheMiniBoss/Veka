//! The menus of the app, as SwiftUI's `.commands`: `CommandMenu` adds a menu, `CommandGroup` changes the
//! standard ones. On macOS they go to the menu bar of the system (see `Surface::menu_bar`); elsewhere,
//! `MenuBar` draws them (`TitleBar` shows it on Windows).
//!
//! ```
//! # use veka_ui::prelude::*;
//! # fn vue() -> Element {
//! Text("Notes").commands(vec![
//!     CommandMenu("Tools", vec![
//!         Button("Count words", || {}).keyboard_shortcut(KeyEquivalent::Character('k'), Modifiers::COMMAND),
//!     ]),
//!     CommandGroup(CommandGroupPosition::After, CommandGroupPlacement::NewItem, vec![
//!         Button("New from clipboard", || {}),
//!     ]),
//! ])
//! # }
//! ```

use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

use veka_colora::{Paint, Token};
use veka_foundation::menu::{MenuBar as MenuBarModel, MenuItem, MenuRole, StandardCommand};
use veka_foundation::{Insets, Key, Modifiers, Point, Rect, Size};
use veka_graphics::Shape;

use crate::Environment;
use crate::element::{Action, Element, component};
use crate::localization::translation;
use crate::primitive::{
    DismissOverlay, EventCx, EventResult, LayoutCx, PaintCx, PointerEvent, Primitive, Proposal,
};
use crate::state::State;
use crate::views::controls::{hide, menu_size};
use crate::views::data_flow::EnvironmentKey;
use crate::views::menu::{Actions, flatten, menu_rows};
use crate::views::{
    Bind, Button, ButtonPrim, DividerPrim, MenuButtonPrim, MenuMessage, PickerPrim, Text, TextPrim,
    TogglePrim,
};

// --- Declaring the commands ------------------------------------------------------------------------

/// A group of the standard menus, as SwiftUI's `CommandGroupPlacement`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CommandGroupPlacement {
    /// « About » (the menu of the app, on macOS).
    AppInfo,
    /// « Settings… » (empty unless the app puts something there).
    AppSettings,
    /// « Services » (macOS).
    SystemServices,
    /// « Hide », « Hide Others », « Show All » (macOS).
    AppVisibility,
    /// « Quit » (macOS), « Exit » at the end of the File menu (Windows).
    AppTermination,
    /// The top of the File menu.
    NewItem,
    /// « Close » (macOS), then saving.
    SaveItem,
    ImportExport,
    Printing,
    /// « Undo », « Redo ».
    Undo,
    /// « Cut », « Copy », « Paste », « Delete », « Select All ».
    Pasteboard,
    TextEditing,
    TextFormatting,
    /// The top of the View menu.
    Toolbar,
    Sidebar,
    /// « Minimize », « Zoom » (macOS).
    WindowSize,
    /// « Bring All to Front » (macOS).
    WindowArrangement,
    /// The windows of the app (the system adds them on macOS).
    WindowList,
    /// The Help menu.
    Help,
}

impl CommandGroupPlacement {
    pub const NAMES: [&'static str; 19] = [
        "appInfo",
        "appSettings",
        "systemServices",
        "appVisibility",
        "appTermination",
        "newItem",
        "saveItem",
        "importExport",
        "printItem",
        "undoRedo",
        "pasteboard",
        "textEditing",
        "textFormatting",
        "toolbar",
        "sidebar",
        "windowSize",
        "windowArrangement",
        "windowList",
        "help",
    ];

    const ALL: [Self; 19] = [
        Self::AppInfo,
        Self::AppSettings,
        Self::SystemServices,
        Self::AppVisibility,
        Self::AppTermination,
        Self::NewItem,
        Self::SaveItem,
        Self::ImportExport,
        Self::Printing,
        Self::Undo,
        Self::Pasteboard,
        Self::TextEditing,
        Self::TextFormatting,
        Self::Toolbar,
        Self::Sidebar,
        Self::WindowSize,
        Self::WindowArrangement,
        Self::WindowList,
        Self::Help,
    ];

    /// The placement of a SwiftUI name (`newItem`, `pasteboard`…).
    pub fn from_name(name: &str) -> Option<Self> {
        Self::NAMES.iter().position(|n| *n == name).map(|i| Self::ALL[i])
    }
}

/// Where a `CommandGroup` goes, from its placement: instead of the standard lines, before or after them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CommandGroupPosition {
    Replacing,
    Before,
    After,
}

impl CommandGroupPosition {
    pub const NAMES: [&'static str; 3] = ["replacing", "before", "after"];

    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "replacing" => Self::Replacing,
            "before" => Self::Before,
            "after" => Self::After,
            _ => return None,
        })
    }
}

/// The primitive of `CommandMenu`: nothing is drawn, `.commands` reads it.
#[derive(Clone)]
pub struct CommandMenuPrim {
    pub title: String,
    pub items: Vec<Element>,
}

impl std::fmt::Debug for CommandMenuPrim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "CommandMenu({:?})", self.title)
    }
}

impl Primitive for CommandMenuPrim {
    fn name(&self) -> &'static str {
        "CommandMenu"
    }
}

/// The primitive of `CommandGroup`.
#[derive(Clone)]
pub struct CommandGroupPrim {
    pub position: CommandGroupPosition,
    pub placement: CommandGroupPlacement,
    pub items: Vec<Element>,
}

impl std::fmt::Debug for CommandGroupPrim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "CommandGroup({:?} {:?})", self.position, self.placement)
    }
}

impl Primitive for CommandGroupPrim {
    fn name(&self) -> &'static str {
        "CommandGroup"
    }
}

/// A menu of the app, as SwiftUI's `CommandMenu`: it goes after the View menu. Its lines are made as
/// those of `Menu`: a `Button` (with its `.keyboard_shortcut`), a `Toggle` (a checked line), a `Menu` (a
/// submenu), a `Picker`, a `Section`, a `Divider`, `.disabled`.
#[allow(non_snake_case)]
pub fn CommandMenu(title: impl Into<String>, items: Vec<Element>) -> Element {
    Element::new(
        CommandMenuPrim {
            title: crate::localization::localized(title.into()),
            items,
        },
        vec![],
    )
}

/// Lines put instead of a group of the standard menus, before or after it, as SwiftUI's
/// `CommandGroup(replacing:)`, `CommandGroup(before:)` and `CommandGroup(after:)`.
#[allow(non_snake_case)]
pub fn CommandGroup(
    position: CommandGroupPosition,
    placement: CommandGroupPlacement,
    items: Vec<Element>,
) -> Element {
    Element::new(
        CommandGroupPrim {
            position,
            placement,
            items,
        },
        vec![],
    )
}

/// The primitive of `.commands`: its commands, read by the surface for the menu bar of the system.
#[derive(Clone)]
pub struct CommandsPrim(pub Rc<Vec<Element>>);

impl std::fmt::Debug for CommandsPrim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Commands({})", self.0.len())
    }
}

impl Primitive for CommandsPrim {
    fn name(&self) -> &'static str {
        "commands"
    }
}

/// The commands above a view (those of every `.commands` around it), read by `MenuBar`.
pub struct CommandsKey;

impl EnvironmentKey for CommandsKey {
    type Value = Rc<Vec<Element>>;
    fn default_value() -> Rc<Vec<Element>> {
        Rc::default()
    }
}

impl Element {
    /// The menus of the app, as SwiftUI's `.commands` on a scene: `CommandMenu` and `CommandGroup`. Put it
    /// on the root view of the window; the menu bar shows the commands of the window in front.
    pub fn commands(self, commands: Vec<Element>) -> Element {
        let commands = Rc::new(commands);
        let inner = commands.clone();
        component(move || {
            let mut all = (*Environment::get::<CommandsKey>()).clone();
            all.extend(inner.iter().cloned());
            self.clone().environment::<CommandsKey>(Rc::new(all))
        })
        .wrap(CommandsPrim(commands))
    }
}

// --- The standard commands --------------------------------------------------------------------------

thread_local! {
    static STANDARD: RefCell<Vec<StandardCommand>> = const { RefCell::new(Vec::new()) };
}

/// Asks for a command of the system (`Copy`, `Minimize`…), run after the event by the surface of the
/// window, or by the host.
pub fn perform_standard_command(command: StandardCommand) {
    STANDARD.with(|s| s.borrow_mut().push(command));
}

/// Quits the app, as « Quit » of its menu: each window is asked to close first (a document asks to be
/// saved). For a `Button` of a `MenuBarExtra`: `Button("Quit", quit_app)`.
pub fn quit_app() {
    perform_standard_command(StandardCommand::Quit);
}

pub(crate) fn take_standard_commands() -> Vec<StandardCommand> {
    STANDARD.with(|s| std::mem::take(&mut *s.borrow_mut()))
}

/// The mark of a line made for a command of the system: the menu bar of macOS runs it itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StandardCommandMark(pub StandardCommand);

impl Primitive for StandardCommandMark {
    fn name(&self) -> &'static str {
        "standardCommand"
    }
}

/// A shortcut that a line of a menu only shows: the system, or the view with the focus, already takes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuShortcutHint {
    pub key: Key,
    pub modifiers: Modifiers,
}

impl Primitive for MenuShortcutHint {
    fn name(&self) -> &'static str {
        "menuShortcutHint"
    }
}

/// The shortcut of a standard command, on this platform.
pub fn standard_shortcut(command: StandardCommand, mac: bool) -> Option<(Key, Modifiers)> {
    let cmd = if mac { Modifiers::META } else { Modifiers::CONTROL };
    let c = |ch| Some((Key::Character(ch), cmd));
    match command {
        StandardCommand::Hide if mac => c('h'),
        StandardCommand::HideOthers if mac => Some((Key::Character('h'), Modifiers::META | Modifiers::ALT)),
        StandardCommand::Quit if mac => c('q'),
        StandardCommand::Quit => Some((Key::F(4), Modifiers::ALT)),
        StandardCommand::CloseWindow => c('w'),
        StandardCommand::Undo => c('z'),
        StandardCommand::Redo if mac => Some((Key::Character('z'), Modifiers::META | Modifiers::SHIFT)),
        StandardCommand::Redo => c('y'),
        StandardCommand::Cut => c('x'),
        StandardCommand::Copy => c('c'),
        StandardCommand::Paste => c('v'),
        // Not on macOS: a key equivalent without modifiers would take the key from the text fields.
        StandardCommand::Delete if !mac => Some((Key::Delete, Modifiers::NONE)),
        StandardCommand::SelectAll => c('a'),
        StandardCommand::ToggleFullScreen if mac => {
            Some((Key::Character('f'), Modifiers::META | Modifiers::CONTROL))
        }
        StandardCommand::ToggleFullScreen => Some((Key::F(11), Modifiers::NONE)),
        StandardCommand::Minimize if mac => c('m'),
        _ => None,
    }
}

/// A line for a command of the system.
fn standard(title: impl Into<String>, command: StandardCommand, mac: bool) -> Element {
    let line = Button(title, move || perform_standard_command(command));
    let line = match standard_shortcut(command, mac) {
        Some((key, modifiers)) => line.wrap(MenuShortcutHint { key, modifiers }),
        None => line,
    };
    line.wrap(StandardCommandMark(command))
}

/// A word of the standard menus, in the language of the view being evaluated. Its catalog key says it
/// belongs to a menu, so that an app's own « Edit » or « Zoom » keeps its meaning.
pub(crate) fn menu_word(english: &str) -> String {
    translation(&format!("menu.{english}")).unwrap_or_else(|| english.to_string())
}

/// The lines of a group of the standard menus, before `CommandGroup` changes them.
fn standard_group(p: CommandGroupPlacement, app: &str, mac: bool) -> Vec<Element> {
    use CommandGroupPlacement as P;
    use StandardCommand as S;
    let s = |t: &str, c| standard(menu_word(t), c, mac);
    // A title that names the app, as « Quit %@ ».
    let named = |t: &str, c| standard(menu_word(t).replacen("%@", app, 1), c, mac);
    match (p, mac) {
        (P::AppInfo, true) => vec![named("About %@", S::About)],
        (P::SystemServices, true) => vec![s("Services", S::Services)],
        (P::AppVisibility, true) => vec![
            named("Hide %@", S::Hide),
            s("Hide Others", S::HideOthers),
            s("Show All", S::ShowAll),
        ],
        (P::AppTermination, true) => vec![named("Quit %@", S::Quit)],
        (P::AppTermination, false) => vec![s("Exit", S::Quit)],
        (P::SaveItem, true) => vec![s("Close", S::CloseWindow)],
        (P::Undo, _) => {
            let [(undo, can_undo), (redo, can_redo)] = crate::undo::menu_lines();
            vec![
                s(&undo, S::Undo).disabled(!can_undo),
                s(&redo, S::Redo).disabled(!can_redo),
            ]
        }
        (P::Pasteboard, _) => vec![
            s("Cut", S::Cut),
            s("Copy", S::Copy),
            s("Paste", S::Paste),
            s("Delete", S::Delete),
            s("Select All", S::SelectAll),
        ],
        (P::WindowSize, true) => vec![s("Minimize", S::Minimize), s("Zoom", S::Zoom)],
        (P::WindowArrangement, true) => vec![s("Bring All to Front", S::BringAllToFront)],
        _ => vec![],
    }
}

/// A menu of the bar, made of views (the lines of a `Menu`).
#[derive(Clone)]
pub struct MenuSpec {
    pub title: String,
    pub role: MenuRole,
    pub items: Vec<Element>,
}

impl std::fmt::Debug for MenuSpec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "MenuSpec({:?}, {} lines)", self.title, self.items.len())
    }
}

/// The menus of the bar for these commands, as on macOS (`mac`) or Windows: the standard menus changed by
/// the `CommandGroup`s, with the `CommandMenu`s after the View menu. A menu left empty is not shown (but
/// the menu of the app on macOS).
pub fn app_menus(commands: &[Element], app: &str, mac: bool) -> Vec<MenuSpec> {
    use CommandGroupPlacement as P;
    let mut groups: Vec<&CommandGroupPrim> = Vec::new();
    let mut custom: Vec<&CommandMenuPrim> = Vec::new();
    for c in commands {
        if let Some(g) = c.primitive::<CommandGroupPrim>() {
            groups.push(g);
        } else if let Some(m) = c.primitive::<CommandMenuPrim>() {
            custom.push(m);
        }
    }
    // The lines of a group: those put before it, its own (or the last replacing ones), those after it.
    let group = |p: P| -> Vec<Element> {
        let of = |pos| {
            groups
                .iter()
                .filter(move |g| g.placement == p && g.position == pos)
        };
        let mut out: Vec<Element> = of(CommandGroupPosition::Before)
            .flat_map(|g| g.items.clone())
            .collect();
        match of(CommandGroupPosition::Replacing).next_back() {
            Some(g) => out.extend(g.items.iter().cloned()),
            None => out.extend(standard_group(p, app, mac)),
        }
        out.extend(of(CommandGroupPosition::After).flat_map(|g| g.items.clone()));
        out
    };
    // The groups of a menu, with a separator between those that have lines.
    let menu = |title: &str, role: MenuRole, placements: &[P], tail: Vec<Element>| -> MenuSpec {
        let mut items: Vec<Element> = Vec::new();
        let parts = placements.iter().map(|&p| group(p)).chain(std::iter::once(tail));
        for part in parts {
            if part.is_empty() {
                continue;
            }
            if !items.is_empty() {
                items.push(crate::views::Divider());
            }
            items.extend(part);
        }
        MenuSpec {
            title: title.to_string(),
            role,
            items,
        }
    };
    let mut menus = Vec::new();
    if mac {
        menus.push(menu(
            app,
            MenuRole::App,
            &[
                P::AppInfo,
                P::AppSettings,
                P::SystemServices,
                P::AppVisibility,
                P::AppTermination,
            ],
            vec![],
        ));
        menus.push(menu(
            &menu_word("File"),
            MenuRole::File,
            &[P::NewItem, P::SaveItem, P::ImportExport, P::Printing],
            vec![],
        ));
    } else {
        menus.push(menu(
            &menu_word("File"),
            MenuRole::File,
            &[
                P::NewItem,
                P::SaveItem,
                P::ImportExport,
                P::Printing,
                P::AppTermination,
            ],
            vec![],
        ));
    }
    menus.push(menu(
        &menu_word("Edit"),
        MenuRole::Edit,
        &[P::Undo, P::Pasteboard, P::TextEditing, P::TextFormatting],
        vec![],
    ));
    let full_screen = if mac {
        vec![standard(
            menu_word("Enter Full Screen"),
            StandardCommand::ToggleFullScreen,
            mac,
        )]
    } else {
        vec![]
    };
    // macOS and Windows name this menu differently in some languages.
    let view = translation("menu.View (macOS)").filter(|_| mac);
    menus.push(menu(
        &view.unwrap_or_else(|| menu_word("View")),
        MenuRole::View,
        &[P::Toolbar, P::Sidebar],
        full_screen,
    ));
    for m in custom {
        menus.push(MenuSpec {
            title: m.title.clone(),
            role: MenuRole::Custom,
            items: m.items.clone(),
        });
    }
    if mac {
        menus.push(menu(
            &menu_word("Window"),
            MenuRole::Window,
            &[P::WindowSize, P::WindowArrangement, P::WindowList],
            vec![],
        ));
    }
    let help = if mac {
        vec![]
    } else {
        // On Windows, « About » is at the end of the Help menu.
        group(P::AppInfo)
    };
    menus.push(menu(&menu_word("Help"), MenuRole::Help, &[P::Help], help));
    menus.retain(|m| m.role == MenuRole::App || !m.items.is_empty());
    menus
}

/// What a line of the menu bar does.
#[derive(Clone)]
pub enum MenuAction {
    Run(Action),
    Standard(StandardCommand),
}

/// The text of a view: its first `Text`.
fn text_in(e: &Element) -> Option<String> {
    if let Some(t) = e.primitive::<TextPrim>() {
        return Some(t.content.clone());
    }
    e.children().iter().find_map(text_in)
}

/// The lines of a menu as data, and their actions (`actions[id - 1]`).
fn model_items(items: Vec<Element>, actions: &mut Vec<MenuAction>) -> Vec<MenuItem> {
    let mut out = Vec::new();
    for item in flatten(items) {
        let mut item = item;
        let mut shortcut = None;
        let mut disabled = false;
        let mut std_command = None;
        loop {
            if let Some(k) = item.primitive::<crate::views::KeyboardShortcut>() {
                if *k != crate::views::KeyboardShortcut::NONE {
                    shortcut = Some((k.key, k.modifiers));
                }
            } else if let Some(h) = item.primitive::<MenuShortcutHint>() {
                shortcut = Some((h.key, h.modifiers));
            } else if let Some(s) = item.primitive::<StandardCommandMark>() {
                std_command = Some(s.0);
            } else if let Some(d) = item.primitive::<crate::views::DisabledPrim>() {
                disabled |= d.disabled;
            } else if item.primitive::<crate::views::HelpPrim>().is_some()
                || item.primitive::<crate::views::OverflowPriorityPrim>().is_some()
                || item.primitive::<crate::views::EnvModifier>().is_some()
                || item.primitive::<crate::layout::Frame>().is_some()
                || item.primitive::<crate::layout::FlexFrame>().is_some()
            {
            } else {
                break;
            }
            match item.children().first() {
                Some(c) => item = c.clone(),
                None => break,
            }
        }
        // A menu of the system has no row of buttons: those of a `ControlGroup` become lines.
        if item.primitive::<crate::views::ControlGroupPrim>().is_some() {
            out.extend(model_items(item.children().to_vec(), actions));
            continue;
        }
        let mut action = |a: MenuAction, title: String, checked: Option<bool>| {
            actions.push(a);
            MenuItem::Action {
                id: actions.len() as u32,
                title,
                shortcut,
                enabled: !disabled,
                checked,
                standard: std_command,
            }
        };
        if item.primitive::<DividerPrim>().is_some() {
            if !matches!(out.last(), None | Some(MenuItem::Separator)) {
                out.push(MenuItem::Separator);
            }
        } else if let Some(b) = item.primitive::<ButtonPrim>() {
            let title = text_in(&item).unwrap_or_default();
            let a = match std_command {
                Some(c) => MenuAction::Standard(c),
                None => MenuAction::Run(b.action.clone()),
            };
            out.push(action(a, title, None));
        } else if let Some(t) = item.primitive::<TogglePrim>() {
            let on = (t.is_on.get)();
            let set = t.is_on.set.clone();
            let title = text_in(&item).unwrap_or_default();
            out.push(action(
                MenuAction::Run(Action::new(move || set(!on))),
                title,
                Some(on),
            ));
        } else if let Some(sub) = item.primitive::<MenuButtonPrim>() {
            let (title, items) = sub.parts();
            out.push(MenuItem::Submenu {
                title,
                enabled: !disabled,
                items: model_items(items, actions),
            });
        } else if let Some(p) = item.primitive::<PickerPrim>() {
            let ch = item.children();
            let current = (p.index.get)();
            let mut items = Vec::new();
            for (k, c) in ch[1..ch.len().saturating_sub(2)].iter().enumerate() {
                let set = p.index.set.clone();
                actions.push(MenuAction::Run(Action::new(move || set(Some(k)))));
                items.push(MenuItem::Action {
                    id: actions.len() as u32,
                    title: text_in(c).unwrap_or_default(),
                    shortcut: None,
                    enabled: true,
                    checked: Some(current == Some(k)),
                    standard: None,
                });
            }
            out.push(MenuItem::Submenu {
                title: ch.first().and_then(text_in).unwrap_or_default(),
                enabled: !disabled,
                items,
            });
        } else if let Some(t) = text_in(&item) {
            out.push(MenuItem::Header(t));
        }
    }
    if matches!(out.last(), Some(MenuItem::Separator)) {
        out.pop();
    }
    out
}

/// The menu bar as data (for the system or a host), and the actions of its lines (`actions[id - 1]`).
pub fn menu_bar_model(menus: Vec<MenuSpec>) -> (MenuBarModel, Vec<MenuAction>) {
    let mut actions = Vec::new();
    let menus = menus
        .into_iter()
        .map(|m| veka_foundation::menu::Menu {
            title: m.title,
            role: m.role,
            items: model_items(m.items, &mut actions),
        })
        .collect();
    (MenuBarModel { menus }, actions)
}

// --- The menu bar drawn by Veka ---------------------------------------------------------------------

/// The state of a `MenuBar`: where its titles are, the one under the pointer.
#[derive(Default)]
pub struct MenuBarState {
    titles: Vec<Rect>,
    hovered: Option<usize>,
    /// Abstract Waves: the menu grows out of its title, and back; the menu it is about, and its place.
    morph: super::morph::Morph,
    menu: Option<usize>,
    menu_rect: Rect,
}

/// A bar of menus drawn by Veka: its children are the titles, then a menu per title.
#[derive(Clone)]
pub struct MenuBarPrim {
    open: Bind<Option<usize>>,
    actions: Vec<Actions>,
}

impl std::fmt::Debug for MenuBarPrim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "MenuBar({}, open {:?})", self.actions.len(), (self.open.get)())
    }
}

impl MenuBarPrim {
    fn at(st: &MenuBarState, p: Point) -> Option<usize> {
        st.titles.iter().position(|r| r.contains(p))
    }
}

impl Primitive for MenuBarPrim {
    fn name(&self) -> &'static str {
        "MenuBar"
    }

    fn create_state(&self) -> Box<dyn Any> {
        Box::<MenuBarState>::default()
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        let n = self.actions.len();
        let ch = cx.children();
        let (mut w, mut h) = (0.0f32, 0.0f32);
        for &c in ch.iter().take(n) {
            let s = cx.measure(c, Proposal::new(None, None));
            w += s.width;
            h = h.max(s.height);
        }
        let _ = p;
        Size::new(w, h)
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let n = self.actions.len();
        let ch = cx.children();
        let mut x = rect.x();
        let mut titles = Vec::with_capacity(n);
        for &c in ch.iter().take(n) {
            let s = cx.measure(c, Proposal::new(None, None));
            let r = Rect::new(x, rect.y() + (rect.height() - s.height) * 0.5, s.width, s.height);
            cx.place(c, r);
            titles.push(r);
            x += s.width;
        }
        let open = (self.open.get)();
        let mut menu_rect = None;
        for (i, &menu) in ch.iter().skip(n).enumerate() {
            match (open == Some(i), titles.get(i)) {
                (true, Some(t)) => {
                    // Under its title, inside the window.
                    // Out of the window when what is under the bar is too short.
                    let natural = cx.measure(menu, Proposal::new(None, None));
                    let above = rect.max_y() - cx.window_rect().y();
                    let win = cx.overlay_room(Size::new(natural.width, natural.height + above), *t);
                    let s = menu_size(cx, menu, (win.max_y() - rect.max_y()).max(80.0));
                    let w = s.width.max(160.0);
                    let x = t.x().min(win.max_x() - w).max(win.x());
                    let r = Rect::new(x, rect.max_y(), w, s.height);
                    cx.measure(menu, Proposal::exact(r.size));
                    cx.place(menu, r);
                    menu_rect = Some(r);
                }
                _ => hide(cx, menu, rect.origin),
            }
        }
        let waves = cx.env().waves_controls();
        let start = cx.state_and_text::<MenuBarState, _>(|st, _, _| {
            st.titles = titles;
            if let Some(r) = menu_rect {
                st.menu = open;
                st.menu_rect = r;
            }
            waves && st.morph.set_open(open.is_some())
        });
        if start {
            cx.request_tick();
        }
    }

    fn hit_shape(&self) -> Option<Shape> {
        Some(Shape::Rectangle)
    }

    fn hit_with_open_layer(&self) -> bool {
        true
    }

    fn paints_from_layout(&self) -> bool {
        true
    }

    fn paint(&self, cx: &mut PaintCx<'_>, _rect: Rect) {
        let open = (self.open.get)();
        let (titles, hovered) = {
            let st = cx.state::<MenuBarState>();
            (st.titles.clone(), st.hovered)
        };
        // The title of the open menu, or under the pointer, on a light fill.
        if let Some(r) = open.or(hovered).and_then(|i| titles.get(i)) {
            let fill = cx.env().color(&Paint::from(Token::Fill));
            cx.list().fill(
                Shape::RoundedRectangle(veka_graphics::CornerRadii::all(super::corners::SMALL)),
                r.inset(Insets {
                    top: 4.0,
                    leading: 0.0,
                    bottom: 4.0,
                    trailing: 0.0,
                }),
                fill,
            );
        }
        cx.paint_children();
        let st = cx.state::<MenuBarState>();
        let (morph, menu, menu_rect) = (st.morph, st.menu, st.menu_rect);
        let layer = menu.and_then(|i| cx.children().get(self.actions.len() + i).copied());
        let title = menu.and_then(|i| titles.get(i).copied());
        let (Some(layer), Some(title)) = (layer, title) else {
            return;
        };
        if !cx.env().waves_controls() || !morph.visible() {
            return;
        }
        let out = cx.leaves(menu_rect);
        let (radius, fade) = (title.height() * 0.5, out || cx.env().reduces_motion());
        if open.is_some() {
            let time = cx.list().waves.time;
            super::morph::announce(layer, title, radius, morph.progress, fade, time);
        } else if !out {
            let m = super::morph::MorphFrame::new(title, radius, morph.progress, fade);
            crate::tree::paint_above(cx, |cx| {
                super::waves_controls::menu_ghost(cx, &m, layer, menu_rect);
            });
        }
    }

    fn tick(&self, cx: &mut EventCx<'_>) -> crate::primitive::TickResult {
        let now = cx.now();
        let (response, damping) = {
            let t = super::waves_controls::tune(cx.env(), crate::ControlKind::Menu);
            (t.response, t.damping)
        };
        let st = cx.state::<MenuBarState>();
        let active = st.morph.moving() && st.morph.step_with(now, response, damping);
        crate::primitive::TickResult {
            repaint: true,
            active,
            ..Default::default()
        }
    }

    fn pointer(&self, cx: &mut EventCx<'_>, event: PointerEvent) -> EventResult {
        let open = (self.open.get)();
        let st = cx.state::<MenuBarState>();
        let mut r = EventResult {
            handled: true,
            repaint: true,
            ..Default::default()
        };
        let set = |v: Option<usize>| {
            let s = self.open.set.clone();
            Some(Action::new(move || s(v)))
        };
        match event {
            PointerEvent::Move { position, .. } => {
                st.hovered = Self::at(st, position);
                // A menu is open: the pointer over another title opens that one.
                if let (Some(o), Some(h)) = (open, st.hovered)
                    && o != h
                {
                    r.action = set(Some(h));
                    r.relayout = true;
                }
            }
            PointerEvent::Down { position } => {
                if let Some(i) = Self::at(st, position) {
                    r.action = set(if open == Some(i) { None } else { Some(i) });
                    r.relayout = true;
                }
            }
            PointerEvent::Up { .. } => {}
            PointerEvent::Leave => st.hovered = None,
        }
        r
    }

    fn message(&self, _cx: &mut EventCx<'_>, message: &dyn Any) -> EventResult {
        let open = (self.open.get)();
        let close = self.open.set.clone();
        let mut r = EventResult {
            handled: true,
            repaint: true,
            relayout: true,
            ..Default::default()
        };
        if message.is::<DismissOverlay>() {
            r.action = Some(Action::new(move || close(None)));
        } else if let Some(MenuMessage::Choose(i)) = message.downcast_ref::<MenuMessage>() {
            let run = open
                .and_then(|o| self.actions.get(o))
                .and_then(|a| a.get(*i).cloned().flatten());
            r.action = Some(Action::new(move || {
                close(None);
                if let Some(a) = &run {
                    a.call();
                }
            }));
        } else {
            return EventResult::default();
        }
        r
    }
}

/// The letter of a menu for Alt (its first letter).
fn mnemonic(title: &str) -> Option<char> {
    title
        .chars()
        .find(|c| c.is_alphanumeric())
        .and_then(|c| c.to_lowercase().next())
}

/// The menus of `.commands` above it, drawn by Veka as a bar of titles (as Windows apps have under or in
/// their title bar): a click opens a menu, the pointer moves to the next one, Alt + the first letter of a
/// title or F10 opens it from the keyboard, ← and → go from one to the next. `TitleBar` shows it on Windows.
#[allow(non_snake_case)]
pub fn MenuBar() -> Element {
    MenuBarWith(cfg!(target_os = "macos"))
}

/// A `MenuBar` with the menus of macOS (`mac`) or of Windows.
#[allow(non_snake_case)]
pub fn MenuBarWith(mac: bool) -> Element {
    component(move || {
        let commands = Environment::get::<CommandsKey>();
        if commands.is_empty() {
            return crate::views::stack(crate::layout::Axis::Horizontal, Some(0.0), vec![]);
        }
        let open = State::new(None::<usize>);
        let menus = app_menus(&commands, &app_name(), mac);
        let n = menus.len();
        let mut titles = Vec::with_capacity(n);
        let mut layers = Vec::with_capacity(n);
        let mut actions = Vec::with_capacity(n);
        for m in &menus {
            titles.push(Text(m.title.clone()).padding_hv(10.0, 4.0));
            let (layer, a) = menu_rows(m.items.clone());
            layers.push(layer);
            actions.push(a);
        }
        let bind = Bind::from(open);
        let mut children = titles;
        children.extend(layers);
        let mut bar = Element::new(MenuBarPrim { open: bind, actions }, children);
        // Alt + the first letter of a title, F10 for the first menu.
        let mut keys = vec![crate::views::navigation::shortcut(
            Key::F(10),
            Modifiers::NONE,
            move || open.set(Some(0)),
        )];
        for (i, m) in menus.iter().enumerate() {
            if let Some(c) = mnemonic(&m.title) {
                keys.push(crate::views::navigation::shortcut(
                    Key::Character(c),
                    Modifiers::ALT,
                    move || open.set(Some(i)),
                ));
            }
        }
        if let Some(o) = open.get() {
            // ← and → go from one menu to the next while one is open.
            keys.push(crate::views::navigation::shortcut(
                Key::ArrowLeft,
                Modifiers::NONE,
                move || open.set(Some((o + n - 1) % n)),
            ));
            keys.push(crate::views::navigation::shortcut(
                Key::ArrowRight,
                Modifiers::NONE,
                move || open.set(Some((o + 1) % n)),
            ));
        }
        for k in keys {
            bar = bar.overlay(k);
        }
        bar
    })
}

thread_local! {
    static APP_NAME: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// The name of the app in its menus (« About Notes », « Quit Notes »). By default, the name of the
/// program; the host sets the one the system shows.
pub fn set_app_name(name: impl Into<String>) {
    APP_NAME.with(|n| *n.borrow_mut() = Some(name.into()));
}

/// The name of the app in its menus.
pub fn app_name() -> String {
    APP_NAME.with(|n| n.borrow().clone()).unwrap_or_else(|| {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
            .unwrap_or_else(|| "Veka".to_string())
    })
}

impl MenuButtonPrim {
    /// Its title and its lines.
    pub fn parts(&self) -> (String, Vec<Element>) {
        (self.title.clone(), self.items.clone())
    }
}

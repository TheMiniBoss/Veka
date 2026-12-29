//! L'application et ses fenêtres.

use std::ffi::{c_char, c_void};

use veka_app::App;
use veka_platform::{Chrome, Size, SystemBackdrop, WindowDesc, WindowLevel};
use veka_ui::Element;
use veka_ui::schema::Params;

use crate::{VekaContext, VekaElement, build, context, guard, set_error, string, take};

/// Une application. Opaque.
pub struct VekaApp {
    pub(crate) app: App,
}

/// Déclare les états de la fenêtre (rappelée avant chaque `body`).
pub type VekaSetupFn = Option<unsafe extern "C" fn(cx: *mut VekaContext, user: *mut c_void)>;

/// Construit le contenu de la fenêtre. L'élément renvoyé est consommé par Veka.
pub type VekaBodyFn =
    Option<unsafe extern "C" fn(cx: *mut VekaContext, user: *mut c_void) -> *mut VekaElement>;

/// La vue d'une fenêtre C : `setup` puis `body`, rappelées quand un état change.
pub(crate) fn window_view(
    setup: VekaSetupFn,
    body: VekaBodyFn,
    user: *mut c_void,
) -> impl Fn() -> Element + 'static {
    move || {
        // SAFETY : fonctions et `user` fournis par le C, valides tant que l'application tourne.
        unsafe {
            if let Some(setup) = setup {
                setup(context(), user);
            }
            let element = match body {
                Some(body) => body(context(), user),
                None => std::ptr::null_mut(),
            };
            take(element).unwrap_or_else(|_| {
                set_error("body a renvoyé NULL (voir l'erreur précédente)");
                build("VStack", Params::new(), vec![]).expect("pile vide")
            })
        }
    }
}

/// Crée une application vide.
#[unsafe(no_mangle)]
pub extern "C" fn veka_app_new() -> *mut VekaApp {
    guard(std::ptr::null_mut(), || {
        // The views of plugins work in the app's `.vk` files.
        crate::install_plugin_views();
        Ok(Box::into_raw(Box::new(VekaApp { app: App::new() })))
    })
}

/// Ajoute une fenêtre de `width` × `height` points. Renvoie 0, ou -1 en cas d'erreur.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_app_add_window(
    app: *mut VekaApp,
    title: *const c_char,
    width: f32,
    height: f32,
    setup: VekaSetupFn,
    body: VekaBodyFn,
    user: *mut c_void,
) -> i32 {
    guard(-1, || {
        if app.is_null() {
            return Err("application NULL".into());
        }
        if body.is_none() {
            return Err("veka_app_add_window : body NULL".into());
        }
        // SAFETY : contrat de l'API.
        let title = unsafe { string(title, "titre") }?;
        let app = unsafe { &mut *app };
        let desc = WindowDesc::new(title).size(Size::new(width, height));
        app.app = std::mem::take(&mut app.app).window_with(desc, window_view(setup, body, user));
        Ok(0)
    })
}

/// Décoration d'une fenêtre.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaChrome {
    /// Barre et boutons du système.
    System,
    /// Barre du système masquée (macOS garde ses feux).
    Hidden,
    /// Aucune décoration du système : Veka dessine tout.
    Custom,
}

/// Tous les réglages d'une fenêtre.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaWindowDesc {
    pub title: *const c_char,
    /// Taille du contenu, en points.
    pub width: f32,
    pub height: f32,
    /// Taille minimale (0 : aucune).
    pub min_width: f32,
    pub min_height: f32,
    pub resizable: bool,
    pub chrome: VekaChrome,
    /// `VEKA_CHROME_CUSTOM` : fond transparent.
    pub transparent: bool,
    /// `VEKA_CHROME_CUSTOM` : ombre du système.
    pub shadow: bool,
    /// `VEKA_CHROME_CUSTOM` : rayon des coins, en points.
    pub corner_radius: f32,
    /// Largeur des bords de redimensionnement, en points (0 : 6 points).
    pub resize_margin: f32,
    /// Matériau du système derrière le contenu (Mica, Acrylic, vibrancy macOS).
    pub backdrop: VekaSystemBackdrop,
}

/// Matériau du système derrière le contenu d'une fenêtre : Windows 11 (Mica, Mica Alt, Acrylic) et
/// macOS (fond de fenêtre, barre latérale, HUD). Veka se dessine par-dessus, sur un fond transparent.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaSystemBackdrop {
    None,
    Mica,
    MicaAlt,
    Acrylic,
}

/// Réglages par défaut : 480 × 320, redimensionnable, décoration du système.
#[unsafe(no_mangle)]
pub extern "C" fn veka_window_desc_default(title: *const c_char) -> VekaWindowDesc {
    VekaWindowDesc {
        title,
        width: 480.0,
        height: 320.0,
        min_width: 0.0,
        min_height: 0.0,
        resizable: true,
        chrome: VekaChrome::System,
        transparent: false,
        shadow: true,
        corner_radius: 8.0,
        resize_margin: 6.0,
        backdrop: VekaSystemBackdrop::None,
    }
}

/// Ajoute une fenêtre avec tous ses réglages. Renvoie 0, ou -1 en cas d'erreur.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_app_add_window_ex(
    app: *mut VekaApp,
    desc: *const VekaWindowDesc,
    setup: VekaSetupFn,
    body: VekaBodyFn,
    user: *mut c_void,
) -> i32 {
    guard(-1, || {
        if app.is_null() || desc.is_null() {
            return Err("application ou réglages NULL".into());
        }
        if body.is_none() {
            return Err("veka_app_add_window_ex : body NULL".into());
        }
        // SAFETY : contrat de l'API.
        let (app, d) = unsafe { (&mut *app, *desc) };
        let desc = unsafe { window_desc(&d) }?;
        app.app = std::mem::take(&mut app.app).window_with(desc, window_view(setup, body, user));
        Ok(0)
    })
}

/// Les réglages Rust d'une fenêtre C.
pub(crate) unsafe fn window_desc(d: &VekaWindowDesc) -> Result<WindowDesc, String> {
    {
        // SAFETY : contrat de l'API.
        let title = unsafe { string(d.title, "titre") }?;
        let mut desc = WindowDesc::new(title)
            .size(Size::new(d.width, d.height))
            .resizable(d.resizable)
            .chrome(match d.chrome {
                VekaChrome::System => Chrome::System,
                VekaChrome::Hidden => Chrome::Hidden,
                VekaChrome::Custom => Chrome::Custom {
                    transparent: d.transparent,
                    shadow: d.shadow,
                    corner_radius: d.corner_radius,
                },
            });
        if d.min_width > 0.0 || d.min_height > 0.0 {
            desc = desc.min_size(Size::new(d.min_width, d.min_height));
        }
        if d.resize_margin > 0.0 {
            desc = desc.resize_margin(d.resize_margin);
        }
        desc = desc.backdrop(match d.backdrop {
            VekaSystemBackdrop::None => SystemBackdrop::None,
            VekaSystemBackdrop::Mica => SystemBackdrop::Mica,
            VekaSystemBackdrop::MicaAlt => SystemBackdrop::MicaAlt,
            VekaSystemBackdrop::Acrylic => SystemBackdrop::Acrylic,
        });
        Ok(desc)
    }
}

/// Déclare une fenêtre sans l'ouvrir, sous le nom `id` (comme `Window(id:)` de SwiftUI). Elle
/// s'ouvre par `veka_open_window(id)`, et passe devant si elle est déjà ouverte. Renvoie 0, ou -1 en
/// cas d'erreur.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_app_window_group(
    app: *mut VekaApp,
    id: *const c_char,
    desc: *const VekaWindowDesc,
    setup: VekaSetupFn,
    body: VekaBodyFn,
    user: *mut c_void,
) -> i32 {
    guard(-1, || {
        if app.is_null() || desc.is_null() {
            return Err("application ou réglages NULL".into());
        }
        if body.is_none() {
            return Err("veka_app_window_group : body NULL".into());
        }
        // SAFETY : contrat de l'API.
        let (app, d) = unsafe { (&mut *app, *desc) };
        let id = unsafe { string(id, "nom de la fenêtre") }?;
        let desc = unsafe { window_desc(&d) }?;
        app.app = std::mem::take(&mut app.app).window_group(id, desc, window_view(setup, body, user));
        Ok(0)
    })
}

/// Skips a rule of the Veka Guidelines (`"VG-SPACING-01"`, UTF-8, copied) in Veka Design Check, which
/// runs in debug builds of Veka and prints its warnings in the console. Returns 0, or -1 on error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_app_design_allow(app: *mut VekaApp, rule: *const c_char) -> i32 {
    guard(-1, || {
        if app.is_null() {
            return Err("veka_app_design_allow : application NULL".into());
        }
        // SAFETY: the API's contract.
        let (app, rule) = unsafe { (&mut *app, string(rule, "veka_app_design_allow")?) };
        app.app = std::mem::take(&mut app.app).design_allow([rule]);
        Ok(0)
    })
}

/// Declares the settings window of the app, as SwiftUI's `Settings` scene: the « Settings… » command
/// (Command or Ctrl + comma) opens it, and `veka_open_window("settings")` too. Returns 0, or -1 on error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_app_settings(
    app: *mut VekaApp,
    setup: VekaSetupFn,
    body: VekaBodyFn,
    user: *mut c_void,
) -> i32 {
    guard(-1, || {
        if app.is_null() {
            return Err("veka_app_settings : application NULL".into());
        }
        if body.is_none() {
            return Err("veka_app_settings : body NULL".into());
        }
        // SAFETY: the API's contract.
        let app = unsafe { &mut *app };
        app.app = std::mem::take(&mut app.app).settings(window_view(setup, body, user));
        Ok(0)
    })
}

/// Where a window stands among the windows of every app.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaWindowLevel {
    /// Among the other windows: the one used last is in front.
    Normal,
    /// In front of the ordinary windows of every app: a dock, a bar, a palette.
    Floating,
    /// Behind the windows of every app, over the desktop.
    Desktop,
}

/// What makes a window a dock or a bar, next to its [`VekaWindowDesc`].
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaShellWindow {
    pub level: VekaWindowLevel,
    /// `false`: a click works in the window without taking the keyboard from the app in use.
    pub activates: bool,
    /// `false`: not in the taskbar nor in Alt+Tab.
    pub in_task_switcher: bool,
    /// `false`: it opens hidden, until `veka_show_window`.
    pub visible: bool,
    /// `true`: the content's top-left corner goes to `x`, `y`, in points from the main screen's.
    pub has_position: bool,
    pub x: f32,
    pub y: f32,
}

/// An ordinary window: `VEKA_WINDOW_LEVEL_NORMAL`, takes the keyboard, in the task switcher, visible, where
/// the system puts it.
#[unsafe(no_mangle)]
pub extern "C" fn veka_shell_window_default() -> VekaShellWindow {
    VekaShellWindow {
        level: VekaWindowLevel::Normal,
        activates: true,
        in_task_switcher: true,
        visible: true,
        has_position: false,
        x: 0.0,
        y: 0.0,
    }
}

/// Adds a window opened at launch, as `veka_app_add_window_ex`, with a name and the settings of a dock or a
/// bar. `veka_set_window_frame`, `veka_hide_window`, `veka_show_window` and `veka_open_window` know it by
/// `id`. Returns 0, or -1 on error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_app_add_shell_window(
    app: *mut VekaApp,
    id: *const c_char,
    desc: *const VekaWindowDesc,
    shell: *const VekaShellWindow,
    setup: VekaSetupFn,
    body: VekaBodyFn,
    user: *mut c_void,
) -> i32 {
    guard(-1, || {
        if app.is_null() || desc.is_null() || shell.is_null() {
            return Err("application ou réglages NULL".into());
        }
        if body.is_none() {
            return Err("veka_app_add_shell_window : body NULL".into());
        }
        // SAFETY : contrat de l'API.
        let id = unsafe { string(id, "nom de la fenêtre") }?;
        // SAFETY : contrat de l'API.
        let (app, d, s) = unsafe { (&mut *app, *desc, *shell) };
        let mut desc = unsafe { window_desc(&d) }?
            .id(id)
            .level(match s.level {
                VekaWindowLevel::Normal => WindowLevel::Normal,
                VekaWindowLevel::Floating => WindowLevel::Floating,
                VekaWindowLevel::Desktop => WindowLevel::Desktop,
            })
            .activates(s.activates)
            .in_task_switcher(s.in_task_switcher)
            .visible(s.visible);
        if s.has_position {
            desc = desc.position(veka_ui::Point::new(s.x, s.y));
        }
        app.app = std::mem::take(&mut app.app).window_with(desc, window_view(setup, body, user));
        Ok(0)
    })
}

/// Shows the window named `id` again after `veka_hide_window`, or opens it. Call it in an action. Returns 0,
/// or -1 on error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_show_window(id: *const c_char) -> i32 {
    guard(-1, || {
        // SAFETY : contrat de l'API.
        let id = unsafe { string(id, "nom de la fenêtre") }?;
        veka_ui::window::show_window(id);
        Ok(0)
    })
}

/// Hides the window named `id` without closing it: its views keep their states. Call it in an action.
/// Returns 0, or -1 on error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_hide_window(id: *const c_char) -> i32 {
    guard(-1, || {
        // SAFETY : contrat de l'API.
        let id = unsafe { string(id, "nom de la fenêtre") }?;
        veka_ui::window::hide_window(id);
        Ok(0)
    })
}

/// Moves and sizes the content of the open window named `id`, in points from the main screen's top-left
/// corner. Call it in an action. Returns 0, or -1 on error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_set_window_frame(
    id: *const c_char,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
) -> i32 {
    guard(-1, || {
        // SAFETY : contrat de l'API.
        let id = unsafe { string(id, "nom de la fenêtre") }?;
        veka_ui::window::set_window_frame(id, veka_ui::Rect::new(x, y, width, height));
        Ok(0)
    })
}

/// Ouvre la fenêtre déclarée sous le nom `id` (`veka_app_window_group`, ou `window` d'un `.vk`), ou
/// la passe devant si elle est déjà ouverte. À appeler dans une action. Renvoie 0, ou -1 en cas
/// d'erreur.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_open_window(id: *const c_char) -> i32 {
    guard(-1, || {
        // SAFETY : contrat de l'API.
        let id = unsafe { string(id, "nom de la fenêtre") }?;
        veka_ui::window::open_window(id);
        Ok(0)
    })
}

/// Ferme la fenêtre de la vue en cours (`dismissWindow()` de SwiftUI). À appeler dans une action.
#[unsafe(no_mangle)]
pub extern "C" fn veka_dismiss_window() {
    veka_ui::window::dismiss_window();
}

/// Ferme la fenêtre déclarée sous le nom `id`, si elle est ouverte. Renvoie 0, ou -1 en cas d'erreur.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_dismiss_window_id(id: *const c_char) -> i32 {
    guard(-1, || {
        // SAFETY : contrat de l'API.
        let id = unsafe { string(id, "nom de la fenêtre") }?;
        veka_ui::window::dismiss_window_id(id);
        Ok(0)
    })
}

/// Ouvre les fenêtres et bloque jusqu'à la fermeture de la dernière. Libère `app`.
/// Renvoie 0, ou 1 en cas d'erreur (voir `veka_last_error`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_app_run(app: *mut VekaApp) -> i32 {
    guard(1, || {
        if app.is_null() {
            return Err("application NULL".into());
        }
        // SAFETY : contrat de l'API ; l'application est consommée.
        let app = unsafe { Box::from_raw(app) };
        app.app.run().map(|()| 0).map_err(|e| e.to_string())
    })
}

/// Libère une application qui n'a pas été lancée.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_app_free(app: *mut VekaApp) {
    if !app.is_null() {
        // SAFETY : contrat de l'API.
        drop(unsafe { Box::from_raw(app) });
    }
}

/// Whether the app shows in the Dock (macOS).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaActivationPolicy {
    /// An ordinary app, in the Dock and the app switcher.
    Regular = 0,
    /// An app of the menu bar: no icon in the Dock, no menu bar of its own. Its windows still open.
    Accessory = 1,
}

/// Sets whether the app shows in the Dock, as `NSApplication.ActivationPolicy`. No effect outside macOS.
/// Returns 0, or -1 on error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_app_activation_policy(app: *mut VekaApp, policy: VekaActivationPolicy) -> i32 {
    guard(-1, || {
        if app.is_null() {
            return Err("veka_app_activation_policy : application NULL".into());
        }
        // SAFETY: the API's contract.
        let app = unsafe { &mut *app };
        let policy = match policy {
            VekaActivationPolicy::Regular => veka_app::ActivationPolicy::Regular,
            VekaActivationPolicy::Accessory => veka_app::ActivationPolicy::Accessory,
        };
        app.app = std::mem::take(&mut app.app).activation_policy(policy);
        Ok(0)
    })
}

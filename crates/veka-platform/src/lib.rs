//! # Veka Platform
//!
//! Les traits de la couche Platform : fenêtres, entrées, horloge. Aucune implémentation ici, et
//! aucun appel au système : chaque OS a sa crate (`veka-platform-windows`, `veka-platform-macos`).
//!
//! Le principe : la plateforme possède la boucle d'événements ([`Platform::run`]) et appelle
//! l'application ([`PlatformApp::event`]) avec un contexte ([`PlatformContext`]) qui permet de
//! créer des fenêtres, lire l'heure et quitter. Toutes les tailles et positions sont en **points
//! logiques** (indépendants de l'écran) ; l'échelle (`scale`) donne le nombre de pixels par point.

pub use accesskit;
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
pub use veka_foundation::menu;
pub use veka_foundation::{
    Color, ColorScheme, DropOffer, DropOperation, DropOperations, Instant, Key, Modifiers, Notification,
    NotificationAction, NotificationResponse, Point, Rect, RegionKind, Screen, ScrollPhase, Size, Vector,
    WindowAction, WindowControl, WindowInfo, WindowLevel, WindowRegion,
};

/// L'apparence choisie dans les réglages du système.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Appearance {
    /// Mode clair ou sombre des applications.
    pub scheme: ColorScheme,
    /// Couleur d'accent, si le système en a une.
    pub accent: Option<Color>,
    /// « Réduire les animations » (macOS : Accessibilité > Affichage ; Windows : Accessibilité >
    /// Effets visuels > Effets d'animation désactivés).
    pub reduce_motion: bool,
    /// « Réduire la transparence » (macOS : Accessibilité > Affichage ; Windows : Personnalisation >
    /// Couleurs > Effets de transparence désactivés).
    pub reduce_transparency: bool,
    /// « Augmenter le contraste » (macOS : Accessibilité > Affichage ; Windows : un thème à contraste élevé).
    pub increase_contrast: bool,
    /// « Différencier sans couleur » (macOS : Accessibilité > Affichage ; Windows n'en a pas).
    pub differentiate_without_color: bool,
}

/// The language and formats the user chose in the settings of the system (macOS: Language & Region;
/// Windows: Time & language > Region).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LocaleInfo {
    /// BCP 47 (`"fr-FR"`).
    pub identifier: String,
    pub decimal_separator: String,
    pub group_separator: String,
    /// The 12 months, from January, and their short names.
    pub month_names: Vec<String>,
    pub month_short_names: Vec<String>,
    /// The 7 days, from Monday, and their short names.
    pub weekday_names: Vec<String>,
    pub weekday_short_names: Vec<String>,
    /// 0 (Monday) to 6 (Sunday).
    pub first_weekday: u8,
    /// Patterns of dates (`d`, `dd`, `M`, `MM`, `MMM`, `MMMM`, `y`, `yy`, `yyyy`, `EEE`, `EEEE`, text
    /// between `'`): numeric, abbreviated, long, complete.
    pub date_patterns: [String; 4],
    /// Patterns of times (`H`, `HH`, `h`, `hh`, `mm`, `ss`, `a`): without and with seconds.
    pub time_patterns: [String; 2],
    pub am: String,
    pub pm: String,
}

/// The icon of the app in the menu bar of macOS or the notification area of Windows, with its menu
/// (SwiftUI's `MenuBarExtra`).
#[derive(Debug, Clone, PartialEq)]
pub struct StatusItem {
    /// Shown when there is no icon (macOS), and as the tooltip.
    pub title: String,
    pub icon: Option<StatusIcon>,
    /// Its lines; a chosen one comes back as [`PlatformEvent::StatusItemCommand`].
    pub menu: menu::Menu,
}

/// The picture of a [`StatusItem`]: RGBA pixels, drawn in black with alpha. macOS uses it as a template
/// (it takes the color of the menu bar); Windows draws it in white or black after the theme.
#[derive(Debug, Clone, PartialEq)]
pub struct StatusIcon {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Whether the app shows in the Dock of macOS and its app switcher.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ActivationPolicy {
    /// In the Dock, with a menu bar: an ordinary app.
    #[default]
    Regular,
    /// Not in the Dock: an app of the menu bar (`menu_bar_extra`), whose windows still open in front.
    Accessory,
}

/// Erreur d'une plateforme.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlatformError {
    /// Cette plateforme ne sait pas encore faire ça (par exemple un `Chrome` pas encore construit).
    Unsupported(String),
    /// Échec d'un appel au système, avec son message.
    Os(String),
}

impl std::fmt::Display for PlatformError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PlatformError::Unsupported(m) => write!(f, "non pris en charge : {m}"),
            PlatformError::Os(m) => write!(f, "erreur du système : {m}"),
        }
    }
}

impl std::error::Error for PlatformError {}

pub type Result<T> = std::result::Result<T, PlatformError>;

/// Identifiant d'une fenêtre, unique pendant toute la vie de l'application.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WindowId(pub u64);

/// Décoration d'une fenêtre (voir `Docs/VEKA_ETAPE1.md` §8.4).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Chrome {
    /// Barre de titre et boutons du système.
    #[default]
    System,
    /// Barre masquée : macOS garde les « feux », Windows garde la bordure.
    Hidden,
    /// Aucune décoration du système : Veka dessine tout.
    Custom {
        /// Fond de fenêtre transparent.
        transparent: bool,
        /// Ombre portée demandée au système.
        shadow: bool,
        /// Rayon des coins demandé au système (en points).
        corner_radius: f32,
    },
}

impl Chrome {
    /// `Custom` opaque, avec ombre et coins arrondis.
    pub const fn custom() -> Self {
        Chrome::Custom {
            transparent: false,
            shadow: true,
            corner_radius: 8.0,
        }
    }

    /// `Custom` transparent : le bureau se voit là où Veka ne dessine rien.
    pub const fn transparent() -> Self {
        Chrome::Custom {
            transparent: true,
            shadow: false,
            corner_radius: 0.0,
        }
    }

    /// La fenêtre laisse voir ce qui est derrière elle.
    pub const fn is_transparent(&self) -> bool {
        matches!(
            self,
            Chrome::Custom {
                transparent: true,
                ..
            }
        )
    }
}

/// Matériau du système derrière le contenu de la fenêtre. Le bureau ne se voit qu'à travers lui : un
/// verre de Veka ne lit que ce que Veka dessine. Veka se dessine par-dessus, sur un fond transparent.
///
/// | Valeur | Windows 11 | macOS |
/// |---|---|---|
/// | `Mica` | Mica | fond de fenêtre (`underWindowBackground`) |
/// | `MicaAlt` | Mica Alt (onglets) | barre latérale (`sidebar`) |
/// | `Acrylic` | Acrylic (fenêtres passagères) | HUD (`hudWindow`) |
///
/// Sans effet sur Windows 10 (le fond reste celui de la fenêtre) et quand « Réduire la transparence »
/// est actif sur macOS (le système donne alors une teinte unie).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum SystemBackdrop {
    #[default]
    None,
    Mica,
    MicaAlt,
    Acrylic,
}

/// Ce qu'il faut pour créer une fenêtre.
#[derive(Debug, Clone, PartialEq)]
pub struct WindowDesc {
    /// The name `open_window`, `show_window`, `hide_window` and `set_window_frame` know it by. `None`: a
    /// window opened at launch has none, one of `App::window_group` has the name it was declared with.
    pub id: Option<String>,
    pub title: String,
    /// Taille du contenu, en points.
    pub size: Size,
    /// Taille minimale du contenu, en points.
    pub min_size: Option<Size>,
    pub resizable: bool,
    pub chrome: Chrome,
    /// Largeur des bords de redimensionnement, en points (fenêtres sans décoration du système).
    pub resize_margin: f32,
    /// Matériau du système derrière le contenu.
    pub backdrop: SystemBackdrop,
    /// Where the content's top-left corner goes on the screen, in points from the top-left of the main
    /// screen. `None`: where the system puts new windows.
    pub position: Option<Point>,
    /// A window this one belongs to: it stays in front of it (a floating panel of a view). Ignored where
    /// the platform does not know how.
    pub owner: Option<WindowId>,
    /// macOS, with a hidden title bar: the top-left corner of the close button, in points from the
    /// window's top-left corner; the other two follow. For a window that draws its own toolbar, taller
    /// than the title bar. `None`: where the system puts them. Ignored elsewhere.
    pub window_buttons: Option<Point>,
    /// The color of the window until its first frame, for an app that opens on an animation of its own
    /// color. `None`: the system's. With « reduce motion », the animation does not play: Veka ignores it.
    pub first_color: Option<Color>,
    /// Where it stands among the windows of every app.
    pub level: WindowLevel,
    /// `false`: a click works in the window without taking the keyboard from the app in use, and showing
    /// it does not either (a dock, a bar). Nothing can be typed in it.
    pub activates: bool,
    /// `false`: not in the taskbar nor in Alt+Tab (Windows), nor in Mission Control, the window cycle and
    /// the Window menu (macOS).
    pub in_task_switcher: bool,
    /// `false`: it opens hidden, until `show_window`.
    pub visible: bool,
    /// `true`: Veka captures the screen behind the window while it shows, and its glass, its Abstract Waves and
    /// its blurred materials bend it (a transparent window only). Off by default, because of what it costs:
    ///
    /// - macOS asks the user for the permission to record the screen, and asks again from time to time. Without
    ///   it, or before macOS 12.3, the window keeps what it has: give a panel that fills its window
    ///   a [`SystemBackdrop`] too.
    /// - Windows asks nothing, but the window is then missing from the screenshots and from a shared screen.
    /// - It uses the GPU each time something changes behind the window.
    ///
    /// An app that has the picture of the desktop gives it instead, with `.behind_window`, which wins.
    pub capture_behind: bool,
}

impl WindowDesc {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            id: None,
            title: title.into(),
            size: Size::new(480.0, 320.0),
            min_size: None,
            resizable: true,
            chrome: Chrome::System,
            resize_margin: 6.0,
            backdrop: SystemBackdrop::None,
            position: None,
            owner: None,
            window_buttons: None,
            first_color: None,
            level: WindowLevel::Normal,
            activates: true,
            in_task_switcher: true,
            visible: true,
            capture_behind: false,
        }
    }

    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.id = Some(id.into());
        self
    }

    pub fn level(mut self, level: WindowLevel) -> Self {
        self.level = level;
        self
    }

    pub fn activates(mut self, activates: bool) -> Self {
        self.activates = activates;
        self
    }

    pub fn in_task_switcher(mut self, shown: bool) -> Self {
        self.in_task_switcher = shown;
        self
    }

    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    /// See the field of the same name for what it costs.
    pub fn capture_behind(mut self, capture: bool) -> Self {
        self.capture_behind = capture;
        self
    }

    pub fn first_color(mut self, color: Color) -> Self {
        self.first_color = Some(color);
        self
    }

    pub fn window_buttons(mut self, at: Point) -> Self {
        self.window_buttons = Some(at);
        self
    }

    pub fn position(mut self, position: Point) -> Self {
        self.position = Some(position);
        self
    }

    pub fn owner(mut self, owner: WindowId) -> Self {
        self.owner = Some(owner);
        self
    }

    /// Le contenu se dessine sur un fond transparent (fenêtre transparente ou matériau du système).
    pub fn is_transparent(&self) -> bool {
        self.chrome.is_transparent() || self.backdrop != SystemBackdrop::None
    }

    pub fn backdrop(mut self, backdrop: SystemBackdrop) -> Self {
        self.backdrop = backdrop;
        self
    }

    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    pub fn min_size(mut self, size: Size) -> Self {
        self.min_size = Some(size);
        self
    }

    pub fn resizable(mut self, resizable: bool) -> Self {
        self.resizable = resizable;
        self
    }

    pub fn chrome(mut self, chrome: Chrome) -> Self {
        self.chrome = chrome;
        self
    }

    pub fn resize_margin(mut self, margin: f32) -> Self {
        self.resize_margin = margin;
        self
    }
}

/// Bouton de la souris.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MouseButton {
    Primary,
    Secondary,
    Middle,
    Other(u16),
}

/// Un événement d'IME (étape 9).
#[derive(Debug, Clone, PartialEq)]
pub enum Ime {
    /// Le texte en cours de composition, souligné dans le champ (vide : la composition est annulée).
    /// `cursor` : la sélection dans ce texte, en octets.
    Preedit {
        text: String,
        cursor: Option<(usize, usize)>,
    },
    /// Le texte choisi, qui remplace la composition.
    Commit(String),
}

/// What goes between apps in a drag and drop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DragData {
    /// A text.
    Text(String),
    /// A file, by its path.
    File(std::path::PathBuf),
}

/// Événement envoyé par la plateforme à l'application.
#[derive(Debug, Clone, PartialEq)]
pub enum PlatformEvent {
    /// La boucle démarre : c'est le moment de créer les fenêtres.
    Resumed,
    /// Le système demande d'ouvrir ces fichiers (double-clic sur un document associé à l'app). macOS
    /// les envoie ainsi, au lancement comme pendant que l'app tourne ; Windows les passe en arguments.
    /// A link of the app's own scheme (`veka://…`) comes the same way, as it is.
    OpenFiles {
        paths: Vec<std::path::PathBuf>,
    },
    /// Nouvelle taille du contenu. `size` en points ; `width` et `height` en pixels.
    WindowResized {
        window: WindowId,
        size: Size,
        width: u32,
        height: u32,
    },
    /// Nouvelle échelle (la fenêtre a changé d'écran, ou l'utilisateur a changé le zoom).
    ScaleChanged {
        window: WindowId,
        scale: f32,
    },
    /// L'utilisateur veut fermer la fenêtre. Rien ne se passe tant que l'app ne la ferme pas.
    CloseRequested {
        window: WindowId,
    },
    /// Agrandie, plein écran, active : voir [`WindowInfo`].
    WindowStateChanged {
        window: WindowId,
        info: WindowInfo,
    },
    /// The window moved: `position` is its content's top-left corner on the screen, in points (see
    /// [`WindowDesc::position`]).
    WindowMoved {
        window: WindowId,
        position: Point,
    },
    /// La fenêtre a été détruite.
    WindowClosed {
        window: WindowId,
    },
    /// Il faut dessiner la fenêtre.
    RedrawRequested {
        window: WindowId,
    },
    PointerMoved {
        window: WindowId,
        position: Point,
    },
    PointerButton {
        window: WindowId,
        position: Point,
        button: MouseButton,
        pressed: bool,
        /// Les touches de modification tenues au moment du clic (Maj + clic, ⌘ + clic).
        modifiers: Modifiers,
    },
    /// Le pointeur a quitté la fenêtre.
    PointerLeft {
        window: WindowId,
    },
    /// La molette ou le pavé tactile (étape 10). `delta` : de combien faire défiler, en points (`y` positif
    /// vers le bas du contenu, `x` positif vers la droite), sens « naturel » du système déjà appliqué.
    Scroll {
        window: WindowId,
        position: Point,
        delta: Vector,
        phase: ScrollPhase,
    },
    /// A pinch on the trackpad (macOS), or ⌃ + wheel (Windows: a precision touchpad's pinch comes so).
    /// `delta`: the change of scale (0.1: 10 % bigger).
    Magnify {
        window: WindowId,
        position: Point,
        delta: f32,
        phase: ScrollPhase,
    },
    /// A drag from another app came over the window, or moved on it. The app says whether it takes it
    /// there, and what a drop would do, with [`PlatformContext::set_drop_operation`].
    DragOver {
        window: WindowId,
        position: Point,
        items: Vec<DragData>,
        offer: DropOffer,
    },
    /// The drag from another app left the window, or was cancelled.
    DragLeft {
        window: WindowId,
    },
    /// The drag from another app was dropped at `position`.
    Dropped {
        window: WindowId,
        position: Point,
        items: Vec<DragData>,
        offer: DropOffer,
    },
    /// The drag that [`PlatformWindow::start_drag`] carried out of the window is over: what the drop did, or
    /// `None` when it was cancelled or refused.
    DragEnded {
        window: WindowId,
        operation: Option<DropOperation>,
    },
    /// The modifier keys held changed (Shift, Ctrl, Alt or ⌥, ⌘), even during a press or a drag.
    ModifiersChanged {
        window: WindowId,
        modifiers: Modifiers,
    },
    /// Une touche appuyée ou relâchée (étape 9). `repeat` : répétition d'une touche tenue.
    Key {
        window: WindowId,
        key: Key,
        modifiers: Modifiers,
        pressed: bool,
        repeat: bool,
    },
    /// Un caractère tapé, après les touches mortes (`^` puis `e` donne `ê`). Jamais un caractère de
    /// contrôle : Entrée, Tab, Retour arrière… arrivent seulement en [`Key`](PlatformEvent::Key).
    Char {
        window: WindowId,
        ch: char,
    },
    /// La composition d'un IME (japonais, chinois, coréen…) : le texte en cours, puis le texte choisi.
    Ime {
        window: WindowId,
        ime: Ime,
    },
    /// L'utilisateur a changé le mode clair / sombre ou la couleur d'accent du système.
    AppearanceChanged {
        appearance: Appearance,
    },
    /// A screen was plugged in, unplugged, moved or resized, or the area the system leaves free changed:
    /// all the screens, as [`PlatformContext::screens`].
    ScreensChanged {
        screens: Vec<Screen>,
    },
    /// The mouse was pressed in a window of another app, or on the desktop: see
    /// [`PlatformContext::watch_presses`].
    PressedElsewhere,
    /// Un autre fil a appelé le [`Waker`] de la boucle (fichier relu, travail fini…).
    Wake,
    /// A line of the menu bar given by [`PlatformContext::set_menu_bar`] was chosen: its `id`.
    MenuCommand {
        id: u32,
    },
    /// A line of the menu of the [`StatusItem`] was chosen: its `id`.
    StatusItemCommand {
        id: u32,
    },
    /// The answer to [`PlatformContext::request_notification_authorization`].
    NotificationAuthorization {
        granted: bool,
    },
    /// The user clicked a notification of the app, or one of its buttons.
    NotificationResponse {
        response: NotificationResponse,
    },
    /// A screen reader (VoiceOver, Narrator) asks something of a view of the window: click it, focus it,
    /// increase it… (see [`PlatformWindow::update_accessibility`]).
    AccessibilityAction {
        window: WindowId,
        request: accesskit::ActionRequest,
    },
}

/// Réveille la boucle depuis n'importe quel fil : elle reçoit un [`PlatformEvent::Wake`].
/// Plusieurs appels rapprochés peuvent ne donner qu'un événement.
pub type Waker = std::sync::Arc<dyn Fn() + Send + Sync>;

/// Une fenêtre ouverte. Ses poignées `raw-window-handle` servent au renderer.
pub trait PlatformWindow: HasWindowHandle + HasDisplayHandle {
    fn id(&self) -> WindowId;
    /// Taille du contenu, en points.
    fn size(&self) -> Size;
    /// Taille du contenu, en pixels.
    fn pixel_size(&self) -> (u32, u32);
    /// Pixels par point (1.0 à 100 %, 1.5 à 150 %, 2.0 sur un écran Retina).
    fn scale(&self) -> f32;
    fn set_title(&self, title: &str);
    /// The window shows a document: `edited` (the dot in the close button on macOS) and its file (the
    /// icon in the title bar on macOS). Windows shows nothing more: the app marks the title itself.
    fn set_document(&self, edited: bool, path: Option<&std::path::Path>) {
        let _ = (edited, path);
    }
    /// Demande un `RedrawRequested` (regroupé avec les autres demandes).
    fn request_redraw(&self);
    /// Une fonction qui demande un redessin, à garder ailleurs (par exemple dans une `Surface`).
    /// Elle doit être appelée sur le fil de la boucle.
    fn redraw_requester(&self) -> Box<dyn Fn() + 'static>;
    /// Les zones de la fenêtre pour le système (déplacement, boutons). Voir [`WindowRegion`].
    fn set_regions(&self, regions: &[WindowRegion]);
    /// Le mode clair ou sombre de la fenêtre elle-même (barre de titre du système) ; `None` : celui du
    /// système.
    fn set_color_scheme(&self, scheme: Option<ColorScheme>) {
        let _ = scheme;
    }
    /// The first frames are on screen: the window goes back to the system's color, after
    /// [`WindowDesc::first_color`].
    fn end_first_color(&self) {}
    /// Fenêtre transparente : les zones où Veka dessine, en points. Ailleurs, les clics passent aux
    /// fenêtres de dessous. `None` : toute la fenêtre prend les clics.
    fn set_hit_area(&self, area: Option<&[Rect]>) {
        let _ = area;
    }
    /// La zone du texte en cours d'édition, en points, pour placer la fenêtre de l'IME juste dessous.
    /// `None` : rien ne reçoit de texte, l'IME peut être coupé.
    fn set_ime_area(&self, area: Option<Rect>) {
        let _ = area;
    }
    /// Starts a drag of `items` to other apps, from the press in progress in the window (the pointer left
    /// the window while dragging a view); a drop can do one of `operations`, and
    /// [`PlatformEvent::DragEnded`] tells which. Returns `false` when the platform does not know how.
    fn start_drag(&self, items: Vec<DragData>, operations: DropOperations) -> bool {
        let _ = (items, operations);
        false
    }
    /// Where the content's top-left corner is on the screen, in points (see [`WindowDesc::position`]);
    /// `None` where the platform does not know.
    fn position(&self) -> Option<Point> {
        None
    }
    /// The id of the [`Screen`] the window is on; `None` where the platform does not know.
    fn screen(&self) -> Option<String> {
        None
    }
    /// Moves and sizes the content to `frame`, in points on the screen (see [`WindowDesc::position`]).
    fn set_frame(&self, frame: Rect) {
        let _ = frame;
    }
    /// As [`PlatformWindow::set_frame`], with `frame` in the coordinates of the screen of this id (see
    /// [`Screen`]). On a screen that is gone, as `set_frame`.
    fn set_frame_on(&self, screen: &str, frame: Rect) {
        let _ = screen;
        self.set_frame(frame);
    }
    /// Shows the window, in front of those of its level (and gives it the keyboard, unless it was made
    /// with [`WindowDesc::activates`] off), or hides it without closing it.
    fn set_visible(&self, visible: bool) {
        let _ = visible;
    }
    fn is_visible(&self) -> bool {
        true
    }
    /// L'état actuel (agrandie, plein écran, active).
    fn info(&self) -> WindowInfo;
    /// Gives the window's tree to the screen reader, if one is listening: `tree` is called only then (it
    /// gives the whole tree: [`Surface::accessibility_update`] in Veka). Call it after each frame.
    ///
    /// [`Surface::accessibility_update`]: https://docs.rs/veka-ui
    fn update_accessibility(&self, _tree: &mut dyn FnMut() -> accesskit::TreeUpdate) {}
    /// Agit sur la fenêtre. Une action que la plateforme ne sait pas encore faire est ignorée.
    fn perform(&self, action: WindowAction);
}

/// Ce que l'application peut demander à la plateforme pendant un événement.
pub trait PlatformContext {
    fn create_window(&mut self, desc: WindowDesc) -> Result<WindowId>;
    /// La fenêtre `id`. Panique si elle n'existe pas (ou plus).
    fn window(&self, id: WindowId) -> &dyn PlatformWindow;
    fn close_window(&mut self, id: WindowId);
    /// The screens of the computer, the main one first. Empty where the platform does not know.
    fn screens(&self) -> Vec<Screen> {
        Vec::new()
    }
    /// Horloge monotone de la plateforme.
    fn now(&self) -> Instant;
    /// Quitte la boucle après l'événement en cours.
    fn exit(&mut self);
    /// Mode clair / sombre et couleur d'accent du système.
    fn appearance(&self) -> Appearance {
        Appearance::default()
    }
    /// The language and formats of the system, when the platform reads them.
    fn locale(&self) -> Option<LocaleInfo> {
        None
    }
    /// During a [`PlatformEvent::DragOver`] or [`PlatformEvent::Dropped`]: what the drop does there, one of
    /// those [allowed](DropOffer::allowed) (the system shows its cursor). `None`: no view takes the drag.
    fn set_drop_operation(&mut self, operation: Option<DropOperation>) {
        let _ = operation;
    }
    /// De quoi réveiller la boucle depuis un autre fil, si la plateforme le sait.
    fn waker(&self) -> Option<Waker> {
        None
    }
    /// Whether the app wants to know that the mouse is pressed out of its windows
    /// ([`PlatformEvent::PressedElsewhere`]): to close a menu of a window that never has the keyboard.
    fn watch_presses(&mut self, watch: bool) {
        let _ = watch;
    }
    /// Puts `event` after the ones waiting, as if the system had sent it: the whole chain of the app sees it.
    /// Used by the test driver of development builds (`cargo xtask drive`).
    fn post_event(&mut self, event: PlatformEvent) {
        let _ = event;
    }
    /// Whether the system has a menu bar of its own for the app (macOS): the app gives it its menus with
    /// [`PlatformContext::set_menu_bar`]. Elsewhere, the app draws them (`MenuBar`).
    fn has_menu_bar(&self) -> bool {
        false
    }
    /// The menu bar of the system, now. A chosen line comes back as [`PlatformEvent::MenuCommand`]; the
    /// lines of a [`menu::StandardCommand`] the system knows (Hide, Quit, Minimize…) it runs itself.
    fn set_menu_bar(&mut self, bar: &menu::MenuBar) {
        let _ = bar;
    }
    /// The icon of the app in the menu bar (macOS) or the notification area (Windows), now; `None`
    /// removes it.
    fn set_status_item(&mut self, item: Option<&StatusItem>) {
        let _ = item;
    }
    /// Asks the user whether the app `app_id` may post notifications; the answer comes back as
    /// [`PlatformEvent::NotificationAuthorization`]. False when this platform cannot post them (an app not
    /// packaged, for example): nothing comes back.
    fn request_notification_authorization(&mut self, app_id: &str) -> bool {
        let _ = app_id;
        false
    }
    /// Shows `notification` of the app `app_id`; a click comes back as
    /// [`PlatformEvent::NotificationResponse`]. False when this platform cannot post it.
    fn post_notification(&mut self, app_id: &str, notification: &Notification) -> bool {
        let _ = (app_id, notification);
        false
    }
    /// Whether the app shows in the Dock (macOS). Elsewhere, nothing to do: a Windows app without a window
    /// has no button in the taskbar.
    fn set_activation_policy(&mut self, policy: ActivationPolicy) {
        let _ = policy;
    }
    /// The name of the app, as the system shows it (`None`: not known).
    fn app_name(&self) -> Option<String> {
        None
    }
}

/// L'application, vue par la plateforme.
pub trait PlatformApp {
    fn event(&mut self, ctx: &mut dyn PlatformContext, event: PlatformEvent);
}

/// Une plateforme : elle possède la boucle d'événements.
pub trait Platform {
    /// Lance la boucle et ne rend la main qu'à la fin de l'application.
    fn run(self, app: Box<dyn PlatformApp>) -> Result<()>;
}

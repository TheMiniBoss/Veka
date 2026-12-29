//! L'environnement : valeurs héritées par les enfants (police, couleurs…).

use std::sync::Arc;

use veka_colora::{ColorAdjust, ColorMatrix, Hierarchy, Paint, Palette, Theme, Token};
use veka_foundation::{Color, ColorScheme, WindowInfo};
use veka_text::{TextStyle, Weight};

/// Un thème partagé par un sous-arbre. Deux `ThemeRef` sont égaux s'ils désignent le même thème.
#[derive(Clone, Debug)]
pub struct ThemeRef(pub Arc<Theme>);

impl PartialEq for ThemeRef {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// Styles de texte sémantiques.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Font {
    LargeTitle,
    Title,
    Title2,
    Title3,
    Headline,
    Body,
    Callout,
    Subheadline,
    Footnote,
    Caption,
    Caption2,
    /// Taille et graisse libres.
    System {
        size: f32,
        weight: Weight,
    },
    /// A font of the app (`register_font`), by its family: `Font::custom("Inter", 15.0)`. It follows the
    /// size of the text (`dynamic_type_size`), as SwiftUI's `Font.custom(_:size:)`.
    Custom {
        family: &'static str,
        size: f32,
        weight: Weight,
    },
}

/// How much color and life an app shows (`.vibrance(…)`, Veka Guidelines « Color and life »).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Vibrance {
    /// Dense tools (editors, tables): no ambient background, softer matter, color on interaction.
    Calm,
    /// The default: a light ambient background, color for the main action and the selection.
    #[default]
    Balanced,
    /// Welcome screens, onboarding, games: a stronger ambient background, interactive matter colored at rest.
    Vivid,
}

impl Vibrance {
    pub const NAMES: [&'static str; 3] = ["calm", "balanced", "vivid"];

    pub fn from_name(name: &str) -> Option<Vibrance> {
        Some(match name {
            "calm" => Vibrance::Calm,
            "balanced" => Vibrance::Balanced,
            "vivid" => Vibrance::Vivid,
            _ => return None,
        })
    }
}

/// The size of text the person chose, as SwiftUI's `DynamicTypeSize`: the text styles (`.body`,
/// `.title`…) and custom fonts grow or shrink with it; margins and `Font::System` sizes do not.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DynamicTypeSize {
    XSmall,
    Small,
    Medium,
    #[default]
    Large,
    XLarge,
    XxLarge,
    XxxLarge,
    Accessibility1,
    Accessibility2,
    Accessibility3,
    Accessibility4,
    Accessibility5,
}

impl DynamicTypeSize {
    /// All of them, from the smallest.
    pub const ALL: [DynamicTypeSize; 12] = [
        DynamicTypeSize::XSmall,
        DynamicTypeSize::Small,
        DynamicTypeSize::Medium,
        DynamicTypeSize::Large,
        DynamicTypeSize::XLarge,
        DynamicTypeSize::XxLarge,
        DynamicTypeSize::XxxLarge,
        DynamicTypeSize::Accessibility1,
        DynamicTypeSize::Accessibility2,
        DynamicTypeSize::Accessibility3,
        DynamicTypeSize::Accessibility4,
        DynamicTypeSize::Accessibility5,
    ];

    /// The size of `.body` at this setting (17 at `.large`, as on Apple's systems).
    pub fn body_size(self) -> f32 {
        match self {
            DynamicTypeSize::XSmall => 14.0,
            DynamicTypeSize::Small => 15.0,
            DynamicTypeSize::Medium => 16.0,
            DynamicTypeSize::Large => 17.0,
            DynamicTypeSize::XLarge => 19.0,
            DynamicTypeSize::XxLarge => 21.0,
            DynamicTypeSize::XxxLarge => 23.0,
            DynamicTypeSize::Accessibility1 => 28.0,
            DynamicTypeSize::Accessibility2 => 33.0,
            DynamicTypeSize::Accessibility3 => 40.0,
            DynamicTypeSize::Accessibility4 => 47.0,
            DynamicTypeSize::Accessibility5 => 53.0,
        }
    }

    /// How much the text styles grow, from `.large`.
    pub fn scale(self) -> f32 {
        self.body_size() / 17.0
    }

    /// Its name in the schema and `.vk` (`"xSmall"`, `"large"`, `"accessibility3"`).
    pub fn name(self) -> &'static str {
        match self {
            DynamicTypeSize::XSmall => "xSmall",
            DynamicTypeSize::Small => "small",
            DynamicTypeSize::Medium => "medium",
            DynamicTypeSize::Large => "large",
            DynamicTypeSize::XLarge => "xLarge",
            DynamicTypeSize::XxLarge => "xxLarge",
            DynamicTypeSize::XxxLarge => "xxxLarge",
            DynamicTypeSize::Accessibility1 => "accessibility1",
            DynamicTypeSize::Accessibility2 => "accessibility2",
            DynamicTypeSize::Accessibility3 => "accessibility3",
            DynamicTypeSize::Accessibility4 => "accessibility4",
            DynamicTypeSize::Accessibility5 => "accessibility5",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|d| d.name() == name)
    }
}

impl Font {
    pub fn size(&self) -> f32 {
        match *self {
            Font::LargeTitle => 34.0,
            Font::Title => 28.0,
            Font::Title2 => 22.0,
            Font::Title3 => 20.0,
            Font::Headline | Font::Body => 17.0,
            Font::Callout => 16.0,
            Font::Subheadline => 15.0,
            Font::Footnote => 13.0,
            Font::Caption => 12.0,
            Font::Caption2 => 11.0,
            Font::System { size, .. } | Font::Custom { size, .. } => size,
        }
    }

    /// A font of the app by its family (`register_font`), regular weight.
    pub fn custom(family: &str, size: f32) -> Font {
        Font::Custom {
            family: crate::fonts::intern(family),
            size,
            weight: Weight::Regular,
        }
    }

    /// Its size with the text size chosen: everything but `Font::System` follows it.
    pub fn scaled_size(&self, d: DynamicTypeSize) -> f32 {
        match self {
            Font::System { size, .. } => *size,
            _ => self.size() * d.scale(),
        }
    }

    pub fn weight(&self) -> Weight {
        match *self {
            Font::Headline => Weight::SemiBold,
            Font::System { weight, .. } | Font::Custom { weight, .. } => weight,
            _ => Weight::Regular,
        }
    }

    /// Nom dans le schéma (`"title"`, `"body"`…).
    pub fn from_name(name: &str) -> Option<Font> {
        Some(match name {
            "largeTitle" => Font::LargeTitle,
            "title" => Font::Title,
            "title2" => Font::Title2,
            "title3" => Font::Title3,
            "headline" => Font::Headline,
            "body" => Font::Body,
            "callout" => Font::Callout,
            "subheadline" => Font::Subheadline,
            "footnote" => Font::Footnote,
            "caption" => Font::Caption,
            "caption2" => Font::Caption2,
            _ => return None,
        })
    }
}

/// Valeurs héritées.
#[derive(Clone, Debug, PartialEq)]
pub struct Environment {
    pub font: Font,
    /// `.dynamic_type_size`: the size of text.
    pub dynamic_type_size: DynamicTypeSize,
    /// `.vibrance`: how much color and life the subtree shows.
    pub vibrance: Vibrance,
    /// `.working(true)`: a task runs here; the Abstract Waves surfaces of the subtree flow and take color.
    pub working: bool,
    /// `.celebrate(value)`: the key of the value; when it changes, the surfaces of the subtree bloom once.
    pub celebration: Option<u64>,
    /// Graisse imposée (`.font_weight()`), sinon celle de la police.
    pub font_weight: Option<Weight>,
    /// Couleur du texte et des formes sans remplissage explicite.
    pub foreground: Paint,
    /// Couleur d'accent (boutons).
    pub accent: Paint,
    /// Fond de la fenêtre.
    pub background: Paint,
    /// Thème Colora du sous-arbre (`None` : valeurs de Veka).
    pub theme: Option<ThemeRef>,
    /// Mode clair ou sombre (donné par l'hôte, sinon clair ; `.color_scheme()` le force).
    pub color_scheme: ColorScheme,
    /// Réglages de couleur accumulés (luminosité, saturation…).
    pub color_matrix: ColorMatrix,
    /// Couleur d'accent de l'OS (`Token::SystemAccent`), donnée par l'hôte.
    pub system_accent: Option<Color>,
    /// L'état de la fenêtre (agrandie, active…), donné par l'hôte.
    pub window: WindowInfo,
    /// Le réglage « Réduire les animations » du système, donné par l'hôte.
    pub reduce_motion: bool,
    /// `.redacted(reason:)`: why the content below is hidden (as SwiftUI's `redactionReasons`).
    pub redaction_reasons: crate::views::RedactionReasons,
    /// `.privacy_sensitive()`: hidden when the reason is `.privacy`.
    pub privacy_sensitive: bool,
    /// `.ignore_reduce_motion()` : ce sous-arbre s'anime quand même.
    pub ignore_reduce_motion: bool,
    /// Le réglage « Réduire la transparence » du système, donné par l'hôte : les effets d'arrière-plan
    /// deviennent des teintes unies.
    pub reduce_transparency: bool,
    /// « Increase contrast » of the system (SwiftUI's `colorSchemeContrast == .increased`).
    pub increase_contrast: bool,
    /// The language and region (`.locale(…)`, otherwise the system's): translations, numbers, dates.
    pub locale: crate::Locale,
    /// Which way the views read: right to left for Arabic or Hebrew (`.layout_direction(…)`).
    pub layout_direction: crate::LayoutDirection,
    /// « Differentiate without color »: say a state with a shape or a word, not only a color.
    pub differentiate_without_color: bool,
    /// Qualité des effets d'arrière-plan (réglée sur l'app).
    pub backdrop_quality: BackdropQuality,
    /// `.control_style`: how the controls of the subtree are drawn (Abstract Waves by default, or the
    /// classic look).
    pub control_style: ControlStyle,
    /// `.button_style`: the style of the buttons of the subtree.
    pub button_style: crate::views::ButtonStyle,
    /// `.control_size`: the height, margins and text of the controls of the subtree.
    pub control_size: crate::views::ControlSize,
    /// Inside a `ControlGroup`: its buttons are parts of its frame.
    pub in_control_group: bool,
    /// On a panel of matter (a `GroupBox`, the sidebar of a `NavigationSplitView`): the lists inside paint
    /// no background of their own.
    pub on_panel: bool,
    /// `.control_group_style`.
    pub control_group_style: crate::views::ControlGroupStyle,
    /// `.role(ButtonRole::Destructive)`: the buttons of the subtree are red.
    pub destructive: bool,
    /// How many views with a toolbar are above (the outermost one draws the bar).
    pub toolbar_depth: u8,
    /// `.control_tuning`: how the controls of the subtree are adapted (Abstract Waves).
    pub control_tuning: crate::control_tuning::SharedTuning,
    /// Dans un `glass_group` : les verres donnent leur forme au groupe.
    pub in_glass_group: bool,
    /// Materials between this node and its group (`material_group`): 1, the member that gives its shape
    /// to the group; more, a material drawn over that member (a slider over a panel), on its own.
    pub material_depth: u8,
    /// `.on_submit` : l'action des champs de texte à l'appui sur Entrée.
    pub on_submit: Option<crate::Action>,
    /// `.on_cancel`: the action of the text fields on Escape (their draft is dropped first).
    pub on_cancel: Option<crate::Action>,
    /// The text settings (`italic`, `underline`, `line_limit`, `on_open_url`…).
    pub text: crate::views::TextEnv,
    /// `.on_cursor_change` : appelé quand le curseur d'un `TextEditor` bouge.
    pub on_cursor: Option<crate::views::CursorHandler>,
    /// `.on_option_click`: called by an Option (Alt) click in a text field.
    pub on_option_click: Option<crate::views::CursorHandler>,
    /// `.text_field_style(.plain)` : champs de texte sans cadre.
    pub text_field_plain: bool,
    /// `.read_only` : les champs de texte se lisent, se sélectionnent et se copient, sans se modifier.
    pub text_read_only: bool,
    /// `.window_undo`: the `TextEditor`s also take Undo and Redo of the window when the focus is elsewhere.
    pub window_undo: bool,
    /// `.undo_manager`: the history of this part of the window (otherwise, the window's).
    pub undo_manager: Option<crate::UndoManager>,
    /// Inside a [`WindowPreview`](crate::window::WindowPreview): the title bars, drag areas and window
    /// buttons of the subtree act on nothing (not on the window that shows the preview).
    pub window_preview: bool,
    /// `.code_highlighting` : le code des `Text` et `TextEditor` du sous-arbre est coloré.
    pub code_syntax: Option<crate::views::CodeSyntax>,
    pub code_warnings: std::rc::Rc<[std::ops::Range<usize>]>,
    /// `.spell_checking`: the text fields of the subtree underline the words the checker does not know.
    pub spell_checking: bool,
    /// The menu of `.spell_checking(true)`, told which word a right click was on.
    pub spell_menu: Option<crate::spell::SpellMenu>,
    /// `.scroll_indicators` : les barres des vues qui défilent.
    pub scroll_indicators: crate::views::ScrollIndicators,
    /// `.scroll_disabled` : les vues qui défilent ne bougent plus.
    pub scroll_disabled: bool,
    /// `.disabled(true)` somewhere above: no input.
    pub disabled: bool,
    /// `.on_editing_changed`: called with `true` when a text field of the subtree takes the focus, `false`
    /// when it loses it.
    pub on_editing_changed: Option<crate::views::EditingHandler>,
    /// `.interactive_dismiss_disabled`: the sheet or popover holding this view is not closed by Escape or
    /// a click beside it.
    pub interactive_dismiss_disabled: bool,
    /// `.text_selection`: the selection of the text fields, both ways.
    pub text_selection: Option<crate::views::SelectionBinding>,
    /// The styles rich text editors allow (`.attributed_text_formatting_definition`).
    pub formatting_definition: crate::views::TextFormattingDefinition,
    /// `.scroll_bounce` : les bords élastiques.
    pub scroll_bounce: crate::views::ScrollBounce,
    /// `.default_scroll_anchor`: where a scroll view starts, and the end it keeps to when its content grows.
    pub scroll_anchor: Option<veka_colora::UnitPoint>,
    /// `.scroll_target_behavior`: where a scroll view stops (a page, the edge of a view).
    pub scroll_target_behavior: Option<crate::views::ScrollTargetBehavior>,
    /// `.scroll_clip_disabled`: the scroll views draw their content past their edges.
    pub scroll_clip_disabled: bool,
    /// `.content_margins`: the space around the content of the scroll views, inside their edges.
    pub content_margins: veka_foundation::Insets,
    /// `.list_style` : l'apparence des listes.
    pub list_style: crate::views::ListStyle,
    /// `.alternating_row_backgrounds`: every other row of a list is shaded.
    pub list_alternating: bool,
    /// `.context_menu_on_release`: a right click opens the context menu on release, if the pointer stayed.
    pub context_on_release: bool,
    /// `.table_grid_lines`: lines between the cells of a `Table`.
    pub table_grid: crate::views::TableGridLines,
    /// `.on_table_column_resize`: told the sizes of a table's columns when the person resized one.
    pub on_table_column_resize: Option<crate::views::OnColumnResize>,
    /// `.on_delete` : l'action des listes à l'appui sur Suppr.
    pub on_delete: Option<crate::views::OnDelete>,
    /// `.on_move` : rows of the lists can be dragged to another place.
    pub on_move: Option<crate::views::OnMove>,
    /// `.drop_accepts`: the drop destinations inside look at a drag before taking it.
    pub drop_accepts: Option<crate::views::DropAccepts>,
    /// `.drop_hint`: the label of the drop destinations inside, next to the pointer.
    pub drop_hint: Option<crate::views::DropHintFn>,
    /// `.drop_operation`: what a drop does on the drop destinations inside.
    pub drop_operation: Option<crate::views::DropOperationFn>,
    /// `.drag_operations`: what a drop can do with the views dragged from inside.
    pub drag_operations: Option<veka_foundation::DropOperations>,
    /// `.on_drag_ended`: told what became of the views dragged from inside.
    pub drag_ended: Option<crate::views::DragEndedFn>,
    /// `.on_drop_move`: the drop destinations inside tell each move of a drag they take.
    pub drop_move: Option<crate::views::DropMoveFn>,
    /// `.symbol_variant(…)`: the variants added to the symbols of the subtree.
    pub symbol_variants: crate::views::SymbolVariants,
    /// `.symbol_rendering_mode(…)`: how the layers of symbols are colored.
    pub symbol_rendering_mode: crate::views::SymbolRenderingMode,
    /// `.symbol_color_rendering_mode(…)`: flat colors or a gradient.
    pub symbol_color_rendering_mode: crate::views::SymbolColorRenderingMode,
    /// `.symbol_variable_value_mode(…)`: how a variable value shows.
    pub symbol_variable_value_mode: crate::views::SymbolVariableValueMode,
    /// `.image_scale(…)`: the size of symbols next to their text.
    pub image_scale: crate::views::ImageScale,
    /// The second and third styles of `.foreground_style(a, b, c)` (palette symbols).
    pub foreground_palette: [Option<Paint>; 2],
    /// `.symbol_effect(…)`: the effects on the symbols of the subtree, outermost first.
    pub symbol_effects: Vec<crate::views::EffectSpec>,
    /// `.content_transition_symbol(…)`: how a symbol whose name changes replaces the old one.
    pub symbol_content_transition: Option<crate::views::ReplaceEffect>,
    /// The styles of the progress views, gauges, labels, forms and date pickers of the subtree.
    pub styles: crate::views::ControlStyles,
    /// In a `Form` of the `Columns` style: a labeled control (`Toggle`, `Picker`…) puts its label in the
    /// form's label column, to the left of its own rectangle. Only the form's rows see it.
    pub form_label_column: bool,
}

/// Qualité des effets qui lisent l'arrière-plan (flou, verre).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BackdropQuality {
    /// Aucun effet : une teinte unie à la place.
    Off,
    /// Un seul niveau de flou, sans mélange ni grain.
    Low,
    /// Tout.
    #[default]
    High,
}

impl BackdropQuality {
    pub const NAMES: [&'static str; 3] = ["off", "low", "high"];

    pub fn from_name(name: &str) -> Option<BackdropQuality> {
        Some(match name {
            "off" => BackdropQuality::Off,
            "low" => BackdropQuality::Low,
            "high" => BackdropQuality::High,
            _ => return None,
        })
    }
}

/// How the controls (buttons, toggles, sliders, steppers, pickers…) are drawn.
///
/// Abstract Waves is Veka's look, the default: the controls are made of its matter. `Classic` keeps the
/// look Veka had before, unchanged, for an app or a part of it (`.control_style(ControlStyle::Classic)`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ControlStyle {
    /// Controls made of Abstract Waves matter.
    #[default]
    AbstractWaves,
    /// The classic look: flat fills in the accent and control colors.
    Classic,
}

impl ControlStyle {
    pub const NAMES: [&'static str; 2] = ["abstractWaves", "classic"];

    pub fn from_name(name: &str) -> Option<ControlStyle> {
        Some(match name {
            "abstractWaves" => ControlStyle::AbstractWaves,
            "classic" => ControlStyle::Classic,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            ControlStyle::AbstractWaves => "abstractWaves",
            ControlStyle::Classic => "classic",
        }
    }
}

impl Default for Environment {
    fn default() -> Self {
        Self {
            font: Font::Body,
            dynamic_type_size: DynamicTypeSize::Large,
            vibrance: Vibrance::Balanced,
            working: false,
            celebration: None,
            font_weight: None,
            foreground: Token::Foreground.into(),
            accent: Token::ButtonAccent.into(),
            background: Token::Background.into(),
            theme: None,
            color_scheme: ColorScheme::Light,
            color_matrix: ColorMatrix::IDENTITY,
            system_accent: None,
            window: WindowInfo::default(),
            reduce_motion: false,
            redaction_reasons: crate::views::RedactionReasons::NONE,
            privacy_sensitive: false,
            ignore_reduce_motion: false,
            reduce_transparency: false,
            increase_contrast: false,
            locale: crate::Locale::current(),
            layout_direction: crate::Locale::current().layout_direction(),
            differentiate_without_color: false,
            backdrop_quality: BackdropQuality::High,
            control_style: ControlStyle::AbstractWaves,
            button_style: crate::views::ButtonStyle::Automatic,
            control_size: crate::views::ControlSize::Regular,
            in_control_group: false,
            on_panel: false,
            control_group_style: crate::views::ControlGroupStyle::Automatic,
            destructive: false,
            toolbar_depth: 0,
            control_tuning: Default::default(),
            in_glass_group: false,
            material_depth: 0,
            on_submit: None,
            on_cancel: None,
            text: Default::default(),
            on_cursor: None,
            on_option_click: None,
            text_field_plain: false,
            text_read_only: false,
            window_undo: false,
            undo_manager: None,
            window_preview: false,
            code_syntax: None,
            code_warnings: Default::default(),
            spell_checking: false,
            spell_menu: None,
            scroll_indicators: crate::views::ScrollIndicators::Automatic,
            scroll_disabled: false,
            disabled: false,
            on_editing_changed: None,
            text_selection: None,
            formatting_definition: Default::default(),
            interactive_dismiss_disabled: false,
            scroll_bounce: crate::views::ScrollBounce::Always,
            scroll_anchor: None,
            scroll_target_behavior: None,
            scroll_clip_disabled: false,
            content_margins: veka_foundation::Insets::all(0.0),
            list_style: crate::views::ListStyle::Plain,
            list_alternating: false,
            context_on_release: false,
            table_grid: crate::views::TableGridLines {
                vertical: false,
                horizontal: false,
            },
            on_table_column_resize: None,
            on_delete: None,
            on_move: None,
            drop_accepts: None,
            drop_hint: None,
            drop_move: None,
            drop_operation: None,
            drag_operations: None,
            drag_ended: None,
            symbol_variants: Default::default(),
            symbol_rendering_mode: Default::default(),
            symbol_color_rendering_mode: Default::default(),
            symbol_variable_value_mode: Default::default(),
            image_scale: Default::default(),
            foreground_palette: [None, None],
            symbol_effects: Vec::new(),
            symbol_content_transition: None,
            styles: crate::views::ControlStyles::default(),
            form_label_column: false,
        }
    }
}

impl Environment {
    /// The controls are drawn with Abstract Waves.
    pub fn waves_controls(&self) -> bool {
        self.control_style == ControlStyle::AbstractWaves
    }

    /// Vrai si les mouvements doivent être évités ici : layout et déplacements sans animation,
    /// transitions réduites à leur fondu.
    pub fn reduces_motion(&self) -> bool {
        self.reduce_motion && !self.ignore_reduce_motion
    }

    /// How much of their color the materials show here (0 to 1): less in a calm subtree, and much less
    /// while the window is not the active one, so the active window stands out.
    pub fn chroma_scale(&self) -> f32 {
        let vibrance = match self.vibrance {
            Vibrance::Calm => 0.65,
            Vibrance::Balanced | Vibrance::Vivid => 1.0,
        };
        if self.window.active {
            vibrance
        } else {
            0.25 * vibrance
        }
    }

    /// De quoi résoudre les jetons de ce sous-arbre.
    pub fn palette(&self) -> Palette<'_> {
        Palette {
            theme: self.theme.as_ref().map(|t| &*t.0),
            scheme: self.color_scheme,
            matrix: &self.color_matrix,
            system_accent: self.system_accent,
        }
    }

    /// La peinture sans jeton, réglages appliqués : à donner à la liste de dessin.
    pub fn resolve(&self, paint: &Paint) -> Paint {
        self.palette().resolve(paint)
    }

    /// La peinture sans jeton, **sans** les réglages de couleur (ce qu'Anima interpole : les réglages
    /// sont appliqués ensuite, au dessin).
    pub fn resolve_unadjusted(&self, paint: &Paint) -> Paint {
        Palette {
            matrix: &ColorMatrix::IDENTITY,
            ..self.palette()
        }
        .resolve(paint)
    }

    /// Couleur unie (moyenne d'un dégradé), résolue.
    pub fn color(&self, paint: &Paint) -> Color {
        self.palette().color(paint)
    }

    /// The color of `token` for a control in `state`, when the theme sets one for that state
    /// (`ButtonAccent.Hovered`…); `None`: the control shades its normal color itself.
    pub fn state_color(
        &self,
        token: &Token,
        state: veka_colora::ControlState,
    ) -> Option<veka_foundation::Color> {
        let p = self.palette();
        p.state_token(token, state)
            .map(|t| p.color(&Paint::Token(t, veka_colora::Hierarchy::Primary)))
    }

    /// The accent of a control's part (`TextFieldAccent`, `MenuAccent`…): the app's tint where it set one
    /// (`.tint`), the theme's color otherwise.
    pub fn accent_for(&self, token: Token) -> veka_foundation::Color {
        if self.accent == Paint::from(Token::ButtonAccent) {
            self.color(&token.into())
        } else {
            self.color(&self.accent)
        }
    }

    /// Whether the theme sets `token` itself.
    pub fn theme_sets(&self, token: &Token) -> bool {
        self.palette().sets(token)
    }

    /// The color of `token` in `state`: the theme's, or `shade(normal)`.
    pub fn color_in_state(
        &self,
        token: &Token,
        state: veka_colora::ControlState,
        shade: impl FnOnce(veka_foundation::Color) -> veka_foundation::Color,
    ) -> veka_foundation::Color {
        self.state_color(token, state)
            .unwrap_or_else(|| shade(self.color(&Paint::from(token.clone()))))
    }

    /// Valeur d'un jeton.
    pub fn token(&self, token: &Token) -> Paint {
        self.palette().token(token, Hierarchy::Primary)
    }

    /// Une couleur fixe, réglages de couleur appliqués.
    pub fn adjusted(&self, color: Color) -> Color {
        self.color_matrix.apply(color)
    }

    /// Mesure du thème (`CornerRadius.Card`…), ou `default`.
    pub fn metric(&self, name: &str, default: f32) -> f32 {
        self.palette().metric(name, default)
    }

    /// Ajoute un réglage de couleur : il s'applique avant ceux des parents (le plus intérieur d'abord).
    pub fn adjust(&mut self, adjust: ColorAdjust) {
        self.color_matrix = ColorMatrix::new(adjust).then(&self.color_matrix);
    }

    pub fn text_style(&self) -> TextStyle {
        TextStyle {
            family: match self.font {
                Font::Custom { family, .. } => Some(family.into()),
                _ => None,
            },
            size: self.font.scaled_size(self.dynamic_type_size),
            weight: self.font_weight.unwrap_or(self.font.weight()),
            color: self.color(&self.foreground),
            italic: self.text.italic,
            monospaced: self.text.monospaced,
            tracking: self.text.tracking,
            baseline_offset: self.text.baseline_offset,
            underline: self.text.underline,
            strikethrough: self.text.strikethrough,
        }
    }
}

/// The environment a view passes to its children, being edited by [`Primitive::update_env`]
/// (crate::primitive::Primitive): it reads the parent's, and copies it only when a view changes it (most
/// views change nothing, and a window rebuilds thousands of them per frame in an animation).
pub struct EnvironmentEdit<'a> {
    parent: &'a Environment,
    edited: Option<Environment>,
}

impl<'a> EnvironmentEdit<'a> {
    pub fn new(parent: &'a Environment) -> Self {
        Self { parent, edited: None }
    }

    /// The edited environment, if a view changed it.
    pub fn into_edited(self) -> Option<Environment> {
        self.edited
    }
}

impl std::ops::Deref for EnvironmentEdit<'_> {
    type Target = Environment;

    fn deref(&self) -> &Environment {
        self.edited.as_ref().unwrap_or(self.parent)
    }
}

impl std::ops::DerefMut for EnvironmentEdit<'_> {
    fn deref_mut(&mut self) -> &mut Environment {
        let parent = self.parent;
        self.edited.get_or_insert_with(|| parent.clone())
    }
}

#[cfg(test)]
mod edit_tests {
    use super::*;

    #[test]
    fn an_environment_is_copied_only_when_changed() {
        let parent = Environment::default();
        let read = EnvironmentEdit::new(&parent);
        assert_eq!(read.disabled, parent.disabled);
        assert!(read.into_edited().is_none());
        let mut write = EnvironmentEdit::new(&parent);
        write.disabled = true;
        assert!(write.disabled);
        assert!(write.into_edited().is_some_and(|e| e.disabled));
        assert!(!parent.disabled);
    }
}

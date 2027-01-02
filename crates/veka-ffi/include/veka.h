/*
 * veka.h : interface C de Veka.
 *
 * Fichier généré par `cargo xtask header` (cbindgen) : ne pas modifier à la main.
 * Règles : voir crates/veka-ffi/src/lib.rs (propriété des éléments, erreurs, fil).
 */

#ifndef VEKA_H
#define VEKA_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

// A trait of `veka_accessibility_add_traits` (combine them with `|`).
#define VEKA_TRAIT_BUTTON 1

#define VEKA_TRAIT_HEADER (1 << 1)

#define VEKA_TRAIT_SELECTED (1 << 2)

#define VEKA_TRAIT_LINK (1 << 3)

#define VEKA_TRAIT_IMAGE (1 << 4)

#define VEKA_TRAIT_STATIC_TEXT (1 << 5)

#define VEKA_TRAIT_TOGGLE (1 << 6)

#define VEKA_TRAIT_MODAL (1 << 7)

#define VEKA_TRAIT_SEARCH_FIELD (1 << 8)

#define VEKA_TRAIT_UPDATES_FREQUENTLY (1 << 9)

// The left mouse button, for `veka_spatial_tap_gesture_buttons`.
#define VEKA_BUTTON_PRIMARY 1

// The right mouse button.
#define VEKA_BUTTON_SECONDARY 2

// The middle mouse button.
#define VEKA_BUTTON_MIDDLE 4

#define VEKA_KEY_ENTER 1114112

#define VEKA_KEY_TAB 1114113

#define VEKA_KEY_ESCAPE 1114114

#define VEKA_KEY_BACKSPACE 1114115

#define VEKA_KEY_DELETE 1114116

#define VEKA_KEY_INSERT 1114117

#define VEKA_KEY_LEFT 1114118

#define VEKA_KEY_RIGHT 1114119

#define VEKA_KEY_UP 1114120

#define VEKA_KEY_DOWN 1114121

#define VEKA_KEY_HOME 1114122

#define VEKA_KEY_END 1114123

#define VEKA_KEY_PAGE_UP 1114124

#define VEKA_KEY_PAGE_DOWN 1114125

// F1 is `VEKA_KEY_F1`, F2 is `VEKA_KEY_F1 + 1`… up to F24.
#define VEKA_KEY_F1 1114368

// ⌘ or Windows key (`VEKA_MODIFIER_COMMAND` is ⌘ on macOS and Ctrl elsewhere).
#define VEKA_MODIFIER_META 8

// What Veka took of an event, or wants now.
#define VEKA_TAKEN_POINTER 1

#define VEKA_TAKEN_KEYBOARD 2

#define VEKA_TAKEN_TEXT 4

// What a `VekaCursorAtFn` returns for "no cursor of mine here": the one the views around ask for.
#define VEKA_CURSOR_DEFAULT UINT32_MAX

// Maj.
#define VEKA_MODIFIER_SHIFT 1

// Ctrl, sur toutes les plateformes.
#define VEKA_MODIFIER_CONTROL 2

// Alt (⌥ sur le Mac).
#define VEKA_MODIFIER_OPTION 4

// ⌘ sur le Mac, Ctrl ailleurs : un seul raccourci pour les deux.
#define VEKA_MODIFIER_COMMAND 16

// An `veka_overflow_priority` that keeps the item in the row, whatever the room.
#define VEKA_OVERFLOW_NEVER 1.0e30

// Défile verticalement.
#define VEKA_SCROLL_VERTICAL 1

// Défile horizontalement.
#define VEKA_SCROLL_HORIZONTAL 2

// What becomes of the views inside one made an element (`veka_accessibility_element`).
typedef enum VekaAccessibilityChildren {
  // They are not read: the element says only its own label.
  VEKA_ACCESSIBILITY_CHILDREN_IGNORE,
  // Their texts make the element's label.
  VEKA_ACCESSIBILITY_CHILDREN_COMBINE,
  // They stay elements of their own, inside this one.
  VEKA_ACCESSIBILITY_CHILDREN_CONTAIN,
} VekaAccessibilityChildren;

// What a button does in an alert or a dialog.
typedef enum VekaButtonRole {
  // An ordinary button (the first one is the default, Enter runs it).
  VEKA_BUTTON_ROLE_NONE,
  // Closes without doing anything; Escape runs it, and a confirmation dialog shows it last.
  VEKA_BUTTON_ROLE_CANCEL,
  // Deletes or loses something: drawn in red.
  VEKA_BUTTON_ROLE_DESTRUCTIVE,
  // The main action: prominent, the default button, last in a row of actions.
  VEKA_BUTTON_ROLE_PRIMARY,
} VekaButtonRole;

// La forme d'une animation.
typedef enum VekaCurve {
  VEKA_CURVE_LINEAR,
  VEKA_CURVE_EASE_IN,
  VEKA_CURVE_EASE_OUT,
  VEKA_CURVE_EASE_IN_OUT,
  VEKA_CURVE_CIRC_EASE_IN,
  VEKA_CURVE_CIRC_EASE_OUT,
  VEKA_CURVE_CIRC_EASE_IN_OUT,
  // Bézier cubique : `params` = x1, y1, x2, y2.
  VEKA_CURVE_BEZIER,
  // Ressort : `params` = masse, raideur, amortissement ; la durée est ignorée.
  VEKA_CURVE_SPRING,
} VekaCurve;

// Un bord.
typedef enum VekaEdge {
  VEKA_EDGE_LEADING,
  VEKA_EDGE_TRAILING,
  VEKA_EDGE_TOP,
  VEKA_EDGE_BOTTOM,
} VekaEdge;

// Décoration d'une fenêtre.
typedef enum VekaChrome {
  // Barre et boutons du système.
  VEKA_CHROME_SYSTEM,
  // Barre du système masquée (macOS garde ses feux).
  VEKA_CHROME_HIDDEN,
  // Aucune décoration du système : Veka dessine tout.
  VEKA_CHROME_CUSTOM,
} VekaChrome;

// Matériau du système derrière le contenu d'une fenêtre : Windows 11 (Mica, Mica Alt, Acrylic) et
// macOS (fond de fenêtre, barre latérale, HUD). Veka se dessine par-dessus, sur un fond transparent.
typedef enum VekaSystemBackdrop {
  VEKA_SYSTEM_BACKDROP_NONE,
  VEKA_SYSTEM_BACKDROP_MICA,
  VEKA_SYSTEM_BACKDROP_MICA_ALT,
  VEKA_SYSTEM_BACKDROP_ACRYLIC,
} VekaSystemBackdrop;

// Where a window stands among the windows of every app.
typedef enum VekaWindowLevel {
  // Among the other windows: the one used last is in front.
  VEKA_WINDOW_LEVEL_NORMAL,
  // In front of the ordinary windows of every app: a dock, a bar, a palette.
  VEKA_WINDOW_LEVEL_FLOATING,
  // Behind the windows of every app, over the desktop.
  VEKA_WINDOW_LEVEL_DESKTOP,
} VekaWindowLevel;

// Whether the app shows in the Dock (macOS).
typedef enum VekaActivationPolicy {
  // An ordinary app, in the Dock and the app switcher.
  VEKA_ACTIVATION_POLICY_REGULAR = 0,
  // An app of the menu bar: no icon in the Dock, no menu bar of its own. Its windows still open.
  VEKA_ACTIVATION_POLICY_ACCESSORY = 1,
} VekaActivationPolicy;

// Where a `veka_async_image_phases` is.
typedef enum VekaAsyncImagePhase {
  // Not loaded yet (or no address).
  VEKA_ASYNC_IMAGE_PHASE_EMPTY = 0,
  // Loaded: `image` holds it.
  VEKA_ASYNC_IMAGE_PHASE_SUCCESS = 1,
  // It could not be loaded: `error` says why.
  VEKA_ASYNC_IMAGE_PHASE_FAILURE = 2,
} VekaAsyncImagePhase;

// The ends of an open stroke.
typedef enum VekaLineCap {
  VEKA_LINE_CAP_BUTT,
  VEKA_LINE_CAP_ROUND,
  VEKA_LINE_CAP_SQUARE,
} VekaLineCap;

// The corners of a stroke.
typedef enum VekaLineJoin {
  VEKA_LINE_JOIN_MITER,
  VEKA_LINE_JOIN_ROUND,
  VEKA_LINE_JOIN_BEVEL,
} VekaLineJoin;

// Which points a fill covers.
typedef enum VekaFillRule {
  // Inside if the path winds around it (the default).
  VEKA_FILL_RULE_NON_ZERO,
  // Inside if a ray from it crosses the path an odd number of times: holes of any direction.
  VEKA_FILL_RULE_EVEN_ODD,
} VekaFillRule;

// How an image's pixels are sampled when it is drawn at another size.
typedef enum VekaFilter {
  // Smoothed (bilinear): the default.
  VEKA_FILTER_LINEAR,
  // Sharp pixels.
  VEKA_FILTER_NEAREST,
  // Smoothed when the image is drawn smaller than its pixels, sharp at 100 % or more.
  VEKA_FILTER_AUTO,
} VekaFilter;

// The shape of a mark.
typedef enum VekaMarkKind {
  VEKA_MARK_KIND_LINE = 0,
  VEKA_MARK_KIND_AREA = 1,
  VEKA_MARK_KIND_BAR = 2,
  VEKA_MARK_KIND_POINT = 3,
  // A cell at a pair of values.
  VEKA_MARK_KIND_RECTANGLE = 4,
  // A horizontal line at `y`.
  VEKA_MARK_KIND_RULE_Y = 5,
  // A vertical line at `x`.
  VEKA_MARK_KIND_RULE_X = 6,
  // A slice of a pie, `y` large.
  VEKA_MARK_KIND_SECTOR = 7,
} VekaMarkKind;

// Niveau d'un jeton : 100 %, 60 %, 30 % ou 18 % d'opacité.
typedef enum VekaHierarchy {
  VEKA_HIERARCHY_PRIMARY,
  VEKA_HIERARCHY_SECONDARY,
  VEKA_HIERARCHY_TERTIARY,
  VEKA_HIERARCHY_QUATERNARY,
} VekaHierarchy;

// Espace dans lequel un dégradé interpole (Oklab par défaut).
typedef enum VekaColorSpace {
  VEKA_COLOR_SPACE_OKLAB,
  VEKA_COLOR_SPACE_OK_LCH,
  VEKA_COLOR_SPACE_LINEAR,
  VEKA_COLOR_SPACE_SRGB,
} VekaColorSpace;

// Mode clair ou sombre.
typedef enum VekaColorScheme {
  VEKA_COLOR_SCHEME_LIGHT,
  VEKA_COLOR_SCHEME_DARK,
} VekaColorScheme;

// Where a `veka_command_group` goes, from its placement.
typedef enum VekaCommandGroupPosition {
  // Instead of the standard lines.
  VEKA_COMMAND_GROUP_POSITION_REPLACING,
  VEKA_COMMAND_GROUP_POSITION_BEFORE,
  VEKA_COMMAND_GROUP_POSITION_AFTER,
} VekaCommandGroupPosition;

// A group of the standard menus.
typedef enum VekaCommandGroupPlacement {
  VEKA_COMMAND_GROUP_PLACEMENT_APP_INFO,
  VEKA_COMMAND_GROUP_PLACEMENT_APP_SETTINGS,
  VEKA_COMMAND_GROUP_PLACEMENT_SYSTEM_SERVICES,
  VEKA_COMMAND_GROUP_PLACEMENT_APP_VISIBILITY,
  VEKA_COMMAND_GROUP_PLACEMENT_APP_TERMINATION,
  VEKA_COMMAND_GROUP_PLACEMENT_NEW_ITEM,
  VEKA_COMMAND_GROUP_PLACEMENT_SAVE_ITEM,
  VEKA_COMMAND_GROUP_PLACEMENT_IMPORT_EXPORT,
  VEKA_COMMAND_GROUP_PLACEMENT_PRINTING,
  VEKA_COMMAND_GROUP_PLACEMENT_UNDO,
  VEKA_COMMAND_GROUP_PLACEMENT_PASTEBOARD,
  VEKA_COMMAND_GROUP_PLACEMENT_TEXT_EDITING,
  VEKA_COMMAND_GROUP_PLACEMENT_TEXT_FORMATTING,
  VEKA_COMMAND_GROUP_PLACEMENT_TOOLBAR,
  VEKA_COMMAND_GROUP_PLACEMENT_SIDEBAR,
  VEKA_COMMAND_GROUP_PLACEMENT_WINDOW_SIZE,
  VEKA_COMMAND_GROUP_PLACEMENT_WINDOW_ARRANGEMENT,
  VEKA_COMMAND_GROUP_PLACEMENT_WINDOW_LIST,
  VEKA_COMMAND_GROUP_PLACEMENT_HELP,
} VekaCommandGroupPlacement;

// Le style d'un `veka_picker`.
typedef enum VekaPickerStyle {
  // Des segments côte à côte.
  VEKA_PICKER_STYLE_SEGMENTED,
  // Un bouton qui ouvre un menu.
  VEKA_PICKER_STYLE_MENU,
} VekaPickerStyle;

// What a drop does. Add them for a set (`VEKA_DROP_OPERATION_COPY | VEKA_DROP_OPERATION_MOVE`).
typedef enum VekaDropOperation {
  // Nothing: cancelled, refused, or no key held.
  VEKA_DROP_OPERATION_NONE = 0,
  // The item stays where it was.
  VEKA_DROP_OPERATION_COPY = 1,
  // The item leaves where it was.
  VEKA_DROP_OPERATION_MOVE = 2,
  // A reference to the item (a shortcut, an alias).
  VEKA_DROP_OPERATION_LINK = 4,
} VekaDropOperation;

// What a drag from another app did over the host's view (`veka_host_external_drag`).
typedef enum VekaExternalDragPhase {
  // Came over the view, or moved on it.
  VEKA_EXTERNAL_DRAG_PHASE_OVER,
  // Left the view, or was cancelled.
  VEKA_EXTERNAL_DRAG_PHASE_EXITED,
  // Dropped.
  VEKA_EXTERNAL_DRAG_PHASE_DROPPED,
} VekaExternalDragPhase;

// How a number field shows its number.
typedef enum VekaNumberStyle {
  // `12.5`.
  VEKA_NUMBER_STYLE_NUMBER,
  // `50%` for 0.5.
  VEKA_NUMBER_STYLE_PERCENT,
  // A whole number.
  VEKA_NUMBER_STYLE_INTEGER,
} VekaNumberStyle;

// The numbers typed in a color picker.
typedef enum VekaChannelRange {
  // 0 to 255 (hue in degrees, saturation and brightness in percent).
  VEKA_CHANNEL_RANGE_BYTE,
  // 0 to 1.
  VEKA_CHANNEL_RANGE_UNIT,
} VekaChannelRange;

// Forme découpée par un effet.
typedef enum VekaBackdropShape {
  VEKA_BACKDROP_SHAPE_RECTANGLE,
  // Coins arrondis de `corner_radius`.
  VEKA_BACKDROP_SHAPE_ROUNDED_RECTANGLE,
  VEKA_BACKDROP_SHAPE_CAPSULE,
  VEKA_BACKDROP_SHAPE_CIRCLE,
  VEKA_BACKDROP_SHAPE_ELLIPSE,
} VekaBackdropShape;

// Qualité des effets d'arrière-plan.
typedef enum VekaBackdropQuality {
  // Aucun effet : une teinte unie à la place.
  VEKA_BACKDROP_QUALITY_OFF,
  // Un seul niveau de flou, sans grain.
  VEKA_BACKDROP_QUALITY_LOW,
  VEKA_BACKDROP_QUALITY_HIGH,
} VekaBackdropQuality;

// Comment une vue se mélange avec ce qui est dessiné derrière elle (mêmes noms qu'en SwiftUI).
typedef enum VekaBlendMode {
  VEKA_BLEND_MODE_NORMAL,
  VEKA_BLEND_MODE_MULTIPLY,
  VEKA_BLEND_MODE_SCREEN,
  VEKA_BLEND_MODE_OVERLAY,
  VEKA_BLEND_MODE_DARKEN,
  VEKA_BLEND_MODE_LIGHTEN,
  VEKA_BLEND_MODE_COLOR_DODGE,
  VEKA_BLEND_MODE_COLOR_BURN,
  VEKA_BLEND_MODE_SOFT_LIGHT,
  VEKA_BLEND_MODE_HARD_LIGHT,
  VEKA_BLEND_MODE_DIFFERENCE,
  VEKA_BLEND_MODE_EXCLUSION,
  VEKA_BLEND_MODE_HUE,
  VEKA_BLEND_MODE_SATURATION,
  VEKA_BLEND_MODE_COLOR,
  VEKA_BLEND_MODE_LUMINOSITY,
  // Le groupe ne se dessine que là où le fond est déjà dessiné.
  VEKA_BLEND_MODE_SOURCE_ATOP,
  // Le groupe passe derrière ce qui est déjà dessiné.
  VEKA_BLEND_MODE_DESTINATION_OVER,
  // Le groupe efface le fond (perce un trou à sa forme).
  VEKA_BLEND_MODE_DESTINATION_OUT,
  VEKA_BLEND_MODE_PLUS_DARKER,
  VEKA_BLEND_MODE_PLUS_LIGHTER,
  // Ce qui est déjà dessiné ne reste que là où le groupe est opaque (un masque).
  VEKA_BLEND_MODE_DESTINATION_IN,
} VekaBlendMode;

// Type d'une [`VekaValue`].
typedef enum VekaValueKind {
  VEKA_VALUE_KIND_BOOL,
  VEKA_VALUE_KIND_INT,
  VEKA_VALUE_KIND_NUMBER,
  VEKA_VALUE_KIND_STRING,
  VEKA_VALUE_KIND_COLOR,
  // Une valeur d'énumération par son nom (`"title"`, `"leading"`…), dans `string`.
  VEKA_VALUE_KIND_ENUM,
  VEKA_VALUE_KIND_ACTION,
  // Une peinture (`VekaPaint*`, copiée : le C la garde).
  VEKA_VALUE_KIND_PAINT,
  // Un thème (`VekaTheme*`, partagé : le C le garde).
  VEKA_VALUE_KIND_THEME,
  // Une spec d'animation, par valeur.
  VEKA_VALUE_KIND_ANIMATION,
  // Une transition (`VekaTransition*`, copiée : le C la garde).
  VEKA_VALUE_KIND_TRANSITION,
  // An action that owns its `user` (`veka_action_owned`): consumed by the element it is given to.
  VEKA_VALUE_KIND_OWNED_ACTION,
  // A state read and changed by the view (`veka_state_value`), like `$name` in `.vk`.
  VEKA_VALUE_KIND_STATE,
} VekaValueKind;

// The type of a state (`veka_state_value`).
typedef enum VekaStateKind {
  VEKA_STATE_KIND_INT,
  VEKA_STATE_KIND_NUMBER,
  VEKA_STATE_KIND_BOOL,
  VEKA_STATE_KIND_COLOR,
  VEKA_STATE_KIND_STRING,
} VekaStateKind;

// Style de texte.
typedef enum VekaFont {
  VEKA_FONT_LARGE_TITLE,
  VEKA_FONT_TITLE,
  VEKA_FONT_TITLE2,
  VEKA_FONT_TITLE3,
  VEKA_FONT_HEADLINE,
  VEKA_FONT_BODY,
  VEKA_FONT_CALLOUT,
  VEKA_FONT_SUBHEADLINE,
  VEKA_FONT_FOOTNOTE,
  VEKA_FONT_CAPTION,
  VEKA_FONT_CAPTION2,
} VekaFont;

// Graisse du texte.
typedef enum VekaWeight {
  VEKA_WEIGHT_THIN,
  VEKA_WEIGHT_ULTRA_LIGHT,
  VEKA_WEIGHT_LIGHT,
  VEKA_WEIGHT_REGULAR,
  VEKA_WEIGHT_MEDIUM,
  VEKA_WEIGHT_SEMIBOLD,
  VEKA_WEIGHT_BOLD,
  VEKA_WEIGHT_HEAVY,
  VEKA_WEIGHT_BLACK,
} VekaWeight;

// The size of symbols next to their text.
typedef enum VekaImageScale {
  VEKA_IMAGE_SCALE_SMALL,
  VEKA_IMAGE_SCALE_MEDIUM,
  VEKA_IMAGE_SCALE_LARGE,
} VekaImageScale;

// How a variable value shows on symbols.
typedef enum VekaSymbolVariableValueMode {
  // Layers light up one after the other.
  VEKA_SYMBOL_VARIABLE_VALUE_MODE_COLOR,
  // The variable layers (or, without them, the whole outline) draw themselves up to the value.
  VEKA_SYMBOL_VARIABLE_VALUE_MODE_DRAW,
} VekaSymbolVariableValueMode;

// Un bouton de fenêtre.
typedef enum VekaWindowControl {
  VEKA_WINDOW_CONTROL_CLOSE,
  VEKA_WINDOW_CONTROL_MINIMIZE,
  VEKA_WINDOW_CONTROL_MAXIMIZE,
  VEKA_WINDOW_CONTROL_FULLSCREEN,
} VekaWindowControl;

// How the layers of symbols are colored.
typedef enum VekaSymbolRenderingMode {
  VEKA_SYMBOL_RENDERING_MODE_MONOCHROME,
  VEKA_SYMBOL_RENDERING_MODE_HIERARCHICAL,
  VEKA_SYMBOL_RENDERING_MODE_PALETTE,
  VEKA_SYMBOL_RENDERING_MODE_MULTICOLOR,
} VekaSymbolRenderingMode;

// The look of a `veka_control_group`.
typedef enum VekaControlGroupStyle {
  // Joined buttons in one frame.
  VEKA_CONTROL_GROUP_STYLE_AUTOMATIC = 0,
  // Joined, as the back and forward buttons of a toolbar.
  VEKA_CONTROL_GROUP_STYLE_NAVIGATION = 1,
  // Buttons apart, each in its own frame.
  VEKA_CONTROL_GROUP_STYLE_PALETTE = 2,
} VekaControlGroupStyle;

// The size of text a person chose (SwiftUI's `DynamicTypeSize`).
typedef enum VekaDynamicTypeSize {
  VEKA_DYNAMIC_TYPE_SIZE_X_SMALL,
  VEKA_DYNAMIC_TYPE_SIZE_SMALL,
  VEKA_DYNAMIC_TYPE_SIZE_MEDIUM,
  VEKA_DYNAMIC_TYPE_SIZE_LARGE,
  VEKA_DYNAMIC_TYPE_SIZE_X_LARGE,
  VEKA_DYNAMIC_TYPE_SIZE_XX_LARGE,
  VEKA_DYNAMIC_TYPE_SIZE_XXX_LARGE,
  VEKA_DYNAMIC_TYPE_SIZE_ACCESSIBILITY1,
  VEKA_DYNAMIC_TYPE_SIZE_ACCESSIBILITY2,
  VEKA_DYNAMIC_TYPE_SIZE_ACCESSIBILITY3,
  VEKA_DYNAMIC_TYPE_SIZE_ACCESSIBILITY4,
  VEKA_DYNAMIC_TYPE_SIZE_ACCESSIBILITY5,
} VekaDynamicTypeSize;

// How much color and life the content shows (Veka Guidelines « Color and life »).
typedef enum VekaVibrance {
  // Dense tools: no ambient background, softer matter.
  VEKA_VIBRANCE_CALM,
  // The default: a light ambient background, color for the main action and the selection.
  VEKA_VIBRANCE_BALANCED,
  // Welcome screens, games: a stronger ambient background, controls colored at rest.
  VEKA_VIBRANCE_VIVID,
} VekaVibrance;

// What a `veka_date_picker` shows.
typedef enum VekaDatePickerComponents {
  VEKA_DATE_PICKER_COMPONENTS_DATE,
  VEKA_DATE_PICKER_COMPONENTS_HOUR_AND_MINUTE,
  VEKA_DATE_PICKER_COMPONENTS_DATE_AND_TIME,
} VekaDatePickerComponents;

// The style of the progress views of a subtree.
typedef enum VekaProgressViewStyle {
  VEKA_PROGRESS_VIEW_STYLE_AUTOMATIC,
  VEKA_PROGRESS_VIEW_STYLE_LINEAR,
  VEKA_PROGRESS_VIEW_STYLE_CIRCULAR,
} VekaProgressViewStyle;

// The style of the gauges of a subtree.
typedef enum VekaGaugeStyle {
  VEKA_GAUGE_STYLE_LINEAR_CAPACITY,
  VEKA_GAUGE_STYLE_ACCESSORY_CIRCULAR,
} VekaGaugeStyle;

// What the labels of a subtree show.
typedef enum VekaLabelStyle {
  VEKA_LABEL_STYLE_AUTOMATIC,
  VEKA_LABEL_STYLE_TITLE_AND_ICON,
  VEKA_LABEL_STYLE_TITLE_ONLY,
  VEKA_LABEL_STYLE_ICON_ONLY,
} VekaLabelStyle;

// The size of the controls of a subtree: 20, 24, 32, 40 or 48 points high.
typedef enum VekaControlSize {
  VEKA_CONTROL_SIZE_MINI,
  VEKA_CONTROL_SIZE_SMALL,
  VEKA_CONTROL_SIZE_REGULAR,
  VEKA_CONTROL_SIZE_LARGE,
  VEKA_CONTROL_SIZE_EXTRA_LARGE,
} VekaControlSize;

// How the forms of a subtree lay out their rows.
typedef enum VekaFormStyle {
  VEKA_FORM_STYLE_COLUMNS,
  VEKA_FORM_STYLE_GROUPED,
} VekaFormStyle;

// How the date pickers of a subtree look.
typedef enum VekaDatePickerStyle {
  VEKA_DATE_PICKER_STYLE_FIELD,
  VEKA_DATE_PICKER_STYLE_GRAPHICAL,
} VekaDatePickerStyle;

// How a gesture shares the pointer with the others under it.
typedef enum VekaGesturePriority {
  // The innermost gesture that recognizes first wins (`.gesture`).
  VEKA_GESTURE_PRIORITY_NORMAL,
  // Asked before the gestures of the views inside (`.highPriorityGesture`).
  VEKA_GESTURE_PRIORITY_HIGH,
  // Recognized along with the others (`.simultaneousGesture`).
  VEKA_GESTURE_PRIORITY_SIMULTANEOUS,
} VekaGesturePriority;

// The shape of a view's hit area.
typedef enum VekaHitShape {
  VEKA_HIT_SHAPE_RECTANGLE,
  VEKA_HIT_SHAPE_CAPSULE,
  VEKA_HIT_SHAPE_CIRCLE,
  VEKA_HIT_SHAPE_ELLIPSE,
} VekaHitShape;

// A vertical alignment: the cross axis of a `HStack` or of a grid row, with the text baselines.
typedef enum VekaVerticalAlignment {
  VEKA_VERTICAL_ALIGNMENT_TOP,
  VEKA_VERTICAL_ALIGNMENT_CENTER,
  VEKA_VERTICAL_ALIGNMENT_BOTTOM,
  // The first line of text of each view is on the same line.
  VEKA_VERTICAL_ALIGNMENT_FIRST_TEXT_BASELINE,
  // The last line of text of each view is on the same line.
  VEKA_VERTICAL_ALIGNMENT_LAST_TEXT_BASELINE,
} VekaVerticalAlignment;

// An alignment on both axes, as SwiftUI's `Alignment`.
typedef enum VekaAlignment2d {
  VEKA_ALIGNMENT2D_TOP_LEADING,
  VEKA_ALIGNMENT2D_TOP,
  VEKA_ALIGNMENT2D_TOP_TRAILING,
  VEKA_ALIGNMENT2D_LEADING,
  VEKA_ALIGNMENT2D_CENTER,
  VEKA_ALIGNMENT2D_TRAILING,
  VEKA_ALIGNMENT2D_BOTTOM_LEADING,
  VEKA_ALIGNMENT2D_BOTTOM,
  VEKA_ALIGNMENT2D_BOTTOM_TRAILING,
} VekaAlignment2d;

// L'alignement des enfants d'une pile sur l'axe croisé (pour une pile horizontale : `Leading` est le
// haut et `Trailing` le bas).
typedef enum VekaAlignment {
  VEKA_ALIGNMENT_LEADING,
  VEKA_ALIGNMENT_CENTER,
  VEKA_ALIGNMENT_TRAILING,
} VekaAlignment;

// The kind of a layout chosen at run time.
typedef enum VekaLayoutKind {
  VEKA_LAYOUT_KIND_H_STACK,
  VEKA_LAYOUT_KIND_V_STACK,
  VEKA_LAYOUT_KIND_Z_STACK,
} VekaLayoutKind;

// The kinds of host events.
typedef enum VekaHostEventKind {
  VEKA_HOST_EVENT_KIND_POINTER_MOVED,
  // `x`, `y`, `button`.
  VEKA_HOST_EVENT_KIND_POINTER_DOWN,
  VEKA_HOST_EVENT_KIND_POINTER_UP,
  // The pointer left the host window.
  VEKA_HOST_EVENT_KIND_POINTER_LEFT,
  // `x`, `y`, `dx`, `dy` (points, positive `dy` scrolls the content up), `phase`.
  VEKA_HOST_EVENT_KIND_SCROLL,
  // `key`, `modifiers`, `repeat`.
  VEKA_HOST_EVENT_KIND_KEY_DOWN,
  VEKA_HOST_EVENT_KIND_KEY_UP,
  // `character`: a Unicode code point typed (after dead keys).
  VEKA_HOST_EVENT_KIND_CHAR,
  // `modifiers` changed.
  VEKA_HOST_EVENT_KIND_MODIFIERS,
  // The host window lost the focus.
  VEKA_HOST_EVENT_KIND_FOCUS_LOST,
  // The host window gained the focus.
  VEKA_HOST_EVENT_KIND_FOCUS_GAINED,
  // A pinch: `x`, `y`, `dx` (the change of scale: 0.1 is 10 % bigger), `phase`.
  VEKA_HOST_EVENT_KIND_MAGNIFY,
} VekaHostEventKind;

// A command on the host's main window, asked by the views (the buttons of `veka_window_controls` or
// `veka_title_bar`). The host runs it on its own window.
typedef enum VekaWindowCommand {
  VEKA_WINDOW_COMMAND_MINIMIZE,
  // Maximizes, or restores when the window is maximized.
  VEKA_WINDOW_COMMAND_TOGGLE_MAXIMIZE,
  // The close button: run the app's usual close flow (it may ask to save, or refuse).
  VEKA_WINDOW_COMMAND_CLOSE,
  VEKA_WINDOW_COMMAND_TOGGLE_FULLSCREEN,
  // Brings the window to the front.
  VEKA_WINDOW_COMMAND_ACTIVATE,
} VekaWindowCommand;

// What a point of the Veka area is for the host's window (`veka_host_window_region_at`).
typedef enum VekaWindowRegion {
  // Nothing for the window there.
  VEKA_WINDOW_REGION_NONE,
  // A title bar (`veka_title_bar`, `veka_window_drag_area`…): a press there moves the window, a double
  // click maximizes it.
  VEKA_WINDOW_REGION_DRAG,
  // A window button.
  VEKA_WINDOW_REGION_CONTROL,
  // A view inside a drag area that keeps the pointer (a field, a button).
  VEKA_WINDOW_REGION_CLIENT,
} VekaWindowRegion;

// The cursor Veka wants.
typedef enum VekaCursor {
  VEKA_CURSOR_ARROW,
  VEKA_CURSOR_TEXT,
  VEKA_CURSOR_POINTING_HAND,
  VEKA_CURSOR_RESIZE_HORIZONTAL,
  VEKA_CURSOR_RESIZE_VERTICAL,
  VEKA_CURSOR_OPEN_HAND,
  VEKA_CURSOR_CLOSED_HAND,
  VEKA_CURSOR_NOT_ALLOWED,
  // Four arrows: moves in every direction.
  VEKA_CURSOR_RESIZE_ALL,
  // The diagonal from the top left to the bottom right.
  VEKA_CURSOR_RESIZE_NWSE,
  // The diagonal from the top right to the bottom left.
  VEKA_CURSOR_RESIZE_NESW,
  VEKA_CURSOR_CROSSHAIR,
} VekaCursor;

// The pixel format of a host texture.
typedef enum VekaTextureFormat {
  VEKA_TEXTURE_FORMAT_RGBA8_UNORM,
  VEKA_TEXTURE_FORMAT_RGBA8_UNORM_SRGB,
  VEKA_TEXTURE_FORMAT_BGRA8_UNORM,
  VEKA_TEXTURE_FORMAT_BGRA8_UNORM_SRGB,
  VEKA_TEXTURE_FORMAT_RGBA16_FLOAT,
} VekaTextureFormat;

// What the host does with a floating window.
typedef enum VekaWindowChangeKind {
  // Open the window `id` at `x`, `y`, `width`, `height` (points, from the top left corner of the
  // host's Veka area) with `title`; then draw it (`veka_host_window_render…`) and give it its events
  // (`veka_host_window_event`).
  VEKA_WINDOW_CHANGE_KIND_OPEN,
  // The views moved or resized it.
  VEKA_WINDOW_CHANGE_KIND_MOVE,
  // Its title changed.
  VEKA_WINDOW_CHANGE_KIND_TITLE,
  // Close it: the view that declared it is gone.
  VEKA_WINDOW_CHANGE_KIND_CLOSE,
} VekaWindowChangeKind;

// Le langage d'un code coloré (`veka_code_highlighting`).
typedef enum VekaCodeSyntax {
  // Pas de coloration.
  VEKA_CODE_SYNTAX_NONE,
  // Le `.vk` de Veka.
  VEKA_CODE_SYNTAX_VK,
} VekaCodeSyntax;

// L'apparence des listes.
typedef enum VekaListStyle {
  // Les lignes d'un bord à l'autre (par défaut).
  VEKA_LIST_STYLE_PLAIN,
  // Chaque section dans un groupe aux coins arrondis.
  VEKA_LIST_STYLE_INSET,
  // The rows of a sidebar: no lines between them, the chosen one a capsule.
  VEKA_LIST_STYLE_SIDEBAR,
} VekaListStyle;

// How a column of a `veka_lazy_vgrid` takes its width.
typedef enum VekaGridItemKind {
  // Always `min` wide.
  VEKA_GRID_ITEM_KIND_FIXED,
  // A share of the width left, between `min` and `max`.
  VEKA_GRID_ITEM_KIND_FLEXIBLE,
  // As many columns as fit, each between `min` and `max`.
  VEKA_GRID_ITEM_KIND_ADAPTIVE,
} VekaGridItemKind;

// Where the three colors of Abstract Waves come from.
typedef enum VekaWavesPalette {
  // Drawn from the app's accent color.
  VEKA_WAVES_PALETTE_ACCENT,
  // The prototype's palette (pink, purple, blue).
  VEKA_WAVES_PALETTE_ORIGINAL,
  VEKA_WAVES_PALETTE_AMETHYST,
  VEKA_WAVES_PALETTE_OCEAN,
  VEKA_WAVES_PALETTE_AURORA,
  VEKA_WAVES_PALETTE_SUNSET,
  VEKA_WAVES_PALETTE_SILVER,
  // The gradient of the Veka logo (blue, light blue, cyan), as on the website. The default.
  VEKA_WAVES_PALETTE_VEKA,
} VekaWavesPalette;

// When Abstract Waves shows its colors.
typedef enum VekaWavesChroma {
  // Always colored.
  VEKA_WAVES_CHROMA_ALWAYS,
  // Colored when the surface holds the keyboard focus or the last press, neutral otherwise.
  VEKA_WAVES_CHROMA_FOCUS,
  // Never colored.
  VEKA_WAVES_CHROMA_MONOCHROME,
} VekaWavesChroma;

// The styles of a material. From `UltraThin` to `UltraThick`: the blurred material of the menus, as
// SwiftUI's, more and more opaque.
typedef enum VekaMaterialStyle {
  // The translucent, refractive, undulating matter of `veka_abstract_waves`.
  VEKA_MATERIAL_STYLE_ABSTRACT_WAVES,
  // The still, neutral matter of sidebars, cards and toolbar capsules.
  VEKA_MATERIAL_STYLE_PANEL,
  // The clearest, for a few words over a picture.
  VEKA_MATERIAL_STYLE_ULTRA_THIN,
  // Mostly clear.
  VEKA_MATERIAL_STYLE_THIN,
  // The one to start with.
  VEKA_MATERIAL_STYLE_REGULAR,
  // Mostly opaque.
  VEKA_MATERIAL_STYLE_THICK,
  // The most opaque, for longer text.
  VEKA_MATERIAL_STYLE_ULTRA_THICK,
} VekaMaterialStyle;

// The numbers of a material, for `veka_material_set`. Each style starts from its own values.
typedef enum VekaMaterialSetting {
  // Height of the waves.
  VEKA_MATERIAL_SETTING_AMPLITUDE,
  // Size of the waves, in points.
  VEKA_MATERIAL_SETTING_WAVE_SIZE,
  // Speed of the field: 1 normal, 0 frozen.
  VEKA_MATERIAL_SETTING_SPEED,
  // Relief of this surface (1: a panel; small controls use less).
  VEKA_MATERIAL_SETTING_INTENSITY,
  // Displacement of the background by the relief.
  VEKA_MATERIAL_SETTING_REFRACTION,
  // Separation of colors by the relief.
  VEKA_MATERIAL_SETTING_DISPERSION,
  // Specular highlights and rim, from 0 to 1.
  VEKA_MATERIAL_SETTING_HIGHLIGHT,
  // Magnifying lens, from 0 to 1 (a slider thumb).
  VEKA_MATERIAL_SETTING_MAGNIFICATION,
  // Blur of what is seen through, in points.
  VEKA_MATERIAL_SETTING_BLUR,
  // Opacity of the matter, from 0 to 1.
  VEKA_MATERIAL_SETTING_OPACITY,
  // Frequency of the waves.
  VEKA_MATERIAL_SETTING_FREQUENCY,
  // Bending of the waves.
  VEKA_MATERIAL_SETTING_BEND,
  // Height of the folds.
  VEKA_MATERIAL_SETTING_FOLD_HEIGHT,
  // Height of the fine fibers.
  VEKA_MATERIAL_SETTING_FIBER_HEIGHT,
  // Frequency of the fibers.
  VEKA_MATERIAL_SETTING_FIBER_FREQUENCY,
  // Height of the rounded edge.
  VEKA_MATERIAL_SETTING_BEZEL_HEIGHT,
  // Width of the rounded edge, in points.
  VEKA_MATERIAL_SETTING_BEZEL_WIDTH,
  // Depth of the dent under a press.
  VEKA_MATERIAL_SETTING_PRESSURE,
  // Strength of the pulse ring.
  VEKA_MATERIAL_SETTING_PULSE,
  // Speed of the ring, in points per second.
  VEKA_MATERIAL_SETTING_PULSE_SPEED,
  // Width of the ring, in points.
  VEKA_MATERIAL_SETTING_PULSE_WIDTH,
  // Decay of the ring, per second.
  VEKA_MATERIAL_SETTING_PULSE_DECAY,
  // Strength of the reflection.
  VEKA_MATERIAL_SETTING_REFLECTION,
  // How far the reflection is taken.
  VEKA_MATERIAL_SETTING_REFLECTION_OFFSET,
  // Sharpness of the highlights.
  VEKA_MATERIAL_SETTING_SHININESS,
  // Strength of the highlights.
  VEKA_MATERIAL_SETTING_SPECULAR,
  // Strength of the rim.
  VEKA_MATERIAL_SETTING_RIM,
  // Shadow of the relief.
  VEKA_MATERIAL_SETTING_SHADOW,
  // Strength of the spectrum's tint.
  VEKA_MATERIAL_SETTING_TINT,
  // Neutral veil over what is seen through, from 0 to 1.
  VEKA_MATERIAL_SETTING_VEIL,
  // 0 the full matter, 1 only what is seen through, refracted.
  VEKA_MATERIAL_SETTING_CLARITY,
  // Strength of the lens of a magnifying surface.
  VEKA_MATERIAL_SETTING_LENS,
  // How far the edge bends what is beside it, in points.
  VEKA_MATERIAL_SETTING_EDGE_REFRACTION,
  // Width of that lens, in points.
  VEKA_MATERIAL_SETTING_EDGE_WIDTH,
  // How much the folds are seen by themselves.
  VEKA_MATERIAL_SETTING_FOLD_LIGHT,
  // The light on the edge (0: none).
  VEKA_MATERIAL_SETTING_EDGE_LIGHT,
} VekaMaterialSetting;

// Experimental: how the shape of a view in a `veka_material_group` enters and leaves it.
typedef enum VekaMaterialTransition {
  // It grows out of a neighbour closer than the group's smoothness, and goes back into it. The default.
  VEKA_MATERIAL_TRANSITION_MATCHED_GEOMETRY,
  // It condenses in place.
  VEKA_MATERIAL_TRANSITION_MATERIALIZE,
  // No motion of its own.
  VEKA_MATERIAL_TRANSITION_IDENTITY,
} VekaMaterialTransition;

// Where `veka_context_menu_on` opens its menu.
typedef enum VekaContextTarget {
  // Anywhere in the view.
  VEKA_CONTEXT_TARGET_ALL = 0,
  // Only beside the rows of a list in the view.
  VEKA_CONTEXT_TARGET_BACKGROUND = 1,
} VekaContextTarget;

// Where an item of the toolbar goes.
typedef enum VekaToolbarItemPlacement {
  // In the middle, after the others; those that do not fit go into the « … » menu.
  VEKA_TOOLBAR_ITEM_PLACEMENT_AUTOMATIC,
  // At the start, before the title.
  VEKA_TOOLBAR_ITEM_PLACEMENT_NAVIGATION,
  // In the center.
  VEKA_TOOLBAR_ITEM_PLACEMENT_PRINCIPAL,
  // At the end: the main action.
  VEKA_TOOLBAR_ITEM_PLACEMENT_PRIMARY_ACTION,
} VekaToolbarItemPlacement;

// Where `veka_searchable` puts its field.
typedef enum VekaSearchFieldPlacement {
  // In the toolbar.
  VEKA_SEARCH_FIELD_PLACEMENT_AUTOMATIC,
  // In the toolbar, at its end.
  VEKA_SEARCH_FIELD_PLACEMENT_TOOLBAR,
  // At the top of the view (a sidebar).
  VEKA_SEARCH_FIELD_PLACEMENT_SIDEBAR,
} VekaSearchFieldPlacement;

// Les barres de défilement.
typedef enum VekaScrollIndicators {
  // Pendant le défilement et au survol.
  VEKA_SCROLL_INDICATORS_AUTOMATIC,
  // Toujours, quand le contenu dépasse.
  VEKA_SCROLL_INDICATORS_VISIBLE,
  VEKA_SCROLL_INDICATORS_HIDDEN,
} VekaScrollIndicators;

// Les bords élastiques.
typedef enum VekaScrollBounce {
  // Toujours (par défaut).
  VEKA_SCROLL_BOUNCE_ALWAYS,
  // Seulement quand le contenu dépasse.
  VEKA_SCROLL_BOUNCE_BASED_ON_SIZE,
  // Jamais : le défilement s'arrête net aux bords.
  VEKA_SCROLL_BOUNCE_NEVER,
} VekaScrollBounce;

// Where a scroll view stops after a gesture, the wheel or Page Down.
typedef enum VekaScrollTargetBehavior {
  // A page (the size of the view) at a time.
  VEKA_SCROLL_TARGET_BEHAVIOR_PAGING = 0,
  // On the edge of a view of `veka_scroll_target_layout`.
  VEKA_SCROLL_TARGET_BEHAVIOR_VIEW_ALIGNED = 1,
} VekaScrollTargetBehavior;

// The type of a shader argument.
typedef enum VekaShaderArgKind {
  // `f32`: `value[0]`.
  VEKA_SHADER_ARG_KIND_FLOAT = 0,
  // `vec2f`: `value[0]` and `value[1]`.
  VEKA_SHADER_ARG_KIND_FLOAT2 = 1,
  // `vec4f`: the color `value` (sRGB red, green, blue, alpha), received premultiplied, in linear light.
  VEKA_SHADER_ARG_KIND_COLOR = 2,
} VekaShaderArgKind;

// How the numbers of a subtree are combined into one.
typedef enum VekaPreferenceReduce {
  VEKA_PREFERENCE_REDUCE_SUM,
  VEKA_PREFERENCE_REDUCE_MAX,
  VEKA_PREFERENCE_REDUCE_MIN,
  // The first one in the order of the tree.
  VEKA_PREFERENCE_REDUCE_FIRST,
  // The last one in the order of the tree.
  VEKA_PREFERENCE_REDUCE_LAST,
} VekaPreferenceReduce;

// Why content is hidden (`.redacted(reason:)`).
typedef enum VekaRedactionReason {
  // Nothing hidden.
  VEKA_REDACTION_REASON_NONE,
  // Every text and image shows a placeholder (`.placeholder`).
  VEKA_REDACTION_REASON_PLACEHOLDER,
  // Only the views marked `veka_privacy_sensitive` show a placeholder (`.privacy`).
  VEKA_REDACTION_REASON_PRIVACY,
} VekaRedactionReason;

// The look of an underline or a strikethrough.
typedef enum VekaLinePattern {
  VEKA_LINE_PATTERN_SOLID,
  VEKA_LINE_PATTERN_DOT,
  VEKA_LINE_PATTERN_DASH,
  VEKA_LINE_PATTERN_DASH_DOT,
  VEKA_LINE_PATTERN_DASH_DOT_DOT,
} VekaLinePattern;

// Where a text too long for its lines loses its characters for "…".
typedef enum VekaTruncation {
  VEKA_TRUNCATION_HEAD,
  VEKA_TRUNCATION_MIDDLE,
  VEKA_TRUNCATION_TAIL,
} VekaTruncation;

// How the lines of a text are aligned with each other.
typedef enum VekaTextAlignment {
  VEKA_TEXT_ALIGNMENT_LEADING,
  VEKA_TEXT_ALIGNMENT_CENTER,
  VEKA_TEXT_ALIGNMENT_TRAILING,
} VekaTextAlignment;

// Why a tip is not shown any more.
typedef enum VekaTipInvalidationReason {
  VEKA_TIP_INVALIDATION_REASON_ACTION_PERFORMED = 0,
  VEKA_TIP_INVALIDATION_REASON_CLOSED = 1,
} VekaTipInvalidationReason;

// How often a new tip may appear.
typedef enum VekaTipFrequency {
  VEKA_TIP_FREQUENCY_IMMEDIATE = 0,
  VEKA_TIP_FREQUENCY_HOURLY = 1,
  VEKA_TIP_FREQUENCY_DAILY = 2,
  VEKA_TIP_FREQUENCY_WEEKLY = 3,
  VEKA_TIP_FREQUENCY_MONTHLY = 4,
} VekaTipFrequency;

// Where a video is.
typedef enum VekaVideoStatus {
  // Not shown nor played yet.
  VEKA_VIDEO_STATUS_IDLE = 0,
  VEKA_VIDEO_STATUS_LOADING = 1,
  VEKA_VIDEO_STATUS_READY = 2,
  // It cannot be played.
  VEKA_VIDEO_STATUS_FAILED = 3,
} VekaVideoStatus;

// How the picture of a video is projected.
typedef enum VekaVideoProjection {
  // What the name of the file says (`dive_360_TB.mp4`, `talk_180_SBS.mp4`).
  VEKA_VIDEO_PROJECTION_AUTOMATIC = 0,
  // An ordinary video.
  VEKA_VIDEO_PROJECTION_FLAT = 1,
  // Half a sphere in front, equirectangular: the usual VR180.
  VEKA_VIDEO_PROJECTION_VR180 = 2,
  // The whole sphere, equirectangular.
  VEKA_VIDEO_PROJECTION_VR360 = 3,
  // A round lens that sees 180 degrees.
  VEKA_VIDEO_PROJECTION_FISHEYE180 = 4,
  VEKA_VIDEO_PROJECTION_FISHEYE190 = 5,
  VEKA_VIDEO_PROJECTION_FISHEYE200 = 6,
  VEKA_VIDEO_PROJECTION_FISHEYE220 = 7,
} VekaVideoProjection;

// Where the pictures of the two eyes are. On a screen, the left one is shown.
typedef enum VekaVideoStereo {
  // What the name of the file and the shape of its frames say.
  VEKA_VIDEO_STEREO_AUTOMATIC = 0,
  // One picture.
  VEKA_VIDEO_STEREO_MONO = 1,
  VEKA_VIDEO_STEREO_SIDE_BY_SIDE = 2,
  VEKA_VIDEO_STEREO_TOP_BOTTOM = 3,
} VekaVideoStereo;

// La nature d'une `VekaData`.
typedef enum VekaDataKind {
  VEKA_DATA_KIND_NONE,
  VEKA_DATA_KIND_BOOL,
  VEKA_DATA_KIND_INT,
  VEKA_DATA_KIND_FLOAT,
  VEKA_DATA_KIND_STRING,
  VEKA_DATA_KIND_ARRAY,
  VEKA_DATA_KIND_RECORD,
  // Couleur, symbole, peinture… : lisible seulement en texte.
  VEKA_DATA_KIND_OTHER,
} VekaDataKind;

// What `veka_web_page_go` does.
typedef enum VekaWebAction {
  VEKA_WEB_ACTION_RELOAD = 0,
  VEKA_WEB_ACTION_STOP = 1,
  VEKA_WEB_ACTION_BACK = 2,
  VEKA_WEB_ACTION_FORWARD = 3,
} VekaWebAction;

// What `veka_web_page_text` gives.
typedef enum VekaWebText {
  // The address shown.
  VEKA_WEB_TEXT_URL = 0,
  VEKA_WEB_TEXT_TITLE = 1,
  // Why the last page did not open; `""` if it did.
  VEKA_WEB_TEXT_ERROR = 2,
} VekaWebText;

// Une application. Opaque.
typedef struct VekaApp VekaApp;

// The drawing context of a canvas, given to its `draw` function. Opaque.
typedef struct VekaCanvasCtx VekaCanvasCtx;

// Le contexte passé aux fonctions de rappel. Opaque ; à repasser tel quel à Veka.
typedef struct VekaContext VekaContext;

// Une donnée pour (ou de) un fichier `.vk` : nombre, texte, booléen, tableau, enregistrement.
// Opaque. Celles que crée le C lui appartiennent jusqu'à ce qu'il les donne (`veka_data_push`,
// `veka_data_set`, `veka_vk_set_model` les consomment).
//
// (Côté Rust, un pointeur `VekaData` est un pointeur vers une `Val`.)
typedef struct VekaData VekaData;

// A document of `veka_app_document_group`. Opaque: valid while its window is open.
typedef struct VekaDocument VekaDocument;

// Un élément d'interface (texte, forme, pile…). Opaque.
typedef struct VekaElement VekaElement;

// The GPU Veka draws with. Opaque; `veka_gpu_new_default` makes one, the other constructors wrap the
// host's own GPU.
typedef struct VekaGpu VekaGpu;

// Veka inside a host. Opaque.
typedef struct VekaHost VekaHost;

// An image whose pixels are in textures that other code fills, as often as it likes (a capture of a window, a
// video), shown by the windows of an app without copy. Opaque; free it with `veka_live_image_free`.
typedef struct VekaLiveImage VekaLiveImage;

// A material and its settings (`veka_material_new`). Opaque. Like a paint, it is consumed by the function
// that lays it, even on an error.
typedef struct VekaMaterial VekaMaterial;

// An action that owns `user` (`veka_action_owned`). Opaque.
typedef struct VekaOwnedAction VekaOwnedAction;

// Une peinture : couleur, jeton du thème ou dégradé. Opaque.
typedef struct VekaPaint VekaPaint;

// A path: lines, curves and shapes, drawn by `veka_canvas_fill` and `veka_canvas_stroke`. Opaque.
typedef struct VekaPath VekaPath;

// The readers of a model kept by the C (a struct of the game, of the app): the views that read it are
// evaluated again when the C says it changed, and only them.
typedef struct VekaShared VekaShared;

// Un état. Opaque : c'est une poignée, pas un pointeur à libérer.
typedef struct VekaState VekaState;

// A texture of the host shown by Veka (a game viewport, a sprite atlas). Opaque; free it with
// `veka_texture_free`, before its host.
typedef struct VekaTexture VekaTexture;

// Un thème Colora. Opaque.
typedef struct VekaTheme VekaTheme;

// La description d'une timeline : pistes à images clés et événements. Gardée par le C
// (`veka_timeline_free`) ; `veka_state_new_timeline` en fait une copie.
typedef struct VekaTimeline VekaTimeline;

// Une transition d'entrée et de sortie. Opaque, consommée quand elle est passée à une fonction.
typedef struct VekaTransition VekaTransition;

// A video being played. Free it with `veka_video_free`: it closes once no view shows it either.
typedef struct VekaVideo VekaVideo;

// Un fichier `.vk` chargé. Opaque ; à libérer avec `veka_vk_free`.
typedef struct VekaVk VekaVk;

// A web page: what it shows, where it goes. Opaque; freed with `veka_web_page_free`. The views that show it
// keep it.
typedef struct VekaWebPage VekaWebPage;

// Fonction appelée par une action (clic sur un bouton, toucher…).
typedef void (*VekaActionFn)(struct VekaContext *cx, void *user);

// A swipe up (`increment` true) or down on an adjustable element.
typedef void (*VekaAdjustFn)(struct VekaContext *cx, bool increment, void *user);

// A node of the tree given to screen readers (`veka_host_accessibility_nodes`), for hosts that add it to
// their own. The texts stay valid until the next call.
typedef struct VekaAccessNode {
  uint64_t id;
  // The node it is in (0: the root).
  uint64_t parent;
  // What it is: "Button", "Label", "Slider"… (AccessKit's roles).
  const char *role;
  const char *label;
  const char *value;
  // Where it is in Veka's area, in points.
  float x;
  float y;
  float width;
  float height;
} VekaAccessNode;

// Une animation, passée par valeur. Se construit avec `veka_animation_linear`,
// `veka_animation_spring`… puis `veka_animation_delay`, `veka_animation_repeat`…
typedef struct VekaAnimation {
  enum VekaCurve curve;
  float params[4];
  // Secondes (ignorée par un ressort).
  float duration;
  float delay;
  float speed;
  // Nombre de fois en tout ; 0 ou 1 : une fois ; -1 : sans fin.
  int32_t repeat;
  // Une itération sur deux à l'envers.
  bool autoreverse;
} VekaAnimation;

// Fonction appelée par `veka_with_animation`.
typedef void (*VekaWithFn)(struct VekaContext *cx, void *user);

// Fonction appelée pour chaque événement franchi, avec son nom.
typedef void (*VekaEventFn)(struct VekaContext *cx, const char *name, void *user);

// Draws the view for a phase of `veka_phase_animator`: `content` is a copy of the view (consumed), `phase`
// the index of the phase. Returns the view to show (`content` with its modifiers).
typedef struct VekaElement *(*VekaPhaseContentFn)(struct VekaElement *content,
                                                  size_t phase,
                                                  void *user);

// Déclare les états de la fenêtre (rappelée avant chaque `body`).
typedef void (*VekaSetupFn)(struct VekaContext *cx, void *user);

// Construit le contenu de la fenêtre. L'élément renvoyé est consommé par Veka.
typedef struct VekaElement *(*VekaBodyFn)(struct VekaContext *cx, void *user);

// Tous les réglages d'une fenêtre.
typedef struct VekaWindowDesc {
  const char *title;
  // Taille du contenu, en points.
  float width;
  float height;
  // Taille minimale (0 : aucune).
  float min_width;
  float min_height;
  bool resizable;
  enum VekaChrome chrome;
  // `VEKA_CHROME_CUSTOM` : fond transparent.
  bool transparent;
  // `VEKA_CHROME_CUSTOM` : ombre du système.
  bool shadow;
  // `VEKA_CHROME_CUSTOM` : rayon des coins, en points.
  float corner_radius;
  // Largeur des bords de redimensionnement, en points (0 : 6 points).
  float resize_margin;
  // Matériau du système derrière le contenu (Mica, Acrylic, vibrancy macOS).
  enum VekaSystemBackdrop backdrop;
} VekaWindowDesc;

// What makes a window a dock or a bar, next to its [`VekaWindowDesc`].
typedef struct VekaShellWindow {
  enum VekaWindowLevel level;
  // `false`: a click works in the window without taking the keyboard from the app in use.
  bool activates;
  // `false`: not in the taskbar nor in Alt+Tab.
  bool in_task_switcher;
  // `false`: it opens hidden, until `veka_show_window`.
  bool visible;
  // `true`: the content's top-left corner goes to `x`, `y`, in points from the main screen's.
  bool has_position;
  float x;
  float y;
} VekaShellWindow;

// A screen of the computer (`veka_screens`). Its rectangles are in points on the desktop, from the top-left
// corner of the main screen, y down. On Windows, where each screen has its own scale, they are the pixels of
// the desktop divided by the scale of this screen: place a window with `veka_set_window_frame_on`.
typedef struct VekaScreen {
  // What the system calls it (`\\\\.\\DISPLAY1` on Windows, the number of the display on macOS), UTF-8, ended
  // by 0.
  char id[64];
  // Its name for the user, UTF-8, ended by 0, cut if it is longer.
  char name[128];
  // The whole screen.
  float x;
  float y;
  float width;
  float height;
  // What the system's own bars (taskbar, menu bar, Dock) leave free.
  float work_x;
  float work_y;
  float work_width;
  float work_height;
  // Pixels per point.
  float scale;
  // The main screen: the one of the taskbar, or of the menu bar.
  bool primary;
} VekaScreen;

// What `veka_app_on_screens_change` calls.
typedef void (*VekaScreensFn)(void *user);

// Builds the view of a phase. `image` is the loaded image (consumed: use it in the view or give it to
// `veka_element_free`), NULL in the other phases; `error` (UTF-8, valid during the call) is NULL unless it
// failed. Return NULL to show nothing.
typedef struct VekaElement *(*VekaAsyncImageFn)(enum VekaAsyncImagePhase phase,
                                                struct VekaElement *image,
                                                const char *error,
                                                void *user);

// One image for the host to fetch, given to its `VekaImageFetchFn`. Answer it once, from any thread, with
// `veka_image_request_finish` or `veka_image_request_fail`.
typedef struct VekaImageRequest {
  uint8_t _private[0];
} VekaImageRequest;

// Fetches `url` (UTF-8, valid during the call) for `request`, now or later.
typedef void (*VekaImageFetchFn)(const char *url, struct VekaImageRequest *request, void *user);

// How a path is stroked. `veka_stroke_style(width)` gives the defaults (butt ends, miter corners, no
// dashes). `dash` (lengths on, off, on…) is read during the call only; NULL or `dash_count` 0 for a
// solid line.
typedef struct VekaStrokeStyle {
  float width;
  enum VekaLineCap cap;
  enum VekaLineJoin join;
  float miter_limit;
  const float *dash;
  size_t dash_count;
  float dash_phase;
} VekaStrokeStyle;

// Draws a canvas of `width` × `height` points (coordinates from its top left corner).
typedef void (*VekaCanvasFn)(struct VekaCanvasCtx *ctx, float width, float height, void *user);

// Une couleur sRGB, composantes de 0 à 1.
typedef struct VekaColor {
  float r;
  float g;
  float b;
  float a;
} VekaColor;

// How a chart looks. Start from `veka_chart_style()`.
typedef struct VekaChartStyle {
  // Fills the area under the first series, lighter.
  bool area;
  // A horizontal reference line at `rule` (a budget, a limit), in `rule_color`.
  bool has_rule;
  float rule;
  struct VekaColor rule_color;
  // The values at the bottom and the top; otherwise from 0 to a little above the largest value.
  bool has_range;
  float min;
  float max;
  // Grid intervals (4; 0 for none).
  uint32_t grid;
  // The grid's values on the left.
  bool labels;
  float line_width;
} VekaChartStyle;

// One line of a chart: `count` values, spread evenly across the width (NaN leaves a gap).
typedef struct VekaChartSeries {
  const float *values;
  size_t count;
  struct VekaColor color;
} VekaChartSeries;

// How a chart of marks looks. Start from `veka_marks_chart_options()`.
typedef struct VekaMarksChartOptions {
  bool x_axis;
  bool y_axis;
  bool grid;
  bool legend;
  // The values at the bottom and the top; otherwise from the marks.
  bool has_y_range;
  double y_min;
  double y_max;
  // A string state: the x value under the pointer, "" for none; NULL: kept by the chart.
  struct VekaState *x_selection;
} VekaMarksChartOptions;

// One mark. Set the fields you need and leave the others at zero (`VekaMark mark = {0};`). The strings are
// copied.
typedef struct VekaMark {
  enum VekaMarkKind kind;
  // The x category; NULL: the number `x`.
  const char *x_name;
  double x;
  // The y category; NULL: the number `y`.
  const char *y_name;
  double y;
  // Colors the marks by series, listed in the legend; NULL: none.
  const char *series;
  // The mark's own color; an alpha of 0: that of its series.
  struct VekaColor color;
  // A text on the mark; NULL: none.
  const char *annotation;
  // Series side by side instead of stacked.
  bool grouped;
  // A point's diameter, a line's width; 0: the default.
  float size;
  // Sectors: the hole, from 0 (a pie) to 1.
  float inner_radius;
} VekaMark;

// Un point dans le rectangle d'une forme : (0, 0) en haut à gauche, (1, 1) en bas à droite.
typedef struct VekaUnitPoint {
  float x;
  float y;
} VekaUnitPoint;

// Un arrêt de dégradé : une couleur, ou un jeton si `token` n'est pas NULL, à la position
// `location` (0 à 1).
typedef struct VekaStop {
  struct VekaColor color;
  const char *token;
  enum VekaHierarchy hierarchy;
  float location;
} VekaStop;

// Builds the editor of `doc`, called again when a state or the document changes. The element returned
// is consumed by Veka.
typedef struct VekaElement *(*VekaDocumentEditorFn)(struct VekaContext *cx,
                                                    struct VekaDocument *doc,
                                                    void *user);

// One dropped item, valid during the callback.
typedef struct VekaDragItem {
  // The kind, NUL-terminated (`"text"`, `"file"`, or one of your app's).
  const char *kind;
  // The bytes (a text or a file's path in UTF-8, without NUL), `len` long.
  const uint8_t *data;
  size_t len;
} VekaDragItem;

// Items dropped at (`x`, `y`) in the view.
typedef void (*VekaDropFn)(struct VekaContext *cx,
                           const struct VekaDragItem *items,
                           size_t count,
                           float x,
                           float y,
                           void *user);

// A drag the view takes came over it (`targeted` true), or left or dropped.
typedef void (*VekaTargetedFn)(struct VekaContext *cx, bool targeted, void *user);

// The rows `ids` (`count`, valid during the call) were dragged onto the row `target`; `after` is true when
// they go after it.
typedef void (*VekaMoveFn)(struct VekaContext *cx,
                           const int64_t *ids,
                           size_t count,
                           int64_t target,
                           bool after,
                           void *user);

// Whether a drop destination takes the `count` items (valid during the call) at (`x`, `y`) in the view.
typedef bool (*VekaDropAcceptsFn)(const struct VekaDragItem *items,
                                  size_t count,
                                  float x,
                                  float y,
                                  void *user);

// A drag of a view is over: what the drop did, or `VEKA_DROP_OPERATION_NONE`.
typedef void (*VekaDragEndedFn)(struct VekaContext *cx, enum VekaDropOperation operation, void *user);

// What a drop does with the `count` items (valid during the call) at (`x`, `y`) in the view: one of `allowed`
// (a set), or `VEKA_DROP_OPERATION_NONE` to refuse the drag there. `requested` is what the keys held ask for.
typedef enum VekaDropOperation (*VekaDropOperationFn)(const struct VekaDragItem *items,
                                                      size_t count,
                                                      float x,
                                                      float y,
                                                      enum VekaDropOperation requested,
                                                      uint32_t allowed,
                                                      void *user);

// The label of a drop destination next to the pointer: returns the text (copied at once, NULL or `""`:
// none) for the `count` items (valid during the call) at (`x`, `y`) in the view, and sets `*refused` to
// refuse the drag there with that text as the reason.
typedef const char *(*VekaDropHintFn)(const struct VekaDragItem *items,
                                      size_t count,
                                      float x,
                                      float y,
                                      bool *refused,
                                      void *user);

// The format of a number field. Start from `veka_number_format()`.
typedef struct VekaNumberFormat {
  enum VekaNumberStyle style;
  // Digits after the decimal point; -1: as many as needed.
  int32_t precision;
  // The values allowed, from `min` to `max`.
  bool has_range;
  double min;
  double max;
  // Dragging the field sideways changes the value by this much per point (a click types in it);
  // 0: not draggable.
  double drag_step;
} VekaNumberFormat;

// `editing` is `true` when a text field begins editing (takes the focus), `false` when it ends.
typedef void (*VekaEditingFn)(struct VekaContext *cx, bool editing, void *user);

// Réglages d'un flou d'arrière-plan. Partir de `veka_backdrop_default` ou de
// `veka_frosted_glass_default`.
typedef struct VekaBackdrop {
  // Rayon du flou, en points.
  float radius;
  enum VekaBackdropShape shape;
  float corner_radius;
  // Part de la teinte, de 0 à 1.
  float tint_amount;
  // 1 = inchangée.
  float saturation;
  // Grain, de 0 à 1.
  float noise;
} VekaBackdrop;

// Réglages d'un verre liquide (façon Liquid Glass 27). Partir de `veka_glass_regular` ou de
// `veka_glass_clear`.
typedef struct VekaGlass {
  // De 0 (teinté) à 1 (clair).
  float clarity;
  // Non nul : le reflet suit le pointeur.
  int32_t interactive;
  enum VekaBackdropShape shape;
  float corner_radius;
  // Déplacement du fond au bord, en points.
  float refraction;
  // Largeur du bord courbe, en points.
  float bezel;
  // Séparation des couleurs au bord, de 0 à 1.
  float aberration;
  // Reflet du bord, de 0 à 1.
  float highlight;
  // Ombre portée, de 0 à 1.
  float shadow;
} VekaGlass;

// Une action : la fonction et son pointeur `user`.
typedef struct VekaAction {
  VekaActionFn callback;
  void *user;
} VekaAction;

// A state as a value (`VekaValue` of kind `State`).
typedef struct VekaStateValue {
  struct VekaState *state;
  enum VekaStateKind kind;
} VekaStateValue;

// Contenu d'une [`VekaValue`], selon son type.
typedef union VekaValueData {
  bool boolean;
  int64_t integer;
  double number;
  const char *string;
  struct VekaColor color;
  struct VekaAction action;
  const struct VekaPaint *paint;
  const struct VekaTheme *theme;
  struct VekaAnimation animation;
  const struct VekaTransition *transition;
  struct VekaOwnedAction *owned_action;
  struct VekaStateValue state;
} VekaValueData;

// Une valeur de paramètre. Se construit avec `veka_number`, `veka_string`…
typedef struct VekaValue {
  enum VekaValueKind kind;
  union VekaValueData data;
} VekaValue;

// Un paramètre nommé, par exemple `{ "spacing", veka_number(16) }`.
typedef struct VekaParam {
  const char *name;
  struct VekaValue value;
} VekaParam;

// The paths chosen in the Open dialog (`count`, UTF-8, valid during the call).
typedef void (*VekaFilesFn)(struct VekaContext *cx,
                            const char *const *paths,
                            size_t count,
                            void *user);

// The bytes to save: write their length in `len` and return them (they must stay valid until the next
// call); NULL to give up with an error.
typedef const uint8_t *(*VekaBytesFn)(size_t *len, void *user);

// The path written by the Save dialog (UTF-8, valid during the call), or NULL and `error` on failure.
typedef void (*VekaSavedFn)(struct VekaContext *cx, const char *path, const char *error, void *user);

// A date and a time of day in local time (no time zone). `month` and `day` start at 1.
typedef struct VekaDateTime {
  int32_t year;
  uint8_t month;
  uint8_t day;
  uint8_t hour;
  uint8_t minute;
  uint8_t second;
} VekaDateTime;

// Gives the local time with `now` (a game's own clock), or with the system again when `now` is NULL.
typedef struct VekaDateTime (*VekaLocalNowFn)(void *user);

// Opens `url` (UTF-8, valid during the call); returns whether it did.
typedef bool (*VekaOpenUrlHostFn)(const char *url, void *user);

// A drag, given to `veka_drag_gesture`'s callbacks.
typedef struct VekaDragValue {
  float x;
  float y;
  float start_x;
  float start_y;
  float translation_x;
  float translation_y;
  // Points per second.
  float velocity_x;
  float velocity_y;
  // Where the drag would stop if the view kept its velocity and slowed down.
  float predicted_end_x;
  float predicted_end_y;
  // Seconds since the press.
  double time;
  // The `VEKA_MODIFIER_*` keys held.
  uint32_t modifiers;
  // The mouse button that started the drag: `VEKA_BUTTON_PRIMARY`, `_SECONDARY` or `_MIDDLE`.
  uint32_t button;
} VekaDragValue;

// A drag moved or ended.
typedef void (*VekaDragFn)(struct VekaContext *cx, const struct VekaDragValue *value, void *user);

// A click (or double click…) at (`x`, `y`).
typedef void (*VekaTapFn)(struct VekaContext *cx, float x, float y, uint32_t count, void *user);

// A click with the mouse button that made it: `VEKA_BUTTON_PRIMARY`, `_SECONDARY` or `_MIDDLE`.
typedef void (*VekaTapButtonFn)(struct VekaContext *cx,
                                float x,
                                float y,
                                uint32_t count,
                                uint32_t button,
                                void *user);

// A pinch: the scale since it started (1 at the start), and where it started.
typedef void (*VekaMagnifyFn)(struct VekaContext *cx,
                              float magnification,
                              float x,
                              float y,
                              void *user);

// The pointer entered (`inside` true) or left the view.
typedef void (*VekaHoverFn)(struct VekaContext *cx, bool inside, void *user);

// The pointer moved over the view (`active` true, at `x`, `y`) or left it (`active` false).
typedef void (*VekaContinuousHoverFn)(struct VekaContext *cx,
                                      bool active,
                                      float x,
                                      float y,
                                      void *user);

// The wheel over the view: `dx`, `dy` in points (positive `dy`: towards the bottom of the content);
// `phase`: 0 wheel notch, 1 gesture began, 2 changed, 3 ended.
typedef void (*VekaScrollWheelFn)(struct VekaContext *cx,
                                  float x,
                                  float y,
                                  float dx,
                                  float dy,
                                  uint32_t phase,
                                  void *user);

// The view's rectangle in the window, when it appears and each time it changes.
typedef void (*VekaGeometryFn)(struct VekaContext *cx,
                               float x,
                               float y,
                               float width,
                               float height,
                               void *user);

// The size of a view and its text baselines (from its top; its height when it has no text).
typedef struct VekaViewDimensions {
  float width;
  float height;
  float first_text_baseline;
  float last_text_baseline;
} VekaViewDimensions;

// Where an alignment falls in a view, from its dimensions (from its leading edge or its top).
typedef float (*VekaGuideFn)(struct VekaViewDimensions dimensions, void *user);

// What a geometry reader tells its content (valid during the call of its function).
typedef struct VekaGeometryProxy {
  uint8_t _private[0];
} VekaGeometryProxy;

// Builds the content of a geometry reader from what it is given.
typedef struct VekaElement *(*VekaGeometryReaderFn)(const struct VekaGeometryProxy *proxy,
                                                    void *user);

// A size.
typedef struct VekaSize {
  float width;
  float height;
} VekaSize;

// A rectangle: its top leading corner and its size.
typedef struct VekaRect {
  float x;
  float y;
  float width;
  float height;
} VekaRect;

// The space proposed to a view. A negative value proposes nothing on that axis (the view takes its
// ideal size); `INFINITY` asks for its largest size.
typedef struct VekaProposal {
  float width;
  float height;
} VekaProposal;

// The subviews of a custom layout (valid during the call of its functions).
typedef struct VekaSubviews {
  uint8_t _private[0];
} VekaSubviews;

// The size of a custom layout for `proposal`.
typedef struct VekaSize (*VekaLayoutSizeFn)(struct VekaProposal proposal,
                                            struct VekaSubviews *subviews,
                                            void *user);

// Places every subview of a custom layout in `bounds` (its frame in the window).
typedef void (*VekaLayoutPlaceFn)(struct VekaRect bounds,
                                  struct VekaProposal proposal,
                                  struct VekaSubviews *subviews,
                                  void *user);

// An event of the host. Fill `kind` and the fields it names; the others are ignored.
typedef struct VekaHostEvent {
  enum VekaHostEventKind kind;
  // The pointer, in points from the top-left of the Veka area.
  float x;
  float y;
  // 0 primary (left), 1 secondary (right), 2 middle.
  uint32_t button;
  float dx;
  float dy;
  // 0 wheel notch, 1 gesture began, 2 changed, 3 ended.
  uint32_t phase;
  // A `VEKA_KEY_*` value, or a Unicode code point for a key that writes a character (lowercase).
  uint32_t key;
  // `VEKA_MODIFIER_*` bits.
  uint32_t modifiers;
  bool repeat;
  uint32_t character;
} VekaHostEvent;

// Runs a window command on the host's main window. It may call the host functions.
typedef void (*VekaWindowCommandFn)(enum VekaWindowCommand command, void *user);

// Picks the cursor at (`x`, `y`), in the element's own coordinates (0, 0 at its top left): a
// `VekaCursor` value, or `VEKA_CURSOR_DEFAULT`.
typedef uint32_t (*VekaCursorAtFn)(float x, float y, void *user);

// The function of `veka_host_passthrough`: the zone's rectangle in points, in the Veka area.
typedef void (*VekaZoneFn)(float x, float y, float width, float height, void *user);

// The host's Vulkan objects (see `veka_gpu_from_vulkan`).
typedef struct VekaVulkanDevice {
  // `vkGetInstanceProcAddr` of the host's loader.
  void *get_instance_proc_addr;
  // `VkInstance`, created with `api_version` and the `instance_extensions` (names, `count` of them).
  void *instance;
  uint32_t api_version;
  const char *const *instance_extensions;
  size_t instance_extension_count;
  // `VkPhysicalDevice` and `VkDevice`, created with the `device_extensions`.
  void *physical_device;
  void *device;
  const char *const *device_extensions;
  size_t device_extension_count;
  uint32_t queue_family_index;
  uint32_t queue_index;
} VekaVulkanDevice;

// Gives the address of an OpenGL function by its name (`wglGetProcAddress`, `eglGetProcAddress`,
// `glXGetProcAddress`, SFML's `sf::Context::getFunction`…), NULL if unknown. `user` is the pointer given
// to `veka_gpu_from_opengl`.
typedef const void *(*VekaGlGetProc)(const char *name, void *user);

// Where `veka_host_render` draws: a texture of the host, on the GPU the host was made with.
typedef struct VekaHostTarget {
  // Vulkan: the `VkImage` (in `COLOR_ATTACHMENT_OPTIMAL` layout, left so). D3D12: the NT shared
  // handle of a texture made with `ALLOW_RENDER_TARGET`. Metal: the `id<MTLTexture>` (usage
  // `RenderTarget`). OpenGL: the texture name (`GL_TEXTURE_2D`, color-renderable, storage allocated).
  uint64_t handle;
  uint32_t width;
  uint32_t height;
  enum VekaTextureFormat format;
  // `true`: Veka draws over what the texture holds (the interface over the game), on every call.
  // `false`: Veka clears it first, and does not draw at all at rest.
  bool keep;
} VekaHostTarget;

// A change of a floating window, given to the `VekaWindowFn` of the host. Its strings are valid during
// the call.
typedef struct VekaWindowChange {
  enum VekaWindowChangeKind kind;
  const char *id;
  float x;
  float y;
  float width;
  float height;
  // `Open` and `Title`; NULL otherwise.
  const char *title;
} VekaWindowChange;

// Called by Veka, after it drew the main picture (`veka_host_render…`), for each change of the floating
// windows. It may call the `veka_host_window_…` functions.
typedef void (*VekaWindowFn)(const struct VekaWindowChange *change, void *user);

// A function of a floating window: the person moved it (its new frame), or asked to close it.
typedef void (*VekaWindowMovedFn)(float x, float y, float width, float height, void *user);

// Construit la ligne `index` d'un `veka_for_each`. Renvoie un élément (consommé par Veka).
typedef struct VekaElement *(*VekaRowFn)(struct VekaContext *cx, size_t index, void *user);

// Reçoit les identités des lignes à effacer (`count` entiers, valides pendant l'appel).
typedef void (*VekaDeleteFn)(struct VekaContext *cx, const int64_t *ids, size_t count, void *user);

// A column of a `veka_lazy_vgrid` (`max` ≤ 0: no limit).
typedef struct VekaGridItem {
  enum VekaGridItemKind kind;
  float min;
  float max;
} VekaGridItem;

// What `veka_run_on_main_thread` calls.
typedef void (*VekaMainThreadFn)(void *user);

// The finer constants of Abstract Waves (the Flow studio's). The defaults are Veka's look; the values in
// parentheses are the Flow 6.0 prototype's.
typedef struct VekaWavesTuning {
  // Frequency of the waves (1).
  float frequency;
  // Bending of the waves (1).
  float bend;
  // Height of the folds (1.45).
  float fold_height;
  // Height of the fine fibers (0.12).
  float fiber_height;
  // Frequency of the fibers (3.5).
  float fiber_frequency;
  // Height of the rounded edge (4.8).
  float bezel_height;
  // Width of the rounded edge, in points (5.8).
  float bezel_width;
  // Depth of the dent under a press (1).
  float pressure;
  // Strength of the pulse ring (1).
  float pulse;
  // Speed of the ring, in points per second (175).
  float pulse_speed;
  // Width of the ring, in points (36).
  float pulse_width;
  // Decay of the ring, per second (1.95).
  float pulse_decay;
  // Strength of the reflection (1).
  float reflection;
  // How far the reflection is taken (29).
  float reflection_offset;
  // Sharpness of the highlights (29).
  float shininess;
  // Strength of the highlights (1).
  float specular;
  // Strength of the rim (1).
  float rim;
  // Shadow of the relief (0.13).
  float shadow;
  // Strength of the spectrum's tint (1).
  float tint;
  // Neutral veil over what is seen through (0.10).
  float veil;
  // 0 the full matter, 1 only what is seen through, refracted (0).
  float clarity;
  // Strength of the lens of a magnifying surface (1).
  float lens;
} VekaWavesTuning;

// Settings of Abstract Waves, a translucent, refractive, undulating matter. Start from
// `veka_abstract_waves_default`.
typedef struct VekaAbstractWaves {
  // Height of the waves, from 0 to 1.
  float amplitude;
  // Size of the waves, in points.
  float wave_size;
  // Speed of the field: 1 normal, 0 frozen.
  float speed;
  // Relief of this surface (1: a panel; small controls use less).
  float intensity;
  // Displacement of the background by the relief.
  float refraction;
  // Separation of colors by the relief.
  float dispersion;
  // Specular highlights and rim, from 0 to 1.
  float highlight;
  // Magnifying lens, from 0 to 1 (a slider thumb).
  float magnification;
  // Slight blur of what is seen through, in points.
  float blur;
  // Opacity of the matter, from 0 to 1.
  float opacity;
  enum VekaWavesPalette palette;
  enum VekaWavesChroma chroma;
  // Non-zero: a press dents the field and sends a pulse through it.
  int32_t interactive;
  enum VekaBackdropShape shape;
  float corner_radius;
  // The finer constants.
  struct VekaWavesTuning tuning;
} VekaAbstractWaves;

// Fonction appelée quand le curseur d'un `TextEditor` bouge : `line` et `column` (à partir de 1), `offset`
// (octets), et le rectangle du curseur dans la fenêtre.
typedef void (*VekaCursorFn)(struct VekaContext *cx,
                             int64_t line,
                             int64_t column,
                             int64_t offset,
                             float x,
                             float y,
                             float width,
                             float height,
                             void *user);

// Receives any key: its stable name (`"a"`, `"return"`, `"f5"`, valid during the call), the modifiers
// held (`VEKA_MODIFIER_SHIFT`, `_CONTROL`, `_OPTION`, `_META`: the keys themselves, never `_COMMAND`) and
// `user`. Returns true when it takes the key.
typedef bool (*VekaKeyFn)(struct VekaContext *cx, const char *key, uint32_t modifiers, void *user);

// A right click in a view, at (`x`, `y`) in the view.
typedef void (*VekaRightClickFn)(struct VekaContext *cx, float x, float y, void *user);

// Says whether a right click at (`x`, `y`) in the view opens the context menu.
typedef bool (*VekaContextAcceptsFn)(float x, float y, void *user);

// Builds the page of a value of a stack (`value` is valid during the call). The element returned is
// consumed by Veka; NULL: not a value of this destination.
typedef struct VekaElement *(*VekaPageFn)(struct VekaContext *cx, const char *value, void *user);

// Told the new shares of a split view's panels (`count`, valid during the call) when the person releases
// a handle.
typedef void (*VekaFractionsFn)(struct VekaContext *cx,
                                const float *fractions,
                                size_t count,
                                void *user);

// The view came into its scroll view (`visible` true) or went out.
typedef void (*VekaVisibilityFn)(struct VekaContext *cx, bool visible, void *user);

// How a view is drawn by `veka_scroll_transition` and `veka_visual_effect`. The callback gets it at
// its identity (opacity and scale 1, no rotation or offset, anchor at the center) and changes it.
typedef struct VekaVisualEffect {
  float opacity;
  float scale_x;
  float scale_y;
  // Degrees, clockwise.
  float rotation;
  float offset_x;
  float offset_y;
  // The point the scale and the rotation turn around, 0 to 1 in the view (0.5, 0.5: its center).
  float anchor_x;
  float anchor_y;
} VekaVisualEffect;

// The effect for `phase` (-1: out of view at the top or leading edge, 0: entirely in view, 1: out at the
// bottom or trailing edge). Change `effect`.
typedef void (*VekaScrollTransitionFn)(float phase, struct VekaVisualEffect *effect, void *user);

// The frame of a view for `veka_visual_effect`: in the window, and in its nearest scroll view (the window
// when there is none).
typedef struct VekaViewFrame {
  float x;
  float y;
  float width;
  float height;
  float scroll_x;
  float scroll_y;
} VekaViewFrame;

// The effect for a view at `frame`. Change `effect`.
typedef void (*VekaVisualEffectFn)(const struct VekaViewFrame *frame,
                                   struct VekaVisualEffect *effect,
                                   void *user);

// One argument of a shader function.
typedef struct VekaShaderArg {
  enum VekaShaderArgKind kind;
  float value[4];
} VekaShaderArg;

// A WGSL function and its arguments. Everything is copied.
typedef struct VekaShader {
  // The WGSL source (UTF-8).
  const char *source;
  // The function called; NULL: `effect`.
  const char *function;
  // The arguments after the fixed parameters, at most 8; may be NULL when `arg_count` is 0.
  const struct VekaShaderArg *args;
  size_t arg_count;
} VekaShader;

// The number of a preference, once it is known and each time it changes.
typedef void (*VekaPreferenceFn)(struct VekaContext *cx, double value, void *user);

// Gives the stored settings (a JSON text) that the host kept last time, or NULL the first time. The text
// is copied before the function returns.
typedef const char *(*VekaStorageLoadFn)(void *user);

// Keeps `contents` (UTF-8 JSON, valid during the call), all the settings, after each change.
typedef void (*VekaStorageSaveFn)(const char *contents, void *user);

// A column of `veka_table`. Widths of 0 take the defaults (120 points, from 40 to 1000); the same `min`,
// `width` and `max` give a fixed width.
typedef struct VekaTableColumn {
  const char *title;
  float min_width;
  float width;
  float max_width;
  // A click on its header sorts the rows with the `compare` function of the table.
  bool sortable;
  // Above 0, the column stretches: it takes `weight` shares of the width left by the fixed columns
  // (`min_width` stays its minimum). 0: none (without any weight, the last column stretches).
  float weight;
} VekaTableColumn;

// Builds the cell of row `row` in column `column`.
typedef struct VekaElement *(*VekaCellFn)(struct VekaContext *cx,
                                          size_t row,
                                          size_t column,
                                          void *user);

// Compares rows `a` and `b` in column `column`: negative, 0 or positive.
typedef int32_t (*VekaCompareFn)(size_t a, size_t b, size_t column, void *user);

// The size of a column after the person resized its table: its `width` in points, and its `weight` when it
// stretches (0 otherwise). Given back as the `width` and `weight` of its `VekaTableColumn`, they restore it
// (a stretched one: its `weight`; another one: its `width`).
typedef struct VekaTableColumnSize {
  float width;
  float weight;
} VekaTableColumnSize;

// Receives the sizes of the `count` columns of a table (valid during the call).
typedef void (*VekaTableColumnsFn)(struct VekaContext *cx,
                                   const struct VekaTableColumnSize *sizes,
                                   size_t count,
                                   void *user);

// What a scroll view shows of its content.
typedef struct VekaScrollGeometry {
  // How far the content has moved (positive: up or to the left).
  float offset_x;
  float offset_y;
  float content_width;
  float content_height;
  // The size of the view.
  float width;
  float height;
  // The bottom of the content is in view.
  bool at_bottom;
} VekaScrollGeometry;

// Receives the geometry of a scroll view (valid during the call).
typedef void (*VekaScrollGeometryFn)(struct VekaContext *cx,
                                     const struct VekaScrollGeometry *geometry,
                                     void *user);

// A button of a notification.
typedef struct VekaNotificationAction {
  // Given back to `veka_notifications_on_response`.
  const char *id;
  const char *title;
} VekaNotificationAction;

// A notification (`veka_notification_post_ex`). NULL strings are empty; `id` NULL makes one.
typedef struct VekaNotification {
  const char *id;
  const char *title;
  const char *subtitle;
  const char *body;
  const struct VekaNotificationAction *actions;
  size_t action_count;
  // Without the sound of the system.
  bool silent;
} VekaNotification;

// Called with the answer of the user to `veka_notifications_request_authorization`.
typedef void (*VekaAuthorizationFn)(bool granted, void *user);

// Called when the user clicks a notification (`action` NULL) or one of its buttons. The strings live
// during the call.
typedef void (*VekaNotificationResponseFn)(const char *notification, const char *action, void *user);

// Called with the URL (UTF-8, valid during the call) of a link clicked in a text.
typedef void (*VekaOpenUrlFn)(struct VekaContext *cx, const char *url, void *user);

// The button of a tip was clicked; `id` is the tip's (UTF-8, valid during the call).
typedef void (*VekaTipActionFn)(const char *id, void *user);

// A tip: its texts, its button and the rules that decide when it is shown. A field left to 0 or NULL is
// not used; `id` and `title` are required. The strings are copied.
typedef struct VekaTip {
  // Names the tip in the settings.
  const char *id;
  const char *title;
  const char *message;
  // A symbol.
  const char *image;
  // A button under the message, with `action`.
  const char *action_title;
  VekaTipActionFn action;
  void *user;
  // Shown once this event was donated `event_count` times (0 means 1).
  const char *event;
  uint32_t event_count;
  // True: a rule of yours does not pass yet.
  bool hidden;
  // Invalidated after this many launches (0: no limit).
  uint32_t max_display_count;
  // Not held back by `veka_tips_frequency`.
  bool ignores_frequency;
} VekaTip;

// Frees the `user` of an owned action.
typedef void (*VekaFreeFn)(void *user);

// Reçoit un `emit` qu'aucune vue du fichier n'écoute. `value` n'est valable que pendant l'appel
// (NULL pour un événement sans valeur).
typedef void (*VekaVkEventFn)(const char *view,
                              const char *event,
                              const struct VekaData *value,
                              void *user);

// Gets the value of a script in JSON, or NULL and why it failed. The texts are valid during the call.
typedef void (*VekaWebScriptFn)(const char *json, const char *error, void *user);

// Whether a page may go to `url` (valid during the call).
typedef bool (*VekaWebNavigateFn)(const char *url, void *user);

// An extension of a profile. The texts are valid during the call.
typedef struct VekaWebExtension {
  // For `veka_web_extension_enable` and `veka_web_extension_remove`.
  const char *id;
  const char *name;
  const char *version;
  // Why the engine refused it; NULL if it did not.
  const char *error;
  bool enabled;
} VekaWebExtension;

// Gets one extension.
typedef void (*VekaWebExtensionFn)(const struct VekaWebExtension *extension, void *user);

#define VEKA_UNIT_TOP_LEADING (VekaUnitPoint){ .x = 0.0, .y = 0.0 }

#define VEKA_UNIT_TOP (VekaUnitPoint){ .x = 0.5, .y = 0.0 }

#define VEKA_UNIT_TOP_TRAILING (VekaUnitPoint){ .x = 1.0, .y = 0.0 }

#define VEKA_UNIT_LEADING (VekaUnitPoint){ .x = 0.0, .y = 0.5 }

#define VEKA_UNIT_CENTER (VekaUnitPoint){ .x = 0.5, .y = 0.5 }

#define VEKA_UNIT_TRAILING (VekaUnitPoint){ .x = 1.0, .y = 0.5 }

#define VEKA_UNIT_BOTTOM_LEADING (VekaUnitPoint){ .x = 0.0, .y = 1.0 }

#define VEKA_UNIT_BOTTOM (VekaUnitPoint){ .x = 0.5, .y = 1.0 }

#define VEKA_UNIT_BOTTOM_TRAILING (VekaUnitPoint){ .x = 1.0, .y = 1.0 }

#ifdef __cplusplus
extern "C" {
#endif // __cplusplus

// Le message de la dernière erreur sur ce fil, ou NULL. Valable jusqu'à la prochaine erreur.
const char *veka_last_error(void);

// Efface la dernière erreur.
void veka_clear_error(void);

// La version de Veka (« 0.1.0 »).
const char *veka_version(void);

// What a screen reader says for the view instead of its content: name an icon-only button by its action.
struct VekaElement *veka_accessibility_label(struct VekaElement *element,
                                             const char *label);

// What using the view does, said after its label ("Moves the file to the Trash").
struct VekaElement *veka_accessibility_hint(struct VekaElement *element, const char *hint);

// The value said after the label ("50 %"), when the view's own does not say it well.
struct VekaElement *veka_accessibility_value(struct VekaElement *element, const char *value);

// Adds traits (`VEKA_TRAIT_HEADER | …`) to what the view says it is.
struct VekaElement *veka_accessibility_add_traits(struct VekaElement *element, uint32_t traits);

// Removes traits from what the view says it is.
struct VekaElement *veka_accessibility_remove_traits(struct VekaElement *element, uint32_t traits);

// Hides the view and what it holds from screen readers (a decoration).
struct VekaElement *veka_accessibility_hidden(struct VekaElement *element, bool hidden);

// Makes the view one element for screen readers.
struct VekaElement *veka_accessibility_element(struct VekaElement *element,
                                               enum VekaAccessibilityChildren children);

// An action a screen reader offers for the view in its menu ("Delete"). `callback` and `user` stay valid
// as long as the interface.
struct VekaElement *veka_accessibility_action(struct VekaElement *element,
                                              const char *name,
                                              VekaActionFn callback,
                                              void *user);

// What a swipe up or down does on the view: it becomes adjustable, as a slider.
struct VekaElement *veka_accessibility_adjustable_action(struct VekaElement *element,
                                                         VekaAdjustFn callback,
                                                         void *user);

// The order in which screen readers go through views of the same container: the higher first.
struct VekaElement *veka_accessibility_sort_priority(struct VekaElement *element, double priority);

// Makes the view a heading of `level` (1 to 6; 0: unspecified).
struct VekaElement *veka_accessibility_heading(struct VekaElement *element, uint32_t level);

// A name for tests and automation, never said.
struct VekaElement *veka_accessibility_identifier(struct VekaElement *element,
                                                  const char *identifier);

// Plugs screen readers into the host's window: its `HWND` on Windows (forward `WM_GETOBJECT` to
// `veka_host_handle_wm_getobject`), its `NSView` on macOS. `x`, `y`: where Veka's area is in that window,
// in points. Call it once, before the window is first focused if possible. Nothing on other systems.
int32_t veka_host_set_native_window(struct VekaHost *host,
                                    void *native,
                                    float x,
                                    float y);

// Answers `WM_GETOBJECT` of the host's window (Windows): `true` and `*result` to return from the window
// procedure, `false` to give the message to `DefWindowProc`.
bool veka_host_handle_wm_getobject(struct VekaHost *host,
                                   size_t wparam,
                                   ptrdiff_t lparam,
                                   ptrdiff_t *result);

// Writes up to `capacity` nodes of Veka's tree for screen readers in `out` (NULL to count them) and
// returns how many there are. A view the host shows over its own takes a click of the screen reader with
// `veka_host_event`.
size_t veka_host_accessibility_nodes(struct VekaHost *host,
                                     struct VekaAccessNode *out,
                                     size_t capacity);

// Gives a role to `element` (consumed), usually a `veka_button` for `veka_alert`: a destructive button
// is drawn in red.
struct VekaElement *veka_button_role(struct VekaElement *element,
                                     enum VekaButtonRole role);

// An alert over the window while `is_presented` (a boolean state) is true: `title`, an optional
// `message` (NULL for none) and the `count` `buttons` (consumed; an « OK » when there are none).
// A click on a button closes the alert, then runs the button; Enter runs the default button and Escape
// the `Cancel` one. `element` is consumed.
struct VekaElement *veka_alert(struct VekaElement *element,
                               const char *title,
                               struct VekaState *is_presented,
                               struct VekaElement *const *buttons,
                               size_t count,
                               const char *message);

// A dialog that asks to confirm an action, as `veka_alert` but with the buttons one under the other
// and the `Cancel` one last. `title_visible` false hides the title.
struct VekaElement *veka_confirmation_dialog(struct VekaElement *element,
                                             const char *title,
                                             bool title_visible,
                                             struct VekaState *is_presented,
                                             struct VekaElement *const *buttons,
                                             size_t count,
                                             const char *message);

struct VekaAnimation veka_animation_linear(float duration);

struct VekaAnimation veka_animation_ease_in(float duration);

struct VekaAnimation veka_animation_ease_out(float duration);

struct VekaAnimation veka_animation_ease_in_out(float duration);

struct VekaAnimation veka_animation_circ_ease_in(float duration);

struct VekaAnimation veka_animation_circ_ease_out(float duration);

struct VekaAnimation veka_animation_circ_ease_in_out(float duration);

// Bézier cubique, comme `cubic-bezier(x1, y1, x2, y2)` en CSS.
struct VekaAnimation veka_animation_timing_curve(float x1,
                                                 float y1,
                                                 float x2,
                                                 float y2,
                                                 float duration);

// Ressort : `response` = période (s), `damping_fraction` = 1 sans rebond.
struct VekaAnimation veka_animation_spring(float response, float damping_fraction);

// Ressort aux paramètres physiques.
struct VekaAnimation veka_animation_interpolating_spring(float mass,
                                                         float stiffness,
                                                         float damping);

// Le ressort sans rebond (l'animation par défaut).
struct VekaAnimation veka_animation_smooth(void);

// Un ressort au léger rebond.
struct VekaAnimation veka_animation_snappy(void);

// Un ressort au rebond visible.
struct VekaAnimation veka_animation_bouncy(void);

// Commence après `seconds`.
struct VekaAnimation veka_animation_delay(struct VekaAnimation animation, float seconds);

// Multiplie la vitesse.
struct VekaAnimation veka_animation_speed(struct VekaAnimation animation, float speed);

// Joue `count` fois en tout.
struct VekaAnimation veka_animation_repeat(struct VekaAnimation animation,
                                           uint32_t count,
                                           bool autoreverse);

// Joue sans fin.
struct VekaAnimation veka_animation_repeat_forever(struct VekaAnimation animation,
                                                   bool autoreverse);

// Appelle `f` : ce que changent les états modifiés dedans s'anime avec `animation` (layout,
// couleurs, opacité, entrées et sorties). Comme `withAnimation` de SwiftUI.
void veka_with_animation(struct VekaContext *_cx,
                         struct VekaAnimation animation,
                         VekaWithFn f,
                         void *user);

// Aucun effet.
struct VekaTransition *veka_transition_identity(void);

// Le fondu (la transition par défaut).
struct VekaTransition *veka_transition_opacity(void);

// Grandit depuis l'échelle `from` (0 : depuis rien).
struct VekaTransition *veka_transition_scale(float from);

// Entre par le bord de début, sort par celui de fin.
struct VekaTransition *veka_transition_slide(void);

// Entre et sort par `edge`.
struct VekaTransition *veka_transition_move(enum VekaEdge edge);

// Entre par `from`, sort par le bord opposé, en fondu.
struct VekaTransition *veka_transition_push(enum VekaEdge from);

// Décalée de (x, y) points quand elle est absente.
struct VekaTransition *veka_transition_offset(float x, float y);

// Floue quand elle est absente (rendu par un fondu pour l'instant).
struct VekaTransition *veka_transition_blur(float radius);

// Out of the control marked `veka_matched_transition_source(…, source_id)`, and back into it.
struct VekaTransition *veka_transition_zoom(const char *source_id);

// Les deux à la fois (les deux sont consommées).
struct VekaTransition *veka_transition_combined(struct VekaTransition *a, struct VekaTransition *b);

// Une transition pour l'entrée, une autre pour la sortie (les deux sont consommées).
struct VekaTransition *veka_transition_asymmetric(struct VekaTransition *insertion,
                                                  struct VekaTransition *removal);

// Libère une transition donnée à personne.
void veka_transition_free(struct VekaTransition *t);

// Opacité (0 à 1), animable.
struct VekaElement *veka_opacity(struct VekaElement *element, float opacity);

// Décale le dessin sans changer le layout, animable.
struct VekaElement *veka_offset(struct VekaElement *element, float x, float y);

// Agrandit le dessin autour de son centre, animable.
struct VekaElement *veka_scale_effect(struct VekaElement *element, float scale);

// Comme `veka_scale_effect`, un facteur par axe.
struct VekaElement *veka_scale_effect_xy(struct VekaElement *element, float x, float y);

// Tourne le dessin autour de son centre (degrés, sens horaire), animable.
struct VekaElement *veka_rotation_effect(struct VekaElement *element, float degrees);

// Anime le contenu avec `*animation` chaque fois que `value` change. `animation` NULL : ne pas
// animer, même dans un `veka_with_animation`.
struct VekaElement *veka_animation(struct VekaElement *element,
                                   const struct VekaAnimation *animation,
                                   int64_t value);

// Comment le contenu entre et sort pendant une animation. La transition est consommée.
struct VekaElement *veka_transition(struct VekaElement *element, struct VekaTransition *transition);

// Relie le contenu aux vues de même `id` : quand l'une disparaît et que l'autre apparaît dans la
// même animation, la nouvelle part de la place de l'ancienne.
struct VekaElement *veka_matched_geometry_effect(struct VekaElement *element, const char *id);

// The control a panel comes out of: the panel has `veka_transition_zoom(id)`, grows out of the control when
// it enters, and goes back into it when it leaves.
struct VekaElement *veka_matched_transition_source(struct VekaElement *element,
                                                   const char *id);

// L'identité de l'élément parmi ses frères (comme `.id()` en Rust) : une ligne garde son état et
// ses animations quand la liste change, et entre ou sort seule avec sa transition.
struct VekaElement *veka_id(struct VekaElement *element,
                            int64_t id);

// Anime le contenu même si le système demande de réduire les animations.
struct VekaElement *veka_ignore_reduce_motion(struct VekaElement *element);

// Appelle `callback` quand les animations du contenu sont finies.
struct VekaElement *veka_on_animation_end(struct VekaElement *element,
                                          VekaActionFn callback,
                                          void *user);

// Une timeline vide (vitesse 1, sans boucle).
struct VekaTimeline *veka_timeline_new(void);

// Ajoute une image clé à la piste `track` (créée au besoin) : `value` à `time` secondes, `curve`
// adoucissant le segment qui part de cette clé.
void veka_timeline_key(struct VekaTimeline *t,
                       const char *track,
                       float time,
                       float value,
                       enum VekaCurve curve);

// Un événement nommé à `time` secondes (voir `veka_timeline_on_event`).
void veka_timeline_event(struct VekaTimeline *t, float time, const char *name);

// La durée en secondes (0 : jusqu'à la dernière clé ou au dernier événement).
void veka_timeline_length(struct VekaTimeline *t, float seconds);

// Recommence au début une fois au bout.
void veka_timeline_looping(struct VekaTimeline *t, bool looping);

// Multiplie la vitesse de lecture.
void veka_timeline_speed(struct VekaTimeline *t, float speed);

void veka_timeline_free(struct VekaTimeline *t);

// Un état timeline (créé la première fois avec une copie de `*timeline`, retrouvé ensuite), comme
// les autres `veka_state_new_*`. `autoplay` : lancé dès sa création.
struct VekaState *veka_state_new_timeline(struct VekaContext *_cx,
                                          const struct VekaTimeline *timeline,
                                          bool autoplay);

// Lance (ou reprend) la lecture ; arrivée au bout, elle repart du début.
void veka_timeline_play(struct VekaContext *_cx, struct VekaState *s);

void veka_timeline_pause(struct VekaContext *_cx, struct VekaState *s);

// Met en pause et revient au début.
void veka_timeline_stop(struct VekaContext *_cx, struct VekaState *s);

// Va à `time` secondes.
void veka_timeline_seek(struct VekaContext *_cx, struct VekaState *s, float time);

// Change de sens depuis l'instant présent.
void veka_timeline_reverse(struct VekaContext *_cx, struct VekaState *s);

// La valeur de la piste `track` à l'instant présent (0 si elle n'existe pas).
float veka_timeline_value(struct VekaContext *_cx, struct VekaState *s, const char *track);

// L'instant présent, en secondes.
float veka_timeline_time(struct VekaContext *_cx, struct VekaState *s);

bool veka_timeline_is_playing(struct VekaContext *_cx, struct VekaState *s);

// Appelle `callback` pour chaque événement franchi pendant la lecture. Peut être rappelée à chaque
// `body` (la dernière fonction donnée est gardée).
void veka_timeline_on_event(struct VekaContext *_cx,
                            struct VekaState *s,
                            VekaEventFn callback,
                            void *user);

// Goes through `phase_count` phases, as `.phaseAnimator(_:trigger:)`: `content` draws `element` (consumed)
// for each phase, and Veka animates from one to the next with `animation` (NULL: `smooth`). With
// `has_trigger`, each change of `trigger` plays the phases once, from the first back to it; without, they
// loop as long as the view is shown. `user` must stay valid while the view exists.
struct VekaElement *veka_phase_animator(struct VekaElement *element,
                                        size_t phase_count,
                                        bool has_trigger,
                                        int64_t trigger,
                                        const struct VekaAnimation *animation,
                                        VekaPhaseContentFn content,
                                        void *user);

// Crée une application vide.
struct VekaApp *veka_app_new(void);

// Ajoute une fenêtre de `width` × `height` points. Renvoie 0, ou -1 en cas d'erreur.
int32_t veka_app_add_window(struct VekaApp *app,
                            const char *title,
                            float width,
                            float height,
                            VekaSetupFn setup,
                            VekaBodyFn body,
                            void *user);

// Réglages par défaut : 480 × 320, redimensionnable, décoration du système.
struct VekaWindowDesc veka_window_desc_default(const char *title);

// Ajoute une fenêtre avec tous ses réglages. Renvoie 0, ou -1 en cas d'erreur.
int32_t veka_app_add_window_ex(struct VekaApp *app,
                               const struct VekaWindowDesc *desc,
                               VekaSetupFn setup,
                               VekaBodyFn body,
                               void *user);

// Déclare une fenêtre sans l'ouvrir, sous le nom `id` (comme `Window(id:)` de SwiftUI). Elle
// s'ouvre par `veka_open_window(id)`, et passe devant si elle est déjà ouverte. Renvoie 0, ou -1 en
// cas d'erreur.
int32_t veka_app_window_group(struct VekaApp *app,
                              const char *id,
                              const struct VekaWindowDesc *desc,
                              VekaSetupFn setup,
                              VekaBodyFn body,
                              void *user);

// Skips a rule of the Veka Guidelines (`"VG-SPACING-01"`, UTF-8, copied) in Veka Design Check, which
// runs in debug builds of Veka and prints its warnings in the console. Returns 0, or -1 on error.
int32_t veka_app_design_allow(struct VekaApp *app,
                              const char *rule);

// Declares the settings window of the app, as SwiftUI's `Settings` scene: the « Settings… » command
// (Command or Ctrl + comma) opens it, and `veka_open_window("settings")` too. Returns 0, or -1 on error.
int32_t veka_app_settings(struct VekaApp *app,
                          VekaSetupFn setup,
                          VekaBodyFn body,
                          void *user);

// An ordinary window: `VEKA_WINDOW_LEVEL_NORMAL`, takes the keyboard, in the task switcher, visible, where
// the system puts it.
struct VekaShellWindow veka_shell_window_default(void);

// Adds a window opened at launch, as `veka_app_add_window_ex`, with a name and the settings of a dock or a
// bar. `veka_set_window_frame`, `veka_hide_window`, `veka_show_window` and `veka_open_window` know it by
// `id`. Returns 0, or -1 on error.
int32_t veka_app_add_shell_window(struct VekaApp *app,
                                  const char *id,
                                  const struct VekaWindowDesc *desc,
                                  const struct VekaShellWindow *shell,
                                  VekaSetupFn setup,
                                  VekaBodyFn body,
                                  void *user);

// Shows the window named `id` again after `veka_hide_window`, or opens it. Call it in an action. Returns 0,
// or -1 on error.
int32_t veka_show_window(const char *id);

// Hides the window named `id` without closing it: its views keep their states. Call it in an action.
// Returns 0, or -1 on error.
int32_t veka_hide_window(const char *id);

// Moves and sizes the content of the open window named `id`, in points from the main screen's top-left
// corner. Call it in an action. Returns 0, or -1 on error.
int32_t veka_set_window_frame(const char *id,
                              float x,
                              float y,
                              float width,
                              float height);

// Captures the screen behind the window named `id`, a transparent one, while it shows: its glass, its Abstract
// Waves and its blurred materials bend it. Off by default. macOS asks the user for the permission to record the
// screen (macOS 12.3 or later). On Windows, nothing is asked, but the window is missing from the screenshots and
// from a shared screen. `veka_behind_window` needs none of this, when the app has the picture. Call it in an action
// or once the window is open (`veka_on_appear`). Returns 0, or -1 on error.
int32_t veka_capture_behind_window(const char *id,
                                   bool capture);

// Writes the screens of the computer to `out`, the main one first, at most `capacity`, and gives how many
// there are. `out` may be NULL to count them. Known once the app exists; a view that calls it is built again
// when they change. On the main thread.
size_t veka_screens(struct VekaScreen *out,
                    size_t capacity);

// Calls `f(user)` when the screens change: one plugged in or unplugged, another resolution or scale, a
// taskbar that moves. Read them with `veka_screens`. Returns 0, or -1 on error.
int32_t veka_app_on_screens_change(struct VekaApp *app,
                                   VekaScreensFn f,
                                   void *user);

// As `veka_set_window_frame`, onto the screen whose id is `screen` (`VekaScreen.id`): the frame is in the
// coordinates of that screen's rectangle. Returns 0, or -1 if there is no such screen.
int32_t veka_set_window_frame_on(const char *id,
                                 const char *screen,
                                 float x,
                                 float y,
                                 float width,
                                 float height);

// The system's handle of the open window named `id`: its `HWND` on Windows, its `NSView*` on macOS. For what
// Veka does not do itself: an app bar, a thumbnail of DWM. NULL if it is not open, or off the main thread. The
// window stays Veka's: do not destroy it, nor replace its procedure.
void *veka_window_native_handle(const char *id);

// The GPU that draws the open window named `id`: the LUID of its adapter on Windows (`HighPart` in the high 32
// bits), the `registryID` of its device on macOS. The textures of a live image must come from it. 0 if the
// window is not open.
uint64_t veka_window_gpu(const char *id);

// Ouvre la fenêtre déclarée sous le nom `id` (`veka_app_window_group`, ou `window` d'un `.vk`), ou
// la passe devant si elle est déjà ouverte. À appeler dans une action. Renvoie 0, ou -1 en cas
// d'erreur.
int32_t veka_open_window(const char *id);

// Ferme la fenêtre de la vue en cours (`dismissWindow()` de SwiftUI). À appeler dans une action.
void veka_dismiss_window(void);

// Ferme la fenêtre déclarée sous le nom `id`, si elle est ouverte. Renvoie 0, ou -1 en cas d'erreur.
int32_t veka_dismiss_window_id(const char *id);

// Ouvre les fenêtres et bloque jusqu'à la fermeture de la dernière. Libère `app`.
// Renvoie 0, ou 1 en cas d'erreur (voir `veka_last_error`).
int32_t veka_app_run(struct VekaApp *app);

// Libère une application qui n'a pas été lancée.
void veka_app_free(struct VekaApp *app);

// Sets whether the app shows in the Dock, as `NSApplication.ActivationPolicy`. No effect outside macOS.
// Returns 0, or -1 on error.
int32_t veka_app_activation_policy(struct VekaApp *app,
                                   enum VekaActivationPolicy policy);

// An image fetched from `url`: a spinning wheel until it is there, then the image at its size. `scale` is
// its pixels to a point (2 for a Retina picture; 0 means 1).
struct VekaElement *veka_async_image(const char *url,
                                     float scale);

// Like `veka_async_image`, with `animation` for its arrival (the image fades in).
struct VekaElement *veka_async_image_animated(const char *url,
                                              float scale,
                                              struct VekaAnimation animation);

// An image fetched from `url` whose phases `content` builds, each time it changes. `animated` uses
// `animation` for the arrival (give the image a `veka_transition`). `user` must stay valid while the view
// exists.
struct VekaElement *veka_async_image_phases(const char *url,
                                            float scale,
                                            bool animated,
                                            struct VekaAnimation animation,
                                            VekaAsyncImageFn content,
                                            void *user);

// The function that fetches the images of `veka_async_image`, for a host that downloads them itself.
// NULL: the system downloads them again.
void veka_set_image_fetcher(VekaImageFetchFn fetch,
                            void *user);

// Answers `request` (consumed) with the `len` bytes of a PNG or JPEG image at `data`, from any thread.
void veka_image_request_finish(struct VekaImageRequest *request,
                               const uint8_t *data,
                               size_t len);

// Answers `request` (consumed) with an error (UTF-8; NULL: "failed"), from any thread.
void veka_image_request_fail(struct VekaImageRequest *request, const char *error);

// The most memory the loaded images may take, in bytes (64 MB at first): beyond, the ones shown the
// longest ago are forgotten.
void veka_image_cache_limit(size_t bytes);

// Forgets every loaded image: the views fetch them again.
void veka_image_cache_clear(void);

// Forgets the image of `url` (UTF-8): the views that show it fetch it again.
void veka_image_reload(const char *url);

// A solid stroke `width` points wide, with butt ends and miter corners.
struct VekaStrokeStyle veka_stroke_style(float width);

// An empty path, to build with `veka_path_move_to`, `veka_path_line_to`… Free it with `veka_path_free`.
struct VekaPath *veka_path_new(void);

// Starts a new figure at (`x`, `y`).
void veka_path_move_to(struct VekaPath *path, float x, float y);

// A straight line to (`x`, `y`).
void veka_path_line_to(struct VekaPath *path, float x, float y);

// A quadratic curve to (`x`, `y`), pulled towards (`cx`, `cy`).
void veka_path_quad_to(struct VekaPath *path, float cx, float cy, float x, float y);

// A cubic curve to (`x`, `y`), with the controls (`c1x`, `c1y`) and (`c2x`, `c2y`).
void veka_path_cubic_to(struct VekaPath *path,
                        float c1x,
                        float c1y,
                        float c2x,
                        float c2y,
                        float x,
                        float y);

// An arc of the circle of center (`x`, `y`), from `start` to `end` degrees (0 to the right, clockwise
// on screen), joined by a line to where the path was.
void veka_path_arc(struct VekaPath *path,
                   float x,
                   float y,
                   float radius,
                   float start,
                   float end);

// Closes the current figure with a line to its start.
void veka_path_close(struct VekaPath *path);

// Adds the figures of `other` (not freed) to `path`: holes with `VEKA_FILL_RULE_EVEN_ODD`.
void veka_path_append(struct VekaPath *path, const struct VekaPath *other);

// A rectangle.
struct VekaPath *veka_path_rect(float x, float y, float width, float height);

// A rectangle with round corners of `radius`.
struct VekaPath *veka_path_rounded_rect(float x, float y, float width, float height, float radius);

// The ellipse inside a rectangle.
struct VekaPath *veka_path_ellipse(float x, float y, float width, float height);

// A circle of center (`x`, `y`).
struct VekaPath *veka_path_circle(float x, float y, float radius);

// Frees a path (NULL does nothing). What was drawn with it stays.
void veka_path_free(struct VekaPath *path);

// A view that draws with `draw(ctx, width, height, user)` each time it is laid out (its size changed,
// a state changed). It takes the space it is offered. `user` must stay valid while the view exists.
struct VekaElement *veka_canvas(VekaCanvasFn draw,
                                void *user);

// Fills the inside of `path` with `color`.
void veka_canvas_fill(struct VekaCanvasCtx *ctx,
                      const struct VekaPath *path,
                      struct VekaColor color,
                      enum VekaFillRule rule);

// Fills the inside of `path` with `paint` (a token or a gradient; consumed).
void veka_canvas_fill_paint(struct VekaCanvasCtx *ctx,
                            const struct VekaPath *path,
                            struct VekaPaint *paint,
                            enum VekaFillRule rule);

// Strokes `path` with `color` (`style` NULL: a solid line of 1 point).
void veka_canvas_stroke(struct VekaCanvasCtx *ctx,
                        const struct VekaPath *path,
                        struct VekaColor color,
                        const struct VekaStrokeStyle *style);

// Strokes `path` with `paint` (a token or a gradient; consumed).
void veka_canvas_stroke_paint(struct VekaCanvasCtx *ctx,
                              const struct VekaPath *path,
                              struct VekaPaint *paint,
                              const struct VekaStrokeStyle *style);

// Draws `text` in the canvas's font and color, its top left corner at (`x`, `y`).
void veka_canvas_text(struct VekaCanvasCtx *ctx, const char *text, float x, float y);

// Draws `text` `size` points high (0: the canvas's size) in `color`.
void veka_canvas_text_styled(struct VekaCanvasCtx *ctx,
                             const char *text,
                             float x,
                             float y,
                             float size,
                             struct VekaColor color);

// The width and height `text` takes in the canvas's font, in `width` and `height` (either may be NULL).
void veka_canvas_measure_text(struct VekaCanvasCtx *ctx,
                              const char *text,
                              float *width,
                              float *height);

// Draws the part (`u0`, `v0`)–(`u1`, `v1`) (0 to 1) of a host texture in the rectangle, sampled with
// `filter`.
void veka_canvas_texture(struct VekaCanvasCtx *ctx,
                         const struct VekaTexture *texture,
                         float x,
                         float y,
                         float width,
                         float height,
                         float u0,
                         float v0,
                         float u1,
                         float v1,
                         enum VekaFilter filter);

// As `veka_canvas_texture`, its colors multiplied by `tint` (a white sprite takes the tint's color;
// white leaves it as it is).
void veka_canvas_texture_tinted(struct VekaCanvasCtx *ctx,
                                const struct VekaTexture *texture,
                                float x,
                                float y,
                                float width,
                                float height,
                                float u0,
                                float v0,
                                float u1,
                                float v1,
                                enum VekaFilter filter,
                                struct VekaColor tint);

// Only what falls inside the rectangle is drawn after this (until the end of the layer).
void veka_canvas_clip(struct VekaCanvasCtx *ctx, float x, float y, float width, float height);

// Moves what is drawn after this.
void veka_canvas_translate(struct VekaCanvasCtx *ctx, float x, float y);

// Scales what is drawn after this, from the origin.
void veka_canvas_scale(struct VekaCanvasCtx *ctx, float x, float y);

// Rotates what is drawn after this around the origin, by `degrees` clockwise on screen.
void veka_canvas_rotate(struct VekaCanvasCtx *ctx, float degrees);

// Multiplies the opacity of what is drawn after this.
void veka_canvas_opacity(struct VekaCanvasCtx *ctx, float opacity);

// Opens a layer: the transforms, clips and opacity set until `veka_canvas_end_layer` stop there, and
// what is drawn in it is composited once with `opacity` (1: no group, only the scope).
void veka_canvas_begin_layer(struct VekaCanvasCtx *ctx,
                             float opacity);

// Closes the layer of the last `veka_canvas_begin_layer`.
void veka_canvas_end_layer(struct VekaCanvasCtx *ctx);

// The default style: no area, no rule, automatic range, 4 grid intervals with labels, lines of 2.
struct VekaChartStyle veka_chart_style(void);

// A line chart of `count` series (copied; at least one), drawn with `style` (NULL: the default).
//
// # Safety
// `series` points to `count` series whose `values` point to `count` floats each; `style` is NULL or
// valid.
struct VekaElement *veka_chart(const struct VekaChartSeries *series,
                               size_t count,
                               const struct VekaChartStyle *style);

// As `veka_chart`, with the sample under the pointer in `selection` (an int state, -1 for none; NULL:
// kept by the chart), and `tooltip` to mark it with its values (`veka_chart` does).
//
// # Safety
// As `veka_chart`; `selection` is NULL or an int state.
struct VekaElement *veka_chart_ex(const struct VekaChartSeries *series,
                                  size_t count,
                                  const struct VekaChartStyle *style,
                                  struct VekaState *selection,
                                  bool tooltip);

// The default options: both axes, grid, legend, automatic range.
struct VekaMarksChartOptions veka_marks_chart_options(void);

// A chart of `count` marks (copied), drawn with `options` (NULL: the default).
//
// # Safety
// `marks` points to `count` marks with NULL or valid strings; `options` is NULL or valid, its
// `x_selection` NULL or a string state.
struct VekaElement *veka_marks_chart(const struct VekaMark *marks,
                                     size_t count,
                                     const struct VekaMarksChartOptions *options);

// The text of the clipboard (`""` when it has none). Valid until the next call.
const char *veka_clipboard_text(void);

// Puts `text` on the clipboard.
void veka_clipboard_set_text(const char *text);

// Puts `text` (may be NULL) and `len` bytes of `data` of `kind` on the clipboard. Other apps see the text;
// those that know `kind` read the data with `veka_clipboard_data`.
void veka_clipboard_set(const char *text,
                        const char *kind,
                        const uint8_t *data,
                        size_t len);

// The data of `kind` on the clipboard and its length in `len`, or NULL when there is none. Valid until
// the next call.
const uint8_t *veka_clipboard_data(const char *kind,
                                   size_t *len);

// Un point quelconque (`VEKA_UNIT_CENTER`… pour les points usuels).
struct VekaUnitPoint veka_unit_point(float x, float y);

// Une couleur unie.
struct VekaPaint *veka_solid(struct VekaColor color);

// Un jeton du thème par son nom (`"Accent"`, `"Foreground"`, `"Marque.Fond"`…). Un jeton inconnu
// s'affiche en magenta.
struct VekaPaint *veka_token(const char *name, enum VekaHierarchy hierarchy);

// Dégradé linéaire de `from` à `to`, couleurs réparties régulièrement.
struct VekaPaint *veka_linear_gradient(const struct VekaColor *colors,
                                       size_t count,
                                       struct VekaUnitPoint from,
                                       struct VekaUnitPoint to);

// Dégradé radial autour de `center`, rayons en points.
struct VekaPaint *veka_radial_gradient(const struct VekaColor *colors,
                                       size_t count,
                                       struct VekaUnitPoint center,
                                       float start_radius,
                                       float end_radius);

// Dégradé elliptique : rayons en fraction de la demi-taille de la forme (0 à 1).
struct VekaPaint *veka_elliptical_gradient(const struct VekaColor *colors,
                                           size_t count,
                                           struct VekaUnitPoint center,
                                           float start_fraction,
                                           float end_fraction);

// Dégradé angulaire autour de `center` : angles en degrés, sens horaire depuis la droite.
struct VekaPaint *veka_angular_gradient(const struct VekaColor *colors,
                                        size_t count,
                                        struct VekaUnitPoint center,
                                        float start_angle,
                                        float end_angle);

// Dégradé maillé de `width` × `height` points (au moins 2 × 2), couleurs ligne par ligne.
// `positions` peut être NULL : grille régulière.
struct VekaPaint *veka_mesh_gradient(size_t width,
                                     size_t height,
                                     const struct VekaUnitPoint *positions,
                                     const struct VekaColor *colors);

// Remplace les arrêts d'un dégradé (pour y mettre des jetons ou des positions libres). Pour un
// dégradé maillé, les couleurs des points dans l'ordre (les positions des arrêts sont ignorées).
// `paint` est consommé ; renvoie la peinture modifiée, ou NULL.
struct VekaPaint *veka_paint_stops(struct VekaPaint *paint,
                                   const struct VekaStop *stops,
                                   size_t count);

// Choisit l'espace d'interpolation d'un dégradé. `paint` est consommé ; renvoie la peinture
// modifiée (inchangée si ce n'est pas un dégradé).
struct VekaPaint *veka_paint_space(struct VekaPaint *paint, enum VekaColorSpace space);

// Une copie de la peinture (qui, elle, n'est pas consommée).
struct VekaPaint *veka_paint_copy(const struct VekaPaint *paint);

// Libère une peinture qui n'a été donnée à personne.
void veka_paint_free(struct VekaPaint *paint);

// Remplit une forme avec une peinture (consommée).
struct VekaElement *veka_fill_paint(struct VekaElement *element, struct VekaPaint *paint);

// Contour d'une forme avec une peinture (consommée).
struct VekaElement *veka_stroke_paint(struct VekaElement *element,
                                      struct VekaPaint *paint,
                                      float line_width);

// Couleur du texte et des formes non remplies du contenu (peinture consommée).
struct VekaElement *veka_foreground_paint(struct VekaElement *element, struct VekaPaint *paint);

// Couleur d'accent du contenu (peinture consommée).
struct VekaElement *veka_tint_paint(struct VekaElement *element, struct VekaPaint *paint);

// Fond derrière le contenu (peinture consommée).
struct VekaElement *veka_background_paint(struct VekaElement *element, struct VekaPaint *paint);

// Applique un thème au contenu. Le thème n'est pas consommé.
struct VekaElement *veka_theme(struct VekaElement *element, const struct VekaTheme *theme);

// Force le mode clair ou sombre du contenu (sinon : celui du système).
struct VekaElement *veka_color_scheme(struct VekaElement *element, enum VekaColorScheme scheme);

// Ajoute `amount` (-1 à 1) à chaque composante des couleurs du contenu.
struct VekaElement *veka_brightness(struct VekaElement *element, float amount);

// Contraste du contenu (1 = inchangé).
struct VekaElement *veka_contrast(struct VekaElement *element, float amount);

// Saturation du contenu (0 = gris, 1 = inchangé).
struct VekaElement *veka_saturation(struct VekaElement *element, float amount);

// Rotation de teinte du contenu, en degrés.
struct VekaElement *veka_hue_rotation(struct VekaElement *element, float amount);

// Niveaux de gris (0 = inchangé, 1 = entièrement gris).
struct VekaElement *veka_grayscale(struct VekaElement *element, float amount);

// Un thème vide : tout jeton absent vient de `parent` (qui peut être NULL), puis de Veka.
// Le parent est copié : le modifier ensuite ne change pas ce thème.
struct VekaTheme *veka_theme_new(const char *name, const struct VekaTheme *parent);

// Valeur d'un jeton en mode clair et en mode sombre (`dark` NULL : la même). Les peintures sont
// consommées. Renvoie 0, ou -1 en cas d'erreur.
int32_t veka_theme_set_color(struct VekaTheme *theme,
                             const char *token,
                             struct VekaPaint *light,
                             struct VekaPaint *dark);

// Une mesure de design du thème (`"CornerRadius.Card"`…). Renvoie 0, ou -1 en cas d'erreur.
int32_t veka_theme_set_metric(struct VekaTheme *theme, const char *name, float value);

// Libère un thème. Les éléments qui l'utilisent gardent leur copie.
void veka_theme_free(struct VekaTheme *theme);

// The menus of the app on `element` (consumed), its root view: the `count` items (consumed) are
// `veka_command_menu` and `veka_command_group`. The menu bar of macOS shows them, `veka_title_bar` draws
// them on Windows, `veka_menu_bar` anywhere.
struct VekaElement *veka_commands(struct VekaElement *element,
                                  struct VekaElement *const *items,
                                  size_t count);

// A menu of the app, after the View menu. Its `count` lines (consumed) are made as those of `veka_menu`:
// `veka_button` (with `veka_keyboard_shortcut`), `veka_toggle`, `veka_menu`, `veka_picker`, `veka_divider`.
struct VekaElement *veka_command_menu(const char *title,
                                      struct VekaElement *const *items,
                                      size_t count);

// Lines (`count`, consumed) put in a standard menu: instead of the group `placement`, before or after it.
struct VekaElement *veka_command_group(enum VekaCommandGroupPosition position,
                                       enum VekaCommandGroupPlacement placement_,
                                       struct VekaElement *const *items,
                                       size_t count);

// The menus of the `veka_commands` around, drawn by Veka as a bar of titles: a click opens a menu, Alt +
// its first letter or F10 too.
struct VekaElement *veka_menu_bar(void);

// The name of the app in its menus (« About Notes », « Quit Notes »). By default, the name of the program.
void veka_set_app_name(const char *name);

// The menu bar of the host's view, as JSON, for a host that shows it itself (the menu bar of its own
// window, or of macOS): `{"menus":[{"title":"File","role":"file","items":[…]}]}`, each line
// `{"type":"action","id":3,"title":"Open…","shortcut":"ctrl+o","enabled":true,"checked":null,"standard":null}`,
// `"submenu"` (with `items`), `"header"` or `"separator"`. `mac`: the menus of macOS (the menu of the app,
// Window), else those of Windows. Ask again before showing it: checks and disabled lines are those of
// now. Valid until the next call; NULL on error.
const char *veka_host_menu_bar(struct VekaHost *host,
                               bool mac);

// Runs the line `id` of the last `veka_host_menu_bar`. Returns 0, 1 when the line asks the app to quit
// (« Exit »: the host closes), or -1 on error. A line of a window command (« Minimize ») goes to the
// callback of `veka_host_set_window_command_callback`.
int32_t veka_host_perform_menu_item(struct VekaHost *host,
                                    uint32_t id);

// Un interrupteur avec un libellé (NULL : aucun), relié à un état booléen.
struct VekaElement *veka_toggle(const char *title, struct VekaState *is_on);

// Une glissière reliée à un état nombre, de `min` à `max` ; `step` > 0 la fait aller de pas en pas.
struct VekaElement *veka_slider(struct VekaState *value,
                                double min,
                                double max,
                                double step);

// The slider `element` (from `veka_slider`) also lets its value be typed (`on`): a click that does not move
// opens a number field in its place (Enter or a click elsewhere keeps the value typed, Escape goes back);
// dragging still moves the knob.
struct VekaElement *veka_slider_exact_entry(struct VekaElement *element,
                                            bool on);

// The toggle `element` (from `veka_toggle`) is neither on nor off (`mixed`): the knob in the middle with a
// dash. A click still sets the opposite of the bound value; clear the mixed state when there is one value again.
struct VekaElement *veka_toggle_mixed(struct VekaElement *element,
                                      bool mixed);

// Deux boutons − et + avec un libellé, reliés à un état entier, de `min` à `max` par pas de `step`.
struct VekaElement *veka_stepper(const char *title,
                                 struct VekaState *value,
                                 int64_t min,
                                 int64_t max,
                                 int64_t step);

// Un choix parmi `count` libellés, relié à un état entier : la place du choix (0, 1…).
struct VekaElement *veka_picker(const char *title,
                                struct VekaState *selection,
                                const char *const *labels,
                                size_t count,
                                enum VekaPickerStyle style);

// Un filet : horizontal dans une `veka_vstack`, vertical dans une `veka_hstack`.
struct VekaElement *veka_divider(void);

// Makes `app` a document app: its documents are files of the kind `type_name` (« Note »), with the
// `count` extensions of `extensions` (without dot, the first for new files), shown by `editor`. Veka
// gives the File menu and the rest. A new document is empty. Returns 0, or -1 on error.
int32_t veka_app_document_group(struct VekaApp *app,
                                const char *type_name,
                                const char *const *extensions,
                                size_t count,
                                VekaDocumentEditorFn editor,
                                void *user);

// The document's text (UTF-8, invalid bytes replaced). Valid until the next call.
const char *veka_document_text(struct VekaDocument *d);

// Replaces the document's content by `text` (UTF-8, copied): the document is edited.
int32_t veka_document_set_text(struct VekaDocument *d, const char *text);

// The document's bytes, `*len` of them. Valid until the next call.
const uint8_t *veka_document_bytes(struct VekaDocument *d, size_t *len);

// Replaces the document's content by the `len` bytes of `data` (copied).
int32_t veka_document_set_bytes(struct VekaDocument *d, const uint8_t *data, size_t len);

// A text state tied to the document's text, for a `veka_text_editor` or a `veka_text_field`: what is typed
// edits the document. Called in the editor, in the same order each time, as `veka_state_new_*`.
struct VekaState *veka_document_text_state(struct VekaContext *_cx,
                                           struct VekaDocument *d);

// `element` can be dragged with one item of `kind` (NULL: `"text"`) and the `len` bytes at `data`
// (copied). The view follows the pointer in transparency; a text or file goes out to other apps.
struct VekaElement *veka_draggable(struct VekaElement *element,
                                   const char *kind,
                                   const uint8_t *data,
                                   size_t len);

// `drop(cx, items, count, x, y, user)` when items of one of the `kind_count` `kinds` are dropped on
// `element` (only those items; `kind_count` 0: any). `targeted` (may be NULL) is told when a drag it
// takes is over the view, to highlight it.
struct VekaElement *veka_drop_destination(struct VekaElement *element,
                                          const char *const *kinds,
                                          size_t kind_count,
                                          VekaDropFn drop,
                                          VekaTargetedFn targeted,
                                          void *user);

// A tooltip: `text` shows after the pointer rests on `element` a moment.
struct VekaElement *veka_help(struct VekaElement *element, const char *text);

// The rows of the lists in `element` can be dragged to another place: `callback` gets their identities
// (rows identified by a text in `.vk` are not passed).
struct VekaElement *veka_on_move(struct VekaElement *element,
                                 VekaMoveFn callback,
                                 void *user);

// The drop destinations of `element` look at a drag before taking it: `accepts` gets the items of their
// kinds and the location, while the drag is over the view, and returns `false` to refuse it there (no
// highlight, no drop). Put it after `veka_drop_destination`.
struct VekaElement *veka_drop_accepts(struct VekaElement *element,
                                      VekaDropAcceptsFn accepts,
                                      void *user);

// A tooltip that shows the view `tip` (consumed: an image, a text with its shortcut…) at its ideal size.
struct VekaElement *veka_help_view(struct VekaElement *element,
                                   struct VekaElement *tip);

// What a drop can do with the draggable views of `element`, here or in another app: a set of
// `VekaDropOperation` (a copy without it). After a move, take the item away in `veka_on_drag_ended`. Put it
// after `veka_draggable`.
struct VekaElement *veka_drag_operations(struct VekaElement *element,
                                         uint32_t operations);

// `ended(cx, operation, user)` when a drag of a draggable view of `element` is over, in the window or in another
// app. After a move, take the item away (a file is already moved: the app that receives it moves it). Put it
// after `veka_draggable`.
struct VekaElement *veka_on_drag_ended(struct VekaElement *element,
                                       VekaDragEndedFn ended,
                                       void *user);

// What a drop does on the drop destinations of `element`: the operation asked with the keys held if it is one of
// the `count` `operations` and the source allows it, or the first of them that the source allows (a copy
// without it). `veka_drop_operation` tells it to the function of the destination. Put it after
// `veka_drop_destination`.
struct VekaElement *veka_drop_operations(struct VekaElement *element,
                                         const enum VekaDropOperation *operations,
                                         size_t count);

// As `veka_drop_operations`, chosen for each drag by `choose` (a file manager moves on the same disk and copies to
// another one). Put it after `veka_drop_destination`.
struct VekaElement *veka_drop_operation_with(struct VekaElement *element,
                                             VekaDropOperationFn choose,
                                             void *user);

// What the drop does: ask it in the function of `veka_drop_destination`, `veka_drop_hint` or
// `veka_on_drop_move`.
enum VekaDropOperation veka_drop_operation(void);

// Host mode: a drag from another app (the engine's content browser, the system) over the view, at
// (`x`, `y`) in points, with `count` items (copied). Returns 1 if a view takes it there (show a copy
// cursor), 0 if not, -1 on error.
int32_t veka_host_external_drag(struct VekaHost *host,
                                enum VekaExternalDragPhase phase,
                                float x,
                                float y,
                                const struct VekaDragItem *items,
                                size_t count);

// As `veka_host_external_drag`, with what the source lets a drop do (`allowed`: `VEKA_DROP_OPERATION_COPY`,
// `_MOVE` and `_LINK` added) and what the keys held ask for (`requested`, `VEKA_DROP_OPERATION_NONE`: nothing in
// particular). Returns what a drop does there (a `VekaDropOperation`: show its cursor), 0 if no view takes it,
// -1 on error.
int32_t veka_host_external_drag_operation(struct VekaHost *host,
                                          enum VekaExternalDragPhase phase,
                                          float x,
                                          float y,
                                          const struct VekaDragItem *items,
                                          size_t count,
                                          uint32_t allowed,
                                          enum VekaDropOperation requested);

// Host mode: what a drop can do with the drag that `veka_host_take_drag` gave (`VEKA_DROP_OPERATION_COPY`,
// `_MOVE` and `_LINK` added). Tell what became of it with `veka_host_drag_ended`.
uint32_t veka_host_drag_operations(struct VekaHost *host);

// Host mode: the drag that `veka_host_take_drag` gave is over. `operation` is what the drop did
// (`VEKA_DROP_OPERATION_NONE`: cancelled or refused), told to `veka_on_drag_ended`.
void veka_host_drag_ended(struct VekaHost *host, enum VekaDropOperation operation);

// Host mode: a drag of a view that left the host's view, for the host to carry on (to the engine or
// the system). Calls `out(cx, items, count, 0, 0, user)` with its text and file items and returns 1,
// or returns 0 when there is none. Ask after each event.
int32_t veka_host_take_drag(struct VekaHost *host,
                            VekaDropFn out,
                            void *user);

// A label next to the pointer while a drag is over the drop destinations of `element` ("Attach Lamp to
// Room"), or the reason they refuse it. Put it after `veka_drop_destination`.
struct VekaElement *veka_drop_hint(struct VekaElement *element,
                                   VekaDropHintFn hint,
                                   void *user);

// Calls `moved(cx, items, count, x, y, user)` each time a drag that the drop destinations of `element` take
// moves over them (`x`, `y` in the destination), to draw a preview of the drop (an asset placed in a
// viewport). The items are valid during the call. The drag left, dropped or was cancelled when their
// `targeted` callback gets `false`. Put it after `veka_drop_destination`.
struct VekaElement *veka_on_drop_move(struct VekaElement *element,
                                      VekaDropFn moved,
                                      void *user);

// Cancels the drag in progress started in a window of the app, as Escape does: nothing is dropped and the
// destination under the pointer gets `targeted` false. Call it from a callback (a drop move, a key); it
// takes effect at the end of the current event.
void veka_drag_cancel(void);

// The views inside `element` take no clicks, keys, focus, drops or shortcuts, and are drawn lighter
// (`true`). Their tooltips still show.
struct VekaElement *veka_disabled(struct VekaElement *element, bool disabled);

// A plain number, no fixed precision, no range.
struct VekaNumberFormat veka_number_format(void);

// A field that edits a number state (`veka_state_new_number`), like SwiftUI's
// `TextField(value:format:)`: the value is written at the end of editing (Enter, another click, Tab);
// text that is not a number, or Escape, gives the last value back. `format` NULL: a plain number.
struct VekaElement *veka_number_field(const char *placeholder,
                                      struct VekaState *value,
                                      const struct VekaNumberFormat *format);

// As `veka_number_field`, for a whole-number state (`veka_state_new_int`).
struct VekaElement *veka_int_field(const char *placeholder,
                                   struct VekaState *value,
                                   const struct VekaNumberFormat *format);

// Calls `changed` when a text field of `element` begins or ends editing (one undo step per edit).
struct VekaElement *veka_on_editing_changed(struct VekaElement *element,
                                            VekaEditingFn changed,
                                            void *user);

// The selection of the text fields of `element`, both ways, in two whole-number states: its start and
// end in bytes of the text (equal: the cursor; -1 while nothing is known). Set both to select by code.
struct VekaElement *veka_text_selection(struct VekaElement *element,
                                        struct VekaState *start,
                                        struct VekaState *end);

// As `veka_color_picker`, with the numbers of its fields in `range`.
struct VekaElement *veka_color_picker_range(const char *title,
                                            struct VekaState *selection,
                                            bool with_opacity,
                                            enum VekaChannelRange range);

// As `veka_color_picker_range`, with the channels' number fields in the row beside the swatch (for an
// inspector); a click on the swatch opens the panel.
struct VekaElement *veka_color_picker_inline(const char *title,
                                             struct VekaState *selection,
                                             bool with_opacity,
                                             enum VekaChannelRange range);

// Put on the content of a sheet or popover: Escape and a click beside it no longer close it (`true`),
// only its state.
struct VekaElement *veka_interactive_dismiss_disabled(struct VekaElement *element,
                                                      bool disabled);

// Flou d'arrière-plan : rayon 20, rectangle, teinte du fond de la fenêtre à 15 %, saturation 1,4.
struct VekaBackdrop veka_backdrop_default(void);

// Verre dépoli : rayon 30, coins de 16, teinte à 35 %, saturation 1,6, un peu de grain.
struct VekaBackdrop veka_frosted_glass_default(void);

// Floute ce qui est dessiné derrière `element` (consommé). `tint` (consommée) peut être NULL : teinte
// du fond de la fenêtre.
struct VekaElement *veka_backdrop(struct VekaElement *element,
                                  const struct VekaBackdrop *blur,
                                  struct VekaPaint *tint);

// Flou d'arrière-plan de rayon `radius` (rectangle, réglages par défaut).
struct VekaElement *veka_backdrop_blur(struct VekaElement *element, float radius);

// Verre dépoli avec ses réglages par défaut.
struct VekaElement *veka_frosted_glass(struct VekaElement *element);

// Le réglage « Par défaut » : clarté 0,4, capsule, réfraction 22, bord 18.
struct VekaGlass veka_glass_regular(void);

// Le réglage « Clair » : comme `veka_glass_regular`, clarté 0,9.
struct VekaGlass veka_glass_clear(void);

// Pose un verre liquide sous `element` (consommé). `glass` NULL : `veka_glass_regular`. `tint`
// (consommée) peut être NULL. Dans un `veka_glass_group`, l'élément donne seulement sa forme au groupe.
struct VekaElement *veka_glass(struct VekaElement *element,
                               const struct VekaGlass *glass,
                               struct VekaPaint *tint);

// Un seul verre pour tous les `veka_glass` de `element` (consommé) : leurs formes fusionnent comme des
// gouttes à moins de `smoothness` points. `glass` (NULL : par défaut) et `tint` règlent ce verre.
struct VekaElement *veka_glass_group(struct VekaElement *element,
                                     float smoothness,
                                     const struct VekaGlass *glass,
                                     struct VekaPaint *tint);

// Le fond ondule dans la forme d'`element` (consommé) : `strength` points de déplacement, vagues de
// `scale` points, `speed` 1 = normal, 0 = figé.
struct VekaElement *veka_liquid_distortion(struct VekaElement *element,
                                           float strength,
                                           float scale,
                                           float speed,
                                           enum VekaBackdropShape shape,
                                           float corner_radius);

// Règle la qualité des effets d'arrière-plan de toutes les fenêtres (par défaut : `HIGH`).
int32_t veka_app_set_backdrop_quality(struct VekaApp *app, enum VekaBackdropQuality quality);

// Mélange `element` avec ce qui est dessiné derrière lui, d'un bloc (le sous-arbre est d'abord
// dessiné à part). Reprend `element`.
struct VekaElement *veka_blend_mode(struct VekaElement *element, enum VekaBlendMode mode);

// Dessine `element` à part avant de le composer : une opacité appliquée ensuite le rend transparent
// d'un bloc. Reprend `element`.
struct VekaElement *veka_compositing_group(struct VekaElement *element);

// Construit n'importe quel composant du schéma par son nom (`"VStack"`, `"Text"`…).
// Les enfants sont consommés.
struct VekaElement *veka_element(const char *name,
                                 const struct VekaParam *params_ptr,
                                 size_t params_count,
                                 struct VekaElement *const *children,
                                 size_t children_count);

// Applique n'importe quel modifier du schéma par son nom (`"padding"`, `"fill"`…).
// `element` est consommé.
struct VekaElement *veka_modifier(struct VekaElement *element,
                                  const char *name,
                                  const struct VekaParam *params_ptr,
                                  size_t params_count);

// Libère un élément qui n'a été donné à personne.
void veka_element_free(struct VekaElement *element);

// Du texte (UTF-8, copié), traduit par les catalogues chargés (`veka_strings_load`) quand ils l'ont ;
// `veka_text_verbatim` ne l'est jamais.
struct VekaElement *veka_text(const char *content);

struct VekaElement *veka_rectangle(void);

struct VekaElement *veka_rounded_rect(float corner_radius);

struct VekaElement *veka_capsule(void);

struct VekaElement *veka_circle(void);

struct VekaElement *veka_ellipse(void);

// Espace flexible dans une pile.
struct VekaElement *veka_spacer(void);

// Bouton : `action` est appelée à chaque clic avec `user`. NULL : le bouton ne fait rien (le bouton
// « Annuler » d'une `veka_alert`, par exemple).
struct VekaElement *veka_button(const char *title,
                                VekaActionFn callback,
                                void *user);

// Pile verticale. Les `count` éléments sont consommés.
struct VekaElement *veka_vstack(float spacing, struct VekaElement *const *items, size_t count);

// Pile horizontale. Les `count` éléments sont consommés.
struct VekaElement *veka_hstack(float spacing, struct VekaElement *const *items, size_t count);

// Pile en profondeur (le premier élément est au fond). Les `count` éléments sont consommés.
struct VekaElement *veka_zstack(struct VekaElement *const *items, size_t count);

// Marge identique sur les quatre côtés.
struct VekaElement *veka_padding(struct VekaElement *element, float all);

// Taille imposée. Une valeur négative laisse cette dimension libre.
struct VekaElement *veka_frame(struct VekaElement *element, float width, float height);

// Remplit une forme.
struct VekaElement *veka_fill(struct VekaElement *element, struct VekaColor c);

// Trace le contour d'une forme.
struct VekaElement *veka_stroke(struct VekaElement *element, struct VekaColor c, float line_width);

// Couleur du texte et des formes non remplies du contenu.
struct VekaElement *veka_foreground(struct VekaElement *element, struct VekaColor c);

// Couleur d'accent (boutons…).
struct VekaElement *veka_tint(struct VekaElement *element, struct VekaColor c);

// Fond coloré derrière le contenu.
struct VekaElement *veka_background(struct VekaElement *element, struct VekaColor c);

// Style du texte du contenu.
struct VekaElement *veka_font(struct VekaElement *element, enum VekaFont font);

// Graisse du texte du contenu.
struct VekaElement *veka_font_weight(struct VekaElement *element, enum VekaWeight weight);

// Any weight of the content, from 1 to 1000 (400 regular, 700 bold): symbols follow it continuously.
struct VekaElement *veka_font_weight_value(struct VekaElement *element,
                                           float weight);

// The size of the symbols of `element` (consumed) next to their text.
struct VekaElement *veka_image_scale(struct VekaElement *element, enum VekaImageScale scale);

// How a variable value shows on the symbols of `element` (consumed).
struct VekaElement *veka_symbol_variable_value_mode(struct VekaElement *element,
                                                    enum VekaSymbolVariableValueMode mode);

// Appelle `callback` quand on touche (clique) le contenu.
struct VekaElement *veka_on_tap(struct VekaElement *element, VekaActionFn callback, void *user);

// La vue déplace la fenêtre quand on la tire (double-clic : agrandir).
struct VekaElement *veka_window_drag_area(struct VekaElement *element);

// La vue devient le bouton `control` de la fenêtre.
struct VekaElement *veka_window_control(struct VekaElement *element,
                                        enum VekaWindowControl control);

// Un bouton de fenêtre dessiné par Veka, au style du système.
struct VekaElement *veka_window_button(enum VekaWindowControl control);

// The buttons of the window together, in the style of the system: the traffic lights of macOS (close,
// minimize, zoom: full screen, maximize with ⌥) or the buttons of Windows. For a custom title bar.
struct VekaElement *veka_window_controls(void);

// Une barre de titre prête à l'emploi (titre et boutons placés comme sur le système).
struct VekaElement *veka_title_bar(const char *title);

// A symbol by its name (UTF-8, copied), as `Image(systemName:)`: `"star.fill"`, `"wifi"`,
// `"brand.github"`. An unknown name draws nothing.
struct VekaElement *veka_image_system(const char *name);

// A custom symbol by its name (UTF-8, copied), as `Image(symbol:)` in `.vk`: one of a `.vkglyph` file
// added with `veka_symbols_register_file` or `veka_symbols_register_dir`. An unknown name draws nothing.
struct VekaElement *veka_image_symbol(const char *name);

// Adds the custom symbols of a `.vkglyph` file (path in UTF-8). Returns how many, or -1 if the file
// cannot be read or is wrong (`veka_last_error` says why).
int32_t veka_symbols_register_file(const char *path);

// Adds the custom symbols of every `.vkglyph` file of a folder (path in UTF-8). Returns how many; if a
// file could not be read, the others are still added and `veka_last_error` names it.
int32_t veka_symbols_register_dir(const char *path);

// A white symbol on a rounded tile of a color, as the icons of a settings list or a sidebar.
struct VekaElement *veka_symbol_tile(const char *system_image, struct VekaColor c);

// A symbol and a title side by side (UTF-8, copied), as `Label(_:systemImage:)`.
struct VekaElement *veka_label(const char *title, const char *system_image);

// How much of a symbol's variable layers show, from 0 to 1 (`element` from `veka_image_system`,
// consumed). Another element is given back as it is.
struct VekaElement *veka_variable_value(struct VekaElement *element, float value);

// How the layers of the symbols of `element` (consumed) are colored. For `Palette`, give the colors
// with `veka_foreground_style`.
struct VekaElement *veka_symbol_rendering_mode(struct VekaElement *element,
                                               enum VekaSymbolRenderingMode mode);

// Variants added to the symbols of `element` (consumed), by name: `"fill"`, `"circle.fill"`,
// `"slash"`, `"none"`.
struct VekaElement *veka_symbol_variant(struct VekaElement *element, const char *variant);

// An effect on the symbols of `element` (consumed), by its name as in SwiftUI (`"bounce"`,
// `"variableColor.iterative.reversing"`, `"wiggle.clockwise"`, `"rotate.byLayer"`, `"drawOn"`…), while
// `is_active` is true (a state effect such as `"disappear"` stays applied).
struct VekaElement *veka_symbol_effect(struct VekaElement *element,
                                       const char *effect,
                                       bool is_active);

// An effect that plays once each time `value` changes (a counter, a hash of what changed).
struct VekaElement *veka_symbol_effect_value(struct VekaElement *element,
                                             const char *effect,
                                             uint64_t value);

// An effect while `is_active`, with its options: `speed` (1), `repeat_count` (0: the effect's own, -1:
// again and again, n: n times) and `delay`, seconds between two plays.
struct VekaElement *veka_symbol_effect_with(struct VekaElement *element,
                                            const char *effect,
                                            bool is_active,
                                            float speed,
                                            int32_t repeat_count,
                                            float delay);

// How a symbol of `element` (consumed) whose name changes replaces the old one: `"replace"`,
// `"replace.upUp"`, `"replace.offUp"`, `"replace.magic"`, or `"identity"` (at once).
struct VekaElement *veka_content_transition_symbol(struct VekaElement *element,
                                                   const char *transition);

// How the content of `element` (consumed) shows a change, as `.contentTransition(_:)`: `"numericText"`,
// `"numericText.countsDown"`, `"opacity"`, `"interpolate"`, `"identity"`, or a symbol replacement
// (`"replace.magic"`…). For `.numericText(value:)`, see [`veka_content_transition_numeric_value`].
struct VekaElement *veka_content_transition(struct VekaElement *element,
                                            const char *transition);

// Digits of `element` (consumed) that roll up when `value` grows and down when it shrinks, as
// `.contentTransition(.numericText(value:))`: pass the number the text shows.
struct VekaElement *veka_content_transition_numeric_value(struct VekaElement *element,
                                                          double value);

// The three styles of palette symbols: primary (also the foreground of the rest), secondary and
// tertiary. `element` is consumed.
struct VekaElement *veka_foreground_style(struct VekaElement *element,
                                          struct VekaColor primary,
                                          struct VekaColor secondary,
                                          struct VekaColor tertiary);

// The buttons of a sheet or a form, trailing and in the Veka order: cancel on the left, the primary
// action on the right (`veka_button_role`). The `count` elements are consumed.
struct VekaElement *veka_action_row(struct VekaElement *const *items, size_t count);

// An empty state (UTF-8, copied): a large symbol, a title, a description (may be NULL) and the `count`
// buttons under it, which are consumed. As `ContentUnavailableView` of SwiftUI.
struct VekaElement *veka_content_unavailable(const char *title,
                                             const char *system_image,
                                             const char *description,
                                             struct VekaElement *const *actions,
                                             size_t count);

// No results for `text` (UTF-8, copied; may be empty), as `ContentUnavailableView.search(text:)`.
struct VekaElement *veka_content_unavailable_search(const char *text);

// A group of related controls, as SwiftUI's `ControlGroup`: the `count` `items` (consumed), usually
// buttons, side by side in one frame. In a menu of the system, its buttons become lines.
struct VekaElement *veka_control_group(struct VekaElement *const *items,
                                       size_t count,
                                       enum VekaControlGroupStyle style);

// Shows the Open dialog of the system when `is_presented` (a boolean state) becomes true, as SwiftUI's
// `.fileImporter`: for files with one of the `count` `extensions` (`"png"`; 0: any file), one or more
// (`multiple`). `done` gets the chosen paths; it is not called when the user cancels.
struct VekaElement *veka_file_importer(struct VekaElement *element,
                                       struct VekaState *is_presented,
                                       const char *const *extensions,
                                       size_t count,
                                       bool multiple,
                                       VekaFilesFn done,
                                       void *user);

// Shows the Save dialog of the system when `is_presented` (a boolean state) becomes true, as SwiftUI's
// `.fileExporter`, proposing `default_name` with the `extension` (`"txt"`), then writes there the bytes
// that `contents` gives. `done` (may be NULL) gets the path written, or the error; it is not called
// when the user cancels.
struct VekaElement *veka_file_exporter(struct VekaElement *element,
                                       struct VekaState *is_presented,
                                       const char *extension,
                                       const char *default_name,
                                       VekaBytesFn contents,
                                       VekaSavedFn done,
                                       void *user);

// Registers the font file at `path` (TTF, OTF or a collection). Returns its first family, for
// `veka_font_custom`, or `""` when the file can't be read or isn't a font. Valid until the next call.
const char *veka_font_register_file(const char *path);

// Registers a font from `len` bytes of `data` (copied). Returns its first family, or `""`.
const char *veka_font_register(const uint8_t *data, size_t len);

// Merges `family` into every font: its glyphs (emoji, symbols, another script) fill their gaps.
void veka_font_merge(const char *family);

// The text of the content in `family` (registered with `veka_font_register*`) at `size` points; it grows
// with the size of text like the styles.
struct VekaElement *veka_font_custom(struct VekaElement *element,
                                     const char *family,
                                     float size);

// The size of text of the content: its text styles and custom fonts follow it.
struct VekaElement *veka_dynamic_type_size(struct VekaElement *element,
                                           enum VekaDynamicTypeSize size);

// The vibrance of the content.
struct VekaElement *veka_vibrance(struct VekaElement *element, enum VekaVibrance vibrance);

// A slow, soft background of the app's spectrum behind the content (nothing when calm).
struct VekaElement *veka_ambient_background(struct VekaElement *element);

// A task runs in the content while `working` is true: its Abstract Waves surfaces flow and take their color.
struct VekaElement *veka_working(struct VekaElement *element,
                                 bool working);

// The Abstract Waves surfaces of the content bloom once each time `value` changes (pass a counter of
// finished actions, for example).
struct VekaElement *veka_celebrate(struct VekaElement *element,
                                   int64_t value);

// Now, in local time (the host's time when it set one with `veka_set_local_now`).
struct VekaDateTime veka_date_time_now(void);

void veka_set_local_now(VekaLocalNowFn now, void *user);

// Creates a date state (the first time) or finds the same one (the next times).
struct VekaState *veka_state_new_date_time(struct VekaContext *_cx, struct VekaDateTime initial);

struct VekaDateTime veka_state_get_date_time(struct VekaContext *_cx, struct VekaState *s);

void veka_state_set_date_time(struct VekaContext *_cx,
                              struct VekaState *s,
                              struct VekaDateTime value);

// The function that opens the addresses of `veka_link` and of the links of texts, for a host (Unreal,
// Unity) that opens them itself. NULL: the system's browser again.
void veka_set_open_url(VekaOpenUrlHostFn open,
                       void *user);

// A progress view: `title` may be NULL; `value` < 0 means the progress is unknown (a spinning wheel),
// otherwise a bar of `value` out of `total`.
struct VekaElement *veka_progress_view(const char *title,
                                       double value,
                                       double total);

// A gauge of `value` from `min` to `max`, with its texts (each may be NULL).
struct VekaElement *veka_gauge(double value,
                               double min,
                               double max,
                               const char *label,
                               const char *current_value_label,
                               const char *minimum_value_label,
                               const char *maximum_value_label);

// A link: `title` in the accent color, a click opens `url` (with `veka_on_open_url` around it, or the
// function of `veka_set_open_url`, or the system's browser).
struct VekaElement *veka_link(const char *title,
                              const char *url);

// A button that opens the system's share sheet (`ShareLink`) for `count` items: an address
// (`https://…`) is shared as a link, `file:///…` as a file, anything else as text. `title` (NULL: « Share »),
// `subject` and `message` (NULL: none) are optional.
struct VekaElement *veka_share_link(const char *const *items,
                                    size_t count,
                                    const char *title,
                                    const char *subject,
                                    const char *message);

// A label whose title and icon are any elements (both consumed).
struct VekaElement *veka_label_with(struct VekaElement *title, struct VekaElement *icon);

// A form: `count` rows (consumed), some of them sections (`veka_form_section`).
struct VekaElement *veka_form(struct VekaElement *const *rows, size_t count);

// A section of a form with its header (NULL: none) and `count` rows (consumed).
struct VekaElement *veka_form_section(const char *header,
                                      struct VekaElement *const *rows,
                                      size_t count);

// A value with its label (`content` consumed); in a form, the label goes in the column of labels.
struct VekaElement *veka_labeled_content(const char *title, struct VekaElement *content);

// A date picker (`title` may be NULL) bound to a date state (`veka_state_new_date_time`). `min` and `max`
// may be NULL (no bound).
struct VekaElement *veka_date_picker(const char *title,
                                     struct VekaState *selection,
                                     enum VekaDatePickerComponents components,
                                     const struct VekaDateTime *min,
                                     const struct VekaDateTime *max);

struct VekaElement *veka_progress_view_style(struct VekaElement *element,
                                             enum VekaProgressViewStyle style);

struct VekaElement *veka_gauge_style(struct VekaElement *element, enum VekaGaugeStyle style);

struct VekaElement *veka_label_style(struct VekaElement *element, enum VekaLabelStyle style);

// The size of the controls of the subtree, as SwiftUI's `.controlSize`: buttons, menus, pickers, steppers
// and fields of one size have the same height; a button that holds only an icon is a circle.
struct VekaElement *veka_control_size(struct VekaElement *element,
                                      enum VekaControlSize size);

struct VekaElement *veka_form_style(struct VekaElement *element, enum VekaFormStyle style);

struct VekaElement *veka_date_picker_style(struct VekaElement *element,
                                           enum VekaDatePickerStyle style);

// A drag on `element`: `changed` while it moves (once past `minimum_distance` points; 0 from the press),
// `ended` at the release. Either may be NULL.
struct VekaElement *veka_drag_gesture(struct VekaElement *element,
                                      float minimum_distance,
                                      VekaDragFn changed,
                                      VekaDragFn ended,
                                      enum VekaGesturePriority priority,
                                      void *user);

// As `veka_drag_gesture`, with the mouse buttons of `buttons` (`VEKA_BUTTON_*` bits):
// `VEKA_BUTTON_SECONDARY | VEKA_BUTTON_MIDDLE` for a camera panned with the right or the middle button. The
// value tells the button that started the drag (`button`). A right click that does not move still opens
// the context menu of `veka_context_menu_on_release`; a right drag does not.
struct VekaElement *veka_drag_gesture_buttons(struct VekaElement *element,
                                              float minimum_distance,
                                              uint32_t buttons,
                                              VekaDragFn changed,
                                              VekaDragFn ended,
                                              enum VekaGesturePriority priority,
                                              void *user);

// `count` clicks in a row on `element` (2: a double click): `tapped(cx, x, y, count, user)`.
struct VekaElement *veka_spatial_tap_gesture(struct VekaElement *element,
                                             uint32_t count,
                                             VekaTapFn tapped,
                                             enum VekaGesturePriority priority,
                                             void *user);

// As `veka_spatial_tap_gesture`, for the mouse buttons of `buttons` (`VEKA_BUTTON_*` bits):
// `VEKA_BUTTON_SECONDARY` for an action on a right click, without the context menu.
struct VekaElement *veka_spatial_tap_gesture_buttons(struct VekaElement *element,
                                                     uint32_t count,
                                                     uint32_t buttons,
                                                     VekaTapButtonFn tapped,
                                                     enum VekaGesturePriority priority,
                                                     void *user);

// A pinch on `element` (trackpad; ⌃ + wheel on Windows): `changed` while the fingers move, `ended`
// when they lift. Either may be NULL.
struct VekaElement *veka_magnify_gesture(struct VekaElement *element,
                                         VekaMagnifyFn changed,
                                         VekaMagnifyFn ended,
                                         void *user);

// `hover(cx, true, user)` when the pointer enters `element`, `hover(cx, false, user)` when it leaves.
struct VekaElement *veka_on_hover(struct VekaElement *element,
                                  VekaHoverFn hover,
                                  void *user);

// `hover(cx, true, x, y, user)` each time the pointer moves over `element`, then `hover(cx, false, 0, 0,
// user)` when it leaves.
struct VekaElement *veka_on_continuous_hover(struct VekaElement *element,
                                             VekaContinuousHoverFn hover,
                                             void *user);

// `wheel(…)` for each turn of the wheel or move on the trackpad over `element`, which takes it (a scroll
// view around does not scroll).
struct VekaElement *veka_on_scroll_wheel(struct VekaElement *element,
                                         VekaScrollWheelFn wheel,
                                         void *user);

// `changed(…)` with `element`'s rectangle in the window when it appears and each time it changes.
struct VekaElement *veka_on_geometry_change(struct VekaElement *element,
                                            VekaGeometryFn changed,
                                            void *user);

// The pointer is taken over all of `shape` (in `element`'s rectangle), its gaps included.
struct VekaElement *veka_content_shape(struct VekaElement *element, enum VekaHitShape shape);

// `false`: `element` and what it holds let the pointer through to the views behind.
struct VekaElement *veka_allows_hit_testing(struct VekaElement *element, bool allows);

// A horizontal stack whose children are aligned vertically: top, center, bottom or on their first or
// last text baseline. A negative `spacing` takes the default one. The `count` elements are consumed.
struct VekaElement *veka_hstack_vertical(float spacing,
                                         enum VekaVerticalAlignment alignment,
                                         struct VekaElement *const *items,
                                         size_t count);

// A grid: each element is a row (`veka_grid_row`) or a view across all the columns (a divider). The
// columns take the width of their widest cell. A negative spacing takes the default one. The `count`
// elements are consumed.
struct VekaElement *veka_grid(enum VekaAlignment2d alignment,
                              float horizontal_spacing,
                              float vertical_spacing,
                              struct VekaElement *const *rows,
                              size_t count);

// A row of a grid: one element per cell, aligned as the grid says. The `count` elements are consumed.
struct VekaElement *veka_grid_row(struct VekaElement *const *cells,
                                  size_t count);

// A row of a grid whose cells are aligned vertically as `alignment` says. The `count` elements are
// consumed.
struct VekaElement *veka_grid_row_aligned(enum VekaVerticalAlignment alignment,
                                          struct VekaElement *const *cells,
                                          size_t count);

// The cell spans `columns` columns.
struct VekaElement *veka_grid_cell_columns(struct VekaElement *element, uint32_t columns);

// The horizontal alignment of the whole column of the cell.
struct VekaElement *veka_grid_column_alignment(struct VekaElement *element,
                                               enum VekaAlignment alignment);

// Where the view goes in its cell, instead of the grid's or the row's alignment.
struct VekaElement *veka_grid_cell_anchor(struct VekaElement *element, enum VekaAlignment2d anchor);

// The view does not size its column (`horizontal`) or its row (`vertical`): it takes what the others
// give (a divider).
struct VekaElement *veka_grid_cell_unsized_axes(struct VekaElement *element,
                                                bool horizontal,
                                                bool vertical);

// Moves the x point by which the view is aligned in a vertical stack for `alignment`: `f` gives it
// from the view's dimensions, from its leading edge. `user` must stay valid while the view exists.
struct VekaElement *veka_horizontal_alignment_guide(struct VekaElement *element,
                                                    enum VekaAlignment alignment,
                                                    VekaGuideFn f,
                                                    void *user);

// Moves the y point by which the view is aligned in a horizontal stack for `alignment` (a baseline
// too): `f` gives it from the view's dimensions, from its top. `user` must stay valid while the view
// exists.
struct VekaElement *veka_vertical_alignment_guide(struct VekaElement *element,
                                                  enum VekaVerticalAlignment alignment,
                                                  VekaGuideFn f,
                                                  void *user);

// A view that takes the space it is offered and builds its content from it with `build`, during the
// layout, each time its size or place changes. The content is put at its top leading corner. `user`
// must stay valid while the view exists.
struct VekaElement *veka_geometry_reader(VekaGeometryReaderFn build, void *user);

// The size the reader is given.
struct VekaSize veka_geometry_size(const struct VekaGeometryProxy *proxy);

// The reader's frame in the window (`space` NULL), in its own space (`space` ""), or in the nearest
// view around it marked with `veka_coordinate_space(space)`.
struct VekaRect veka_geometry_frame(const struct VekaGeometryProxy *proxy, const char *space);

// Names the space of `element` for the geometry readers inside it (`veka_geometry_frame`).
struct VekaElement *veka_coordinate_space(struct VekaElement *element, const char *name);

// A container that measures and places its subviews with `size` and `place`, as SwiftUI's `Layout`.
// What they keep between calls (a cache) goes behind `user`, which must stay valid while the view
// exists. The `count` elements are consumed.
struct VekaElement *veka_custom_layout(VekaLayoutSizeFn size,
                                       VekaLayoutPlaceFn place,
                                       void *user,
                                       struct VekaElement *const *items,
                                       size_t count);

// A stack whose kind is chosen at run time, as SwiftUI's `AnyLayout`: going from one kind to another
// (in `veka_with_animation`) keeps the subviews and their state and moves them to their new place.
// `alignment` is on the cross axis (both for a `ZStack`); a negative `spacing` takes the default one.
// The `count` elements are consumed.
struct VekaElement *veka_any_layout(enum VekaLayoutKind kind,
                                    enum VekaAlignment alignment,
                                    float spacing,
                                    struct VekaElement *const *items,
                                    size_t count);

// The number of subviews.
size_t veka_subviews_count(struct VekaSubviews *subviews);

// Measures subview `index` for `proposal`.
struct VekaSize veka_subview_size_that_fits(struct VekaSubviews *subviews,
                                            size_t index,
                                            struct VekaProposal proposal);

// The size and text baselines of subview `index` for `proposal`.
struct VekaViewDimensions veka_subview_dimensions(struct VekaSubviews *subviews,
                                                  size_t index,
                                                  struct VekaProposal proposal);

// Places subview `index`: its `anchor` point goes to (`x`, `y`) in the window, at its size for
// `proposal`.
void veka_subview_place(struct VekaSubviews *subviews,
                        size_t index,
                        float x,
                        float y,
                        enum VekaAlignment2d anchor,
                        struct VekaProposal proposal);

// The layout priority of subview `index` (0 by default).
float veka_subview_priority(struct VekaSubviews *subviews, size_t index);

// The value subview `index` gives for `key` (`veka_layout_value`), or `fallback`.
float veka_subview_value(struct VekaSubviews *subviews,
                         size_t index,
                         const char *key,
                         float fallback);

// A value the view gives to the custom layout around it, read with `veka_subview_value(key)`.
struct VekaElement *veka_layout_value(struct VekaElement *element, const char *key, float value);

// Opens the system's default GPU (a software one if there is none). Free it with `veka_gpu_free`, or
// give it to `veka_host_new`, which takes it.
struct VekaGpu *veka_gpu_new_default(void);

// Frees a GPU nobody took.
void veka_gpu_free(struct VekaGpu *gpu);

// Creates a host with a view built like a window's (`setup` then `body`, called again when a state
// changes). `gpu` is taken (NULL: Veka opens its own). NULL on error (see `veka_last_error`).
struct VekaHost *veka_host_new(struct VekaGpu *gpu, VekaSetupFn setup, VekaBodyFn body, void *user);

// Creates a host that shows the view `view_name` of a `.vk` file (hot reload with `veka_vk_reload`).
// The file must stay alive as long as the host.
struct VekaHost *veka_host_new_vk(struct VekaGpu *gpu,
                                  struct VekaVk *vk,
                                  const char *view_name);

// The size of the Veka area in points, and the display scale (2.0 on a Retina screen, 1.5 at 150 %).
int32_t veka_host_resize(struct VekaHost *host,
                         float width,
                         float height,
                         float scale);

// Gives Veka an event. Returns what it took, as `VEKA_TAKEN_*` bits: do not act on it yourself.
uint32_t veka_host_event(struct VekaHost *host, const struct VekaHostEvent *event);

// What Veka wants right now (`VEKA_TAKEN_*` bits), like ImGui's `WantCaptureMouse`,
// `WantCaptureKeyboard` and `WantTextInput`.
uint32_t veka_host_wants(struct VekaHost *host);

// Says how the host runs the window commands of the views on its main window (minimize, maximize,
// close…), for a host that lets Veka draw its title bar. Without it, those buttons do nothing. The
// callback is called after `veka_host_event` and after drawing; `user` is given back to it.
int32_t veka_host_set_window_command_callback(struct VekaHost *host,
                                              VekaWindowCommandFn callback,
                                              void *user);

// Tells the views whether the host's main window is maximized, so the zoom button shows the right icon
// and label. Call it when the window changes (and once at the start).
int32_t veka_host_set_window_maximized(struct VekaHost *host,
                                       bool maximized);

// What the point (`x`, `y`) of the Veka area is for the host's window, as of the last drawing. On a
// press over `Drag`, the host starts moving its window (and toggles maximize on a double click).
enum VekaWindowRegion veka_host_window_region_at(struct VekaHost *host, float x, float y);

// The cursor the views under the pointer ask for.
enum VekaCursor veka_host_cursor(struct VekaHost *host);

// The cursor while the pointer is over `element`: `callback` gets the pointer in the element's own
// coordinates (as in a canvas) and returns a `VekaCursor` value, or `VEKA_CURSOR_DEFAULT` for the cursor
// the views around ask for (a gizmo: a hand over the rotation ring, left-right arrows over the X
// handle…). It is called each time the pointer moves; `user` must live as long as the element.
struct VekaElement *veka_cursor_at(struct VekaElement *element,
                                   VekaCursorAtFn callback,
                                   void *user);

// 1 if something changed or animates (draw), 0 at rest (Veka does no work), -1 on error.
int32_t veka_host_needs_frame(struct VekaHost *host);

// The size of the picture in pixels, `width * scale` by `height * scale`.
int32_t veka_host_pixel_size(struct VekaHost *host, uint32_t *width, uint32_t *height);

// The universal fallback: advances the animations to `now` (the host's time, in seconds) and, if
// something changed, draws and writes the picture as RGBA (8 bits, sRGB, rows from the top) into
// `pixels`, which holds `capacity` bytes. Returns 1 if it drew, 0 if nothing changed (`pixels` is left
// as it was), -1 on error (`veka_last_error`; a buffer too small is an error). `width` and `height`
// (each may be NULL) get the size in pixels.
int32_t veka_host_render_rgba(struct VekaHost *host,
                              double now,
                              uint8_t *pixels,
                              size_t capacity,
                              uint32_t *width,
                              uint32_t *height);

// Frees the host. Synchronous: when it returns, no callback of yours runs again and the GPU
// resources of this host are released, so a new host can be made at once on the same window.
void veka_host_free(struct VekaHost *host);

// A zone of the host: `element` (consumed) keeps its place in the layout, but the pointer that falls on
// it goes to the host (a game viewport). `callback` gets the rectangle on the first layout and each time
// it changes, to convert coordinates. `user` must stay valid as long as the view exists.
struct VekaElement *veka_host_passthrough(struct VekaElement *element,
                                          VekaZoneFn callback,
                                          void *user);

// Veka on the host's Vulkan device: it submits to the host's queue and never destroys these objects,
// which must outlive the GPU and every host made with it. NULL on error (`veka_last_error`). Give it to
// `veka_host_new`, or free it with `veka_gpu_free`. Not available on macOS.
struct VekaGpu *veka_gpu_from_vulkan(const struct VekaVulkanDevice *device);

// Veka on the host's Metal device and command queue (`id<MTLDevice>`, `id<MTLCommandQueue>`), which it
// retains. NULL on error (`veka_last_error`). macOS only.
struct VekaGpu *veka_gpu_from_metal(void *device,
                                    void *queue);

// Veka on the same GPU as the host's `ID3D12Device` (Windows). wgpu cannot take over a D3D12 device:
// Veka opens its own on the host's adapter, and textures go between the two by NT shared handles
// (`CreateSharedHandle` on resources made with `D3D12_HEAP_FLAG_SHARED`), without copy. The host
// finishes its GPU work on a shared texture before `veka_host_render`; Veka finishes its own before
// returning. NULL on error.
struct VekaGpu *veka_gpu_from_d3d12(void *device);

// Calls `body` again although no Veka state changed: data of the host that `body` reads changed (a
// texture made after the host, a list of the game). Returns 0, or -1 on error.
int32_t veka_host_refresh(struct VekaHost *host);

// Veka in the host's OpenGL context (OpenGL 3.3 or OpenGL ES 3.0), which is current on this thread now
// and at each Veka call, and outlives the `VekaGpu`. Windows and Linux; on macOS use Metal, or the pixel
// fallback (`veka_host_render_rgba`). Veka changes the OpenGL state: the host restores its own after
// each call (SFML: `resetGLStates()`). Textures are OpenGL texture names (`GL_TEXTURE_2D`); rows go from
// the top of the picture. NULL on error.
struct VekaGpu *veka_gpu_from_opengl(VekaGlGetProc get_proc_address,
                                     void *user);

// Advances the animations to `now` (the host's time, in seconds) and draws into the host's texture.
// Returns 1 if Veka drew, 0 if not (`keep` false and nothing changed), -1 on error.
int32_t veka_host_render(struct VekaHost *host, double now, const struct VekaHostTarget *target);

// Makes a texture of the host (Vulkan: a `VkImage` in `SHADER_READ_ONLY_OPTIMAL` layout, made with
// `SAMPLED`; D3D12: the NT shared handle of a texture; Metal: an `id<MTLTexture>` with `ShaderRead`;
// OpenGL: a texture name, `GL_TEXTURE_2D`) known to `host`, without copy. The host keeps
// it alive until `veka_texture_free`. NULL on error.
struct VekaTexture *veka_texture_from_native(struct VekaHost *host,
                                             uint64_t handle,
                                             uint32_t width,
                                             uint32_t height,
                                             enum VekaTextureFormat format);

// An image view that shows the host's texture. Same modifiers as other images (`"resizable"`,
// `"aspectRatio"`…).
struct VekaElement *veka_image_texture(const struct VekaTexture *texture);

// A part of the host's texture, in texture coordinates from 0 to 1 (a sprite of an atlas). `u0 > u1`
// or `v0 > v1` flips it (OpenGL renders are upside down).
struct VekaElement *veka_image_texture_region(const struct VekaTexture *texture,
                                              float u0,
                                              float v0,
                                              float u1,
                                              float v1);

// Sets how `element` (an image: `veka_image_texture`, `veka_image_texture_region` or any other) samples
// its pixels, like `sf::Texture::setSmooth`: `VEKA_FILTER_NEAREST` for sharp pixels, `VEKA_FILTER_AUTO`
// for smooth when reduced and sharp at 100 % or more. Takes `element` and gives it back (`"interpolation"`
// with `veka_modifier` does the same).
struct VekaElement *veka_image_texture_filter(struct VekaElement *element,
                                              enum VekaFilter filter);

// The host changed what the texture holds (a game viewport, each frame): Veka draws again.
void veka_texture_changed(const struct VekaTexture *texture);

// Forgets the host's texture (the views showing it draw nothing). Only Veka's handle is freed: the
// texture stays the host's. Call it before `veka_host_free`.
void veka_texture_free(struct VekaTexture *texture);

// Says how the host opens, moves and closes the floating windows the views declare
// (`veka_floating_window`). Without it, they are not shown. `user` is given back to `callback`.
int32_t veka_host_set_window_callback(struct VekaHost *host, VekaWindowFn callback, void *user);

// A floating window: a real window next to the host's, that shows `content` (consumed) while `element`
// (consumed, returned) is shown. `id` names it; `x`, `y`, `width`, `height` are its frame in points from
// the top left corner of the Veka area. `on_move` (may be NULL) gets the frame the person gave it (keep it
// in a state); `on_close` (may be NULL) is called when the person asks to close it. `user` must stay valid
// as long as the view exists. In an app (`veka_app_run`), Veka opens it as a window of the system, owned by
// the app's window; in host mode, the host opens it (`veka_host_set_window_callback`).
struct VekaElement *veka_floating_window(struct VekaElement *element,
                                         const char *id,
                                         const char *title,
                                         float x,
                                         float y,
                                         float width,
                                         float height,
                                         struct VekaElement *content,
                                         VekaWindowMovedFn on_move,
                                         VekaActionFn on_close,
                                         void *user);

// The size of the floating window `id` in points and its display scale (at first, its frame and the
// scale of the main window). Returns 0, -1 on error.
int32_t veka_host_window_resize(struct VekaHost *host,
                                const char *id,
                                float width,
                                float height,
                                float scale);

// The person moved or resized the floating window `id` (its new frame, like in `Open`): the view is told
// (`on_move`). Returns 0, -1 on error.
int32_t veka_host_window_moved(struct VekaHost *host,
                               const char *id,
                               float x,
                               float y,
                               float width,
                               float height);

// The person asked to close the floating window `id`: the view decides (`on_close`); a `Close` follows
// when it removes the window. Returns 0, -1 on error.
int32_t veka_host_window_close(struct VekaHost *host,
                               const char *id);

// Gives Veka an event of the floating window `id` (positions in points of that window). Returns what
// Veka took (`VEKA_TAKEN_*`).
uint32_t veka_host_window_event(struct VekaHost *host,
                                const char *id,
                                const struct VekaHostEvent *event);

// The cursor the views of the floating window `id` ask for.
enum VekaCursor veka_host_window_cursor(struct VekaHost *host, const char *id);

// 1 if the floating window `id` must be drawn, 0 at rest, -1 on error (an unknown window is at rest).
int32_t veka_host_window_needs_frame(struct VekaHost *host,
                                     const char *id);

// The size of the picture of the floating window `id` in pixels. Returns 0, -1 for an unknown window.
int32_t veka_host_window_pixel_size(struct VekaHost *host,
                                    const char *id,
                                    uint32_t *width,
                                    uint32_t *height);

// Like `veka_host_render_rgba`, for the floating window `id`.
int32_t veka_host_window_render_rgba(struct VekaHost *host,
                                     const char *id,
                                     double now,
                                     uint8_t *pixels,
                                     size_t capacity,
                                     uint32_t *width,
                                     uint32_t *height);

// Like `veka_host_render`, for the floating window `id`, into its own texture of the host.
int32_t veka_host_window_render(struct VekaHost *host,
                                const char *id,
                                double now,
                                const struct VekaHostTarget *target);

// Crée un état texte (la première fois) ou retrouve le même (les fois suivantes).
struct VekaState *veka_state_new_string(struct VekaContext *_cx, const char *initial);

// Le texte de l'état, en UTF-8. Valable jusqu'au prochain appel de `veka_state_get_string`.
const char *veka_state_get_string(struct VekaContext *_cx, struct VekaState *s);

// Change le texte : la vue sera reconstruite avant la prochaine image.
void veka_state_set_string(struct VekaContext *_cx, struct VekaState *s, const char *value);

// Un champ de texte d'une ligne, relié à un état texte. `placeholder` peut être NULL.
struct VekaElement *veka_text_field(const char *placeholder, struct VekaState *text);

// Un champ de mot de passe : des points à la place des caractères, sans copier.
struct VekaElement *veka_secure_field(const char *placeholder, struct VekaState *text);

// Un texte sur plusieurs lignes, relié à un état texte : Entrée va à la ligne, les lignes se coupent à
// la largeur, et la vue défile pour suivre le curseur. Il prend la place proposée : `veka_frame` règle
// sa taille.
struct VekaElement *veka_text_editor(struct VekaState *text);

// As `veka_text_editor`, on a text written in Markdown and shown with its styles: bold, italic,
// strikethrough and links. ⌘B and ⌘I (Ctrl on Windows) change them, and what is typed is written back
// to the state as Markdown.
struct VekaElement *veka_rich_text_editor(struct VekaState *markdown);

// The « Format » menu of rich text editors (Bold, Italic, Underline, Strikethrough), to give to
// `veka_commands` with the other menus.
struct VekaElement *veka_format_menu(void);

// Action à l'appui sur Entrée dans un champ du sous-arbre.
struct VekaElement *veka_on_submit(struct VekaElement *element, VekaActionFn callback, void *user);

// Champs du sous-arbre sans cadre (`true`), ou avec le cadre arrondi (`false`, par défaut).
struct VekaElement *veka_text_field_plain(struct VekaElement *element, bool plain);

// Le code des `TextEditor` du sous-arbre est coloré dans le langage donné.
struct VekaElement *veka_code_highlighting(struct VekaElement *element, enum VekaCodeSyntax syntax);

// Les champs du sous-arbre en lecture seule (`true`) : le texte se sélectionne et se copie, sans se modifier.
struct VekaElement *veka_read_only(struct VekaElement *element,
                                   bool read_only);

// The text fields of the subtree check their spelling (`true`): the words the system's checker does
// not know are underlined in red, and a right click on one offers its corrections.
struct VekaElement *veka_spell_checking(struct VekaElement *element, bool on);

// La vue prend le focus du clavier (clic, Tab).
struct VekaElement *veka_focusable(struct VekaElement *element);

// Relie le focus à un état entier : l'état vaut `value` quand ce sous-arbre a le focus, et 0 quand
// plus rien ne l'a. Changer l'état depuis le code donne le focus (comme `@FocusState`).
struct VekaElement *veka_focused(struct VekaElement *element,
                                 struct VekaState *focus,
                                 int64_t value);

// Action à l'appui d'une touche (`"return"`, `"escape"`, `"r"`…), quand ce sous-arbre a le focus ou
// que rien ne l'a. La touche est prise : elle ne remonte pas plus haut.
struct VekaElement *veka_on_key_press(struct VekaElement *element,
                                      const char *key,
                                      VekaActionFn callback,
                                      void *user);

// Déclenche le bouton du sous-arbre depuis n'importe où dans la fenêtre : `"escape"` et 0 pour
// annuler, `"s"` et `VEKA_MODIFIER_COMMAND` pour ⌘S / Ctrl+S…
struct VekaElement *veka_keyboard_shortcut(struct VekaElement *element,
                                           const char *key,
                                           uint32_t modifiers);

// `view` in front of `element`, at its size and aligned in it (a badge: `VEKA_ALIGNMENT2D_TOP_TRAILING`).
// Both are consumed.
struct VekaElement *veka_overlay(struct VekaElement *element,
                                 struct VekaElement *view,
                                 enum VekaAlignment2d alignment_);

// `view` behind `element`, at its size and aligned in it (`veka_background` fills a color). Both are
// consumed.
struct VekaElement *veka_background_view(struct VekaElement *element,
                                         struct VekaElement *view,
                                         enum VekaAlignment2d alignment_);

// `element` shows only where `mask` is opaque; `mask` is proposed the size of `element`. Both are
// consumed.
struct VekaElement *veka_mask(struct VekaElement *element,
                              struct VekaElement *mask,
                              enum VekaAlignment2d alignment_);

// `element` takes its ideal size on the chosen axes, whatever is proposed (a text that does not wrap).
struct VekaElement *veka_fixed_size(struct VekaElement *element,
                                    bool horizontal,
                                    bool vertical);

// In a stack, the views of higher priority get their space first (0 by default).
struct VekaElement *veka_layout_priority(struct VekaElement *element, float priority);

// Puts the center of `element` at (`x`, `y`) of the space proposed, which it all takes.
struct VekaElement *veka_position(struct VekaElement *element, float x, float y);

// Among its siblings, a view of higher index is drawn above and takes the pointer first (0 by default).
struct VekaElement *veka_z_index(struct VekaElement *element,
                                 float index);

// How the content is aligned in the last `veka_frame` of `element` (centered by default).
struct VekaElement *veka_frame_alignment(struct VekaElement *element,
                                         enum VekaAlignment2d alignment_);

// `count` lignes construites à la demande par `row(cx, i, user)`, à mettre dans `veka_lazy_vstack` ou
// `veka_lazy_hstack` : seules les lignes proches de la zone visible sont construites, au moment où elles
// vont se voir. `user` doit rester valide tant que la vue existe.
struct VekaElement *veka_for_each(size_t count,
                                  VekaRowFn row,
                                  void *user);

// Pile verticale paresseuse : dans une `veka_scroll_view`, seules les lignes proches de la zone visible
// sont construites. Les `count` éléments (des vues ou des `veka_for_each`) sont consommés.
struct VekaElement *veka_lazy_vstack(float spacing,
                                     struct VekaElement *const *items,
                                     size_t count);

// Pile horizontale paresseuse. Les `count` éléments sont consommés.
struct VekaElement *veka_lazy_hstack(float spacing, struct VekaElement *const *items, size_t count);

// Pile verticale dont les enfants sont alignés à gauche, au centre ou à droite. Les `count` éléments
// sont consommés.
struct VekaElement *veka_vstack_aligned(float spacing,
                                        enum VekaAlignment alignment,
                                        struct VekaElement *const *items,
                                        size_t count);

// Pile horizontale dont les enfants sont alignés en haut, au centre ou en bas. Les `count` éléments
// sont consommés.
struct VekaElement *veka_hstack_aligned(float spacing,
                                        enum VekaAlignment alignment,
                                        struct VekaElement *const *items,
                                        size_t count);

// Une liste qui défile et ne construit que les lignes visibles, avec des filets entre les lignes.
// `selection` est un état entier (ou NULL : pas de sélection) qui vaut l'identité de la ligne choisie
// (son `veka_id`, sinon sa place), ou -1 quand rien n'est choisi. Les `count` éléments (des
// `veka_for_each`, des `veka_section` ou des vues) sont consommés.
struct VekaElement *veka_list(struct VekaState *selection,
                              struct VekaElement *const *items,
                              size_t count);

// Une section de `veka_list` : un titre au-dessus des lignes et un texte en dessous (NULL : aucun).
// Les `count` éléments sont consommés.
struct VekaElement *veka_section(const char *header,
                                 const char *footer,
                                 struct VekaElement *const *items,
                                 size_t count);

// Le style des listes du sous-arbre.
struct VekaElement *veka_list_style(struct VekaElement *element, enum VekaListStyle style);

// Suppr (ou ⌫) dans une liste du sous-arbre appelle `callback` avec les identités des lignes choisies,
// dans l'ordre. Les lignes identifiées par un texte (en `.vk`) ne sont pas passées.
struct VekaElement *veka_on_delete(struct VekaElement *element,
                                   VekaDeleteFn callback,
                                   void *user);

// A lazy vertical grid: the `count` elements (views or `veka_for_each`, consumed) fill rows of the
// `column_count` columns; in a `veka_scroll_view`, only the rows near the visible part are built.
// `spacing` is between rows, `column_spacing` between columns.
struct VekaElement *veka_lazy_vgrid(const struct VekaGridItem *columns,
                                    size_t column_count,
                                    float spacing,
                                    float column_spacing,
                                    struct VekaElement *const *items,
                                    size_t count);

// Makes a live image of `width` x `height` pixels from `count` native textures of that size (one mip level,
// one sample, alpha premultiplied). Give two or three, filled in turn, so that none is written while a window
// reads it.
//
// Windows: NT handles of shared textures. Direct3D 11: made with `D3D11_RESOURCE_MISC_SHARED |
// D3D11_RESOURCE_MISC_SHARED_NTHANDLE` (no keyed mutex), then `IDXGIResource1::CreateSharedHandle`. Direct3D
// 12: made with `D3D12_HEAP_FLAG_SHARED` and `D3D12_RESOURCE_FLAG_ALLOW_SIMULTANEOUS_ACCESS`, then
// `ID3D12Device::CreateSharedHandle`. Veka keeps its own copies: close your handles when you like. They must
// come from the GPU of the window (`veka_window_gpu`). macOS: `id<MTLTexture>` of the system's default
// device, retained by Veka.
//
// Nothing is drawn until the first `veka_live_image_show`. NULL on error.
struct VekaLiveImage *veka_live_image_new(const uint64_t *textures,
                                          size_t count,
                                          uint32_t width,
                                          uint32_t height,
                                          enum VekaTextureFormat format);

// An image view that shows the live image. Same modifiers as other images (`"resizable"`, `"aspectRatio"`…).
struct VekaElement *veka_image_live(const struct VekaLiveImage *live);

// Gives the picture of what is behind the window of `element` (its root view), so that the glass, the Abstract
// Waves and the blurred materials of a transparent window bend it. `picture` is any image (`veka_image_live`,
// `veka_image_rgba`, `veka_image_decode`…; taken) and `frame` is where it lies, in points on the screen (the
// `x`, `y`, `width` and `height` of a `VekaScreen` for a picture of that whole screen), or in points of the view
// in a host. It shows only through a material: elsewhere the window stays transparent. Takes `element` and gives
// it back.
struct VekaElement *veka_behind_window(struct VekaElement *element,
                                       struct VekaElement *picture,
                                       struct VekaRect frame);

// Texture number `texture` (from 0) holds a new frame: only the windows that show the image draw again. From
// any thread. The GPU must be done writing the texture (wait for your fence, or for a `D3D11_QUERY_EVENT`).
void veka_live_image_show(const struct VekaLiveImage *live,
                          size_t texture);

// Lets the textures go; the views that still show the image draw nothing. Call it once no thread calls
// `veka_live_image_show` for it.
void veka_live_image_free(struct VekaLiveImage *live);

// Calls `f(user)` on the main thread, soon, from any thread: it may change what the views read, open a
// window… `user` must live until then. What is given before the app runs waits for it.
void veka_run_on_main_thread(VekaMainThreadFn f,
                             void *user);

// Adds the translations of the `.vktrad` (or `.xcstrings`) file at `path` (UTF-8). 0, or -1 with
// `veka_last_error` when the file can't be read.
int32_t veka_strings_load(const char *path);

// Adds the translations of `json`, the text of a `.vktrad` file (UTF-8, copied). 0, or -1.
int32_t veka_strings_load_source(const char *json);

// Forgets every catalog.
void veka_strings_clear(void);

// The translation of `key` (UTF-8) in the language of the system, or `key` itself. Valid until the next
// call.
const char *veka_localized(const char *key);

// A text shown as it is, never translated (a name, a value), as SwiftUI's `Text(verbatim:)`.
struct VekaElement *veka_text_verbatim(const char *content);

// The views inside `element` (consumed) speak `identifier` (`"fr-FR"`, `"ar"`): their texts are
// translated and they read right to left for Arabic or Hebrew. Texts are translated when they are made,
// so only those of the components below it change.
struct VekaElement *veka_locale(struct VekaElement *element,
                                const char *identifier);

// The language of the system for a host app (`"fr-FR"`): its texts and formats follow it. 0, or -1.
int32_t veka_host_set_locale(struct VekaHost *host, const char *identifier);

// Abstract Waves with Veka's settings: amplitude 2, waves of 81 points, refraction 26.7, dispersion 8,
// the Veka palette, always colored, interactive, corners of 16 (the Flow 6.0 prototype had amplitude 0.65,
// refraction 26, dispersion 1.9 and the `VekaWavesTuning` values in parentheses).
struct VekaAbstractWaves veka_abstract_waves_default(void);

// Places Abstract Waves behind `element` (consumed). `waves` (NULL: the defaults) sets the matter;
// `spectrum` (consumed, NULL: from the palette or the accent) gives its colors: a gradient (its start,
// middle and end) or one color (with two neighbours drawn from it).
struct VekaElement *veka_abstract_waves(struct VekaElement *element,
                                        const struct VekaAbstractWaves *waves,
                                        struct VekaPaint *spectrum);

// One surface of Abstract Waves for every `veka_abstract_waves` (and `veka_glass`) of `element`
// (consumed): their shapes fuse like drops closer than `smoothness` points, with one continuous matter.
// A material inside a member (a slider over a panel) stays a surface of its own, drawn over the group.
struct VekaElement *veka_abstract_waves_group(struct VekaElement *element,
                                              float smoothness,
                                              const struct VekaAbstractWaves *waves,
                                              struct VekaPaint *spectrum);

// A material of this `style`, with Veka's settings. Give it to `veka_material` or `veka_material_group`.
struct VekaMaterial *veka_material_new(enum VekaMaterialStyle style);

// A copy of a material, to lay the same one on several views. `material` stays yours.
struct VekaMaterial *veka_material_copy(const struct VekaMaterial *material);

// Frees a material given to no function.
void veka_material_free(struct VekaMaterial *material);

// Sets one number of `material`. Returns 0, or -1 on an error (`veka_last_error`), as every
// `veka_material_set…`.
int32_t veka_material_set(struct VekaMaterial *material,
                          enum VekaMaterialSetting setting,
                          float value);

// The shape of the surface (a rounded rectangle of 16 points otherwise). `corner_radius` only serves
// `RoundedRectangle`.
int32_t veka_material_set_shape(struct VekaMaterial *material,
                                enum VekaBackdropShape shape,
                                float corner_radius);

// The colors, from a palette. Without one: Veka's, or those of the app's tint where it set one.
int32_t veka_material_set_palette(struct VekaMaterial *material, enum VekaWavesPalette palette);

// The colors, from a paint (consumed): a gradient (its start, middle and end) or one color (with two
// neighbours drawn from it). Wins over the palette.
int32_t veka_material_set_spectrum(struct VekaMaterial *material,
                                   struct VekaPaint *spectrum);

// When the surface shows its colors. Every style but `AbstractWaves` starts neutral (`Monochrome`).
int32_t veka_material_set_chroma(struct VekaMaterial *material, enum VekaWavesChroma chroma);

// Whether a press dents the surface and sends a pulse through it (true).
int32_t veka_material_set_interactive(struct VekaMaterial *material, bool interactive);

// Experimental: pressed, the surface swells and stretches toward the pointer (false).
int32_t veka_material_set_elastic(struct VekaMaterial *material, bool elastic);

// Lays `material` behind `element` (both consumed):
// `veka_material(view, veka_material_new(VEKA_MATERIAL_STYLE_REGULAR))`.
struct VekaElement *veka_material(struct VekaElement *element, struct VekaMaterial *material);

// One surface of `material` for every material and glass of `element` (both consumed): their shapes fuse
// like drops closer than `smoothness` points.
struct VekaElement *veka_material_group(struct VekaElement *element,
                                        float smoothness,
                                        struct VekaMaterial *material);

// Experimental: in a `veka_material_group`, the views with the same `id` make one shape, even apart. After
// `veka_material`. Takes `element` and gives it back.
struct VekaElement *veka_material_union(struct VekaElement *element,
                                        const char *id);

// Experimental: names the shape of a view in a `veka_material_group`. When it appears or disappears during
// an animation, its shape grows out of its neighbour and goes back into it. After `veka_material`. Takes
// `element` and gives it back.
struct VekaElement *veka_material_id(struct VekaElement *element,
                                     const char *id);

// Experimental: how the shape of a view in a `veka_material_group` enters and leaves it. After
// `veka_material`. Takes `element` and gives it back.
struct VekaElement *veka_material_transition(struct VekaElement *element,
                                             enum VekaMaterialTransition transition);

// Un bouton qui ouvre un menu. Les `count` éléments sont consommés : les `veka_button` sont les
// lignes (avec leur `veka_keyboard_shortcut` affiché à droite), les `veka_divider` des filets, un
// `veka_menu` un sous-menu, un `veka_toggle` une ligne cochée, un `veka_picker` un sous-menu de choix,
// une `veka_section` un groupe titré, le reste du texte qu'on ne choisit pas.
struct VekaElement *veka_menu(const char *title,
                              struct VekaElement *const *items,
                              size_t count);

// Donne à `element` (consommé) un menu qui s'ouvre au clic droit. Les `count` éléments sont consommés.
struct VekaElement *veka_context_menu(struct VekaElement *element,
                                      struct VekaElement *const *items,
                                      size_t count);

// Ajoute une barre d'outils au-dessus de `element` (consommé). Les `count` éléments sont rangés de gauche
// à droite ; un `veka_spacer` pousse les suivants à droite. Consommés eux aussi. Those that do not fit go
// into a « … » menu at the end of the bar (see `veka_overflow_stack`).
struct VekaElement *veka_toolbar(struct VekaElement *element,
                                 struct VekaElement *const *items,
                                 size_t count);

// A row that moves the items that do not fit into a « … » menu at its end. A `veka_button` becomes a line
// of the menu, a `veka_toggle` a checked line, a `veka_picker` or a `veka_menu` a submenu, a `veka_divider`
// a separator; the other views stay in the row. The `count` items are consumed.
struct VekaElement *veka_overflow_stack(float spacing,
                                        struct VekaElement *const *items,
                                        size_t count);

// How long `element` (consumed) stays in the row of a `veka_overflow_stack` or a `veka_toolbar`: the lowest
// priority goes into the « … » menu first (0 by default). `VEKA_OVERFLOW_NEVER` keeps it in the row.
struct VekaElement *veka_overflow_priority(struct VekaElement *element,
                                           float priority);

// The first of the `count` variants (consumed) that fits the room at its ideal size on `axes`
// (`VEKA_SCROLL_HORIZONTAL`, `VEKA_SCROLL_VERTICAL` or both), otherwise the last one. The largest first.
struct VekaElement *veka_view_that_fits(uint32_t axes,
                                        struct VekaElement *const *variants,
                                        size_t count);

// Des onglets : `titles[i]` est le titre de l'onglet dont la vue est `contents[i]` (consommées). `selection`
// est un état entier : le numéro de l'onglet choisi.
struct VekaElement *veka_tab_view(struct VekaState *selection,
                                  const char *const *titles,
                                  struct VekaElement *const *contents,
                                  size_t count);

// Une feuille modale au centre de la fenêtre tant que `is_presented` (un état booléen) est vrai. `element`
// et `content` sont consommés. Échap la ferme (l'état passe à faux).
struct VekaElement *veka_sheet(struct VekaElement *element,
                               struct VekaState *is_presented,
                               struct VekaElement *content);

// A panel on the trailing side of `element` while `is_presented` (a boolean state) is true, as
// `.inspector` of SwiftUI. `element` and `content` are consumed.
struct VekaElement *veka_inspector(struct VekaElement *element,
                                   struct VekaState *is_presented,
                                   struct VekaElement *content);

// Une bulle sous `element` tant que `is_presented` est vrai ; un clic à côté ou Échap la ferme. `element`
// et `content` sont consommés.
struct VekaElement *veka_popover(struct VekaElement *element,
                                 struct VekaState *is_presented,
                                 struct VekaElement *content);

// Calls `callback` on an Option click (Alt click on Windows) in a `TextEditor` of `element` (consumed),
// with the place clicked as for [`veka_on_cursor_change`], the pointer as the rectangle. The cursor does not
// move. `user` must stay valid as long as the view exists.
struct VekaElement *veka_on_option_click(struct VekaElement *element,
                                         VekaCursorFn callback,
                                         void *user);

// Appelle `callback` quand le curseur d'un `TextEditor` de `element` (consommé) bouge. `user` doit rester
// valide tant que la vue existe.
struct VekaElement *veka_on_cursor_change(struct VekaElement *element,
                                          VekaCursorFn callback,
                                          void *user);

// Un sélecteur de couleur : un libellé et une pastille qui ouvre des couleurs toutes faites et les curseurs
// R, V, B. `selection` est un état couleur (`veka_state_new_color`) ; `with_opacity` ajoute le curseur d'opacité.
struct VekaElement *veka_color_picker(const char *title,
                                      struct VekaState *selection,
                                      bool with_opacity);

// Une image à partir de pixels RGBA 8 bits (`width × height × 4` octets, alpha non prémultiplié) : copiés,
// le C garde les siens. Sans `veka_modifier(…, "resizable")` elle garde sa taille (un pixel, un point).
struct VekaElement *veka_image_rgba(uint32_t width,
                                    uint32_t height,
                                    const uint8_t *pixels);

// Une image à partir des octets d'un fichier PNG ou JPEG (copiés). NULL (et `veka_last_error`) si le
// format n'est pas reconnu ou si le fichier est abîmé.
struct VekaElement *veka_image_decode(const uint8_t *data,
                                      size_t len);

// `veka_context_menu` that opens only on `target`. A right click on a list row chooses it first.
struct VekaElement *veka_context_menu_on(struct VekaElement *element,
                                         enum VekaContextTarget target,
                                         struct VekaElement *const *items,
                                         size_t count);

// Every key pressed while this subtree has the focus (or nothing has it) goes to `callback`.
struct VekaElement *veka_on_any_key(struct VekaElement *element, VekaKeyFn callback, void *user);

// How a shortcut shows in a menu (`"⇧⌘S"` on the Mac, `"Ctrl+Shift+S"` elsewhere when `mac` is false),
// from a key name (`"s"`, `"f5"`, `"return"`) and modifiers. Valid until the next call; NULL for an
// unknown key.
const char *veka_key_label(const char *key,
                           uint32_t modifiers,
                           bool mac);

// A field that records a shortcut into `shortcut`, a text state (`"ctrl+shift+s"`, `""`: none): a click,
// then the keys (with Ctrl, ⌘ or Alt, or F1 to F24); Escape gives up, Backspace clears.
struct VekaElement *veka_shortcut_recorder(struct VekaState *shortcut);

// Calls `f(cx, x, y, user)` on a right click in `element`, before the context menu around it opens: a
// viewport selects the object under the pointer, and the menu shows for it. Put it inside
// `veka_context_menu`: `veka_context_menu(veka_on_right_click(viewport, f, user), items, n)`.
struct VekaElement *veka_on_right_click(struct VekaElement *element,
                                        VekaRightClickFn f,
                                        void *user);

// The context menus of `element` open on the release of the right button, and only if the pointer did
// not move (`on`): a drag with the right button (an orbit in a viewport) opens none, even when a gesture
// takes the button (`veka_spatial_tap_gesture_buttons`).
struct VekaElement *veka_context_menu_on_release(struct VekaElement *element,
                                                 bool on);

// `accepts(x, y, user)` says whether a right click there opens the context menu around `element`: `false`
// opens none (nothing to select under the pointer). Put it inside `veka_context_menu`, with
// `veka_on_right_click` to select.
struct VekaElement *veka_context_menu_accepts(struct VekaElement *element,
                                              VekaContextAcceptsFn accepts,
                                              void *user);

// Opens the context menu of the view at (`x`, `y`) in the window, as a right click there would. Call it
// from a callback; it takes effect at the end of the current event.
void veka_context_menu_open(float x,
                            float y);

// Opens the context menu of the view under the pointer (a menu key, Shift+F10).
void veka_context_menu_open_at_pointer(void);

// Puts `element` (consumed) at its place in the `veka_toolbar` (or the bar of the stack) around.
struct VekaElement *veka_toolbar_item(struct VekaElement *element,
                                      enum VekaToolbarItemPlacement placement);

// The title of `element` (consumed) in the toolbar around it; in a stack, the title of the page on top.
struct VekaElement *veka_navigation_title(struct VekaElement *element,
                                          const char *title);

// A stack of pages over `root` (consumed): a `veka_navigation_link` shows the page of its value, built by
// a `veka_navigation_destination` inside the stack; the back button of the toolbar, ⌘[ or Alt+← goes
// back. `path`: a text state that keeps the values of the pages, one per line (NULL: the stack keeps it).
struct VekaElement *veka_navigation_stack(struct VekaElement *root,
                                          struct VekaState *path);

// A row that shows the page of `value` in the stack around.
struct VekaElement *veka_navigation_link(const char *title, const char *value);

// The pages of the values of the stack around: `page(cx, value, user)` builds the page of `value` (NULL:
// another destination builds it). `element` is consumed.
struct VekaElement *veka_navigation_destination(struct VekaElement *element,
                                                VekaPageFn page,
                                                void *user);

// Columns side by side: `sidebar`, an optional `content` (NULL: two columns) and `detail`, all consumed;
// a button of the toolbar hides the sidebar. `visibility`: a text state (`"all"`, `"doubleColumn"`,
// `"detailOnly"`) that keeps which columns are shown, or NULL.
struct VekaElement *veka_navigation_split_view(struct VekaElement *sidebar,
                                               struct VekaElement *content,
                                               struct VekaElement *detail,
                                               struct VekaState *visibility);

// The width of a column of a `veka_navigation_split_view` (put on the column, consumed).
struct VekaElement *veka_navigation_split_view_column_width(struct VekaElement *element,
                                                            float min,
                                                            float ideal,
                                                            float max);

// A search field for the text state `text`, in the toolbar around `element` (consumed), or at its top
// (`VEKA_SEARCH_FIELD_PLACEMENT_SIDEBAR`). `prompt` is shown while it is empty (NULL: « Search »). ⌘F
// goes to it.
struct VekaElement *veka_searchable(struct VekaElement *element,
                                    struct VekaState *text,
                                    enum VekaSearchFieldPlacement placement,
                                    const char *prompt);

// Suggestions (the `count` elements, consumed) under the search field of the `veka_searchable` around
// `element` (consumed) while one types.
struct VekaElement *veka_search_suggestions(struct VekaElement *element,
                                            struct VekaElement *const *items,
                                            size_t count);

// The text a search suggestion (`element`, consumed) puts in the field when it is chosen.
struct VekaElement *veka_search_completion(struct VekaElement *element, const char *text);

// Des panneaux côte à côte, séparés par des poignées que l'on glisse. Les `count` éléments sont
// consommés. `.frame(minWidth:…)` (par `veka_modifier`) règle chaque panneau.
struct VekaElement *veka_hsplit_view(struct VekaElement *const *items,
                                     size_t count);

// Des panneaux l'un sous l'autre, séparés par des poignées. Les `count` éléments sont consommés.
struct VekaElement *veka_vsplit_view(struct VekaElement *const *items,
                                     size_t count);

// A split view whose shares are kept by the app (to save a layout): side by side, or one under the other
// when `vertical`. `fractions` (NULL: their ideal sizes) gives the share of each of the `count` panels
// (consumed), applied each time it changes; `changed` (may be NULL) gets the new shares when the person
// releases a handle.
struct VekaElement *veka_split_view_fractions(bool vertical,
                                              struct VekaElement *const *items,
                                              size_t count,
                                              const float *fractions,
                                              VekaFractionsFn changed,
                                              void *user);

// Un titre qui montre ou cache `content` (consommé). `is_expanded` : un état booléen qui garde
// l'ouverture ; NULL : le groupe la garde lui-même, replié au départ.
struct VekaElement *veka_disclosure_group(const char *title,
                                          struct VekaState *is_expanded,
                                          struct VekaElement *content);

// Un arbre dont chaque nœud se déplie. `parents` donne, pour chacun des `count` nœuds, le numéro de
// son parent, ou -1 pour un nœud du premier niveau. `row(cx, i, user)` construit la ligne du nœud `i`
// (seuls les nœuds dépliés sont construits). `user` doit rester valide tant que la vue existe.
struct VekaElement *veka_outline_group(const int32_t *parents,
                                       size_t count,
                                       VekaRowFn row,
                                       void *user);

// `veka_outline_group` with more: `selection`, an integer state holding the chosen node (its number, -1:
// none), shows the tree in a list whose rows are chosen with a click or the arrows; `expanded`, `count`
// booleans that say which nodes are open, read and written by the view (`NULL`: the view keeps them,
// closed at first); `reveal`, an integer state: when the code puts a node's number in it, its parents
// open and the list scrolls to it, then it goes back to -1. Each may be NULL. `expanded` and `user`
// must stay valid as long as the view exists; a change made to `expanded` by the C code shows at the next
// change of a state.
struct VekaElement *veka_outline_group_ex(const int32_t *parents,
                                          size_t count,
                                          VekaRowFn row,
                                          void *user,
                                          struct VekaState *selection,
                                          bool *expanded,
                                          struct VekaState *reveal);

// Loads the plugin whose package is the folder `dir` (its `plugin.vk` and its library), with the checks of
// Veka's own apps: its interface (`abi`), the version of Veka it needs, and the safe mode (a plugin that
// crashed Veka while loading is skipped once; `VEKA_SAFE_MODE=1` loads none). Its `.vk` functions and views
// work in the `.vk` files loaded **after** it. A plugin already loaded is not loaded again.
//
// Call it on the UI thread, before `veka_app_run` or `veka_host_new`. Returns 0, or -1 with the reason in
// `veka_last_error`.
int32_t veka_plugin_load(const char *dir);

// Loads every plugin of the folder `dir` (each package in its own folder, `dir/veka/dock/plugin.vk` or
// `dir/dock/plugin.vk`), like `veka_plugin_load`; when two have the same id, the newest version. Returns 0
// when all loaded, -1 otherwise: `veka_last_error` gives one reason per line, and the others are loaded.
int32_t veka_plugins_load(const char *dir);

// Calls the function `name` of a loaded plugin (`"prefix.name"`, `"dock.activate"`) with `count` arguments
// (`veka_string`, `veka_number`, `veka_int`, `veka_bool`…) and gives its result as text: a text as it is,
// a list one item per line, a number or a boolean written out. The text stays valid until the next call
// (copy it to keep it). NULL with the reason in `veka_last_error` when the function is unknown or fails.
const char *veka_plugin_call_text(const char *name,
                                  const struct VekaValue *args,
                                  size_t count);

// A view of a loaded plugin from C: `name` is `"prefix.Name"` (`"dock.Space"`), `params` its labelled
// arguments (`veka_string`, `veka_number`, a state with `veka_state_value`…), `children` the views of its
// block (consumed). NULL with the reason in `veka_last_error` when the view is unknown; an error of the
// plugin while building is shown in red in place of the view.
struct VekaElement *veka_plugin_view(const char *name,
                                     const struct VekaParam *params_ptr,
                                     size_t params_count,
                                     struct VekaElement *const *children,
                                     size_t children_count);

// `element` (consumed) as a one-page vector PDF: `width` and `height` offered to it (0: its ideal size).
// Its bytes, `*len` of them, valid until the next call; NULL on error.
const uint8_t *veka_pdf(struct VekaElement *element,
                        float width,
                        float height,
                        size_t *len);

// `element` (consumed) on pages of `paper_width` × `paper_height` points (595 × 842: A4) with `margin`
// points around, as many as its height needs. Same rules as `veka_pdf`.
const uint8_t *veka_pdf_pages(struct VekaElement *element,
                              float paper_width,
                              float paper_height,
                              float margin,
                              size_t *len);

// Prints `element` (consumed) with the print dialog of the system, on pages as `veka_pdf_pages` (0 for
// the paper: A4). `job_name` (UTF-8, NULL: "Veka") names it in the queue. 1: printed, 0: cancelled, -1
// with `veka_last_error`.
int32_t veka_print(struct VekaElement *element,
                   const char *job_name,
                   float paper_width,
                   float paper_height,
                   float margin);

// Une vue qui défile : `axes` est `VEKA_SCROLL_VERTICAL`, `VEKA_SCROLL_HORIZONTAL` ou les deux.
// `content` est consommé.
struct VekaElement *veka_scroll_view(uint32_t axes, struct VekaElement *content);

// Les barres des vues qui défilent dans le sous-arbre.
struct VekaElement *veka_scroll_indicators(struct VekaElement *element,
                                           enum VekaScrollIndicators visibility);

// Les vues qui défilent dans le sous-arbre ne bougent plus (`true`).
struct VekaElement *veka_scroll_disabled(struct VekaElement *element, bool disabled);

// Les bords élastiques des vues qui défilent dans le sous-arbre.
struct VekaElement *veka_scroll_bounce(struct VekaElement *element, enum VekaScrollBounce bounce);

// Fait défiler jusqu'à la vue qui porte `veka_id(…, id)`, son point `anchor` aligné sur le même point
// de la vue qui défile. Animé dans `veka_with_animation`. À appeler dans une action.
void veka_scroll_to(int64_t id,
                    struct VekaUnitPoint anchor);

// Comme `veka_scroll_to`, avec un identifiant texte (`.id("haut")` en `.vk`).
void veka_scroll_to_named(const char *id, struct VekaUnitPoint anchor);

// Where the scroll views inside `element` stop: a page at a time, or on the edge of a view.
struct VekaElement *veka_scroll_target_behavior(struct VekaElement *element,
                                                enum VekaScrollTargetBehavior behavior);

// The views of the container `element` (a stack) are where a view-aligned scroll view stops, and the
// ids `veka_scroll_position` names (their `veka_id`).
struct VekaElement *veka_scroll_target_layout(struct VekaElement *element);

// The scroll views inside `element` draw their content past their edges.
struct VekaElement *veka_scroll_clip_disabled(struct VekaElement *element);

// Space around the content of the scroll views inside `element`, inside their edges.
struct VekaElement *veka_content_margins(struct VekaElement *element,
                                         float top,
                                         float leading,
                                         float bottom,
                                         float trailing);

// A size taken from the nearest scroll view (the window otherwise): on the axes of `axes`
// (`VEKA_SCROLL_HORIZONTAL`, `VEKA_SCROLL_VERTICAL` or both), `span` of `count` equal parts with `spacing`
// between them.
struct VekaElement *veka_container_relative_frame(struct VekaElement *element,
                                                  uint32_t axes,
                                                  uint32_t count,
                                                  uint32_t span,
                                                  float spacing);

// Ties the view at the start of the scroll view `element` to `id` (an integer state): the `veka_id` of
// the views of its `veka_scroll_target_layout`. Scrolling changes the state; changing it scrolls there.
struct VekaElement *veka_scroll_position(struct VekaElement *element,
                                         struct VekaState *id);

// `visible(cx, visible, user)` when at least `threshold` (0 to 1) of `element` comes into its scroll
// view, then when it goes below.
struct VekaElement *veka_on_scroll_visibility_change(struct VekaElement *element,
                                                     float threshold,
                                                     VekaVisibilityFn visible,
                                                     void *user);

// Changes how `element` is drawn as it enters and leaves its scroll view: `transition(phase, effect,
// user)` on each frame it moves. `axis`: 0 the one its scroll view scrolls on, `VEKA_SCROLL_HORIZONTAL` or
// `VEKA_SCROLL_VERTICAL`.
struct VekaElement *veka_scroll_transition(struct VekaElement *element,
                                           uint32_t axis,
                                           VekaScrollTransitionFn transition,
                                           void *user);

// An effect computed from the frame of `element`: `effect(frame, effect, user)` on each frame it moves.
// The layout does not change.
struct VekaElement *veka_visual_effect(struct VekaElement *element,
                                       VekaVisualEffectFn effect,
                                       void *user);

// Changes the color of each pixel of `element` with
// `fn effect(position: vec2f, color: vec4f, …) -> vec4f`. Takes `element`.
//
// # Safety
// `element` comes from this API and was not consumed; `shader` as in `VekaShader`.
struct VekaElement *veka_color_effect(struct VekaElement *element, const struct VekaShader *shader);

// Moves the pixels of `element` with `fn effect(position: vec2f, …) -> vec2f`, which returns where each
// pixel is read from, no farther than `max_x`, `max_y` points. Takes `element`.
//
// # Safety
// As `veka_color_effect`.
struct VekaElement *veka_distortion_effect(struct VekaElement *element,
                                           const struct VekaShader *shader,
                                           float max_x,
                                           float max_y);

// Like `veka_color_effect`, where the function also reads the view around the pixel with
// `layer(position)`, no farther than `max_x`, `max_y` points. Takes `element`.
//
// # Safety
// As `veka_color_effect`.
struct VekaElement *veka_layer_effect(struct VekaElement *element,
                                      const struct VekaShader *shader,
                                      float max_x,
                                      float max_y);

// A new model handle. The C keeps its data; free it with `veka_shared_free` once no view uses it.
struct VekaShared *veka_shared_new(void);

void veka_shared_free(struct VekaShared *shared);

// The view being evaluated reads the whole model: call it in a body (it does nothing elsewhere).
void veka_shared_read(const struct VekaShared *shared);

// The view being evaluated reads the field `field` of the model (a number the C chooses): it is
// evaluated again only when that field (or the whole model) changes.
void veka_shared_read_key(const struct VekaShared *shared, uint32_t field);

// The model changed: every view that read it is evaluated again before the next frame.
void veka_shared_changed(const struct VekaShared *shared);

// The field `field` of the model changed: the views that read it (or the whole model) are evaluated
// again before the next frame.
void veka_shared_changed_key(const struct VekaShared *shared, uint32_t field);

// A view evaluated on its own: `setup` (its states) then `body`, called again when one of its states or
// a model it read (`veka_shared_read`) changes, without evaluating the view around it. Two views at the
// same place with the same `body` are the same view (they keep their states). `user` must stay valid
// while the view exists.
struct VekaElement *veka_view(VekaSetupFn setup,
                              VekaBodyFn body,
                              void *user);

// Puts `value` under `name` in the environment of `element` and of the views inside it, read with
// `veka_environment_get_pointer`. Veka does not own it: it must stay valid while the view exists.
struct VekaElement *veka_environment_pointer(struct VekaElement *element,
                                             const char *name,
                                             void *value);

// The pointer put under `name` above the view being evaluated, or NULL.
void *veka_environment_get_pointer(const char *name);

// Puts the number `value` under `name` in the environment of `element` and of the views inside it.
struct VekaElement *veka_environment_number(struct VekaElement *element,
                                            const char *name,
                                            double value);

// The number put under `name` above the view being evaluated, or `fallback`.
double veka_environment_get_number(const char *name, double fallback);

// `element` gives the number `value` for the preference `name` to its ancestors (instead of the values
// of the views inside it).
struct VekaElement *veka_preference(struct VekaElement *element,
                                    const char *name,
                                    double value);

// Calls `changed` with the number of the preference `name` in `element` (the values of the views inside
// it combined with `reduce`, `fallback` when none gives one), once it is known and each time it
// changes, after the frame is laid out. `user` must stay valid while the view exists.
struct VekaElement *veka_on_preference_change(struct VekaElement *element,
                                              const char *name,
                                              enum VekaPreferenceReduce reduce,
                                              double fallback,
                                              VekaPreferenceFn changed,
                                              void *user);

// Crée un état entier (la première fois) ou retrouve le même (les fois suivantes).
struct VekaState *veka_state_new_int(struct VekaContext *_cx, int64_t initial);

int64_t veka_state_get_int(struct VekaContext *_cx, struct VekaState *s);

// Change la valeur : la vue sera reconstruite avant la prochaine image.
void veka_state_set_int(struct VekaContext *_cx, struct VekaState *s, int64_t value);

struct VekaState *veka_state_new_number(struct VekaContext *_cx, double initial);

double veka_state_get_number(struct VekaContext *_cx, struct VekaState *s);

void veka_state_set_number(struct VekaContext *_cx, struct VekaState *s, double value);

struct VekaState *veka_state_new_bool(struct VekaContext *_cx, bool initial);

bool veka_state_get_bool(struct VekaContext *_cx, struct VekaState *s);

void veka_state_set_bool(struct VekaContext *_cx, struct VekaState *s, bool value);

// Crée un état couleur (la première fois) ou retrouve le même (les fois suivantes).
struct VekaState *veka_state_new_color(struct VekaContext *_cx, struct VekaColor initial);

struct VekaColor veka_state_get_color(struct VekaContext *_cx, struct VekaState *s);

void veka_state_set_color(struct VekaContext *_cx, struct VekaState *s, struct VekaColor value);

// A whole number setting kept by the app under `key` (UTF-8, copied), `initial` until it has one: every view
// with the same key shares it, and it is there again at the next launch. Same rules as `veka_state_new_*`.
struct VekaState *veka_app_storage_new_int(struct VekaContext *_cx,
                                           const char *key,
                                           int64_t initial);

// A whole number value kept for this window under `key` (the tab it shows), found again when the window opens
// again.
struct VekaState *veka_scene_storage_new_int(struct VekaContext *_cx,
                                             const char *key,
                                             int64_t initial);

// A number setting kept by the app under `key` (UTF-8, copied), `initial` until it has one: every view
// with the same key shares it, and it is there again at the next launch. Same rules as `veka_state_new_*`.
struct VekaState *veka_app_storage_new_number(struct VekaContext *_cx,
                                              const char *key,
                                              double initial);

// A number value kept for this window under `key` (the tab it shows), found again when the window opens
// again.
struct VekaState *veka_scene_storage_new_number(struct VekaContext *_cx,
                                                const char *key,
                                                double initial);

// A boolean setting kept by the app under `key` (UTF-8, copied), `initial` until it has one: every view
// with the same key shares it, and it is there again at the next launch. Same rules as `veka_state_new_*`.
struct VekaState *veka_app_storage_new_bool(struct VekaContext *_cx,
                                            const char *key,
                                            bool initial);

// A boolean value kept for this window under `key` (the tab it shows), found again when the window opens
// again.
struct VekaState *veka_scene_storage_new_bool(struct VekaContext *_cx,
                                              const char *key,
                                              bool initial);

// A color setting kept by the app under `key` (UTF-8, copied), `initial` until it has one: every view
// with the same key shares it, and it is there again at the next launch. Same rules as `veka_state_new_*`.
struct VekaState *veka_app_storage_new_color(struct VekaContext *_cx,
                                             const char *key,
                                             struct VekaColor initial);

// A color value kept for this window under `key` (the tab it shows), found again when the window opens
// again.
struct VekaState *veka_scene_storage_new_color(struct VekaContext *_cx,
                                               const char *key,
                                               struct VekaColor initial);

// A text (NULL: "") setting kept by the app under `key` (UTF-8, copied), `initial` until it has one: every view
// with the same key shares it, and it is there again at the next launch. Same rules as `veka_state_new_*`.
struct VekaState *veka_app_storage_new_string(struct VekaContext *_cx,
                                              const char *key,
                                              const char *initial);

// A text (NULL: "") value kept for this window under `key` (the tab it shows), found again when the window opens
// again.
struct VekaState *veka_scene_storage_new_string(struct VekaContext *_cx,
                                                const char *key,
                                                const char *initial);

// Names the app (`"com.example.notes"`, UTF-8, copied): its settings are kept in `settings.json` in the
// folder of its data. `veka_app_run` uses the name of the program when none is given. Returns 0, or -1
// on error.
int32_t veka_app_set_id(const char *id);

// Forgets the setting `key` of the app: the views that keep it go back to their initial value.
int32_t veka_app_storage_remove(const char *key);

// Returns once every change of the settings is written (before the host app quits).
void veka_app_storage_flush(void);

// Host mode: the settings are kept by the host app (its save system, a game's profile) instead of a
// file. `load` is called now; `save` after each change. `user` is given back to both and stays valid as
// long as the interface. Returns 0, or -1 on error.
int32_t veka_app_storage_set_backend(VekaStorageLoadFn load,
                                     VekaStorageSaveFn save,
                                     void *user);

// Host mode: names the window of `host`'s view for `veka_scene_storage_new_*` (`"inventory"`, UTF-8,
// copied). Views with the same id find the same values. Returns 0, or -1 on error.
int32_t veka_host_set_scene_id(struct VekaHost *host,
                               const char *id);

// A table of `rows` rows in `count` columns, like SwiftUI's `Table`: a fixed header, columns resized by
// dragging their edge, a sort by a click on a sortable header, alternating rows. `cell(cx, row, column,
// user)` builds a cell (only the visible rows are built); `compare` (NULL: no sort) orders two rows in a
// column. `selection`: an integer state holding the chosen row (-1: none), or NULL. A row is known by its
// number. `user` must stay valid as long as the view exists.
struct VekaElement *veka_table(size_t rows,
                               const struct VekaTableColumn *columns,
                               size_t count,
                               VekaCellFn cell,
                               VekaCompareFn compare,
                               void *user,
                               struct VekaState *selection);

// Every other row of the lists in the subtree is shaded (`on`), or none (a table has it by default).
struct VekaElement *veka_alternating_row_backgrounds(struct VekaElement *element,
                                                     bool on);

// Lines between the cells of the tables in `element`: `vertical` between the columns, `horizontal` under
// each row, independent of the alternating rows (`veka_alternating_row_backgrounds`).
struct VekaElement *veka_table_grid_lines(struct VekaElement *element,
                                          bool vertical,
                                          bool horizontal);

// `callback` gets the size of every column of the tables in `element` when the person has resized one (at
// the release), so that the host keeps them (in its settings) and gives them back to `veka_table` at the
// next start. `user` must stay valid as long as the view exists.
struct VekaElement *veka_table_on_column_resize(struct VekaElement *element,
                                                VekaTableColumnsFn callback,
                                                void *user);

// The scroll views of the subtree start at the point (`x`, `y`) of their content, from (0, 0) at the top
// left to (1, 1) at the bottom right; at the bottom (`y` = 1), a view at the end stays there when its
// content grows, like a console.
struct VekaElement *veka_default_scroll_anchor(struct VekaElement *element,
                                               float x,
                                               float y);

// `callback` is called when the offset of a scroll view or a list (`element`), the size of its content or
// its own size change. `user` must stay valid as long as the view exists.
struct VekaElement *veka_on_scroll_geometry(struct VekaElement *element,
                                            VekaScrollGeometryFn callback,
                                            void *user);

// Adds an icon of the app in the menu bar of macOS or the notification area of Windows, as SwiftUI's
// `MenuBarExtra`. `system_image` names a symbol (`"bolt"`). `body` gives the menu: a `veka_vstack` of
// `veka_button`, `veka_toggle`, `veka_divider` and `veka_menu` (its lines), rebuilt when a state changes.
// An app with only this icon runs without a window until a `veka_quit_app()`. Returns 0, or -1 on error.
int32_t veka_app_menu_bar_extra(struct VekaApp *app,
                                const char *title,
                                const char *system_image,
                                VekaSetupFn setup,
                                VekaBodyFn body,
                                void *user);

// Quits the app, as the « Quit » command (each window is asked to close first). Call it in an action.
void veka_quit_app(void);

// Shows a notification of the system with `title` and `body` (macOS Notification Center, Windows toast;
// run by `cargo run`, it is written to the log). Returns 0, or -1 on error.
int32_t veka_notification_post(const char *title,
                               const char *body);

// Shows `notification`, with its subtitle and buttons. Returns 0, or -1 on error.
int32_t veka_notification_post_ex(const struct VekaNotification *notification);

// Asks the user whether the app may post notifications; `then(granted, user)` gets the answer.
void veka_notifications_request_authorization(VekaAuthorizationFn then, void *user);

// `f` is called when the user clicks a notification of the app or one of its buttons (NULL: no more).
void veka_notifications_on_response(VekaNotificationResponseFn f,
                                    void *user);

// A text read as Markdown: `**bold**`, `*italic*`, `~~struck~~`, `` `code` ``, `[link](url)`.
struct VekaElement *veka_text_markdown(const char *markdown);

// A page of Markdown: headings, lists, code blocks with Copy (` ```c tab ` blocks as tabs), tables and
// callouts. `veka_on_open_url` around it decides what its links do. Put it in a scroll view.
struct VekaElement *veka_markdown_view(const char *markdown);

// A view inside a text (a symbol), to join to other texts with `veka_text_concat`. `view` is consumed.
struct VekaElement *veka_text_view(struct VekaElement *view);

// `a + b`: one text whose pieces keep their attributes (texts and text modifiers); other views are put
// side by side. Both are consumed.
struct VekaElement *veka_text_concat(struct VekaElement *a,
                                     struct VekaElement *b);

// Bold text.
struct VekaElement *veka_bold(struct VekaElement *element);

// Italic text (the family's italic, or slanted glyphs when it has none).
struct VekaElement *veka_italic(struct VekaElement *element);

// Shows the texts and images of `element` as placeholders (`.redacted(reason:)`); the views keep their
// size and still react.
struct VekaElement *veka_redacted(struct VekaElement *element,
                                  enum VekaRedactionReason reason);

// Shows `element` as it is, even inside `veka_redacted` (`.unredacted()`).
struct VekaElement *veka_unredacted(struct VekaElement *element);

// Hides `element` when the reason is `VEKA_REDACTION_REASON_PRIVACY` (`.privacySensitive()`).
struct VekaElement *veka_privacy_sensitive(struct VekaElement *element);

// Text in the monospaced family.
struct VekaElement *veka_monospaced(struct VekaElement *element);

// Underlined text; `color` may be `NULL` (the text's color).
struct VekaElement *veka_underline(struct VekaElement *element,
                                   enum VekaLinePattern pattern,
                                   const struct VekaColor *color);

// Struck-through text; `color` may be `NULL` (the text's color).
struct VekaElement *veka_strikethrough(struct VekaElement *element,
                                       enum VekaLinePattern pattern,
                                       const struct VekaColor *color);

// Extra space after each character, in points (also `kerning`).
struct VekaElement *veka_tracking(struct VekaElement *element, float points);

// Raises the text (lowers it when negative), in points.
struct VekaElement *veka_baseline_offset(struct VekaElement *element, float points);

// At most `max_lines` lines (0: no limit), taking at least the height of `min_lines` lines.
struct VekaElement *veka_line_limit(struct VekaElement *element,
                                    uint32_t max_lines,
                                    uint32_t min_lines);

// Where a text too long for its lines loses its characters.
struct VekaElement *veka_truncation_mode(struct VekaElement *element, enum VekaTruncation mode);

// How the lines of a text are aligned with each other.
struct VekaElement *veka_multiline_text_alignment(struct VekaElement *element,
                                                  enum VekaTextAlignment alignment);

// Extra space between the lines of a text, in points.
struct VekaElement *veka_line_spacing(struct VekaElement *element, float points);

// The text may shrink down to `scale` (0 to 1) to fit before it is shortened.
struct VekaElement *veka_minimum_scale_factor(struct VekaElement *element, float scale);

// What a click on a link of the texts of `element` does.
struct VekaElement *veka_on_open_url(struct VekaElement *element, VekaOpenUrlFn open, void *user);

// The tip in the page: nothing while it is not to be shown.
struct VekaElement *veka_tip_view(const struct VekaTip *tip);

// The tip in a popover on `element` (consumed). A click beside it closes it for good.
struct VekaElement *veka_popover_tip(struct VekaElement *element, const struct VekaTip *tip);

// Counts one more `event`, for the tips that wait for it.
void veka_tip_donate(const char *event);

// The tip `id` is not shown again.
void veka_tip_invalidate(const char *id, enum VekaTipInvalidationReason reason);

// At most one new tip per `frequency`.
void veka_tips_frequency(enum VekaTipFrequency frequency);

// Forgets every tip and event: each tip is new again.
void veka_tips_reset(void);

// Shows every tip, whatever its rules and history.
void veka_tips_show_all_for_testing(void);

// Registers `callback`, the action that undoes a change, under `name` ("Rename", shown in the Edit menu
// as "Undo Rename"). What `callback` registers when it runs is the step that redoes the change. Veka calls
// `free(user)` (may be NULL) when it forgets the step. The changes registered during one click or key
// are one step.
void veka_undo_register(const char *name,
                        VekaActionFn callback,
                        void *user,
                        VekaFreeFn free);

// Opens a group: what is registered until `veka_undo_end_group` is one step named `name` (may be NULL:
// the name of its first change).
void veka_undo_begin_group(const char *name);

// Closes the group opened by `veka_undo_begin_group`.
void veka_undo_end_group(void);

// Undoes the last step. `false` when there is none.
bool veka_undo_undo(void);

// Redoes the last step undone. `false` when there is none.
bool veka_undo_redo(void);

// There is a step to undo (`redo`: to redo).
bool veka_undo_can_undo(bool redo);

// The name of the step Undo (`redo`: Redo) would run, `""` when there is none. Valid until the next call.
const char *veka_undo_action_name(bool redo);

// Keeps at most `levels` steps to undo (0: no limit, the default).
void veka_undo_set_levels(size_t levels);

// Forgets every step.
void veka_undo_remove_all(void);

// Couleur opaque.
struct VekaColor veka_rgb(float r, float g, float b);

// Couleur avec opacité.
struct VekaColor veka_rgba(float r, float g, float b, float a);

// Couleur depuis un entier `0xRRGGBB`.
struct VekaColor veka_hex(uint32_t rgb);

// A state as a parameter (`veka_state_new_…` of the same `kind`), read and changed by the view: like
// `$name` in `.vk`, for a view of a plugin (`veka_plugin_view`) or a parameter that takes a state.
struct VekaValue veka_state_value(struct VekaState *state,
                                  enum VekaStateKind kind);

struct VekaValue veka_bool(bool value);

struct VekaValue veka_int(int64_t value);

struct VekaValue veka_number(double value);

// Chaîne UTF-8, copiée au moment de la construction de l'élément.
struct VekaValue veka_string(const char *value);

struct VekaValue veka_color(struct VekaColor value);

// Valeur d'énumération par son nom : `veka_enum("title")`.
struct VekaValue veka_enum(const char *name);

struct VekaValue veka_action(VekaActionFn callback, void *user);

// Like `veka_action`, but the action owns `user`: `free(user)` is called when Veka no longer needs the
// action (the view that holds it is gone), never before. For views built again and again (a plugin's
// views): each build gives its own `user`. The value is consumed by the element it is given to: give it
// once. With a NULL `callback`, `free(user)` is called at once and the value is invalid.
struct VekaValue veka_action_owned(VekaActionFn callback,
                                   void *user,
                                   VekaFreeFn free);

// Une peinture comme valeur de paramètre (`fill`, `foregroundColor`…). Elle est copiée au moment
// de la construction de l'élément : le C la garde et la libère.
struct VekaValue veka_paint_value(const struct VekaPaint *paint);

// Un thème comme valeur de paramètre (modifier `theme`). Le C le garde.
struct VekaValue veka_theme_value(const struct VekaTheme *theme);

// Une spec d'animation comme valeur de paramètre.
struct VekaValue veka_animation_value(struct VekaAnimation animation);

// Une transition comme valeur de paramètre (copiée à l'usage : le C la garde).
struct VekaValue veka_transition_value(const struct VekaTransition *transition);

// The video at `url` (UTF-8): a path, `file://`, `http://` or `https://`. It opens when a view shows it, or when
// it plays. Keep it as long as the view: made in a body, it would start again at each evaluation.
struct VekaVideo *veka_video_new(const char *url);

void veka_video_free(struct VekaVideo *video);

// The video with its controls. Dragging looks around a VR one, the wheel or a pinch zooms.
struct VekaElement *veka_video_player(const struct VekaVideo *video);

// The picture of the video alone, to make one's own player.
struct VekaElement *veka_video_view(const struct VekaVideo *video);

// Plays, from the start again once it reached its end.
void veka_video_play(struct VekaVideo *video);

void veka_video_pause(struct VekaVideo *video);

// Opens it again after a failure.
void veka_video_reload(struct VekaVideo *video);

// Whether it plays. A body that reads it, or any other value of the video, is evaluated again when it changes.
bool veka_video_is_playing(const struct VekaVideo *video);

enum VekaVideoStatus veka_video_status(const struct VekaVideo *video);

// Where it is, in seconds.
double veka_video_time(const struct VekaVideo *video);

// How long it lasts, in seconds; 0 when it is not known (it loads, or it is a live stream).
double veka_video_duration(const struct VekaVideo *video);

// Goes to `seconds`, within its length.
void veka_video_seek(struct VekaVideo *video, double seconds);

// From 0 to 1.
double veka_video_volume(const struct VekaVideo *video);

void veka_video_set_volume(struct VekaVideo *video, double volume);

void veka_video_set_muted(struct VekaVideo *video, bool muted);

// Its speed, from 0.25 to 4; 1 is normal.
void veka_video_set_rate(struct VekaVideo *video, double rate);

// Starts again at its end.
void veka_video_set_loops(struct VekaVideo *video, bool loops);

// How its frames are read, when its name does not say it.
void veka_video_set_mode(struct VekaVideo *video,
                         enum VekaVideoProjection projection,
                         enum VekaVideoStereo stereo);

// Looks elsewhere in a VR video: `yaw` to the right and `pitch` up, in degrees. `zoom`: 1 is the usual angle. In a
// flat one, only `zoom` counts. 0, 0, 1 looks straight ahead again.
void veka_video_look(struct VekaVideo *video,
                     float yaw,
                     float pitch,
                     float zoom);

// Adds subtitles to those found beside the file: their name in the menu, and the text of a `.srt` or `.vtt`.
void veka_video_add_subtitles(struct VekaVideo *video,
                              const char *name,
                              const char *text);

// The subtitles shown, by their place among those of the video; -1: none.
void veka_video_show_subtitles(struct VekaVideo *video, int32_t index);

// Calls `f` each time the video reaches its end and stops there, instead of the one given before. NULL: nothing.
// `user` must stay valid as long as the video.
void veka_video_on_ended(struct VekaVideo *video,
                         void (*f)(void *user),
                         void *user);

// Charge un fichier `.vk` depuis son texte. NULL si le texte a des erreurs (`veka_last_error`
// les donne, une par ligne, avec leur position).
struct VekaVk *veka_vk_load(const char *source);

// Charge un fichier `.vk` depuis le disque ; ses `import` sont relatifs à son dossier.
struct VekaVk *veka_vk_load_file(const char *path);

// Remplace le texte du fichier ; les états des vues affichées gardent leurs valeurs. Renvoie 0,
// ou -1 si le nouveau texte a des erreurs (l'ancien reste alors en place).
int32_t veka_vk_reload(struct VekaVk *vk, const char *source);

// La vue `name` du fichier, comme un élément (à donner à une pile ou à renvoyer de `body`).
struct VekaElement *veka_vk_view(struct VekaVk *vk, const char *name);

// Donne ses données au fichier (`model` dans le `.vk`) ; consomme `model`. Les vues affichées
// sont ré-évaluées.
int32_t veka_vk_set_model(struct VekaVk *vk, struct VekaData *model);

// Installe le rappel d'événements du fichier (remplace le précédent).
int32_t veka_vk_on_event(struct VekaVk *vk, VekaVkEventFn f, void *user);

// Libère un fichier `.vk` (les vues déjà construites restent valables).
void veka_vk_free(struct VekaVk *vk);

// Ajoute une fenêtre qui affiche la vue `view` du fichier `path`, relu à chaud en debug. Rend le
// fichier chargé (pour `veka_vk_set_model` et `veka_vk_on_event`), à libérer avec
// `veka_vk_free` ; NULL en cas d'erreur.
struct VekaVk *veka_app_add_window_vk(struct VekaApp *app,
                                      const struct VekaWindowDesc *desc,
                                      const char *path,
                                      const char *view);

struct VekaData *veka_data_int(int64_t v);

struct VekaData *veka_data_float(double v);

struct VekaData *veka_data_bool(bool v);

// Un texte (copié). NULL si `s` n'est pas une chaîne UTF-8.
struct VekaData *veka_data_string(const char *s);

// Un tableau vide (`veka_data_push` le remplit).
struct VekaData *veka_data_array(void);

// Un enregistrement vide (`veka_data_set` le remplit).
struct VekaData *veka_data_record(void);

// Ajoute `item` à la fin du tableau `array` ; consomme `item`. Renvoie 0, ou -1.
int32_t veka_data_push(struct VekaData *array, struct VekaData *item);

// Donne au champ `key` de l'enregistrement `record` la valeur `value` ; consomme `value`.
int32_t veka_data_set(struct VekaData *record, const char *key, struct VekaData *value);

// Libère une donnée que le C n'a donnée à personne.
void veka_data_free(struct VekaData *d);

// La nature de `d` (`VEKA_DATA_KIND_NONE` pour NULL).
enum VekaDataKind veka_data_kind(const struct VekaData *d);

// Un nombre (entier ou non) ; 0 sinon.
double veka_data_as_float(const struct VekaData *d);

// Un entier (un nombre est arrondi vers zéro) ; 0 sinon.
int64_t veka_data_as_int(const struct VekaData *d);

bool veka_data_as_bool(const struct VekaData *d);

// La donnée en texte, copiée dans `buffer` (`size` octets, zéro final compris). Renvoie la
// longueur complète en octets (sans le zéro), même si elle ne tient pas.
size_t veka_data_text(const struct VekaData *d, char *buffer, size_t size);

// Le nombre d'éléments d'un tableau (ou de champs d'un enregistrement) ; 0 sinon.
size_t veka_data_len(const struct VekaData *d);

// L'élément `i` d'un tableau, emprunté (valable tant que `d` l'est) ; NULL hors du tableau.
const struct VekaData *veka_data_at(const struct VekaData *d, size_t i);

// Le champ `key` d'un enregistrement, emprunté (valable tant que `d` l'est) ; NULL s'il manque.
const struct VekaData *veka_data_get(const struct VekaData *d, const char *key);

// An empty web page. `profile` names where its cookies and its extensions are kept from one launch to the
// next (NULL: the app's own profile); two profiles share nothing. NULL on error.
struct VekaWebPage *veka_web_page_new(const char *profile);

// An empty web page that forgets everything once closed, without extensions.
struct VekaWebPage *veka_web_page_new_private(void);

// Frees a page. It closes once no view shows it. NULL is accepted.
void veka_web_page_free(struct VekaWebPage *page);

// Opens an address. Without a scheme, it gets `https://`.
void veka_web_page_load(struct VekaWebPage *page, const char *url);

// Shows a page written by the app.
void veka_web_page_load_html(struct VekaWebPage *page, const char *html);

// Reloads, stops, goes back or forward.
void veka_web_page_go(struct VekaWebPage *page, enum VekaWebAction action);

// A text of the page (UTF-8), valid until the next call. A view that reads it is drawn again when it changes.
const char *veka_web_page_text(const struct VekaWebPage *page,
                               enum VekaWebText text);

// Whether the page is loading. A view that reads it is drawn again when it changes.
bool veka_web_page_is_loading(const struct VekaWebPage *page);

// Whether there is a page before this one (`forward`: after it).
bool veka_web_page_can_go(const struct VekaWebPage *page, bool forward);

// Runs a script in the page; `done` (or NULL) gets its value, later, on the main thread.
void veka_web_page_call_javascript(struct VekaWebPage *page,
                                   const char *script,
                                   VekaWebScriptFn done,
                                   void *user);

// Asks `allow` before the page goes to another address: `false` stops it. NULL allows them all.
void veka_web_page_on_navigate(struct VekaWebPage *page, VekaWebNavigateFn allow, void *user);

// Shows a web page. It takes the space it is given. A page shows in one view at a time. The page stays the
// app's.
struct VekaElement *veka_web_view(const struct VekaWebPage *page);

// Shows a web page under a bar: Back, Forward, Reload, the address, and the extensions of its profile
// (`extensions`: shows their button). `search` is where the words typed in the bar are searched, an address
// with `%s` in their place (NULL: the one of Veka).
struct VekaElement *veka_web_browser(const struct VekaWebPage *page,
                                     const char *search,
                                     bool extensions);

// Installs a browser extension in a profile (NULL: the app's own): a folder, its `manifest.json`, a `.zip`, a
// `.crx` or a `.xpi`. Veka copies it, in the background.
void veka_web_extension_add(const char *profile,
                            const char *path);

// Turns an extension on or off.
void veka_web_extension_enable(const char *profile, const char *id, bool enabled);

// Removes an extension, and Veka's copy of it.
void veka_web_extension_remove(const char *profile, const char *id);

// Calls `each` with every extension of a profile, now. A view that calls it is drawn again when they change.
void veka_web_extensions(const char *profile,
                         VekaWebExtensionFn each,
                         void *user);

// Forgets the cookies, the storage and the cache of a profile (NULL: the app's own). Its extensions stay.
void veka_web_clear_data(const char *profile);

#ifdef __cplusplus
}  // extern "C"
#endif  // __cplusplus

#endif  /* VEKA_H */

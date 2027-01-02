//! The basic views, with SwiftUI's names: `Text`, `Rectangle`, `Capsule`, `Button`…

#![allow(non_snake_case)]

mod accessibility;
mod alert;
pub(crate) mod alignment_guide;
mod ambient;
mod anima;
mod async_image;
mod button;
mod canvas;
mod code;
mod color_picker;
mod commands;
mod control_group;
mod control_styles;
mod controls;
pub(crate) mod corners;
mod cursor;
mod custom_layout;
pub(crate) mod data_flow;
mod date_picker;
pub(crate) mod drag;
mod effects;
mod form;
mod geometry_reader;
mod gestures;
mod grid;
mod group_box;
mod host;
mod image;
mod indent;
pub(crate) mod jelly;
mod keyboard;
mod layout_modifiers;
mod lazy;
mod link;
mod list;
mod markdown;
pub(crate) mod material;
pub(crate) mod material_motion;
pub(crate) mod menu;
mod modifiers;
pub(crate) mod morph;
pub(crate) mod navigation;
mod outline;
mod overflow;
mod panel;
mod phase_animator;
mod present;
mod progress;
mod recorder;
mod redacted;
mod rich_editor;
mod rich_text;
mod scroll;
mod scroll_effects;
mod shader_effects;
mod shape;
mod share_link;
mod source_drop;
mod source_pick;
mod split;
mod symbol;
mod symbol_effect;
mod table;
mod text;
mod text_field;
mod tip;
mod unavailable;
mod video;
mod waves_controls;
mod web;
pub(crate) mod zoom;
pub(crate) use waves_controls::tooltip as waves_tooltip;
pub(crate) use waves_controls::{
    WINDOW_LIGHT_GROW, window_caption as waves_window_caption, window_light as waves_window_light,
    window_light_off as waves_window_light_off,
};

pub use accessibility::{
    AccessFocusBinding, AccessibilityAdjustmentDirection, AccessibilityChildBehavior, AccessibilityElement,
    AccessibilityHeadingLevel, AccessibilityPrim, AccessibilityTraits, AdjustFn,
};
pub use alert::{ActionRow, AlertAction, ButtonRole, ButtonRoleMark};
pub use alignment_guide::{AlignmentGuide, GuideFn, ViewDimensions};
pub use ambient::{AmbientBackground, ambient_amount, ambient_mesh};
pub use anima::{
    AnimationEndPrim, AnimationPrim, MatchedGeometryPrim, OffsetPrim, OnAppearPrim, OnChangePrim,
    OnCloseRequestPrim, OpacityPrim, RotationPrim, ScaleEffectPrim, TransitionPrim, value_key,
};
pub use async_image::{AsyncImage, AsyncImagePhase, AsyncImageView};
pub use button::{ButtonPrim, ButtonState, ButtonStyle};
pub use canvas::{Canvas, CanvasDraw, CanvasPrim, CanvasState, GraphicsContext};
pub use code::{CodeKind, CodeSyntax, code_color, highlight, highlight_colors};
pub use color_picker::{
    ChannelRange, ColorPicker, ColorPickerView, from_hsb, hex, hex_with_alpha, parse_hex, to_hsb,
};
pub(crate) use commands::menu_word;
pub(crate) use commands::take_standard_commands;
pub use commands::{
    CommandGroup, CommandGroupPlacement, CommandGroupPosition, CommandGroupPrim, CommandMenu,
    CommandMenuPrim, CommandsKey, CommandsPrim, MenuAction, MenuBar, MenuBarPrim, MenuBarState, MenuBarWith,
    MenuShortcutHint, MenuSpec, StandardCommandMark, app_menus, app_name, menu_bar_model,
    perform_standard_command, quit_app, set_app_name, standard_shortcut,
};
pub use control_group::{ControlGroup, ControlGroupPrim, ControlGroupStyle, ControlGroupStylePrim};
pub use control_styles::{
    ControlSize, ControlSizePrim, ControlStyles, DatePickerStyle, DatePickerStyleKey, FormStyle, GaugeStyle,
    LabelStyle, ProgressViewStyle, StyleModifier,
};
pub(crate) use controls::highlighted_row;
pub use controls::{
    Bind, DIVIDER_THICKNESS, Divider, DividerPrim, MenuItemPrim, MenuMessage, MenuPrim, MenuState, Picker,
    PickerPrim, PickerState, PickerStyle, Slider, SliderPrim, SliderState, Stepper, StepperPrim,
    StepperState, Toggle, TogglePrim, ToggleState, picker_element, picker_of,
};
pub use cursor::CursorAtPrim;
pub use custom_layout::{AnyLayout, Layout, LayoutPrim, LayoutSubviews, LayoutValue, LayoutValueKey};
pub use data_flow::{
    EnvKey, EnvValue, EnvironmentKey, OnPreferenceChange, PreferenceKey, PreferenceKeyId, PreferenceReader,
    PreferenceValue, Reducer,
};
pub use date_picker::{
    CalendarPrim, CalendarState, DateComponent, DateFieldPrim, DateFieldState, DatePicker,
    DatePickerComponents, DatePickerPrim, DatePickerValue, DatePickerView, FirstWeekday, format_date,
};
pub(crate) use drag::with_drop_operation;
pub use drag::{
    DragEndedFn, DragItem, DragSourcePrim, DraggablePrim, DropAccepts, DropAcceptsPrim, DropDestinationPrim,
    DropEvent, DropHint, DropHintFn, DropHintPrim, DropMoveFn, DropMovePrim, DropOperationFn,
    DropOperationPrim, DropProposal, FILE_KIND, HELP_DELAY, HelpContent, HelpPrim, Payload, TEXT_KIND,
    cancel_drag, drop_operation, help_rect,
};
pub use effects::{BackdropBlur, BackdropShader, BackdropShaderGroup, BackdropShaderPrim, CompositingGroup};
pub use form::{
    Form, FormPrim, FormSection, FormSectionPrim, FormSectionWith, FormState, LabeledContent,
    LabeledContentPrim, LabeledContentWith, form_rows_from_children,
};
pub use geometry_reader::{
    CoordinateSpace, CoordinateSpaceName, GeometryProxy, GeometryReader, GeometryReaderPrim,
};
pub use gestures::{
    ContentShapePrim, DragGesture, DragValue, GeometryChangePrim, Gesture, GesturePrim, GesturePriority,
    GestureState, HitTestingPrim, HoverPhase, HoverPrim, LongPressGesture, LongPressValue, MagnifyGesture,
    MagnifyValue, RotateGesture, RotateValue, ScrollWheelPrim, ScrollWheelValue, SpatialTapGesture,
    SpatialTapValue,
};
pub use grid::{
    Grid, GridCell, GridCellModifier, GridPrim, GridRow, GridRowPrim, GridRowWith, GridWith, UnsizedAxes,
};
pub(crate) use group_box::group_box;
pub use group_box::{GroupBox, GroupBoxPrim, GroupBoxWith};
pub use host::{FloatingWindow, FloatingWindowBuilder, FloatingWindowPrim, HostPassthroughPrim, ZoneHandler};
pub use image::{ContentMode, Image, ImageFilter, ImagePrim, ImageScaled};
pub use keyboard::{
    DefaultFocus, FocusBinding, FocusScope, FocusSection, Focusable, KeyPress, KeyPressPrim, KeyPressResult,
    KeyboardShortcut, paint_focus_ring,
};
pub(crate) use keyboard::{DefaultFocusState, handled as key_handled};
pub use layout_modifiers::{
    Alignment2D, Decoration, DecorationKind, FixedSize, LayoutPriority, Position, ZIndex,
};
pub use lazy::{
    ForEach, GridItem, IntoRows, LazyGrid, LazyRows, LazyStack, LazyState, LazyVGrid, LazyVGridView,
    grid_column_widths, lazy_stack,
};
pub use link::{Link, LinkPrim, LinkState, LinkWith};
pub use list::{
    IntoListPart, ListEnv, ListPart, ListPrim, ListRowPrim, ListSelection, ListState, ListStyle, OnDelete,
    OnMove, Section, SectionRows, list, list_parts_from_children,
};
pub use markdown::MarkdownView;
pub use material::{
    AbstractWaves, Chroma, Material, MaterialGroup, MaterialPrim, WavesPalette, spectrum_from_accent,
};
pub use material_motion::MaterialTransition;
pub use menu::{
    CheckmarkPrim, ContextAcceptsPrim, ContextMenuPrim, ContextMenuState, ContextMenuTarget, ContextOpened,
    ContextRequest, Menu, MenuButtonPrim, MenuWithIcon, RightClickPrim, SubmenuPrim, TabItemPrim, TabView,
    open_context_menu, tab_parts, tab_view_element,
};
pub use modifiers::{
    Background, CornerRadius, DISABLED_OPACITY, DisabledPrim, EnvModifier, Length, PreferredColorScheme,
    TapGesture,
};
pub use navigation::{
    BarKind, BarPrim, ColumnWidthPrim, DestinationPrim, NavigationLink, NavigationLinkPrim,
    NavigationLinkWith, NavigationPath, NavigationSplitView, NavigationSplitViewView,
    NavigationSplitViewVisibility, NavigationStack, NavigationStackPath, NavigationStackWith,
    NavigationTitlePrim, Navigator, NavigatorKey, PathAccess, SearchCompletionPrim, SearchFieldPlacement,
    SearchSuggestionsPrim, SearchablePrim, SidebarPrim, StackPrim, StackState, SuggestionsPanelPrim,
    ToolbarItem, ToolbarItemGroup, ToolbarItemPlacement, ToolbarItemPrim, ToolbarPrim, navigation_link,
    navigation_stack,
};
pub use outline::{DisclosureGroup, DisclosureGroupView, OutlineGroup, OutlineGroupView};
pub use overflow::{
    OVERFLOW_TITLE, OverflowMenuPrim, OverflowMenuState, OverflowPriority, OverflowPriorityPrim,
    OverflowStack, OverflowStackPrim, OverflowStackState, ViewThatFits, ViewThatFitsPrim, ViewThatFitsState,
    overflow_stack,
};
pub use panel::{PANEL_MARGIN, PANEL_RADIUS, Panel, PanelHeader, PanelHeaderPrim, PanelPrim};
pub use phase_animator::{PhaseTimerPrim, animation_length};
pub use present::{
    DismissPresentation, InteractiveDismissDisabled, LayerState, PresentPrim, Presentation, PresentationLayer,
};
pub use progress::{
    Gauge, GaugePrim, GaugeWith, ProgressPrim, ProgressView, ProgressViewValue, ProgressViewWith,
};
pub use recorder::{Shortcut, ShortcutRecorder};
pub use redacted::{RedactionPrim, RedactionReasons};
pub(crate) use redacted::{is_redacted, paint_placeholder, placeholder_color, text_bars};
pub(crate) use rich_editor::take_text_formats;
pub use rich_editor::{
    FormattingDefinitionPrim, MarkdownEditor, RTF, RichEditorPrim, RichEditorState, TextEditorValue,
    TextFormat, TextFormattingCommands, TextFormattingDefinition, toggle_text_format,
};
pub use rich_text::{
    AttributedString, ContentTransition, LineLimit, LinePattern, NumericDirection, OpenUrlHandler,
    TextAlignment, TextAttributes, TextContent, TextEnv, TextLine, TextModifier, TextTransition, Truncation,
};
pub use scroll::{
    ScrollAxes, ScrollBounce, ScrollEnv, ScrollGeometry, ScrollId, ScrollIndicators, ScrollPositionBinding,
    ScrollState, ScrollTargetBehavior, ScrollTargetLayoutPrim, ScrollViewPrim, ScrollViewProxy,
    ScrollViewReader, scroll_view,
};
pub(crate) use scroll::{has_scroll_requests, reveal_offset, take_scroll_requests};
pub use scroll_effects::{
    ContainerRelativeFramePrim, ScrollTransitionPhase, ScrollTransitionPrim, ScrollVisibilityPrim,
    VisualEffect, VisualEffectPrim, scroll_transition_phase,
};
pub use shader_effects::ShaderPrim;
pub use shape::ShapePrim;
pub use share_link::{ShareLink, ShareLinkItems, ShareLinkView};
pub use source_drop::{DropEdge, SourceDrop, SourceDropPrim};
pub(crate) use source_drop::{SourceDropState, SourceDropTarget};
pub(crate) use source_pick::PackedSource;
pub use source_pick::{SourceFrameHandler, SourcePickHandler, SourcePicker, SourcePos};
pub use split::{
    HSplitView, SPLIT_HANDLE, SplitState, SplitViewPrim, VSplitView, split_view, split_view_fractions,
};
pub use symbol::{
    ImageScale, Label, LabelPrim, LabelWith, SymbolColorRenderingMode, SymbolEnv, SymbolImage, SymbolPrim,
    SymbolRenderingMode, SymbolTile, SymbolVariableValueMode, SymbolVariants, SystemImage,
};
pub use symbol_effect::{
    EffectRepeat, EffectScope, EffectSpec, EffectTrigger, LayerMotion, ReplaceEffect, SymbolEffect,
    SymbolEffectKind, SymbolEffectOptions, WiggleDirection,
};
pub use table::{
    ColumnSize, OnColumnResize, Table, TableColumn, TableColumnSize, TableGridLines, TableSort, TableView,
    table_column_widths,
};
pub use text::{TextPrim, TextState};
pub use text_field::{
    CursorHandler, CursorInfo, EditingHandler, EditorFrame, FieldEnv, FieldValue, NumberFormat, NumberStyle,
    SecureField, SelectionBinding, TextEditor, TextField, TextFieldPrim, TextFieldState, TextFieldValue,
    text_editor_element, value_field,
};
pub use tip::{Tip, TipAction, TipFrequency, TipInvalidationReason, TipStatus, TipView, Tips};
pub use unavailable::{ContentUnavailableView, INSPECTOR_WIDTH};
pub use video::{VideoOptions, VideoPlayer, VideoPrim, VideoView, VideoViewWith, video_from_options};
pub use web::{DEFAULT_SEARCH, WebBrowser, WebBrowserAt, WebBrowserView, WebView, WebViewAt, WebViewPrim};
pub(crate) use web::{backing as web_backing, covered as web_covered, holes as web_holes};
pub use zoom::TransitionSourcePrim;

use veka_graphics::{CornerRadii, Shape};

use crate::element::{Action, Element, View};
use crate::layout::{Alignment, Axis, DEFAULT_SPACER_MIN, Spacer as SpacerPrim, Stack};

/// Text: a string, an [`AttributedString`] (`AttributedString::markdown("**bold**")`) or a view in the text
/// (`Text(Image::system("star"))`). `Text("a") + Text("b").bold()` joins texts.
pub fn Text(content: impl Into<TextContent>) -> Element {
    content.into().into_element()
}

/// A rectangle that fills the proposed space.
pub fn Rectangle() -> Element {
    ShapePrim::element(Shape::Rectangle)
}

/// A rectangle with rounded corners of radius `radius`.
pub fn RoundedRectangle(radius: impl Into<CornerRadius>) -> Element {
    match radius.into() {
        CornerRadius::Points(n) => UnevenRoundedRectangle(CornerRadii::all(n)),
        r => Element::new(
            ShapePrim {
                shape: Shape::RoundedRectangle(CornerRadii::all(0.)),
                radius: Some(r),
                fill: None,
                stroke: None,
            },
            vec![],
        ),
    }
}

/// A rectangle with rounded corners, one radius per corner.
pub fn UnevenRoundedRectangle(radii: CornerRadii) -> Element {
    ShapePrim::element(Shape::RoundedRectangle(radii))
}

/// A rectangle with entirely rounded ends.
pub fn Capsule() -> Element {
    ShapePrim::element(Shape::Capsule)
}

/// A centered circle (diameter = the smallest side).
pub fn Circle() -> Element {
    ShapePrim::element(Shape::Circle)
}

/// An ellipse that fills the proposed space.
pub fn Ellipse() -> Element {
    ShapePrim::element(Shape::Ellipse)
}

/// A flexible space that pushes its neighbours in a stack.
pub fn Spacer() -> Element {
    Element::new(
        SpacerPrim {
            min_length: DEFAULT_SPACER_MIN,
        },
        Vec::new(),
    )
}

/// A button: a label and an action run on a click.
pub fn Button(title: impl Into<String>, action: impl FnMut() + 'static) -> Element {
    ButtonWith(Text(Into::<String>::into(title)), action)
}

/// A button whose label is any view.
pub fn ButtonWith(label: impl View, action: impl FnMut() + 'static) -> Element {
    Element::new(
        ButtonPrim {
            action: Action::new(action),
        },
        vec![label.into_element()],
    )
}

/// A stack (used by the macros `VStack!`, `HStack!`, `ZStack!`).
#[track_caller]
pub fn stack(axis: Axis, spacing: impl Into<crate::Gap>, children: Vec<Element>) -> Element {
    Element::new(
        Stack {
            axis,
            spacing: spacing.into().exact_if_veka(std::panic::Location::caller()),
            alignment: Alignment::Center,
        },
        children,
    )
}

/// A stack whose children are aligned across (`VStack![alignment: Alignment::Leading; …]`), as SwiftUI's
/// `VStack(alignment: .leading)`.
#[track_caller]
pub fn stack_aligned(
    axis: Axis,
    alignment: Alignment,
    spacing: impl Into<crate::Gap>,
    children: Vec<Element>,
) -> Element {
    Element::new(
        Stack {
            axis,
            spacing: spacing.into().exact_if_veka(std::panic::Location::caller()),
            alignment,
        },
        children,
    )
}

//! The symbol of each view, for the outline, the Library and the suggestions of an editor.

/// The symbol that stands for the view `name` (`vkViewSymbol(name)` in `.vk`): one that draws what the view looks
/// like or does. A view of the app, or one nothing is known about, is a component.
pub fn view_symbol(name: &str) -> &'static str {
    // A view of a plugin is known by its own name (`lyoka.Scene`).
    match name.rsplit('.').next().unwrap_or(name) {
        // Layout.
        "VStack" | "LazyVStack" => "rectangle.grid.1x2",
        "HStack" | "LazyHStack" | "OverflowStack" => "rectangle.split.2x1",
        "ZStack" => "square.3.layers.3d",
        "Grid" => "square.grid.2x2",
        "GridRow" => "columns.3",
        "LazyVGrid" | "LazyHGrid" => "square.grid.3x3",
        "ViewThatFits" => "arrow.autofit.width",
        "GeometryReader" => "ruler.measure",
        "Spacer" => "spacing.horizontal",
        "Divider" => "separator",
        "HSplitView" => "layout.board.split",
        "VSplitView" => "layout.bottombar",
        // Containers.
        "List" => "list.bullet",
        "ForEach" => "repeat",
        "Table" => "table",
        "OutlineGroup" => "list.tree",
        "Form" => "forms",
        "Section" => "layout.list",
        "GroupBox" => "box.padding",
        "ScrollView" => "arrow.up.arrow.down",
        "DisclosureGroup" => "square.chevron.down",
        "ControlGroup" | "ActionRow" => "square.toggle.horizontal",
        "LabeledContent" => "list.details",
        "Panel" => "sidebar.right",
        "PanelHeader" | "TitleBar" => "layout.navbar",
        // Navigation and the window.
        "NavigationStack" => "browser",
        "NavigationSplitView" => "sidebar.left",
        "NavigationLink" => "arrow.forward.square",
        "TabView" => "tabs",
        "ToolbarItem" | "ToolbarItemGroup" => "tool",
        "Menu" | "MenuBar" | "CommandMenu" | "CommandGroup" | "TextFormattingCommands" => "line.3.horizontal",
        "WindowButton" | "WindowControls" => "macwindow",
        // Text and pictures.
        "Text" => "textformat",
        "Label" => "tag",
        "MarkdownView" => "markdown",
        "Image" | "AsyncImage" => "photo",
        "VideoPlayer" | "VideoView" => "film",
        "SystemImage" | "SymbolTile" => "star",
        "Chart" | "BarMark" => "chart.bar",
        "LineMark" => "chart.line",
        "PointMark" => "chart.dots",
        "AreaMark" => "chart.area",
        "RectangleMark" => "chart.grid.dots",
        "RuleMark" => "line.dashed",
        "SectorMark" => "chart.pie",
        "Canvas" => "paintbrush",
        // Controls.
        "Button" => "hand.tap",
        "Toggle" => "switch.2",
        "Slider" => "slider.horizontal.3",
        "Stepper" => "plusminus",
        "Picker" => "chevron.up.chevron.down",
        "DatePicker" => "calendar",
        "ColorPicker" => "paintpalette",
        "TextField" => "character.cursor.ibeam",
        "SecureField" => "password",
        "TextEditor" => "text.alignleft",
        "ShortcutRecorder" => "keyboard",
        "Link" => "arrow.up.right.square",
        "ShareLink" => "square.and.arrow.up",
        "WebView" | "WebBrowser" => "globe",
        // States.
        "ProgressView" => "loader",
        "Gauge" => "gauge",
        "ContentUnavailableView" => "tray",
        "TipView" => "lightbulb",
        // Shapes.
        "Rectangle" => "rectangle",
        "RoundedRectangle" => "square.rounded",
        "Capsule" => "capsule.horizontal",
        "Circle" => "circle",
        "Ellipse" => "oval",
        "Path" => "scribble",
        // Those a 3D plugin usually has (Lyoka).
        "Scene" => "cube.3d.sphere",
        "Entity" => "axis.x",
        "Camera" => "video",
        "Model" => "box",
        "Material" => "texture",
        "Cube" => "cube",
        "Sphere" => "sphere",
        "Plane" => "perspective",
        "DirectionalLight" => "sun.max",
        "PointLight" => "lightbulb",
        "SpotLight" => "lamp",
        "AreaLight" => "sun.min",
        "Environment" => "cloud.sun",
        "Landscape" => "mountain",
        "RigidBody" => "weight",
        "Particles" => "sparkles",
        _ => COMPONENT,
    }
}

/// The symbol of a view that has none of its own.
pub const COMPONENT: &str = "components";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_view_of_veka_has_a_symbol_that_exists() {
        // With the marks of the charts, as the programs have.
        let schema = veka_charts::schema::schema();
        for e in schema
            .entries()
            .filter(|e| e.kind == veka_ui::schema::EntryKind::Primitive)
        {
            let symbol = view_symbol(e.name);
            assert_ne!(symbol, COMPONENT, "{} has no symbol", e.name);
        }
        let source = include_str!("view_symbols.rs");
        let names = source
            .lines()
            .take_while(|l| !l.contains("_ => COMPONENT"))
            .filter_map(|l| l.split("=> \"").nth(1)?.split('"').next());
        let missing: Vec<_> = names.filter(|n| !veka_symbols::exists(n)).collect();
        assert!(missing.is_empty(), "{missing:?}");
        assert!(veka_symbols::exists(COMPONENT));
        assert_eq!(view_symbol("lyoka.Scene"), view_symbol("Scene"));
    }
}

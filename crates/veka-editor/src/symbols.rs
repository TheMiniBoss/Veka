//! Veka Symbols: the library of Veka's symbols, as Apple's SF Symbols app. Categories on the left, a
//! search and the grid in the middle, the inspector on the right: weight, scale, rendering mode, colors,
//! variant, variable value, a bench for every effect, and the name or the code to copy in `.vk`, Rust or
//! C.
//!
//! `VekaSymbols` opens it on its own; Veka Editor shows it in its window (Tools > Symbols) and lists the
//! symbols in its Library.

use std::cell::RefCell;
use std::path::Path;

use veka::lang::Val;
use veka::prelude::*;
use veka::symbols::SymbolInfo;
use veka::ui::localized_format;

/// The window's title.
pub const TITLE: &str = "Veka Symbols";

/// The window's size at launch.
pub const SIZE: (f32, f32) = (1180.0, 760.0);

/// The variants of the inspector, by their name (`""`: none).
pub const VARIANTS: [&str; 9] = [
    "",
    "fill",
    "circle",
    "circle.fill",
    "square",
    "square.fill",
    "rectangle",
    "slash",
    "slash.fill",
];

/// The effects of the bench, by their name as in SwiftUI.
pub const EFFECTS: [&str; 16] = [
    "bounce",
    "bounce.down",
    "pulse",
    "variableColor.iterative",
    "variableColor.cumulative.reversing",
    "scale.up",
    "appear",
    "disappear",
    "wiggle",
    "wiggle.clockwise",
    "rotate",
    "rotate.byLayer",
    "breathe",
    "breathe.pulse",
    "drawOn",
    "drawOff",
];

/// The languages of the code to copy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Vk,
    Rust,
    C,
}

impl Lang {
    pub const ALL: [Lang; 3] = [Lang::Vk, Lang::Rust, Lang::C];

    pub fn name(self) -> &'static str {
        match self {
            Lang::Vk => ".vk",
            Lang::Rust => "Rust",
            Lang::C => "C",
        }
    }
}

/// What the inspector shows: the code to copy follows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub name: String,
    pub variant: String,
    pub mode: SymbolRenderingMode,
    /// 100 (ultralight) to 900 (black).
    pub weight: f32,
    pub scale: ImageScale,
    /// `None`: the whole symbol.
    pub value: Option<f32>,
    pub value_mode: SymbolVariableValueMode,
    pub effect: Option<String>,
    /// A custom symbol: `Image(symbol:)` instead of `Image(systemName:)`.
    pub custom: bool,
}

impl Look {
    /// The name with its variant (`bell` and `circle.fill`: `bell.circle.fill`).
    pub fn full_name(&self) -> String {
        if self.variant.is_empty() {
            self.name.clone()
        } else {
            format!("{}.{}", self.name, self.variant)
        }
    }

    /// Whether the variable value draws the symbol (`.symbolVariableValueMode(.draw)`).
    fn draws(&self) -> bool {
        self.value.is_some() && self.value_mode == SymbolVariableValueMode::Draw
    }

    fn mode_name(&self) -> &'static str {
        self.mode.name()
    }

    fn scale_name(&self) -> &'static str {
        match self.scale {
            ImageScale::Small => "small",
            ImageScale::Medium => "medium",
            ImageScale::Large => "large",
        }
    }

    /// The code that draws the symbol as the inspector shows it.
    pub fn code(&self, lang: Lang) -> String {
        let name = self.full_name();
        let weight = self.weight.round() as i32;
        let mut out = String::new();
        match lang {
            Lang::Vk => {
                let label = if self.custom { "symbol" } else { "systemName" };
                match self.value {
                    Some(v) => out.push_str(&format!("Image({label}: \"{name}\", variableValue: {v:.2})")),
                    None => out.push_str(&format!("Image({label}: \"{name}\")")),
                }
                if self.draws() {
                    out.push_str("\n    .symbolVariableValueMode(.draw)");
                }
                if self.mode != SymbolRenderingMode::Monochrome {
                    out.push_str(&format!("\n    .symbolRenderingMode(.{})", self.mode_name()));
                }
                if weight != 400 {
                    out.push_str(&format!("\n    .fontWeight({weight})"));
                }
                if self.scale != ImageScale::Medium {
                    out.push_str(&format!("\n    .imageScale(.{})", self.scale_name()));
                }
                if let Some(e) = &self.effect {
                    out.push_str(&format!("\n    .symbolEffect(.{e}, value: count)"));
                }
            }
            Lang::Rust => {
                let f = if self.custom { "SymbolImage" } else { "SystemImage" };
                out.push_str(&format!("{f}(\"{name}\")"));
                if let Some(v) = self.value {
                    out.push_str(&format!("\n    .variable_value({v:.2})"));
                }
                // Short lines: the code stays readable in the inspector.
                if self.draws() {
                    out.push_str(
                        "\n    .symbol_variable_value_mode(\n        SymbolVariableValueMode::Draw,\n    )",
                    );
                }
                if self.mode != SymbolRenderingMode::Monochrome {
                    out.push_str(&format!(
                        "\n    .symbol_rendering_mode(\n        SymbolRenderingMode::{:?},\n    )",
                        self.mode
                    ));
                }
                if weight != 400 {
                    out.push_str(&format!("\n    .font_weight(Weight({weight}.0))"));
                }
                if self.scale != ImageScale::Medium {
                    out.push_str(&format!("\n    .image_scale(ImageScale::{:?})", self.scale));
                }
                if let Some(e) = &self.effect {
                    out.push_str(&format!(
                        "\n    .symbol_effect_value(\n        SymbolEffect::from_name(\"{e}\")\n            .unwrap(),\n        count,\n    )"
                    ));
                }
            }
            Lang::C => {
                let f = if self.custom {
                    "veka_image_symbol"
                } else {
                    "veka_image_system"
                };
                out.push_str(&format!("VekaElement *e = {f}(\"{name}\");"));
                if let Some(v) = self.value {
                    out.push_str(&format!("\ne = veka_variable_value(e, {v:.2}f);"));
                }
                if self.draws() {
                    out.push_str(
                        "\ne = veka_symbol_variable_value_mode(\n    e, VEKA_SYMBOL_VARIABLE_VALUE_MODE_DRAW);",
                    );
                }
                if self.mode != SymbolRenderingMode::Monochrome {
                    out.push_str(&format!(
                        "\ne = veka_symbol_rendering_mode(\n    e, VEKA_SYMBOL_RENDERING_MODE_{});",
                        self.mode_name().to_uppercase()
                    ));
                }
                if weight != 400 {
                    out.push_str(&format!("\ne = veka_font_weight_value(e, {weight}.0f);"));
                }
                if self.scale != ImageScale::Medium {
                    out.push_str(&format!(
                        "\ne = veka_image_scale(e, VEKA_IMAGE_SCALE_{});",
                        self.scale_name().to_uppercase()
                    ));
                }
                if let Some(e) = &self.effect {
                    out.push_str(&format!(
                        "\ne = veka_symbol_effect_value(\n    e, \"{e}\", count);"
                    ));
                }
            }
        }
        out
    }
}

/// The named weights, as `.fontWeight(…)` names them.
pub const WEIGHT_NAMES: [(f64, &str); 9] = [
    (100.0, "Thin"),
    (200.0, "Ultralight"),
    (300.0, "Light"),
    (400.0, "Regular"),
    (500.0, "Medium"),
    (600.0, "Semibold"),
    (700.0, "Bold"),
    (800.0, "Heavy"),
    (900.0, "Black"),
];

/// How close to a named weight the slider snaps to it.
const WEIGHT_MAGNET: f64 = 15.0;

/// The weight the slider gives: a named one when it is close to it.
pub fn snap_weight(w: f64) -> f64 {
    let named = (w / 100.0).round() * 100.0;
    if (w - named).abs() <= WEIGHT_MAGNET {
        named
    } else {
        w.round()
    }
}

/// What the weight is: its name when it has one (`Regular · 400`), else the named ones around it.
pub fn weight_label(w: f64) -> String {
    let w = w.round();
    let name = |x: f64| WEIGHT_NAMES.iter().find(|(n, _)| *n == x).map(|(_, s)| *s);
    match name(w) {
        Some(n) => format!("{n} · {w:.0}"),
        None => {
            let lo = (w / 100.0).floor() * 100.0;
            match (name(lo), name(lo + 100.0)) {
                (Some(a), Some(b)) => format!("{a} – {b} · {w:.0}"),
                _ => format!("{w:.0}"),
            }
        }
    }
}

/// The pseudo category of the symbols that have variable layers.
pub const VARIABLE: &str = "variable";

/// The names of the symbols that have variable layers (`wifi`, `speaker.wave.3`…).
pub fn variable_symbols() -> &'static [String] {
    static NAMES: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    NAMES.get_or_init(|| {
        veka::symbols::search("")
            .into_iter()
            .filter(|s| variable_layers(&s.name) > 0)
            .map(|s| s.name.clone())
            .collect()
    })
}

/// How many layers a variable value lights up in a symbol.
pub fn variable_layers(name: &str) -> usize {
    veka::symbols::glyph(name, veka::symbols::Variants::NONE).map_or(0, |g| g.variable_layers())
}

/// The symbols of a category (`""`: all) that a search finds.
pub fn found(query: &str, category: &str) -> Vec<&'static SymbolInfo> {
    veka::symbols::search(query)
        .into_iter()
        .filter(|s| match category {
            "" => true,
            VARIABLE => variable_symbols().contains(&s.name),
            c => s.category == c,
        })
        .collect()
}

/// The pseudo category of the custom symbols.
pub const CUSTOM: &str = "custom";

/// The custom symbols that a search finds (by name or keyword).
pub fn custom_names(query: &str) -> Vec<String> {
    let q = query.trim().to_lowercase();
    veka::symbols::custom_symbols()
        .into_iter()
        .filter(|s| {
            q.is_empty() || s.name.contains(&q) || s.keywords.iter().any(|k| k.to_lowercase().contains(&q))
        })
        .map(|s| s.name)
        .collect()
}

/// A confirmation with a name in it, said by an action. Its pattern is translated now, while the view's
/// language applies: an action runs without it.
pub(crate) fn said(key: &str) -> impl Fn(&str) -> String + Clone + 'static {
    let pattern = localized_format(key, &["%@".into()]);
    move |value| pattern.replacen("%@", value, 1)
}

/// Whether `name` is a custom symbol (with its variants).
pub fn is_custom(name: &str) -> bool {
    let customs = veka::symbols::custom_symbols();
    let mut n = name;
    loop {
        if customs.iter().any(|s| s.name == n) {
            return true;
        }
        match n.rsplit_once('.') {
            Some((head, _)) => n = head,
            None => return false,
        }
    }
}

/// The names the grid shows: a name typed whole (`bell.circle.fill`, a symbol with its variants) first,
/// then the custom symbols found, then the built-in ones. My Symbols only has the user's.
pub fn grid_names(query: &str, category: &str) -> Vec<String> {
    let q = query.trim();
    let exact = (!q.is_empty() && veka::symbols::exists(q) && (category != CUSTOM || is_custom(q)))
        .then(|| q.to_string());
    let customs = match category {
        "" | CUSTOM => custom_names(q),
        _ => Vec::new(),
    };
    let builtins: Vec<String> = if category == CUSTOM {
        Vec::new()
    } else {
        found(q, category).into_iter().map(|s| s.name.clone()).collect()
    };
    let found = customs.into_iter().chain(builtins);
    match exact {
        Some(e) => std::iter::once(e.clone())
            .chain(found.filter(|n| *n != e))
            .collect(),
        None => found.collect(),
    }
}

const CELL: f32 = 112.0;

/// The width of the inspector's content.
const WIDTH: f32 = 300.0;

/// The height of the code box: about six lines, the rest scrolls.
const CODE_HEIGHT: f32 = 110.0;

fn color_row(title: &str, color: State<Color>) -> Element {
    HStack![Text(title), Spacer(), ColorPicker("", color)].into_element()
}

/// What the variable value does on a symbol.
fn variable_hint(name: &str, mode: SymbolVariableValueMode) -> String {
    match (variable_layers(name), mode) {
        (0, SymbolVariableValueMode::Color) => {
            "No variable layers: Draw fills its outline instead (see Variable on the left).".into()
        }
        (0, SymbolVariableValueMode::Draw) => "Draws its whole outline up to the value.".into(),
        (n, SymbolVariableValueMode::Color) => {
            localized_format("%lld layers light up one after the other.", &[n.into()])
        }
        (n, SymbolVariableValueMode::Draw) => {
            localized_format("%lld layers draw themselves up to the value.", &[n.into()])
        }
    }
}

fn cell(name: &str, selected: State<String>, is_selected: bool) -> Element {
    let name = name.to_string();
    let shown = name.clone();
    let tile = VStack![spacing: Spacing::Small;
        SystemImage(name.clone()).font(Font::Title),
        Text(Verbatim(shown))
            .font(Font::Caption2)
            .foreground(if is_selected { Paint::from(Color::White) } else { Token::Foreground.secondary().into() }),
    ]
    .frame(CELL - 8.0, 84);
    let tile = if is_selected {
        tile.foreground(Color::White)
            .background_shape(Color::Blue, Shape::RoundedRectangle(CornerRadii::all(10.0)))
    } else {
        tile
    };
    tile.on_tap(move || selected.set(name.clone())).frame(CELL, 92)
}

fn sidebar(category: State<String>) -> Element {
    let mut rows = vec![
        ("".to_string(), "All".to_string()),
        (VARIABLE.to_string(), "Variable".to_string()),
        (CUSTOM.to_string(), "My Symbols".to_string()),
    ];
    rows.extend(
        veka::symbols::categories()
            .into_iter()
            .map(|c| (c.to_string(), title_case(c))),
    );
    let current = category.get();
    let items: Vec<Element> = rows
        .into_iter()
        .map(|(key, title)| {
            let on = key == current;
            let row = HStack![Text(title), Spacer()].padding(6);
            let row = if on {
                row.foreground(Color::White)
                    .background_shape(Color::Blue, Shape::RoundedRectangle(CornerRadii::all(6.0)))
            } else {
                row
            };
            row.on_tap(move || category.set(key.clone()))
        })
        .collect();
    ScrollView![stack(Axis::Vertical, Spacing::Xxs, items).padding(Spacing::Small)].frame_width(190)
}

fn title_case(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

/// Where the symbols imported in the app are kept: `Symbols` in the user's Veka library.
pub fn user_symbols_dir() -> Option<std::path::PathBuf> {
    veka_project::library::user_dir().map(|d| d.join("Symbols"))
}

/// Adds the symbols kept in the user's library, once.
fn load_user_symbols() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        if let Some(dir) = user_symbols_dir() {
            let _ = veka::symbols::register_dir(&dir);
        }
    });
}

/// Imports the SVG `file` as a custom symbol, kept as a `.vkglyph` in `dir`, and adds it. Its name comes
/// from the file's (`My Logo.svg`: `my.logo`), with a number when it is taken. Returns the name.
pub fn import_svg_file(file: &std::path::Path, dir: &std::path::Path) -> Result<String, String> {
    let svg = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let base = veka::symbols::name_from_file(&file.to_string_lossy());
    let taken = |n: &str| veka::symbols::exists(n) || dir.join(format!("{n}.vkglyph")).exists();
    let name = std::iter::once(base.clone())
        .chain((2..).map(|i| format!("{base}.{i}")))
        .find(|n| !taken(n))
        .unwrap_or(base);
    let mut symbol = veka::symbols::import_svg(&name, &svg)?;
    symbol.category = CUSTOM.into();
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let path = dir.join(format!("{name}.vkglyph"));
    std::fs::write(&path, symbol.to_vkglyph()).map_err(|e| format!("{}: {e}", path.display()))?;
    veka::symbols::register_symbol(symbol)?;
    Ok(name)
}

/// Removes the custom symbol `name` and its file in `dir`.
pub fn remove_custom(name: &str, dir: &std::path::Path) -> Result<(), String> {
    let path = dir.join(format!("{name}.vkglyph"));
    if path.exists() {
        std::fs::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    veka::symbols::unregister_symbol(name);
    Ok(())
}

/// What the page keeps while it is closed: the editor builds it again when it is opened.
#[derive(Clone)]
struct Session {
    query: String,
    category: String,
    selected: String,
    edit: Option<crate::symbol_editor::Edit>,
    layer_name: String,
}

thread_local! {
    static SESSION: RefCell<Session> = RefCell::new(Session {
        query: String::new(),
        category: String::new(),
        selected: "star".to_string(),
        edit: None,
        layer_name: String::new(),
    });
}

/// The app's view.
pub fn view() -> impl View {
    load_user_symbols();
    let session = SESSION.with_borrow(Session::clone);
    let query = State::new(session.query);
    let category = State::new(session.category);
    let selected = State::new(session.selected);
    let mode = State::new(SymbolRenderingMode::Hierarchical);
    let weight = State::new(400.0f64);
    let scale = State::new(ImageScale::Medium);
    let variant = State::new(String::new());
    let variable = State::new(false);
    let level = State::new(0.5f64);
    let value_mode = State::new(SymbolVariableValueMode::Color);
    let gradient = State::new(false);
    let primary = State::new(Color::Blue);
    let secondary = State::new(Color::Orange);
    let tertiary = State::new(Color::Purple);
    let effect = State::new("bounce".to_string());
    let plays = State::new(0u32);
    let active = State::new(false);
    let speed = State::new(1.0f64);
    let lang = State::new(Lang::Vk);
    let copied = State::new(String::new());
    let edit = State::new(session.edit);
    let layer_name = State::new(session.layer_name);
    let closing = State::new(false);
    let removing = State::new(false);

    let q = query.get();
    let cat = category.get();
    SESSION.set(Session {
        query: q.clone(),
        category: cat.clone(),
        selected: selected.get(),
        edit: edit.get(),
        layer_name: layer_name.get(),
    });
    let names = grid_names(&q, &cat);
    let total = names.len();
    let sel = selected.get();
    // Every one: the grid builds only the rows on screen.
    let grid = ScrollView![LazyVGrid(
        vec![GridItem::adaptive(CELL)],
        ForEach(names, move |name: &String| cell(
            name,
            selected,
            *name == selected.get()
        )),
    )]
    // Built again when the selection, the search or the category change (the rows are kept otherwise).
    .id(format!("{q}|{cat}|{sel}"));
    // Nothing to show: say why and give the way out (VG-STATE-01, VG-SEARCH-03).
    let grid = if total > 0 {
        grid.into_element()
    } else if !q.trim().is_empty() {
        ContentUnavailableView::search(q.trim())
            .actions(vec![
                Button("Clear search", move || query.set(String::new())).into_element(),
            ])
            .into_element()
    } else {
        ContentUnavailableView::new("No custom symbols yet", "square.dashed")
            .description("Choose Import SVG… to add your own symbol.")
            .into_element()
    };
    let look = Look {
        name: sel.clone(),
        variant: variant.get(),
        mode: mode.get(),
        weight: weight.get() as f32,
        scale: scale.get(),
        value: variable.get().then(|| level.get() as f32),
        value_mode: value_mode.get(),
        effect: Some(effect.get()),
        custom: is_custom(&sel),
    };
    let style = |e: Element| -> Element {
        let e = e
            .font_weight(Weight(weight.get() as f32))
            .symbol_rendering_mode(mode.get())
            .foreground_style3(primary.get(), secondary.get(), tertiary.get());
        if gradient.get() {
            e.symbol_color_rendering_mode(SymbolColorRenderingMode::Gradient)
        } else {
            e
        }
    };
    // A dialog's title is translated here: the button's action runs without the view's language.
    let import_title = localized_format("Import an SVG as a symbol", &[]);
    let imported = said("Imported as %@");
    let center = VStack![spacing: Spacing::Small;
        HStack![spacing: Spacing::Small;
            // The field gives way to the button, whose words are longer in French.
            TextField("Search (trash, wifi, bell.circle.fill…)", query)
                .frame_flex(Flex::new().max(340.0), Flex::new())
                .layout_priority(1.0),
            Spacer(),
            Button("Import SVG…", move || {
                let Some(file) = veka::app::open_file_dialog(&["svg".to_string()], &import_title) else {
                    return;
                };
                let Some(dir) = user_symbols_dir() else {
                    copied.set("No folder for the user's symbols".into());
                    return;
                };
                match import_svg_file(std::path::Path::new(&file), &dir) {
                    Ok(name) => {
                        category.set(CUSTOM.into());
                        query.set(String::new());
                        selected.set(name.clone());
                        copied.set(imported(&name));
                    }
                    Err(e) => copied.set(e),
                }
            })
            .fixed_size(),
        ],
        HStack![
            Text(localized_format("%lld symbols", &[total.into()]))
                .font(Font::Caption)
                .foreground(Token::Foreground.secondary()),
            Spacer(),
        ],
        style(grid.frame_flex(Flex::new().max(f32::INFINITY), Flex::new().max(f32::INFINITY))),
    ]
    .padding(Spacing::Medium)
    .frame_flex(Flex::new().max(f32::INFINITY), Flex::new().max(f32::INFINITY));

    // Editing a symbol: the editor takes the place of the grid.
    let editing = edit.get().is_some();
    let center = if editing {
        crate::symbol_editor::editor(edit, layer_name, style, copied, user_symbols_dir(), closing)
    } else {
        center
    };

    // The inspector.
    let effect_spec = SymbolEffect::from_name(&effect.get()).unwrap_or_else(SymbolEffect::bounce);
    let trigger = if active.get() {
        EffectTrigger::Active(true)
    } else {
        EffectTrigger::Value(plays.get() as u64)
    };
    // Sized by its font, not resizable: the scale shows.
    let mut preview = SystemImage(look.full_name());
    if let Some(v) = look.value {
        preview = preview
            .variable_value(v)
            .symbol_variable_value_mode(value_mode.get());
    }
    let preview = style(
        preview
            .symbol_effect_spec(EffectSpec {
                effect: effect_spec,
                options: SymbolEffectOptions::default().speed(speed.get() as f32),
                trigger,
            })
            .image_scale(scale.get())
            .font(Font::System {
                size: 72.0,
                weight: Weight::Regular,
            })
            .frame(150, 150),
    );
    let code = look.code(lang.get());
    let code_for_copy = code.clone();
    let full = look.full_name();
    let can_edit =
        !editing && look.variant.is_empty() && (look.custom || veka::symbols::builtin_glyph(&sel).is_some());
    let edit_name = sel.clone();
    let edit_button = Button(
        if look.custom {
            "Edit layers"
        } else {
            "Edit animation settings"
        },
        move || {
            if let Some(e) = crate::symbol_editor::Edit::open(&edit_name) {
                // The layer editor shows the page's messages: an older one isn't about it.
                copied.set(String::new());
                layer_name.set(e.symbol.layer_names.first().cloned().unwrap_or_default());
                edit.set(Some(e));
            }
        },
    )
    .disabled(!can_edit);
    let custom = if look.custom {
        let name = sel.clone();
        let deleted = said("Deleted %@");
        HStack![spacing: Spacing::Small;
            Text("Custom symbol").font(Font::Caption).foreground(Token::Foreground.secondary()),
            // A permanent removal asks first, Cancel on the left (VG-ALERT-02).
            Button("Delete symbol…", move || removing.set(true)),
        ]
        .alert(
            localized_format("Delete “%@”?", &[name.clone().into()]),
            removing,
            vec![
                AlertAction::cancel("Cancel"),
                AlertAction::destructive("Delete symbol", move || {
                    let Some(dir) = user_symbols_dir() else { return };
                    match remove_custom(&name, &dir) {
                        Ok(()) => {
                            selected.set("star".into());
                            copied.set(deleted(&name));
                        }
                        Err(e) => copied.set(e),
                    }
                }),
            ],
            Some("Its file is removed from your symbols. You can't undo this."),
        )
    } else {
        stack(Axis::Vertical, Some(0.0), Vec::new())
    };
    let full_name = full.clone();
    let code_block = VStack![spacing: Spacing::Medium;
        // The name and the code first: they stay in sight in a small window.
        HStack![spacing: Spacing::Small;
            Button("Copy name", move || {
                veka::ui::set_clipboard_text(&full);
                copied.set("Name copied".into());
            }),
            Button("Copy code", move || {
                veka::ui::set_clipboard_text(&code_for_copy);
                copied.set("Code copied".into());
            }),
        ],
        Text(copied.get()).font(Font::Caption).foreground(Token::Foreground.secondary()),
        Picker("", lang, Lang::ALL.map(|l| (l, l.name()))),
        // Scrolls rather than overflowing the inspector or pushing the settings out of sight.
        ScrollView![ScrollAxes::BOTH; Text(Verbatim(code)).font(Font::Footnote).padding(Spacing::Small)]
            .frame(WIDTH, CODE_HEIGHT)
            .background_shape(
                Token::TextFieldBackground,
                Shape::RoundedRectangle(CornerRadii::all(8.0)),
            ),
    ];
    let look_block = VStack![spacing: Spacing::Medium;
        Divider(),
        Picker("Rendering", mode, SymbolRenderingMode::ALL.map(|m| (m, m.name()))).picker_style(PickerStyle::Menu),
        HStack![Text("Weight"), Spacer(), Text(weight_label(weight.get())).foreground(Token::Foreground.secondary())],
        // Snaps to the named weights.
        Slider(
            Bind::new(move || weight.get(), move |w| weight.set(snap_weight(w))),
            100.0..=900.0,
        ),
        Picker(
            "Scale",
            scale,
            [(ImageScale::Small, "Small"), (ImageScale::Medium, "Medium"), (ImageScale::Large, "Large")],
        ),
        Picker(
            "Variant",
            variant,
            VARIANTS.map(|v| (v.to_string(), if v.is_empty() { "none".to_string() } else { v.to_string() })),
        )
        .picker_style(PickerStyle::Menu),
        HStack![spacing: Spacing::Small;
            Toggle("Variable value", variable),
            Slider(level, 0.0..=1.0).disabled(!variable.get()),
        ],
        Picker(
            "",
            value_mode,
            [(SymbolVariableValueMode::Color, "Color"), (SymbolVariableValueMode::Draw, "Draw")],
        )
        .disabled(!variable.get()),
        HStack![Text(variable_hint(&sel, value_mode.get())).font(Font::Caption).foreground(Token::Foreground.secondary()), Spacer()],
        Toggle("Gradient", gradient),
        color_row("Primary", primary),
        color_row("Secondary", secondary),
        color_row("Tertiary", tertiary),
    ];
    let effects_block = VStack![spacing: Spacing::Medium;
        Divider(),
        Text("Effects").font(Font::Headline),
        // Alone on its line: the longest names take the whole width.
        Picker("", effect, EFFECTS.map(|e| (e.to_string(), e.to_string()))).picker_style(PickerStyle::Menu),
        HStack![spacing: Spacing::Small;
            Button("Play", move || plays.set(plays.get() + 1)).disabled(active.get()),
            Toggle("Active", active),
        ],
        HStack![spacing: Spacing::Small;
            Text(localized_format("Speed %@×", &[format!("{:.1}", speed.get()).into()])).frame_width(90),
            Slider(speed, 0.25..=3.0),
        ],
    ];
    // While a symbol is edited, its effects come right under its preview: both stay in sight.
    let blocks: Vec<Element> = if editing {
        vec![
            effects_block.into_element(),
            look_block.into_element(),
            code_block.into_element(),
        ]
    } else {
        vec![
            code_block.into_element(),
            look_block.into_element(),
            effects_block.into_element(),
        ]
    };
    let inspector = ScrollView![
        VStack![spacing: Spacing::Medium;
            preview,
            Text(Verbatim(full_name)).font(Font::Headline),
            custom,
            edit_button,
            stack(Axis::Vertical, Spacing::Medium, blocks),
        ]
        .frame_width(WIDTH)
        .padding(Spacing::Medium)
    ]
    .frame_width(WIDTH + 30.0);

    // The categories filter the grid: while the layer editor takes its place, it takes theirs too.
    let panes = if editing {
        vec![center, Divider().into_element(), inspector.into_element()]
    } else {
        vec![
            sidebar(category),
            Divider().into_element(),
            center,
            Divider().into_element(),
            inspector.into_element(),
        ]
    };
    stack(Axis::Horizontal, Some(0.0), panes)
}

/// The page in the editor's `.vk`: `PluginView(name: "editor.Symbols")`.
pub const EDITOR_PAGE: &str = "editor.Symbols";

/// The symbols the editor's Library lists at once; a search narrows them.
const LIBRARY_LIMIT: usize = 60;

/// The page, for the editor's window (`System::view_in`).
pub fn editor_view(name: &str) -> Option<Result<Element, String>> {
    (name == EDITOR_PAGE).then(|| Ok(component(view)))
}

/// The editor's functions about symbols (`System::call`): `editorSymbols(query)`, the symbols of the
/// Library, and `writeFile`, which first copies into the project the user's symbols the code draws. The
/// write itself is left to the file functions (`None`).
pub fn editor_call(name: &str, args: &[Val]) -> Option<Result<Val, String>> {
    match (name, args) {
        ("editorSymbols", [Val::Str(query)]) => {
            load_user_symbols();
            let names = grid_names(query, "");
            let more = names.len().saturating_sub(LIBRARY_LIMIT);
            let items: Vec<Val> = names
                .into_iter()
                .take(LIBRARY_LIMIT)
                .map(|n| {
                    let custom = is_custom(&n);
                    // What the Library drags and inserts.
                    let id = format!("{}:{n}", if custom { "custom" } else { "symbol" });
                    Val::record([
                        ("id", Val::Str(id.into())),
                        ("name", Val::Str(n.into())),
                        ("custom", Val::Bool(custom)),
                    ])
                })
                .collect();
            Some(Ok(Val::record([
                ("items", Val::from(items)),
                ("more", Val::Int(more as i64)),
            ])))
        }
        ("writeFile", [Val::Str(path), Val::Str(code)]) => {
            if let Some(dir) = user_symbols_dir() {
                ship_custom_symbols(Path::new(&**path), code, &dir);
            }
            None
        }
        _ => None,
    }
}

/// Copies into the project of `file` the symbols of the user's library (`user_dir`) that `code` draws
/// with `Image(symbol:)`, so that the app ships them. A symbol already in the project stays as it is.
pub fn ship_custom_symbols(file: &Path, code: &str, user_dir: &Path) {
    let Some(project) = file.parent().and_then(veka_project::Project::find_for) else {
        return;
    };
    let dir = project.symbols_dir();
    for rest in code.split("symbol: \"").skip(1) {
        let mut name = rest.split('"').next().unwrap_or_default();
        if name.contains(['/', '\\']) {
            continue;
        }
        // `my.logo.circle` is `my.logo` with a variant.
        while !name.is_empty() {
            let file_name = format!("{name}.vkglyph");
            let source = user_dir.join(&file_name);
            if source.is_file() {
                let target = dir.join(&file_name);
                if !target.exists() && std::fs::create_dir_all(&dir).is_ok() {
                    // A copy that fails leaves the save go on: the preview still has the symbol.
                    let _ = std::fs::copy(&source, &target);
                }
                break;
            }
            name = name.rsplit_once('.').map_or("", |(head, _)| head);
        }
    }
}

/// Opens Veka Symbols in its own window.
pub fn run() -> Result<(), veka::app::AppError> {
    let window = Window::new(TITLE).size(Size::new(SIZE.0, SIZE.1));
    App::new().window_with(window, view).run()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look() -> Look {
        Look {
            name: "bell".into(),
            variant: "circle.fill".into(),
            mode: SymbolRenderingMode::Hierarchical,
            weight: 700.0,
            scale: ImageScale::Large,
            value: None,
            value_mode: SymbolVariableValueMode::Draw,
            effect: Some("bounce.down".into()),
            custom: false,
        }
    }

    #[test]
    fn my_symbols_lists_only_the_user_s_symbols() {
        // A built-in name typed whole stays out of My Symbols.
        let mine = grid_names("star", CUSTOM);
        assert!(mine.iter().all(|n| is_custom(n)), "{mine:?}");
        assert_eq!(grid_names("star", "")[0], "star");
    }

    #[test]
    fn the_code_follows_the_inspector() {
        let l = look();
        assert_eq!(
            l.code(Lang::Vk),
            "Image(systemName: \"bell.circle.fill\")\n    .symbolRenderingMode(.hierarchical)\n    .fontWeight(700)\n    .imageScale(.large)\n    .symbolEffect(.bounce.down, value: count)"
        );
        assert!(l.code(Lang::Rust).contains(".font_weight(Weight(700.0))"));
        let c = l.code(Lang::C);
        assert!(c.contains("VEKA_SYMBOL_RENDERING_MODE_HIERARCHICAL"), "{c}");
        assert!(
            c.contains("veka_font_weight_value(e, 700.0f)") && c.contains("VEKA_IMAGE_SCALE_LARGE"),
            "{c}"
        );
        let plain = Look {
            variant: String::new(),
            mode: SymbolRenderingMode::Monochrome,
            weight: 400.0,
            scale: ImageScale::Medium,
            effect: None,
            ..l
        };
        assert_eq!(plain.code(Lang::Vk), "Image(systemName: \"bell\")");
        // Lines short enough for the inspector.
        let mut drawn = look();
        drawn.value = Some(0.5);
        for lang in Lang::ALL {
            let code = drawn.code(lang);
            assert!(code.contains("raw") || code.contains("DRAW"), "{code}");
            assert!(lang == Lang::Vk || code.lines().all(|l| l.len() <= 56), "{code}");
        }
    }

    #[test]
    fn the_vk_code_compiles() {
        let mut l = look();
        l.value = Some(0.5);
        let src = format!(
            "view Vue {{\n    let count = 0\n    {}\n}}\n",
            l.code(Lang::Vk).replace('\n', "\n    ")
        );
        let p = veka::lang::Program::new(&src);
        assert!(p.errors().is_empty(), "{src}\n{:?}", p.errors());
    }

    #[test]
    fn an_svg_imports_as_a_custom_symbol() {
        let dir = std::env::temp_dir().join(format!("veka-symbols-app-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("App Test Rocket.svg");
        std::fs::write(
            &file,
            r#"<svg viewBox="0 0 24 24" fill="none" stroke="black"><path d="M4 20 L20 4"/><circle cx="12" cy="12" r="9"/></svg>"#,
        )
        .unwrap();
        let name = import_svg_file(&file, &dir).unwrap();
        assert_eq!(name, "app.test.rocket");
        assert!(dir.join("app.test.rocket.vkglyph").exists());
        // A second import of the same file takes another name.
        assert_eq!(import_svg_file(&file, &dir).unwrap(), "app.test.rocket.2");
        assert!(grid_names("", CUSTOM).contains(&name));
        assert_eq!(grid_names("app.test", "")[0], name);
        assert!(is_custom(&name) && is_custom(&format!("{name}.circle")) && !is_custom("star"));
        let l = Look {
            name: name.clone(),
            variant: String::new(),
            custom: true,
            effect: None,
            ..look()
        };
        assert!(l.code(Lang::Vk).starts_with("Image(symbol: \"app.test.rocket\")"));
        assert!(l.code(Lang::Rust).starts_with("SymbolImage("));
        assert!(l.code(Lang::C).contains("veka_image_symbol("));
        remove_custom(&name, &dir).unwrap();
        remove_custom("app.test.rocket.2", &dir).unwrap();
        assert!(!veka::symbols::exists(&name));
        assert!(!dir.join("app.test.rocket.vkglyph").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_weight_snaps_to_its_names() {
        assert_eq!(snap_weight(412.0), 400.0);
        assert_eq!(snap_weight(388.4), 400.0);
        assert_eq!(snap_weight(450.3), 450.0);
        assert_eq!(snap_weight(886.0), 900.0);
        assert_eq!(weight_label(400.0), "Regular · 400");
        assert_eq!(weight_label(100.0), "Thin · 100");
        assert_eq!(weight_label(450.0), "Regular – Medium · 450");
    }

    #[test]
    fn variable_symbols_have_variable_layers() {
        let v = variable_symbols();
        assert!(v.iter().any(|n| n == "wifi"), "{v:?}");
        assert!(found("", VARIABLE).len() == v.len());
        assert!(variable_hint("star", SymbolVariableValueMode::Color).starts_with("No variable"));
        assert!(variable_hint("wifi", SymbolVariableValueMode::Color).starts_with("3 layers"));
    }

    #[test]
    fn search_by_category() {
        let all = found("", "");
        assert!(all.len() > 5000);
        let cat = veka::symbols::categories()[0];
        let some = found("", cat);
        assert!(!some.is_empty() && some.len() < all.len());
        assert!(some.iter().all(|s| s.category == cat));
        assert_eq!(found("bell", "")[0].name, "bell");
        let names = grid_names("bell.circle.fill", "");
        assert_eq!(names[0], "bell.circle.fill");
        assert!(names.len() > 1);
        let bells = grid_names("bell", "");
        assert_eq!(bells[0], "bell");
        assert_eq!(bells.iter().filter(|n| *n == "bell").count(), 1);
    }

    #[test]
    fn every_bench_effect_and_variant_exists() {
        for e in EFFECTS {
            assert!(SymbolEffect::from_name(e).is_some(), "{e}");
        }
        for v in VARIANTS {
            let l = Look {
                variant: v.into(),
                ..look()
            };
            assert!(veka::symbols::exists(&l.full_name()), "{}", l.full_name());
        }
    }

    #[test]
    fn a_symbol_of_the_user_library_ships_with_the_project() {
        let tmp = std::env::temp_dir().join(format!("veka-ship-symbols-{}", std::process::id()));
        let user = tmp.join("user");
        std::fs::create_dir_all(&user).unwrap();
        std::fs::write(user.join("my.logo.vkglyph"), "mine").unwrap();
        std::fs::write(user.join("my.mark.vkglyph"), "new").unwrap();
        let project = veka_project::Project::create(&tmp, "Ship", veka_project::Layout::Folder).unwrap();
        let file = project.resolve(&project.manifest.entree);
        let shipped = project.symbols_dir();
        ship_custom_symbols(&file, "Image(systemName: \"bell\")", &user);
        assert!(!shipped.join("bell.vkglyph").exists());
        std::fs::create_dir_all(&shipped).unwrap();
        std::fs::write(shipped.join("my.mark.vkglyph"), "kept").unwrap();
        ship_custom_symbols(
            &file,
            "VStack {\n    Image(symbol: \"my.logo.circle\")\n    Image(symbol: \"my.mark\")\n}",
            &user,
        );
        assert_eq!(
            std::fs::read_to_string(shipped.join("my.logo.vkglyph")).unwrap(),
            "mine"
        );
        assert_eq!(
            std::fs::read_to_string(shipped.join("my.mark.vkglyph")).unwrap(),
            "kept"
        );
        std::fs::remove_dir_all(&tmp).unwrap();
    }

    #[test]
    fn the_app_lays_out() {
        let mut s = Surface::new(component(view));
        s.resize(Size::new(SIZE.0, SIZE.1), 1.0);
        s.frame();
        assert!(s.rects_of("SystemImage").len() > 20);
        assert!(s.texts().iter().any(|t| t == "All"));
    }
}

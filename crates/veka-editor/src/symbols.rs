//! Veka Symbols: the library of Veka's symbols, as Apple's SF Symbols app. Categories on the left, a
//! search and the grid in the middle, the inspector on the right: weight, scale, rendering mode, colors,
//! variant, variable value, a bench for every effect, and the name or the code to copy in `.vk`, Rust or
//! C.
//!
//! `VekaSymbols` opens it on its own; Veka Editor opens it with its "Symbols" button.

use veka::prelude::*;
use veka::symbols::SymbolInfo;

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
                match self.value {
                    Some(v) => out.push_str(&format!("Image(systemName: \"{name}\", variableValue: {v:.2})")),
                    None => out.push_str(&format!("Image(systemName: \"{name}\")")),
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
                out.push_str(&format!("SystemImage(\"{name}\")"));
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
                out.push_str(&format!("VekaElement *e = veka_image_system(\"{name}\");"));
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

/// The names the grid shows: a name typed whole (`bell.circle.fill`, a symbol with its variants) first,
/// then the symbols found.
pub fn grid_names(query: &str, category: &str) -> Vec<String> {
    let q = query.trim();
    let exact = (!q.is_empty() && veka::symbols::exists(q)).then(|| q.to_string());
    let found = found(q, category).into_iter().map(|s| s.name.clone());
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
        (n, SymbolVariableValueMode::Color) => format!("{n} layers light up one after the other."),
        (n, SymbolVariableValueMode::Draw) => format!("{n} layers draw themselves up to the value."),
    }
}

fn cell(name: &str, selected: State<String>, is_selected: bool) -> Element {
    let name = name.to_string();
    let shown = name.clone();
    let tile = VStack![spacing: 8;
        SystemImage(name.clone()).font(Font::Title),
        Text(shown)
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
    ScrollView![stack(Axis::Vertical, Some(2.0), items).padding(8)].frame_width(190)
}

fn title_case(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

/// The app's view.
pub fn view() -> impl View {
    let query = State::new(String::new());
    let category = State::new(String::new());
    let selected = State::new("star".to_string());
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

    let q = query.get();
    let cat = category.get();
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
    let look = Look {
        name: sel.clone(),
        variant: variant.get(),
        mode: mode.get(),
        weight: weight.get() as f32,
        scale: scale.get(),
        value: variable.get().then(|| level.get() as f32),
        value_mode: value_mode.get(),
        effect: Some(effect.get()),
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
    let center = VStack![spacing: 10;
        HStack![spacing: 10;
            TextField("Search (trash, wifi, bell.circle.fill…)", query).frame_width(340),
            Text(format!("{total} symbols"))
                .foreground(Token::Foreground.secondary()),
            Spacer(),
        ],
        style(grid.frame_flex(Flex::new().max(f32::INFINITY), Flex::new().max(f32::INFINITY))),
    ]
    .padding(12)
    .frame_flex(Flex::new().max(f32::INFINITY), Flex::new().max(f32::INFINITY));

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
    let inspector = ScrollView![VStack![spacing: 12;
        preview,
        Text(full.clone()).font(Font::Headline),
        // The name and the code first: they stay in sight in a small window.
        HStack![spacing: 8;
            Button("Copy Name", move || {
                veka::ui::set_clipboard_text(&full);
                copied.set("Name copied".into());
            }),
            Button("Copy Code", move || {
                veka::ui::set_clipboard_text(&code_for_copy);
                copied.set("Code copied".into());
            }),
        ],
        Text(copied.get()).font(Font::Caption).foreground(Token::Foreground.secondary()),
        Picker("", lang, Lang::ALL.map(|l| (l, l.name()))),
        // Scrolls rather than overflowing the inspector or pushing the settings out of sight.
        ScrollView![ScrollAxes::BOTH; Text(code).font(Font::Footnote).padding(10)]
            .frame(WIDTH, CODE_HEIGHT)
            .background_shape(
                Token::TextFieldBackground,
                Shape::RoundedRectangle(CornerRadii::all(8.0)),
            ),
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
        HStack![spacing: 8;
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
        Divider(),
        Text("Effects").font(Font::Headline),
        // Alone on its line: the longest names take the whole width.
        Picker("", effect, EFFECTS.map(|e| (e.to_string(), e.to_string()))).picker_style(PickerStyle::Menu),
        HStack![spacing: 8;
            Button("Play", move || plays.set(plays.get() + 1)).disabled(active.get()),
            Toggle("Active", active),
        ],
        HStack![spacing: 8;
            Text(format!("Speed {:.1}×", speed.get())).frame_width(90),
            Slider(speed, 0.25..=3.0),
        ],
    ]
    .frame_width(WIDTH)
    .padding(14)]
    .frame_width(WIDTH + 30.0);

    HStack![spacing: 0;
        sidebar(category),
        Divider(),
        center,
        Divider(),
        inspector,
    ]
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
        }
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
    fn the_app_lays_out() {
        let mut s = Surface::new(component(view));
        s.resize(Size::new(SIZE.0, SIZE.1), 1.0);
        s.frame();
        assert!(s.rects_of("SystemImage").len() > 20);
        assert!(s.texts().iter().any(|t| t == "All"));
    }
}

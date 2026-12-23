//! The layer and animation editor of Veka Symbols: the layers of a custom symbol (order, names, merge,
//! split, style) and, for every symbol, the settings its effects use (role, color, variable place, pivot,
//! group, knockout). A built-in symbol keeps its drawing: only its settings change, saved as a
//! `settings "bell" { … }` file.

use std::path::Path as FsPath;
use std::sync::Arc;

use crate::said;
use veka::graphics::{Path, PathEl};
use veka::prelude::*;
use veka::symbols::{CustomSymbol, Glyph, Layer, LayerSettings, LayerStyle, Role, SymbolSettings};
use veka::ui::localized_format;

/// A symbol being edited.
#[derive(Clone, Debug, PartialEq)]
pub struct Edit {
    /// A custom symbol (its layers change), or a built-in one (only their settings).
    pub custom: bool,
    /// The symbol as it is now.
    pub symbol: CustomSymbol,
    /// As it was when opened or last saved: what Revert goes back to.
    pub saved: CustomSymbol,
    /// A built-in symbol as Veka draws it, without settings.
    pub base: Option<Glyph>,
    /// The selected layer.
    pub layer: usize,
}

fn layer_names(n: usize) -> Vec<String> {
    (1..=n).map(|i| format!("Layer {i}")).collect()
}

impl Edit {
    /// Opens `name`, a custom symbol or a built-in one (`bell`, `bell.fill`).
    pub fn open(name: &str) -> Option<Edit> {
        if let Some(s) = veka::symbols::custom_symbols()
            .into_iter()
            .find(|s| s.name == name)
        {
            return Some(Edit {
                custom: true,
                saved: s.clone(),
                symbol: s,
                base: None,
                layer: 0,
            });
        }
        let base = veka::symbols::builtin_glyph(name)?;
        let mut glyph = base.clone();
        if let Some(settings) = veka::symbols::settings_of(name) {
            for (n, l) in &settings.layers {
                if let Some(layer) = glyph.layers.get_mut(*n) {
                    l.apply(layer);
                }
            }
        }
        let symbol = CustomSymbol {
            name: name.to_string(),
            keywords: Vec::new(),
            category: String::new(),
            layer_names: layer_names(glyph.layers.len()),
            glyph,
        };
        Some(Edit {
            custom: false,
            saved: symbol.clone(),
            symbol,
            base: Some(base),
            layer: 0,
        })
    }

    pub fn name(&self) -> &str {
        &self.symbol.name
    }

    pub fn layers(&self) -> &[Layer] {
        &self.symbol.glyph.layers
    }

    pub fn selected(&self) -> Option<&Layer> {
        self.symbol.glyph.layers.get(self.layer)
    }

    /// Whether it changed since it was opened or saved.
    pub fn changed(&self) -> bool {
        self.symbol != self.saved
    }

    /// The settings of a built-in symbol: what differs from Veka's drawing.
    pub fn settings(&self) -> SymbolSettings {
        let layers = match &self.base {
            Some(base) => base
                .layers
                .iter()
                .zip(&self.symbol.glyph.layers)
                .enumerate()
                .map(|(i, (from, to))| (i, LayerSettings::between(from, to)))
                .filter(|(_, s)| !s.is_empty())
                .collect(),
            None => Vec::new(),
        };
        SymbolSettings {
            name: self.symbol.name.clone(),
            layers,
        }
    }

    /// The symbol as it is now, for every view that shows it.
    pub fn apply(&self) -> Result<(), String> {
        show(self.custom, &self.symbol, self.base.as_ref())
    }

    /// Back to what was saved.
    pub fn revert(&mut self) -> Result<(), String> {
        self.symbol = self.saved.clone();
        self.layer = self.layer.min(self.symbol.glyph.layers.len().saturating_sub(1));
        self.apply()
    }

    /// The file it is saved in: `my.logo.vkglyph`, or `bell.settings.vkglyph` for a built-in symbol.
    pub fn file_name(&self) -> String {
        if self.custom {
            format!("{}.vkglyph", self.symbol.name)
        } else {
            format!("{}.settings.vkglyph", self.symbol.name)
        }
    }

    /// The `.vkglyph` text that keeps it.
    pub fn file_text(&self) -> String {
        if self.custom {
            self.symbol.to_vkglyph()
        } else {
            self.settings().to_vkglyph()
        }
    }

    /// Saves it in `dir`. A built-in symbol without settings has its file removed.
    pub fn save(&mut self, dir: &FsPath) -> Result<(), String> {
        let path = dir.join(self.file_name());
        if !self.custom && self.settings().layers.is_empty() {
            if path.exists() {
                std::fs::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            }
        } else {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            std::fs::write(&path, self.file_text()).map_err(|e| format!("{}: {e}", path.display()))?;
        }
        self.apply()?;
        self.saved = self.symbol.clone();
        Ok(())
    }

    /// Changes the selected layer.
    pub fn set(&mut self, f: impl FnOnce(&mut Layer)) {
        if let Some(l) = self.symbol.glyph.layers.get_mut(self.layer) {
            f(l);
        }
    }

    /// Moves the selected layer up (`-1`, drawn earlier) or down (`1`). Custom symbols only.
    pub fn move_layer(&mut self, by: isize) {
        let to = self.layer as isize + by;
        if !self.custom || to < 0 || to as usize >= self.symbol.glyph.layers.len() {
            return;
        }
        let to = to as usize;
        self.symbol.glyph.layers.swap(self.layer, to);
        self.symbol.layer_names.swap(self.layer, to);
        self.layer = to;
    }

    /// Merges the selected layer with the next one, which takes its place. Custom symbols only.
    pub fn merge_next(&mut self) {
        let i = self.layer;
        if !self.custom || i + 1 >= self.symbol.glyph.layers.len() {
            return;
        }
        let next = self.symbol.glyph.layers.remove(i + 1);
        self.symbol.layer_names.remove(i + 1);
        let l = &mut self.symbol.glyph.layers[i];
        let mut path = (*l.path).clone();
        path.elements.extend(next.path.elements.iter().copied());
        l.path = Arc::new(path);
        // Drawn at other weights: each drawing merged with the next layer's at the same weight; a weight
        // that one of them lacks is let go (the other drawings would not have the same points).
        let masters = std::mem::take(&mut l.masters);
        l.masters = masters
            .into_iter()
            .filter_map(|(w, p)| {
                let other = next.masters.iter().find(|(nw, _)| *nw == w)?;
                let mut p = (*p).clone();
                p.elements.extend(other.1.elements.iter().copied());
                Some((w, Arc::new(p)))
            })
            .collect();
    }

    /// Splits the selected layer into one layer for each of its shapes (subpaths). Custom symbols only.
    pub fn split(&mut self) {
        let i = self.layer;
        if !self.custom {
            return;
        }
        let Some(layer) = self.symbol.glyph.layers.get(i).cloned() else {
            return;
        };
        let parts = subpaths(&layer.path);
        if parts.len() < 2 {
            return;
        }
        let name = self.symbol.layer_names.get(i).cloned().unwrap_or_default();
        let n = parts.len();
        // Its drawings at other weights split the same way, shape by shape.
        let masters: Vec<(f32, Vec<Path>)> = layer
            .masters
            .iter()
            .map(|(w, p)| (*w, subpaths(p)))
            .filter(|(_, m)| m.len() == n)
            .collect();
        let layers: Vec<Layer> = parts
            .into_iter()
            .enumerate()
            .map(|(k, p)| Layer {
                path: Arc::new(p),
                masters: masters
                    .iter()
                    .map(|(w, m)| (*w, Arc::new(m[k].clone())))
                    .collect(),
                ..layer.clone()
            })
            .collect();
        self.symbol.glyph.layers.splice(i..=i, layers);
        let names: Vec<String> = (1..=n).map(|k| format!("{name} {k}")).collect();
        self.symbol.layer_names.splice(i..=i, names);
    }

    /// Renames the selected layer.
    pub fn rename(&mut self, name: &str) {
        if let Some(n) = self.symbol.layer_names.get_mut(self.layer) {
            *n = name.to_string();
        }
    }
}

/// Shows `symbol` in every view: a custom symbol is registered again, a built-in one gets its settings.
fn show(custom: bool, symbol: &CustomSymbol, base: Option<&Glyph>) -> Result<(), String> {
    if custom {
        return veka::symbols::register_symbol(symbol.clone());
    }
    let Some(base) = base else { return Ok(()) };
    let layers: Vec<(usize, LayerSettings)> = base
        .layers
        .iter()
        .zip(&symbol.glyph.layers)
        .enumerate()
        .map(|(i, (from, to))| (i, LayerSettings::between(from, to)))
        .filter(|(_, s)| !s.is_empty())
        .collect();
    if layers.is_empty() {
        veka::symbols::unregister_settings(&symbol.name);
        Ok(())
    } else {
        veka::symbols::register_settings(SymbolSettings {
            name: symbol.name.clone(),
            layers,
        })
    }
}

/// Which weights a layer is drawn at: "Drawn at Ultralight, Regular and Black", or how it follows the
/// weight.
fn weights_text(l: &Layer) -> String {
    if l.masters.is_empty() {
        return localized_format(
            match l.style {
                LayerStyle::Fill => "Follows the weight by its outline",
                _ => "Follows the weight by its stroke width",
            },
            &[],
        );
    }
    let mut weights: Vec<f32> = l.masters.iter().map(|m| m.0).collect();
    weights.push(400.0);
    weights.sort_by(f32::total_cmp);
    let names: Vec<String> = weights
        .iter()
        .filter_map(|w| veka::symbols::weight_name(*w))
        .map(|n| format!("{}{}", n[..1].to_uppercase(), &n[1..]))
        .collect();
    match names.split_last() {
        Some((last, rest)) if !rest.is_empty() => localized_format(
            "Drawn at %@ and %@, in between at other weights",
            &[rest.join(", ").into(), last.clone().into()],
        ),
        _ => localized_format("Drawn at %@", &[names.join(", ").into()]),
    }
}

/// The shapes of a path: a path for each `MoveTo`.
fn subpaths(path: &Path) -> Vec<Path> {
    let mut out: Vec<Path> = Vec::new();
    for e in &path.elements {
        if matches!(e, PathEl::MoveTo(_)) || out.is_empty() {
            out.push(Path::new());
        }
        if let Some(p) = out.last_mut() {
            p.elements.push(*e);
        }
    }
    out.retain(|p| p.elements.len() > 1);
    out
}

fn role_name(r: Role) -> &'static str {
    match r {
        Role::Primary => "Primary",
        Role::Secondary => "Secondary",
        Role::Tertiary => "Tertiary",
    }
}

/// Changes the symbol being edited with `f`, then shows its message, and the selected layer's name in
/// the name field. Each state is read and written on its own: never one inside the change of another.
fn modify(
    edit: State<Option<Edit>>,
    layer_name: State<String>,
    status: State<String>,
    f: impl FnOnce(&mut Edit) -> Option<String>,
) {
    let Some(mut e) = edit.get() else { return };
    let message = f(&mut e);
    let name = e.symbol.layer_names.get(e.layer).cloned().unwrap_or_default();
    edit.set(Some(e));
    if layer_name.get() != name {
        layer_name.set(name);
    }
    if let Some(m) = message {
        status.set(m);
    }
}

/// The width of the list of layers.
const LIST: f32 = 200.0;

/// The side of the editor's canvas.
pub const CANVAS: f32 = 320.0;

/// The editor: the layers on the left, the symbol large in the middle (a click places the pivot of the
/// selected layer), and the settings of the selected layer under it. `style` gives the symbol the
/// inspector's look; `status` takes the messages.
pub fn editor(
    edit: State<Option<Edit>>,
    layer_name: State<String>,
    style: impl Fn(Element) -> Element,
    status: State<String>,
    dir: Option<std::path::PathBuf>,
    closing: State<bool>,
) -> Element {
    let Some(e) = edit.get() else {
        return stack(Axis::Vertical, Some(0.0), Vec::new());
    };
    let change = move |f: Box<dyn FnOnce(&mut Edit)>| {
        modify(edit, layer_name, status, move |e| {
            f(e);
            e.apply().err()
        })
    };
    // The layers.
    let rows: Vec<Element> = e
        .layers()
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let on = i == e.layer;
            let name = e.symbol.layer_names.get(i).cloned().unwrap_or_default();
            let kind = match l.style {
                LayerStyle::Stroke => "Stroke",
                LayerStyle::Fill => "Fill",
                LayerStyle::FillAndStroke => "Fill + Stroke",
                LayerStyle::Gap { .. } => "Gap",
            };
            // Under the layer's name, both words in the page's language.
            let about = [kind, role_name(l.role)].map(|w| localized_format(w, &[]).to_lowercase());
            let row = VStack![spacing: Spacing::Xxs;
                HStack![Text(format!("{}. {name}", i + 1)), Spacer()],
                HStack![
                    Text(about.join(" · "))
                        .font(Font::Caption)
                        .foreground(if on { Paint::from(Color::White) } else { Token::Foreground.secondary().into() }),
                    Spacer(),
                ],
            ]
            .padding(6);
            let row = if on {
                row.foreground(Color::White)
                    .background_shape(Color::Blue, Shape::RoundedRectangle(CornerRadii::all(6.0)))
            } else {
                row
            };
            row.on_tap(move || {
                modify(edit, layer_name, status, move |e| {
                    e.layer = i;
                    None
                })
            })
        })
        .collect();
    let custom = e.custom;
    let list = VStack![spacing: Spacing::Small;
        HStack![Text("Layers").font(Font::Headline), Spacer()],
        stack(Axis::Vertical, Spacing::Xxs, rows),
        HStack![spacing: Spacing::Small;
            Button("Move up", move || change(Box::new(|e| e.move_layer(-1)))).disabled(!custom),
            Button("Move down", move || change(Box::new(|e| e.move_layer(1)))).disabled(!custom),
            Spacer(),
        ],
        HStack![spacing: Spacing::Small;
            Button("Merge", move || change(Box::new(|e| e.merge_next()))).disabled(!custom),
            Button("Split", move || change(Box::new(|e| e.split()))).disabled(!custom),
            Spacer(),
        ],
    ]
    .frame_width(LIST);

    // The symbol, large, with the selected layer outlined and its pivot.
    let selected_path = e.selected().map(|l| l.path.clone());
    let pivot = e.selected().and_then(|l| l.pivot);
    let overlay = Canvas(move |g, size| {
        let k = size.width / veka::symbols::GRID;
        g.stroke(
            Path::rect(Rect::new(0.0, 0.0, size.width, size.height)),
            Color::Gray.opacity(0.3),
            1.0,
        );
        if let Some(p) = &selected_path {
            let scaled = veka::symbols::map_path(p, |q| Point::new(q.x * k, q.y * k));
            g.stroke(scaled, Color::Red.opacity(0.8), 1.5);
        }
        if let Some(p) = pivot {
            let c = Point::new(p.x * k, p.y * k);
            g.fill(Path::circle(c, 5.0), Color::Red);
            g.stroke(Path::circle(c, 9.0), Color::Red, 1.5);
        }
    });
    let canvas = ZStack![style(SystemImage(e.name().to_string()).resizable()), overlay,]
        .frame(CANVAS, CANVAS)
        .gesture(SpatialTapGesture::new().on_ended(move |v| {
            let k = veka::symbols::GRID / CANVAS;
            let p = Point::new(
                (v.location.x * k * 2.0).round() / 2.0,
                (v.location.y * k * 2.0).round() / 2.0,
            );
            change(Box::new(move |e| e.set(|l| l.pivot = Some(p))));
        }));

    // The settings of the selected layer.
    let l = e.selected().cloned();
    let settings: Element = match l {
        None => Text("No layer").into_element(),
        Some(l) => {
            let role = Bind::new(
                move || {
                    edit.get()
                        .and_then(|e| e.selected().map(|l| l.role))
                        .unwrap_or(Role::Primary)
                },
                move |r| change(Box::new(move |e| e.set(|l| l.role = r))),
            );
            let style_bind = Bind::new(
                move || {
                    edit.get()
                        .and_then(|e| e.selected().map(|l| l.style))
                        .map_or(0, |s| match s {
                            LayerStyle::Stroke => 0,
                            LayerStyle::Fill => 1,
                            _ => 2,
                        })
                },
                move |s: i32| {
                    change(Box::new(move |e| {
                        e.set(|l| {
                            l.style = match s {
                                0 => LayerStyle::Stroke,
                                1 => LayerStyle::Fill,
                                _ => LayerStyle::FillAndStroke,
                            }
                        })
                    }))
                },
            );
            let has_color = Bind::new(
                move || {
                    edit.get()
                        .and_then(|e| e.selected().map(|l| l.color.is_some()))
                        .unwrap_or(false)
                },
                move |on: bool| {
                    change(Box::new(move |e| {
                        e.set(|l| l.color = on.then_some(l.color.unwrap_or(Color::Red)))
                    }))
                },
            );
            let color = Bind::new(
                move || {
                    edit.get()
                        .and_then(|e| e.selected().and_then(|l| l.color))
                        .unwrap_or(Color::Red)
                },
                move |c: Color| change(Box::new(move |e| e.set(|l| l.color = Some(c)))),
            );
            let variable = Bind::new(
                move || {
                    edit.get()
                        .and_then(|e| e.selected().and_then(|l| l.variable))
                        .map_or(-1, |v| v as i64)
                },
                move |v: i64| {
                    change(Box::new(move |e| {
                        e.set(|l| l.variable = (v >= 0).then_some(v as u8))
                    }))
                },
            );
            let group = Bind::new(
                move || {
                    edit.get()
                        .and_then(|e| e.selected().and_then(|l| l.group))
                        .map_or(-1, |v| v as i64)
                },
                move |v: i64| {
                    change(Box::new(move |e| {
                        e.set(|l| l.group = (v >= 0).then_some(v as u8))
                    }))
                },
            );
            let knockout = Bind::new(
                move || {
                    edit.get()
                        .and_then(|e| e.selected().map(|l| l.knockout))
                        .unwrap_or(false)
                },
                move |on: bool| change(Box::new(move |e| e.set(|l| l.knockout = on))),
            );
            let pivot_text = match l.pivot {
                Some(p) => format!("Pivot {}, {}", p.x, p.y),
                None => "Pivot: none (click the symbol to place it)".to_string(),
            };
            let name_row: Element = if custom {
                HStack![spacing: Spacing::Small;
                    Text("Name").frame_width(80),
                    TextField("Layer name", layer_name)
                        .on_change(layer_name.get(), move || {
                            let n = layer_name.get();
                            if let Some(mut e) = edit.get()
                                && e.symbol.layer_names.get(e.layer) != Some(&n)
                            {
                                e.rename(&n);
                                edit.set(Some(e));
                            }
                        }),
                ]
                .into_element()
            } else {
                Text("A built-in symbol keeps its drawing: only its settings change.")
                    .font(Font::Caption)
                    .foreground(Token::Foreground.secondary())
                    .into_element()
            };
            VStack![spacing: Spacing::Small;
                name_row,
                Picker("Style", style_bind, [(0, "Stroke"), (1, "Fill"), (2, "Fill + Stroke")])
                    .picker_style(PickerStyle::Menu)
                    .disabled(!custom),
                Picker("Role", role, [(Role::Primary, "Primary"), (Role::Secondary, "Secondary"), (Role::Tertiary, "Tertiary")])
                    .picker_style(PickerStyle::Menu),
                HStack![spacing: Spacing::Small;
                    Toggle("Own color (multicolor)", has_color),
                    Spacer(),
                    ColorPicker("", color),
                ],
                Stepper(
                    match l.variable {
                        Some(v) => localized_format("Variable value: place %@", &[(v + 1).to_string().into()]),
                        None => "Variable value: not lit".to_string(),
                    },
                    variable,
                    -1..=15,
                ),
                HStack![spacing: Spacing::Small;
                    Text(pivot_text),
                    Spacer(),
                    Button("Clear pivot", move || change(Box::new(|e| e.set(|l| l.pivot = None)))).disabled(l.pivot.is_none()),
                ],
                Stepper(
                    match l.group {
                        Some(g) => localized_format("Moves with group %@", &[g.to_string().into()]),
                        None => "Moves on its own".to_string(),
                    },
                    group,
                    -1..=15,
                ),
                Toggle("Knockout (cut out in one color)", knockout),
                Text(weights_text(&l))
                    .font(Font::Caption)
                    .foreground(Token::Foreground.secondary()),
            ]
            .into_element()
        }
    };

    // The bar: what is edited, and the file.
    let changed = e.changed();
    let save_dir = dir.clone();
    let title = if custom {
        localized_format("Editing %@", &[e.name().to_string().into()])
    } else {
        localized_format("Animation settings of %@", &[e.name().to_string().into()])
    };
    let export_name = e.name().to_string();
    let closing_title = localized_format("Save changes to “%@”?", &[e.name().to_string().into()]);
    let close_dir = dir.clone();
    let template_name = export_name.clone();
    // A dialog's title is translated here: the button's action runs without the view's language.
    let svg_title = localized_format("Export the symbol as SVG", &[]);
    let template_title = localized_format(
        "Export the symbol as an SF Symbols template (Ultralight, Regular and Black)",
        &[],
    );
    let saved = said("Saved %@");
    let exported = said("Exported %@");
    let exported_template = said("Exported the template %@");
    let not_saved = said("Couldn't save: %@");
    let saved_by_button = saved.clone();
    let bar = HStack![spacing: Spacing::Small;
        Button("Revert", move || modify(edit, layer_name, status, |e| e.revert().err()))
        .disabled(!changed)
        .fixed_size(),
        Button("Save", move || {
            let Some(dir) = save_dir.clone() else {
                status.set("No folder for the user's symbols".into());
                return;
            };
            let saved = saved_by_button.clone();
            modify(edit, layer_name, status, move |e| {
                Some(match e.save(&dir) {
                    Ok(()) => saved(&e.file_name()),
                    Err(m) => m,
                })
            });
        })
        .disabled(!changed)
        .fixed_size(),
        Button("Export SVG…", move || {
            let Some(e) = edit.get() else { return };
            let Some(path) = veka::app::save_file_dialog(&format!("{export_name}.svg"), &["svg".to_string()], &svg_title)
            else {
                return;
            };
            match std::fs::write(&path, e.symbol.to_svg()) {
                Ok(()) => status.set(exported(&path)),
                Err(m) => status.set(format!("{path}: {m}")),
            }
        })
        .fixed_size(),
        Button("Export template…", move || {
            let Some(e) = edit.get() else { return };
            let Some(path) = veka::app::save_file_dialog(
                &format!("{template_name}.svg"),
                &["svg".to_string()],
                &template_title,
            ) else {
                return;
            };
            match std::fs::write(&path, veka::symbols::to_template(&e.symbol)) {
                Ok(()) => status.set(exported_template(&path)),
                Err(m) => status.set(format!("{path}: {m}")),
            }
        })
        .fixed_size(),
        // Unsaved changes are never let go without asking (VG-FORM-03).
        Button("Done", move || {
            if edit.get().is_some_and(|e| e.changed()) {
                closing.set(true);
            } else {
                edit.set(None);
            }
        })
        .fixed_size(),
    ]
    .alert(
        closing_title,
        closing,
        vec![
            AlertAction::cancel("Cancel"),
            AlertAction::destructive("Discard changes", move || {
                if let Some(mut e) = edit.get()
                    && let Err(m) = e.revert()
                {
                    status.set(m);
                }
                edit.set(None);
            }),
            AlertAction::primary("Save changes", move || {
                let Some(dir) = close_dir.clone() else {
                    status.set("Couldn't save: no folder for your symbols.".into());
                    return;
                };
                let Some(mut e) = edit.get() else { return };
                match e.save(&dir) {
                    Ok(()) => {
                        status.set(saved(&e.file_name()));
                        edit.set(None);
                    }
                    // The edit stays open with its changes.
                    Err(m) => status.set(not_saved(&m)),
                }
            }),
        ],
        Some("Your changes will be lost if you don't save them."),
    );

    // Its own size, scrolled in a small window rather than drawn over the panes beside it.
    let content = VStack![spacing: Spacing::Medium;
        HStack![spacing: Spacing::Small;
            Text(title).font(Font::Headline),
            Text(if changed { "Edited" } else { "" }).font(Font::Caption).foreground(Token::Foreground.secondary()),
            Spacer(),
        ],
        HStack![bar, Spacer()],
        // What the bar's buttons did, under them.
        HStack![
            Text(status.get())
                .font(Font::Caption)
                .foreground(Token::Foreground.secondary())
                // A long path wraps instead of widening the editor.
                .frame_width(LIST + 16.0 + CANVAS),
            Spacer(),
        ],
        // Both from the top (Leading is the top in a horizontal stack).
        stack_aligned(
            Axis::Horizontal,
            Alignment::Leading,
            Spacing::Large,
            vec![list, VStack![spacing: Spacing::Medium; canvas, settings.frame_width(CANVAS)].into_element()],
        ),
    ]
    .padding(Spacing::Medium)
    // Its columns, or its bar when the translated buttons are wider.
    .frame_flex(Flex::new().min(LIST + 16.0 + CANVAS + 24.0), Flex::new());
    ScrollView![ScrollAxes::BOTH; content]
        .clipped()
        .frame_flex(Flex::new().max(f32::INFINITY), Flex::new().max(f32::INFINITY))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn custom(name: &str) -> Edit {
        let s = veka::symbols::parse_vkglyph(&format!(
            "glyph \"{name}\" {{\n  layer \"a\" {{ path \"M4 4 L20 4 M4 12 L20 12\" }}\n  layer \"b\" {{ style .fill  path \"M4 16 H20 V20 H4 Z\" }}\n}}\n"
        ))
        .unwrap()
        .remove(0);
        veka::symbols::register_symbol(s).unwrap();
        Edit::open(name).unwrap()
    }

    #[test]
    fn layers_move_merge_split_and_rename() {
        let mut e = custom("editor.test.layers");
        assert!(e.custom && !e.changed());
        e.split();
        assert_eq!(e.symbol.layer_names, ["a 1", "a 2", "b"]);
        e.layer = 2;
        e.move_layer(-1);
        assert_eq!(e.symbol.layer_names, ["a 1", "b", "a 2"]);
        assert_eq!(e.layer, 1);
        assert_eq!(e.layers()[1].style, LayerStyle::Fill);
        e.merge_next();
        assert_eq!(e.symbol.layer_names, ["a 1", "b"]);
        e.rename("both");
        assert_eq!(e.symbol.layer_names[1], "both");
        assert!(e.changed());
        e.apply().unwrap();
        assert_eq!(
            veka::symbols::glyph("editor.test.layers", veka::symbols::Variants::NONE)
                .unwrap()
                .layers
                .len(),
            2
        );
        e.revert().unwrap();
        assert_eq!(e.symbol.layer_names, ["a", "b"]);
        assert_eq!(
            veka::symbols::glyph("editor.test.layers", veka::symbols::Variants::NONE)
                .unwrap()
                .layers
                .len(),
            2
        );
        veka::symbols::unregister_symbol("editor.test.layers");
    }

    #[test]
    fn drawings_at_other_weights_split_and_merge_with_their_layer() {
        let name = "editor.test.weights";
        let s = veka::symbols::parse_vkglyph(&format!(
            "glyph \"{name}\" {{\n  layer \"a\" {{ style .fill\n    path \"M4 4 L8 4 L8 8 Z M12 4 L16 4 L16 8 Z\"\n    path.black \"M3 3 L9 3 L9 9 Z M11 3 L17 3 L17 9 Z\" }}\n}}\n"
        ))
        .unwrap()
        .remove(0);
        veka::symbols::register_symbol(s).unwrap();
        let mut e = Edit::open(name).unwrap();
        assert!(weights_text(&e.layers()[0]).contains("Regular and Black"));
        e.split();
        assert_eq!(e.layers().len(), 2);
        for l in e.layers() {
            assert_eq!(l.masters.len(), 1);
            assert!(veka::symbols::compatible(&l.path, &l.masters[0].1));
        }
        e.layer = 0;
        e.merge_next();
        let l = &e.layers()[0];
        assert!(l.masters.len() == 1 && veka::symbols::compatible(&l.path, &l.masters[0].1));
        let template = veka::symbols::to_template(&e.symbol);
        assert!(veka::symbols::import_template("editor.test.back", &template).is_ok());
        veka::symbols::unregister_symbol(name);
    }

    #[test]
    fn a_custom_symbol_saves_its_file() {
        let dir = std::env::temp_dir().join(format!("veka-editor-glyph-{}", std::process::id()));
        let mut e = custom("editor.test.save");
        e.set(|l| l.pivot = Some(Point::new(12.0, 4.0)));
        e.save(&dir).unwrap();
        assert!(!e.changed());
        let text = std::fs::read_to_string(dir.join("editor.test.save.vkglyph")).unwrap();
        assert!(text.contains("pivot 12, 4"), "{text}");
        let _ = std::fs::remove_dir_all(&dir);
        veka::symbols::unregister_symbol("editor.test.save");
    }

    #[test]
    fn a_built_in_symbol_keeps_its_drawing_and_saves_its_settings() {
        let dir = std::env::temp_dir().join(format!("veka-editor-settings-{}", std::process::id()));
        // A symbol no other test sets.
        let mut e = Edit::open("bolt").unwrap();
        assert!(!e.custom);
        e.move_layer(1);
        e.split();
        e.merge_next();
        assert_eq!(
            e.symbol.glyph, e.saved.glyph,
            "a built-in drawing does not change"
        );
        e.set(|l| {
            l.pivot = Some(Point::new(12.0, 12.0));
            l.role = Role::Tertiary;
        });
        assert_eq!(e.settings().layers.len(), 1);
        e.save(&dir).unwrap();
        let file = dir.join("bolt.settings.vkglyph");
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.starts_with("settings \"bolt\""), "{text}");
        let g = veka::symbols::glyph("bolt", veka::symbols::Variants::NONE).unwrap();
        assert_eq!(g.layers[0].role, Role::Tertiary);
        // Opened again, it shows its settings; back to none, the file goes.
        let mut again = Edit::open("bolt").unwrap();
        assert_eq!(again.layers()[0].pivot, Some(Point::new(12.0, 12.0)));
        again.symbol.glyph = again.base.clone().unwrap();
        again.save(&dir).unwrap();
        assert!(!file.exists());
        assert!(veka::symbols::settings_of("bolt").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The editor of `name`, alone in a window.
    pub fn editing(name: &'static str) -> impl Fn() -> Element + Clone + 'static {
        editing_in(name, None)
    }

    /// The same, saving in `dir`.
    pub fn editing_in(
        name: &'static str,
        dir: Option<std::path::PathBuf>,
    ) -> impl Fn() -> Element + Clone + 'static {
        move || {
            let edit = State::new(Edit::open(name));
            let layer_name = State::new("a".to_string());
            let status = State::new(String::new());
            let style = |e: Element| {
                e.symbol_rendering_mode(SymbolRenderingMode::Hierarchical)
                    .foreground(Color::Blue)
            };
            editor(edit, layer_name, style, status, dir.clone(), State::new(false))
        }
    }

    #[test]
    fn the_editor_lays_out() {
        custom("editor.test.view");
        let mut s = Surface::new(component(editing("editor.test.view")));
        s.resize(Size::new(900.0, 700.0), 1.0);
        s.frame();
        let texts = s.texts();
        assert!(texts.iter().any(|t| t == "Editing editor.test.view"), "{texts:?}");
        assert!(
            texts.iter().any(|t| t == "1. a") && texts.iter().any(|t| t == "2. b"),
            "{texts:?}"
        );
        let r = s.rects_of("SystemImage");
        assert!(r.iter().any(|r| (r.width() - CANVAS).abs() < 0.5), "{r:?}");
        veka::symbols::unregister_symbol("editor.test.view");
    }

    fn click(s: &mut Surface, p: Point) {
        use veka::ui::{InputEvent, PointerButton};
        s.handle(InputEvent::PointerMoved { position: p });
        s.handle(InputEvent::PointerDown {
            position: p,
            button: PointerButton::Primary,
        });
        s.handle(InputEvent::PointerUp {
            position: p,
            button: PointerButton::Primary,
        });
        s.frame();
    }

    fn text_at(s: &Surface, t: &str) -> Point {
        let texts = s.texts();
        let i = texts
            .iter()
            .position(|x| x == t)
            .unwrap_or_else(|| panic!("{t} not in {texts:?}"));
        s.rects_of("Text")[i].center()
    }

    #[test]
    fn save_split_and_revert_from_the_buttons() {
        let dir = std::env::temp_dir().join(format!("veka-editor-buttons-{}", std::process::id()));
        custom("editor.test.buttons");
        let mut s = Surface::new(component(editing_in("editor.test.buttons", Some(dir.clone()))));
        s.resize(Size::new(700.0, 900.0), 1.0);
        s.frame();
        // A click on the symbol places the pivot; Save writes the file (it used to panic).
        let canvas = s
            .rects_of("SystemImage")
            .into_iter()
            .find(|r| (r.width() - CANVAS).abs() < 0.5)
            .unwrap();
        click(&mut s, canvas.center());
        assert!(s.texts().iter().any(|t| t == "Edited"));
        let p = text_at(&s, "Save");
        click(&mut s, p);
        let text = std::fs::read_to_string(dir.join("editor.test.buttons.vkglyph")).unwrap();
        assert!(text.contains("pivot 12, 12"), "{text}");
        assert!(!s.texts().iter().any(|t| t == "Edited"));
        // Split, then Revert.
        let p = text_at(&s, "Split");
        click(&mut s, p);
        assert!(s.texts().iter().any(|t| t == "1. a 1"), "{:?}", s.texts());
        let p = text_at(&s, "Revert");
        click(&mut s, p);
        assert!(s.texts().iter().any(|t| t == "1. a"), "{:?}", s.texts());
        let _ = std::fs::remove_dir_all(&dir);
        veka::symbols::unregister_symbol("editor.test.buttons");
    }

    #[test]
    fn done_asks_before_letting_changes_go() {
        custom("editor.test.done");
        let mut s = Surface::new(component(editing("editor.test.done")));
        s.resize(Size::new(700.0, 900.0), 1.0);
        s.frame();
        let p = text_at(&s, "Split");
        click(&mut s, p);
        assert!(s.texts().iter().any(|t| t == "Edited"));
        // Done keeps the edit and asks; Cancel leaves it as it was.
        let p = text_at(&s, "Done");
        click(&mut s, p);
        assert!(
            s.texts()
                .iter()
                .any(|t| t == "Save changes to “editor.test.done”?"),
            "{:?}",
            s.texts()
        );
        let p = text_at(&s, "Cancel");
        click(&mut s, p);
        assert!(s.texts().iter().any(|t| t == "1. a 1"), "{:?}", s.texts());
        // Discard changes reverts the symbol and closes the editor.
        let p = text_at(&s, "Done");
        click(&mut s, p);
        let p = text_at(&s, "Discard changes");
        click(&mut s, p);
        assert!(
            !s.texts().iter().any(|t| t == "Editing editor.test.done"),
            "{:?}",
            s.texts()
        );
        veka::symbols::unregister_symbol("editor.test.done");
    }

    #[test]
    fn subpaths_split_at_each_move() {
        let p = veka::symbols::parse_path("M0 0 L1 1 M2 2 L3 3 Z").unwrap();
        let parts = subpaths(&p);
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[1].elements.len(), 3);
    }
}

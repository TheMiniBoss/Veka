//! The tuning of the controls in the studio: the public look (`ControlLook`, for every control or one kind)
//! and Veka's internals (studio only), with their JSON:
//! `{ "all": { "clarity": 0, … }, "controls": { "button": { "look": { … }, "internals": { … } } } }`.
//! Missing keys keep Veka's values.

use serde_json::{Map, Value, json};
use veka::prelude::*;
use veka::ui::{ControlInternals, ControlKind, ControlLook, ControlTuning};

/// One public setting: its JSON key, label, range and help.
pub struct LookKnob {
    pub key: &'static str,
    pub label: &'static str,
    pub min: f64,
    pub max: f64,
    pub help: &'static str,
}

pub const LOOK_KNOBS: [LookKnob; 4] = [
    LookKnob {
        key: "clarity",
        label: "Clarity",
        min: -1.0,
        max: 1.0,
        help: "How much of the background shows through: -1 a dense tinted base, 0 Veka's, 1 the matter alone.",
    },
    LookKnob {
        key: "relief",
        label: "Relief",
        min: 0.0,
        max: 2.0,
        help: "Depth of the matter's waves and bevels: 0 flat, 1 Veka's, 2 deep.",
    },
    LookKnob {
        key: "roundness",
        label: "Roundness",
        min: 0.0,
        max: 1.0,
        help: "Corners: 0 square, 1 Veka's (capsules, round panels).",
    },
    LookKnob {
        key: "bounce",
        label: "Bounce",
        min: 0.0,
        max: 2.0,
        help: "Spring of presses and morphs: 0 none, 1 Veka's, 2 lively.",
    },
];

/// One internal setting, a factor of Veka's value (1 is Veka's).
pub struct InternalKnob {
    pub key: &'static str,
    pub label: &'static str,
    pub help: &'static str,
}

pub const INTERNAL_KNOBS: [InternalKnob; 15] = [
    InternalKnob {
        key: "intensity",
        label: "Matter relief",
        help: "Strength of the relief that bends light through the matter.",
    },
    InternalKnob {
        key: "amplitude",
        label: "Wave height",
        help: "Height of the waves in the matter.",
    },
    InternalKnob {
        key: "wave_size",
        label: "Wave size",
        help: "Size of the waves: smaller is finer ripples.",
    },
    InternalKnob {
        key: "speed",
        label: "Wave speed",
        help: "How fast the matter's field flows (0 frozen).",
    },
    InternalKnob {
        key: "refraction",
        label: "Refraction",
        help: "How much the relief displaces what is seen behind.",
    },
    InternalKnob {
        key: "dispersion",
        label: "Dispersion",
        help: "How much the relief splits the colors at its edges.",
    },
    InternalKnob {
        key: "highlight",
        label: "Highlights and rim",
        help: "Specular glints and the bright rim around the edge.",
    },
    InternalKnob {
        key: "magnification",
        label: "Lens",
        help: "Magnification of what is under a knob or the matter.",
    },
    InternalKnob {
        key: "blur",
        label: "Blur behind",
        help: "Blur of what is seen through the matter.",
    },
    InternalKnob {
        key: "opacity",
        label: "Matter opacity",
        help: "Opacity of the matter itself (its colors and light).",
    },
    InternalKnob {
        key: "base",
        label: "Base / veil opacity",
        help: "Opacity of the flat base or veil under the matter (Clarity moves it too).",
    },
    InternalKnob {
        key: "grow",
        label: "Swell on press",
        help: "How much a pressed or dragged part swells or stretches.",
    },
    InternalKnob {
        key: "radius",
        label: "Corner radius",
        help: "Corner radius of the panel (Roundness scales it too).",
    },
    InternalKnob {
        key: "response",
        label: "Spring duration",
        help: "Duration of the morph's spring: lower is faster.",
    },
    InternalKnob {
        key: "damping",
        label: "Spring damping",
        help: "How quickly the morph settles: lower overshoots more.",
    },
];

/// The settings that `kind` uses: its look's and Veka's internals. The others change nothing on it, and
/// the inspector hides them.
pub fn uses(kind: ControlKind, key: &str) -> bool {
    use ControlKind as K;
    // Every kind but the scroll bar is drawn in matter.
    let matter = kind != K::ScrollBar;
    let swells = matches!(
        kind,
        K::Button
            | K::ProminentButton
            | K::Toggle
            | K::Slider
            | K::Stepper
            | K::SegmentedPicker
            | K::ScrollBar
    );
    let panel = matches!(kind, K::Menu | K::Popover | K::Sheet | K::Tooltip | K::TextField);
    let springs = matches!(kind, K::Menu | K::Popover | K::Sheet);
    match key {
        "clarity" | "roundness" | "base" => true,
        "relief" | "intensity" | "amplitude" | "wave_size" | "speed" | "refraction" | "dispersion"
        | "highlight" | "magnification" | "blur" | "opacity" => matter,
        "bounce" => swells || springs,
        "grow" => swells,
        "radius" => panel,
        "response" | "damping" => springs,
        _ => true,
    }
}

/// Kinds of controls whose look shows up in `kind`'s, or the reverse, with how.
pub fn related(kind: ControlKind) -> Vec<(ControlKind, &'static str)> {
    use ControlKind as K;
    match kind {
        K::MenuButton => vec![
            (K::Menu, "its menu grows out of it"),
            (K::Popover, "popovers start from its look"),
            (K::Sheet, "sheets start from its look"),
        ],
        K::Menu => vec![(K::MenuButton, "grows out of the menu button")],
        K::Popover | K::Sheet => vec![
            (K::MenuButton, "starts from the menu button's look"),
            (K::Button, "opens from a button"),
        ],
        K::Button => vec![(K::ProminentButton, "same shape, filled")],
        K::ProminentButton => vec![(K::Button, "same shape, not filled")],
        _ => Vec::new(),
    }
}

pub fn look_get(l: &ControlLook, key: &str) -> f64 {
    (match key {
        "clarity" => l.clarity,
        "relief" => l.relief,
        "roundness" => l.roundness,
        _ => l.bounce,
    }) as f64
}

pub fn look_set(l: ControlLook, key: &str, v: f64) -> ControlLook {
    let v = v as f32;
    match key {
        "clarity" => l.clarity(v),
        "relief" => l.relief(v),
        "roundness" => l.roundness(v),
        _ => l.bounce(v),
    }
}

pub fn internal_get(i: &ControlInternals, key: &str) -> f64 {
    (match key {
        "intensity" => i.intensity,
        "highlight" => i.highlight,
        "magnification" => i.magnification,
        "blur" => i.blur,
        "grow" => i.grow,
        "base" => i.base,
        "response" => i.response,
        "amplitude" => i.amplitude,
        "wave_size" => i.wave_size,
        "speed" => i.speed,
        "refraction" => i.refraction,
        "dispersion" => i.dispersion,
        "opacity" => i.opacity,
        "radius" => i.radius,
        _ => i.damping,
    }) as f64
}

pub fn internal_set(mut i: ControlInternals, key: &str, v: f64) -> ControlInternals {
    let v = v as f32;
    match key {
        "intensity" => i.intensity = v,
        "highlight" => i.highlight = v,
        "magnification" => i.magnification = v,
        "blur" => i.blur = v,
        "grow" => i.grow = v,
        "base" => i.base = v,
        "response" => i.response = v,
        "amplitude" => i.amplitude = v,
        "wave_size" => i.wave_size = v,
        "speed" => i.speed = v,
        "refraction" => i.refraction = v,
        "dispersion" => i.dispersion = v,
        "opacity" => i.opacity = v,
        "radius" => i.radius = v,
        _ => i.damping = v,
    }
    i
}

fn look_json(l: &ControlLook) -> Value {
    let mut m = Map::new();
    for k in &LOOK_KNOBS {
        m.insert(
            k.key.into(),
            json!((look_get(l, k.key) * 1000.0).round() / 1000.0),
        );
    }
    Value::Object(m)
}

fn look_from(v: &Value, mut l: ControlLook) -> ControlLook {
    for k in &LOOK_KNOBS {
        if let Some(x) = v.get(k.key).and_then(Value::as_f64) {
            l = look_set(l, k.key, x);
        }
    }
    l
}

/// The tuning as JSON: only what differs from Veka's.
pub fn to_json(t: &ControlTuning) -> String {
    let mut controls = Map::new();
    for kind in ControlKind::ALL {
        let mut c = Map::new();
        if t.has_own_look(kind) {
            c.insert("look".into(), look_json(&t.look(kind)));
        }
        let i = t.internals(kind);
        if i != ControlInternals::default() {
            let mut m = Map::new();
            for k in &INTERNAL_KNOBS {
                m.insert(
                    k.key.into(),
                    json!((internal_get(&i, k.key) * 1000.0).round() / 1000.0),
                );
            }
            c.insert("internals".into(), Value::Object(m));
        }
        if !c.is_empty() {
            controls.insert(kind.name().into(), Value::Object(c));
        }
    }
    let mut all = look_json(&t.global());
    // Experimental, global: only when set.
    let g = t.global();
    if g.speed > 0.0 {
        all["speed"] = json!((g.speed as f64 * 1000.0).round() / 1000.0);
    }
    if g.like_material {
        all["likeMaterial"] = json!(true);
    }
    let v = json!({ "all": all, "controls": controls });
    serde_json::to_string_pretty(&v).unwrap_or_default()
}

/// A tuning from JSON.
pub fn from_json(text: &str) -> Result<ControlTuning, String> {
    let v: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    if !v.is_object() {
        return Err("not a JSON object".into());
    }
    let mut t = ControlTuning::new();
    if let Some(all) = v.get("all") {
        let mut l = look_from(all, ControlLook::default());
        if let Some(x) = all.get("speed").and_then(Value::as_f64) {
            l = l.speed(x as f32);
        }
        if let Some(b) = all.get("likeMaterial").and_then(Value::as_bool) {
            l = l.like_material(b);
        }
        t = t.all(l);
    }
    if let Some(Value::Object(controls)) = v.get("controls") {
        for (name, c) in controls {
            let Some(kind) = ControlKind::from_name(name) else {
                continue;
            };
            if let Some(l) = c.get("look") {
                t = t.set(kind, look_from(l, ControlLook::default()));
            }
            if let Some(i) = c.get("internals") {
                let mut x = ControlInternals::default();
                for k in &INTERNAL_KNOBS {
                    if let Some(n) = i.get(k.key).and_then(Value::as_f64) {
                        x = internal_set(x, k.key, n);
                    }
                }
                t = t.set_internals(kind, x);
            }
        }
    }
    Ok(t)
}

/// The name of a kind for people.
pub fn kind_label(kind: ControlKind) -> &'static str {
    match kind {
        ControlKind::Button => "Buttons",
        ControlKind::ProminentButton => "Prominent buttons",
        ControlKind::Toggle => "Toggles",
        ControlKind::Slider => "Sliders",
        ControlKind::Stepper => "Steppers",
        ControlKind::SegmentedPicker => "Segmented pickers and tabs",
        ControlKind::MenuButton => "Menu buttons",
        ControlKind::Menu => "Menus",
        ControlKind::Popover => "Popovers",
        ControlKind::Tooltip => "Tooltips",
        ControlKind::TextField => "Text fields",
        ControlKind::ScrollBar => "Scroll bars",
        ControlKind::Sheet => "Sheets",
        ControlKind::WindowButton => "Window buttons",
    }
}

fn leading(e: Element) -> Element {
    HStack![spacing: 0; e, Spacer()]
}

fn caption(t: &str) -> Element {
    leading(Text(t.to_string()).font(Font::Caption).foreground(Color::Gray))
}

/// One slider with its label and value.
fn row(
    label: &str,
    help: &str,
    value: f64,
    bind: Bind<f64>,
    range: std::ops::RangeInclusive<f64>,
) -> Element {
    VStack![alignment: Alignment::Leading, spacing: 2;
        HStack![
            Text(label.to_string()).font(Font::Footnote),
            Spacer(),
            Text(format!("{value:.2}")).font(Font::Footnote).foreground(Color::Gray),
        ],
        Slider(bind, range),
        leading(Text(help.to_string()).font(Font::Caption).foreground(Color::Gray)),
    ]
}

/// The inspector of a kind of control: its look (its own, or every control's), Veka's internals, and
/// copy / paste / reset.
pub fn inspector(
    kind: ControlKind,
    tuning: State<ControlTuning>,
    status: State<String>,
    open: std::rc::Rc<dyn Fn(usize)>,
) -> Element {
    let t = tuning.get();
    let own = t.has_own_look(kind);
    // The controls drawn with this tuning, and the kinds linked to it: a click opens them.
    let link = |name: &'static str, index: usize| {
        let open = open.clone();
        Text(name)
            .font(Font::Footnote)
            .foreground(Color::hex(0x0a84ff))
            .on_tap(move || open(index))
    };
    let first = |k: ControlKind| crate::lab::SPECIMENS.iter().position(|s| s.kind == k);
    let shared: Vec<Element> = crate::lab::SPECIMENS
        .iter()
        .enumerate()
        .filter(|(_, s)| s.kind == kind)
        .map(|(i, s)| link(s.name, i))
        .collect();
    let mut rows: Vec<Element> = vec![
        leading(Text(kind_label(kind)).font(Font::Headline)),
        caption("SAME TUNING"),
        leading(stack(Axis::Horizontal, Some(10.0), shared)),
    ];
    let related = related(kind);
    if !related.is_empty() {
        rows.push(caption("LINKED"));
        for (k, how) in related {
            if let Some(i) = first(k) {
                rows.push(leading(HStack![spacing: 6;
                    link(kind_label(k), i),
                    Text(how).font(Font::Caption).foreground(Color::Gray),
                ]));
            }
        }
    }
    rows.extend([
        HStack![spacing: 8;
            Button("Copy", move || {
                veka::ui::set_clipboard_text(&to_json(&tuning.get()));
                status.set("Copied to the clipboard.".into());
            }),
            Button("Paste", move || {
                let text = veka::ui::clipboard_text().unwrap_or_default();
                match from_json(&text) {
                    Ok(t) => {
                        tuning.set(t);
                        status.set("Loaded from the clipboard.".into());
                    }
                    Err(e) => status.set(format!("Not loaded: {e}")),
                }
            }),
            Button("Reset", move || {
                tuning.update(|t| *t = t.clone().clear(kind).set_internals(kind, ControlInternals::default()));
                status.set(format!("{}: back to Veka's values.", kind_label(kind)));
            }),
        ],
        HStack![spacing: 8;
            Button("Reset all", move || {
                tuning.set(ControlTuning::default());
                status.set("Every control: back to Veka's values.".into());
            }),
            Spacer(),
        ],
        leading(Text(status.get()).font(Font::Footnote).foreground(Color::Gray)),
        caption("LOOK (PUBLIC API: ControlLook)"),
        Toggle(
            "Only this kind of control",
            Bind::new(
                move || tuning.get().has_own_look(kind),
                move |on: bool| {
                    tuning.update(|t| {
                        *t = if on {
                            let l = t.global();
                            t.clone().set(kind, l)
                        } else {
                            t.clone().clear(kind)
                        }
                    })
                },
            ),
        ),
        leading(
            Text(if own {
                format!("Changes {} only.", kind_label(kind).to_lowercase())
            } else {
                "Changes every control.".to_string()
            })
            .font(Font::Caption)
            .foreground(Color::Gray),
        ),
    ]);
    let look = t.look(kind);
    for k in LOOK_KNOBS.iter().filter(|k| uses(kind, k.key)) {
        let key = k.key;
        let bind = Bind::new(
            move || look_get(&tuning.get().look(kind), key),
            move |v: f64| {
                tuning.update(|t| {
                    *t = if t.has_own_look(kind) {
                        let l = look_set(t.look(kind), key, v);
                        t.clone().set(kind, l)
                    } else {
                        let l = look_set(t.global(), key, v);
                        t.clone().all(l)
                    }
                })
            },
        );
        rows.push(row(k.label, k.help, look_get(&look, key), bind, k.min..=k.max));
    }
    // Experimental settings: global, they change every control.
    rows.push(caption("EXPERIMENTAL (EVERY CONTROL)"));
    let g = t.global();
    rows.push(row(
        "Speed",
        "Waves flowing in the controls: 0 still (Veka's), 1 the material's speed, up to 4.",
        g.speed as f64,
        Bind::new(
            move || tuning.get().global().speed as f64,
            move |v: f64| tuning.update(|t| *t = t.clone().all(t.global().speed(v as f32))),
        ),
        0.0..=4.0,
    ));
    rows.push(Toggle(
        "Like the material",
        Bind::new(
            move || tuning.get().global().like_material,
            move |on: bool| tuning.update(|t| *t = t.clone().all(t.global().like_material(on))),
        ),
    ));
    rows.push(leading(
        Text("Knobs and selections are matter at rest, with the material's relief and waves at the scale of the control.")
            .font(Font::Caption)
            .foreground(Color::Gray),
    ));
    rows.push(caption("INTERNALS (VEKA ONLY, × VEKA'S VALUE)"));
    let internals = t.internals(kind);
    for k in INTERNAL_KNOBS.iter().filter(|k| uses(kind, k.key)) {
        let key = k.key;
        let bind = Bind::new(
            move || internal_get(&tuning.get().internals(kind), key),
            move |v: f64| {
                tuning.update(|t| {
                    let i = internal_set(t.internals(kind), key, v);
                    *t = t.clone().set_internals(kind, i)
                })
            },
        );
        rows.push(row(
            k.label,
            k.help,
            internal_get(&internals, key),
            bind,
            0.0..=3.0,
        ));
    }
    ScrollView![stack(Axis::Vertical, Some(8.0), rows).padding(14)]
}

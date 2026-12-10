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
        help: "-1 tinted, 0 Veka, 1 clear",
    },
    LookKnob {
        key: "relief",
        label: "Relief",
        min: 0.0,
        max: 2.0,
        help: "0 flat, 1 Veka, 2 deep",
    },
    LookKnob {
        key: "roundness",
        label: "Roundness",
        min: 0.0,
        max: 1.0,
        help: "0 square, 1 Veka",
    },
    LookKnob {
        key: "bounce",
        label: "Bounce",
        min: 0.0,
        max: 2.0,
        help: "0 none, 1 Veka, 2 lively",
    },
];

/// The internals, as factors of Veka's values (1 is Veka's).
pub const INTERNAL_KNOBS: [(&str, &str); 8] = [
    ("intensity", "Matter relief"),
    ("highlight", "Highlights and rim"),
    ("magnification", "Lens"),
    ("blur", "Blur behind"),
    ("grow", "Swell on press"),
    ("base", "Base / veil opacity"),
    ("response", "Spring duration"),
    ("damping", "Spring damping"),
];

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
            for (k, _) in INTERNAL_KNOBS {
                m.insert(k.into(), json!((internal_get(&i, k) * 1000.0).round() / 1000.0));
            }
            c.insert("internals".into(), Value::Object(m));
        }
        if !c.is_empty() {
            controls.insert(kind.name().into(), Value::Object(c));
        }
    }
    let v = json!({ "all": look_json(&t.global()), "controls": controls });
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
        t = t.all(look_from(all, ControlLook::default()));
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
                for (k, _) in INTERNAL_KNOBS {
                    if let Some(n) = i.get(k).and_then(Value::as_f64) {
                        x = internal_set(x, k, n);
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
pub fn inspector(kind: ControlKind, tuning: State<ControlTuning>, status: State<String>) -> Element {
    let t = tuning.get();
    let own = t.has_own_look(kind);
    let mut rows: Vec<Element> = vec![
        leading(Text(kind_label(kind)).font(Font::Headline)),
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
    ];
    let look = t.look(kind);
    for k in &LOOK_KNOBS {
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
    rows.push(caption("INTERNALS (VEKA ONLY, × VEKA'S VALUE)"));
    let internals = t.internals(kind);
    for (key, label) in INTERNAL_KNOBS {
        if (key == "response" || key == "damping") && !kind.morphs() {
            continue;
        }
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
            label,
            "1 is Veka's",
            internal_get(&internals, key),
            bind,
            0.0..=3.0,
        ));
    }
    ScrollView![stack(Axis::Vertical, Some(8.0), rows).padding(14)]
}

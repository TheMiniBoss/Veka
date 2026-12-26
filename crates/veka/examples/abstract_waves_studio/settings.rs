//! The settings of the Abstract Waves Studio and their JSON, in the Flow studio's format:
//! `{ "material": { … }, "spectrum": { "colors": [3 × "#rrggbb"], "activation": … }, "render": { … },
//! "preview": { "theme": … } }`. Missing keys keep their defaults; unknown keys are ignored.

use serde_json::{Map, Value, json};
use veka::prelude::*;
use veka::ui::WavesTuning;
use veka::ui::views::{AbstractWaves, Chroma};

/// One number of the `material` object: its JSON key, its range in the studio, its default (Veka's) and
/// its Flow 6.0 prototype value.
pub struct Knob {
    pub key: &'static str,
    pub group: &'static str,
    pub min: f64,
    pub max: f64,
    pub default: f64,
    pub v6: f64,
}

const fn knob(group: &'static str, key: &'static str, min: f64, max: f64, default: f64, v6: f64) -> Knob {
    Knob {
        key,
        group,
        min,
        max,
        default,
        v6,
    }
}

/// Every number of `material`, in the studio's order: Veka's default, then the prototype's value.
pub const KNOBS: &[Knob] = &[
    knob("Waves", "amplitude", 0.0, 200.0, 200.0, 65.0),
    knob("Waves", "frequency", 0.25, 3.0, 0.953, 1.0),
    knob("Waves", "waveSpeed", 0.0, 4.0, 1.571, 1.0),
    knob("Waves", "bend", 0.0, 3.0, 1.08, 1.0),
    knob("Waves", "foldHeight", 0.0, 6.0, 2.423, 1.45),
    knob("Waves", "fiberHeight", 0.0, 1.0, 0.173, 0.12),
    knob("Waves", "fiberFrequency", 0.0, 10.0, 2.335, 3.5),
    knob("Optics", "refraction", 0.0, 120.0, 26.703, 26.0),
    knob("Optics", "dispersion", 0.0, 8.0, 8.0, 1.9),
    knob("Optics", "lens", 0.0, 4.0, 4.0, 1.0),
    knob("Optics", "clarity", 0.0, 1.0, 0.0, 0.0),
    knob("Edge", "bezelHeight", 0.0, 16.0, 16.0, 4.8),
    knob("Edge", "bezelWidth", 0.5, 20.0, 0.5, 5.8),
    knob("Edge", "edgeRefraction", 0.0, 24.0, 9.0, 0.0),
    knob("Edge", "edgeWidth", 1.0, 30.0, 11.0, 11.0),
    knob("Edge", "rim", 0.0, 3.0, 0.799, 1.0),
    knob("Light", "foldLight", 0.0, 2.0, 1.0, 0.0),
    knob("Light", "edgeLight", 0.0, 2.0, 1.0, 0.0),
    knob("Light", "specular", 0.0, 3.0, 0.387, 1.0),
    knob("Light", "shininess", 1.0, 120.0, 58.865, 29.0),
    knob("Light", "reflection", 0.0, 2.0, 2.0, 1.0),
    knob("Light", "reflectionOffset", 0.0, 80.0, 17.802, 29.0),
    knob("Light", "shadow", 0.0, 1.0, 0.0, 0.13),
    knob("Paint", "tint", 0.0, 5.0, 1.442, 1.0),
    knob("Paint", "veil", 0.0, 0.6, 0.094, 0.10),
    knob("Interaction", "pressure", 0.0, 4.0, 0.714, 1.0),
    knob("Interaction", "pulse", 0.0, 4.0, 1.571, 1.0),
    knob("Interaction", "pulseSpeed", 20.0, 500.0, 190.11, 175.0),
    knob("Interaction", "pulseWidth", 2.0, 120.0, 39.929, 36.0),
    knob("Interaction", "pulseDecay", 0.1, 10.0, 10.0, 1.95),
    knob("Shape", "fusion", 0.0, 60.0, 9.725, 18.0),
    knob("Shape", "stiffness", 10.0, 600.0, 364.973, 170.0),
    knob("Shape", "damping", 1.0, 60.0, 28.393, 21.0),
];

/// The activations of the spectrum, as in the JSON.
pub const ACTIVATIONS: [&str; 3] = ["always", "focus", "monochrome"];
/// The preview backgrounds.
pub const THEMES: [&str; 3] = ["color", "dark", "light"];
/// The prototype's palette.
pub const ORIGINAL: [&str; 3] = ["#ff3276", "#b34bdd", "#526dff"];
/// The gradient of the Veka logo, as on the website: the default.
pub const VEKA: [&str; 3] = ["#0a78ff", "#12b4ff", "#00f0d0"];

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// The numbers of `material`, in the order of [`KNOBS`].
    pub values: Vec<f64>,
    pub colors: [String; 3],
    pub activation: String,
    pub motion: bool,
    pub multilayer: bool,
    pub high_quality: bool,
    pub theme: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            values: KNOBS.iter().map(|k| k.default).collect(),
            colors: VEKA.map(String::from),
            activation: "always".into(),
            motion: true,
            multilayer: true,
            high_quality: true,
            theme: "dark".into(),
        }
    }
}

impl Settings {
    /// The Flow 6.0 prototype: its numbers and its palette.
    pub fn v6() -> Self {
        Self {
            values: KNOBS.iter().map(|k| k.v6).collect(),
            colors: ORIGINAL.map(String::from),
            ..Self::default()
        }
    }
}

/// `#rrggbb` (or `rrggbb`) to a color.
pub fn parse_hex(s: &str) -> Option<Color> {
    let h = s.trim().trim_start_matches('#');
    if h.len() != 6 {
        return None;
    }
    u32::from_str_radix(h, 16).ok().map(Color::hex)
}

impl Settings {
    pub fn get(&self, key: &str) -> f64 {
        KNOBS
            .iter()
            .position(|k| k.key == key)
            .map_or(0.0, |i| self.values[i])
    }

    /// The JSON of these settings (keys sorted, as the Flow studio writes them).
    pub fn to_json(&self) -> String {
        let mut material = Map::new();
        let mut keys: Vec<(&str, f64)> = KNOBS
            .iter()
            .map(|k| k.key)
            .zip(self.values.iter().copied())
            .collect();
        keys.sort_by(|a, b| a.0.cmp(b.0));
        for (k, v) in keys {
            // Rounded like a slider shows it.
            let v = (v * 1000.0).round() / 1000.0;
            let v = if v.fract() == 0.0 && v.abs() < 1e9 {
                json!(v as i64)
            } else {
                json!(v)
            };
            material.insert(k.into(), v);
        }
        let v = json!({
            "material": Value::Object(material),
            "spectrum": { "colors": self.colors, "activation": self.activation },
            "render": {
                "motion": self.motion,
                "multilayerRefraction": self.multilayer,
                "quality": if self.high_quality { "high" } else { "low" },
            },
            "preview": { "theme": self.theme },
        });
        serde_json::to_string_pretty(&v).unwrap_or_default()
    }

    /// Reads a JSON over these settings: every key found replaces its value.
    pub fn apply_json(&mut self, text: &str) -> Result<(), String> {
        let v: Value = serde_json::from_str(text).map_err(|e| format!("not JSON: {e}"))?;
        let Some(root) = v.as_object() else {
            return Err("a JSON object was expected".into());
        };
        if let Some(m) = root.get("material").and_then(Value::as_object) {
            for (i, k) in KNOBS.iter().enumerate() {
                if let Some(x) = m.get(k.key).and_then(Value::as_f64) {
                    self.values[i] = x;
                }
            }
        }
        if let Some(s) = root.get("spectrum").and_then(Value::as_object) {
            if let Some(c) = s.get("colors").and_then(Value::as_array) {
                for (i, c) in c.iter().take(3).enumerate() {
                    let c = c.as_str().unwrap_or("");
                    if parse_hex(c).is_none() {
                        return Err(format!("`{c}` is not a #rrggbb color"));
                    }
                    self.colors[i] = c.to_lowercase();
                }
            }
            if let Some(a) = s.get("activation").and_then(Value::as_str) {
                if !ACTIVATIONS.contains(&a) {
                    return Err(format!("unknown activation `{a}` (always, focus, monochrome)"));
                }
                self.activation = a.into();
            }
        }
        if let Some(r) = root.get("render").and_then(Value::as_object) {
            if let Some(b) = r.get("motion").and_then(Value::as_bool) {
                self.motion = b;
            }
            if let Some(b) = r.get("multilayerRefraction").and_then(Value::as_bool) {
                self.multilayer = b;
            }
            if let Some(q) = r.get("quality").and_then(Value::as_str) {
                self.high_quality = q != "low";
            }
        }
        if let Some(t) = root
            .get("preview")
            .and_then(|p| p.get("theme"))
            .and_then(Value::as_str)
            && THEMES.contains(&t)
        {
            self.theme = t.into();
        }
        Ok(())
    }

    /// The finer constants for the renderer.
    pub fn tuning(&self) -> WavesTuning {
        let g = |k| self.get(k) as f32;
        WavesTuning {
            frequency: g("frequency"),
            bend: g("bend"),
            fold_height: g("foldHeight"),
            fiber_height: g("fiberHeight"),
            fiber_frequency: g("fiberFrequency"),
            bezel_height: g("bezelHeight"),
            bezel_width: g("bezelWidth"),
            pressure: g("pressure"),
            pulse: g("pulse"),
            pulse_speed: g("pulseSpeed"),
            pulse_width: g("pulseWidth"),
            pulse_decay: g("pulseDecay"),
            reflection: g("reflection"),
            reflection_offset: g("reflectionOffset"),
            shininess: g("shininess"),
            specular: g("specular"),
            rim: g("rim"),
            shadow: g("shadow"),
            tint: g("tint"),
            veil: g("veil"),
            clarity: g("clarity"),
            lens: g("lens"),
            edge_refraction: g("edgeRefraction"),
            edge_width: g("edgeWidth"),
            fold_light: g("foldLight"),
            edge_light: g("edgeLight"),
        }
    }

    /// The material of a surface with these settings, at the given relief.
    pub fn waves(&self, intensity: f32) -> AbstractWaves {
        let colors = self.colors.clone().map(|c| parse_hex(&c).unwrap_or(Color::Gray));
        AbstractWaves::default()
            .amplitude(self.get("amplitude") as f32 / 100.0)
            .speed(if self.motion {
                self.get("waveSpeed") as f32
            } else {
                0.0
            })
            .intensity(intensity)
            .refraction(self.get("refraction") as f32)
            .dispersion(self.get("dispersion") as f32)
            .spectrum(LinearGradient::new(colors))
            .chroma(match self.activation.as_str() {
                "focus" => Chroma::Focus,
                "monochrome" => Chroma::Monochrome,
                _ => Chroma::Always,
            })
            .tuning(self.tuning())
    }

    /// The spring of the geometry (the panel opening, the thumb swelling).
    pub fn spring(&self) -> Animation {
        Animation::interpolating_spring(1.0, self.get("stiffness") as f32, self.get("damping") as f32)
    }
}

//! The icon's file, `.vkicon` (TOML).

use std::path::Path;

use serde::{Deserialize, Serialize};
use veka::foundation::Color;

/// A color written `#RRGGBB`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Rgb(pub [u8; 3]);

impl Rgb {
    pub const WHITE: Rgb = Rgb([255, 255, 255]);

    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Rgb([r, g, b])
    }

    pub fn color(self) -> Color {
        let [r, g, b] = self.0.map(|v| f32::from(v) / 255.0);
        Color::rgb(r, g, b)
    }

    pub fn from_color(c: Color) -> Self {
        Rgb([c.r, c.g, c.b].map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8))
    }
}

impl TryFrom<String> for Rgb {
    type Error = String;

    fn try_from(s: String) -> Result<Self, String> {
        let hex = s.strip_prefix('#').unwrap_or_default();
        let value = u32::from_str_radix(hex, 16).ok().filter(|_| hex.len() == 6);
        match value {
            Some(v) => Ok(Rgb([(v >> 16) as u8, (v >> 8) as u8, v as u8])),
            None => Err(format!("`{s}` is not a color written `#RRGGBB`")),
        }
    }
}

impl From<Rgb> for String {
    fn from(c: Rgb) -> String {
        let [r, g, b] = c.0;
        format!("#{r:02X}{g:02X}{b:02X}")
    }
}

/// The colors of the waves: one of Veka's palettes, or one color of your own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WavesColors {
    #[default]
    Veka,
    Original,
    Amethyst,
    Ocean,
    Aurora,
    Sunset,
    Silver,
    Custom,
}

/// How the Abstract Waves of a background or a layer look.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WavesStyle {
    pub colors: WavesColors,
    /// The color of [`WavesColors::Custom`].
    pub color: Rgb,
    /// The size of the waves, their height and their highlights: 1 is Veka's.
    pub size: f32,
    pub relief: f32,
    pub highlights: f32,
    /// Which moment of the moving matter is kept, 0 to 1.
    pub variation: f32,
}

impl Default for WavesStyle {
    fn default() -> Self {
        WavesStyle {
            colors: WavesColors::Veka,
            color: Rgb::new(0xB3, 0x4B, 0xDD),
            size: 1.0,
            relief: 1.0,
            highlights: 1.0,
            variation: 0.0,
        }
    }
}

impl WavesStyle {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Brings the numbers back into the ranges the editor offers.
    fn clamp(&mut self) {
        self.size = within(self.size, 0.4, 2.5, 1.0);
        self.relief = within(self.relief, 0.0, 2.0, 1.0);
        self.highlights = within(self.highlights, 0.0, 2.0, 1.0);
        self.variation = within(self.variation, 0.0, 1.0, 0.0);
    }
}

/// `v` brought into `low..=high`; `or` when it is no number.
fn within(v: f32, low: f32, high: f32, or: f32) -> f32 {
    if v.is_finite() { v.clamp(low, high) } else { or }
}

/// What fills the icon behind its layers: a gradient between two colors along an angle, with Abstract Waves over it
/// or not.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Background {
    pub top: Rgb,
    pub bottom: Rgb,
    /// Where the gradient goes, in degrees clockwise: 180 from the top to the bottom, 90 to the right.
    #[serde(skip_serializing_if = "is_down")]
    pub angle: f32,
    /// Abstract Waves over the colors, still.
    pub waves: bool,
    #[serde(skip_serializing_if = "WavesStyle::is_default")]
    pub waves_style: WavesStyle,
}

impl Default for Background {
    fn default() -> Self {
        Background {
            top: Rgb::new(0x5A, 0xC8, 0xFA),
            bottom: Rgb::new(0x00, 0x7A, 0xFF),
            angle: DOWN,
            waves: false,
            waves_style: WavesStyle::default(),
        }
    }
}

/// The angle of a gradient from the top to the bottom.
const DOWN: f32 = 180.0;

fn is_down(angle: &f32) -> bool {
    *angle == DOWN
}

fn is_zero(v: &f32) -> bool {
    *v == 0.0
}

impl Background {
    /// How far along the gradient the point (`x`, `y`) of the icon is, both from 0 to 1: 0 is all `top`, 1 all
    /// `bottom`, at the corners the angle points from and to.
    pub fn along(&self, x: f32, y: f32) -> f32 {
        let (dx, dy) = self.direction();
        (0.5 + (x - 0.5) * dx + (y - 0.5) * dy).clamp(0.0, 1.0)
    }

    /// The two ends of the gradient, in the unit square.
    pub fn ends(&self) -> [[f32; 2]; 2] {
        let (dx, dy) = self.direction();
        let n = dx * dx + dy * dy;
        let half = [dx / n * 0.5, dy / n * 0.5];
        [[0.5 - half[0], 0.5 - half[1]], [0.5 + half[0], 0.5 + half[1]]]
    }

    fn direction(&self) -> (f32, f32) {
        if is_down(&self.angle) {
            return (0.0, 1.0);
        }
        let (x, up) = self.angle.to_radians().sin_cos();
        let extent = x.abs() + up.abs();
        (x / extent, -up / extent)
    }
}

/// Where a layer's picture comes from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Symbol,
    Svg,
    Image,
}

/// One picture on the background.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layer {
    pub kind: Kind,
    /// A symbol's name, or a file of the icon's assets folder.
    pub source: String,
    /// The offset from the center, as a fraction of the icon.
    pub x: f32,
    pub y: f32,
    /// The side of its box, as a fraction of the icon.
    pub size: f32,
    /// How far it is turned, in degrees clockwise.
    #[serde(skip_serializing_if = "is_zero")]
    pub rotation: f32,
    /// Its one color (symbols and SVG); `None`: its own colors.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<Rgb>,
    /// The stroke weight of a symbol, 100 to 900.
    pub weight: u16,
    pub opacity: f32,
    /// The Liquid Glass look (symbols and SVG).
    pub glass: bool,
    /// Made of Abstract Waves (symbols and SVG).
    pub waves: bool,
    /// The strength of its shadow, 0 (none) to 1.
    pub shadow: f32,
    pub hidden: bool,
    #[serde(skip_serializing_if = "WavesStyle::is_default")]
    pub waves_style: WavesStyle,
}

impl Default for Layer {
    fn default() -> Self {
        Layer {
            kind: Kind::Symbol,
            source: String::new(),
            x: 0.0,
            y: 0.0,
            size: 0.6,
            rotation: 0.0,
            color: None,
            weight: 400,
            opacity: 1.0,
            glass: true,
            waves: false,
            shadow: 0.35,
            hidden: false,
            waves_style: WavesStyle::default(),
        }
    }
}

impl Layer {
    /// A white glass symbol.
    pub fn symbol(name: &str) -> Self {
        Layer {
            source: name.into(),
            color: Some(Rgb::WHITE),
            ..Layer::default()
        }
    }

    /// An SVG file of the assets, in its own colors.
    pub fn svg(file: &str) -> Self {
        Layer {
            kind: Kind::Svg,
            source: file.into(),
            ..Layer::default()
        }
    }

    /// A PNG or JPEG file of the assets, shown as it is.
    pub fn image(file: &str) -> Self {
        Layer {
            kind: Kind::Image,
            source: file.into(),
            glass: false,
            ..Layer::default()
        }
    }

    /// Brings the numbers back into the ranges the editor offers.
    fn clamp(&mut self) {
        self.waves_style.clamp();
        self.x = within(self.x, -1.0, 1.0, 0.0);
        self.y = within(self.y, -1.0, 1.0, 0.0);
        self.size = within(self.size, 0.05, 1.5, 0.6);
        self.rotation = within(self.rotation, -360.0, 360.0, 0.0);
        self.opacity = within(self.opacity, 0.0, 1.0, 1.0);
        self.shadow = within(self.shadow, 0.0, 1.0, 0.35);
        self.weight = self.weight.clamp(100, 900);
    }
}

/// An icon: its background and its layers, from the bottom to the top.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Icon {
    pub background: Background,
    pub layers: Vec<Layer>,
}

impl Icon {
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut icon: Icon = toml::from_str(text).map_err(|e| e.to_string())?;
        icon.layers.iter_mut().for_each(Layer::clamp);
        icon.background.angle = within(icon.background.angle, -360.0, 360.0, DOWN);
        icon.background.waves_style.clamp();
        Ok(icon)
    }

    pub fn to_toml(&self) -> String {
        toml::to_string(self).expect("an icon is plain data")
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::parse(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        std::fs::write(path, self.to_toml()).map_err(|e| format!("{}: {e}", path.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn abstract_waves_are_kept_and_older_files_have_none() {
        let mut icon = Icon {
            layers: vec![Layer {
                glass: false,
                waves: true,
                ..Layer::symbol("star.fill")
            }],
            ..Icon::default()
        };
        icon.background.waves = true;
        assert_eq!(Icon::parse(&icon.to_toml()).unwrap(), icon);
        let older = Icon::parse("[background]\ntop = \"#000000\"\n[[layers]]\nsource = \"star\"\n").unwrap();
        assert!(!older.background.waves && !older.layers[0].waves);
    }

    #[test]
    fn the_look_of_the_waves_is_kept_and_written_only_when_chosen() {
        let mut icon = Icon {
            layers: vec![Layer {
                waves: true,
                ..Layer::symbol("star.fill")
            }],
            ..Icon::default()
        };
        icon.background.waves = true;
        assert!(!icon.to_toml().contains("waves_style"), "{}", icon.to_toml());
        icon.background.waves_style = WavesStyle {
            colors: WavesColors::Custom,
            color: Rgb::new(1, 2, 3),
            size: 1.5,
            relief: 0.5,
            highlights: 2.0,
            variation: 0.25,
        };
        icon.layers[0].waves_style.colors = WavesColors::Sunset;
        assert_eq!(Icon::parse(&icon.to_toml()).unwrap(), icon);
        let wild = Icon::parse(
            "[background.waves_style]\nsize = 90.0\nrelief = -1.0\nhighlights = 7.0\nvariation = 4.0\n",
        )
        .unwrap();
        let s = wild.background.waves_style;
        assert_eq!(
            (s.size, s.relief, s.highlights, s.variation),
            (2.5, 0.0, 2.0, 1.0)
        );
    }

    #[test]
    fn a_saved_icon_reads_back_the_same() {
        let icon = Icon {
            background: Background {
                top: Rgb::new(10, 20, 30),
                bottom: Rgb::new(200, 100, 50),
                ..Background::default()
            },
            layers: vec![
                Layer::symbol("star.fill"),
                Layer {
                    color: None,
                    glass: false,
                    x: -0.1,
                    ..Layer::svg("logo.svg")
                },
            ],
        };
        assert_eq!(Icon::parse(&icon.to_toml()).unwrap(), icon);
    }

    #[test]
    fn missing_settings_take_their_defaults() {
        let icon = Icon::parse("[[layers]]\nkind = \"symbol\"\nsource = \"bolt\"\n").unwrap();
        assert_eq!(icon.background, Background::default());
        let l = &icon.layers[0];
        assert_eq!((l.size, l.weight, l.opacity, l.hidden), (0.6, 400, 1.0, false));
        assert!(l.glass);
    }

    #[test]
    fn a_wrong_color_is_an_error_that_says_where() {
        let e = Icon::parse("[background]\ntop = \"blue\"\n").unwrap_err();
        assert!(e.contains("#RRGGBB"), "{e}");
    }

    #[test]
    fn numbers_out_of_range_are_brought_back() {
        let icon = Icon::parse(
            "[[layers]]\nkind = \"symbol\"\nsource = \"a\"\nsize = 40.0\nopacity = -3.0\nx = 9.0\nweight = 5\n",
        )
        .unwrap();
        let l = &icon.layers[0];
        assert_eq!((l.size, l.opacity, l.x, l.weight), (1.5, 0.0, 1.0, 100));
    }
}

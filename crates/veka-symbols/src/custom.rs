//! Custom symbols: the `.vkglyph` format, reading a folder of them, and importing an SVG.
//!
//! A `.vkglyph` file is a small text file in the spirit of `.vk`:
//!
//! ```text
//! glyph "my.logo" {
//!     keywords "logo", "brand"
//!     category "brand"
//!
//!     layer "ring" {
//!         style .stroke
//!         role .secondary
//!         path "M12 3a9 9 0 1 0 0 18a9 9 0 1 0 0-18"
//!     }
//!     layer "bolt" {
//!         style .fill
//!         color #FFCC00
//!         variable 0
//!         pivot 12, 12
//!         path "M13 2 L4 14 H11 L10 22 L20 10 H13 Z"
//!     }
//! }
//! ```
//!
//! Paths are SVG path data on the grid of 24 by 24 units. A file may hold several glyphs.

use std::fmt::Write as _;
use std::path::Path as FsPath;
use std::sync::Arc;

use veka_foundation::{Color, Point};
use veka_graphics::{Path, PathEl};

use crate::{Glyph, Layer, LayerStyle, Role, default_roles, map_path};

/// The extension of the files of custom symbols.
pub const EXTENSION: &str = "vkglyph";

/// A custom symbol: its glyph, and what the library shows of it.
#[derive(Clone, Debug, PartialEq)]
pub struct CustomSymbol {
    pub name: String,
    /// Words a search finds it by.
    pub keywords: Vec<String>,
    /// Its category in the library (`""`: none).
    pub category: String,
    /// The names of its layers, one for each layer of `glyph`.
    pub layer_names: Vec<String>,
    pub glyph: Glyph,
}

/// What a `.vkglyph` file changes in a layer of a built-in symbol: each `Some` replaces the symbol's own.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LayerSettings {
    pub role: Option<Role>,
    /// `Some(None)`: no color of its own.
    pub color: Option<Option<Color>>,
    pub variable: Option<Option<u8>>,
    pub pivot: Option<Option<Point>>,
    pub group: Option<Option<u8>>,
    pub knockout: Option<bool>,
}

impl LayerSettings {
    /// The layer with these settings.
    pub fn apply(&self, l: &mut Layer) {
        if let Some(v) = self.role {
            l.role = v;
        }
        if let Some(v) = self.color {
            l.color = v;
        }
        if let Some(v) = self.variable {
            l.variable = v;
        }
        if let Some(v) = self.pivot {
            l.pivot = v;
        }
        if let Some(v) = self.group {
            l.group = v;
        }
        if let Some(v) = self.knockout {
            l.knockout = v;
        }
    }

    /// The settings that make `from` into `to` (only what differs).
    pub fn between(from: &Layer, to: &Layer) -> LayerSettings {
        LayerSettings {
            role: (from.role != to.role).then_some(to.role),
            color: (from.color != to.color).then_some(to.color),
            variable: (from.variable != to.variable).then_some(to.variable),
            pivot: (from.pivot != to.pivot).then_some(to.pivot),
            group: (from.group != to.group).then_some(to.group),
            knockout: (from.knockout != to.knockout).then_some(to.knockout),
        }
    }

    pub fn is_empty(&self) -> bool {
        *self == LayerSettings::default()
    }
}

/// The animation settings of a built-in symbol: its layers by their place (0 first). `bell.fill` sets
/// the filled drawing, `bell` the outlined one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SymbolSettings {
    pub name: String,
    pub layers: Vec<(usize, LayerSettings)>,
}

/// What a `.vkglyph` file holds: custom symbols, and settings of built-in ones.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GlyphFile {
    pub symbols: Vec<CustomSymbol>,
    pub settings: Vec<SymbolSettings>,
}

/// What is wrong in a `.vkglyph` file, and where (line from 1).
#[derive(Clone, Debug, PartialEq)]
pub struct GlyphError {
    pub line: usize,
    pub message: String,
}

impl std::fmt::Display for GlyphError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for GlyphError {}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Word(String),
    /// `.stroke`
    Dot(String),
    Str(String),
    Num(f32),
    /// `#FFCC00`
    Hex(String),
    Open,
    Close,
    Comma,
}

fn tokens(src: &str) -> Result<Vec<(Tok, usize)>, GlyphError> {
    let mut out = Vec::new();
    let b = src.as_bytes();
    let (mut i, mut line) = (0, 1);
    let fail = |line, message: String| Err(GlyphError { line, message });
    while i < b.len() {
        let c = b[i];
        match c {
            b'\n' => {
                line += 1;
                i += 1;
            }
            b' ' | b'\t' | b'\r' | b';' => i += 1,
            b'/' if b.get(i + 1) == Some(&b'/') => {
                while i < b.len() && b[i] != b'\n' {
                    i += 1;
                }
            }
            b'{' => {
                out.push((Tok::Open, line));
                i += 1;
            }
            b'}' => {
                out.push((Tok::Close, line));
                i += 1;
            }
            b',' => {
                out.push((Tok::Comma, line));
                i += 1;
            }
            b'"' => {
                let start = i + 1;
                i = start;
                let mut s = String::new();
                while i < b.len() && b[i] != b'"' {
                    if b[i] == b'\\' && i + 1 < b.len() {
                        i += 1;
                    }
                    if b[i] == b'\n' {
                        line += 1;
                    }
                    let ch = src[i..].chars().next().unwrap_or(' ');
                    s.push(ch);
                    i += ch.len_utf8();
                }
                if i >= b.len() {
                    return fail(line, "a text without its closing `\"`".into());
                }
                i += 1;
                out.push((Tok::Str(s), line));
            }
            b'#' => {
                let start = i + 1;
                i = start;
                while i < b.len() && b[i].is_ascii_hexdigit() {
                    i += 1;
                }
                out.push((Tok::Hex(src[start..i].to_string()), line));
            }
            b'.' if b.get(i + 1).is_some_and(|c| c.is_ascii_alphabetic()) => {
                let start = i + 1;
                i = start;
                while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                    i += 1;
                }
                out.push((Tok::Dot(src[start..i].to_string()), line));
            }
            c if c.is_ascii_digit() || c == b'-' || c == b'.' => {
                let start = i;
                i += 1;
                while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'.') {
                    i += 1;
                }
                match src[start..i].parse() {
                    Ok(n) => out.push((Tok::Num(n), line)),
                    Err(_) => return fail(line, format!("`{}` is not a number", &src[start..i])),
                }
            }
            c if c.is_ascii_alphabetic() || c == b'_' => {
                let start = i;
                while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                    i += 1;
                }
                out.push((Tok::Word(src[start..i].to_string()), line));
            }
            _ => {
                let ch = src[i..].chars().next().unwrap_or('?');
                return fail(line, format!("unexpected `{ch}`"));
            }
        }
    }
    Ok(out)
}

struct Reader {
    toks: Vec<(Tok, usize)>,
    i: usize,
}

impl Reader {
    fn line(&self) -> usize {
        self.toks.get(self.i).or(self.toks.last()).map_or(1, |t| t.1)
    }

    fn err<T>(&self, message: impl Into<String>) -> Result<T, GlyphError> {
        Err(GlyphError {
            line: self.line(),
            message: message.into(),
        })
    }

    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.i).map(|t| &t.0)
    }

    fn next(&mut self) -> Option<Tok> {
        let t = self.toks.get(self.i).map(|t| t.0.clone());
        self.i += 1;
        t
    }

    fn expect(&mut self, tok: Tok, what: &str) -> Result<(), GlyphError> {
        if self.peek() == Some(&tok) {
            self.i += 1;
            Ok(())
        } else {
            self.err(format!("{what} expected"))
        }
    }

    fn string(&mut self, what: &str) -> Result<String, GlyphError> {
        match self.next() {
            Some(Tok::Str(s)) => Ok(s),
            _ => {
                self.i -= 1;
                self.err(format!("{what}: a text in quotes expected"))
            }
        }
    }

    fn number(&mut self, what: &str) -> Result<f32, GlyphError> {
        match self.next() {
            Some(Tok::Num(n)) => Ok(n),
            _ => {
                self.i -= 1;
                self.err(format!("{what}: a number expected"))
            }
        }
    }

    fn dot(&mut self, what: &str, names: &[&str]) -> Result<String, GlyphError> {
        match self.next() {
            Some(Tok::Dot(s)) if names.contains(&s.as_str()) => Ok(s),
            _ => {
                self.i -= 1;
                self.err(format!(
                    "{what}: one of {} expected",
                    names
                        .iter()
                        .map(|n| format!(".{n}"))
                        .collect::<Vec<_>>()
                        .join(", ")
                ))
            }
        }
    }

    fn comma(&mut self) -> bool {
        if self.peek() == Some(&Tok::Comma) {
            self.i += 1;
            true
        } else {
            false
        }
    }
}

pub(crate) fn hex_color(hex: &str) -> Option<Color> {
    let v = u32::from_str_radix(hex, 16).ok()?;
    match hex.len() {
        6 => Some(Color::hex(v)),
        8 => Some(Color::hex(v >> 8).with_alpha((v & 0xFF) as f32 / 255.0)),
        _ => None,
    }
}

/// Reads the glyphs of a `.vkglyph` file (its settings of built-in symbols are left out: see
/// [`parse_glyph_file`]).
pub fn parse_vkglyph(src: &str) -> Result<Vec<CustomSymbol>, GlyphError> {
    parse_glyph_file(src).map(|f| f.symbols)
}

/// Reads a `.vkglyph` file: its glyphs, and its `settings "bell" { layer 1 { pivot 12, 4 } }` of built-in
/// symbols.
pub fn parse_glyph_file(src: &str) -> Result<GlyphFile, GlyphError> {
    let mut r = Reader {
        toks: tokens(src)?,
        i: 0,
    };
    let mut out = GlyphFile::default();
    while r.peek().is_some() {
        match r.next() {
            Some(Tok::Word(w)) if w == "glyph" => {}
            Some(Tok::Word(w)) if w == "settings" => {
                out.settings.push(settings(&mut r)?);
                continue;
            }
            _ => {
                r.i -= 1;
                return r.err("`glyph \"name\" { … }` or `settings \"name\" { … }` expected");
            }
        }
        let name = r.string("the glyph's name")?;
        if name.is_empty() || name.contains(char::is_whitespace) {
            return r.err(format!("`{name}` cannot be a symbol's name"));
        }
        r.expect(Tok::Open, "`{`")?;
        let mut symbol = CustomSymbol {
            name,
            keywords: Vec::new(),
            category: String::new(),
            layer_names: Vec::new(),
            glyph: Glyph { layers: Vec::new() },
        };
        loop {
            match r.next() {
                Some(Tok::Close) => break,
                Some(Tok::Word(w)) => match w.as_str() {
                    "keywords" => loop {
                        symbol.keywords.push(r.string("keywords")?);
                        if !r.comma() {
                            break;
                        }
                    },
                    "category" => symbol.category = r.string("category")?,
                    "layer" => {
                        let name = match r.peek() {
                            Some(Tok::Str(_)) => r.string("the layer's name")?,
                            _ => format!("Layer {}", symbol.glyph.layers.len() + 1),
                        };
                        let layer = layer(&mut r)?;
                        symbol.layer_names.push(name);
                        symbol.glyph.layers.push(layer);
                    }
                    other => return r.err(format!("`{other}`: keywords, category or layer expected")),
                },
                None => return r.err("`}` expected at the end of the glyph"),
                _ => {
                    r.i -= 1;
                    return r.err("keywords, category or layer expected");
                }
            }
        }
        if symbol.glyph.layers.is_empty() {
            return r.err(format!("`{}` has no layer", symbol.name));
        }
        out.symbols.push(symbol);
    }
    Ok(out)
}

fn settings(r: &mut Reader) -> Result<SymbolSettings, GlyphError> {
    let name = r.string("the symbol's name")?;
    r.expect(Tok::Open, "`{`")?;
    let mut out = SymbolSettings {
        name,
        layers: Vec::new(),
    };
    loop {
        match r.next() {
            Some(Tok::Close) => break,
            Some(Tok::Word(w)) if w == "layer" => {
                let n = r.number("layer: its place (0 first)")?;
                if n < 0.0 || n.fract() != 0.0 {
                    return r.err("layer: its place, a whole number from 0");
                }
                let (l, set) = layer_fields(r, true)?;
                let has = |k: &str| set.contains(&k);
                out.layers.push((
                    n as usize,
                    LayerSettings {
                        role: has("role").then_some(l.role),
                        color: has("color").then_some(l.color),
                        variable: has("variable").then_some(l.variable),
                        pivot: has("pivot").then_some(l.pivot),
                        group: has("group").then_some(l.group),
                        knockout: has("knockout").then_some(l.knockout),
                    },
                ));
            }
            None => return r.err("`}` expected at the end of the settings"),
            _ => {
                r.i -= 1;
                return r.err("`layer N { … }` expected");
            }
        }
    }
    Ok(out)
}

fn layer(r: &mut Reader) -> Result<Layer, GlyphError> {
    let (l, set) = layer_fields(r, false)?;
    if !set.contains(&"path") {
        return r.err("the layer has no path");
    }
    for (w, p) in &l.masters {
        if !crate::compatible(&l.path, p) {
            let name = crate::weight_name(*w).unwrap_or("?");
            r.i -= 1;
            return r.err(format!(
                "path.{name} does not have the same points as path (each drawing needs the same \
                 commands in the same order to turn into the others)"
            ));
        }
    }
    let mut l = l;
    l.masters.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(l)
}

/// The settings of a layer, and the names of those written. `settings`: the layer of a built-in symbol,
/// which keeps its own path and style.
/// The next token, `name` counted among the settings written.
fn next_counted(r: &mut Reader, set: &mut Vec<&'static str>, name: &'static str) -> Option<Tok> {
    set.push(name);
    r.next()
}

fn layer_fields(r: &mut Reader, settings: bool) -> Result<(Layer, Vec<&'static str>), GlyphError> {
    r.expect(Tok::Open, "`{`")?;
    let mut set: Vec<&'static str> = Vec::new();
    let mut l = Layer {
        path: Arc::new(Path::new()),
        style: LayerStyle::Stroke,
        role: Role::Primary,
        variable: None,
        color: None,
        knockout: false,
        pivot: None,
        group: None,
        masters: Vec::new(),
        thickness: 1.0,
    };
    loop {
        match r.next() {
            Some(Tok::Close) => break,
            Some(Tok::Word(w)) if settings && (w == "path" || w == "style") => {
                return r.err(format!("`{w}`: a built-in symbol keeps its own"));
            }
            Some(Tok::Word(w)) => match w.as_str() {
                "style" => {
                    set.push("style");
                    l.style = match r
                        .dot("style", &["stroke", "fill", "fillAndStroke", "gap"])?
                        .as_str()
                    {
                        "fill" => LayerStyle::Fill,
                        "fillAndStroke" => LayerStyle::FillAndStroke,
                        "gap" => LayerStyle::Gap { extra: 1.0 },
                        _ => LayerStyle::Stroke,
                    }
                }
                "role" => {
                    set.push("role");
                    l.role = match r.dot("role", &["primary", "secondary", "tertiary"])?.as_str() {
                        "secondary" => Role::Secondary,
                        "tertiary" => Role::Tertiary,
                        _ => Role::Primary,
                    }
                }
                "color" => match next_counted(r, &mut set, "color") {
                    Some(Tok::Hex(h)) => match hex_color(&h) {
                        Some(c) => l.color = Some(c),
                        None => {
                            r.i -= 1;
                            return r.err(format!("`#{h}`: a color as #RRGGBB or #RRGGBBAA expected"));
                        }
                    },
                    Some(Tok::Dot(n)) => match crate::color_named(&n) {
                        Some(c) => l.color = Some(c),
                        None => {
                            r.i -= 1;
                            return r.err(format!("`.{n}` is not a color"));
                        }
                    },
                    _ => {
                        r.i -= 1;
                        return r.err("color: #RRGGBB or a named color (.red) expected");
                    }
                },
                "variable" => {
                    set.push("variable");
                    let n = r.number("variable")?;
                    if !(0.0..=255.0).contains(&n) || n.fract() != 0.0 {
                        return r.err("variable: a whole number from 0 expected");
                    }
                    l.variable = Some(n as u8);
                }
                "group" => {
                    set.push("group");
                    let n = r.number("group")?;
                    if !(0.0..=255.0).contains(&n) || n.fract() != 0.0 {
                        return r.err("group: a whole number from 0 expected");
                    }
                    l.group = Some(n as u8);
                }
                "pivot" => {
                    set.push("pivot");
                    let x = r.number("pivot")?;
                    r.comma();
                    let y = r.number("pivot")?;
                    l.pivot = Some(Point::new(x, y));
                }
                "knockout" => {
                    set.push("knockout");
                    l.knockout = true;
                }
                "path" => {
                    // `path.black "…"`: the drawing at another weight.
                    let weight = match r.peek() {
                        Some(Tok::Dot(_)) => {
                            let names: Vec<&str> = crate::WEIGHTS
                                .iter()
                                .map(|(n, _)| *n)
                                .filter(|n| *n != "regular")
                                .collect();
                            let n = r.dot("path", &names)?;
                            crate::weight_named(&n)
                        }
                        _ => None,
                    };
                    let what = weight
                        .and_then(crate::weight_name)
                        .map_or("path".to_string(), |n| format!("path.{n}"));
                    let d = r.string(&what)?;
                    let p = crate::parse_path(&d).or_else(|e| r.err(format!("{what}: {e}")))?;
                    match weight {
                        Some(w) => {
                            if l.masters.iter().any(|(m, _)| *m == w) {
                                return r.err(format!("{what} is written twice"));
                            }
                            l.masters.push((w, Arc::new(p)));
                        }
                        None => {
                            l.path = Arc::new(p);
                            set.push("path");
                        }
                    }
                }
                other => return r.err(format!("`{other}` is not a setting of a layer")),
            },
            None => return r.err("`}` expected at the end of the layer"),
            _ => {
                r.i -= 1;
                return r.err("a setting of the layer expected (style, role, color, path…)");
            }
        }
    }
    Ok((l, set))
}

/// A number as short as it reads: `12`, `3.5`, `-0.25`.
fn num(v: f32) -> String {
    let r = (v * 1000.0).round() / 1000.0;
    let s = format!("{r}");
    if s == "-0" { "0".into() } else { s }
}

/// SVG path data for `path` (absolute commands).
pub fn path_to_svg(path: &Path) -> String {
    let mut s = String::new();
    let pt = |p: Point| format!("{} {}", num(p.x), num(p.y));
    for e in &path.elements {
        if !s.is_empty() {
            s.push(' ');
        }
        match *e {
            PathEl::MoveTo(a) => s.push_str(&format!("M{}", pt(a))),
            PathEl::LineTo(a) => s.push_str(&format!("L{}", pt(a))),
            PathEl::QuadTo(a, b) => s.push_str(&format!("Q{} {}", pt(a), pt(b))),
            PathEl::CubicTo(a, b, c) => s.push_str(&format!("C{} {} {}", pt(a), pt(b), pt(c))),
            PathEl::Close => s.push('Z'),
        }
    }
    s
}

fn quoted(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

fn color_hex(c: Color) -> String {
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    if c.a >= 1.0 {
        format!("#{:02X}{:02X}{:02X}", b(c.r), b(c.g), b(c.b))
    } else {
        format!("#{:02X}{:02X}{:02X}{:02X}", b(c.r), b(c.g), b(c.b), b(c.a))
    }
}

impl CustomSymbol {
    /// The symbol as a `.vkglyph` file.
    pub fn to_vkglyph(&self) -> String {
        let mut s = format!("glyph {} {{\n", quoted(&self.name));
        if !self.keywords.is_empty() {
            let k: Vec<String> = self.keywords.iter().map(|k| quoted(k)).collect();
            let _ = writeln!(s, "    keywords {}", k.join(", "));
        }
        if !self.category.is_empty() {
            let _ = writeln!(s, "    category {}", quoted(&self.category));
        }
        for (i, l) in self.glyph.layers.iter().enumerate() {
            let name = self
                .layer_names
                .get(i)
                .cloned()
                .unwrap_or_else(|| format!("Layer {}", i + 1));
            let _ = writeln!(s, "\n    layer {} {{", quoted(&name));
            let style = match l.style {
                LayerStyle::Stroke => "stroke",
                LayerStyle::Fill => "fill",
                LayerStyle::FillAndStroke => "fillAndStroke",
                LayerStyle::Gap { .. } => "gap",
            };
            let _ = writeln!(s, "        style .{style}");
            let role = match l.role {
                Role::Primary => "primary",
                Role::Secondary => "secondary",
                Role::Tertiary => "tertiary",
            };
            let _ = writeln!(s, "        role .{role}");
            if let Some(c) = l.color {
                let _ = writeln!(s, "        color {}", color_hex(c));
            }
            if let Some(v) = l.variable {
                let _ = writeln!(s, "        variable {v}");
            }
            if let Some(p) = l.pivot {
                let _ = writeln!(s, "        pivot {}, {}", num(p.x), num(p.y));
            }
            if let Some(g) = l.group {
                let _ = writeln!(s, "        group {g}");
            }
            if l.knockout {
                s.push_str("        knockout\n");
            }
            let _ = writeln!(s, "        path {}", quoted(&path_to_svg(&l.path)));
            for (w, p) in &l.masters {
                if let Some(n) = crate::weight_name(*w) {
                    let _ = writeln!(s, "        path.{n} {}", quoted(&path_to_svg(p)));
                }
            }
            s.push_str("    }\n");
        }
        s.push_str("}\n");
        s
    }
}

impl SymbolSettings {
    /// The settings as a `.vkglyph` file. `knockout false` and `color .none`-like resets are written as
    /// `role`/values only when set; a reset to nothing is left out.
    pub fn to_vkglyph(&self) -> String {
        let mut s = format!("settings {} {{\n", quoted(&self.name));
        for (i, l) in &self.layers {
            if l.is_empty() {
                continue;
            }
            let _ = writeln!(s, "    layer {i} {{");
            if let Some(role) = l.role {
                let role = match role {
                    Role::Primary => "primary",
                    Role::Secondary => "secondary",
                    Role::Tertiary => "tertiary",
                };
                let _ = writeln!(s, "        role .{role}");
            }
            if let Some(Some(c)) = l.color {
                let _ = writeln!(s, "        color {}", color_hex(c));
            }
            if let Some(Some(v)) = l.variable {
                let _ = writeln!(s, "        variable {v}");
            }
            if let Some(Some(p)) = l.pivot {
                let _ = writeln!(s, "        pivot {}, {}", num(p.x), num(p.y));
            }
            if let Some(Some(g)) = l.group {
                let _ = writeln!(s, "        group {g}");
            }
            if l.knockout == Some(true) {
                s.push_str("        knockout\n");
            }
            s.push_str("    }\n");
        }
        s.push_str("}\n");
        s
    }
}

impl CustomSymbol {
    /// The symbol as an SVG on the grid of 24, each layer a group named as it (strokes 2 units wide, the
    /// regular weight).
    pub fn to_svg(&self) -> String {
        let mut s = String::from(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"24\" height=\"24\" viewBox=\"0 0 24 24\">\n",
        );
        for (i, l) in self.glyph.layers.iter().enumerate() {
            let name = self
                .layer_names
                .get(i)
                .cloned()
                .unwrap_or_else(|| format!("Layer {}", i + 1));
            let color = l.color.map_or("black".to_string(), color_hex);
            let paint = match l.style {
                LayerStyle::Stroke | LayerStyle::Gap { .. } => format!(
                    "fill=\"none\" stroke=\"{color}\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\""
                ),
                LayerStyle::Fill => format!("fill=\"{color}\""),
                LayerStyle::FillAndStroke => format!(
                    "fill=\"{color}\" stroke=\"{color}\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\""
                ),
            };
            let id = name
                .replace('&', "&amp;")
                .replace('"', "&quot;")
                .replace('<', "&lt;");
            let _ = writeln!(
                s,
                "  <g id=\"{id}\" {paint}><path d=\"{}\"/></g>",
                path_to_svg(&l.path)
            );
        }
        s.push_str("</svg>\n");
        s
    }
}

/// Reads a `.vkglyph` file and adds its symbols, under their names, and its settings of built-in
/// symbols. A custom symbol named as a built-in one is refused. Returns the names added or set.
pub fn register_file(path: &FsPath) -> Result<Vec<String>, String> {
    let src = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let file = parse_glyph_file(&src).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut names = Vec::new();
    for s in file.settings {
        let name = s.name.clone();
        crate::register_settings(s).map_err(|e| format!("{}: {e}", path.display()))?;
        names.push(name);
    }
    for s in file.symbols {
        let name = s.name.clone();
        crate::register_symbol(s).map_err(|e| format!("{}: {e}", path.display()))?;
        names.push(name);
    }
    Ok(names)
}

/// Adds the symbols of every `.vkglyph` file of `dir` (not its subfolders). Returns the names added and
/// the errors of the files that could not be read; a folder that does not exist has neither.
pub fn register_dir(dir: &FsPath) -> (Vec<String>, Vec<String>) {
    let (mut names, mut errors) = (Vec::new(), Vec::new());
    let Ok(entries) = std::fs::read_dir(dir) else {
        return (names, errors);
    };
    let mut files: Vec<_> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == EXTENSION))
        .collect();
    files.sort();
    for f in files {
        match register_file(&f) {
            Ok(n) => names.extend(n),
            Err(e) => errors.push(e),
        }
    }
    (names, errors)
}

// ---------------------------------------------------------------------------------------------------
// SVG import.

/// An affine transform `[a b c d e f]`, as SVG's `matrix(…)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Affine([f32; 6]);

impl Affine {
    pub(crate) const IDENTITY: Affine = Affine([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);

    pub(crate) fn then(self, o: Affine) -> Affine {
        // `o` applied after `self`.
        let [a, b, c, d, e, f] = self.0;
        let [oa, ob, oc, od, oe, of] = o.0;
        Affine([
            oa * a + oc * b,
            ob * a + od * b,
            oa * c + oc * d,
            ob * c + od * d,
            oa * e + oc * f + oe,
            ob * e + od * f + of,
        ])
    }

    pub(crate) fn apply(self, p: Point) -> Point {
        let [a, b, c, d, e, f] = self.0;
        Point::new(a * p.x + c * p.y + e, b * p.x + d * p.y + f)
    }
}

pub(crate) fn numbers(s: &str) -> Vec<f32> {
    s.split(|c: char| c == ',' || c.is_whitespace())
        .filter(|t| !t.is_empty())
        .filter_map(|t| t.parse().ok())
        .collect()
}

/// SVG's `transform` attribute: `translate`, `scale`, `rotate`, `skewX`, `skewY` and `matrix`, in order.
pub(crate) fn transform(s: &str) -> Affine {
    let mut t = Affine::IDENTITY;
    let mut rest = s;
    while let Some(open) = rest.find('(') {
        let name = rest[..open].trim().trim_start_matches(',').trim();
        let Some(close) = rest[open..].find(')') else {
            break;
        };
        let n = numbers(&rest[open + 1..open + close]);
        let g = |i: usize, d: f32| n.get(i).copied().unwrap_or(d);
        let m = match name {
            "translate" => Affine([1.0, 0.0, 0.0, 1.0, g(0, 0.0), g(1, 0.0)]),
            "scale" => Affine([g(0, 1.0), 0.0, 0.0, g(1, g(0, 1.0)), 0.0, 0.0]),
            "rotate" => {
                let (s, c) = g(0, 0.0).to_radians().sin_cos();
                let (cx, cy) = (g(1, 0.0), g(2, 0.0));
                Affine([1.0, 0.0, 0.0, 1.0, -cx, -cy])
                    .then(Affine([c, s, -s, c, 0.0, 0.0]))
                    .then(Affine([1.0, 0.0, 0.0, 1.0, cx, cy]))
            }
            "skewX" => Affine([1.0, 0.0, g(0, 0.0).to_radians().tan(), 1.0, 0.0, 0.0]),
            "skewY" => Affine([1.0, g(0, 0.0).to_radians().tan(), 0.0, 1.0, 0.0, 0.0]),
            "matrix" if n.len() == 6 => Affine([n[0], n[1], n[2], n[3], n[4], n[5]]),
            _ => Affine::IDENTITY,
        };
        // Written left to right, the rightmost applies first.
        t = m.then(t);
        rest = &rest[open + close + 1..];
    }
    t
}

#[derive(Clone, Debug)]
pub(crate) struct Tag {
    pub(crate) name: String,
    attrs: Vec<(String, String)>,
    pub(crate) closing: bool,
    pub(crate) self_closing: bool,
}

impl Tag {
    pub(crate) fn attr(&self, name: &str) -> Option<&str> {
        // A `style="fill: none"` wins over the attribute.
        if let Some(style) = self.attrs.iter().find(|(k, _)| k == "style").map(|(_, v)| v) {
            for decl in style.split(';') {
                if let Some((k, v)) = decl.split_once(':')
                    && k.trim() == name
                {
                    return Some(v.trim());
                }
            }
        }
        self.attrs
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    fn num(&self, name: &str) -> f32 {
        self.attr(name)
            .and_then(|v| v.trim_end_matches("px").trim().parse().ok())
            .unwrap_or(0.0)
    }
}

/// The tags of an XML text, comments, declarations and text left out.
pub(crate) fn tags(src: &str) -> Vec<Tag> {
    let mut out = Vec::new();
    let mut rest = src;
    while let Some(start) = rest.find('<') {
        rest = &rest[start..];
        if rest.starts_with("<!--") {
            rest = rest.find("-->").map_or("", |e| &rest[e + 3..]);
            continue;
        }
        if rest.starts_with("<?") || rest.starts_with("<!") {
            rest = rest.find('>').map_or("", |e| &rest[e + 1..]);
            continue;
        }
        // The end of the tag: the first `>` outside quotes.
        let b = rest.as_bytes();
        let (mut i, mut quote) = (1, 0u8);
        while i < b.len() {
            match b[i] {
                q @ (b'"' | b'\'') if quote == 0 => quote = q,
                q if q == quote => quote = 0,
                b'>' if quote == 0 => break,
                _ => {}
            }
            i += 1;
        }
        let inner = &rest[1..i.min(rest.len())];
        rest = if i < rest.len() { &rest[i + 1..] } else { "" };
        let closing = inner.starts_with('/');
        let self_closing = inner.ends_with('/');
        let inner = inner.trim_start_matches('/').trim_end_matches('/');
        let name_end = inner.find(|c: char| c.is_whitespace()).unwrap_or(inner.len());
        let name = inner[..name_end].rsplit(':').next().unwrap_or("").to_string();
        let mut attrs = Vec::new();
        let mut a = &inner[name_end..];
        while let Some(eq) = a.find('=') {
            let key = a[..eq].trim().rsplit(':').next().unwrap_or("").to_string();
            let after = a[eq + 1..].trim_start();
            let Some(q) = after.chars().next().filter(|c| *c == '"' || *c == '\'') else {
                break;
            };
            let Some(end) = after[1..].find(q) else { break };
            attrs.push((key, after[1..1 + end].to_string()));
            a = &after[end + 2..];
        }
        out.push(Tag {
            name,
            attrs,
            closing,
            self_closing,
        });
    }
    out
}

/// The paint of an element, with what it inherits: `None` for `none`.
#[derive(Clone, Debug)]
struct Paints {
    fill: Option<String>,
    stroke: Option<String>,
    transform: Affine,
}

/// A shape of the SVG, in the groups it is in (outermost first).
struct Shape {
    groups: Vec<usize>,
    name: Option<String>,
    path: Path,
    style: LayerStyle,
    color: Option<Color>,
}

fn paint(value: Option<&str>, parent: &Option<String>) -> Option<String> {
    match value {
        Some("none") | Some("transparent") => None,
        Some(v) => Some(v.to_string()),
        None => parent.clone(),
    }
}

fn svg_color(v: &str) -> Option<Color> {
    let v = v.trim();
    if let Some(h) = v.strip_prefix('#') {
        return match h.len() {
            3 => {
                let x: String = h.chars().flat_map(|c| [c, c]).collect();
                hex_color(&x)
            }
            _ => hex_color(h),
        };
    }
    if let Some(args) = v.strip_prefix("rgb(").and_then(|r| r.strip_suffix(')')) {
        let n = numbers(args);
        if n.len() == 3 {
            return Some(Color::rgb(n[0] / 255.0, n[1] / 255.0, n[2] / 255.0));
        }
    }
    crate::color_named(v)
}

/// The shape of an element, in its own coordinates.
pub(crate) fn shape(t: &Tag) -> Option<Path> {
    let pts = |s: &str| -> Vec<Point> {
        numbers(s)
            .chunks_exact(2)
            .map(|c| Point::new(c[0], c[1]))
            .collect()
    };
    let p = match t.name.as_str() {
        "path" => crate::parse_path(t.attr("d")?).ok()?,
        "circle" => Path::circle(Point::new(t.num("cx"), t.num("cy")), t.num("r")),
        "ellipse" => {
            let (cx, cy, rx, ry) = (t.num("cx"), t.num("cy"), t.num("rx"), t.num("ry"));
            Path::ellipse(veka_foundation::Rect::new(cx - rx, cy - ry, rx * 2.0, ry * 2.0))
        }
        "rect" => {
            let r = veka_foundation::Rect::new(t.num("x"), t.num("y"), t.num("width"), t.num("height"));
            let radius = t.num("rx").max(t.num("ry"));
            if radius > 0.0 {
                Path::rounded_rect(r, radius)
            } else {
                Path::rect(r)
            }
        }
        "line" => Path::line(
            Point::new(t.num("x1"), t.num("y1")),
            Point::new(t.num("x2"), t.num("y2")),
        ),
        "polyline" => Path::polyline(&pts(t.attr("points")?)),
        "polygon" => Path::polygon(&pts(t.attr("points")?)),
        _ => return None,
    };
    (!p.is_empty()).then_some(p)
}

/// A layer being imported: its shapes, merged.
struct Piece {
    name: String,
    path: Path,
    style: LayerStyle,
    color: Option<Color>,
}

/// Imports an SVG as a custom symbol named `name`. Each group (`<g>`) at the top of the drawing becomes a
/// layer, and each shape outside groups another (a single group around everything is opened). Shapes
/// without fill become strokes, the others fills; a fill of its own color (not black) is the layer's
/// color in the multicolor mode. The drawing is brought to the grid of 24, centered. A template of SF
/// Symbols (its drawings at several weights) is read as one ([`crate::import_template`]).
pub fn import_svg(name: &str, svg: &str) -> Result<CustomSymbol, String> {
    if crate::is_template(svg) {
        return crate::import_template(name, svg);
    }
    let tags = tags(svg);
    let root = tags
        .iter()
        .position(|t| t.name == "svg" && !t.closing)
        .ok_or("not an SVG: no <svg> element")?;
    let svg_tag = &tags[root];
    let view = svg_tag.attr("viewBox").map(numbers).filter(|v| v.len() == 4);
    // Skipped: what is only defined, not drawn.
    const HIDDEN: [&str; 7] = ["defs", "clipPath", "mask", "symbol", "title", "desc", "metadata"];
    let mut stack: Vec<Paints> = vec![Paints {
        fill: paint(svg_tag.attr("fill"), &Some("black".into())),
        stroke: paint(svg_tag.attr("stroke"), &None),
        transform: Affine::IDENTITY,
    }];
    // The open groups, by their number; and every group's name.
    let mut open: Vec<usize> = Vec::new();
    let mut group_names: Vec<Option<String>> = Vec::new();
    let mut hidden = 0usize;
    let mut shapes: Vec<Shape> = Vec::new();
    for t in &tags[root + 1..] {
        if t.name == "svg" && t.closing {
            break;
        }
        if HIDDEN.contains(&t.name.as_str()) {
            if t.closing {
                hidden = hidden.saturating_sub(1);
            } else if !t.self_closing {
                hidden += 1;
            }
            continue;
        }
        if hidden > 0 {
            continue;
        }
        let parent = stack.last().cloned().unwrap_or(Paints {
            fill: None,
            stroke: None,
            transform: Affine::IDENTITY,
        });
        let own = |t: &Tag| Paints {
            fill: paint(t.attr("fill"), &parent.fill),
            stroke: paint(t.attr("stroke"), &parent.stroke),
            transform: t
                .attr("transform")
                .map_or(Affine::IDENTITY, transform)
                .then(parent.transform),
        };
        if t.name == "g" || t.name == "a" {
            if t.closing {
                stack.pop();
                open.pop();
            } else if !t.self_closing {
                stack.push(own(t));
                group_names.push(t.attr("id").map(str::to_string));
                open.push(group_names.len() - 1);
            }
            continue;
        }
        let Some(path) = shape(t) else { continue };
        let p = own(t);
        if p.fill.is_none() && p.stroke.is_none() {
            continue;
        }
        let path = map_path(&path, |q| p.transform.apply(q));
        let style = if p.fill.is_some() {
            if p.stroke.is_some() {
                LayerStyle::FillAndStroke
            } else {
                LayerStyle::Fill
            }
        } else {
            LayerStyle::Stroke
        };
        let color = p
            .fill
            .as_deref()
            .or(p.stroke.as_deref())
            .and_then(svg_color)
            .filter(|c| *c != Color::Black);
        shapes.push(Shape {
            groups: open.clone(),
            name: t.attr("id").map(str::to_string),
            path,
            style,
            color,
        });
    }
    if shapes.is_empty() {
        return Err("the SVG draws nothing (no path or shape)".into());
    }
    // The depth the layers are taken at: groups that hold every shape are opened.
    let mut depth = 0;
    while let Some(g) = shapes[0].groups.get(depth)
        && shapes
            .iter()
            .all(|s| s.groups.get(depth) == Some(g) && s.groups.len() > depth + 1)
    {
        depth += 1;
    }
    if shapes.len() > 1
        && shapes
            .iter()
            .all(|s| s.groups.len() > depth && s.groups[depth] == shapes[0].groups[depth])
    {
        // One group around shapes that are not in groups of their own: each shape is a layer.
        depth += 1;
    }
    let mut pieces: Vec<(Option<usize>, Piece)> = Vec::new();
    for s in shapes {
        let key = s.groups.get(depth).copied();
        if let Some(k) = key
            && let Some((_, piece)) = pieces.iter_mut().find(|(g, _)| *g == Some(k))
        {
            piece.path.elements.extend(s.path.elements);
            continue;
        }
        let name = key
            .and_then(|k| group_names[k].clone())
            .or(s.name)
            .unwrap_or_else(|| format!("Layer {}", pieces.len() + 1));
        pieces.push((
            key,
            Piece {
                name,
                path: s.path,
                style: s.style,
                color: s.color,
            },
        ));
    }
    let pieces: Vec<Piece> = pieces.into_iter().map(|(_, p)| p).collect();
    // The box of the drawing: its viewBox, else its size, else its shapes.
    let bounds = match view {
        Some(v) => veka_foundation::Rect::new(v[0], v[1], v[2], v[3]),
        None => {
            let (w, h) = (svg_tag.num("width"), svg_tag.num("height"));
            if w > 0.0 && h > 0.0 {
                veka_foundation::Rect::new(0.0, 0.0, w, h)
            } else {
                pieces
                    .iter()
                    .map(|p| p.path.bounds())
                    .reduce(|a, b| a.union(&b))
                    .unwrap_or(veka_foundation::Rect::new(0.0, 0.0, 0.0, 0.0))
            }
        }
    };
    let side = bounds.width().max(bounds.height());
    if side <= 0.0 {
        return Err("the SVG has no size".into());
    }
    let k = crate::GRID / side;
    let (dx, dy) = (
        (crate::GRID - bounds.width() * k) * 0.5,
        (crate::GRID - bounds.height() * k) * 0.5,
    );
    let to_grid = |q: Point| Point::new((q.x - bounds.x()) * k + dx, (q.y - bounds.y()) * k + dy);
    let mut layers: Vec<Layer> = pieces
        .iter()
        .map(|p| Layer {
            path: Arc::new(map_path(&p.path, to_grid)),
            style: p.style,
            role: Role::Primary,
            variable: None,
            color: p.color,
            knockout: false,
            pivot: None,
            group: None,
            masters: Vec::new(),
            thickness: 1.0,
        })
        .collect();
    default_roles(&mut layers);
    Ok(CustomSymbol {
        name: name.to_string(),
        keywords: Vec::new(),
        category: String::new(),
        layer_names: pieces.into_iter().map(|p| p.name).collect(),
        glyph: Glyph { layers },
    })
}

/// A name for a symbol made from a file: `My Logo.svg` gives `my.logo`.
pub fn name_from_file(file: &str) -> String {
    let stem = FsPath::new(file)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let mut out = String::new();
    for c in stem.chars() {
        if c.is_alphanumeric() {
            out.extend(c.to_lowercase());
        } else if !out.is_empty() && !out.ends_with('.') {
            out.push('.');
        }
    }
    let out = out.trim_end_matches('.').to_string();
    if out.is_empty() { "custom".into() } else { out }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOGO: &str = r##"
// A logo.
glyph "test.logo" {
    keywords "logo", "brand"
    category "brand"

    layer "ring" {
        style .stroke
        role .secondary
        path "M12 3a9 9 0 1 0 0 18a9 9 0 1 0 0-18"
    }
    layer "bolt" {
        style .fill
        color #FFCC00
        variable 0
        pivot 12, 12.5
        group 1
        knockout
        path "M13 2 L4 14 H11 L10 22 L20 10 H13 Z"
    }
}
"##;

    #[test]
    fn a_vkglyph_reads_and_writes_back() {
        let s = parse_vkglyph(LOGO).unwrap();
        assert_eq!(s.len(), 1);
        let logo = &s[0];
        assert_eq!(logo.name, "test.logo");
        assert_eq!(logo.keywords, ["logo", "brand"]);
        assert_eq!(logo.layer_names, ["ring", "bolt"]);
        let [ring, bolt] = &logo.glyph.layers[..] else {
            panic!()
        };
        assert_eq!((ring.style, ring.role), (LayerStyle::Stroke, Role::Secondary));
        assert_eq!(bolt.style, LayerStyle::Fill);
        assert_eq!(bolt.color, Some(Color::hex(0xFFCC00)));
        assert_eq!(
            (bolt.variable, bolt.group, bolt.knockout),
            (Some(0), Some(1), true)
        );
        assert_eq!(bolt.pivot, Some(Point::new(12.0, 12.5)));
        let again = parse_vkglyph(&logo.to_vkglyph()).unwrap();
        assert_eq!(again[0].layer_names, logo.layer_names);
        assert_eq!(again[0].glyph.layers.len(), 2);
        let b = &again[0].glyph.layers[1];
        assert_eq!(
            (b.color, b.variable, b.pivot),
            (bolt.color, bolt.variable, bolt.pivot)
        );
        let (r1, r2) = (ring.path.bounds(), again[0].glyph.layers[0].path.bounds());
        assert!((r1.width() - r2.width()).abs() < 0.01 && (r1.x() - r2.x()).abs() < 0.01);
    }

    #[test]
    fn errors_say_their_line() {
        let e = parse_vkglyph("glyph \"a\" {\n  layer {\n    style .round\n  }\n}").unwrap_err();
        assert_eq!(e.line, 3);
        assert!(e.message.contains(".stroke"), "{e}");
        let e = parse_vkglyph("glyph \"a\" {\n  layer {\n    style .fill\n  }\n}").unwrap_err();
        assert!(e.message.contains("no path"), "{e}");
        assert!(parse_vkglyph("glyph \"a\" { }").is_err());
        assert!(parse_vkglyph("symbol \"a\" { }").is_err());
    }

    #[test]
    fn a_stroked_svg_imports_on_the_grid() {
        // As Tabler draws: strokes, no fill, on 24.
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="48" height="48" viewBox="0 0 48 48"
            fill="none" stroke="currentColor" stroke-width="2">
            <path stroke="none" d="M0 0h48v48H0z" fill="none"/>
            <circle cx="24" cy="24" r="18" />
            <path d="M16 24h16" />
        </svg>"#;
        let s = import_svg("test.svg.ring", svg).unwrap();
        assert_eq!(s.glyph.layers.len(), 2);
        let ring = &s.glyph.layers[0];
        assert_eq!(ring.style, LayerStyle::Stroke);
        let b = ring.path.bounds();
        assert!(
            (b.width() - 18.0).abs() < 0.1 && (b.x() - 3.0).abs() < 0.1,
            "{b:?}"
        );
        // The circle around the line is secondary.
        assert_eq!(ring.role, Role::Secondary);
    }

    #[test]
    fn groups_become_layers() {
        let svg = r##"<?xml version="1.0"?>
        <!-- An export. -->
        <svg viewBox="0 0 100 50">
          <g id="all" transform="translate(10 0)">
            <g id="body" fill="#FF0000"><rect x="0" y="0" width="40" height="50"/><circle cx="20" cy="20" r="5"/></g>
            <g id="arm"><path d="M50 10 L80 10" stroke="black" fill="none"/></g>
          </g>
          <defs><path id="hidden" d="M0 0 L100 50"/></defs>
        </svg>"##;
        let s = import_svg("test.svg.groups", svg).unwrap();
        assert_eq!(s.layer_names, ["body", "arm"]);
        let [body, arm] = &s.glyph.layers[..] else {
            panic!()
        };
        assert_eq!(body.style, LayerStyle::Fill);
        assert_eq!(body.color, Some(Color::hex(0xFF0000)));
        assert_eq!(arm.style, LayerStyle::Stroke);
        // 100 wide on 24: 0.24 a unit, the 50 high box centered (6 down); moved 10 right.
        let b = body.path.bounds();
        assert!((b.x() - 2.4).abs() < 0.01 && (b.y() - 6.0).abs() < 0.01, "{b:?}");
        assert!((b.width() - 9.6).abs() < 0.01);
    }

    #[test]
    fn a_built_in_name_is_refused_and_a_file_registers() {
        let mut s = parse_vkglyph(LOGO).unwrap().remove(0);
        s.name = "star".into();
        assert!(crate::register_symbol(s).is_err());
        let dir = std::env::temp_dir().join(format!("veka-glyphs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("logo.vkglyph"),
            LOGO.replace("test.logo", "test.file.logo"),
        )
        .unwrap();
        std::fs::write(dir.join("bad.vkglyph"), "glyph").unwrap();
        std::fs::write(dir.join("notes.txt"), "glyph").unwrap();
        let (names, errors) = register_dir(&dir);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(names, ["test.file.logo"]);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].contains("bad.vkglyph"));
        assert!(crate::exists("test.file.logo"));
        assert!(crate::glyph("test.file.logo.circle", crate::Variants::NONE).is_some());
        assert!(crate::custom_symbols().iter().any(|s| s.name == "test.file.logo"));
        crate::unregister_symbol("test.file.logo");
        assert!(!crate::exists("test.file.logo"));
    }

    #[test]
    fn settings_change_a_built_in_symbol() {
        let src = "settings \"propeller\" {\n    layer 1 {\n        role .tertiary\n        pivot 12, 4\n        group 2\n    }\n}\n";
        let file = parse_glyph_file(src).unwrap();
        assert!(file.symbols.is_empty());
        let s = &file.settings[0];
        assert_eq!(s.name, "propeller");
        let (n, l) = &s.layers[0];
        assert_eq!(*n, 1);
        assert_eq!(l.role, Some(Role::Tertiary));
        assert_eq!(l.pivot, Some(Some(Point::new(12.0, 4.0))));
        assert_eq!(l.color, None);
        assert_eq!(parse_glyph_file(&s.to_vkglyph()).unwrap().settings[0], *s);
        // Paths stay the symbol's own.
        let e = parse_glyph_file("settings \"propeller\" {\n layer 0 {\n  path \"M0 0\"\n }\n}").unwrap_err();
        assert_eq!(e.line, 3);
        let plain = crate::builtin_glyph("propeller").unwrap();
        crate::register_settings(s.clone()).unwrap();
        let set = crate::glyph("propeller", crate::Variants::NONE).unwrap();
        assert_eq!(set.layers[1].role, Role::Tertiary);
        assert_eq!(set.layers[1].pivot, Some(Point::new(12.0, 4.0)));
        assert_eq!(set.layers[0], plain.layers[0]);
        assert!(crate::settings_of("propeller").is_some());
        // Its variants follow.
        let circled = crate::glyph("propeller.circle", crate::Variants::NONE).unwrap();
        assert!(circled.layers.iter().any(|l| l.role == Role::Tertiary));
        crate::unregister_settings("propeller");
        assert_eq!(
            crate::glyph("propeller", crate::Variants::NONE).unwrap().layers[1],
            plain.layers[1]
        );
        let mut wrong = s.clone();
        wrong.layers[0].0 = 99;
        assert!(crate::register_settings(wrong).is_err());
        assert!(
            crate::register_settings(SymbolSettings {
                name: "no.such.symbol".into(),
                layers: vec![]
            })
            .is_err()
        );
        assert_eq!(
            LayerSettings::between(&plain.layers[1], &set.layers[1]).role,
            Some(Role::Tertiary)
        );
    }

    #[test]
    fn a_symbol_exports_to_svg_and_back() {
        let logo = parse_vkglyph(LOGO).unwrap().remove(0);
        let svg = logo.to_svg();
        let back = import_svg("test.back", &svg).unwrap();
        assert_eq!(back.layer_names, logo.layer_names);
        assert_eq!(back.glyph.layers[0].style, LayerStyle::Stroke);
        assert_eq!(back.glyph.layers[1].style, LayerStyle::Fill);
        assert_eq!(back.glyph.layers[1].color, Some(Color::hex(0xFFCC00)));
        let (a, b) = (
            logo.glyph.layers[1].path.bounds(),
            back.glyph.layers[1].path.bounds(),
        );
        assert!((a.x() - b.x()).abs() < 0.01 && (a.width() - b.width()).abs() < 0.01);
    }

    #[test]
    fn names_from_files() {
        assert_eq!(name_from_file("/x/My Logo.svg"), "my.logo");
        assert_eq!(name_from_file("rocket-launch_2.svg"), "rocket.launch.2");
        assert_eq!(name_from_file("---.svg"), "custom");
    }
}

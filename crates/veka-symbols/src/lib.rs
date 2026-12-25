//! Veka's symbols: vector icons in layers, by name, as SF Symbols.
//!
//! ```
//! use veka_symbols::{Variants, glyph};
//! let star = glyph("star.fill", Variants::NONE).expect("a built-in symbol");
//! let bell = glyph("bell", Variants::SLASH | Variants::FILL).expect("the slashed bell, filled");
//! assert!(!star.layers.is_empty() && !bell.layers.is_empty());
//! ```
//!
//! A symbol is drawn on a grid of 24 by 24 units. Its layers are strokes (their width follows the weight,
//! see [`stroke_width`]) or fills, each with a [`Role`] for the hierarchical and palette rendering modes,
//! a color for the multicolor mode and, for some, a place in the variable value.
//!
//! The built-in symbols are the 5 500 icons of [Tabler Icons](https://tabler.io/icons) (MIT, see
//! `data/TABLER_LICENSE`). They answer to the names of SF Symbols for the common ones (`star.fill`,
//! `gearshape`, `magnifyingglass`, `data/sf_names.txt`), and to their Tabler name with dots everywhere
//! else (`brand-github` is `brand.github`, `bell-off` is `bell.slash`). Apps add their own with
//! [`register`], or as custom symbols: `.vkglyph` files ([`register_file`], [`register_dir`]) or an
//! imported SVG ([`import_svg`]).

use std::collections::HashMap;
use std::ops::{BitOr, BitOrAssign, Sub};
use std::sync::{Arc, Mutex, OnceLock, RwLock};

use veka_foundation::{Color, Point, Rect};
use veka_graphics::{Path, PathEl};

mod custom;
mod svg;
mod template;
mod weight;

pub use custom::{
    CustomSymbol, EXTENSION, GlyphError, GlyphFile, LayerSettings, SymbolSettings, import_svg,
    name_from_file, parse_glyph_file, parse_vkglyph, path_to_svg, register_dir, register_file,
};
pub use svg::parse_path;
pub use template::{import_template, is_template, outline_stroke, to_template};
pub use weight::{WeightedWidths, thin_holes};

/// The side of the grid symbols are drawn on.
pub const GRID: f32 = 24.0;

const TABLER: &str = include_str!("../data/tabler.txt");
/// Veka's own symbols, in the same format.
const OWN: &str = include_str!("../data/veka.txt");
const SF_NAMES: &str = include_str!("../data/sf_names.txt");
const ANNOTATIONS: &str = include_str!("../data/annotations.txt");

/// The variants of a symbol, as `SymbolVariants` of SwiftUI: they combine (`Variants::CIRCLE |
/// Variants::FILL` is `.circle.fill`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Variants(u8);

impl Variants {
    pub const NONE: Variants = Variants(0);
    /// Filled shapes.
    pub const FILL: Variants = Variants(1);
    /// In a circle.
    pub const CIRCLE: Variants = Variants(2);
    /// In a rounded square.
    pub const SQUARE: Variants = Variants(4);
    /// In a rounded rectangle.
    pub const RECTANGLE: Variants = Variants(8);
    /// Crossed out.
    pub const SLASH: Variants = Variants(16);
    /// Not a variant: the slash is drawn over the symbol, never Tabler's own `-off` drawing (a name that
    /// is Tabler's `-off` icon itself, without its plain one, keeps it).
    const DRAWN_SLASH: Variants = Variants(128);

    const KEYWORDS: [(&'static str, Variants); 5] = [
        ("fill", Variants::FILL),
        ("circle", Variants::CIRCLE),
        ("square", Variants::SQUARE),
        ("rectangle", Variants::RECTANGLE),
        ("slash", Variants::SLASH),
    ];

    pub fn contains(self, other: Variants) -> bool {
        self.0 & other.0 == other.0 && other.0 != 0
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// One variant by its name in a symbol name (`"fill"`, `"circle"`…).
    pub fn from_keyword(word: &str) -> Option<Variants> {
        Self::KEYWORDS.iter().find(|(k, _)| *k == word).map(|&(_, v)| v)
    }

    /// Variants written as in SwiftUI or a symbol name: `"circle.fill"`, `"slash"`, `"none"`.
    pub fn from_name(name: &str) -> Option<Variants> {
        let mut v = Variants::NONE;
        for word in name.split('.') {
            match word {
                "none" | "" => {}
                w => v |= Variants::from_keyword(w)?,
            }
        }
        Some(v)
    }

    /// Their name, in the order of symbol names (`"slash.circle.fill"`), or `"none"`.
    pub fn name(self) -> String {
        let order = [
            Variants::SLASH,
            Variants::CIRCLE,
            Variants::SQUARE,
            Variants::RECTANGLE,
            Variants::FILL,
        ];
        let words: Vec<&str> = order
            .iter()
            .filter(|v| self.contains(**v))
            .map(|v| {
                Self::KEYWORDS
                    .iter()
                    .find(|(_, k)| k == v)
                    .map(|(w, _)| *w)
                    .unwrap_or("")
            })
            .collect();
        if words.is_empty() {
            "none".into()
        } else {
            words.join(".")
        }
    }
}

impl BitOr for Variants {
    type Output = Variants;
    fn bitor(self, rhs: Variants) -> Variants {
        Variants(self.0 | rhs.0)
    }
}

impl BitOrAssign for Variants {
    fn bitor_assign(&mut self, rhs: Variants) {
        self.0 |= rhs.0;
    }
}

impl Sub for Variants {
    type Output = Variants;
    fn sub(self, rhs: Variants) -> Variants {
        Variants(self.0 & !rhs.0)
    }
}

/// The part a layer plays in the hierarchical and palette rendering modes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Role {
    #[default]
    Primary,
    Secondary,
    Tertiary,
}

impl Role {
    pub fn index(self) -> usize {
        self as usize
    }
}

/// How a layer is painted.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LayerStyle {
    /// Its outline, with the symbol's stroke width, round caps and joins.
    Stroke,
    /// Its inside.
    Fill,
    /// Both.
    FillAndStroke,
    /// A cut in the layers below: its outline, `extra` units wider than the stroke, is erased (the gap
    /// along a slash).
    Gap { extra: f32 },
}

/// A layer of a symbol.
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    /// On the 24 by 24 grid.
    pub path: Arc<Path>,
    pub style: LayerStyle,
    pub role: Role,
    /// Its place among the layers that a variable value lights up (0 first).
    pub variable: Option<u8>,
    /// Its color in the multicolor rendering mode (`None`: the foreground).
    pub color: Option<Color>,
    /// In one color (monochrome), it is cut out of the layers below instead of painted: the check of
    /// `checkmark.circle.fill`.
    pub knockout: bool,
    /// The point it turns around, on the grid, when an effect rotates or wiggles it by layer (a fan's
    /// blades); `None`: it moves with the symbol.
    pub pivot: Option<Point>,
    /// Layers with the same group move together in effects by layer (`None`: each on its own).
    pub group: Option<u8>,
    /// Its drawings at other weights than regular (`path`), by weight (100 ultralight to 900 black), each
    /// with the same points as `path`: the layer is then drawn between them at any weight
    /// ([`Layer::path_at`]) instead of growing by its outline. Empty for most layers.
    pub masters: Vec<(f32, Arc<Path>)>,
    /// Its stroke next to the symbol's (1: the same; less for a symbol made small in a circle).
    pub thickness: f32,
}

/// The weights a drawing can be made at, by name, as SF Symbols' (100 ultralight to 900 black).
pub const WEIGHTS: [(&str, f32); 9] = [
    ("ultralight", 100.0),
    ("thin", 200.0),
    ("light", 300.0),
    ("regular", 400.0),
    ("medium", 500.0),
    ("semibold", 600.0),
    ("bold", 700.0),
    ("heavy", 800.0),
    ("black", 900.0),
];

/// The weight named `name` (`"black"`: 900).
pub fn weight_named(name: &str) -> Option<f32> {
    WEIGHTS.iter().find(|(n, _)| *n == name).map(|(_, w)| *w)
}

/// The name of a weight of [`WEIGHTS`] (900: `"black"`).
pub fn weight_name(weight: f32) -> Option<&'static str> {
    WEIGHTS.iter().find(|(_, w)| *w == weight).map(|(n, _)| *n)
}

/// Whether two paths have the same points in the same order (one can turn into the other).
pub fn compatible(a: &Path, b: &Path) -> bool {
    a.elements.len() == b.elements.len()
        && a.elements
            .iter()
            .zip(&b.elements)
            .all(|(x, y)| std::mem::discriminant(x) == std::mem::discriminant(y))
}

/// The path between `a` (`t` = 0) and `b` (`t` = 1), point by point. `a` and `b` are [`compatible`].
pub fn lerp_path(a: &Path, b: &Path, t: f32) -> Path {
    let l = |p: Point, q: Point| Point::new(p.x + (q.x - p.x) * t, p.y + (q.y - p.y) * t);
    Path {
        elements: a
            .elements
            .iter()
            .zip(&b.elements)
            .map(|(x, y)| match (*x, *y) {
                (PathEl::MoveTo(p), PathEl::MoveTo(q)) => PathEl::MoveTo(l(p, q)),
                (PathEl::LineTo(p), PathEl::LineTo(q)) => PathEl::LineTo(l(p, q)),
                (PathEl::QuadTo(p, p2), PathEl::QuadTo(q, q2)) => PathEl::QuadTo(l(p, q), l(p2, q2)),
                (PathEl::CubicTo(p, p2, p3), PathEl::CubicTo(q, q2, q3)) => {
                    PathEl::CubicTo(l(p, q), l(p2, q2), l(p3, q3))
                }
                (x, _) => x,
            })
            .collect(),
    }
}

impl Layer {
    /// Its path at `weight`: between its two nearest drawings ([`Layer::masters`] and `path`, the
    /// regular one), the lightest or heaviest one outside them.
    pub fn path_at(&self, weight: f32) -> Arc<Path> {
        if self.masters.is_empty() {
            return self.path.clone();
        }
        let mut all: Vec<(f32, &Arc<Path>)> = self.masters.iter().map(|(w, p)| (*w, p)).collect();
        all.push((400.0, &self.path));
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        let w = weight.clamp(all[0].0, all[all.len() - 1].0);
        for pair in all.windows(2) {
            let ((w0, p0), (w1, p1)) = (pair[0], pair[1]);
            if w <= w1 {
                if w <= w0 || w1 <= w0 {
                    return p0.clone();
                }
                if w >= w1 {
                    return p1.clone();
                }
                if !compatible(p0, p1) {
                    return if w - w0 < w1 - w { p0.clone() } else { p1.clone() };
                }
                return Arc::new(lerp_path(p0, p1, (w - w0) / (w1 - w0)));
            }
        }
        all[all.len() - 1].1.clone()
    }
}

/// A symbol ready to draw: its layers, back to front.
#[derive(Clone, Debug, PartialEq)]
pub struct Glyph {
    pub layers: Vec<Layer>,
}

impl Glyph {
    /// How many layers a variable value lights up.
    pub fn variable_layers(&self) -> usize {
        self.layers.iter().filter(|l| l.variable.is_some()).count()
    }

    /// Whether some layer is cut out or cuts the others (it is then drawn in a group).
    pub fn has_cuts(&self) -> bool {
        self.layers
            .iter()
            .any(|l| l.knockout || matches!(l.style, LayerStyle::Gap { .. }))
    }

    /// The same symbol, every point moved by `f` (layers keep their roles).
    pub fn map(&self, f: impl Fn(Point) -> Point) -> Glyph {
        Glyph {
            layers: self
                .layers
                .iter()
                .map(|l| Layer {
                    path: Arc::new(map_path(&l.path, &f)),
                    masters: l
                        .masters
                        .iter()
                        .map(|(w, p)| (*w, Arc::new(map_path(p, &f))))
                        .collect(),
                    ..l.clone()
                })
                .collect(),
        }
    }

    /// Whether some layer has drawings at other weights ([`Layer::masters`]).
    pub fn has_masters(&self) -> bool {
        self.layers.iter().any(|l| !l.masters.is_empty())
    }

    /// The symbol at `weight`: each layer with drawings at other weights takes its path between them
    /// ([`Layer::path_at`]) and keeps its drawings.
    pub fn at_weight(&self, weight: f32) -> Glyph {
        Glyph {
            layers: self
                .layers
                .iter()
                .map(|l| Layer {
                    path: l.path_at(weight),
                    ..l.clone()
                })
                .collect(),
        }
    }
}

/// Every point of `path` moved by `f`.
pub fn map_path(path: &Path, f: impl Fn(Point) -> Point) -> Path {
    Path {
        elements: path
            .elements
            .iter()
            .map(|e| match *e {
                PathEl::MoveTo(a) => PathEl::MoveTo(f(a)),
                PathEl::LineTo(a) => PathEl::LineTo(f(a)),
                PathEl::QuadTo(a, b) => PathEl::QuadTo(f(a), f(b)),
                PathEl::CubicTo(a, b, c) => PathEl::CubicTo(f(a), f(b), f(c)),
                PathEl::Close => PathEl::Close,
            })
            .collect(),
    }
}

/// The part of `path` from `from` to `to` (0 to 1) of its length, as lines: a stroke drawing itself
/// (variable draw, Draw On). Subpaths follow each other.
pub fn trim_path(path: &Path, from: f32, to: f32) -> Path {
    let (from, to) = (from.clamp(0.0, 1.0), to.clamp(0.0, 1.0));
    let mut out = Path::new();
    if to <= from {
        return out;
    }
    let polys = path.flatten(0.02);
    let seg_len = |a: Point, b: Point| ((b.x - a.x).powi(2) + (b.y - a.y).powi(2)).sqrt();
    let total: f32 = polys
        .iter()
        .map(|(pts, closed)| {
            let open: f32 = pts.windows(2).map(|w| seg_len(w[0], w[1])).sum();
            let close = if *closed {
                seg_len(pts[pts.len() - 1], pts[0])
            } else {
                0.0
            };
            open + close
        })
        .sum();
    if total <= 0.0 {
        // Dots (`l.01 0`) have no length to share: all or nothing.
        return if to > 0.0 { path.clone() } else { out };
    }
    let (a, b) = (from * total, to * total);
    let mut at = 0.0;
    for (pts, closed) in polys {
        let mut pts = pts;
        if closed {
            pts.push(pts[0]);
        }
        let mut drawing = false;
        for w in pts.windows(2) {
            let l = seg_len(w[0], w[1]);
            let (s, e) = (at, at + l);
            at = e;
            if e < a || s > b || l <= 0.0 {
                drawing = false;
                continue;
            }
            let lerp = |t: f32| Point::new(w[0].x + (w[1].x - w[0].x) * t, w[0].y + (w[1].y - w[0].y) * t);
            let t0 = ((a - s) / l).clamp(0.0, 1.0);
            let t1 = ((b - s) / l).clamp(0.0, 1.0);
            if !drawing {
                out.move_to(lerp(t0));
                drawing = true;
            }
            out.line_to(lerp(t1));
        }
    }
    out
}

/// Each subpath of `path` from `from` to `to` of its own length (0 to 1): every stroke draws itself at
/// the same time, as SF Symbols' Draw animations do, rather than one after the other.
pub fn trim_subpaths(path: &Path, from: f32, to: f32) -> Path {
    let (from, to) = (from.clamp(0.0, 1.0), to.clamp(0.0, 1.0));
    let mut out = Path::new();
    if to <= from {
        return out;
    }
    if from <= 0.0 && to >= 1.0 {
        return path.clone();
    }
    let seg_len = |a: Point, b: Point| ((b.x - a.x).powi(2) + (b.y - a.y).powi(2)).sqrt();
    for (mut pts, closed) in path.flatten(0.02) {
        if pts.is_empty() {
            continue;
        }
        if closed {
            pts.push(pts[0]);
        }
        let total: f32 = pts.windows(2).map(|w| seg_len(w[0], w[1])).sum();
        if total <= 0.0 {
            // A dot: all or nothing.
            if to >= 1.0 {
                out.move_to(pts[0]);
                out.line_to(pts[0]);
            }
            continue;
        }
        let (a, b) = (from * total, to * total);
        let mut at = 0.0;
        let mut drawing = false;
        for w in pts.windows(2) {
            let l = seg_len(w[0], w[1]);
            let (s, e) = (at, at + l);
            at = e;
            if l <= 0.0 {
                continue;
            }
            if e < a || s > b {
                if drawing {
                    break;
                }
                continue;
            }
            let lerp = |t: f32| Point::new(w[0].x + (w[1].x - w[0].x) * t, w[0].y + (w[1].y - w[0].y) * t);
            if !drawing {
                out.move_to(lerp(((a - s) / l).clamp(0.0, 1.0)));
                drawing = true;
            }
            out.line_to(lerp(((b - s) / l).clamp(0.0, 1.0)));
        }
    }
    out
}

/// The stroke width, in grid units, at a font weight (100 ultralight to 900 black; 400 regular gives 2,
/// Tabler's own width).
pub fn stroke_width(weight: f32) -> f32 {
    const TABLE: [(f32, f32); 9] = [
        (100.0, 0.75),
        (200.0, 1.1),
        (300.0, 1.5),
        (400.0, 2.0),
        (500.0, 2.25),
        (600.0, 2.5),
        (700.0, 2.8),
        (800.0, 3.1),
        (900.0, 3.4),
    ];
    let w = weight.clamp(100.0, 900.0);
    for pair in TABLE.windows(2) {
        let ((w0, s0), (w1, s1)) = (pair[0], pair[1]);
        if w <= w1 {
            return s0 + (s1 - s0) * (w - w0) / (w1 - w0);
        }
    }
    TABLE[8].1
}

/// A symbol of the catalog.
#[derive(Clone, Debug)]
pub struct SymbolInfo {
    /// The name it is shown under: its SF Symbols name when it has one, else its Tabler name with dots.
    pub name: String,
    /// Every other name it answers to.
    pub aliases: Vec<String>,
    /// Its Tabler name.
    pub source: &'static str,
    pub category: &'static str,
    pub tags: Vec<&'static str>,
    /// Whether it has a drawn `.fill` version.
    pub has_fill: bool,
}

struct Entry {
    tabler: &'static str,
    category: &'static str,
    tags: &'static str,
    outline: &'static str,
    filled: &'static str,
}

#[derive(Default)]
struct Annotation {
    roles: Option<Vec<Role>>,
    pivots: Vec<(usize, Point)>,
    groups: Option<Vec<Option<u8>>>,
    variable: Vec<usize>,
    colors: Vec<(usize, Color)>,
}

struct Index {
    entries: Vec<Entry>,
    by_tabler: HashMap<&'static str, usize>,
    /// SF names, dotted Tabler names, Tabler names.
    by_name: HashMap<String, usize>,
    annotations: HashMap<&'static str, Annotation>,
    catalog: Vec<SymbolInfo>,
}

/// The dotted name of a Tabler icon: `brand-github` → `brand.github`, `bell-off` → `bell.slash`.
pub fn dotted_name(tabler: &str) -> String {
    let d = tabler.replace('-', ".");
    match d.strip_suffix(".off") {
        Some(base) => format!("{base}.slash"),
        None => d,
    }
}

pub(crate) fn color_named(name: &str) -> Option<Color> {
    Some(match name {
        "red" => Color::Red,
        "orange" => Color::Orange,
        "yellow" => Color::Yellow,
        "green" => Color::Green,
        "mint" => Color::rgb(0.0, 0.78, 0.745),
        "teal" => Color::Teal,
        "cyan" => Color::rgb(0.196, 0.678, 0.902),
        "blue" => Color::Blue,
        "indigo" => Color::Indigo,
        "purple" => Color::Purple,
        "pink" => Color::Pink,
        "brown" => Color::rgb(0.635, 0.518, 0.369),
        "gray" => Color::Gray,
        "white" => Color::White,
        "black" => Color::Black,
        _ => return None,
    })
}

fn parse_annotation(words: std::str::SplitWhitespace<'_>) -> Annotation {
    let mut a = Annotation::default();
    for w in words {
        let Some((key, value)) = w.split_once('=') else {
            continue;
        };
        match key {
            "roles" => {
                a.roles = Some(
                    value
                        .chars()
                        .map(|c| match c {
                            's' => Role::Secondary,
                            't' => Role::Tertiary,
                            _ => Role::Primary,
                        })
                        .collect(),
                )
            }
            "pivot" => {
                a.pivots = value
                    .split(',')
                    .filter_map(|item| {
                        let (i, at) = item.split_once('@')?;
                        let (x, y) = at.split_once(':')?;
                        Some((i.parse().ok()?, Point::new(x.parse().ok()?, y.parse().ok()?)))
                    })
                    .collect()
            }
            "groups" => a.groups = Some(value.chars().map(|c| c.to_digit(10).map(|d| d as u8)).collect()),
            "var" => a.variable = value.split(',').filter_map(|n| n.parse().ok()).collect(),
            "colors" => {
                a.colors = value
                    .split(',')
                    .filter_map(|pair| {
                        let (i, c) = pair.split_once(':')?;
                        Some((i.parse().ok()?, color_named(c)?))
                    })
                    .collect()
            }
            _ => {}
        }
    }
    a
}

fn index() -> &'static Index {
    static INDEX: OnceLock<Index> = OnceLock::new();
    INDEX.get_or_init(|| {
        let mut entries = Vec::new();
        let lines = TABLER.lines().chain(OWN.lines());
        for line in lines.filter(|l| !l.starts_with('#') && !l.is_empty()) {
            let mut f = line.split('\t');
            let mut next = || f.next().unwrap_or("");
            entries.push(Entry {
                tabler: next(),
                category: next(),
                tags: next(),
                outline: next(),
                filled: next(),
            });
        }
        entries.sort_by_key(|e: &Entry| e.tabler);
        let by_tabler: HashMap<&'static str, usize> =
            entries.iter().enumerate().map(|(i, e)| (e.tabler, i)).collect();
        let mut by_name = HashMap::new();
        let mut sf_of: Vec<Vec<String>> = vec![Vec::new(); entries.len()];
        for line in SF_NAMES.lines().filter(|l| !l.starts_with('#')) {
            let mut w = line.split_whitespace();
            let (Some(sf), Some(tabler)) = (w.next(), w.next()) else {
                continue;
            };
            if let Some(&i) = by_tabler.get(tabler) {
                by_name.insert(sf.to_owned(), i);
                sf_of[i].push(sf.to_owned());
            }
        }
        // Dotted names after SF names: an SF name keeps its meaning.
        for (i, e) in entries.iter().enumerate() {
            by_name.entry(dotted_name(e.tabler)).or_insert(i);
            by_name.entry(e.tabler.to_owned()).or_insert(i);
        }
        let mut annotations = HashMap::new();
        for line in ANNOTATIONS.lines().filter(|l| !l.starts_with('#')) {
            let mut w = line.split_whitespace();
            if let Some(name) = w.next() {
                annotations.insert(name, parse_annotation(w));
            }
        }
        let catalog = entries
            .iter()
            .enumerate()
            .map(|(i, e)| {
                let dotted = dotted_name(e.tabler);
                let dotted_free = by_name.get(&dotted) == Some(&i);
                let mut names = sf_of[i].clone();
                if dotted_free {
                    names.push(dotted);
                }
                if !names.contains(&e.tabler.to_owned()) {
                    names.push(e.tabler.to_owned());
                }
                let name = names.remove(0);
                SymbolInfo {
                    name,
                    aliases: names,
                    source: e.tabler,
                    category: e.category,
                    tags: e.tags.split(',').filter(|t| !t.is_empty()).collect(),
                    has_fill: !e.filled.is_empty(),
                }
            })
            .collect();
        Index {
            entries,
            by_tabler,
            by_name,
            annotations,
            catalog,
        }
    })
}

/// Every built-in symbol, in the order of their Tabler names.
pub fn catalog() -> &'static [SymbolInfo] {
    &index().catalog
}

/// The categories of the catalog, sorted.
pub fn categories() -> Vec<&'static str> {
    let mut c: Vec<&'static str> = catalog().iter().map(|s| s.category).collect();
    c.sort_unstable();
    c.dedup();
    c.retain(|c| !c.is_empty());
    c
}

/// The symbols that match `query` (in their names or keywords, case ignored), the best first: names
/// that start with it, then names that contain it, then keywords. A name with variants
/// (`bell.circle.fill`) that matches nothing finds its symbol (`bell`).
pub fn search(query: &str) -> Vec<&'static SymbolInfo> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return catalog().iter().collect();
    }
    let hits = search_words(&q);
    if !hits.is_empty() {
        return hits;
    }
    let mut base = q.as_str();
    while let Some((head, last)) = base.rsplit_once('.') {
        if Variants::from_keyword(last).is_none() || head.is_empty() {
            break;
        }
        base = head;
    }
    if base != q { search_words(base) } else { hits }
}

fn search_words(q: &str) -> Vec<&'static SymbolInfo> {
    let mut hits: Vec<(u8, &'static SymbolInfo)> = catalog()
        .iter()
        .filter_map(|s| {
            let names = std::iter::once(&s.name).chain(&s.aliases);
            let rank = if names.clone().any(|n| n.starts_with(q)) {
                0
            } else if names.clone().any(|n| n.contains(q)) {
                1
            } else if s.tags.iter().any(|t| t.to_lowercase().contains(q)) {
                2
            } else {
                return None;
            };
            Some((rank, s))
        })
        .collect();
    hits.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.name.cmp(&b.1.name)));
    hits.into_iter().map(|(_, s)| s).collect()
}

fn customs() -> &'static RwLock<HashMap<String, Arc<Glyph>>> {
    static CUSTOM: OnceLock<RwLock<HashMap<String, Arc<Glyph>>>> = OnceLock::new();
    CUSTOM.get_or_init(Default::default)
}

/// The symbols already built, by name and variants.
type Cache = Mutex<HashMap<(String, Variants), Option<Arc<Glyph>>>>;

fn cache() -> &'static Cache {
    static CACHE: OnceLock<Cache> = OnceLock::new();
    CACHE.get_or_init(Default::default)
}

/// Adds a symbol of the app under `name` (it wins over a built-in one of the same name). Its variants
/// (`.circle`, `.slash`…) are drawn around it.
pub fn register(name: &str, glyph: Glyph) {
    customs()
        .write()
        .unwrap_or_else(|e| e.into_inner())
        .insert(name.to_owned(), Arc::new(glyph));
    forget(|n| n == name);
}

fn custom_infos() -> &'static RwLock<HashMap<String, CustomSymbol>> {
    static INFOS: OnceLock<RwLock<HashMap<String, CustomSymbol>>> = OnceLock::new();
    INFOS.get_or_init(Default::default)
}

/// Adds a custom symbol under its name, or replaces the custom symbol of that name. A name of a built-in
/// symbol is refused: custom symbols never hide them.
pub fn register_symbol(symbol: CustomSymbol) -> Result<(), String> {
    if index().by_name.contains_key(symbol.name.as_str()) {
        return Err(format!("`{}` is the name of a built-in symbol", symbol.name));
    }
    if symbol.glyph.layers.is_empty() {
        return Err(format!("`{}` has no layer", symbol.name));
    }
    register(&symbol.name, symbol.glyph.clone());
    custom_infos()
        .write()
        .unwrap_or_else(|e| e.into_inner())
        .insert(symbol.name.clone(), symbol);
    Ok(())
}

/// The settings of built-in symbols, by their drawing (entry, filled).
fn settings_map() -> &'static RwLock<HashMap<(usize, bool), SymbolSettings>> {
    static SETTINGS: OnceLock<RwLock<HashMap<(usize, bool), SymbolSettings>>> = OnceLock::new();
    SETTINGS.get_or_init(Default::default)
}

/// The drawing of a built-in symbol a name means: `bell` the outlined one, `bell.fill` the filled one.
fn builtin_drawing(name: &str) -> Option<(usize, bool)> {
    let ix = index();
    if let Some(&i) = ix.by_name.get(name) {
        return Some((i, false));
    }
    let head = name.strip_suffix(".fill")?;
    let &i = ix.by_name.get(head)?;
    (!ix.entries[i].filled.is_empty()).then_some((i, true))
}

/// A built-in symbol as Veka draws it, without the settings an app gave it (`bell`, `bell.fill`).
pub fn builtin_glyph(name: &str) -> Option<Glyph> {
    builtin_drawing(name).map(|(i, filled)| load(i, filled))
}

/// Sets the animation settings of a built-in symbol's layers (pivot, group, role, color, variable place,
/// knockout), replacing those set before. They follow it in its variants. An unknown name, or a layer
/// it does not have, is refused.
pub fn register_settings(settings: SymbolSettings) -> Result<(), String> {
    let (i, filled) = builtin_drawing(&settings.name)
        .ok_or_else(|| format!("`{}` is not a built-in symbol", settings.name))?;
    let layers = load(i, filled).layers.len();
    if let Some((n, _)) = settings.layers.iter().find(|(n, _)| *n >= layers) {
        return Err(format!("`{}` has no layer {n} (it has {layers})", settings.name));
    }
    settings_map()
        .write()
        .unwrap_or_else(|e| e.into_inner())
        .insert((i, filled), settings);
    forget(|n| index().by_name.get(n) == Some(&i));
    Ok(())
}

/// Removes the settings of a built-in symbol: it moves as Veka draws it again.
pub fn unregister_settings(name: &str) {
    if let Some(key) = builtin_drawing(name)
        && settings_map()
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&key)
            .is_some()
    {
        forget(|n| index().by_name.get(n) == Some(&key.0));
    }
}

/// The settings of a built-in symbol, if an app gave it some.
pub fn settings_of(name: &str) -> Option<SymbolSettings> {
    let key = builtin_drawing(name)?;
    settings_map()
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .get(&key)
        .cloned()
}

/// Removes a custom symbol (added by [`register_symbol`], a file or a folder).
pub fn unregister_symbol(name: &str) {
    if custom_infos()
        .write()
        .unwrap_or_else(|e| e.into_inner())
        .remove(name)
        .is_some()
    {
        customs().write().unwrap_or_else(|e| e.into_inner()).remove(name);
        forget(|n| n == name);
    }
}

/// The custom symbols added so far, by name.
pub fn custom_symbols() -> Vec<CustomSymbol> {
    let mut v: Vec<CustomSymbol> = custom_infos()
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .values()
        .cloned()
        .collect();
    v.sort_by(|a, b| a.name.cmp(&b.name));
    v
}

/// Drops the built symbols whose name, or its head without variant words (`bell` of `bell.circle.fill`),
/// `changed` says changed; the others stay as they were built.
fn forget(changed: impl Fn(&str) -> bool) {
    let mut cache = cache().lock().unwrap_or_else(|e| e.into_inner());
    cache.retain(|(name, _), _| {
        let mut head = name.as_str();
        loop {
            if changed(head) {
                return false;
            }
            match head.rsplit_once('.') {
                Some((h, last)) if Variants::from_keyword(last).is_some() => head = h,
                _ => return true,
            }
        }
    });
}

#[derive(Clone)]
enum Source {
    Builtin(usize),
    Custom(Arc<Glyph>),
}

fn find(name: &str) -> Option<Source> {
    if let Some(g) = customs().read().unwrap_or_else(|e| e.into_inner()).get(name) {
        return Some(Source::Custom(g.clone()));
    }
    index().by_name.get(name).map(|&i| Source::Builtin(i))
}

/// The symbol a name means: the whole name, else the name without its last variant words
/// (`bell.slash.fill` is `bell` with `.slash` and `.fill`).
fn resolve(name: &str, variants: Variants) -> Option<(Source, Variants)> {
    if let Some(s) = find(name) {
        return Some((s, variants));
    }
    let (head, last) = name.rsplit_once('.')?;
    resolve(head, variants | Variants::from_keyword(last)?)
}

/// Whether `name` is a symbol (built-in or registered).
pub fn exists(name: &str) -> bool {
    resolve(name, Variants::NONE).is_some()
}

/// The symbol `name` with `variants` added to those of its name, ready to draw; `None` for an unknown
/// name.
pub fn glyph(name: &str, variants: Variants) -> Option<Arc<Glyph>> {
    // `bell.slash` is also the dotted name of Tabler's `bell-off`: the slash is drawn over the symbol
    // itself instead, as in SF Symbols, so that every crossed-out symbol looks the same and keeps the
    // layers of the plain one (Magic Replace draws only the slash).
    let (mut head, mut v) = (name, variants);
    while let Some((h, last)) = head.rsplit_once('.') {
        match Variants::from_keyword(last) {
            Some(k) if exists(h) => {
                v |= k;
                head = h;
            }
            _ => break,
        }
    }
    if v.contains(Variants::SLASH) {
        cached(head, v | Variants::DRAWN_SLASH)
    } else {
        cached(name, variants)
    }
}

fn cached(name: &str, variants: Variants) -> Option<Arc<Glyph>> {
    let key = (name.to_owned(), variants);
    if let Some(g) = cache().lock().unwrap_or_else(|e| e.into_inner()).get(&key) {
        return g.clone();
    }
    let g = resolve(name, variants).map(|(source, v)| Arc::new(build(source, v)));
    // Built at the same time on another thread: the first one kept stays the one for everybody.
    cache()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .entry(key)
        .or_insert(g)
        .clone()
}

fn build(source: Source, mut v: Variants) -> Glyph {
    let drawn_slash = v.contains(Variants::DRAWN_SLASH);
    v = v - Variants::DRAWN_SLASH;
    let mut glyph = match source {
        Source::Custom(g) => (*g).clone(),
        Source::Builtin(mut i) => {
            let ix = index();
            let named = |n: String| ix.by_tabler.get(n.as_str()).copied();
            if v.contains(Variants::SLASH)
                && !drawn_slash
                && let Some(j) = named(format!("{}-off", ix.entries[i].tabler))
            {
                i = j;
                v = v - Variants::SLASH;
            }
            let enclosures: [(Variants, &[&str]); 2] = [
                (Variants::CIRCLE, &["circle-"]),
                (Variants::SQUARE, &["square-rounded-", "square-"]),
            ];
            for (flag, prefixes) in enclosures {
                if v.contains(flag)
                    && let Some(j) = prefixes
                        .iter()
                        .find_map(|p| named(format!("{p}{}", ix.entries[i].tabler)))
                {
                    i = j;
                    v = v - flag;
                }
            }
            let filled = v.contains(Variants::FILL) && !ix.entries[i].filled.is_empty();
            let enclosed = [Variants::CIRCLE, Variants::SQUARE, Variants::RECTANGLE]
                .iter()
                .any(|e| v.contains(*e));
            if filled && !enclosed {
                v = v - Variants::FILL;
            }
            let mut g = load(i, filled);
            if let Some(s) = settings_map()
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .get(&(i, filled))
            {
                for (n, l) in &s.layers {
                    if let Some(layer) = g.layers.get_mut(*n) {
                        l.apply(layer);
                    }
                }
            }
            g
        }
    };
    for (flag, kind) in [
        (Variants::CIRCLE, Enclosure::Circle),
        (Variants::SQUARE, Enclosure::Square),
        (Variants::RECTANGLE, Enclosure::Rectangle),
    ] {
        if v.contains(flag) {
            glyph = enclosed(glyph, kind, v.contains(Variants::FILL));
            break;
        }
    }
    // Over the enclosure too: inside it, the gap would be as wide as the shrunk symbol.
    if v.contains(Variants::SLASH) {
        glyph = slashed(glyph);
    }
    glyph
}

/// A built-in symbol, outlined or filled.
fn load(i: usize, filled: bool) -> Glyph {
    let ix = index();
    let e = &ix.entries[i];
    let data = if filled { e.filled } else { e.outline };
    let mut layers: Vec<Layer> = data
        .split('|')
        .filter(|d| !d.is_empty())
        .map(|d| {
            let (style, d) = match d.as_bytes()[0] {
                b'F' => (LayerStyle::Fill, &d[1..]),
                b'B' => (LayerStyle::FillAndStroke, &d[1..]),
                b'G' => (LayerStyle::Gap { extra: 0.2 }, &d[1..]),
                _ => (LayerStyle::Stroke, d),
            };
            let cut = matches!(style, LayerStyle::Gap { .. });
            let style = if filled && !cut { LayerStyle::Fill } else { style };
            Layer {
                path: Arc::new(parse_path(d).unwrap_or_default()),
                style,
                role: Role::Primary,
                variable: None,
                color: None,
                knockout: false,
                pivot: None,
                group: None,
                masters: Vec::new(),
                thickness: 1.0,
            }
        })
        .collect();
    default_roles(&mut layers);
    if !filled && e.tabler.ends_with("-cog") {
        // The gear of a badge is six rays around a ring, in a quarter of the grid: at full width they make
        // one blot.
        for l in &mut layers {
            let b = l.path.bounds();
            if b.x() > 13.0 && b.y() > 13.0 && b.width() < 5.0 && b.height() < 5.0 {
                l.thickness = 0.8;
            }
        }
    }
    if let Some(a) = ix.annotations.get(e.tabler) {
        // With a badge (a cut, then its dot), both drawings have the same layers.
        if filled && !layers.iter().any(|l| matches!(l.style, LayerStyle::Gap { .. })) {
            // The filled drawing has its own layers: the colors of the outline's first layers.
            let first = a.colors.iter().map(|&(_, c)| c).next();
            for (k, l) in layers.iter_mut().enumerate() {
                l.color = a.colors.iter().find(|(i, _)| *i == k).map(|&(_, c)| c).or(first);
            }
        } else {
            if let Some(roles) = &a.roles {
                for (l, r) in layers.iter_mut().zip(roles) {
                    l.role = *r;
                }
            }
            for (order, &k) in a.variable.iter().enumerate() {
                if let Some(l) = layers.get_mut(k) {
                    l.variable = Some(order as u8);
                }
            }
            for &(k, c) in &a.colors {
                if let Some(l) = layers.get_mut(k) {
                    l.color = Some(c);
                }
            }
            for &(k, at) in &a.pivots {
                if let Some(l) = layers.get_mut(k) {
                    l.pivot = Some(at);
                }
            }
            if let Some(groups) = &a.groups {
                for (l, g) in layers.iter_mut().zip(groups) {
                    l.group = *g;
                }
            }
        }
    }
    Glyph { layers }
}

/// Whether the path's first subpath ends where it started (a circle, a square).
fn is_closed(path: &Path) -> bool {
    let first = match path.elements.first() {
        Some(PathEl::MoveTo(p)) => *p,
        _ => return false,
    };
    let mut last = first;
    for e in &path.elements[1..] {
        match *e {
            PathEl::MoveTo(_) => break,
            PathEl::Close => return true,
            PathEl::LineTo(p) | PathEl::QuadTo(_, p) | PathEl::CubicTo(_, _, p) => last = p,
        }
    }
    (last.x - first.x).abs() < 0.1 && (last.y - first.y).abs() < 0.1
}

/// The default roles of a symbol's layers: a closed layer around all the others (a circle or square of
/// at least two thirds of the grid) is secondary; else the layers much smaller than the biggest (less
/// than half its area: the waves of a speaker, the clapper of a bell) are secondary.
fn default_roles(layers: &mut [Layer]) {
    if layers.len() < 2 {
        return;
    }
    let bounds: Vec<Rect> = layers.iter().map(|l| l.path.bounds()).collect();
    for (i, b) in bounds.iter().enumerate() {
        let big = b.width() >= 16.0 && b.height() >= 16.0 && is_closed(&layers[i].path);
        let around_all = bounds.iter().enumerate().all(|(j, o)| {
            j == i
                || (o.x() >= b.x() - 0.5
                    && o.y() >= b.y() - 0.5
                    && o.x() + o.width() <= b.x() + b.width() + 0.5
                    && o.y() + o.height() <= b.y() + b.height() + 0.5)
        });
        if big && around_all {
            layers[i].role = Role::Secondary;
            return;
        }
    }
    // A line counts as one unit wide (its stroke).
    let area = |b: &Rect| (b.width() + 1.0) * (b.height() + 1.0);
    let biggest = bounds.iter().map(area).fold(0.0, f32::max);
    for (l, b) in layers.iter_mut().zip(&bounds) {
        if area(b) < biggest * 0.5 {
            l.role = Role::Secondary;
        }
    }
}

#[derive(Clone, Copy)]
enum Enclosure {
    Circle,
    Square,
    Rectangle,
}

/// The symbol, smaller, in a circle, square or rectangle; filled: the shape is filled and the symbol cut
/// out of it.
fn enclosed(glyph: Glyph, kind: Enclosure, filled: bool) -> Glyph {
    let c = GRID * 0.5;
    let k = match kind {
        Enclosure::Rectangle => 0.5,
        _ => 0.6,
    };
    let inner = glyph.map(|p| Point::new(c + (p.x - c) * k, c + (p.y - c) * k));
    let shape = match kind {
        Enclosure::Circle => Path::circle(Point::new(c, c), 9.0),
        Enclosure::Square => Path::rounded_rect(Rect::new(3.0, 3.0, 18.0, 18.0), 4.0),
        Enclosure::Rectangle => Path::rounded_rect(Rect::new(1.5, 5.0, 21.0, 14.0), 3.5),
    };
    let mut layers = vec![Layer {
        path: Arc::new(shape),
        style: if filled {
            LayerStyle::FillAndStroke
        } else {
            LayerStyle::Stroke
        },
        role: Role::Secondary,
        variable: None,
        color: None,
        knockout: false,
        pivot: None,
        group: None,
        masters: Vec::new(),
        thickness: 1.0,
    }];
    layers.extend(inner.layers.into_iter().map(|l| Layer {
        knockout: filled,
        // Smaller, it is drawn finer too: at full width its lines would touch.
        thickness: l.thickness * 0.75,
        role: if l.role == Role::Secondary {
            Role::Tertiary
        } else {
            l.role
        },
        ..l
    }));
    Glyph { layers }
}

/// The symbol crossed out from its top left to its bottom right, with a gap along the slash.
fn slashed(mut glyph: Glyph) -> Glyph {
    let line = Arc::new(Path::line(Point::new(3.0, 3.0), Point::new(21.0, 21.0)));
    // The gap is along the line itself: the same space on both of its sides.
    let gap = line.clone();
    glyph.layers.push(Layer {
        path: gap,
        style: LayerStyle::Gap { extra: 1.2 },
        role: Role::Primary,
        variable: None,
        color: None,
        knockout: false,
        pivot: None,
        group: None,
        masters: Vec::new(),
        thickness: 1.0,
    });
    glyph.layers.push(Layer {
        path: line,
        style: LayerStyle::Stroke,
        role: Role::Primary,
        variable: None,
        color: None,
        knockout: false,
        pivot: None,
        group: None,
        masters: Vec::new(),
        thickness: 1.0,
    });
    glyph
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_builtin_reads() {
        for (i, e) in index().entries.iter().enumerate() {
            for (style, data) in [("outline", e.outline), ("filled", e.filled)] {
                for d in data.split('|').filter(|d| !d.is_empty()) {
                    let d = d.trim_start_matches(['F', 'B', 'G']);
                    parse_path(d).unwrap_or_else(|err| panic!("{} ({style}): {err}", e.tabler));
                }
            }
            assert!(
                !load(i, false).layers.is_empty() || !e.filled.is_empty(),
                "{}",
                e.tabler
            );
        }
        assert!(index().entries.len() > 5000);
    }

    #[test]
    fn every_stroke_stays_around_its_line() {
        use veka_foundation::Transform2D;
        use veka_graphics::{LineCap, LineJoin, StrokeStyle, stroke_mesh};
        let k = 20.0 / GRID;
        let style = StrokeStyle::new(2.0).cap(LineCap::Round).join(LineJoin::Round);
        for (i, e) in index().entries.iter().enumerate() {
            for l in load(i, false).layers {
                let b = l.path.bounds();
                // Half the stroke, half a pixel, and what a curve bulges out of its flattened bounds.
                let m = k + 0.5 + 0.3;
                for v in stroke_mesh(&l.path, &style, &Transform2D::scale(k, k))
                    .mesh
                    .vertices
                {
                    let [x, y] = v.position;
                    assert!(
                        x >= b.x() * k - m
                            && x <= b.max_x() * k + m
                            && y >= b.y() * k - m
                            && y <= b.max_y() * k + m,
                        "{}: {x} {y} around {b:?}",
                        e.tabler
                    );
                }
            }
        }
    }

    /// The pixels in the middle of `path`'s stroke, `width` pixels wide, that its triangles leave empty.
    fn holes(path: &Path, width: f32, k: f32) -> Vec<(usize, usize)> {
        use veka_foundation::Transform2D;
        use veka_graphics::{LineCap, LineJoin, StrokeStyle, stroke_mesh};
        let style = StrokeStyle::new(width / k)
            .cap(LineCap::Round)
            .join(LineJoin::Round);
        // A margin of 5 units around the grid, for the few symbols that leave it.
        let t = Transform2D::scale(k, k).then(&Transform2D::translation(5.0 * k, 5.0 * k));
        let side = (34.0 * k).ceil() as usize;
        let range = |lo: f32, hi: f32| {
            let first = (lo - 0.5).ceil().max(0.0) as usize;
            first..((hi - 0.5).floor() + 1.0).clamp(first as f32, side as f32) as usize
        };
        let mesh = stroke_mesh(path, &style, &t).mesh;
        let mut got = vec![0.0f32; side * side];
        for tri in mesh.indices.chunks(3) {
            // As a GPU does: corners on a grid of 1/256 pixel, and a pixel on an edge belongs to one side
            // only, so that a crack between two triangles shows.
            let [a, mut b, mut c] = [0, 1, 2].map(|i| mesh.vertices[tri[i] as usize]);
            let at = |v: &veka_graphics::PathVertex| v.position.map(|p| (p * 256.0).round() as i64);
            let cross = |p: [i64; 2], q: [i64; 2], r: [i64; 2]| {
                (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
            };
            if cross(at(&a), at(&b), at(&c)) < 0 {
                std::mem::swap(&mut b, &mut c);
            }
            let (pa, pb, pc) = (at(&a), at(&b), at(&c));
            let area = cross(pa, pb, pc);
            if area == 0 {
                continue;
            }
            // Top and left edges own the pixels on them.
            let owns = |p: [i64; 2], q: [i64; 2]| q[1] < p[1] || (q[1] == p[1] && q[0] > p[0]);
            let [xs, ys] = [0, 1].map(|i| {
                range(
                    pa[i].min(pb[i]).min(pc[i]) as f32 / 256.0,
                    pa[i].max(pb[i]).max(pc[i]) as f32 / 256.0,
                )
            });
            for y in ys {
                for x in xs.clone() {
                    let p = [x as i64 * 256 + 128, y as i64 * 256 + 128];
                    let (u, v, w) = (cross(pb, pc, p), cross(pc, pa, p), cross(pa, pb, p));
                    if [(u, pb, pc), (v, pc, pa), (w, pa, pb)]
                        .iter()
                        .any(|&(e, p, q)| e < 0 || (e == 0 && !owns(p, q)))
                    {
                        continue;
                    }
                    let [u, v, w] = [u, v, w].map(|e| e as f32 / area as f32);
                    let s = a.coverage[0] * u + b.coverage[0] * v + c.coverage[0] * w;
                    let cover = ((1.0 - s.abs()) * a.coverage[1]).clamp(0.0, 1.0);
                    let at = &mut got[y * side + x];
                    *at = at.max(cover);
                }
            }
        }
        let mut out = Vec::new();
        let near = width * 0.5 - 0.7;
        for (mut pts, closed) in path.flatten(0.05 / k) {
            if closed {
                pts.push(pts[0]);
            }
            for w in pts.windows(2) {
                let (a, b) = (t.apply(w[0]), t.apply(w[1]));
                let d = Point::new(b.x - a.x, b.y - a.y);
                let l2 = (d.x * d.x + d.y * d.y).max(1e-9);
                for y in range(a.y.min(b.y) - near, a.y.max(b.y) + near) {
                    for x in range(a.x.min(b.x) - near, a.x.max(b.x) + near) {
                        if got[y * side + x] > 0.6 {
                            continue;
                        }
                        let p = Point::new(x as f32 + 0.5 - a.x, y as f32 + 0.5 - a.y);
                        let at = ((p.x * d.x + p.y * d.y) / l2).clamp(0.0, 1.0);
                        if (p.x - d.x * at).hypot(p.y - d.y * at) < near && !out.contains(&(x, y)) {
                            out.push((x, y));
                        }
                    }
                }
            }
        }
        out
    }

    #[test]
    fn no_stroke_has_holes() {
        // Every symbol about 100 pixels wide, then a part of them at the sizes of text and icons.
        let mut bad = Vec::new();
        for (i, e) in index().entries.iter().enumerate() {
            let sizes = [
                (102.0f32, 400.0),
                (20.0, 400.0),
                (41.0, 600.0),
                (64.0, 900.0),
                (150.0, 500.0),
            ];
            for (n, (side, weight)) in sizes.into_iter().enumerate() {
                if n > 0 && (i + n) % 8 != 0 && e.tabler != "settings" {
                    continue;
                }
                let k = side / GRID;
                for l in load(i, false).layers {
                    let found = holes(&l.path, stroke_width(weight) * k, k);
                    if !found.is_empty() {
                        bad.push(format!("{} at {side}: {found:?}", e.tabler));
                    }
                }
            }
        }
        assert!(
            bad.is_empty(),
            "{} strokes: {:#?}",
            bad.len(),
            &bad[..bad.len().min(12)]
        );
    }

    #[test]
    fn every_sf_name_and_annotation_points_to_a_symbol() {
        let ix = index();
        for line in SF_NAMES
            .lines()
            .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        {
            let tabler = line.split_whitespace().nth(1).expect("two words");
            assert!(
                ix.by_tabler.contains_key(tabler),
                "sf_names.txt: unknown `{tabler}`"
            );
        }
        for (name, a) in &ix.annotations {
            let i = *ix
                .by_tabler
                .get(name)
                .unwrap_or_else(|| panic!("annotations.txt: unknown `{name}`"));
            let n = load(i, false).layers.len();
            if let Some(r) = &a.roles {
                assert_eq!(r.len(), n, "annotations.txt: `{name}` has {n} layers");
            }
            if let Some(g) = &a.groups {
                assert_eq!(g.len(), n, "annotations.txt: `{name}` has {n} layers");
            }
            for k in a
                .variable
                .iter()
                .chain(a.colors.iter().map(|(k, _)| k))
                .chain(a.pivots.iter().map(|(k, _)| k))
            {
                assert!(*k < n, "annotations.txt: `{name}` has no layer {k}");
            }
        }
    }

    #[test]
    fn names_resolve_with_their_variants() {
        assert!(exists("star") && exists("star.fill") && exists("gearshape"));
        assert!(exists("brand.github") && exists("brand-github"));
        assert!(!exists("no.such.symbol"));
        // `bell.fill`: Tabler's `bell`, filled; `bell.slash`: the bell, with a slash drawn over it.
        let g = glyph("bell.fill", Variants::NONE).unwrap();
        assert!(g.layers.iter().all(|l| l.style == LayerStyle::Fill), "{g:?}");
        let g = glyph("bell.slash", Variants::NONE).unwrap();
        assert!(g.has_cuts(), "{g:?}");
        // Its clapper, much smaller than the bell, is secondary.
        assert!(g.layers.iter().any(|l| l.role == Role::Secondary));
        assert!(g.layers.iter().any(|l| l.role == Role::Primary));
        // `checkmark.circle` is Tabler's own `circle-check`: no drawn enclosure.
        let g = glyph("checkmark.circle", Variants::NONE).unwrap();
        assert_eq!(g.layers.len(), 2);
        assert_eq!(g.layers[0].role, Role::Secondary);
        // A variant Tabler does not draw is made: the slash and its gap.
        let g = glyph("brand.github", Variants::SLASH).unwrap();
        assert!(g.has_cuts());
        let g = glyph("airplane", Variants::RECTANGLE | Variants::FILL).unwrap();
        assert_eq!(g.layers[0].style, LayerStyle::FillAndStroke);
        assert!(g.layers[1..].iter().all(|l| l.knockout));
    }

    #[test]
    fn badges_are_dots() {
        for name in [
            "bell.badge",
            "bell.badge.fill",
            "envelope.badge",
            "envelope.badge.fill",
        ] {
            let g = glyph(name, Variants::NONE).unwrap();
            let [.., cut, dot] = g.layers.as_slice() else {
                panic!("{name}: {g:?}")
            };
            assert!(matches!(cut.style, LayerStyle::Gap { .. }), "{name}");
            assert_eq!(
                (dot.style, dot.color),
                (LayerStyle::Fill, Some(Color::Red)),
                "{name}"
            );
            assert!(
                g.layers[..g.layers.len() - 1].iter().all(|l| l.color.is_none()),
                "{name}"
            );
        }
    }

    #[test]
    fn a_drawn_slash_keeps_the_symbol_s_layers() {
        let bell = glyph("bell", Variants::NONE).unwrap();
        let slashed = glyph("bell.slash", Variants::NONE).unwrap();
        assert!(slashed.has_cuts());
        assert_eq!(slashed.layers.len(), bell.layers.len() + 2);
        assert!(
            bell.layers
                .iter()
                .zip(&slashed.layers)
                .all(|(a, b)| a.path == b.path)
        );
        assert!(Arc::ptr_eq(
            &glyph("bell", Variants::SLASH).unwrap(),
            &glyph("bell.slash", Variants::NONE).unwrap()
        ));
    }

    #[test]
    fn variable_layers_and_colors() {
        let wifi = glyph("wifi", Variants::NONE).unwrap();
        assert_eq!(wifi.variable_layers(), 3);
        let heart = glyph("heart.fill", Variants::NONE).unwrap();
        assert_eq!(heart.layers[0].color, Some(Color::Red));
    }

    #[test]
    fn variants_by_name() {
        assert_eq!(
            Variants::from_name("circle.fill"),
            Some(Variants::CIRCLE | Variants::FILL)
        );
        assert_eq!((Variants::FILL | Variants::SLASH).name(), "slash.fill");
        assert_eq!(Variants::NONE.name(), "none");
        assert_eq!(Variants::from_name("sparkly"), None);
    }

    #[test]
    fn search_ranks_names_first() {
        let hits = search("trash");
        assert_eq!(hits[0].name, "trash");
        assert!(search("poubelle").is_empty() || !search("delete").is_empty());
        assert!(!search("delete").is_empty());
        // A name with variants finds its symbol.
        assert_eq!(search("bell.circle.fill")[0].name, "bell");
        assert_eq!(search("airplane.square.fill")[0].name, "airplane");
    }

    #[test]
    fn weights_and_trim() {
        assert_eq!(stroke_width(400.0), 2.0);
        assert!(stroke_width(100.0) < stroke_width(300.0) && stroke_width(900.0) > stroke_width(700.0));
        let line = Path::line(Point::new(0.0, 0.0), Point::new(10.0, 0.0));
        let half = trim_path(&line, 0.0, 0.5);
        assert!((half.bounds().width() - 5.0).abs() < 1e-3);
        assert!(trim_path(&line, 0.5, 0.5).is_empty());
    }

    #[test]
    fn registered_symbols_win() {
        let mut p = Path::new();
        p.move_to(Point::new(2.0, 2.0)).line_to(Point::new(22.0, 22.0));
        register(
            "test.custom.diagonal",
            Glyph {
                layers: vec![Layer {
                    path: Arc::new(p),
                    style: LayerStyle::Stroke,
                    role: Role::Primary,
                    variable: None,
                    color: None,
                    knockout: false,
                    pivot: None,
                    group: None,
                    masters: Vec::new(),
                    thickness: 1.0,
                }],
            },
        );
        let g = glyph("test.custom.diagonal.circle", Variants::NONE).unwrap();
        assert_eq!(g.layers.len(), 2);
    }
}

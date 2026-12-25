//! The custom symbol template of SF Symbols: an SVG with a symbol drawn at several weights (at least
//! Ultralight, Regular and Black, in the Small scale), that Veka reads as one symbol drawn between them
//! at any weight ([`import_template`]), and writes from any symbol ([`to_template`]).
//!
//! A template holds a group `Symbols` with a group for each drawing (`Ultralight-S`, `Regular-S`,
//! `Black-S`…), and a group `Guides` with the baseline and cap line of each scale (`Baseline-S`,
//! `Capline-S`) and the margins of each drawing (`left-margin-Regular-S`). The paths of each drawing come
//! in the same order, each with the same points as its regular one. Their classes say their layer and its
//! role and color: `hierarchical-0:secondary`, `multicolor-0:systemRedColor`, `monochrome-0`.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::Arc;

use veka_foundation::{Color, Point, Rect};
use veka_graphics::Path;

use crate::custom::{Affine, Tag, shape, tags, transform};
use crate::{CustomSymbol, GRID, Glyph, Layer, LayerStyle, Role, compatible, map_path, path_to_svg};

/// The height of the cap line above the baseline, on the grid of 24: an SF Symbols drawing as tall as
/// a capital letter is 15 units tall in Veka (a circle a bit taller than capitals is about the 18 units
/// of a built-in circle).
const CAP_UNITS: f32 = 15.0;
/// Apple's template: the baseline and cap line of the Small scale, and the cap height.
const BASELINE_S: f32 = 696.0;
const CAPLINE_S: f32 = 625.541;
/// The drawings a written template holds, as SF Symbols asks at least.
const WRITTEN: [f32; 3] = [100.0, 400.0, 900.0];

/// The weight of a drawing's group: `Black-S` is 900. Only the Small scale is read.
fn weight_of_group(id: &str) -> Option<f32> {
    let (name, scale) = id.split_once('-')?;
    if scale != "S" {
        return None;
    }
    crate::weight_named(&name.to_ascii_lowercase())
}

/// Whether `svg` is a template of SF Symbols (it has a drawing's group, as `Regular-S`).
pub fn is_template(svg: &str) -> bool {
    tags(svg)
        .iter()
        .any(|t| t.name == "g" && !t.closing && t.attr("id").is_some_and(|id| weight_of_group(id).is_some()))
}

/// What the classes of a template's path say: its layer, role and color.
#[derive(Default)]
struct Classes {
    index: Option<u32>,
    role: Option<Role>,
    color: Option<Color>,
}

/// `systemRedColor` is red; `tintColor` (the foreground) and unknown names are none.
fn system_color(name: &str) -> Option<Color> {
    let n = name.strip_prefix("system").unwrap_or(name);
    let n = n.strip_suffix("Color").unwrap_or(n);
    crate::color_named(&n.to_ascii_lowercase()).filter(|_| n != "tint")
}

fn classes(class: Option<&str>) -> Classes {
    let mut c = Classes::default();
    for word in class.unwrap_or("").split_whitespace() {
        let (key, value) = word.split_once(':').unwrap_or((word, ""));
        let Some((kind, index)) = key.rsplit_once('-') else {
            continue;
        };
        let Ok(index) = index.parse::<u32>() else {
            continue;
        };
        match kind {
            "hierarchical" => {
                c.index.get_or_insert(index);
                c.role = match value {
                    "primary" => Some(Role::Primary),
                    "secondary" => Some(Role::Secondary),
                    "tertiary" => Some(Role::Tertiary),
                    _ => c.role,
                };
            }
            "multicolor" => {
                c.index.get_or_insert(index);
                c.color = system_color(value);
            }
            "monochrome" => {
                c.index.get_or_insert(index);
            }
            _ => {}
        }
    }
    c
}

/// A path of a drawing, on the template.
struct Drawn {
    class: Option<String>,
    path: Path,
}

/// Reads a template of SF Symbols as a custom symbol named `name`: each drawing (`Ultralight-S`,
/// `Regular-S`, `Black-S` and any other weight of the Small scale) is a drawing of the symbol at its
/// weight ([`Layer::masters`]), Regular giving the paths. The paths with the same layer in their classes
/// make a layer, with its role and color; a path without one is a layer of its own. Refused: a template
/// without Regular, or whose drawings do not have the same points as the regular one.
pub fn import_template(name: &str, svg: &str) -> Result<CustomSymbol, String> {
    let tags = tags(svg);
    const HIDDEN: [&str; 7] = ["defs", "clipPath", "mask", "symbol", "title", "desc", "metadata"];
    // The open groups: their transform and, for a drawing's group, its weight.
    let mut stack: Vec<(Affine, Option<f32>)> = vec![(Affine::IDENTITY, None)];
    let mut hidden = 0usize;
    let mut drawings: Vec<(f32, Vec<Drawn>)> = Vec::new();
    let mut guides: HashMap<String, Rect> = HashMap::new();
    for t in &tags {
        if HIDDEN.contains(&t.name.as_str()) {
            if t.closing {
                hidden = hidden.saturating_sub(1);
            } else if !t.self_closing {
                hidden += 1;
            }
            continue;
        }
        if hidden > 0 || t.name == "svg" {
            continue;
        }
        let (parent, weight) = stack.last().copied().unwrap_or((Affine::IDENTITY, None));
        let own = |t: &Tag| {
            t.attr("transform")
                .map_or(Affine::IDENTITY, transform)
                .then(parent)
        };
        if t.name == "g" {
            if t.closing {
                if stack.len() > 1 {
                    stack.pop();
                }
            } else if !t.self_closing {
                let w = t.attr("id").and_then(weight_of_group).or(weight);
                stack.push((own(t), w));
            }
            continue;
        }
        let Some(path) = shape(t) else { continue };
        let a = own(t);
        let path = map_path(&path, |q| a.apply(q));
        if let Some(id) = t.attr("id")
            && (id.ends_with("-S") || id.starts_with("left-margin") || id.starts_with("right-margin"))
            && weight.is_none()
        {
            guides.insert(id.to_string(), path.bounds());
            continue;
        }
        let Some(w) = weight else { continue };
        let drawn = Drawn {
            class: t.attr("class").map(str::to_string),
            path,
        };
        match drawings.iter_mut().find(|(dw, _)| *dw == w) {
            Some((_, list)) => list.push(drawn),
            None => drawings.push((w, vec![drawn])),
        }
    }
    let Some(regular) = drawings.iter().position(|(w, _)| *w == 400.0) else {
        return Err("the template has no Regular-S drawing".into());
    };
    let (_, regular) = drawings.remove(regular);
    if regular.is_empty() {
        return Err("the Regular-S drawing is empty".into());
    }
    let title = |w: f32| {
        let n = crate::weight_name(w).unwrap_or("?");
        format!("{}{}-S", n[..1].to_ascii_uppercase(), &n[1..])
    };
    for (w, list) in &drawings {
        if list.len() != regular.len() {
            return Err(format!(
                "the {} drawing has {} paths, Regular-S has {}: each drawing needs the same paths",
                title(*w),
                list.len(),
                regular.len()
            ));
        }
    }
    // The layers: the paths of Regular grouped by the layer of their classes, in the order they come.
    let mut groups: Vec<(Option<u32>, Vec<usize>, Classes)> = Vec::new();
    for (i, d) in regular.iter().enumerate() {
        let c = classes(d.class.as_deref());
        match c.index.and_then(|k| groups.iter_mut().find(|g| g.0 == Some(k))) {
            Some(g) => {
                g.1.push(i);
                if g.2.role.is_none() {
                    g.2.role = c.role;
                }
                if g.2.color.is_none() {
                    g.2.color = c.color;
                }
            }
            None => groups.push((c.index, vec![i], c)),
        }
    }
    for (gi, (_, paths, _)) in groups.iter().enumerate() {
        for (w, list) in &drawings {
            if let Some(&i) = paths
                .iter()
                .find(|&&i| !compatible(&regular[i].path, &list[i].path))
            {
                let _ = i;
                return Err(format!(
                    "layer {}: the {} drawing does not have the same points as the Regular-S one \
                     (each drawing needs the same commands in the same order to turn into the others)",
                    gi + 1,
                    title(*w)
                ));
            }
        }
    }
    // From the template to the grid: the cap line's middle at the grid's middle, each drawing centered
    // between its margins.
    let bounds_of = |list: &[Drawn]| {
        list.iter()
            .map(|d| d.path.bounds())
            .reduce(|a, b| a.union(&b))
            .unwrap_or(Rect::new(0.0, 0.0, 0.0, 0.0))
    };
    let regular_bounds = bounds_of(&regular);
    let (mid_y, k) = match (guides.get("Baseline-S"), guides.get("Capline-S")) {
        (Some(b), Some(c)) if (b.y() - c.y()).abs() > 1e-3 => {
            ((b.y() + c.y()) * 0.5, CAP_UNITS / (b.y() - c.y()).abs())
        }
        _ => {
            let side = regular_bounds.width().max(regular_bounds.height()).max(1e-3);
            (regular_bounds.y() + regular_bounds.height() * 0.5, 18.0 / side)
        }
    };
    let mid_x = |w: f32, list: &[Drawn]| {
        let n = title(w);
        match (
            guides.get(&format!("left-margin-{n}")),
            guides.get(&format!("right-margin-{n}")),
        ) {
            (Some(l), Some(r)) => (l.x() + r.x()) * 0.5,
            _ => {
                let b = bounds_of(list);
                b.x() + b.width() * 0.5
            }
        }
    };
    let c = GRID * 0.5;
    let to_grid = |cx: f32| move |q: Point| Point::new(c + (q.x - cx) * k, c + (q.y - mid_y) * k);
    let merged = |list: &[Drawn], paths: &[usize], cx: f32| {
        let mut p = Path::new();
        for &i in paths {
            p.elements.extend(map_path(&list[i].path, to_grid(cx)).elements);
        }
        p
    };
    let regular_x = mid_x(400.0, &regular);
    let any_role = groups.iter().any(|g| g.2.role.is_some());
    let mut layers: Vec<Layer> = groups
        .iter()
        .map(|(_, paths, cl)| {
            let mut masters: Vec<(f32, Arc<Path>)> = drawings
                .iter()
                .map(|(w, list)| (*w, Arc::new(merged(list, paths, mid_x(*w, list)))))
                .collect();
            masters.sort_by(|a, b| a.0.total_cmp(&b.0));
            Layer {
                path: Arc::new(merged(&regular, paths, regular_x)),
                style: LayerStyle::Fill,
                role: cl.role.unwrap_or_default(),
                variable: None,
                color: cl.color,
                knockout: false,
                pivot: None,
                group: None,
                masters,
                thickness: 1.0,
            }
        })
        .collect();
    if !any_role {
        crate::default_roles(&mut layers);
    }
    let layer_names = (1..=layers.len()).map(|i| format!("Layer {i}")).collect();
    Ok(CustomSymbol {
        name: name.to_string(),
        keywords: Vec::new(),
        category: String::new(),
        layer_names,
        glyph: Glyph { layers },
    })
}

/// The outline of `path` stroked `width` wide with round caps and joins, as a filled path (lines). The
/// same path always gives the same points in the same order, whatever the width: the outlines of a path
/// at two widths are [`compatible`].
pub fn outline_stroke(path: &Path, width: f32) -> Path {
    const JOIN: usize = 4;
    const CAP: usize = 8;
    let half = width * 0.5;
    let dist = |a: Point, b: Point| ((a.x - b.x).powi(2) + (a.y - b.y).powi(2)).sqrt();
    let at = |p: Point, angle: f32| Point::new(p.x + half * angle.cos(), p.y + half * angle.sin());
    // The angle of the left normal of the segment from `a` to `b` (y down: to the left when walking).
    let normal = |a: Point, b: Point| (b.y - a.y).atan2(b.x - a.x) - std::f32::consts::FRAC_PI_2;
    let turn = |from: f32, to: f32| {
        let mut d = to - from;
        while d > std::f32::consts::PI {
            d -= std::f32::consts::TAU;
        }
        while d <= -std::f32::consts::PI {
            d += std::f32::consts::TAU;
        }
        d
    };
    let mut out = Path::new();
    let ring = |pts: &[Point], out: &mut Path| {
        if let Some((first, rest)) = pts.split_first() {
            out.move_to(*first);
            for p in rest {
                out.line_to(*p);
            }
            out.close();
        }
    };
    for (raw, closed) in path.flatten(0.05) {
        let mut pts: Vec<Point> = Vec::new();
        for p in raw {
            if pts.last().is_none_or(|q| dist(*q, p) > 1e-4) {
                pts.push(p);
            }
        }
        if closed && pts.len() > 2 && dist(pts[0], pts[pts.len() - 1]) <= 1e-4 {
            pts.pop();
        }
        let closed = closed && pts.len() > 2;
        if pts.len() < 2 {
            // A dot: a disc.
            if let Some(&p) = pts.first() {
                let disc: Vec<Point> = (0..CAP * 2)
                    .map(|i| at(p, std::f32::consts::TAU * i as f32 / (CAP * 2) as f32))
                    .collect();
                ring(&disc, &mut out);
            }
            continue;
        }
        let n = pts.len();
        let segs = if closed { n } else { n - 1 };
        let normals: Vec<f32> = (0..segs).map(|i| normal(pts[i], pts[(i + 1) % n])).collect();
        // The points along one side at vertex `i`, from the normal before it to the one after it.
        let join = |p: Point, from: f32, to: f32, side: &mut Vec<Point>| {
            let d = turn(from, to);
            for j in 0..=JOIN {
                side.push(at(p, from + d * j as f32 / JOIN as f32));
            }
        };
        if closed {
            let mut left = Vec::new();
            let mut right = Vec::new();
            for i in 0..n {
                let before = normals[(i + n - 1) % n];
                join(pts[i], before, normals[i], &mut left);
            }
            for i in (0..n).rev() {
                let before = normals[(i + n - 1) % n];
                join(
                    pts[i],
                    normals[i] + std::f32::consts::PI,
                    before + std::f32::consts::PI,
                    &mut right,
                );
            }
            ring(&left, &mut out);
            ring(&right, &mut out);
            continue;
        }
        let mut side = Vec::new();
        side.push(at(pts[0], normals[0]));
        for i in 1..n - 1 {
            join(pts[i], normals[i - 1], normals[i], &mut side);
        }
        // The end cap: from the left side, around the end, to the right side.
        let last = normals[segs - 1];
        for j in 0..=CAP {
            side.push(at(
                pts[n - 1],
                last + std::f32::consts::PI * j as f32 / CAP as f32,
            ));
        }
        for i in (1..n - 1).rev() {
            join(
                pts[i],
                normals[i] + std::f32::consts::PI,
                normals[i - 1] + std::f32::consts::PI,
                &mut side,
            );
        }
        // The start cap: from the right side, around the start, back to the left side.
        let first = normals[0] + std::f32::consts::PI;
        for j in 0..=CAP {
            side.push(at(pts[0], first + std::f32::consts::PI * j as f32 / CAP as f32));
        }
        side.pop();
        ring(&side, &mut out);
    }
    out
}

/// The name of a color in a template: `systemRedColor`, else `tintColor` (the foreground).
fn color_class(color: Option<Color>) -> String {
    const NAMED: [&str; 13] = [
        "red", "orange", "yellow", "green", "mint", "teal", "cyan", "blue", "indigo", "purple", "pink",
        "brown", "gray",
    ];
    color
        .and_then(|c| NAMED.iter().find(|n| crate::color_named(n) == Some(c)))
        .map_or("tintColor".to_string(), |n| {
            format!("system{}{}Color", n[..1].to_ascii_uppercase(), &n[1..])
        })
}

/// `symbol` as a template of SF Symbols, drawn at Ultralight, Regular and Black in the Small scale: a
/// layer drawn at several weights takes its drawing at each, a stroke becomes its outline at each
/// weight's width, and a fill keeps its shape. Read back by [`import_template`], and by SF Symbols.
pub fn to_template(symbol: &CustomSymbol) -> String {
    let k = (BASELINE_S - CAPLINE_S) / CAP_UNITS;
    let c = GRID * 0.5;
    // The columns of the nine weights between the template's side margins.
    let column = |w: f32| {
        let i = crate::WEIGHTS.iter().position(|(_, x)| *x == w).unwrap_or(3) as f32;
        263.0 + (3036.0 - 263.0) / 9.0 * (i + 0.5)
    };
    let title = |w: f32| {
        let n = crate::weight_name(w).unwrap_or("regular");
        format!("{}{}", n[..1].to_ascii_uppercase(), &n[1..])
    };
    let line = |id: &str, x1: f32, y1: f32, x2: f32, y2: f32| {
        format!(
            "  <line id=\"{id}\" style=\"fill:none;stroke:#27AAE1;opacity:1;stroke-width:0.5;\" \
             x1=\"{}\" x2=\"{}\" y1=\"{}\" y2=\"{}\"/>\n",
            num(x1),
            num(x2),
            num(y1),
            num(y2)
        )
    };
    let comment_name = symbol.name.replace("--", "- -");
    let mut s = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!--Generator: Veka Symbols-->\n\
         <!DOCTYPE svg PUBLIC \"-//W3C//DTD SVG 1.1//EN\" \"http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd\">\n\
         <svg version=\"1.1\" xmlns=\"http://www.w3.org/2000/svg\" width=\"3300\" height=\"2200\">\n",
    );
    let _ = writeln!(s, " <!--glyph: \"{comment_name}\", point size: 100.0-->");
    s.push_str(
        " <g id=\"Notes\">\n  <rect height=\"2200\" id=\"artboard\" style=\"fill:white;opacity:1\" width=\"3300\" x=\"0\" y=\"0\"/>\n\
         \x20 <text style=\"stroke:none;fill:black;font-family:sans-serif;font-size:13;\" x=\"263\" y=\"1933\">Template v.3.0</text>\n",
    );
    let _ = writeln!(
        s,
        "  <text style=\"stroke:none;fill:black;font-family:sans-serif;font-size:13;\" x=\"263\" y=\"1959\">Exported by Veka Symbols: {}</text>",
        symbol.name.replace('&', "&amp;").replace('<', "&lt;")
    );
    s.push_str(" </g>\n <g id=\"Guides\">\n");
    for (scale, base) in [("S", BASELINE_S), ("M", 1126.0), ("L", 1556.0)] {
        s.push_str(&line(&format!("Baseline-{scale}"), 263.0, base, 3036.0, base));
        let cap = base - (BASELINE_S - CAPLINE_S);
        s.push_str(&line(&format!("Capline-{scale}"), 263.0, cap, 3036.0, cap));
    }
    // Each drawing at each weight, on the grid, with how far it reaches from the middle.
    let drawn: Vec<(f32, Vec<Path>)> = WRITTEN
        .iter()
        .map(|&w| {
            let paths = symbol
                .glyph
                .layers
                .iter()
                .filter(|l| !matches!(l.style, LayerStyle::Gap { .. }))
                .map(|l| {
                    let p = l.path_at(w);
                    match l.style {
                        LayerStyle::Fill => (*p).clone(),
                        LayerStyle::FillAndStroke => {
                            let mut f = (*p).clone();
                            f.elements
                                .extend(outline_stroke(&p, crate::stroke_width(w)).elements);
                            f
                        }
                        _ => outline_stroke(&p, crate::stroke_width(w)),
                    }
                })
                .collect();
            (w, paths)
        })
        .collect();
    for (w, paths) in &drawn {
        let reach = paths
            .iter()
            .filter(|p| !p.is_empty())
            .map(|p| {
                let b = p.bounds();
                (c - b.x()).max(b.x() + b.width() - c)
            })
            .fold(0.0f32, f32::max)
            + 1.0;
        let x = column(*w);
        let n = title(*w);
        s.push_str(&line(
            &format!("left-margin-{n}-S"),
            x - reach * k,
            600.0,
            x - reach * k,
            720.0,
        ));
        s.push_str(&line(
            &format!("right-margin-{n}-S"),
            x + reach * k,
            600.0,
            x + reach * k,
            720.0,
        ));
    }
    s.push_str(" </g>\n <g id=\"Symbols\">\n");
    let kept: Vec<&Layer> = symbol
        .glyph
        .layers
        .iter()
        .filter(|l| !matches!(l.style, LayerStyle::Gap { .. }))
        .collect();
    for (w, paths) in &drawn {
        let _ = writeln!(
            s,
            "  <g id=\"{}-S\" transform=\"matrix(1 0 0 1 {} {})\">",
            title(*w),
            num(column(*w)),
            num(BASELINE_S)
        );
        let half_cap = (BASELINE_S - CAPLINE_S) * 0.5;
        for (i, (p, l)) in paths.iter().zip(&kept).enumerate() {
            let on_template = map_path(p, |q| Point::new((q.x - c) * k, (q.y - c) * k - half_cap));
            let role = match l.role {
                Role::Primary => "primary",
                Role::Secondary => "secondary",
                Role::Tertiary => "tertiary",
            };
            let _ = writeln!(
                s,
                "   <path class=\"monochrome-{i} multicolor-{i}:{} hierarchical-{i}:{role}\" d=\"{}\"/>",
                color_class(l.color),
                path_to_svg(&on_template)
            );
        }
        s.push_str("  </g>\n");
    }
    s.push_str(" </g>\n</svg>\n");
    s
}

fn num(v: f32) -> String {
    let r = (v * 1000.0).round() / 1000.0;
    format!("{r}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rocket() -> CustomSymbol {
        crate::parse_vkglyph(
            r#"glyph "test.template" {
                layer "body" {
                    style .fill
                    role .primary
                    color .red
                    path "M12 3 L17 12 L12 21 L7 12 Z"
                    path.ultralight "M12 4 L16 12 L12 20 L8 12 Z"
                    path.black "M12 2 L19 12 L12 22 L5 12 Z"
                }
                layer "trail" {
                    style .stroke
                    role .secondary
                    path "M4 20 L8 16"
                }
            }"#,
        )
        .expect("a symbol")
        .remove(0)
    }

    #[test]
    fn drawings_at_other_weights_write_read_and_refuse_other_points() {
        let symbol = rocket();
        let text = symbol.to_vkglyph();
        assert!(text.contains("path.ultralight \"") && text.contains("path.black \""));
        let back = crate::parse_vkglyph(&text).expect("it reads back").remove(0);
        assert_eq!(back.glyph.layers[0].masters, symbol.glyph.layers[0].masters);
        let broken = text.replace(
            "path.black \"M12 2 L19 12 L12 22 L5 12 Z\"",
            "path.black \"M12 2 L19 12 Z\"",
        );
        let e = crate::parse_vkglyph(&broken).unwrap_err();
        assert!(e.message.contains("path.black"), "{e}");
        let unknown = text.replace("path.black", "path.huge");
        assert!(crate::parse_vkglyph(&unknown).is_err());
        // At its weights it is its drawings; outside them, the nearest one.
        let l = &symbol.glyph.layers[0];
        assert_eq!(l.path_at(400.0), l.path);
        assert_eq!(*l.path_at(900.0), *l.masters[1].1);
        assert_eq!(*l.path_at(1000.0), *l.masters[1].1);
        assert_eq!(*l.path_at(1.0), *l.masters[0].1);
    }

    #[test]
    fn outlines_at_two_widths_are_compatible() {
        let open = Path::polyline(&[
            Point::new(4.0, 4.0),
            Point::new(12.0, 12.0),
            Point::new(20.0, 4.0),
        ]);
        let closed = Path::circle(Point::new(12.0, 12.0), 8.0);
        for p in [open, closed] {
            let thin = outline_stroke(&p, 0.75);
            let thick = outline_stroke(&p, 3.4);
            assert!(!thin.is_empty() && compatible(&thin, &thick));
            assert!(thick.bounds().width() > thin.bounds().width());
        }
        // A line 2 wide with round caps reaches 1 past its ends.
        let b = outline_stroke(&Path::line(Point::new(4.0, 12.0), Point::new(20.0, 12.0)), 2.0).bounds();
        for (x, y) in [(b.x(), 3.0), (b.y(), 11.0), (b.width(), 18.0), (b.height(), 2.0)] {
            assert!((x - y).abs() < 0.01, "{b:?}");
        }
    }

    #[test]
    fn a_written_template_reads_back() {
        let symbol = rocket();
        let svg = to_template(&symbol);
        assert!(is_template(&svg) && svg.contains("Regular-S") && svg.contains("systemRedColor"));
        let back = import_template("test.back", &svg).expect("the template reads back");
        assert_eq!(back.glyph.layers.len(), 2);
        let body = &back.glyph.layers[0];
        assert_eq!(body.color, Some(Color::Red));
        assert_eq!(back.glyph.layers[1].role, Role::Secondary);
        assert_eq!(
            body.masters.iter().map(|m| m.0).collect::<Vec<_>>(),
            vec![100.0, 900.0]
        );
        // The regular drawing comes back where it was on the grid.
        let a = symbol.glyph.layers[0].path.bounds();
        let b = body.path.bounds();
        for (x, y) in [
            (a.x(), b.x()),
            (a.y(), b.y()),
            (a.width(), b.width()),
            (a.height(), b.height()),
        ] {
            assert!((x - y).abs() < 0.01, "{a:?} {b:?}");
        }
        // Between its drawings at semibold: wider than regular, narrower than black.
        let w = body.path_at(600.0).bounds().width();
        assert!(w > b.width() && w < body.masters[1].1.bounds().width());
        // Through `import_svg` too.
        assert!(crate::import_svg("test.back", &svg).is_ok_and(|s| s.glyph.has_masters()));
    }

    #[test]
    fn a_template_without_regular_or_with_other_points_is_refused() {
        let svg = to_template(&rocket());
        let no_regular = svg.replace("Regular-S\" transform", "Other-S\" transform");
        assert!(
            import_template("x", &no_regular)
                .unwrap_err()
                .contains("Regular-S")
        );
        // The black body with one point less.
        let start = svg.find("<g id=\"Black-S\"").expect("black");
        let d = svg[start..].find(" d=\"M").expect("a path") + start + 4;
        let end = svg[d..].find('Z').expect("closed") + d;
        let cut = svg[d..end].rfind(" L").expect("a line") + d;
        let broken = format!("{}{}", &svg[..cut], &svg[end..]);
        let e = import_template("x", &broken).unwrap_err();
        assert!(e.contains("Black-S") && e.contains("layer 1"), "{e}");
    }
}

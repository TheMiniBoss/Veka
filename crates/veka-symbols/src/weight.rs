//! How heavy each part of a symbol is drawn, so that a bold or black symbol stays legible.
//!
//! The built-in symbols are drawn for a regular stroke, two units wide with a gap of one unit between
//! neighbors. Drawn heavier with one width everywhere, the lines of `trash` or the hole of `gearshape`
//! close up. As in SF Symbols, the main shape takes the weight and the details inside it stay lighter,
//! just enough to keep a gap around them.

use veka_foundation::Point;
use veka_graphics::{Path, PathEl};

use crate::{Glyph, LayerStyle, stroke_width};

/// The regular stroke: the lightest a symbol heavier than regular is thinned to.
const REGULAR: f32 = 2.0;
/// The gap kept between two strokes of a heavy symbol.
const GAP: f32 = 1.0;
/// The gap kept inside a detail that curls around itself (the mark of `bell.question`).
const INNER_GAP: f32 = 1.6;
/// The gap between two filled shapes that is never taken from (and most of what is over it is kept).
const FILL_GAP: f32 = 0.8;
/// A detail is at least this much of the main shape's width: the symbol keeps one weight.
const CONTRAST: f32 = 0.65;
/// The main shape of a black symbol, at least: tight spots of its own outline (the top of `bell`) may close.
const MAIN: f32 = 2.7;
/// A black symbol whose main shape and details run into each other, at least.
const JOINED: f32 = 2.4;
/// Two lines closer than this already touch at the regular weight.
const TOUCHING: f32 = 2.25;
/// A hole at most this thick is a line drawn in negative (the check of `checkmark.circle.fill`).
const THIN_HOLE: f32 = 2.1;

/// The widths of a glyph's parts at a font weight, in grid units.
#[derive(Clone, Debug, PartialEq)]
pub struct WeightedWidths {
    /// The stroke of each layer.
    pub strokes: Vec<f32>,
    /// The width of the outline that thickens the fills.
    pub growth: f32,
}

/// A point of a stroke's center line.
struct Sample {
    at: Point,
    /// The direction of the line, one unit long.
    along: Point,
    /// The end of an open line.
    end: bool,
}

fn length(p: Point) -> f32 {
    (p.x * p.x + p.y * p.y).sqrt()
}

fn sub(a: Point, b: Point) -> Point {
    Point::new(a.x - b.x, a.y - b.y)
}

/// Points along `path`, at most `step` apart.
fn samples(path: &Path, step: f32) -> Vec<Sample> {
    let mut out = Vec::new();
    for (mut pts, closed) in path.flatten(0.05) {
        let open = !closed && length(sub(pts[0], pts[pts.len() - 1])) > 0.1;
        if closed {
            pts.push(pts[0]);
        }
        let first = out.len();
        for w in pts.windows(2) {
            let d = sub(w[1], w[0]);
            let l = length(d);
            if l < 1e-4 {
                continue;
            }
            let along = Point::new(d.x / l, d.y / l);
            let n = (l / step).ceil() as usize;
            for i in 0..=n {
                let t = i as f32 / n as f32;
                out.push(Sample {
                    at: Point::new(w[0].x + d.x * t, w[0].y + d.y * t),
                    along,
                    end: false,
                });
            }
        }
        if open && out.len() > first {
            let last = out.len() - 1;
            out[first].end = true;
            out[last].end = true;
        }
    }
    out
}

/// The smallest distance between two lines where they face each other: across a gap, not along a line
/// nor around a corner.
fn clearance(a: &[Sample], b: &[Sample]) -> Option<f32> {
    let mut best: Option<f32> = None;
    for p in a {
        for q in b {
            let d = sub(q.at, p.at);
            let l = length(d);
            if l < TOUCHING || best.is_some_and(|b| l >= b) {
                continue;
            }
            let faces = |s: &Sample| s.end || ((d.x * s.along.x + d.y * s.along.y) / l).abs() < 0.3;
            if faces(p) && faces(q) {
                best = Some(l);
            }
        }
    }
    best
}

impl Glyph {
    /// The width of each stroke and the growth of the fills at a font weight (see
    /// [`stroke_width`](crate::stroke_width)): the same for the whole symbol up to regular; heavier, the
    /// details inside the main shape are lighter, so that they do not run into it.
    pub fn widths(&self, weight: f32) -> WeightedWidths {
        let full = stroke_width(weight);
        let mut widths = WeightedWidths {
            strokes: self.layers.iter().map(|l| full * l.thickness).collect(),
            growth: 0.0,
        };
        if full <= REGULAR {
            return widths;
        }
        widths.growth = self.fill_growth(full - REGULAR);

        // The widths at black, where the room is the tightest: the weights between go from regular to them,
        // so that no part ever gets lighter in a heavier symbol.
        let black = stroke_width(900.0);
        let toward = |w: f32| REGULAR + (w - REGULAR) * (full - REGULAR) / (black - REGULAR);

        // What a slash crosses is cut along it: only the layers below its gap are compared.
        let below = self
            .layers
            .iter()
            .position(|l| matches!(l.style, LayerStyle::Gap { .. }))
            .unwrap_or(self.layers.len());
        let stroked: Vec<usize> = (0..below)
            .filter(|&i| self.layers[i].style != LayerStyle::Fill)
            .collect();
        let reach = |i: usize| {
            let b = self.layers[i].path.bounds();
            (b.width().powi(2) + b.height().powi(2)).sqrt()
        };
        let widest = stroked.iter().map(|&i| reach(i)).fold(0.0, f32::max);
        let main: Vec<bool> = stroked.iter().map(|&i| reach(i) >= widest * 0.8).collect();
        // A dot is all width: it follows the main shape as far as it has room.
        let dot: Vec<bool> = stroked.iter().map(|&i| reach(i) < 0.1).collect();
        let mut dots = black;
        let lines: Vec<Vec<Sample>> = stroked
            .iter()
            .map(|&i| samples(&self.layers[i].path, 0.75))
            .collect();
        let (mut main_width, mut detail) = (black, black);
        let mut beside_main = f32::MAX;
        for a in 0..stroked.len() {
            for b in a..stroked.len() {
                let (la, lb) = (&self.layers[stroked[a]], &self.layers[stroked[b]]);
                if la.knockout != lb.knockout {
                    continue;
                }
                let Some(d) = clearance(&lines[a], &lines[b]) else {
                    continue;
                };
                let gap = if a == b && !main[a] { INNER_GAP } else { GAP };
                let room = (d - gap) / ((la.thickness + lb.thickness) * 0.5);
                if dot[a] || dot[b] {
                    dots = dots.min(room.max(REGULAR));
                    continue;
                }
                match (main[a], main[b]) {
                    (true, true) => main_width = main_width.min(room.max(MAIN)),
                    (false, false) => detail = detail.min(room.max(REGULAR)),
                    _ => beside_main = beside_main.min(room),
                }
            }
        }
        // Between the main shape and a detail, the detail gives way.
        detail = detail
            .min(main_width)
            .min((beside_main * 2.0 - main_width).max(REGULAR));
        // A main line that ends along a detail (the little finger of `hand.raised`) would stick out of it: they
        // share one width.
        let along = |p: &Sample, q: &Sample| (p.along.x * q.along.y - p.along.y * q.along.x).abs() < 0.4;
        let joined = (0..stroked.len()).any(|a| {
            main[a]
                && lines[a].iter().filter(|p| p.end).any(|p| {
                    (0..stroked.len()).any(|b| {
                        !main[b]
                            && !dot[b]
                            && lines[b]
                                .iter()
                                .any(|q| length(sub(p.at, q.at)) < 0.4 && along(p, q))
                    })
                })
        });
        if joined {
            detail = detail.max(JOINED.min(main_width));
            main_width = detail;
        }
        main_width = toward(main_width.min(detail / CONTRAST));
        detail = toward(detail);
        let dots = toward(dots).min(main_width);
        for (k, &i) in stroked.iter().enumerate() {
            let w = match (dot[k], main[k]) {
                (true, _) => dots,
                (_, true) => main_width,
                _ => detail,
            };
            widths.strokes[i] = w * self.layers[i].thickness;
        }
        for i in below..self.layers.len() {
            widths.strokes[i] = main_width;
        }
        widths
    }

    /// How much of `wanted` the fills can grow by without closing the gap between two of them.
    fn fill_growth(&self, wanted: f32) -> f32 {
        let mut shapes: Vec<Vec<Point>> = Vec::new();
        for l in self.layers.iter().filter(|l| l.style == LayerStyle::Fill) {
            let outlines = outlines(&l.path);
            for (i, o) in outlines.iter().enumerate() {
                if !outlines
                    .iter()
                    .enumerate()
                    .any(|(j, p)| j != i && contains(p, o[0]))
                {
                    let mut p = Path::polygon(o);
                    p.close();
                    shapes.push(samples(&p, 0.5).into_iter().map(|s| s.at).collect());
                }
            }
        }
        let mut growth = wanted;
        for (i, a) in shapes.iter().enumerate() {
            for b in &shapes[i + 1..] {
                let d = a
                    .iter()
                    .flat_map(|p| b.iter().map(move |q| length(sub(*q, *p))))
                    .fold(f32::MAX, f32::min);
                // Closer, they overlap or touch: there is no gap to keep.
                if d > 0.3 {
                    growth = growth.min(((d - FILL_GAP) * 0.4).max(0.0));
                }
            }
        }
        growth
    }
}

fn outlines(path: &Path) -> Vec<Vec<Point>> {
    path.flatten(0.05)
        .into_iter()
        .map(|(pts, _)| pts)
        .filter(|pts| pts.len() >= 3)
        .collect()
}

fn contains(outline: &[Point], p: Point) -> bool {
    let mut inside = false;
    for (i, a) in outline.iter().enumerate() {
        let b = outline[(i + 1) % outline.len()];
        if (a.y <= p.y) != (b.y <= p.y) && a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) > p.x {
            inside = !inside;
        }
    }
    inside
}

/// A filled path without the thin holes in it, and these holes: lines drawn in negative, such as the check
/// of `checkmark.circle.fill`. A heavier symbol thickens them instead of closing them. `None` without any.
pub fn thin_holes(path: &Path) -> Option<(Path, Path)> {
    let mut parts: Vec<Path> = Vec::new();
    for e in &path.elements {
        if matches!(e, PathEl::MoveTo(_)) || parts.is_empty() {
            parts.push(Path::new());
        }
        if let Some(p) = parts.last_mut() {
            p.elements.push(*e);
        }
    }
    let outlines: Vec<Vec<Point>> = parts
        .iter()
        .map(|p| outlines(p).into_iter().next().unwrap_or_default())
        .collect();
    let around =
        |i: usize, j: usize| i != j && !outlines[j].is_empty() && contains(&outlines[i], outlines[j][0]);
    let thin = |i: usize| {
        let o = &outlines[i];
        if o.is_empty() {
            return false;
        }
        let next = |k: usize| o[(k + 1) % o.len()];
        let area: f32 = (0..o.len())
            .map(|k| o[k].x * next(k).y - next(k).x * o[k].y)
            .sum::<f32>()
            .abs()
            * 0.5;
        let around_it: f32 = (0..o.len()).map(|k| length(sub(next(k), o[k]))).sum();
        // In one shape, with nothing in it.
        (0..parts.len()).filter(|&j| around(j, i)).count() == 1
            && !(0..parts.len()).any(|j| around(i, j))
            && 2.0 * area / around_it.max(1e-3) <= THIN_HOLE
    };
    let (mut solid, mut holes) = (Path::new(), Path::new());
    for (i, p) in parts.iter().enumerate() {
        let to = if thin(i) { &mut holes } else { &mut solid };
        to.elements.extend_from_slice(&p.elements);
    }
    (!holes.is_empty()).then_some((solid, holes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Variants, glyph};

    #[test]
    fn up_to_regular_every_stroke_is_the_same() {
        for (name, w) in [("trash", 400.0), ("gearshape", 300.0), ("globe", 100.0)] {
            let g = glyph(name, Variants::NONE).unwrap();
            assert!(
                g.widths(w).strokes.iter().all(|s| *s == stroke_width(w)),
                "{name}"
            );
        }
    }

    #[test]
    fn details_of_a_heavy_symbol_are_lighter_than_its_main_shape() {
        // The lid and the bin, then the two lines and the handle.
        let g = glyph("trash", Variants::NONE).unwrap();
        let w = g.widths(900.0).strokes;
        assert_eq!(w[1], w[2], "{w:?}");
        assert!(
            w[1] < w[3] && w[1] >= REGULAR && w[3] <= stroke_width(900.0),
            "{w:?}"
        );
        // Nothing gets in the way of a symbol made of one line.
        let folder = glyph("folder", Variants::NONE).unwrap();
        assert_eq!(folder.widths(900.0).strokes, [stroke_width(900.0)]);
    }

    #[test]
    fn a_hand_has_one_width() {
        let hand = glyph("hand.raised", Variants::NONE).unwrap();
        let w = hand.widths(900.0).strokes;
        assert!(w.iter().all(|s| *s == w[0]) && w[0] > 2.3, "{w:?}");
        // The bin is not one: its details end on it, not the other way around.
        let trash = glyph("trash", Variants::NONE).unwrap().widths(900.0).strokes;
        assert!(trash[1] < trash[3]);
    }

    #[test]
    fn badges_stay_light() {
        let cog = glyph("bell.cog", Variants::NONE).unwrap();
        let w = cog.widths(900.0).strokes;
        assert!(w[1..8].iter().all(|s| *s < 2.0) && w[0] > 2.5, "{w:?}");
        let mark = glyph("bell.question", Variants::NONE).unwrap();
        let w = mark.widths(900.0).strokes;
        assert!(w[3] < w[0] - 0.4, "{w:?}");
    }

    #[test]
    fn a_heavier_weight_never_thins_a_stroke() {
        for s in crate::catalog().iter().step_by(23) {
            let g = glyph(&s.name, Variants::NONE).unwrap();
            let mut before = g.widths(400.0).strokes;
            for w in [500.0, 600.0, 700.0, 800.0, 900.0] {
                let now = g.widths(w).strokes;
                for (a, b) in before.iter().zip(&now) {
                    assert!(*b >= *a - 1e-3 && *b >= 1.4, "{} at {w}: {a} {b}", s.name);
                }
                before = now;
            }
        }
    }

    #[test]
    fn heavy_fills_keep_their_gaps_and_their_lines() {
        // The clapper stays apart from the bell.
        let bell = glyph("bell.fill", Variants::NONE).unwrap();
        assert!(bell.widths(900.0).growth < 0.5);
        let star = glyph("star.fill", Variants::NONE).unwrap();
        assert!((star.widths(900.0).growth - 1.4).abs() < 1e-3);
        let check = glyph("checkmark.circle.fill", Variants::NONE).unwrap();
        let (solid, holes) = thin_holes(&check.layers[0].path).expect("the check");
        assert!(solid.bounds().width() > 19.0 && holes.bounds().width() < 10.0);
        assert!(thin_holes(&star.layers[0].path).is_none());
    }
}

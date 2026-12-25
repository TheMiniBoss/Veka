//! Paths as triangles for a GPU renderer (with `lyon`), antialiased without multisampling.
//!
//! Each vertex carries a coverage pair `(s, k)`: the renderer's fragment shader computes
//! `clamp((1 - |s|) * k, 0, 1)`, interpolating `s`.
//!
//! - A fill: its inside, drawn in by half a pixel, at full coverage (`s = 0`), then a fringe one pixel wide
//!   across its outline (holes included): half coverage on the outline, none half a pixel outside.
//! - A stroke: tessellated half a pixel wider on each side; `s` goes from `-1` to `1` across it and `k` is
//!   its half width in pixels, so coverage falls from 1 to 0 over the last pixel of each side. Its round
//!   ends are fans around the end of the line, where `s` is 0. A stroke thinner than a pixel is drawn one
//!   pixel wide, its opacity scaled ([`StrokeMesh::alpha`]).

use lyon_tessellation::math::point;
use lyon_tessellation::path::Path as LyonPath;
use lyon_tessellation::{
    BuffersBuilder, FillOptions, FillTessellator, FillVertex, Side, StrokeOptions, StrokeTessellator,
    StrokeVertex, VertexBuffers,
};
use veka_foundation::{Point, Transform2D};

use crate::path::{FillRule, LineCap, LineJoin, Path, StrokeStyle};

/// A vertex of a path's triangles.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PathVertex {
    /// In the target's pixels.
    pub position: [f32; 2],
    /// In the path's own coordinates (for gradients).
    pub local: [f32; 2],
    /// `(s, k)`: coverage `clamp((1 - |s|) * k, 0, 1)`, `s` interpolated.
    pub coverage: [f32; 2],
}

/// Triangles: three indices into `vertices` each.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PathMesh {
    pub vertices: Vec<PathVertex>,
    pub indices: Vec<u32>,
}

impl PathMesh {
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    fn add(&mut self, local: Point, t: &Transform2D, coverage: [f32; 2]) -> u32 {
        let p = t.apply(local);
        self.vertices.push(PathVertex {
            position: [p.x, p.y],
            local: [local.x, local.y],
            coverage,
        });
        self.vertices.len() as u32 - 1
    }

    /// A vertex given in pixels, `inv` leading back to the path's coordinates.
    fn add_px(&mut self, p: Point, inv: &Transform2D, coverage: [f32; 2]) -> u32 {
        let local = inv.apply(p);
        self.vertices.push(PathVertex {
            position: [p.x, p.y],
            local: [local.x, local.y],
            coverage,
        });
        self.vertices.len() as u32 - 1
    }
}

/// A stroke's triangles and the opacity to draw them with (below 1 for a line thinner than a pixel).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StrokeMesh {
    pub mesh: PathMesh,
    pub alpha: f32,
}

/// Pixels per unit of `t` (its average scale).
fn pixel_scale(t: &Transform2D) -> f32 {
    (t.a * t.d - t.b * t.c).abs().sqrt().max(1e-6)
}

fn lyon_path(lines: &[(Vec<Point>, bool)], close_all: bool) -> LyonPath {
    let mut b = LyonPath::builder();
    for (pts, closed) in lines {
        let Some((first, rest)) = pts.split_first() else {
            continue;
        };
        b.begin(point(first.x, first.y));
        for p in rest {
            b.line_to(point(p.x, p.y));
        }
        b.end(*closed || close_all);
    }
    b.build()
}

/// The triangles that fill `path` drawn with `t` (path coordinates to the target's pixels).
pub fn fill_mesh(path: &Path, rule: FillRule, t: &Transform2D) -> PathMesh {
    let scale = pixel_scale(t);
    let mut mesh = PathMesh::default();
    let Some(inv) = t.inverse() else {
        return mesh;
    };
    // In pixels, without points on top of each other.
    let lines: Vec<Vec<Point>> = path
        .flatten(0.1 / scale)
        .into_iter()
        .map(|(pts, _)| distinct(pts.into_iter().map(|p| t.apply(p)), true))
        .filter(|pts| pts.len() >= 3)
        .collect();
    let edges: Vec<Edge> = (0..lines.len()).map(|i| Edge::of(&lines, i, rule)).collect();
    let inner: Vec<(Vec<Point>, bool)> = lines
        .iter()
        .zip(&edges)
        .map(|(pts, e)| (e.inner.clone().unwrap_or_else(|| pts.clone()), true))
        .collect();
    if inner.is_empty() {
        return mesh;
    }
    let mut buffers: VertexBuffers<Point, u32> = VertexBuffers::new();
    let options = FillOptions::default()
        .with_tolerance(0.1)
        .with_fill_rule(match rule {
            FillRule::NonZero => lyon_tessellation::FillRule::NonZero,
            FillRule::EvenOdd => lyon_tessellation::FillRule::EvenOdd,
        });
    let ok = FillTessellator::new().tessellate_path(
        &lyon_path(&inner, true),
        &options,
        &mut BuffersBuilder::new(&mut buffers, |v: FillVertex| {
            let p = v.position();
            Point::new(p.x, p.y)
        }),
    );
    if ok.is_err() {
        return mesh;
    }
    for p in &buffers.vertices {
        mesh.add_px(*p, &inv, [0.0, 1.0]);
    }
    mesh.indices = buffers.indices;
    for (pts, e) in lines.iter().zip(&edges) {
        fringe(&mut mesh, pts, e, &inv);
    }
    mesh
}

/// `pts` without those on top of the one before (nor, `closed`, a last one on the first).
fn distinct(pts: impl IntoIterator<Item = Point>, closed: bool) -> Vec<Point> {
    let near = |a: Point, b: Point| (a.x - b.x).abs() < 1e-3 && (a.y - b.y).abs() < 1e-3;
    let mut out: Vec<Point> = Vec::new();
    for p in pts {
        if out.last().is_none_or(|q| !near(*q, p)) {
            out.push(p);
        }
    }
    while closed && out.len() > 1 && near(out[0], out[out.len() - 1]) {
        out.pop();
    }
    out
}

/// The antialiasing of one outline of a fill, in pixels.
struct Edge {
    /// For each side of the outline, half a pixel towards the empty side. Empty when the shape is filled
    /// on both sides of the outline: there is no edge to soften.
    outward: Vec<Point>,
    /// The outline moved half a pixel into the shape. `None` where the shape is too thin for it.
    inner: Option<Vec<Point>>,
}

impl Edge {
    fn of(lines: &[Vec<Point>], index: usize, rule: FillRule) -> Edge {
        let pts = &lines[index];
        let n = pts.len();
        let side = |i: usize| {
            let (a, b) = (pts[i], pts[(i + 1) % n]);
            Point::new(b.x - a.x, b.y - a.y)
        };
        let length = |d: Point| (d.x * d.x + d.y * d.y).sqrt();
        let normal = |i: usize| {
            let d = side(i);
            let l = length(d);
            Point::new(0.5 * d.y / l, -0.5 * d.x / l)
        };
        // Which side is empty: looked for on both sides of the longest edge, so that a hole is told from
        // the outline around it.
        let longest = (0..n)
            .max_by(|a, b| length(side(*a)).total_cmp(&length(side(*b))))
            .unwrap_or(0);
        let (a, d, o) = (pts[longest], side(longest), normal(longest));
        let filled = |k: f32| {
            let p = Point::new(a.x + d.x * 0.5 + o.x * k, a.y + d.y * 0.5 + o.y * k);
            inside(lines, p, rule)
        };
        let sign = match (filled(0.02), filled(-0.02)) {
            (false, true) => 1.0,
            (true, false) => -1.0,
            _ => {
                return Edge {
                    outward: Vec::new(),
                    inner: None,
                };
            }
        };
        let outward: Vec<Point> = (0..n)
            .map(|i| {
                let o = normal(i);
                Point::new(o.x * sign, o.y * sign)
            })
            .collect();
        let inner: Vec<Point> = (0..n)
            .map(|i| {
                let (a, b) = (outward[(i + n - 1) % n], outward[i]);
                let (x, y) = (a.x + b.x, a.y + b.y);
                // Where the two sides meet once moved, at most a pixel away on a sharp corner.
                let k = 0.5 / (x * x + y * y).max(0.25);
                Point::new(pts[i].x - x * k, pts[i].y - y * k)
            })
            .collect();
        // A side that turns back: the shape is thinner than what is taken from it.
        let folds = (0..n).any(|i| {
            let (a, b, d) = (inner[i], inner[(i + 1) % n], side(i));
            (b.x - a.x) * d.x + (b.y - a.y) * d.y < 0.0
        });
        Edge {
            outward,
            inner: (!folds).then_some(inner),
        }
    }
}

/// Whether `p` is inside the outlines `lines`.
fn inside(lines: &[Vec<Point>], p: Point, rule: FillRule) -> bool {
    let mut winding = 0i32;
    for pts in lines {
        for (i, a) in pts.iter().enumerate() {
            let b = pts[(i + 1) % pts.len()];
            if (a.y <= p.y) != (b.y <= p.y) {
                let x = a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x);
                if x > p.x {
                    winding += if b.y > a.y { 1 } else { -1 };
                }
            }
        }
    }
    match rule {
        FillRule::NonZero => winding != 0,
        FillRule::EvenOdd => winding % 2 != 0,
    }
}

/// The soft edge along an outline: from full coverage on its inner line to none half a pixel outside (from
/// half coverage on the outline itself where there is no inner line).
fn fringe(mesh: &mut PathMesh, pts: &[Point], edge: &Edge, inv: &Transform2D) {
    if edge.outward.is_empty() {
        return;
    }
    let n = pts.len();
    let (from, k) = match &edge.inner {
        Some(inner) => (inner.as_slice(), 1.0),
        None => (pts, 0.5),
    };
    let off = |p: Point, o: Point| Point::new(p.x + o.x, p.y + o.y);
    for i in 0..n {
        let j = (i + 1) % n;
        let (o, next) = (edge.outward[i], edge.outward[j]);
        let i0 = mesh.add_px(from[i], inv, [0.0, k]);
        let i1 = mesh.add_px(from[j], inv, [0.0, k]);
        let o0 = mesh.add_px(off(pts[i], o), inv, [1.0, k]);
        let o1 = mesh.add_px(off(pts[j], o), inv, [1.0, k]);
        // The corner, up to the start of the next side.
        let o2 = mesh.add_px(off(pts[j], next), inv, [1.0, k]);
        mesh.indices
            .extend_from_slice(&[i0, i1, o1, i0, o1, o0, i1, o1, o2]);
    }
}

/// The polylines of `lines` cut into dashes (`dash` lengths in turn: drawn, left out…).
fn dashed(lines: &[(Vec<Point>, bool)], dash: &[f32], phase: f32) -> Vec<(Vec<Point>, bool)> {
    let total: f32 = dash.iter().sum();
    if total <= 0.0 || dash.iter().any(|d| *d < 0.0) {
        return lines.to_vec();
    }
    let mut out = Vec::new();
    for (pts, closed) in lines {
        let mut pts = pts.clone();
        if *closed && let Some(&first) = pts.first() {
            pts.push(first);
        }
        // Where the pattern is at the start of this subpath.
        let mut index = 0usize;
        let mut left = dash[0];
        let mut skip = phase.rem_euclid(total);
        while skip > 0.0 {
            if skip >= left {
                skip -= left;
                index = (index + 1) % dash.len();
                left = dash[index];
            } else {
                left -= skip;
                skip = 0.0;
            }
        }
        let mut current: Vec<Point> = Vec::new();
        if index.is_multiple_of(2)
            && let Some(&p) = pts.first()
        {
            current.push(p);
        }
        for w in pts.windows(2) {
            let (mut a, b) = (w[0], w[1]);
            let mut len = ((b.x - a.x).powi(2) + (b.y - a.y).powi(2)).sqrt();
            while len > 0.0 {
                let step = left.min(len);
                let f = step / len;
                let p = Point::new(a.x + (b.x - a.x) * f, a.y + (b.y - a.y) * f);
                if index.is_multiple_of(2) {
                    current.push(p);
                }
                len -= step;
                left -= step;
                a = p;
                if left <= 1e-6 {
                    if index.is_multiple_of(2) && current.len() >= 2 {
                        out.push((std::mem::take(&mut current), false));
                    }
                    current.clear();
                    index = (index + 1) % dash.len();
                    left = dash[index];
                    if index.is_multiple_of(2) {
                        current.push(a);
                    }
                }
            }
        }
        if index.is_multiple_of(2) && current.len() >= 2 {
            out.push((current, false));
        }
    }
    out
}

/// The triangles of `path` stroked with `style`, drawn with `t`.
pub fn stroke_mesh(path: &Path, style: &StrokeStyle, t: &Transform2D) -> StrokeMesh {
    let scale = pixel_scale(t);
    let width_px = style.width * scale;
    let mut out = StrokeMesh {
        mesh: PathMesh::default(),
        alpha: width_px.clamp(0.0, 1.0),
    };
    if width_px <= 0.0 {
        return out;
    }
    let mut lines = path.flatten(0.1 / scale);
    if !style.dash.is_empty() {
        lines = dashed(&lines, &style.dash, style.dash_phase);
    }
    if lines.is_empty() {
        return out;
    }
    let round = style.cap == LineCap::Round;
    if round && style.join == LineJoin::Round {
        // Back where it started: a round join there looks the same as two round ends, without drawing the
        // place twice.
        for (pts, closed) in &mut lines {
            if !*closed && pts.len() > 3 {
                let (a, b) = (pts[0], pts[pts.len() - 1]);
                if ((a.x - b.x).powi(2) + (a.y - b.y).powi(2)).sqrt() * scale < 0.05 {
                    pts.pop();
                    *closed = true;
                }
            }
        }
    }
    // Lines without length, as symbols draw their dots: one disc each. Two ends would leave a seam.
    let mut dots: Vec<Point> = Vec::new();
    if round {
        lines.retain(|(pts, _)| {
            let far = |p: &Point| (p.x - pts[0].x).abs().max((p.y - pts[0].y).abs()) * scale > 0.1;
            let line = pts.iter().any(far);
            if !line {
                dots.push(pts[0]);
            }
            line
        });
    }
    // Half a pixel more on each side for the antialiasing.
    let half_px = width_px.max(1.0) * 0.5 + 0.5;
    let half = half_px / scale;
    let ends: Vec<Vec<Point>> = lines
        .iter()
        .filter(|(_, closed)| round && !closed)
        .map(|(pts, _)| pts.clone())
        .collect();
    // Sharp corners are drawn here too, for the same reason as the ends.
    let mut corners: Vec<Corner> = Vec::new();
    let mut sides: Vec<[Point; 2]> = Vec::new();
    if style.join == LineJoin::Round && style.cap != LineCap::Square {
        lines = lines
            .into_iter()
            .flat_map(|(pts, closed)| cut_at_corners(pts, closed, half, 1e-3 / scale, &mut corners))
            .collect();
        // One side alone between two corners: `lyon` leaves out the shortest ones.
        lines.retain(|(pts, closed)| {
            let side = pts.len() == 2 && !closed;
            if side {
                sides.push([pts[0], pts[1]]);
            }
            !side
        });
    }
    let lp = lyon_path(&lines, false);
    let options = StrokeOptions::default()
        .with_line_width(half * 2.0)
        .with_tolerance(0.1 / scale)
        .with_miter_limit(style.miter_limit.max(1.0))
        .with_line_cap(match style.cap {
            // Round ends are added below: `lyon`'s have no vertex on the line, so that `s` is wrong
            // across them.
            LineCap::Butt | LineCap::Round => lyon_tessellation::LineCap::Butt,
            LineCap::Square => lyon_tessellation::LineCap::Square,
        })
        .with_line_join(match style.join {
            LineJoin::Miter => lyon_tessellation::LineJoin::Miter,
            LineJoin::Round => lyon_tessellation::LineJoin::Round,
            LineJoin::Bevel => lyon_tessellation::LineJoin::Bevel,
        });
    let mut buffers: VertexBuffers<(Point, f32), u32> = VertexBuffers::new();
    let ok = StrokeTessellator::new().tessellate_path(
        &lp,
        &options,
        &mut BuffersBuilder::new(&mut buffers, |v: StrokeVertex| {
            let (p, on) = (v.position(), v.position_on_path());
            let dist = ((p.x - on.x).powi(2) + (p.y - on.y).powi(2)).sqrt() / half;
            let s = if v.side() == Side::Positive { dist } else { -dist };
            (Point::new(p.x, p.y), s.clamp(-1.0, 1.0))
        }),
    );
    if ok.is_err() {
        return out;
    }
    for (p, s) in &buffers.vertices {
        out.mesh.add(*p, t, [*s, half_px]);
    }
    out.mesh.indices = buffers.indices;
    for [a, b] in sides {
        straight(&mut out.mesh, a, b, half, half_px, t);
    }
    for c in &corners {
        c.draw(&mut out.mesh, half, half_px, t);
    }
    for c in dots {
        fan(&mut out.mesh, c, 0.0, std::f32::consts::TAU, half, half_px, t);
    }
    for pts in &ends {
        round_ends(&mut out.mesh, pts, half, half_px, t);
    }
    // Butt ends keep the half pixel added along the path: not worth a cut.
    out
}

/// A straight line from `a` to `b`, with flat ends.
fn straight(mesh: &mut PathMesh, a: Point, b: Point, half: f32, half_px: f32, t: &Transform2D) {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let length = (dx * dx + dy * dy).sqrt();
    if length <= 0.0 {
        return;
    }
    let (nx, ny) = (dy / length * half, -dx / length * half);
    let [a0, a1, b0, b1] = [(a, 1.0f32), (a, -1.0), (b, 1.0), (b, -1.0)]
        .map(|(p, s)| mesh.add(Point::new(p.x + nx * s, p.y + ny * s), t, [s, half_px]));
    mesh.indices.extend_from_slice(&[a0, a1, b1, a0, b1, b0]);
}

/// A sharp corner of a line with round joins.
struct Corner {
    at: Point,
    /// The angles of the line into the corner and out of it.
    from: f32,
    to: f32,
    /// How much of the line on both sides is left to the corner, for the two sides not to overlap inside
    /// it (0 where they are too short: they do).
    cut: f32,
}

/// The turn from one angle to another, between -π and π.
fn turn(from: f32, to: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (to - from + PI).rem_euclid(TAU) - PI
}

/// The line `pts` in pieces without sharp corners, which go to `corners`.
fn cut_at_corners(
    pts: Vec<Point>,
    closed: bool,
    half: f32,
    near: f32,
    corners: &mut Vec<Corner>,
) -> Vec<(Vec<Point>, bool)> {
    /// From this turn (radians), a corner is drawn on its own; under it, the join is next to straight.
    const SHARP: f32 = 0.3;
    let mut p: Vec<Point> = Vec::with_capacity(pts.len());
    for q in pts {
        if p.last()
            .is_none_or(|l| (l.x - q.x).abs().max((l.y - q.y).abs()) > near)
        {
            p.push(q);
        }
    }
    let n = p.len();
    if n < 3 {
        return vec![(p, closed)];
    }
    let length = |i: usize, j: usize| ((p[j].x - p[i].x).powi(2) + (p[j].y - p[i].y).powi(2)).sqrt();
    let angle = |i: usize, j: usize| (p[j].y - p[i].y).atan2(p[j].x - p[i].x);
    let sharp: Vec<usize> = (0..n)
        .filter(|&i| closed || (i > 0 && i + 1 < n))
        .filter(|&i| turn(angle((i + n - 1) % n, i), angle(i, (i + 1) % n)).abs() > SHARP)
        .collect();
    let Some(&first) = sharp.first() else {
        return vec![(p, closed)];
    };
    let mut cuts = vec![0.0f32; n];
    for &i in &sharp {
        let (before, after) = ((i + n - 1) % n, (i + 1) % n);
        let (from, to) = (angle(before, i), angle(i, after));
        // A line that comes back on itself (a half turn) has no inside to share.
        let angle = turn(from, to).abs();
        let wanted = half * (angle * 0.5).tan();
        let cut = if angle < 3.0 && wanted <= length(before, i).min(length(i, after)) * 0.5 {
            wanted
        } else {
            0.0
        };
        cuts[i] = cut;
        corners.push(Corner {
            at: p[i],
            from,
            to,
            cut,
        });
    }
    // Closed: from a corner all the way around, back to it.
    let order: Vec<usize> = if closed {
        (0..=n).map(|k| (first + k) % n).collect()
    } else {
        (0..n).collect()
    };
    let toward = |i: usize, j: usize| {
        let k = cuts[i] / length(i, j);
        Point::new(p[i].x + (p[j].x - p[i].x) * k, p[i].y + (p[j].y - p[i].y) * k)
    };
    let mut out = Vec::new();
    let mut piece = vec![toward(order[0], order[1])];
    for w in order.windows(2) {
        piece.push(toward(w[1], w[0]));
        if sharp.contains(&w[1]) {
            out.push((std::mem::take(&mut piece), false));
            let k = (w[1] + 1) % n;
            piece.push(toward(w[1], k));
        }
    }
    if piece.len() > 1 {
        out.push((piece, false));
    }
    out
}

impl Corner {
    fn draw(&self, mesh: &mut PathMesh, half: f32, half_px: f32, t: &Transform2D) {
        use std::f32::consts::FRAC_PI_2;
        let turned = turn(self.from, self.to);
        // The outside of the corner is on the other side of the turn.
        let out = -FRAC_PI_2 * turned.signum();
        let at = |p: Point, angle: f32, d: f32| Point::new(p.x + d * angle.cos(), p.y + d * angle.sin());
        let sweep = turned.abs();
        let start = if turned > 0.0 {
            self.from + out
        } else {
            self.to + out
        };
        fan(mesh, self.at, start, sweep, half, half_px, t);
        if self.cut <= 0.0 {
            return;
        }
        // On each side, from where the line was cut to the corner: the insides meet in one point.
        for (along, back) in [(self.from, -self.cut), (self.to, self.cut)] {
            let middle = at(self.at, along, back);
            let c = mesh.add(middle, t, [0.0, half_px]);
            let inner = mesh.add(at(middle, along - out, half), t, [1.0, half_px]);
            let rim = mesh.add(at(middle, along + out, half), t, [1.0, half_px]);
            let p = mesh.add(self.at, t, [0.0, half_px]);
            let end = mesh.add(at(self.at, along + out, half), t, [1.0, half_px]);
            mesh.indices
                .extend_from_slice(&[c, inner, p, c, p, end, c, end, rim]);
        }
    }
}

/// A part of a disc around `c`, from the angle `from` over `sweep`: full in the middle, soft at its rim.
fn fan(mesh: &mut PathMesh, c: Point, from: f32, sweep: f32, half: f32, half_px: f32, t: &Transform2D) {
    // Less than a twentieth of a pixel between the arc and its chords.
    let step = 2.0 * (1.0 - 0.05 / half_px).clamp(0.0, 1.0).acos();
    let n = (sweep / step).ceil().max(4.0) as u32;
    let center = mesh.add(c, t, [0.0, half_px]);
    for i in 0..=n {
        let a = from + sweep * i as f32 / n as f32;
        let p = Point::new(c.x + half * a.cos(), c.y + half * a.sin());
        let v = mesh.add(p, t, [1.0, half_px]);
        if i > 0 {
            mesh.indices.extend_from_slice(&[center, v - 1, v]);
        }
    }
}

/// The half discs at both ends of an open line.
fn round_ends(mesh: &mut PathMesh, pts: &[Point], half: f32, half_px: f32, t: &Transform2D) {
    use std::f32::consts::{FRAC_PI_2, PI};
    let (first, last) = (pts[0], pts[pts.len() - 1]);
    // The direction of the line away from `p`, along its first point that is not on it.
    let away = |p: Point, q: Option<&Point>| q.map(|q| (q.y - p.y).atan2(q.x - p.x));
    let off = |p: Point, q: &Point| (q.x - p.x).abs() + (q.y - p.y).abs() > 1e-5;
    let start = away(first, pts.iter().find(|q| off(first, q)));
    let end = away(last, pts.iter().rfind(|q| off(last, q)));
    for (p, a) in [(first, start), (last, end)] {
        if let Some(a) = a {
            fan(mesh, p, a + FRAC_PI_2, PI, half, half_px, t);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use veka_foundation::Rect;

    fn coverage(v: &PathVertex) -> f32 {
        ((1.0 - v.coverage[0].abs()) * v.coverage[1]).clamp(0.0, 1.0)
    }

    #[test]
    fn a_fill_has_its_inside_and_an_outer_fringe() {
        let t = Transform2D::scale(2.0, 2.0);
        let m = fill_mesh(
            &Path::rect(Rect::new(10.0, 10.0, 20.0, 20.0)),
            FillRule::NonZero,
            &t,
        );
        assert!(!m.is_empty());
        // In pixels: the square is 20..60; full coverage inside, none past one pixel out.
        for v in &m.vertices {
            let [x, y] = v.position;
            let inside = (20.0..=60.0).contains(&x) && (20.0..=60.0).contains(&y);
            if coverage(v) > 0.99 {
                assert!(inside, "{v:?}");
            } else {
                assert!(coverage(v) <= 0.5, "{v:?}");
                assert!((19.4..=60.6).contains(&x) && (19.4..=60.6).contains(&y), "{v:?}");
            }
        }
        // Both directions give an outer fringe.
        let reversed = Path::polygon(&[
            Point::new(10.0, 10.0),
            Point::new(10.0, 30.0),
            Point::new(30.0, 30.0),
            Point::new(30.0, 10.0),
        ]);
        let m = fill_mesh(&reversed, FillRule::NonZero, &t);
        assert!(m.vertices.iter().any(|v| v.position[0] < 19.9));
        assert!(m.vertices.iter().all(|v| v.position[0] >= 19.4));
    }

    #[test]
    fn a_stroke_fades_over_its_last_pixel() {
        let line = Path::line(Point::new(0.0, 10.0), Point::new(100.0, 10.0));
        let s = stroke_mesh(&line, &StrokeStyle::new(4.0), &Transform2D::IDENTITY);
        assert_eq!(s.alpha, 1.0);
        let ys: Vec<f32> = s.mesh.vertices.iter().map(|v| v.position[1]).collect();
        let (lo, hi) = ys
            .iter()
            .fold((f32::MAX, f32::MIN), |(a, b), y| (a.min(*y), b.max(*y)));
        assert!((lo - 7.5).abs() < 0.01 && (hi - 12.5).abs() < 0.01, "{lo} {hi}");
        for v in &s.mesh.vertices {
            assert!((v.coverage[0].abs() - 1.0).abs() < 1e-3, "{v:?}");
            assert_eq!(v.coverage[1], 2.5);
        }
        // Thinner than a pixel: one pixel wide, fainter.
        let thin = stroke_mesh(&line, &StrokeStyle::new(0.25), &Transform2D::IDENTITY);
        assert_eq!(thin.alpha, 0.25);
    }

    /// The coverage of the mesh at a point, in pixels (the most of the triangles over it).
    fn coverage_at(m: &PathMesh, x: f32, y: f32) -> f32 {
        let mut best = 0.0f32;
        for tri in m.indices.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|i| m.vertices[tri[i] as usize]);
            let cross = |p: [f32; 2], q: [f32; 2], r: [f32; 2]| {
                (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
            };
            let area = cross(a.position, b.position, c.position);
            if area.abs() < 1e-6 {
                continue;
            }
            let u = cross(b.position, c.position, [x, y]) / area;
            let v = cross(c.position, a.position, [x, y]) / area;
            let w = 1.0 - u - v;
            if u >= -1e-4 && v >= -1e-4 && w >= -1e-4 {
                let s = a.coverage[0] * u + b.coverage[0] * v + c.coverage[0] * w;
                best = best.max(((1.0 - s.abs()) * a.coverage[1]).clamp(0.0, 1.0));
            }
        }
        best
    }

    #[test]
    fn round_ends_are_full_discs() {
        let round = StrokeStyle::new(8.0).cap(LineCap::Round).join(LineJoin::Round);
        let line = Path::line(Point::new(10.0, 10.0), Point::new(30.0, 10.0));
        // A dot too, as symbols draw them: a line without length.
        let dot = Path::line(Point::new(30.0, 10.0), Point::new(30.0, 10.01));
        for path in [line, dot] {
            let m = stroke_mesh(&path, &round, &Transform2D::IDENTITY).mesh;
            // No seam across the middle.
            assert!(coverage_at(&m, 28.0, 10.005) > 0.99);
            for i in 0..16 {
                let a = std::f32::consts::PI * (i as f32 / 16.0 - 0.5);
                let at = |r: f32| coverage_at(&m, 30.0 + r * a.cos(), 10.0 + r * a.sin());
                assert!(at(1.0) > 0.99 && at(3.4) > 0.99, "{i}: {} {}", at(1.0), at(3.4));
                assert!((at(4.0) - 0.5).abs() < 0.1, "{i}: {}", at(4.0));
                assert!(at(4.6) < 0.01, "{i}: {}", at(4.6));
            }
        }
    }

    #[test]
    fn round_corners_are_whole() {
        let round = StrokeStyle::new(8.0).cap(LineCap::Round).join(LineJoin::Round);
        let corner = Point::new(40.0, 40.0);
        // Long sides, then sides too short to leave room to the corner; open and closed.
        for (side, closed) in [(30.0f32, false), (30.0, true), (3.0, false)] {
            for degrees in [30.0f32, 60.0, 90.0, 140.0, 170.0, 180.0, -90.0, -150.0] {
                let a = degrees.to_radians();
                let before = Point::new(corner.x - side, corner.y);
                let after = Point::new(corner.x + side * a.cos(), corner.y + side * a.sin());
                let mut path = Path::polyline(&[before, corner, after]);
                if closed {
                    path.close();
                }
                let m = stroke_mesh(&path, &round, &Transform2D::IDENTITY).mesh;
                // Everything near the corner is covered by its distance to the two sides, as a round pen
                // would.
                for i in 0..24 {
                    for r in [1.0f32, 2.5, 3.4, 4.6] {
                        let b = i as f32 / 24.0 * std::f32::consts::TAU + 0.01;
                        let p = Point::new(corner.x + r * b.cos(), corner.y + r * b.sin());
                        let to = |q: Point| {
                            let d = Point::new(q.x - corner.x, q.y - corner.y);
                            let k = (((p.x - corner.x) * d.x + (p.y - corner.y) * d.y) / (side * side))
                                .clamp(0.0, 1.0);
                            ((p.x - corner.x - d.x * k).powi(2) + (p.y - corner.y - d.y * k).powi(2)).sqrt()
                        };
                        let wanted = (4.5 - to(before).min(to(after))).clamp(0.0, 1.0);
                        let got = coverage_at(&m, p.x, p.y);
                        // The third side of a closed one adds to it.
                        let off = if closed {
                            (wanted - got).max(0.0)
                        } else {
                            (wanted - got).abs()
                        };
                        assert!(
                            off < 0.12,
                            "{side} {closed} {degrees}° at {r}, {i}: {got} for {wanted}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn tight_curves_have_no_holes() {
        // A few pixels across, a curve is made of short sides with real corners between them.
        for step in 0..60 {
            let r = 1.0 + step as f32 * 0.1;
            let c = Point::new(20.0, 20.0);
            for width in [1.5f32, 2.4, 3.3, 4.8] {
                let style = StrokeStyle::new(width).cap(LineCap::Round).join(LineJoin::Round);
                let m = stroke_mesh(&Path::circle(c, r), &style, &Transform2D::IDENTITY).mesh;
                for i in 0..90 {
                    let a = (i as f32 * 4.0 + 0.3).to_radians();
                    let got = coverage_at(&m, c.x + r * a.cos(), c.y + r * a.sin());
                    assert!(got > 0.85, "radius {r}, width {width}, {i}: {got}");
                }
            }
        }
    }

    #[test]
    fn a_hole_has_soft_edges_too() {
        let mut p = Path::rect(Rect::new(10.0, 10.0, 40.0, 40.0));
        p.elements
            .extend(Path::rect(Rect::new(20.0, 20.0, 10.0, 10.0)).elements);
        let m = fill_mesh(&p, FillRule::EvenOdd, &Transform2D::IDENTITY);
        let at = |x: f32| coverage_at(&m, x, 25.0);
        // Across the outline, then across the hole: from none to all over one pixel.
        for (x, wanted) in [
            (9.4, 0.0),
            (9.75, 0.25),
            (10.25, 0.75),
            (10.6, 1.0),
            (19.4, 1.0),
            (19.75, 0.75),
            (20.25, 0.25),
            (20.6, 0.0),
            (25.0, 0.0),
        ] {
            assert!((at(x) - wanted).abs() < 0.02, "{x}: {} for {wanted}", at(x));
        }
    }

    #[test]
    fn a_fill_thinner_than_a_pixel_stays() {
        let m = fill_mesh(
            &Path::rect(Rect::new(10.0, 10.0, 40.0, 0.6)),
            FillRule::NonZero,
            &Transform2D::IDENTITY,
        );
        assert!(coverage_at(&m, 30.0, 10.3) > 0.5);
    }

    #[test]
    fn dashes_cut_the_line() {
        let line = Path::line(Point::new(0.0, 0.0), Point::new(10.0, 0.0));
        let d = dashed(&line.flatten(0.1), &[3.0, 2.0], 0.0);
        let xs: Vec<(f32, f32)> = d.iter().map(|(p, _)| (p[0].x, p.last().unwrap().x)).collect();
        assert_eq!(xs, [(0.0, 3.0), (5.0, 8.0)]);
        let d = dashed(&line.flatten(0.1), &[3.0, 2.0], 4.0);
        let xs: Vec<(f32, f32)> = d.iter().map(|(p, _)| (p[0].x, p.last().unwrap().x)).collect();
        assert_eq!(xs, [(1.0, 4.0), (6.0, 9.0)]);
    }
}

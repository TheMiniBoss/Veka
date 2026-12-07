//! Paths as triangles for a GPU renderer (with `lyon`), antialiased without multisampling.
//!
//! Each vertex carries a coverage pair `(s, k)`: the renderer's fragment shader computes
//! `clamp((1 - |s|) * k, 0, 1)`, interpolating `s`.
//!
//! - A fill: its inside at full coverage (`s = 0`), plus a fringe of half a pixel outside its outline,
//!   from half coverage on the outline to none half a pixel further (a pixel whose center is `d` outside a
//!   straight edge is covered `0.5 - d`).
//! - A stroke: tessellated half a pixel wider on each side; `s` goes from `-1` to `1` across it and `k` is
//!   its half width in pixels, so coverage falls from 1 to 0 over the last pixel of each side. A stroke
//!   thinner than a pixel is drawn one pixel wide, its opacity scaled ([`StrokeMesh::alpha`]).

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
    let lines = path.flatten(0.2 / scale);
    let mut mesh = PathMesh::default();
    if lines.is_empty() {
        return mesh;
    }
    let lp = lyon_path(&lines, true);
    let mut buffers: VertexBuffers<Point, u32> = VertexBuffers::new();
    let options = FillOptions::default()
        .with_tolerance(0.1 / scale)
        .with_fill_rule(match rule {
            FillRule::NonZero => lyon_tessellation::FillRule::NonZero,
            FillRule::EvenOdd => lyon_tessellation::FillRule::EvenOdd,
        });
    let ok = FillTessellator::new().tessellate_path(
        &lp,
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
        mesh.add(*p, t, [0.0, 1.0]);
    }
    mesh.indices = buffers.indices;
    fringe(&mut mesh, &lines, t);
    mesh
}

/// A half pixel fringe outside each outline, for antialiasing.
fn fringe(mesh: &mut PathMesh, lines: &[(Vec<Point>, bool)], t: &Transform2D) {
    let Some(inv) = t.inverse() else {
        return;
    };
    for (pts, _) in lines {
        // In pixels: the outline and its orientation (which side is outside).
        let px: Vec<Point> = pts.iter().map(|p| t.apply(*p)).collect();
        let n = px.len();
        if n < 3 {
            continue;
        }
        let area: f32 = (0..n)
            .map(|i| {
                let (a, b) = (px[i], px[(i + 1) % n]);
                a.x * b.y - b.x * a.y
            })
            .sum();
        // y goes down: a positive area turns clockwise on screen, its outside is on the left of each edge.
        let sign = if area >= 0.0 { 1.0 } else { -1.0 };
        let normal = |a: Point, b: Point| {
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let len = (dx * dx + dy * dy).sqrt();
            if len < 1e-6 {
                None
            } else {
                // Half a pixel: a pixel whose center is `d` outside is covered `0.5 - d`.
                Some(Point::new(0.5 * sign * dy / len, -0.5 * sign * dx / len))
            }
        };
        let normals: Vec<Option<Point>> = (0..n).map(|i| normal(px[i], px[(i + 1) % n])).collect();
        let add = |mesh: &mut PathMesh, p: Point, s: f32| {
            let local = inv.apply(p);
            mesh.vertices.push(PathVertex {
                position: [p.x, p.y],
                local: [local.x, local.y],
                coverage: [s, 0.5],
            });
            mesh.vertices.len() as u32 - 1
        };
        let off = |p: Point, nn: Point| Point::new(p.x + nn.x, p.y + nn.y);
        for i in 0..n {
            let (a, b) = (px[i], px[(i + 1) % n]);
            let Some(nn) = normals[i] else { continue };
            let (i0, i1) = (add(mesh, a, 0.0), add(mesh, b, 0.0));
            let (o0, o1) = (add(mesh, off(a, nn), 1.0), add(mesh, off(b, nn), 1.0));
            mesh.indices.extend_from_slice(&[i0, i1, o1, i0, o1, o0]);
            // The corner at `b`, between this edge's normal and the next one's.
            if let Some(next) = (1..n).find_map(|k| normals[(i + k) % n]) {
                let c = add(mesh, b, 0.0);
                let (p0, p1) = (add(mesh, off(b, nn), 1.0), add(mesh, off(b, next), 1.0));
                mesh.indices.extend_from_slice(&[c, p0, p1]);
            }
        }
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
    let mut lines = path.flatten(0.2 / scale);
    if !style.dash.is_empty() {
        lines = dashed(&lines, &style.dash, style.dash_phase);
    }
    if lines.is_empty() {
        return out;
    }
    // Half a pixel more on each side for the antialiasing.
    let half_px = width_px.max(1.0) * 0.5 + 0.5;
    let half = half_px / scale;
    let lp = lyon_path(&lines, false);
    let options = StrokeOptions::default()
        .with_line_width(half * 2.0)
        .with_tolerance(0.1 / scale)
        .with_miter_limit(style.miter_limit.max(1.0))
        .with_line_cap(match style.cap {
            LineCap::Butt => lyon_tessellation::LineCap::Butt,
            LineCap::Round => lyon_tessellation::LineCap::Round,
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
    // Butt ends keep the half pixel added along the path: not worth a cut.
    out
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

//! `Path`: lines and curves to fill or stroke (SwiftUI's `Path`), and how a stroke looks.
//!
//! ```
//! # use veka_graphics::Path;
//! # use veka_foundation::Point;
//! let mut p = Path::new();
//! p.move_to(Point::new(0.0, 0.0));
//! p.line_to(Point::new(100.0, 0.0));
//! p.cubic_to(Point::new(120.0, 20.0), Point::new(120.0, 60.0), Point::new(100.0, 80.0));
//! p.close();
//! let star = Path::polygon(&[Point::new(0.0, 0.0), Point::new(10.0, 20.0), Point::new(20.0, 0.0)]);
//! # let _ = (p, star);
//! ```

use veka_foundation::{Point, Rect};

/// One element of a path. Coordinates are in points, in the frame of whoever draws it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PathEl {
    MoveTo(Point),
    LineTo(Point),
    /// Quadratic Bézier: control point, end.
    QuadTo(Point, Point),
    /// Cubic Bézier: two control points, end.
    CubicTo(Point, Point, Point),
    /// Back to the start of the subpath.
    Close,
}

/// Lines and curves, in subpaths each started by a `move_to`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Path {
    pub elements: Vec<PathEl>,
}

/// How a path's inside is found.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FillRule {
    /// Inside when the outline turns around the point (SwiftUI's default).
    #[default]
    NonZero,
    /// Inside when a ray crosses the outline an odd number of times (holes of any direction).
    EvenOdd,
}

/// The ends of an open stroke.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LineCap {
    #[default]
    Butt,
    Round,
    Square,
}

/// The corners of a stroke.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LineJoin {
    #[default]
    Miter,
    Round,
    Bevel,
}

/// How a path is stroked (SwiftUI's `StrokeStyle`). Lengths in points.
#[derive(Clone, Debug, PartialEq)]
pub struct StrokeStyle {
    pub width: f32,
    pub cap: LineCap,
    pub join: LineJoin,
    pub miter_limit: f32,
    /// Lengths of the dashes and gaps, in turn (empty: a solid line).
    pub dash: Vec<f32>,
    /// Where the dash pattern starts.
    pub dash_phase: f32,
}

impl Default for StrokeStyle {
    fn default() -> Self {
        Self {
            width: 1.0,
            cap: LineCap::Butt,
            join: LineJoin::Miter,
            miter_limit: 10.0,
            dash: Vec::new(),
            dash_phase: 0.0,
        }
    }
}

impl StrokeStyle {
    /// A solid line of `width`.
    pub fn new(width: f32) -> Self {
        Self {
            width,
            ..Self::default()
        }
    }

    pub fn cap(mut self, cap: LineCap) -> Self {
        self.cap = cap;
        self
    }

    pub fn join(mut self, join: LineJoin) -> Self {
        self.join = join;
        self
    }

    pub fn miter_limit(mut self, limit: f32) -> Self {
        self.miter_limit = limit;
        self
    }

    /// Dashes and gaps, in turn (`[6, 3]`: 6 points drawn, 3 left out).
    pub fn dash(mut self, dash: impl Into<Vec<f32>>, phase: f32) -> Self {
        self.dash = dash.into();
        self.dash_phase = phase;
        self
    }
}

impl Path {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.elements.is_empty()
    }

    pub fn move_to(&mut self, p: Point) -> &mut Self {
        self.elements.push(PathEl::MoveTo(p));
        self
    }

    /// A line from the current point (a `move_to` first if the path is empty).
    pub fn line_to(&mut self, p: Point) -> &mut Self {
        self.start_if_empty(p);
        self.elements.push(PathEl::LineTo(p));
        self
    }

    pub fn quad_to(&mut self, control: Point, to: Point) -> &mut Self {
        self.start_if_empty(control);
        self.elements.push(PathEl::QuadTo(control, to));
        self
    }

    pub fn cubic_to(&mut self, c1: Point, c2: Point, to: Point) -> &mut Self {
        self.start_if_empty(c1);
        self.elements.push(PathEl::CubicTo(c1, c2, to));
        self
    }

    pub fn close(&mut self) -> &mut Self {
        if !self.elements.is_empty() {
            self.elements.push(PathEl::Close);
        }
        self
    }

    fn start_if_empty(&mut self, p: Point) {
        if self.elements.is_empty() || matches!(self.elements.last(), Some(PathEl::Close)) {
            let start = match self.elements.last() {
                Some(PathEl::Close) => self.subpath_start().unwrap_or(p),
                _ => p,
            };
            self.elements.push(PathEl::MoveTo(start));
        }
    }

    fn subpath_start(&self) -> Option<Point> {
        self.elements.iter().rev().find_map(|e| match e {
            PathEl::MoveTo(p) => Some(*p),
            _ => None,
        })
    }

    /// An arc of the circle of `center` and `radius`, from `start` to `end` (radians, clockwise on
    /// screen as the angle grows, y going down), joined to the current point by a line.
    pub fn arc(&mut self, center: Point, radius: f32, start: f32, end: f32) -> &mut Self {
        let at = |a: f32| Point::new(center.x + radius * a.cos(), center.y + radius * a.sin());
        let first = at(start);
        if self.elements.is_empty() || matches!(self.elements.last(), Some(PathEl::Close)) {
            self.elements.push(PathEl::MoveTo(first));
        } else {
            self.elements.push(PathEl::LineTo(first));
        }
        let sweep = end - start;
        let n = (sweep.abs() / std::f32::consts::FRAC_PI_2).ceil().max(1.0) as usize;
        let step = sweep / n as f32;
        // A cubic per quarter turn at most: control points at k·r along the tangents.
        let k = 4.0 / 3.0 * (step / 4.0).tan();
        for i in 0..n {
            let (a0, a1) = (start + step * i as f32, start + step * (i + 1) as f32);
            let (p0, p1) = (at(a0), at(a1));
            let c1 = Point::new(p0.x - k * radius * a0.sin(), p0.y + k * radius * a0.cos());
            let c2 = Point::new(p1.x + k * radius * a1.sin(), p1.y - k * radius * a1.cos());
            self.elements.push(PathEl::CubicTo(c1, c2, p1));
        }
        self
    }

    /// The segment from `a` to `b`.
    pub fn line(a: Point, b: Point) -> Self {
        let mut p = Path::new();
        p.move_to(a).line_to(b);
        p
    }

    /// Segments through `points`, open.
    pub fn polyline(points: &[Point]) -> Self {
        let mut p = Path::new();
        if let Some((first, rest)) = points.split_first() {
            p.move_to(*first);
            for q in rest {
                p.line_to(*q);
            }
        }
        p
    }

    /// Segments through `points`, closed.
    pub fn polygon(points: &[Point]) -> Self {
        let mut p = Self::polyline(points);
        p.close();
        p
    }

    pub fn rect(r: Rect) -> Self {
        Self::polygon(&[
            r.origin,
            Point::new(r.max_x(), r.y()),
            Point::new(r.max_x(), r.max_y()),
            Point::new(r.x(), r.max_y()),
        ])
    }

    /// A rectangle with rounded corners of `radius` (at most half its smaller side).
    pub fn rounded_rect(r: Rect, radius: f32) -> Self {
        let rad = radius.min(r.width() * 0.5).min(r.height() * 0.5).max(0.0);
        if rad <= 0.0 {
            return Self::rect(r);
        }
        use std::f32::consts::{FRAC_PI_2, PI};
        let mut p = Path::new();
        p.move_to(Point::new(r.x() + rad, r.y()));
        p.arc(Point::new(r.max_x() - rad, r.y() + rad), rad, -FRAC_PI_2, 0.0);
        p.arc(Point::new(r.max_x() - rad, r.max_y() - rad), rad, 0.0, FRAC_PI_2);
        p.arc(Point::new(r.x() + rad, r.max_y() - rad), rad, FRAC_PI_2, PI);
        p.arc(Point::new(r.x() + rad, r.y() + rad), rad, PI, PI + FRAC_PI_2);
        p.close();
        p
    }

    pub fn circle(center: Point, radius: f32) -> Self {
        Self::ellipse(Rect::new(
            center.x - radius,
            center.y - radius,
            radius * 2.0,
            radius * 2.0,
        ))
    }

    /// The ellipse inside `r`.
    pub fn ellipse(r: Rect) -> Self {
        let (cx, cy) = (r.x() + r.width() * 0.5, r.y() + r.height() * 0.5);
        let (rx, ry) = (r.width() * 0.5, r.height() * 0.5);
        // The unit circle, stretched.
        let mut unit = Path::new();
        unit.arc(Point::ZERO, 1.0, 0.0, std::f32::consts::TAU);
        unit.close();
        let map = |q: Point| Point::new(cx + q.x * rx, cy + q.y * ry);
        Path {
            elements: unit
                .elements
                .iter()
                .map(|e| match *e {
                    PathEl::MoveTo(a) => PathEl::MoveTo(map(a)),
                    PathEl::LineTo(a) => PathEl::LineTo(map(a)),
                    PathEl::QuadTo(a, b) => PathEl::QuadTo(map(a), map(b)),
                    PathEl::CubicTo(a, b, c) => PathEl::CubicTo(map(a), map(b), map(c)),
                    PathEl::Close => PathEl::Close,
                })
                .collect(),
        }
    }

    /// The smallest rectangle around every point of the path, control points included.
    pub fn bounds(&self) -> Rect {
        let mut lo = Point::new(f32::INFINITY, f32::INFINITY);
        let mut hi = Point::new(f32::NEG_INFINITY, f32::NEG_INFINITY);
        let mut add = |p: Point| {
            lo = Point::new(lo.x.min(p.x), lo.y.min(p.y));
            hi = Point::new(hi.x.max(p.x), hi.y.max(p.y));
        };
        for e in &self.elements {
            match *e {
                PathEl::MoveTo(a) | PathEl::LineTo(a) => add(a),
                PathEl::QuadTo(a, b) => {
                    add(a);
                    add(b);
                }
                PathEl::CubicTo(a, b, c) => {
                    add(a);
                    add(b);
                    add(c);
                }
                PathEl::Close => {}
            }
        }
        if lo.x > hi.x {
            return Rect::new(0.0, 0.0, 0.0, 0.0);
        }
        Rect::new(lo.x, lo.y, hi.x - lo.x, hi.y - lo.y)
    }

    /// The path as polylines, curves cut so that no point is further than `tolerance` from them. The
    /// flag says whether the subpath is closed.
    pub fn flatten(&self, tolerance: f32) -> Vec<(Vec<Point>, bool)> {
        let tol = tolerance.max(1e-4);
        let mut out: Vec<(Vec<Point>, bool)> = Vec::new();
        let mut cur: Vec<Point> = Vec::new();
        let finish = |cur: &mut Vec<Point>, closed: bool, out: &mut Vec<(Vec<Point>, bool)>| {
            if cur.len() >= 2 || (closed && cur.len() >= 3) {
                out.push((std::mem::take(cur), closed));
            } else {
                cur.clear();
            }
        };
        let mut last = Point::ZERO;
        for e in &self.elements {
            match *e {
                PathEl::MoveTo(p) => {
                    finish(&mut cur, false, &mut out);
                    cur.push(p);
                    last = p;
                }
                PathEl::LineTo(p) => {
                    if cur.is_empty() {
                        cur.push(last);
                    }
                    cur.push(p);
                    last = p;
                }
                PathEl::QuadTo(c, p) => {
                    if cur.is_empty() {
                        cur.push(last);
                    }
                    // As a cubic.
                    let c1 = Point::new(
                        last.x + (c.x - last.x) * 2.0 / 3.0,
                        last.y + (c.y - last.y) * 2.0 / 3.0,
                    );
                    let c2 = Point::new(p.x + (c.x - p.x) * 2.0 / 3.0, p.y + (c.y - p.y) * 2.0 / 3.0);
                    flatten_cubic(last, c1, c2, p, tol, &mut cur);
                    last = p;
                }
                PathEl::CubicTo(c1, c2, p) => {
                    if cur.is_empty() {
                        cur.push(last);
                    }
                    flatten_cubic(last, c1, c2, p, tol, &mut cur);
                    last = p;
                }
                PathEl::Close => {
                    if let Some(&first) = cur.first() {
                        last = first;
                    }
                    // A last point on the first one adds nothing.
                    if cur.len() > 1 && cur.last() == cur.first() {
                        cur.pop();
                    }
                    finish(&mut cur, true, &mut out);
                }
            }
        }
        finish(&mut cur, false, &mut out);
        out
    }
}

/// Appends the points of the cubic after `p0` (not included), cut in segments evenly in `t`.
fn flatten_cubic(p0: Point, p1: Point, p2: Point, p3: Point, tol: f32, out: &mut Vec<Point>) {
    // Distance of the control points to the chord, a bound on the curve's deviation.
    let dd = |a: Point, b: Point| ((a.x - b.x).powi(2) + (a.y - b.y).powi(2)).sqrt();
    let d1 = dd(
        Point::new(p1.x * 3.0 - p0.x * 2.0 - p3.x, p1.y * 3.0 - p0.y * 2.0 - p3.y),
        Point::ZERO,
    );
    let d2 = dd(
        Point::new(p2.x * 3.0 - p3.x * 2.0 - p0.x, p2.y * 3.0 - p3.y * 2.0 - p0.y),
        Point::ZERO,
    );
    let dev = d1.max(d2) / 16.0 * 3.0;
    let n = ((dev / tol).sqrt().ceil() as usize).clamp(1, 512);
    for i in 1..=n {
        let t = i as f32 / n as f32;
        let u = 1.0 - t;
        let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
        out.push(Point::new(
            a * p0.x + b * p1.x + c * p2.x + d * p3.x,
            a * p0.y + b * p1.y + c * p2.y + d * p3.y,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_circle_stays_on_its_circle() {
        let c = Path::circle(Point::new(10.0, 20.0), 5.0);
        let lines = c.flatten(0.01);
        assert_eq!(lines.len(), 1);
        assert!(lines[0].1, "closed");
        for p in &lines[0].0 {
            let r = ((p.x - 10.0).powi(2) + (p.y - 20.0).powi(2)).sqrt();
            assert!((r - 5.0).abs() < 0.02, "{r}");
        }
        let b = c.bounds();
        assert!(
            (b.x() - 5.0).abs() < 0.01 && (b.width() - 10.0).abs() < 0.01,
            "{b:?}"
        );
    }

    #[test]
    fn polylines_and_subpaths() {
        let mut p = Path::polyline(&[Point::new(0.0, 0.0), Point::new(1.0, 0.0)]);
        p.move_to(Point::new(5.0, 5.0))
            .line_to(Point::new(6.0, 5.0))
            .line_to(Point::new(6.0, 6.0));
        p.close();
        let lines = p.flatten(0.1);
        assert_eq!(lines.len(), 2);
        assert_eq!((lines[0].0.len(), lines[0].1), (2, false));
        assert_eq!((lines[1].0.len(), lines[1].1), (3, true));
        // A line after `close` starts at the closed subpath's start.
        let mut q = Path::rect(Rect::new(0.0, 0.0, 2.0, 2.0));
        q.line_to(Point::new(9.0, 9.0));
        assert_eq!(q.flatten(0.1)[1].0, [Point::new(0.0, 0.0), Point::new(9.0, 9.0)]);
    }
}

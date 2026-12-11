//! SVG path data (`d="M3 12h18"`) to a [`Path`].

use veka_foundation::Point;
use veka_graphics::Path;

/// Reads SVG path data: every command (`M L H V C S Q T A Z`, absolute and relative) is supported. Arcs
/// become cubic curves. Data that cannot be read ends the path where it stopped.
pub fn parse_path(d: &str) -> Result<Path, String> {
    let mut p = Parser {
        s: d.as_bytes(),
        i: 0,
    };
    let mut path = Path::new();
    let mut cur = Point::ZERO;
    let mut start = Point::ZERO;
    // The last control point, for `S` and `T`.
    let mut last_cubic: Option<Point> = None;
    let mut last_quad: Option<Point> = None;
    let mut cmd = 0u8;
    loop {
        p.skip_separators();
        let Some(&c) = p.s.get(p.i) else { break };
        if c.is_ascii_alphabetic() {
            cmd = c;
            p.i += 1;
        } else if cmd == 0 {
            return Err(format!("path data must start with a command, at {}", p.i));
        } else if cmd == b'M' {
            // Coordinates after a `moveto` are implicit `lineto`s.
            cmd = b'L';
        } else if cmd == b'm' {
            cmd = b'l';
        }
        let rel = cmd.is_ascii_lowercase();
        let base = if rel { cur } else { Point::ZERO };
        let at = |x: f32, y: f32| Point::new(base.x + x, base.y + y);
        let (mut next_cubic, mut next_quad) = (None, None);
        match cmd.to_ascii_uppercase() {
            b'M' => {
                let (x, y) = (p.number()?, p.number()?);
                cur = at(x, y);
                start = cur;
                path.move_to(cur);
            }
            b'L' => {
                let (x, y) = (p.number()?, p.number()?);
                cur = at(x, y);
                path.line_to(cur);
            }
            b'H' => {
                let x = p.number()?;
                cur = Point::new(if rel { cur.x + x } else { x }, cur.y);
                path.line_to(cur);
            }
            b'V' => {
                let y = p.number()?;
                cur = Point::new(cur.x, if rel { cur.y + y } else { y });
                path.line_to(cur);
            }
            b'C' => {
                let c1 = at(p.number()?, p.number()?);
                let c2 = at(p.number()?, p.number()?);
                let to = at(p.number()?, p.number()?);
                path.cubic_to(c1, c2, to);
                next_cubic = Some(c2);
                cur = to;
            }
            b'S' => {
                let c1 = reflect(last_cubic, cur);
                let c2 = at(p.number()?, p.number()?);
                let to = at(p.number()?, p.number()?);
                path.cubic_to(c1, c2, to);
                next_cubic = Some(c2);
                cur = to;
            }
            b'Q' => {
                let c = at(p.number()?, p.number()?);
                let to = at(p.number()?, p.number()?);
                path.quad_to(c, to);
                next_quad = Some(c);
                cur = to;
            }
            b'T' => {
                let c = reflect(last_quad, cur);
                let to = at(p.number()?, p.number()?);
                path.quad_to(c, to);
                next_quad = Some(c);
                cur = to;
            }
            b'A' => {
                let (rx, ry, angle) = (p.number()?, p.number()?, p.number()?);
                let (large, sweep) = (p.flag()?, p.flag()?);
                let to = at(p.number()?, p.number()?);
                arc(&mut path, cur, rx, ry, angle, large, sweep, to);
                cur = to;
            }
            b'Z' => {
                path.close();
                cur = start;
                // `Z` takes no numbers: the next one needs a command.
                cmd = 0;
            }
            _ => return Err(format!("unknown path command `{}`", cmd as char)),
        }
        last_cubic = next_cubic;
        last_quad = next_quad;
    }
    Ok(path)
}

fn reflect(control: Option<Point>, cur: Point) -> Point {
    match control {
        Some(c) => Point::new(2.0 * cur.x - c.x, 2.0 * cur.y - c.y),
        None => cur,
    }
}

struct Parser<'a> {
    s: &'a [u8],
    i: usize,
}

impl Parser<'_> {
    fn skip_separators(&mut self) {
        while let Some(&c) = self.s.get(self.i) {
            if c.is_ascii_whitespace() || c == b',' {
                self.i += 1;
            } else {
                break;
            }
        }
    }

    fn number(&mut self) -> Result<f32, String> {
        self.skip_separators();
        let start = self.i;
        let at = |i: usize| self.s.get(i).copied();
        let mut i = self.i;
        if matches!(at(i), Some(b'+' | b'-')) {
            i += 1;
        }
        let mut dot = false;
        let mut digits = false;
        while let Some(c) = at(i) {
            if c.is_ascii_digit() {
                digits = true;
            } else if c == b'.' && !dot {
                dot = true;
            } else {
                break;
            }
            i += 1;
        }
        if digits && matches!(at(i), Some(b'e' | b'E')) {
            let mut j = i + 1;
            if matches!(at(j), Some(b'+' | b'-')) {
                j += 1;
            }
            if at(j).is_some_and(|c| c.is_ascii_digit()) {
                while at(j).is_some_and(|c| c.is_ascii_digit()) {
                    j += 1;
                }
                i = j;
            }
        }
        if !digits {
            return Err(format!("a number expected at {start}"));
        }
        self.i = i;
        std::str::from_utf8(&self.s[start..i])
            .ok()
            .and_then(|t| t.parse().ok())
            .ok_or_else(|| format!("a number expected at {start}"))
    }

    /// An arc's flag: a single `0` or `1`, which may touch the next number (`a1 1 0 01 2 3`).
    fn flag(&mut self) -> Result<bool, String> {
        self.skip_separators();
        match self.s.get(self.i) {
            Some(b'0') => {
                self.i += 1;
                Ok(false)
            }
            Some(b'1') => {
                self.i += 1;
                Ok(true)
            }
            _ => Err(format!("an arc flag expected at {}", self.i)),
        }
    }
}

/// An SVG elliptical arc from `from` to `to`, as cubic curves (SVG 1.1, appendix F.6).
#[allow(clippy::too_many_arguments)]
fn arc(path: &mut Path, from: Point, rx: f32, ry: f32, angle: f32, large: bool, sweep: bool, to: Point) {
    let (mut rx, mut ry) = (rx.abs(), ry.abs());
    if rx < 1e-6 || ry < 1e-6 || (from.x == to.x && from.y == to.y) {
        path.line_to(to);
        return;
    }
    let phi = angle.to_radians();
    let (sin, cos) = phi.sin_cos();
    let (dx, dy) = ((from.x - to.x) * 0.5, (from.y - to.y) * 0.5);
    let x1 = cos * dx + sin * dy;
    let y1 = -sin * dx + cos * dy;
    // Radii too small for the two points: grown just enough.
    let l = (x1 * x1) / (rx * rx) + (y1 * y1) / (ry * ry);
    if l > 1.0 {
        let k = l.sqrt();
        rx *= k;
        ry *= k;
    }
    let num = rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1;
    let den = rx * rx * y1 * y1 + ry * ry * x1 * x1;
    let mut k = if den > 0.0 {
        (num / den).max(0.0).sqrt()
    } else {
        0.0
    };
    if large == sweep {
        k = -k;
    }
    let cx1 = k * rx * y1 / ry;
    let cy1 = -k * ry * x1 / rx;
    let cx = cos * cx1 - sin * cy1 + (from.x + to.x) * 0.5;
    let cy = sin * cx1 + cos * cy1 + (from.y + to.y) * 0.5;
    let angle_of = |ux: f32, uy: f32| uy.atan2(ux);
    let theta1 = angle_of((x1 - cx1) / rx, (y1 - cy1) / ry);
    let mut delta = angle_of((-x1 - cx1) / rx, (-y1 - cy1) / ry) - theta1;
    let tau = std::f32::consts::TAU;
    if sweep && delta < 0.0 {
        delta += tau;
    } else if !sweep && delta > 0.0 {
        delta -= tau;
    }
    // At most a quarter turn per curve.
    let n = (delta.abs() / (tau / 4.0)).ceil().max(1.0) as usize;
    let step = delta / n as f32;
    let t = 4.0 / 3.0 * (step / 4.0).tan();
    let point = |a: f32| {
        let (s, c) = a.sin_cos();
        let (x, y) = (rx * c, ry * s);
        Point::new(cx + cos * x - sin * y, cy + sin * x + cos * y)
    };
    let deriv = |a: f32| {
        let (s, c) = a.sin_cos();
        let (x, y) = (-rx * s, ry * c);
        Point::new(cos * x - sin * y, sin * x + cos * y)
    };
    let mut a = theta1;
    for i in 0..n {
        let b = a + step;
        let (p0, p3) = (point(a), if i + 1 == n { to } else { point(b) });
        let (d0, d3) = (deriv(a), deriv(b));
        path.cubic_to(
            Point::new(p0.x + t * d0.x, p0.y + t * d0.y),
            Point::new(p3.x - t * d3.x, p3.y - t * d3.y),
            p3,
        );
        a = b;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use veka_graphics::PathEl;

    #[test]
    fn commands_relative_and_absolute() {
        let p = parse_path("M3 12h18m-9 -9v18z").unwrap();
        assert_eq!(
            p.elements,
            vec![
                PathEl::MoveTo(Point::new(3.0, 12.0)),
                PathEl::LineTo(Point::new(21.0, 12.0)),
                PathEl::MoveTo(Point::new(12.0, 3.0)),
                PathEl::LineTo(Point::new(12.0, 21.0)),
                PathEl::Close,
            ]
        );
    }

    #[test]
    fn packed_numbers_and_implicit_lines() {
        let p = parse_path("M12 18l.01 0M1-2.5.5.5").unwrap();
        assert_eq!(p.elements.len(), 4);
        assert_eq!(p.elements[1], PathEl::LineTo(Point::new(12.01, 18.0)));
        assert_eq!(p.elements[3], PathEl::LineTo(Point::new(0.5, 0.5)));
    }

    #[test]
    fn arc_ends_on_its_point() {
        let p = parse_path("M3 12a9 9 0 1 0 18 0").unwrap();
        let PathEl::CubicTo(_, _, end) = *p.elements.last().unwrap() else {
            panic!("a curve expected")
        };
        assert!((end.x - 21.0).abs() < 1e-4 && (end.y - 12.0).abs() < 1e-4);
        // A half circle of radius 9 below the line (sweep 0 from left to right goes down… or up).
        let b = p.bounds();
        assert!((b.height() - 9.0).abs() < 0.6, "{b:?}");
    }

    #[test]
    fn packed_arc_flags() {
        let p = parse_path("M0 0a1 1 0 01 2 0").unwrap();
        assert!(matches!(p.elements.last(), Some(PathEl::CubicTo(..))));
    }
}

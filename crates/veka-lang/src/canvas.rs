//! `Canvas { ctx, size in … }` and `Path.…` in `.vk`: building paths, and the drawing calls of `ctx`.
//!
//! ```text
//! Canvas { ctx, size in
//!     ctx.stroke(Path.line(from: [0, 50], to: [size.width, 50]), .gray, lineWidth: 1)
//!     ctx.fill(Path.circle(x: 20, y: 50, radius: 6), .blue)
//!     ctx.drawText("0.5", x: 30, y: 42)
//! }
//! ```
//!
//! Points are `[x, y]` or `{ x, y }`; lengths are in points, angles in degrees.

use std::sync::Arc;

use veka_foundation::{Point, Rect};
use veka_ui::views::{GraphicsContext, ImageFilter};
use veka_ui::{FillRule, LineCap, LineJoin, Path, StrokeStyle};

use crate::value::{Val, to_paint};

/// The value of `ctx` in `Canvas { ctx, size in … }`.
pub(crate) const CANVAS_CTX: &str = "\u{0}GraphicsContext";

type Args = [(Option<String>, Val)];

/// The argument labelled `name`, or else the `pos`th unlabelled one.
fn arg<'a>(args: &'a Args, name: &str, pos: usize) -> Option<&'a Val> {
    args.iter()
        .find(|(l, _)| l.as_deref() == Some(name))
        .or_else(|| args.iter().filter(|(l, _)| l.is_none()).nth(pos))
        .map(|(_, v)| v)
}

fn labelled<'a>(args: &'a Args, name: &str) -> Option<&'a Val> {
    args.iter()
        .find(|(l, _)| l.as_deref() == Some(name))
        .map(|(_, v)| v)
}

fn number(v: Option<&Val>, what: &str) -> Result<f32, String> {
    v.and_then(Val::as_f64)
        .map(|n| n as f32)
        .ok_or_else(|| format!("{what} : un nombre attendu"))
}

fn point(v: Option<&Val>, what: &str) -> Result<Point, String> {
    let v = v.ok_or_else(|| format!("{what} : un point `[x, y]` attendu"))?;
    let (x, y) = match v {
        Val::Array(a) if a.len() == 2 => (a[0].as_f64(), a[1].as_f64()),
        Val::Record(_) => (
            v.get("x").and_then(|x| x.as_f64()),
            v.get("y").and_then(|y| y.as_f64()),
        ),
        _ => (None, None),
    };
    match (x, y) {
        (Some(x), Some(y)) => Ok(Point::new(x as f32, y as f32)),
        _ => Err(format!(
            "{what} : un point `[x, y]` ou `{{ x, y }}` attendu, trouvé {v}"
        )),
    }
}

fn points(v: Option<&Val>, what: &str) -> Result<Vec<Point>, String> {
    let items = v
        .and_then(Val::items)
        .ok_or_else(|| format!("{what} : un tableau de points attendu"))?;
    items.iter().map(|p| point(Some(p), what)).collect()
}

/// `x:, y:, width:, height:` (or four numbers).
fn rect(args: &Args, what: &str) -> Result<Rect, String> {
    Ok(Rect::new(
        number(arg(args, "x", 0), what)?,
        number(arg(args, "y", 1), what)?,
        number(arg(args, "width", 2), what)?,
        number(arg(args, "height", 3), what)?,
    ))
}

fn path_of(v: Option<&Val>, what: &str) -> Result<Arc<Path>, String> {
    match v {
        Some(Val::Path(p)) => Ok(p.clone()),
        Some(v) => Err(format!(
            "{what} : un chemin (`Path.…`) attendu, trouvé {}",
            v.type_name()
        )),
        None => Err(format!("{what} : un chemin (`Path.…`) attendu")),
    }
}

/// `Path.name(args)`.
pub(crate) fn path_value(name: &str, args: &Args) -> Result<Val, String> {
    let what = format!("`Path.{name}`");
    let w = what.as_str();
    let p = match name {
        "line" => Path::line(point(arg(args, "from", 0), w)?, point(arg(args, "to", 1), w)?),
        "polyline" => Path::polyline(&points(arg(args, "points", 0), w)?),
        "polygon" => Path::polygon(&points(arg(args, "points", 0), w)?),
        "rect" => Path::rect(rect(args, w)?),
        "roundedRect" => Path::rounded_rect(rect(args, w)?, number(arg(args, "cornerRadius", 4), w)?),
        "ellipse" => Path::ellipse(rect(args, w)?),
        "circle" => Path::circle(
            Point::new(number(arg(args, "x", 0), w)?, number(arg(args, "y", 1), w)?),
            number(arg(args, "radius", 2), w)?,
        ),
        "arc" => {
            let mut p = Path::new();
            p.arc(
                Point::new(number(arg(args, "x", 0), w)?, number(arg(args, "y", 1), w)?),
                number(arg(args, "radius", 2), w)?,
                number(arg(args, "from", 3), w)?.to_radians(),
                number(arg(args, "to", 4), w)?.to_radians(),
            );
            p
        }
        "quadCurve" => {
            let mut p = Path::new();
            p.move_to(point(arg(args, "from", 0), w)?);
            p.quad_to(point(arg(args, "control", 1), w)?, point(arg(args, "to", 2), w)?);
            p
        }
        "curve" => {
            let mut p = Path::new();
            p.move_to(point(arg(args, "from", 0), w)?);
            p.cubic_to(
                point(arg(args, "control1", 1), w)?,
                point(arg(args, "control2", 2), w)?,
                point(arg(args, "to", 3), w)?,
            );
            p
        }
        // Several paths as one (holes with `rule: .evenOdd`).
        "join" => {
            let mut p = Path::new();
            for item in arg(args, "paths", 0)
                .and_then(Val::items)
                .ok_or_else(|| format!("{w} : un tableau de chemins attendu"))?
            {
                p.elements
                    .extend(path_of(Some(&item), w)?.elements.iter().copied());
            }
            p
        }
        _ => {
            return Err(format!(
                "`Path.{name}` inconnu ; possibles : line, polyline, polygon, rect, roundedRect, ellipse, circle, arc, quadCurve, curve, join"
            ));
        }
    };
    Ok(Val::Path(Arc::new(p)))
}

fn sym_name(v: Option<&Val>) -> Option<&str> {
    match v {
        Some(Val::Sym(s)) => Some(s.name.as_str()),
        Some(Val::Str(s)) => Some(s),
        _ => None,
    }
}

/// `ctx.name(args)` on the canvas's context.
pub(crate) fn context_call(g: &mut GraphicsContext<'_>, name: &str, args: &Args) -> Result<(), String> {
    let what = format!("`ctx.{name}`");
    let w = what.as_str();
    let paint = |i: usize| -> Result<veka_colora::Paint, String> {
        let v = arg(args, "with", i).ok_or_else(|| format!("{w} : une couleur ou un dégradé attendu"))?;
        to_paint(v).map_err(|m| format!("{w} : {m}"))
    };
    match name {
        "fill" => {
            let rule = match sym_name(labelled(args, "rule")) {
                None | Some("nonZero") => FillRule::NonZero,
                Some("evenOdd") => FillRule::EvenOdd,
                Some(o) => {
                    return Err(format!(
                        "{w} : `rule: .{o}` inconnu ; possibles : .nonZero, .evenOdd"
                    ));
                }
            };
            g.fill_with(path_of(arg(args, "path", 0), w)?, paint(1)?, rule);
        }
        "stroke" => {
            let mut style = StrokeStyle::new(match labelled(args, "lineWidth") {
                Some(v) => number(Some(v), w)?,
                None => 1.0,
            });
            style.cap = match sym_name(labelled(args, "lineCap")) {
                None | Some("butt") => LineCap::Butt,
                Some("round") => LineCap::Round,
                Some("square") => LineCap::Square,
                Some(o) => {
                    return Err(format!(
                        "{w} : `lineCap: .{o}` inconnu ; possibles : .butt, .round, .square"
                    ));
                }
            };
            style.join = match sym_name(labelled(args, "lineJoin")) {
                None | Some("miter") => LineJoin::Miter,
                Some("round") => LineJoin::Round,
                Some("bevel") => LineJoin::Bevel,
                Some(o) => {
                    return Err(format!(
                        "{w} : `lineJoin: .{o}` inconnu ; possibles : .miter, .round, .bevel"
                    ));
                }
            };
            if let Some(v) = labelled(args, "miterLimit") {
                style.miter_limit = number(Some(v), w)?;
            }
            if let Some(v) = labelled(args, "dash") {
                let items = v
                    .items()
                    .ok_or_else(|| format!("{w} : `dash:` un tableau de longueurs attendu"))?;
                style.dash = items
                    .iter()
                    .map(|d| number(Some(d), w))
                    .collect::<Result<_, _>>()?;
            }
            if let Some(v) = labelled(args, "dashPhase") {
                style.dash_phase = number(Some(v), w)?;
            }
            g.stroke_with(path_of(arg(args, "path", 0), w)?, paint(1)?, style);
        }
        "drawText" => {
            let text = match arg(args, "text", 0) {
                Some(Val::Str(s)) => s.to_string(),
                Some(v) => v.to_string(),
                None => return Err(format!("{w} : un texte attendu")),
            };
            let at = Point::new(number(arg(args, "x", 1), w)?, number(arg(args, "y", 2), w)?);
            let mut style = g.environment().text_style();
            if let Some(v) = labelled(args, "size") {
                style.size = number(Some(v), w)?;
            }
            if let Some(v) = labelled(args, "color") {
                let p = to_paint(v).map_err(|m| format!("{w} : {m}"))?;
                style.color = g.environment().color(&p);
            }
            g.draw_text_styled(&text, at, style);
        }
        "drawImage" => {
            let Some(Val::Image(img)) = arg(args, "image", 0) else {
                return Err(format!("{w} : une image (`loadImage(…)`) attendue"));
            };
            let img = img.clone();
            let r = Rect::new(
                number(arg(args, "x", 1), w)?,
                number(arg(args, "y", 2), w)?,
                number(arg(args, "width", 3), w)?,
                number(arg(args, "height", 4), w)?,
            );
            let filter = match sym_name(labelled(args, "interpolation")) {
                Some("none") => ImageFilter::Nearest,
                Some("auto") => ImageFilter::Auto,
                _ => ImageFilter::Linear,
            };
            match labelled(args, "tint") {
                // Its colors multiplied by the tint (a white sprite takes its color).
                Some(t) => {
                    let tint = to_paint(t).map_err(|m| format!("{w} : `tint:` : {m}"))?;
                    g.draw_image_tinted(&img, r, Rect::new(0.0, 0.0, 1.0, 1.0), filter, tint);
                }
                None => g.draw_image_region(&img, r, Rect::new(0.0, 0.0, 1.0, 1.0), filter),
            }
        }
        "clip" => g.clip(rect(args, w)?),
        "translate" => g.translate(number(arg(args, "x", 0), w)?, number(arg(args, "y", 1), w)?),
        "scale" => {
            let x = number(arg(args, "x", 0), w)?;
            let y = match arg(args, "y", 1) {
                Some(v) => number(Some(v), w)?,
                None => x,
            };
            g.scale(x, y);
        }
        "rotate" => g.rotate(number(arg(args, "degrees", 0), w)?.to_radians()),
        "opacity" => g.opacity(number(arg(args, "opacity", 0), w)?),
        _ => {
            return Err(format!(
                "`ctx.{name}` inconnu ; possibles : fill, stroke, drawText, drawImage, clip, translate, scale, rotate, opacity, drawLayer"
            ));
        }
    }
    Ok(())
}

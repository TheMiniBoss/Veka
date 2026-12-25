//! The ambient background behind an opaque content: it shows nothing, so it is not drawn, and does not ask
//! for a new picture ten times a second.

use veka_colora::Paint;
use veka_foundation::{Rect, Size};
use veka_graphics::{DrawCommand, DrawList, Shape};

/// How far around its rectangle a material may read what is behind it.
const REACH: f32 = 48.0;

/// Past this many pieces, the background counts as seen: a few panels cover a window, not dozens.
const MAX_PIECES: usize = 32;

/// Removes the ambient meshes of `list` that opaque rectangles cover entirely in a window of `size`. When
/// none is left, the list no longer drifts.
pub(crate) fn drop_hidden(list: &mut DrawList, size: Size) {
    if !list.waves.drifting {
        return;
    }
    let window = Rect::new(0.0, 0.0, size.width, size.height);
    let mut seen = false;
    let mut i = 0;
    while i < list.commands.len() {
        let mesh = match &list.commands[i] {
            DrawCommand::FillShape {
                shape: Shape::Rectangle,
                rect,
                paint: Paint::Mesh(_),
            } => *rect,
            _ => {
                i += 1;
                continue;
            }
        };
        if hidden(&list.commands[i + 1..], intersection(mesh, window)) {
            list.commands.remove(i);
        } else {
            seen = true;
            i += 1;
        }
    }
    list.waves.drifting = seen;
}

/// Whether `commands`, drawn over `area`, cover it with opaque rectangles before anything reads it.
fn hidden(commands: &[DrawCommand], area: Option<Rect>) -> bool {
    let mut left: Vec<Rect> = area.into_iter().collect();
    // The clips open since the area was drawn: the rectangle they leave, `None` when it is not a plain one.
    let mut clips: Vec<Option<Rect>> = Vec::new();
    // Inside a transform, a layer or a group, nothing counts as opaque.
    let mut inside = 0i32;
    for c in commands {
        if left.is_empty() {
            return true;
        }
        match c {
            DrawCommand::PushClip { shape, rect } => clips.push(match (clips.last(), shape) {
                (Some(None), _) => None,
                (Some(Some(outer)), Shape::Rectangle) => intersection(*outer, *rect),
                (None, Shape::Rectangle) if inside == 0 => Some(*rect),
                _ => None,
            }),
            DrawCommand::PopClip => {
                clips.pop();
            }
            DrawCommand::PushTransform(_)
            | DrawCommand::PushLayer { .. }
            | DrawCommand::PushGroup { .. }
            | DrawCommand::PushShader { .. } => inside += 1,
            DrawCommand::PopTransform | DrawCommand::PopLayer | DrawCommand::PopGroup => inside -= 1,
            DrawCommand::Backdrop { rect, .. } => {
                // A material shows what is behind it. Under a transform, its place is not known here.
                let reach = Rect::new(
                    rect.x() - REACH,
                    rect.y() - REACH,
                    rect.width() + 2.0 * REACH,
                    rect.height() + 2.0 * REACH,
                );
                if inside > 0 || left.iter().any(|r| intersection(*r, reach).is_some()) {
                    return false;
                }
            }
            DrawCommand::FillShape {
                shape: Shape::Rectangle,
                rect,
                paint: Paint::Solid(color),
            } if inside == 0 && color.a >= 1.0 => {
                let cover = match clips.last() {
                    None => Some(*rect),
                    Some(None) => None,
                    Some(Some(clip)) => intersection(*rect, *clip),
                };
                if let Some(cover) = cover {
                    left = left.iter().flat_map(|r| without(*r, cover)).collect();
                    if left.len() > MAX_PIECES {
                        return false;
                    }
                }
            }
            _ => {}
        }
    }
    left.is_empty()
}

/// What `a` and `b` share, unless it is empty.
fn intersection(a: Rect, b: Rect) -> Option<Rect> {
    let (x0, y0) = (a.x().max(b.x()), a.y().max(b.y()));
    let (x1, y1) = (a.max_x().min(b.max_x()), a.max_y().min(b.max_y()));
    (x1 > x0 && y1 > y0).then(|| Rect::new(x0, y0, x1 - x0, y1 - y0))
}

/// The pieces of `r` that `cover` leaves. Slivers thinner than a hundredth of a point (rounding) are gone.
fn without(r: Rect, cover: Rect) -> Vec<Rect> {
    let Some(c) = intersection(r, cover) else {
        return vec![r];
    };
    let edge = |x0: f32, y0: f32, x1: f32, y1: f32| {
        (x1 - x0 > 0.01 && y1 - y0 > 0.01).then(|| Rect::new(x0, y0, x1 - x0, y1 - y0))
    };
    [
        edge(r.x(), r.y(), r.max_x(), c.y()),
        edge(r.x(), c.max_y(), r.max_x(), r.max_y()),
        edge(r.x(), c.y(), c.x(), c.max_y()),
        edge(c.max_x(), c.y(), r.max_x(), c.max_y()),
    ]
    .into_iter()
    .flatten()
    .collect()
}

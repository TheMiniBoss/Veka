//! Gestures in `.vk`, as in SwiftUI:
//!
//! ```text
//! Circle()
//!     .gesture(DragGesture(minimumDistance: 0)
//!         .onChanged { v in offset = v.translation }
//!         .onEnded { v in offset = { width: 0, height: 0 } })
//!     .onHover { inside in survol = inside }
//! ```
//!
//! Values are records: a drag `{ location, startLocation, translation, velocity, predictedEndLocation,
//! predictedEndTranslation, time }` (points `{ x, y }`, sizes `{ width, height }`), a tap `{ location, count }`, a
//! pinch `{ magnification, startLocation }`, a turn `{ rotation, startLocation }` (degrees, clockwise), a long press
//! `{ location, modifiers }` (`.onChanged` of a long press gets a boolean: held or not), a hover `{ active, location }`, the wheel `{ location, delta,
//! phase }`, a geometry `{ x, y, width, height }`.

use std::rc::Rc;

use veka_foundation::{Point, Rect, ScrollPhase, Vector};
use veka_ui::views::{
    DragGesture, DragValue, Gesture, HoverPhase, LongPressGesture, LongPressValue, MagnifyGesture,
    MagnifyValue, RotateGesture, RotateValue, ScrollWheelValue, SpatialTapGesture, SpatialTapValue,
};

use crate::eval::Handler;
use crate::value::Val;

/// The names of the gestures.
pub(crate) const GESTURES: &[&str] = &[
    "DragGesture",
    "SpatialTapGesture",
    "MagnifyGesture",
    "RotateGesture",
    "LongPressGesture",
];

/// The modifiers of gestures that take a closure with a value (outside the schema).
pub(crate) const MODIFIERS: &[&str] = &[
    "gesture",
    "highPriorityGesture",
    "simultaneousGesture",
    "onHover",
    "onContinuousHover",
    "onScrollWheel",
    "onGeometryChange",
];

type Args = [(Option<String>, Val)];

fn labelled<'a>(args: &'a Args, name: &str) -> Option<&'a Val> {
    args.iter()
        .find(|(l, _)| l.as_deref() == Some(name))
        .map(|(_, v)| v)
}

fn point(p: Point) -> Val {
    Val::record([("x", Val::Float(p.x.into())), ("y", Val::Float(p.y.into()))])
}

fn size(v: Vector) -> Val {
    Val::record([
        ("width", Val::Float(v.x.into())),
        ("height", Val::Float(v.y.into())),
    ])
}

fn drag(v: DragValue) -> Val {
    Val::record([
        ("location", point(v.location)),
        ("startLocation", point(v.start_location)),
        ("translation", size(v.translation)),
        ("velocity", size(v.velocity)),
        ("predictedEndLocation", point(v.predicted_end_location)),
        ("predictedEndTranslation", size(v.predicted_end_translation)),
        ("time", Val::Float(v.time)),
        ("modifiers", modifiers(v.modifiers)),
    ])
}

/// The keys held: `{ shift, control, option, command }` (`command`: ⌘, or the Windows key).
fn modifiers(m: veka_foundation::Modifiers) -> Val {
    use veka_foundation::Modifiers as M;
    Val::record([
        ("shift", Val::Bool(m.contains(M::SHIFT))),
        ("control", Val::Bool(m.contains(M::CONTROL))),
        ("option", Val::Bool(m.contains(M::ALT))),
        ("command", Val::Bool(m.contains(M::META))),
    ])
}

/// `.left`, `.right`, `.middle` (or the same as text).
fn button_of(v: &Val) -> Option<veka_ui::PointerButton> {
    let name = match v {
        Val::Sym(s) => s.name.as_str(),
        Val::Str(s) => s,
        _ => return None,
    };
    Some(match name {
        "left" | "primary" => veka_ui::PointerButton::Primary,
        "right" | "secondary" => veka_ui::PointerButton::Secondary,
        "middle" => veka_ui::PointerButton::Middle,
        _ => return None,
    })
}

fn tap(v: SpatialTapValue) -> Val {
    Val::record([
        ("location", point(v.location)),
        ("count", Val::Int(v.count.into())),
        (
            "button",
            Val::Str(Rc::from(match v.button {
                veka_ui::PointerButton::Primary => "left",
                veka_ui::PointerButton::Secondary => "right",
                veka_ui::PointerButton::Middle => "middle",
            })),
        ),
        ("modifiers", modifiers(v.modifiers)),
    ])
}

fn magnify(v: MagnifyValue) -> Val {
    Val::record([
        ("magnification", Val::Float(v.magnification.into())),
        ("startLocation", point(v.start_location)),
    ])
}

fn rotate(v: RotateValue) -> Val {
    Val::record([
        ("rotation", Val::Float(v.rotation.into())),
        ("startLocation", point(v.start_location)),
    ])
}

fn long_press(v: LongPressValue) -> Val {
    Val::record([
        ("location", point(v.location)),
        ("modifiers", modifiers(v.modifiers)),
    ])
}

pub(crate) fn hover(p: HoverPhase) -> Val {
    Val::record([
        ("active", Val::Bool(p.location().is_some())),
        ("location", point(p.location().unwrap_or(Point::ZERO))),
    ])
}

pub(crate) fn wheel(w: ScrollWheelValue) -> Val {
    let phase = match w.phase {
        ScrollPhase::Began => "began",
        ScrollPhase::Changed => "changed",
        ScrollPhase::Ended => "ended",
        ScrollPhase::Wheel => "wheel",
    };
    Val::record([
        ("location", point(w.location)),
        (
            "delta",
            Val::record([
                ("x", Val::Float(w.delta.x.into())),
                ("y", Val::Float(w.delta.y.into())),
            ]),
        ),
        ("phase", Val::Str(Rc::from(phase))),
    ])
}

pub(crate) fn rect(r: Rect) -> Val {
    Val::record([
        ("x", Val::Float(r.x().into())),
        ("y", Val::Float(r.y().into())),
        ("width", Val::Float(r.width().into())),
        ("height", Val::Float(r.height().into())),
    ])
}

/// `DragGesture(minimumDistance: 0)`, `SpatialTapGesture(count: 2)`, `MagnifyGesture()`, `RotateGesture()`,
/// `LongPressGesture(minimumDuration: 1)`.
pub(crate) fn gesture_value(name: &str, args: &Args) -> Result<Val, String> {
    let number = |label: &str| -> Result<Option<f64>, String> {
        match labelled(args, label).or_else(|| args.iter().find(|(l, _)| l.is_none()).map(|(_, v)| v)) {
            None => Ok(None),
            Some(v) => v
                .as_f64()
                .map(Some)
                .ok_or_else(|| format!("`{name}({label}:)`: a number is expected")),
        }
    };
    let g = match name {
        "DragGesture" => {
            let mut g = DragGesture::new();
            if let Some(d) = number("minimumDistance")? {
                g = g.minimum_distance(d as f32);
            }
            Gesture::Drag(g)
        }
        "SpatialTapGesture" => {
            let mut g = SpatialTapGesture::new();
            if let Some(n) = number("count")? {
                g = g.count(n.round().max(1.0) as u32);
            }
            // `buttons: [.left, .right]`, or `button: .right`.
            if let Some(b) = labelled(args, "buttons").or_else(|| labelled(args, "button")) {
                let list = match b {
                    Val::Array(a) => a.iter().map(button_of).collect::<Option<Vec<_>>>(),
                    v => button_of(v).map(|b| vec![b]),
                };
                let list = list.ok_or_else(|| {
                    format!("`{name}(button:)`: `.left`, `.right` or `.middle` is expected")
                })?;
                g = g.buttons(list);
            }
            Gesture::SpatialTap(g)
        }
        "RotateGesture" => Gesture::Rotate(RotateGesture::new()),
        "LongPressGesture" => {
            let mut g = LongPressGesture::new();
            if let Some(s) = number("minimumDuration")? {
                g = g.minimum_duration(s);
            }
            if labelled(args, "maximumDistance").is_some()
                && let Some(d) = number("maximumDistance")?
            {
                g = g.maximum_distance(d as f32);
            }
            Gesture::LongPress(g)
        }
        _ => Gesture::Magnify(MagnifyGesture::new()),
    };
    Ok(Val::Gesture(Rc::new(g)))
}

/// `gesture.onChanged { v in … }`, `.onEnded { v in … }`.
pub(crate) fn with_callback(g: &Gesture, name: &str, h: Handler) -> Result<Val, String> {
    let g = match (g.clone(), name) {
        (Gesture::Drag(d), "onChanged") => Gesture::Drag(d.on_changed(move |v| h(drag(v)))),
        (Gesture::Drag(d), "onEnded") => Gesture::Drag(d.on_ended(move |v| h(drag(v)))),
        (Gesture::SpatialTap(t), "onEnded") => Gesture::SpatialTap(t.on_ended(move |v| h(tap(v)))),
        (Gesture::Magnify(m), "onChanged") => Gesture::Magnify(m.on_changed(move |v| h(magnify(v)))),
        (Gesture::Magnify(m), "onEnded") => Gesture::Magnify(m.on_ended(move |v| h(magnify(v)))),
        (Gesture::Rotate(r), "onChanged") => Gesture::Rotate(r.on_changed(move |v| h(rotate(v)))),
        (Gesture::Rotate(r), "onEnded") => Gesture::Rotate(r.on_ended(move |v| h(rotate(v)))),
        (Gesture::LongPress(l), "onChanged") => {
            Gesture::LongPress(l.on_changed(move |held| h(Val::Bool(held))))
        }
        (Gesture::LongPress(l), "onEnded") => Gesture::LongPress(l.on_ended(move |v| h(long_press(v)))),
        (g, _) => {
            let possible = match g {
                Gesture::SpatialTap(_) => "onEnded",
                _ => "onChanged, onEnded",
            };
            return Err(format!("`{g:?}` has no `.{name}`; possible: {possible}"));
        }
    };
    Ok(Val::Gesture(Rc::new(g)))
}

/// The drag and drop modifiers: `.draggable(…)`, `.dropDestination(for:…) { items, location in … }`,
/// `.help(…)`, `.onMove { ids, target, after in … }`.
pub(crate) const DRAG_MODIFIERS: &[&str] = &[
    "draggable",
    "dropDestination",
    "dropAccepts",
    "dropHint",
    "dropOperation",
    "dropOperations",
    "dragOperations",
    "onDragEnded",
    "behindWindow",
    "onDropMove",
    "onRightClick",
    "contextMenuAccepts",
    "help",
    "onMove",
    "onEditingChanged",
    "onScrollGeometryChange",
    "fileImporter",
    "scrollTransition",
    "visualEffect",
    "onScrollVisibilityChange",
    "scrollPosition",
    "fileExporter",
];

/// A list key as a value.
pub(crate) fn key_val(k: veka_ui::Key) -> Val {
    match k {
        veka_ui::Key::Int(i) => Val::Int(i),
        veka_ui::Key::Str(s) => Val::Str(s),
    }
}

/// What a drop does, as a value: `"copy"`, `"move"`, `"link"`, or `"none"`.
pub(crate) fn operation_val(o: Option<veka_foundation::DropOperation>) -> Val {
    Val::Str(Rc::from(o.map_or("none", |o| o.name())))
}

/// `"copy"` or `.copy`. `Some(None)`: `"none"`.
pub(crate) fn operation_of(v: &Val) -> Option<Option<veka_foundation::DropOperation>> {
    let name = match v {
        Val::Str(s) => s.to_string(),
        Val::Sym(s) => s.name.to_string(),
        _ => return None,
    };
    match name.as_str() {
        "none" => Some(None),
        n => veka_foundation::DropOperation::from_name(n).map(Some),
    }
}

pub(crate) fn point_val(p: Point) -> Val {
    point(p)
}

/// A `ScrollGeometry` for `.onScrollGeometryChange { g in … }`: `g.offsetY`, `g.contentHeight`, `g.height`,
/// `g.atBottom`…
pub(crate) fn scroll_geometry_val(g: veka_ui::views::ScrollGeometry) -> Val {
    let f = |v: f32| Val::Float(v as f64);
    Val::record([
        ("offsetX", f(g.content_offset.x)),
        ("offsetY", f(g.content_offset.y)),
        ("contentWidth", f(g.content_size.width)),
        ("contentHeight", f(g.content_size.height)),
        ("width", f(g.container_size.width)),
        ("height", f(g.container_size.height)),
        ("atBottom", Val::Bool(g.is_at_bottom())),
    ])
}

/// A key for `.onKeyPress { press in … }`.
pub(crate) fn key_press_val(press: veka_ui::views::KeyPress) -> Val {
    use veka_foundation::Modifiers as M;
    let m = press.modifiers;
    Val::record([
        ("key", Val::from(press.key.id())),
        ("shortcut", Val::from(veka_foundation::shortcut_id(press.key, m))),
        (
            "label",
            Val::from(veka_foundation::shortcut_label(
                press.key,
                m,
                cfg!(target_os = "macos"),
            )),
        ),
        ("shift", Val::Bool(m.contains(M::SHIFT))),
        ("control", Val::Bool(m.contains(M::CONTROL))),
        ("alt", Val::Bool(m.contains(M::ALT))),
        ("meta", Val::Bool(m.contains(M::META))),
        ("repeat", Val::Bool(press.repeat)),
    ])
}

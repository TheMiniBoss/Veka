//! The `veka/dock` plugin: panels laid out in zones, splits and tabs, that the person rearranges by
//! dragging a tab onto a side or the center of a zone.
//!
//! ```text
//! @State var layout = ""
//!
//! dock.Space(layout: $layout) {
//!     dock.Panel(id: "scene", title: "Scene") { Tree() }
//!     dock.Panel(id: "inspector", title: "Inspector") { Inspector() }
//!     dock.Panel(id: "viewport", title: "Viewport", closable: false) { Viewport() }
//! }
//! ```
//!
//! The layout lives in a text state of the app ([`layout::DockLayout`]): the app saves it where it wants
//! (`.onChange(of: layout) { … }`), and gives the starting layout by putting its text in the state. A
//! double click on a tab puts its panel in its own window; a double click on that window's bar docks it
//! back. A tab dropped away from the sides and the middle of a zone floats inside the space; such a panel
//! is moved by its bar, and docked by dropping its bar on a side or the middle of a zone. The functions
//! `dock.hidden`, `dock.floating`, `dock.overlays`, `dock.show`, `dock.close`, `dock.float`, `dock.overlay`
//! and `dock.dock` read and change a layout's text.

pub mod layout;

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::{CStr, CString, c_void};
use std::rc::Rc;
use std::sync::atomic::{AtomicI64, Ordering};

use veka_plugin::veka::{
    VekaColor, VekaContext, VekaDragItem, VekaDragValue, VekaElement, VekaGesturePriority, VekaHierarchy,
    VekaParam, VekaState,
};
use veka_plugin::{Binding, Element, Plugin, Value, ViewCall, veka};

use crate::layout::{DockLayout, Group, Node, Path, Side};

/// The kind of the drag of a tab: its data is the id of the panel.
const KIND: &CStr = c"veka.dock.panel";

fn init(plugin: &mut Plugin) -> Result<(), String> {
    if !plugin.can_build_views() {
        return Err("this Veka cannot build the views of plugins (plugin interface 1.2 needed)".into());
    }
    plugin.view("Space", space)?.view("Panel", panel)?;
    functions(plugin)?;
    Ok(())
}

// --- Functions on the text of a layout -------------------------------------------------------------------

fn text_arg(args: &[Value], i: usize, what: &str) -> Result<String, String> {
    match args.get(i) {
        Some(Value::Text(t)) => Ok(t.clone()),
        _ => Err(format!("{what}: a text expected")),
    }
}

/// `dock.hidden(layout)`, `dock.floating(layout)`, `dock.overlays(layout)`: the ids of the closed panels,
/// of those in their own window, of those floating inside the space.
/// `dock.show(layout, id)`, `dock.close(layout, id)`, `dock.dock(layout, id)`, `dock.activate(layout, id)`
/// (shown again when closed, its tab chosen, its group over the others),
/// `dock.float(layout, id, x, y, width, height)`, `dock.overlay(layout, id, x, y, width, height)`: the
/// layout's text, changed.
fn functions(plugin: &mut Plugin) -> Result<(), String> {
    let list = |ids: Vec<String>| Value::List(ids.into_iter().map(Value::Text).collect());
    plugin
        .function("hidden", move |args| {
            Ok(list(
                DockLayout::parse(&text_arg(args, 0, "hidden(layout)")?).hidden,
            ))
        })?
        .function("floating", move |args| {
            let l = DockLayout::parse(&text_arg(args, 0, "floating(layout)")?);
            Ok(list(l.floating.into_iter().map(|(id, _)| id).collect()))
        })?
        .function("overlays", move |args| {
            let l = DockLayout::parse(&text_arg(args, 0, "overlays(layout)")?);
            Ok(list(l.overlays.into_iter().flat_map(|g| g.panels).collect()))
        })?;
    type Change = fn(&mut DockLayout, &str) -> bool;
    let changes: [(&str, Change); 4] = [
        ("show", |l, id| l.show(id)),
        ("activate", |l, id| l.bring_forward(id)),
        ("close", |l, id| l.close(id)),
        ("dock", |l, id| l.unfloat(id)),
    ];
    for (name, f) in changes {
        plugin.function(name, move |args| {
            let mut l = DockLayout::parse(&text_arg(args, 0, "the layout")?);
            f(&mut l, &text_arg(args, 1, "the id of a panel")?);
            Ok(Value::Text(l.to_text()))
        })?;
    }
    for (name, inside) in [("float", false), ("overlay", true)] {
        plugin.function(name, move |args| {
            let mut l = DockLayout::parse(&text_arg(args, 0, "the layout")?);
            let id = text_arg(args, 1, "the id of a panel")?;
            let n: Vec<f32> = args
                .get(2..)
                .unwrap_or_default()
                .iter()
                .filter_map(|v| v.as_number().map(|n| n as f32))
                .collect();
            let frame = match n[..] {
                [x, y, w, h] => [x, y, w, h],
                _ => [40.0, 40.0, 360.0, 260.0],
            };
            if inside {
                l.overlay(&id, frame);
            } else {
                l.float(&id, frame);
            }
            Ok(Value::Text(l.to_text()))
        })?;
    }
    Ok(())
}

veka_plugin::veka_plugin!(init);

// --- dock.Panel ------------------------------------------------------------------------------------------

/// `dock.Panel(id:, title:, closable:) { … }`: its content. Its arguments are read by the space around.
fn panel(call: &mut ViewCall) -> Result<Element, String> {
    let mut items = call.take_children();
    Ok(match items.len() {
        1 => items.pop().unwrap_or_else(|| Element::vstack(0.0, Vec::new())),
        _ => Element::vstack(0.0, items),
    })
}

/// A panel declared in a space.
#[derive(Clone, Debug)]
struct PanelInfo {
    id: String,
    title: String,
    closable: bool,
}

// --- The runtime of a space ------------------------------------------------------------------------------

/// What a callback of a space acts on: its index is in the `user` pointer, with the space's number.
#[derive(Clone, Debug)]
enum Target {
    /// Shows the tab `index` of the zone.
    Tab(Path, usize),
    /// Closes the panel.
    Close(String),
    /// A zone of tabs: drops, and its size.
    Zone(Path),
    /// The shares of a cut.
    Split(Path),
    /// Puts the panel in its own window, next to the zone `Path`.
    Float(String, Path),
    /// The window of a floating panel: moved, closed, or docked back.
    Floating(String),
    /// The whole space: drops, and its rectangle.
    Space,
    /// The bar of a group floating inside the space (named by its first panel): moved, docked back.
    Overlay(String),
    /// The corner of a group floating inside the space: resized.
    Grip(String),
    /// Puts the panel floating inside the space in its own window.
    PopOut(String),
    /// A tab of a group floating inside the space (its first panel, the index): shown on click, and its
    /// rectangle.
    GroupTab(String, usize),
    /// The tab bar of a group floating inside the space: its rectangle.
    GroupBar(String),
    /// The tab bar of a zone: its rectangle.
    Bar(Path),
    /// A tab of a zone (its index): its rectangle.
    TabAt(Path, usize),
    /// A click in a panel or on its tab: it becomes the focused panel (`focused:`).
    Focus(String),
}

/// A space between two evaluations: what its callbacks need.
struct Runtime {
    layout: Option<Rc<Binding>>,
    /// `focused:`: the text state that holds the id of the panel the person last clicked in.
    focused: Option<Rc<Binding>>,
    /// `allowNativeWindows:` (true by default): panels may go in their own window; false: they float inside
    /// the space instead (a host with one window).
    native: bool,
    panels: Vec<PanelInfo>,
    targets: Vec<Target>,
    /// The rectangle of each zone of tabs in the window (x, y, width, height), from its geometry.
    sizes: HashMap<Path, [f32; 4]>,
    /// The rectangle of the space in the window.
    space: [f32; 4],
    /// The rectangle of each tab bar, and of each tab (its zone, its index), in the window.
    bars: HashMap<Path, [f32; 4]>,
    tabs: HashMap<(Path, usize), [f32; 4]>,
    /// The state that shows where a drag would drop (`"0.1:left"`, or `"float:x:y:w:h"`), to draw it.
    hover: *mut VekaState,
    /// The state of a panel inside the space being moved: `"id move dx dy"`.
    moving: *mut VekaState,
    /// The state that holds the size of the space (`"w h"`): a new size builds the space again, so that the
    /// floating groups are kept inside it (a window opened smaller than when they were placed).
    size: *mut VekaState,
    /// The groups floating inside the space, from the last build.
    overlays: Vec<Group>,
    /// The rectangle of the tab bar of each group (by its first panel), and of each of its tabs.
    group_bars: HashMap<String, [f32; 4]>,
    group_tabs: HashMap<(String, usize), [f32; 4]>,
}

thread_local! {
    static SPACES: RefCell<HashMap<i64, Runtime>> = RefCell::new(HashMap::new());
}

/// The number of the next space.
static NEXT: AtomicI64 = AtomicI64::new(1);

/// Bits of `user` for the index of the target; the rest is the space's number.
const TARGET_BITS: u32 = 20;

fn user_of(space: i64, target: usize) -> *mut c_void {
    (((space as usize) << TARGET_BITS) | target) as *mut c_void
}

/// The space and the target of a callback.
fn target_of(user: *mut c_void) -> (i64, usize) {
    let u = user as usize;
    ((u >> TARGET_BITS) as i64, u & ((1 << TARGET_BITS) - 1))
}

/// Runs `f` on the space and the target of a callback.
fn with_target<R>(user: *mut c_void, f: impl FnOnce(&mut Runtime, Target) -> R) -> Option<R> {
    let (space, index) = target_of(user);
    SPACES.with(|s| {
        let mut s = s.borrow_mut();
        let rt = s.get_mut(&space)?;
        let t = rt.targets.get(index)?.clone();
        Some(f(rt, t))
    })
}

/// Changes the layout of a space: read from its state, fitted to its panels, changed by `f`, and written
/// back when `f` says it changed.
fn change(rt: &Runtime, f: impl FnOnce(&mut DockLayout) -> bool) {
    let Some(b) = rt.layout.clone() else {
        return;
    };
    let ids: Vec<String> = rt.panels.iter().map(|p| p.id.clone()).collect();
    let mut l = DockLayout::parse(b.get().as_str().unwrap_or(""));
    l.fit(&ids);
    if !rt.native {
        l.windows_inside([rt.space[0], rt.space[1]]);
    }
    if f(&mut l) {
        b.set(l.to_text());
    }
}

fn set_text(state: *mut VekaState, text: &str) {
    let api = veka();
    // SAFETY: a state of the space, alive while the space is shown.
    unsafe {
        let now = (api.state_get_string)(std::ptr::null_mut(), state);
        let same = !now.is_null() && CStr::from_ptr(now).to_bytes() == text.as_bytes();
        if !same {
            let c = CString::new(text).unwrap_or_default();
            (api.state_set_string)(std::ptr::null_mut(), state, c.as_ptr());
        }
    }
}

fn get_text(state: *mut VekaState) -> String {
    // SAFETY: a state of the space, alive while the space is shown.
    unsafe {
        let p = (veka().state_get_string)(std::ptr::null_mut(), state);
        if p.is_null() {
            String::new()
        } else {
            CStr::from_ptr(p).to_string_lossy().into_owned()
        }
    }
}

fn set_hover(rt: &Runtime, text: &str) {
    set_text(rt.hover, text);
}

/// Where a drop at the point `(x, y)` of the window puts a panel.
enum Place {
    /// On a side or in the tabs of a zone.
    Dock(Path, Side),
    /// In the tabs of a zone, at this place: dropped on its tab bar.
    Insert(Path, usize),
    /// Floating inside the space, at this frame (from the space's top left corner).
    Inside([f32; 4]),
    /// In the tabs of the group floating inside the space whose first panel is this, at this place.
    Join(String, usize),
}

/// The size a panel gets when it starts floating inside the space.
const OVERLAY_SIZE: (f32, f32) = (320.0, 240.0);

/// Where a panel dropped at `(x, y)` (in the window) goes: the zone under the point decides (its sides, its
/// middle), and elsewhere the panel floats there, its bar under the pointer.
fn place_at(rt: &Runtime, x: f32, y: f32, moved: Option<&str>) -> Place {
    let inside = |[rx, ry, w, h]: [f32; 4]| x >= rx && y >= ry && x <= rx + w && y <= ry + h;
    // Over a group floating inside the space (the top one first; not the group being moved): in its tabs,
    // where the pointer is on its bar, else last.
    let [sx, sy, _, _] = rt.space;
    for g in rt.overlays.iter().rev() {
        let key = &g.panels[0];
        if moved.is_some_and(|m| g.panels.iter().any(|p| p == m)) {
            continue;
        }
        let [fx, fy, fw, fh] = g.frame;
        if !inside([sx + fx, sy + fy, fw, fh]) {
            continue;
        }
        let on_bar = rt.group_bars.get(key).is_some_and(|r| inside(*r));
        let index = if on_bar {
            rt.group_tabs
                .iter()
                .filter(|((k, _), [tx, _, tw, _])| k == key && tx + tw / 2.0 < x)
                .count()
        } else {
            g.panels.len()
        };
        return Place::Join(key.clone(), index);
    }
    // On a tab bar: between the tabs, where the pointer is (before the first tab whose middle is after it).
    if let Some((path, _)) = rt.bars.iter().find(|(_, r)| inside(**r)) {
        let index = rt
            .tabs
            .iter()
            .filter(|((p, _), [tx, _, tw, _])| p == path && tx + tw / 2.0 < x)
            .count();
        return Place::Insert(path.clone(), index);
    }
    let zone = rt
        .sizes
        .iter()
        .find(|(_, [zx, zy, w, h])| x >= *zx && y >= *zy && x <= zx + w && y <= zy + h);
    if let Some((path, [zx, zy, w, h])) = zone
        && let Some(side) = Side::drop_at(x - zx, y - zy, *w, *h)
    {
        return Place::Dock(path.clone(), side);
    }
    let [sx, sy, sw, sh] = rt.space;
    let (w, h) = (OVERLAY_SIZE.0.min(sw.max(1.0)), OVERLAY_SIZE.1.min(sh.max(1.0)));
    Place::Inside(clamp_frame(rt, [x - sx - 40.0, y - sy - 12.0, w, h]))
}

/// Keeps a frame inside the space.
fn clamp_frame(rt: &Runtime, frame: [f32; 4]) -> [f32; 4] {
    clamp_to(rt.space, frame)
}

/// Keeps a frame inside a space of this rectangle (unknown yet: only its top left corner).
fn clamp_to([_, _, sw, sh]: [f32; 4], [x, y, w, h]: [f32; 4]) -> [f32; 4] {
    if sw <= 0.0 || sh <= 0.0 {
        return [x.max(0.0), y.max(0.0), w, h];
    }
    let (w, h) = (w.clamp(120.0_f32.min(sw), sw), h.clamp(80.0_f32.min(sh), sh));
    [x.clamp(0.0, sw - w), y.clamp(0.0, sh - h), w, h]
}

fn place_text(p: &Place) -> String {
    match p {
        Place::Dock(path, side) => format!("{}:{}", path_text(path), side.name()),
        Place::Insert(path, index) => format!("{}:at:{index}", path_text(path)),
        Place::Inside([x, y, w, h]) => format!("float:{x}:{y}:{w}:{h}"),
        Place::Join(key, index) => format!("group:{key}:{index}"),
    }
}

/// Puts the panel `id` at `place`.
fn put_one(l: &mut DockLayout, id: &str, place: &Place) -> bool {
    match place {
        Place::Dock(path, side) => l.dock(id, path, *side),
        Place::Insert(path, index) => l.insert(id, path, *index),
        Place::Inside(frame) => l.overlay(id, *frame),
        Place::Join(key, index) => l.join(id, key, Some(*index)),
    }
}

/// Puts the whole group of `g` at `place`, its tabs in their order, the same one shown.
fn put_group(l: &mut DockLayout, g: &Group, place: &Place) -> bool {
    let shown = g.shown().unwrap_or(&g.panels[0]).to_string();
    match place {
        Place::Inside(frame) => l.move_group(&g.panels[0], *frame),
        Place::Join(key, index) => {
            let mut changed = false;
            for (k, p) in g.panels.iter().enumerate() {
                changed |= l.join(p, key, Some(index + k));
            }
            let at = l
                .group_of(&shown)
                .and_then(|i| l.overlays[i].panels.iter().position(|p| *p == shown));
            if let Some(at) = at {
                l.activate_in_group(key, at);
            }
            changed
        }
        Place::Insert(path, index) => {
            let mut changed = false;
            for (k, p) in g.panels.iter().enumerate() {
                changed |= l.insert(p, path, index + k);
            }
            show_docked(l, &shown);
            changed
        }
        Place::Dock(path, side) => {
            if !l.dock(&g.panels[0], path, *side) {
                return false;
            }
            if let Some(zone) = l.find(&g.panels[0]) {
                for p in &g.panels[1..] {
                    l.insert(p, &zone, usize::MAX);
                }
            }
            show_docked(l, &shown);
            true
        }
    }
}

/// Shows the docked panel `id` in its zone.
fn show_docked(l: &mut DockLayout, id: &str) {
    if let Some(zone) = l.find(id)
        && let Some(Node::Tabs { panels, .. }) = l.node(&zone)
        && let Some(i) = panels.iter().position(|p| p == id)
    {
        l.activate(&zone, i);
    }
}

/// The id of the panel a drag carries.
///
/// # Safety
/// `items` and `count` come from Veka for the time of the callback.
unsafe fn dragged(items: *const VekaDragItem, count: usize) -> Option<String> {
    if items.is_null() {
        return None;
    }
    // SAFETY: per the contract.
    let items = unsafe { std::slice::from_raw_parts(items, count) };
    items.iter().find_map(|i| {
        // SAFETY: per the contract.
        let kind = unsafe { CStr::from_ptr(i.kind) };
        (kind == KIND && !i.data.is_null()).then(|| {
            // SAFETY: per the contract.
            String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(i.data, i.len) }).into_owned()
        })
    })
}

fn path_text(path: &Path) -> String {
    path.iter().map(usize::to_string).collect::<Vec<_>>().join(".")
}

// --- The callbacks ---------------------------------------------------------------------------------------

unsafe extern "C" fn on_tab(_cx: *mut VekaContext, user: *mut c_void) {
    with_target(user, |rt, t| match t {
        Target::Tab(path, index) => change(rt, |l| l.activate(&path, index)),
        Target::Close(id) => change(rt, |l| l.close(&id)),
        _ => {}
    });
}

unsafe extern "C" fn on_drop(
    _cx: *mut VekaContext,
    items: *const VekaDragItem,
    count: usize,
    x: f32,
    y: f32,
    user: *mut c_void,
) {
    // SAFETY: from Veka, for the time of the callback.
    let Some(id) = (unsafe { dragged(items, count) }) else {
        return;
    };
    with_target(user, |rt, t| {
        set_hover(rt, "");
        if matches!(t, Target::Space) && rt.panels.iter().any(|p| p.id == id) {
            let place = place_at(rt, rt.space[0] + x, rt.space[1] + y, None);
            change(rt, |l| put_one(l, &id, &place));
        }
    });
}

unsafe extern "C" fn on_drop_moved(
    _cx: *mut VekaContext,
    items: *const VekaDragItem,
    count: usize,
    x: f32,
    y: f32,
    user: *mut c_void,
) {
    // SAFETY: from Veka, for the time of the callback.
    let Some(id) = (unsafe { dragged(items, count) }) else {
        return;
    };
    with_target(user, |rt, t| {
        if matches!(t, Target::Space) && rt.panels.iter().any(|p| p.id == id) {
            let place = place_at(rt, rt.space[0] + x, rt.space[1] + y, None);
            set_hover(rt, &place_text(&place));
        }
    });
}

unsafe extern "C" fn on_targeted(_cx: *mut VekaContext, targeted: bool, user: *mut c_void) {
    if !targeted {
        with_target(user, |rt, _| set_hover(rt, ""));
    }
}

unsafe extern "C" fn on_zone_size(
    _cx: *mut VekaContext,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    user: *mut c_void,
) {
    with_target(user, |rt, t| match t {
        Target::Zone(path) => {
            rt.sizes.insert(path, [x, y, width, height]);
        }
        Target::Space => {
            rt.space = [x, y, width, height];
            if !rt.overlays.is_empty() {
                set_text(rt.size, &format!("{width} {height}"));
            }
        }
        Target::Bar(path) => {
            rt.bars.insert(path, [x, y, width, height]);
        }
        Target::TabAt(path, index) => {
            rt.tabs.insert((path, index), [x, y, width, height]);
        }
        Target::GroupBar(key) => {
            rt.group_bars.insert(key, [x, y, width, height]);
        }
        Target::GroupTab(key, index) => {
            rt.group_tabs.insert((key, index), [x, y, width, height]);
        }
        _ => {}
    });
}

/// A click in a panel or on its tab: it is the focused panel (`focused:`).
unsafe extern "C" fn on_focus(_cx: *mut VekaContext, _x: f32, _y: f32, _count: u32, user: *mut c_void) {
    with_target(user, |rt, t| {
        if let (Target::Focus(id), Some(b)) = (t, rt.focused.clone())
            && b.get().as_str() != Some(id.as_str())
        {
            b.set(Value::Text(id));
        }
    });
}

/// The panel `id` tells `focused:` when the person clicks in it (along the clicks of its content).
fn focusing(b: &mut Builder<'_>, e: Element, id: &str) -> Element {
    let api = veka();
    let user = b.target(Target::Focus(id.to_string()));
    e.wrap(|e| unsafe {
        (api.spatial_tap_gesture)(e, 1, Some(on_focus), VekaGesturePriority::Simultaneous, user)
    })
}

/// A double click on a tab: its panel goes in its own window, over its zone.
unsafe extern "C" fn on_tab_twice(_cx: *mut VekaContext, _x: f32, _y: f32, _count: u32, user: *mut c_void) {
    with_target(user, |rt, t| {
        if let Target::Float(id, path) = t {
            let [x, y, w, h] = rt.sizes.get(&path).copied().unwrap_or([0.0, 0.0, 360.0, 260.0]);
            let frame = [x + 30.0, y + 30.0, w.max(240.0), h.max(160.0)];
            if rt.native {
                change(rt, |l| l.float(&id, frame));
            } else {
                // One window: it floats inside the space, over its zone.
                let [sx, sy, _, _] = rt.space;
                let [fx, fy, fw, fh] = frame;
                let (w, h) = OVERLAY_SIZE;
                let inside = clamp_frame(rt, [fx - sx, fy - sy, fw.min(w), fh.min(h)]);
                change(rt, |l| l.overlay(&id, inside));
            }
        }
    });
}

/// A double click on the bar of a floating panel: back in the tabs of the first zone.
unsafe extern "C" fn on_float_twice(_cx: *mut VekaContext, _x: f32, _y: f32, _count: u32, user: *mut c_void) {
    with_target(user, |rt, t| {
        match t {
            Target::Floating(id) => change(rt, |l| l.unfloat(&id)),
            // A group: all its panels.
            Target::Overlay(key) => change(rt, |l| {
                let panels = l
                    .group_of(&key)
                    .map(|g| l.overlays[g].panels.clone())
                    .unwrap_or_default();
                panels.iter().fold(false, |c, p| l.unfloat(p) | c)
            }),
            _ => {}
        }
    });
}

/// The window button of a panel floating inside the space: it goes in its own window, where it is.
unsafe extern "C" fn on_pop_out(_cx: *mut VekaContext, user: *mut c_void) {
    with_target(user, |rt, t| {
        if let Target::PopOut(id) = t
            && let Some([x, y, w, h]) = group_with(rt, &id).map(|g| g.frame)
        {
            let [sx, sy, _, _] = rt.space;
            change(rt, |l| l.float(&id, [sx + x, sy + y, w, h]));
        }
    });
}

/// The bar of a panel inside the space is dragged: it follows the pointer, and shows where it would dock.
unsafe extern "C" fn on_overlay_drag(_cx: *mut VekaContext, value: *const VekaDragValue, user: *mut c_void) {
    // SAFETY: from Veka, for the time of the callback.
    let Some(v) = (unsafe { value.as_ref() }) else {
        return;
    };
    with_target(user, |rt, t| match t {
        Target::Overlay(id) => {
            set_text(
                rt.moving,
                &format!("{id} move {} {}", v.translation_x, v.translation_y),
            );
            let hover = match overlay_place(rt, &id, v) {
                Some(p @ (Place::Dock(..) | Place::Insert(..) | Place::Join(..))) => place_text(&p),
                _ => String::new(),
            };
            set_hover(rt, &hover);
        }
        Target::Grip(id) => {
            // The new size shows as an outline: the panel itself keeps its size until the release (the
            // corner stays where the drag started).
            if let Some([x, y, w, h]) = group_with(rt, &id).map(|g| g.frame) {
                let frame = clamp_frame(rt, [x, y, w + v.translation_x, h + v.translation_y]);
                set_hover(rt, &place_text(&Place::Inside(frame)));
            }
        }
        _ => {}
    });
}

/// The bar of a panel inside the space is released: docked on the side or the middle of a zone under the
/// pointer, else moved there. The corner: resized.
unsafe extern "C" fn on_overlay_drop(_cx: *mut VekaContext, value: *const VekaDragValue, user: *mut c_void) {
    // SAFETY: from Veka, for the time of the callback.
    let Some(v) = (unsafe { value.as_ref() }) else {
        return;
    };
    with_target(user, |rt, t| {
        set_text(rt.moving, "");
        set_hover(rt, "");
        match t {
            Target::Overlay(id) => {
                if let (Some(place), Some(g)) = (overlay_place(rt, &id, v), group_with(rt, &id).cloned()) {
                    change(rt, |l| put_group(l, &g, &place));
                }
            }
            Target::Grip(id) => {
                if let Some([x, y, w, h]) = group_with(rt, &id).map(|g| g.frame) {
                    let frame = clamp_frame(rt, [x, y, w + v.translation_x, h + v.translation_y]);
                    change(rt, |l| l.move_group(&id, frame));
                }
            }
            _ => {}
        }
    });
}

/// Where the panel `id` floating inside the space goes when its bar is released with `v`: a zone under
/// the pointer when on its sides or middle, else its frame moved by the drag.
fn overlay_place(rt: &Runtime, id: &str, v: &VekaDragValue) -> Option<Place> {
    let [x, y, w, h] = group_with(rt, id)?.frame;
    let [sx, sy, _, _] = rt.space;
    // The pointer in the window: the bar is at the top left corner of the group.
    let (px, py) = (sx + x + v.x, sy + y + v.y);
    let place = place_at(rt, px, py, Some(id));
    Some(match place {
        Place::Dock(..) | Place::Insert(..) | Place::Join(..) => place,
        Place::Inside(_) => Place::Inside(clamp_frame(rt, [x + v.translation_x, y + v.translation_y, w, h])),
    })
}

/// The group floating inside the space that holds the panel `id`.
fn group_with<'a>(rt: &'a Runtime, id: &str) -> Option<&'a Group> {
    rt.overlays.iter().find(|g| g.panels.iter().any(|p| p == id))
}

/// A click on a tab of a group floating inside the space: it shows that panel.
unsafe extern "C" fn on_group_tab(_cx: *mut VekaContext, user: *mut c_void) {
    with_target(user, |rt, t| {
        if let Target::GroupTab(key, index) = t {
            change(rt, |l| l.activate_in_group(&key, index));
        }
    });
}

/// The person moved or resized the window of a floating panel.
unsafe extern "C" fn on_float_moved(x: f32, y: f32, width: f32, height: f32, user: *mut c_void) {
    with_target(user, |rt, t| {
        if let Target::Floating(id) = t {
            change(rt, |l| l.float(&id, [x, y, width, height]));
        }
    });
}

/// The person closed the window of a floating panel: it closes, or docks back when it cannot be closed.
unsafe extern "C" fn on_float_close(_cx: *mut VekaContext, user: *mut c_void) {
    with_target(user, |rt, t| {
        if let Target::Floating(id) = t {
            let closable = rt.panels.iter().any(|p| p.id == id && p.closable);
            change(rt, |l| if closable { l.close(&id) } else { l.unfloat(&id) });
        }
    });
}

unsafe extern "C" fn on_shares(
    _cx: *mut VekaContext,
    fractions: *const f32,
    count: usize,
    user: *mut c_void,
) {
    if fractions.is_null() {
        return;
    }
    // SAFETY: from Veka, for the time of the callback.
    let shares = unsafe { std::slice::from_raw_parts(fractions, count) }.to_vec();
    with_target(user, |rt, t| {
        if let Target::Split(path) = t {
            change(rt, |l| l.set_shares(&path, &shares));
        }
    });
}

// --- dock.Space ------------------------------------------------------------------------------------------

/// `dock.Space(layout: $layout) { dock.Panel(…) { … } … }`.
fn space(call: &mut ViewCall) -> Result<Element, String> {
    let api = veka();
    let binding = call.binding("layout");
    let focused = call.binding("focused");
    let native = match call.arg("allowNativeWindows") {
        None | Some(Value::Nothing) => true,
        Some(Value::Bool(b)) => *b,
        Some(_) => return Err("Space(allowNativeWindows:): a boolean expected".into()),
    };
    let text = match call.arg("layout") {
        Some(Value::Text(t)) => t.clone(),
        None | Some(Value::Nothing) => String::new(),
        Some(_) => return Err("Space(layout:): a text `$state` expected".into()),
    };
    let declared = call.child_views();
    let children = call.take_children();
    if declared.len() != children.len() {
        return Err("this Veka cannot read the panels (plugin interface 1.2 needed)".into());
    }
    let mut panels = Vec::new();
    let mut contents: HashMap<String, Element> = HashMap::new();
    for (d, el) in declared.into_iter().zip(children) {
        let Some(d) = d.filter(|d| d.name.ends_with(".Panel")) else {
            return Err("each child of a Space is a `Panel(id:, title:) { … }`".into());
        };
        let id = match d.arg("id") {
            Some(Value::Text(t)) if !t.is_empty() && !t.contains(char::is_whitespace) => t.clone(),
            _ => return Err("Panel(id:): a text without spaces expected".into()),
        };
        if contents.contains_key(&id) {
            return Err(format!("two panels with the id `{id}`"));
        }
        let title = match d.arg("title") {
            Some(Value::Text(t)) => t.clone(),
            _ => id.clone(),
        };
        let closable = !matches!(d.arg("closable"), Some(Value::Bool(false)));
        panels.push(PanelInfo {
            id: id.clone(),
            title,
            closable,
        });
        contents.insert(id, el);
    }
    let ids: Vec<String> = panels.iter().map(|p| p.id.clone()).collect();
    let mut layout = DockLayout::parse(&text);
    layout.fit(&ids);

    // SAFETY: the states of this view's component (`_cx` is not read).
    let (number, hover, moving, size) = unsafe {
        let n = (api.state_new_int)(std::ptr::null_mut(), NEXT.fetch_add(1, Ordering::Relaxed));
        let number = (api.state_get_int)(std::ptr::null_mut(), n);
        let hover = (api.state_new_string)(std::ptr::null_mut(), c"".as_ptr());
        let moving = (api.state_new_string)(std::ptr::null_mut(), c"".as_ptr());
        let size = (api.state_new_string)(std::ptr::null_mut(), c"".as_ptr());
        (number, hover, moving, size)
    };
    let hover_text = get_text(hover);
    let moving_text = get_text(moving);
    // The groups floating inside the space are shown inside it (a layout made for a larger space, or a
    // window made smaller): the frames the callbacks use too.
    let space_rect = SPACES.with(|s| s.borrow().get(&number).map(|rt| rt.space));
    if !native {
        let [x, y, _, _] = space_rect.unwrap_or_default();
        layout.windows_inside([x, y]);
    }
    if let Some(r) = space_rect {
        for g in &mut layout.overlays {
            g.frame = clamp_to(r, g.frame);
        }
    }
    let mut b = Builder {
        space: number,
        panels: &panels,
        contents,
        targets: Vec::new(),
        hover: hover_text,
        moving: moving_text,
        native,
    };
    // The zones keep the margins of a panel from the edges of the space, and between them.
    let body = b.node(&layout.root, &mut Vec::new()).wrap(|e| unsafe {
        let margin = if has_panels() { ZONE_MARGIN } else { 0.0 };
        modifier(e, c"padding", &[(c"all", margin)])
    });
    // Over the zones: the panels floating inside the space, then where a drop would make one float.
    let mut layers = vec![body];
    for g in &layout.overlays {
        layers.push(b.overlay(g));
    }
    layers.push(b.float_preview());
    let space_user = b.target(Target::Space);
    let kinds = [KIND.as_ptr()];
    let mut root = zstack(layers).wrap(|e| unsafe {
        let e = (api.on_geometry_change)(e, Some(on_zone_size), space_user);
        let e = (api.drop_destination)(e, kinds.as_ptr(), 1, Some(on_drop), Some(on_targeted), space_user);
        (api.on_drop_move)(e, Some(on_drop_moved), space_user)
    });
    for (id, frame) in &layout.floating {
        root = b.floating(root, id, *frame);
    }
    let targets = std::mem::take(&mut b.targets);
    SPACES.with(|s| {
        let mut s = s.borrow_mut();
        let rt = s.entry(number).or_insert_with(|| Runtime {
            layout: None,
            panels: Vec::new(),
            targets: Vec::new(),
            sizes: HashMap::new(),
            space: [0.0; 4],
            bars: HashMap::new(),
            tabs: HashMap::new(),
            hover,
            moving,
            size,
            focused: None,
            native: true,
            overlays: Vec::new(),
            group_bars: HashMap::new(),
            group_tabs: HashMap::new(),
        });
        rt.layout = binding.map(Rc::new);
        rt.panels = panels.clone();
        rt.targets = targets;
        rt.hover = hover;
        rt.moving = moving;
        rt.size = size;
        rt.focused = focused.map(Rc::new);
        rt.native = native;
        rt.overlays = layout.overlays.clone();
        // Forget the rectangles of zones, tabs and groups that are gone (the others stay: they are told
        // again only when they change).
        let mut zones = HashMap::new();
        zone_tabs(&layout.root, &mut Vec::new(), &mut zones);
        rt.sizes.retain(|p, _| zones.contains_key(p));
        rt.bars.retain(|p, _| zones.contains_key(p));
        rt.tabs.retain(|(p, i), _| zones.get(p).is_some_and(|n| i < n));
        let groups: HashMap<String, usize> = layout
            .overlays
            .iter()
            .map(|g| (g.panels[0].clone(), g.panels.len()))
            .collect();
        rt.group_bars.retain(|k, _| groups.contains_key(k));
        rt.group_tabs
            .retain(|(k, i), _| groups.get(k).is_some_and(|n| i < n));
    });
    Ok(root)
}

/// The path of each zone of tabs under `n`, with its number of tabs.
fn zone_tabs(n: &Node, path: &mut Path, out: &mut HashMap<Path, usize>) {
    match n {
        Node::Tabs { panels, .. } => {
            out.insert(path.clone(), panels.len());
        }
        Node::Split { children, .. } => {
            for (i, (_, c)) in children.iter().enumerate() {
                path.push(i);
                zone_tabs(c, path, out);
                path.pop();
            }
        }
    }
}

/// Builds the elements of a layout.
struct Builder<'a> {
    space: i64,
    panels: &'a [PanelInfo],
    contents: HashMap<String, Element>,
    targets: Vec<Target>,
    /// Where a drag would drop: `"path:side"`, or `"float:x:y:w:h"`.
    hover: String,
    /// The panel inside the space being moved: `"id move dx dy"`.
    moving: String,
    /// Panels may go in their own window.
    native: bool,
}

impl Builder<'_> {
    fn target(&mut self, t: Target) -> *mut c_void {
        self.targets.push(t);
        user_of(self.space, self.targets.len() - 1)
    }

    fn node(&mut self, n: &Node, path: &mut Path) -> Element {
        match n {
            Node::Tabs { panels, active } => self.zone(panels, *active, path),
            Node::Split { vertical, children } => {
                let mut items = Vec::with_capacity(children.len());
                let mut shares = Vec::with_capacity(children.len());
                for (i, (s, c)) in children.iter().enumerate() {
                    path.push(i);
                    items.push(self.node(c, path).into_raw());
                    path.pop();
                    shares.push(*s);
                }
                let user = self.target(Target::Split(path.clone()));
                // SAFETY: the elements are consumed; the callback and `user` live as long as the space.
                let e = unsafe {
                    (veka().split_view_fractions)(
                        *vertical,
                        items.as_ptr(),
                        items.len(),
                        shares.as_ptr(),
                        Some(on_shares),
                        user,
                    )
                };
                own(e)
            }
        }
    }

    /// The window of the floating panel `id`, declared on `body`: a bar with its title (a double click
    /// docks it back), then the panel.
    fn floating(&mut self, body: Element, id: &str, [x, y, w, h]: [f32; 4]) -> Element {
        let api = veka();
        let Some(info) = self.panels.iter().find(|p| p.id == id).cloned() else {
            return body;
        };
        let user = self.target(Target::Floating(id.to_string()));
        let content = self
            .contents
            .remove(id)
            .unwrap_or_else(|| Element::vstack(0.0, Vec::new()));
        let bar = Element::hstack(
            0.0,
            vec![
                Element::text(&info.title).wrap(|e| unsafe {
                    modifier(e, c"padding", &[(c"horizontal", 10.0), (c"vertical", 5.0)])
                }),
                own(unsafe { (api.spacer)() }),
            ],
        )
        .wrap(|e| unsafe {
            let e = (api.background_paint)(e, (api.token)(c"Fill".as_ptr(), VekaHierarchy::Tertiary));
            (api.spatial_tap_gesture)(e, 2, Some(on_float_twice), VekaGesturePriority::Normal, user)
        });
        let content = focusing(self, frame_max(content), id);
        let window = Element::vstack(0.0, vec![bar, content]);
        let (cid, title) = (
            CString::new(id).unwrap_or_default(),
            CString::new(info.title).unwrap_or_default(),
        );
        // SAFETY: the elements are consumed; the callbacks and `user` live as long as the space.
        own(unsafe {
            (api.floating_window)(
                body.into_raw(),
                cid.as_ptr(),
                title.as_ptr(),
                x,
                y,
                w,
                h,
                window.into_raw(),
                Some(on_float_moved),
                Some(on_float_close),
                user,
            )
        })
    }

    /// A panel floating inside the space, at `frame`: a bar (its title, a button to put it in its own window, ×;
    /// dragged to move it or dock it, double clicked to dock it back), the panel, and a corner to resize it.
    fn overlay(&mut self, g: &Group) -> Element {
        let api = veka();
        let [x, y, w, h] = g.frame;
        let key = g.panels[0].clone();
        let infos: Vec<PanelInfo> = g
            .panels
            .iter()
            .filter_map(|id| self.panels.iter().find(|p| &p.id == id).cloned())
            .collect();
        let Some(shown) = g.shown().and_then(|s| infos.iter().find(|p| p.id == s)).cloned() else {
            return positioned(own(unsafe { (api.spacer)() }), [0.0, 0.0, 0.0, 0.0]);
        };
        let content = self
            .contents
            .remove(&shown.id)
            .unwrap_or_else(|| Element::vstack(0.0, Vec::new()));
        // Being moved: the group follows the drag, the layout changes at the release.
        let (mut dx, mut dy) = (0.0, 0.0);
        let mut words = self.moving.split(' ');
        let moved = words.next() == Some(key.as_str()) && words.next() == Some("move");
        if moved {
            dx = words.next().and_then(|n| n.parse().ok()).unwrap_or(0.0);
            dy = words.next().and_then(|n| n.parse().ok()).unwrap_or(0.0);
        }
        // Where a dragged tab or group would join this one.
        let insert: Option<usize> = self
            .hover
            .strip_prefix(&format!("group:{key}:"))
            .and_then(|n| n.parse().ok());
        let bar_user = self.target(Target::Overlay(key.clone()));
        let pop = self.target(Target::PopOut(shown.id.clone()));
        let secondary = |e: Element| {
            e.wrap(|e| unsafe {
                (api.foreground_paint)(e, (api.token)(c"Foreground".as_ptr(), VekaHierarchy::Secondary))
            })
        };
        let several = infos.len() > 1;
        let mut items = Vec::new();
        for (i, info) in infos.iter().enumerate() {
            items.push(insert_mark(insert == Some(i)));
            let mut parts = vec![Element::text(&info.title)];
            if info.closable {
                let close = self.target(Target::Close(info.id.clone()));
                parts.push(secondary(
                    Element::text("×").wrap(|e| unsafe { (api.on_tap)(e, Some(on_tab), close) }),
                ));
            }
            let tab_user = self.target(Target::GroupTab(key.clone(), i));
            let id = info.id.as_bytes();
            let active = info.id == shown.id;
            let mut tab = Element::hstack(8.0, parts).wrap(|e| unsafe {
                let e = modifier(e, c"padding", &[(c"horizontal", 8.0), (c"vertical", 5.0)]);
                let e = (api.on_tap)(e, Some(on_group_tab), tab_user);
                (api.on_geometry_change)(e, Some(on_zone_size), tab_user)
            });
            tab = focusing(self, tab, &info.id);
            if several && active {
                tab = shown_tab(tab);
            }
            // Several tabs: each one is dragged out of the group on its own (alone, the bar moves it).
            if several {
                tab = tab.wrap(|e| unsafe { (api.draggable)(e, KIND.as_ptr(), id.as_ptr(), id.len()) });
            }
            items.push(tab);
        }
        items.push(insert_mark(insert == Some(infos.len())));
        items.push(own(unsafe { (api.spacer)() }));
        if self.native {
            items.push(window_icon().wrap(|e| unsafe {
                let e = (api.help)(e, c"In its own window".as_ptr());
                (api.on_tap)(e, Some(on_pop_out), pop)
            }));
        }
        let group_bar = self.target(Target::GroupBar(key.clone()));
        let bar = tab_bar(Element::hstack(2.0, items), VekaHierarchy::Secondary).wrap(|e| unsafe {
            let e = (api.on_geometry_change)(e, Some(on_zone_size), group_bar);
            let e = (api.spatial_tap_gesture)(
                e,
                2,
                Some(on_float_twice),
                VekaGesturePriority::Simultaneous,
                bar_user,
            );
            (api.drag_gesture)(
                e,
                3.0,
                Some(on_overlay_drag),
                Some(on_overlay_drop),
                VekaGesturePriority::Normal,
                bar_user,
            )
        });
        let grip_user = self.target(Target::Grip(key.clone()));
        let grip = grip_icon().wrap(|e| unsafe {
            let e = (api.help)(e, c"Resize".as_ptr());
            (api.drag_gesture)(
                e,
                1.0,
                Some(on_overlay_drag),
                Some(on_overlay_drop),
                VekaGesturePriority::Normal,
                grip_user,
            )
        });
        let foot = Element::hstack(0.0, vec![own(unsafe { (api.spacer)() }), grip]);
        let content = focusing(self, frame_max(content), &shown.id);
        let panel = panel_surface(Element::vstack(0.0, vec![bar, content, foot]), true);
        // Moved, it lets the group under it show through (the mark where it would join).
        let panel = panel.wrap(|e| unsafe {
            let e = (api.offset)(e, dx, dy);
            (api.opacity)(e, if moved { 0.5 } else { 1.0 })
        });
        // Its identity is its name (its first panel): a group that takes another name at the same place is
        // a new view, so its bar and tabs tell their rectangles under the new name.
        let identity = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            key.hash(&mut h);
            h.finish() as i64
        };
        positioned(panel, [x, y, w, h]).wrap(|e| unsafe { (api.id)(e, identity) })
    }

    /// Where a dragged tab would float inside the space: an outline there, nothing otherwise (always in
    /// the tree, so that the drag goes on).
    fn float_preview(&self) -> Element {
        let api = veka();
        let frame: Option<Vec<f32>> = self
            .hover
            .strip_prefix("float:")
            .map(|r| r.split(':').filter_map(|n| n.parse().ok()).collect::<Vec<f32>>());
        let (frame, alpha) = match frame.as_deref() {
            Some(&[x, y, w, h]) => ([x, y, w, h], 0.25),
            _ => ([0.0, 0.0, 0.0, 0.0], 0.0),
        };
        let area = own(unsafe { (api.rectangle)() }).wrap(|e| unsafe {
            (api.fill)(
                e,
                VekaColor {
                    r: 0.04,
                    g: 0.52,
                    b: 1.0,
                    a: alpha,
                },
            )
        });
        positioned(area, frame).wrap(|e| unsafe { (api.allows_hit_testing)(e, false) })
    }

    /// A zone: its tab bar, the shown panel, and where a drag would drop.
    fn zone(&mut self, ids: &[String], active: usize, path: &Path) -> Element {
        let api = veka();
        let key = path_text(path);
        // Where a dragged tab would go in this bar: a mark before that tab (or after the last).
        let insert: Option<usize> = self
            .hover
            .strip_prefix(&format!("{key}:at:"))
            .and_then(|n| n.parse().ok());
        let mut tabs = Vec::new();
        let mut shown = 0;
        for (i, id) in ids.iter().enumerate() {
            let info = self.panels.iter().find(|p| &p.id == id).cloned();
            let Some(info) = info else { continue };
            tabs.push(insert_mark(insert == Some(shown)));
            let tab = self.tab(&info, i == active, path, i);
            let user = self.target(Target::TabAt(path.clone(), shown));
            tabs.push(tab.wrap(|e| unsafe { (api.on_geometry_change)(e, Some(on_zone_size), user) }));
            shown += 1;
        }
        tabs.push(insert_mark(insert == Some(shown)));
        tabs.push(own(unsafe { (api.spacer)() }));
        let bar_user = self.target(Target::Bar(path.clone()));
        let bar = tab_bar(Element::hstack(0.0, tabs), VekaHierarchy::Tertiary)
            .wrap(|e| unsafe { (api.on_geometry_change)(e, Some(on_zone_size), bar_user) });
        let content = match ids.get(active) {
            Some(id) => {
                let c = self
                    .contents
                    .remove(id)
                    .unwrap_or_else(|| Element::vstack(0.0, Vec::new()));
                focusing(self, frame_max(c), id)
            }
            None => frame_max(Element::vstack(0.0, Vec::new())),
        };
        let body = Element::vstack(0.0, vec![bar, content]);
        let side = self
            .hover
            .split_once(':')
            .filter(|(p, _)| *p == key)
            .and_then(|(_, s)| Side::from_name(s));
        // The preview is always there (empty without a drag over the zone): the tabs keep their place in
        // the tree, and a drag that started on one goes on while the space is built again.
        let body = panel_surface(zstack(vec![body, preview(side)]), false);
        let user = self.target(Target::Zone(path.clone()));
        body.wrap(|e| unsafe { (api.on_geometry_change)(e, Some(on_zone_size), user) })
    }

    /// A tab: its title (and a close button), shown on click, dragged to move the panel.
    fn tab(&mut self, info: &PanelInfo, shown: bool, path: &Path, index: usize) -> Element {
        let api = veka();
        let title = Element::text(&info.title);
        let mut items = vec![title];
        if info.closable {
            let user = self.target(Target::Close(info.id.clone()));
            let close = Element::text("×").wrap(|e| unsafe { (api.on_tap)(e, Some(on_tab), user) });
            items.push(close.wrap(|e| unsafe {
                (api.foreground_paint)(e, (api.token)(c"Foreground".as_ptr(), VekaHierarchy::Secondary))
            }));
        }
        let user = self.target(Target::Tab(path.clone(), index));
        let twice = self.target(Target::Float(info.id.clone(), path.clone()));
        let id = info.id.as_bytes();
        let tab = Element::hstack(8.0, items).wrap(|e| unsafe {
            let e = modifier(e, c"padding", &[(c"horizontal", 10.0), (c"vertical", 5.0)]);
            let e = (api.on_tap)(e, Some(on_tab), user);
            (api.spatial_tap_gesture)(e, 2, Some(on_tab_twice), VekaGesturePriority::Simultaneous, twice)
        });
        let mut tab = focusing(self, tab, &info.id);
        if shown {
            tab = shown_tab(tab);
        }
        tab.wrap(|e| unsafe { (api.draggable)(e, KIND.as_ptr(), id.as_ptr(), id.len()) })
    }
}

/// Applies a function of `veka.h` to an element; a failure gives an empty column (the error is in the
/// log).
trait Wrap {
    fn wrap(self, f: impl FnOnce(*mut VekaElement) -> *mut VekaElement) -> Element;
}

impl Wrap for Element {
    fn wrap(self, f: impl FnOnce(*mut VekaElement) -> *mut VekaElement) -> Element {
        own(f(self.into_raw()))
    }
}

/// Points around a zone: two zones, or a zone and the edge of the space, are 8 points apart.
const ZONE_MARGIN: f64 = 4.0;

/// Whether this Veka has the `Panel` view (0.119). An older one keeps flat zones.
fn has_panels() -> bool {
    static HAS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *HAS.get_or_init(|| {
        let api = veka();
        // SAFETY: no parameter and no child; the element is freed, given to nobody.
        unsafe {
            let e = (api.element)(c"Panel".as_ptr(), std::ptr::null(), 0, std::ptr::null(), 0);
            if e.is_null() {
                return false;
            }
            (api.element_free)(e);
        }
        true
    })
}

/// `content` on the surface of Veka's `Panel`, edge to edge.
fn panel_surface(content: Element, floating: bool) -> Element {
    let api = veka();
    if !has_panels() {
        if !floating {
            return content;
        }
        let content = content.wrap(|e| unsafe {
            (api.background_paint)(
                e,
                (api.token)(c"WindowBackground".as_ptr(), VekaHierarchy::Primary),
            )
        });
        let edge = own(unsafe { (api.rectangle)() }).wrap(|e| unsafe {
            let e = (api.stroke_paint)(e, (api.token)(c"Separator".as_ptr(), VekaHierarchy::Primary), 1.0);
            (api.allows_hit_testing)(e, false)
        });
        return zstack(vec![content, edge]);
    }
    let margin = if floating { 0.0 } else { ZONE_MARGIN };
    let children = [content.into_raw()];
    // SAFETY: plain values; the child is consumed.
    own(unsafe {
        let params = [
            VekaParam {
                name: c"floating".as_ptr(),
                value: (api.bool_)(floating),
            },
            VekaParam {
                name: c"fullBleed".as_ptr(),
                value: (api.bool_)(true),
            },
            VekaParam {
                name: c"margin".as_ptr(),
                value: (api.number)(margin),
            },
        ];
        (api.element)(
            c"Panel".as_ptr(),
            params.as_ptr(),
            params.len(),
            children.as_ptr(),
            children.len(),
        )
    })
}

/// The bar of tabs of a panel: on its surface, clear of its corners. `flat`: its fill without `Panel`.
fn tab_bar(bar: Element, flat: VekaHierarchy) -> Element {
    let api = veka();
    bar.wrap(|e| unsafe {
        if has_panels() {
            modifier(e, c"padding", &[(c"horizontal", 8.0), (c"vertical", 6.0)])
        } else {
            (api.background_paint)(e, (api.token)(c"Fill".as_ptr(), flat))
        }
    })
}

/// The tab of the panel shown.
fn shown_tab(tab: Element) -> Element {
    let api = veka();
    tab.wrap(|e| unsafe {
        if !has_panels() {
            return (api.background_paint)(
                e,
                (api.token)(c"WindowBackground".as_ptr(), VekaHierarchy::Primary),
            );
        }
        let params = [
            VekaParam {
                name: c"paint".as_ptr(),
                value: (api.color)(VekaColor {
                    r: 0.5,
                    g: 0.5,
                    b: 0.5,
                    a: 0.18,
                }),
            },
            VekaParam {
                name: c"shape".as_ptr(),
                value: (api.enum_)(c"capsule".as_ptr()),
            },
        ];
        (api.modifier)(e, c"background".as_ptr(), params.as_ptr(), params.len())
    })
}

/// The elements one over the other.
fn zstack(items: Vec<Element>) -> Element {
    let raw: Vec<*mut VekaElement> = items.into_iter().map(Element::into_raw).collect();
    // SAFETY: the elements are consumed.
    own(unsafe { (veka().zstack)(raw.as_ptr(), raw.len()) })
}

/// Takes an element made by a function of `veka.h` (null: an empty column, the error is in the log).
fn own(e: *mut VekaElement) -> Element {
    // SAFETY: a new element of Veka, or null.
    unsafe { Element::from_raw(e) }.unwrap_or_else(|| Element::vstack(0.0, Vec::new()))
}

/// The mark between two tabs where a dragged tab would go: always there (the tree stays the same during a
/// drag), seen only when `on`.
fn insert_mark(on: bool) -> Element {
    let api = veka();
    own(unsafe { (api.rectangle)() }).wrap(|e| unsafe {
        let e = (api.fill)(
            e,
            VekaColor {
                r: 0.04,
                g: 0.52,
                b: 1.0,
                a: if on { 1.0 } else { 0.0 },
            },
        );
        let e = (api.frame)(e, 2.0, 20.0);
        // No room of its own: the tabs stay where they are.
        let e = (api.frame)(e, 0.0, 20.0);
        (api.allows_hit_testing)(e, false)
    })
}

/// A small square of the foreground.
fn dot(w: f32, h: f32) -> Element {
    let api = veka();
    own(unsafe { (api.rectangle)() }).wrap(|e| unsafe {
        let e = (api.fill_paint)(e, (api.token)(c"Foreground".as_ptr(), VekaHierarchy::Primary));
        (api.frame)(e, w, h)
    })
}

/// Drawn, not a character (fonts may lack one): a small window, its title bar filled.
fn window_icon() -> Element {
    let api = veka();
    let body = own(unsafe { (api.rectangle)() }).wrap(|e| unsafe {
        let e = (api.stroke_paint)(
            e,
            (api.token)(c"Foreground".as_ptr(), VekaHierarchy::Primary),
            1.5,
        );
        (api.frame)(e, 14.0, 9.0)
    });
    tappable(Element::vstack(0.0, vec![dot(14.0, 4.0), body]))
}

/// Drawn: the dots of a corner that resizes.
fn grip_icon() -> Element {
    let api = veka();
    let rows: Vec<*mut VekaElement> = (1..=3)
        .map(|n| Element::hstack(2.0, (0..n).map(|_| dot(3.0, 3.0)).collect()).into_raw())
        .collect();
    // SAFETY: the elements are consumed.
    let e = own(unsafe {
        (api.vstack_aligned)(
            2.0,
            veka_plugin::veka::VekaAlignment::Trailing,
            rows.as_ptr(),
            rows.len(),
        )
    });
    tappable(e)
}

/// Room around a small drawing, all of it taking the pointer.
fn tappable(e: Element) -> Element {
    let api = veka();
    e.wrap(|e| unsafe {
        let e = modifier(e, c"padding", &[(c"all", 4.0)]);
        (api.content_shape)(e, veka_plugin::veka::VekaHitShape::Rectangle)
    })
}

/// `e` at `frame` (x, y, width, height) from the top left corner of the place it is given (the space).
fn positioned(e: Element, [x, y, w, h]: [f32; 4]) -> Element {
    let api = veka();
    let gap = |w: f32, h: f32| {
        Element::vstack(0.0, Vec::new()).wrap(|e| unsafe {
            modifier(
                e,
                c"frame",
                &[(c"width", f64::from(w)), (c"height", f64::from(h))],
            )
        })
    };
    let sized = e.wrap(|e| unsafe {
        modifier(
            e,
            c"frame",
            &[(c"width", f64::from(w)), (c"height", f64::from(h))],
        )
    });
    let row = Element::hstack(
        0.0,
        vec![gap(x.max(0.0), 0.0), sized, own(unsafe { (api.spacer)() })],
    );
    let column = Element::vstack(
        0.0,
        vec![gap(0.0, y.max(0.0)), row, own(unsafe { (api.spacer)() })],
    );
    frame_max(column)
}

/// `.frame(maxWidth: .infinity, maxHeight: .infinity)`.
fn frame_max(e: Element) -> Element {
    e.wrap(|e| unsafe {
        modifier(
            e,
            c"frame",
            &[(c"maxWidth", f64::INFINITY), (c"maxHeight", f64::INFINITY)],
        )
    })
}

/// A modifier of the schema with number parameters.
///
/// # Safety
/// `e` is an element not yet consumed.
unsafe fn modifier(e: *mut VekaElement, name: &CStr, params: &[(&CStr, f64)]) -> *mut VekaElement {
    let api = veka();
    let params: Vec<VekaParam> = params
        .iter()
        // SAFETY: a plain value.
        .map(|(n, v)| VekaParam {
            name: n.as_ptr(),
            value: unsafe { (api.number)(*v) },
        })
        .collect();
    // SAFETY: per the contract.
    unsafe { (api.modifier)(e, name.as_ptr(), params.as_ptr(), params.len()) }
}

/// Where a drop would put the panel: half of the zone on a side, all of it in the center; nothing without
/// a drag over the zone.
fn preview(side: Option<Side>) -> Element {
    let api = veka();
    let area = own(unsafe { (api.rectangle)() }).wrap(|e| unsafe {
        let e = (api.fill)(
            e,
            VekaColor {
                r: 0.04,
                g: 0.52,
                b: 1.0,
                a: 0.25,
            },
        );
        (api.allows_hit_testing)(e, false)
    });
    let empty = || own(unsafe { (api.spacer)() }).wrap(|e| unsafe { (api.allows_hit_testing)(e, false) });
    let half = |e: Element| frame_max(e);
    let both = |a: Element, b: Element, vertical: bool| {
        let (a, b) = (half(a), half(b));
        if vertical {
            Element::vstack(0.0, vec![a, b])
        } else {
            Element::hstack(0.0, vec![a, b])
        }
    };
    let e = match side {
        None => frame_max(empty()),
        Some(Side::Center) => frame_max(area),
        Some(Side::Left) => both(area, empty(), false),
        Some(Side::Right) => both(empty(), area, false),
        Some(Side::Top) => both(area, empty(), true),
        Some(Side::Bottom) => both(empty(), area, true),
    };
    e.wrap(|e| unsafe { (api.allows_hit_testing)(e, false) })
}

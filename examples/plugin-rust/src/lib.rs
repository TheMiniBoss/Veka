//! An example Veka plugin in Rust. In a `.vk` of a project that activates it:
//!
//! ```text
//! Text(hello.greet("Ada"))                 // "Hello, Ada!"
//! Text("\(hello.sum([1, 2, 3.5]))")        // 6.5
//! Text("\(hello.stats([1, 2, 3]).mean)")   // 2
//!
//! hello.Card(title: "Notes") { Text("a") }  // a view: the title above the children
//! hello.Counter(value: $count)              // a view that changes a `@State`
//! hello.Outline { hello.Card(title: "A") { … } }  // reads its nested declarations without building them
//! hello.Folder()                            // the folder of the `.vk` and the root of its project
//! hello.Gpu()                               // a GPU view (interface 1.4)
//! ```
//!
//! In Veka Editor it also has a panel (interface 1.5), the « Inspector » tab: the selected view of the
//! open file, its `title`, and a button that renames it (one undo step).

use std::rc::Rc;
use std::sync::atomic::{AtomicI64, Ordering};

use veka_plugin::{ChildView, Element, Plugin, Value, ViewCall, editor};

fn init(plugin: &mut Plugin) -> Result<(), String> {
    plugin
        .function("greet", |args| match args {
            [Value::Text(name)] => Ok(format!("Hello, {name}!").into()),
            _ => Err("greet(name): one text expected".into()),
        })?
        .function("sum", |args| Ok(numbers(args)?.iter().sum::<f64>().into()))?
        .function("stats", |args| {
            let n = numbers(args)?;
            let mean = if n.is_empty() {
                0.0
            } else {
                n.iter().sum::<f64>() / n.len() as f64
            };
            Ok(Value::Record(vec![
                ("count".into(), Value::Int(n.len() as i64)),
                ("mean".into(), Value::Number(mean)),
            ]))
        })?
        // How many drawings of `hello.Gpu` were made and dropped (GPU views are released by Veka).
        .function("gpuDrawings", |_| {
            Ok(Value::Record(vec![
                ("made".into(), Value::Int(MADE.load(Ordering::Relaxed))),
                ("dropped".into(), Value::Int(DROPPED.load(Ordering::Relaxed))),
            ]))
        })?;
    // Views need a Veka that can build them (plugin interface 1.1); the functions work without.
    if plugin.can_build_views() {
        plugin
            .view("Card", card)?
            .view("Counter", counter)?
            .view("Outline", outline)?
            .view("Folder", folder)?
            .view("Gpu", gpu_view)?;
        // The panel of `plugin.vk`'s `editor: { panels }`, in Veka Editor only.
        if editor::is_editor() {
            plugin.view("Inspector", inspector)?;
        }
    } else {
        plugin.warn("this Veka cannot build views: no hello.Card nor hello.Counter");
    }
    Ok(())
}

/// The « Inspector » panel: the view selected in the code, its `title`, and « Rename », which writes a new
/// title into the code (the preview follows, and Undo takes it back).
fn inspector(_call: &mut ViewCall) -> Result<Element, String> {
    let Some(id) = editor::selection() else {
        return Ok(Element::text("Select a view in the code"));
    };
    let name = editor::declarations()
        .into_iter()
        .find(|d| d.id == id)
        .map(|d| d.name)
        .unwrap_or_default();
    let title = editor::argument(&id, "title").unwrap_or_else(|| "none".into());
    let rename = Element::button("Rename", move || {
        editor::edit("Rename", || editor::set_argument(&id, "title", "\"Renamed\""));
    });
    Ok(Element::vstack(
        4.0,
        vec![
            Element::text(&name),
            Element::text(&format!("title: {title}")),
            rename,
        ],
    ))
}

/// `hello.Card(title: "…") { … }`: the title, then the children, in a column.
fn card(call: &mut ViewCall) -> Result<Element, String> {
    let title = match call.arg("title") {
        Some(Value::Text(t)) => t.clone(),
        Some(_) => return Err("Card(title:): a text expected".into()),
        None => String::new(),
    };
    let mut items = vec![Element::text(&title)];
    items.extend(call.take_children());
    Ok(Element::vstack(4.0, items))
}

/// `hello.Counter(value: $n)`: shows the state and adds 1 to it on click.
fn counter(call: &mut ViewCall) -> Result<Element, String> {
    let value = call
        .binding("value")
        .ok_or("Counter(value:): a `$state` expected")?;
    let shown = match value.get() {
        Value::Int(i) => format!("Count: {i}"),
        v => format!("Count: {}", v.as_number().unwrap_or(0.0)),
    };
    let value = Rc::new(value);
    // The state keeps its type: a whole number stays whole.
    let add = Element::button("+1", move || {
        value.update(|v| match v {
            Value::Int(i) => Value::Int(i + 1),
            v => Value::Number(v.as_number().unwrap_or(0.0) + 1.0),
        })
    });
    Ok(Element::hstack(8.0, vec![Element::text(&shown), add]))
}

/// `hello.Outline { … }`: one line per declaration of its block, at every depth, without building them
/// (plugin interface 1.3): `hello.Card title: A`, indented by depth; `?` for a child that is not a view of
/// a plugin.
fn outline(call: &mut ViewCall) -> Result<Element, String> {
    fn lines(children: &[Option<ChildView>], depth: usize, out: &mut Vec<Element>) {
        for c in children {
            let indent = "  ".repeat(depth);
            match c {
                None => out.push(Element::text(&format!("{indent}?"))),
                Some(c) => {
                    let args: Vec<String> = c
                        .args
                        .iter()
                        .map(|(l, v)| {
                            let v = match v {
                                Value::Text(t) => t.clone(),
                                v => v.as_number().map_or_else(|| "…".into(), |n| n.to_string()),
                            };
                            l.as_ref().map_or(v.clone(), |l| format!("{l}: {v}"))
                        })
                        .collect();
                    out.push(Element::text(&format!("{indent}{} {}", c.name, args.join(", "))));
                    lines(&c.children, depth + 1, out);
                }
            }
        }
    }
    let mut out = Vec::new();
    lines(&call.child_views(), 0, &mut out);
    Ok(Element::vstack(0.0, out))
}

/// `hello.Folder()`: where the `.vk` that wrote it is, and its project (plugin interface 1.3).
fn folder(call: &mut ViewCall) -> Result<Element, String> {
    let show =
        |p: Option<std::path::PathBuf>| p.map_or_else(|| "unknown".into(), |p| p.display().to_string());
    Ok(Element::vstack(
        0.0,
        vec![
            Element::text(&format!("source: {}", show(call.source_dir()))),
            Element::text(&format!("project: {}", show(call.project_dir()))),
        ],
    ))
}

static MADE: AtomicI64 = AtomicI64::new(0);
static DROPPED: AtomicI64 = AtomicI64::new(0);

/// The drawing of `hello.Gpu`: a real plugin records its D3D12 or Metal work into `frame.texture` and
/// submits it on `frame.queue`; this example only shows the life of a drawing.
struct Drawing;

impl Drawing {
    fn new() -> Self {
        MADE.fetch_add(1, Ordering::Relaxed);
        Drawing
    }
}

impl Drop for Drawing {
    fn drop(&mut self) {
        DROPPED.fetch_add(1, Ordering::Relaxed);
    }
}

impl veka_plugin::gpu::GpuDrawing for Drawing {
    fn render(&mut self, frame: &veka_plugin::gpu::Frame) -> u32 {
        // Nothing drawn: the texture keeps its previous content (none: the view shows nothing).
        let _ = frame;
        0
    }
}

/// `hello.Gpu()`: a GPU view filling its space, under a caption.
fn gpu_view(call: &mut ViewCall) -> Result<Element, String> {
    let view = call
        .gpu_view("main", Drawing::new())
        .ok_or("hello.Gpu: this Veka has no GPU views (plugin interface 1.4)")?;
    Ok(Element::vstack(0.0, vec![Element::text("GPU"), view]))
}

/// `[1, 2.5, …]`: the numbers of the only argument.
fn numbers(args: &[Value]) -> Result<Vec<f64>, String> {
    match args {
        [Value::List(items)] => items
            .iter()
            .map(|v| {
                v.as_number()
                    .ok_or_else(|| "a list of numbers expected".to_string())
            })
            .collect(),
        _ => Err("one list of numbers expected".into()),
    }
}

veka_plugin::veka_plugin!(init);

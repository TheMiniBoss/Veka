//! An example Veka plugin in Rust. In a `.vk` of a project that activates it:
//!
//! ```text
//! Text(hello.greet("Ada"))                 // "Hello, Ada!"
//! Text("\(hello.sum([1, 2, 3.5]))")        // 6.5
//! Text("\(hello.stats([1, 2, 3]).mean)")   // 2
//!
//! hello.Card(title: "Notes") { Text("a") }  // a view: the title above the children
//! hello.Counter(value: $count)              // a view that changes a `@State`
//! ```

use std::rc::Rc;

use veka_plugin::{Element, Plugin, Value, ViewCall};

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
        })?;
    // Views need a Veka that can build them (plugin interface 1.1); the functions work without.
    if plugin.can_build_views() {
        plugin.view("Card", card)?.view("Counter", counter)?;
    } else {
        plugin.warn("this Veka cannot build views: no hello.Card nor hello.Counter");
    }
    Ok(())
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

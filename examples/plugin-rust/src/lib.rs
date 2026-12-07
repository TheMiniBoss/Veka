//! An example Veka plugin in Rust. In a `.vk` of a project that activates it:
//!
//! ```text
//! Text(hello.greet("Ada"))                 // "Hello, Ada!"
//! Text("\(hello.sum([1, 2, 3.5]))")        // 6.5
//! Text("\(hello.stats([1, 2, 3]).mean)")   // 2
//! ```

use veka_plugin::{Plugin, Value};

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
    Ok(())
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

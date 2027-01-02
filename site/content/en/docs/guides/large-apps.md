---
title: Large apps
summary: What Veka evaluates, lays out and draws again, and how to keep long lists and big windows fast.
order: 150
---
When something changes, Veka does as little as it can again: it evaluates the views whose state changed, lays out what may have moved, and draws what shows. Most apps need nothing more. This page says how to help it with a screen of thousands of views.

## Long lists

A `VStack` builds all its rows at once, even in a `ScrollView`. From a few hundred rows, use `LazyVStack` or `List`: they only build the rows near what shows.

## Rows that do not change

When a view is evaluated again, it makes its children again. In `.vk`, a child view given the same values as before is kept as it is: put each row in a `view` of its own. In Rust, `component_with(props, render)` does the same: the function runs again only when `props` changes.

```rust tab
use veka::prelude::*;

fn row(number: &usize) -> Element {
    Text(format!("Row {number}")).padding(8)
}

fn rows() -> impl View {
    component(|| {
        let count = State::new(0);
        VStack![
            Button(format!("Count: {}", count.get()), move || count.update(|c| *c += 1)),
            List![ForEach(0..1000, |&i| component_with(i, row))],
        ]
    })
}
```

```vk tab
view Row {
    @Param var number = 0
    Text("Row \(number)").padding(8)
}

view Rows {
    @State var count = 0

    VStack {
        Button("Count: \(count)") { count += 1 }
        List { ForEach(0..<1000) { i in Row(number: i) } }
    }
}
```

- The function given to `component_with` captures nothing: all that it shows comes from `props`, from its own states, from the environment and from the `Shared` models it reads.
- In `.vk`, a view that receives a `$binding` or a `@Slot`, or that calls a function of the system such as `readFile`, is always evaluated again with the view around it.

## Keep a state near what shows it

A state evaluates the view that owns it. A search field whose text is a state of the whole window evaluates the whole window at each key: put the state in the smallest view that needs it.

## Values of the environment

The views under `.environment::<K>(value)` are evaluated again each time the view that writes it is. Write `same` in the `EnvironmentKey` to keep them when the value did not change:

```rust
impl EnvironmentKey for Compact {
    type Value = bool;
    fn default_value() -> bool { false }
    fn same(a: &bool, b: &bool) -> bool { a == b }
}
```

## Measure

`cargo run --release -p veka --example large_bench` times a click, a key, a scroll and a resize in windows of up to 17,000 views.

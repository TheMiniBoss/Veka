---
title: Read and write a .vk file
summary: Declare a view, reuse it with parameters and make it react to a click.
order: 10
---
Save this file as `slots.vk`, then run `veka slots.vk`. The `App` view shows a button that shows or hides the time slots.

```vk
func seats(n: Int) -> String {
    "\(n) seats"
}

view Slot {
    @Param var time: String
    @Param var count: Int = 3

    HStack(spacing: 8) {
        Text(time)
        Text(seats(count))
    }
}

view App {
    @State var visible = true
    let hours = ["09:00", "14:00"]

    VStack(spacing: 12) {
        Button(visible ? "Hide" : "Show") { visible.toggle() }
        if visible {
            ForEach(hours) { time in
                Slot(time: time).id(time)
            }
        }
    }
    .padding(24)
}
```

## The role of each declaration

| Write | Effect |
|---|---|
| `view Name { … }` | Declares a reusable view. Call it by its name. |
| `@Param var name: Type` | Declares a named parameter. A value after `=` makes it optional. |
| `@State var name = value` | Gives an initial value kept between rebuilds of the view. |
| `let name = expression` | Names a value computed in the block. |
| `func name(param: Type) -> Type { … }` | Declares a function. The last expression can give the result. In a view or a class, it also changes its states. |

`Int`, `Float`, `Bool` and `String` are for integers, decimals, booleans and texts. `["09:00", "14:00"]` is a list and `{ time: "09:00", seats: 3 }` a record whose fields you read with a dot. `["Ana": 31]` is a dictionary, `nil` a missing value, and `String?` the type of a text that can be missing. In a string, `\(expression)` inserts the computed value.

## Compose the view

The block in braces depends on the component. For `VStack`, it holds the children of the stack. For `Button`, it holds the action to run on click. A button can show its own views instead of a title: `Button { play() } label: { Circle() }`. Add a modifier after the view with a dot. In `TextField("Name", text: $name)`, the `$` prefix makes a binding that lets the field change the state.

Use `if` to show children under a condition and `ForEach` to build one view per item. When items can move, give them a stable identity with `.id(…)`. A range such as `0..<3` goes from 0 to 2. `0...3` includes 3.

Actions have loops, `switch` and local values: [Write actions and functions](@/docs/guides/actions-and-functions.md).

To reuse another file, write for example `import "slot.vk" as UI` then call `UI.Slot(time: "09:00")`. The path of a local import is relative to the file that writes it. The [`describe_component` tool](@/docs/reference/mcp.md) gives the parameters and children that the schema's components accept.

At file level, `theme` declares a [theme](@/docs/guides/themes-and-dark-mode.md), `timeline` defines a [timeline](@/docs/guides/animation.md) and `window` declares a [window](@/docs/guides/custom-windows.md) that the view can open by name.

To build the same interface from a program, [find the Rust APIs](@/docs/reference/rust-api.md).

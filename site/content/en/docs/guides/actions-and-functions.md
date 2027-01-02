---
title: Write actions and functions
summary: Loops, switch, dictionaries, missing values and functions that change the states of a view.
order: 99
---
An action is the block that runs on a click, a key or a change. This page gives what it can hold in `.vk`. In Rust and C, actions are written in the language itself.

```vk
@Observable class Cart {
    var items: [String: Int] = [:]

    func add(name: String) {
        items[name] = (items[name] ?? 0) + 1
    }

    func total() -> Int {
        var count = 0
        for (_, quantity) in items {
            count += quantity
        }
        return count
    }
}

view App {
    @State var cart = Cart()

    VStack(spacing: 12) {
        switch cart.total() {
        case 0: Text("The cart is empty")
        case 1: Text("1 item")
        default: Text("\(cart.total()) items")
        }
        ForEach(cart.items) { line in
            Text("\(line.key): \(line.value)")
        }
        Button("Add a pen") {
            cart.add("Pen")
        }
        Button("Empty") {
            cart.items.removeAll()
        }
    }
    .padding(24)
}
```

## Repeat and choose

| Write | Effect |
|---|---|
| `var total = 0` | A local value that can change. `let` gives one that does not. |
| `for x in list { … }` | Goes through a list, a range (`0..<3`), a dictionary or the letters of a text. |
| `for (i, x) in list.enumerated() { … }` | Gives the position of each item too. |
| `while condition { … }` | Repeats as long as the condition holds. |
| `break`, `continue` | Leaves the loop, or goes to its next turn. |
| `switch value { case 1, 2: … default: … }` | Runs the first case that has the value. A case also takes a range: `case 3...9:`. |
| `return` | Ends the action or the function, with a value if one follows. |

`if` and `switch` also go among views. To repeat views, use `ForEach`: `for` only goes in actions and functions. A loop that still runs after 5 seconds is stopped with an error, so a condition that is always true does not freeze the app.

## Dictionaries

`["Ana": 31, "Bo": 27]` links values to keys, and `[:]` is an empty dictionary. Keys are texts, integers or booleans, and keep the order in which they were added.

- `ages["Ana"]` reads a value, or gives `nil` when the key is not there.
- `ages["Ana"] = 32` adds or changes it. `ages["Ana"] = nil` or `ages.removeValue(forKey: "Ana")` removes it.
- `ages.keys`, `ages.values`, `ages.count` and `ages.isEmpty` describe it.

The same writing changes a part of any value: `people[0].name = "Ana"`, `groups["a"].append(3)`.

## Missing values

`nil` means "no value". `??` gives another one in its place: `name ?? "Nobody"`. A state that can be empty says so with a `?` after its type: `@State var selected: String? = nil`. `Int("12")` and `Float("1.5")` read a number in a text, and give `nil` when there is none.

## Functions

- A `func` at the top of a file only sees its parameters. It computes a value.
- A `func` in a view reads and changes the states of this view. It is called by its name: `add()`.
- A `func` in an `@Observable class` reads and changes the fields of the object, which `self` also names. It is called on the object: `cart.add("Pen")`.

A function that changes a state is called from an action. Called while the view is described, it gives an error.

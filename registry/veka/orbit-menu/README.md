# Orbit Menu

A menu whose choices turn around their button like planets, and wait for the pointer.

![Orbit Menu](Preview.png)

Activate `veka/orbit-menu` in your project (**Add-ons and plugins** in Veka Editor), then:

```
import "@veka/orbit-menu" as Om

view App {
    @State var choice = 0

    Om.OrbitMenu(items: [{ title: "Photo", symbol: "photo" }, { title: "Camera", symbol: "camera" }, { title: "Link", symbol: "link" }], title: "Add")
        .on(select) { i in choice = i }
}
```

- `items`: a list of `{ title, symbol }`, from 3 to 7; `select(Int)` gives the place of the chosen one.
- `title`, `symbol`: the button in the middle.
- `radius`, `tilt` (1: a circle, less: a ring seen from the side), `speed` (turns per minute).

It keeps the room of its orbit, open or closed.

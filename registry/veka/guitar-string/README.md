# Guitar String

A slider on a string: pull it, let go, it vibrates.

![Guitar String](Preview.png)

Activate `veka/guitar-string` in your project (**Add-ons and plugins** in Veka Editor), then:

```
import "@veka/guitar-string" as Gs

view App {
    @State var volume = 0.5

    Gs.GuitarString(value: volume, label: "Volume")
        .on(change) { v in volume = v }
}
```

- `value`: from 0 to 1; `change(Float)` gives the new one.
- `width`, `height`, `tint`.
- `pitch` (swings per second) and `damping` (how fast they fade).
- `step`: what the left and right arrows change. `label`: its name for a screen reader.

# Ink

Drops of ink that spread on wet paper and mix, one for each click.

![Ink](Preview.png)

Activate `veka/ink` in your project (**Add-ons and plugins** in Veka Editor), then:

```
import "@veka/ink" as Ik

view App {
    Ik.Ink(width: 420, height: 260) {
        Text("Click anywhere")
    }
}
```

- The content goes above the ink. Each click lets a drop fall.
- `colors` (one after the other), `paper`, `size` (of a drop).
- `start`: the drops there at first; `limit`: the most there can be, then the first one goes.
- `width`, `height`, `cornerRadius`.

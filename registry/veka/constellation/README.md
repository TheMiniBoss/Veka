# Constellation

Steps shown as a constellation: each one done lights a star.

![Constellation](Preview.png)

Activate `veka/constellation` in your project (**Add-ons and plugins** in Veka Editor), then:

```
import "@veka/constellation" as Co

view App {
    @State var done = 3

    VStack(spacing: .medium) {
        Co.Constellation(done: done, total: 8, figure: "whale", name: "The Whale")
        Button("Finish a task") { done = min(8, done + 1) }
    }
}
```

- `done`, `total`: the steps.
- `figure`: `"whale"`, `"fox"` or `"rocket"`; or `points`, your own list of `[x, y]` from 0 to 1.
- `name`: written in the sky once every step is done.
- `width`, `height`, `cornerRadius`, `color`.

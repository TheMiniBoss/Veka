# Bonsai

A progress shown as a tree: it grows with the value and blossoms at 100 %.

![Bonsai](Preview.png)

Activate `veka/bonsai` in your project (**Add-ons and plugins** in Veka Editor), then:

```
import "@veka/bonsai" as Bo

view App {
    @State var progress = 0.4

    VStack(spacing: .medium) {
        Bo.Bonsai(value: progress, label: "Export")
        Slider(value: $progress, in: 0...1)
    }
}
```

- `value`: from 0 to 1. The tree grows to each new value, and blossoms once when it reaches 1.
- `width`, `height`, `leaf`, `blossom`, `wood`, `pot` (colors).
- `label`: what a screen reader says before the percentage.

The leaves move a little while the work goes on (between 0 and 1), then the tree is still.

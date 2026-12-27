# Flip Board

A text that changes letter by letter, on the flaps of a station board.

![Flip Board](Preview.png)

Activate `veka/flip-board` in your project (**Add-ons and plugins** in Veka Editor), then:

```
import "@veka/flip-board" as Fb

view App {
    @State var next = "Paris 10:42"

    VStack(spacing: .medium) {
        Fb.FlipBoard(text: next, columns: 12)
        Button("Next train") { next = "Geneva 11:05" }
    }
}
```

- `text`: set in capitals. A character that is not on the drum stays blank.
- `columns`: how many letters the board has; `size`: the size of the letters.
- `ink`, `plate`, `frameColor` (colors).
- `flap`, `delay`: seconds for a flap to fall, and between two letters.

For several lines, put one board under another.

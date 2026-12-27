# Fireflies

Fireflies that gather to write a word and move aside for the pointer.

![Fireflies](Preview.png)

Activate `veka/fireflies` in your project (**Add-ons and plugins** in Veka Editor), then:

```
import "@veka/fireflies" as Ff

view App {
    Ff.Fireflies(text: "HELLO", width: 420, height: 200)
}
```

- `text`: capitals without accents, digits and `. : ! ? ' + -`; the rest stays blank. When it changes, the
  fireflies go from one word to the other.
- `width`, `height`, `cornerRadius`, `glow` (their color), `glowSize`.
- `wanderers`: how many fly around the word.
- `scenery: false`: without the evening behind them, to put them on your own dark background.

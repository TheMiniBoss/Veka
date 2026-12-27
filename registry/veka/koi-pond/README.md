# Koi Pond

Koi that swim under your content and come where you click.

![Koi Pond](Preview.png)

Activate `veka/koi-pond` in your project (**Add-ons and plugins** in Veka Editor), then:

```
import "@veka/koi-pond" as Koi

view App {
    Koi.KoiPond(fish: 6, width: 420, height: 260) {
        Text("Take a break")
            .font(.largeTitle)
            .foregroundStyle(.white)
    }
}
```

- The content goes above the water. A click drops food, and the koi come to eat it.
- `fish`, `size` (the length of a koi), `width`, `height`, `cornerRadius`.
- `shallow`, `deep` (the water), `colors` (the body and the patches of each koi).

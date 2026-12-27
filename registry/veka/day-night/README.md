# Day & Night

A light and dark switch where the sun sets and the moon rises over a small landscape.

![Day & Night](Preview.png)

Activate `veka/day-night` in your project (**Add-ons and plugins** in Veka Editor), then:

```
import "@veka/day-night" as Dn

view App {
    @State var dark = false

    Dn.DayNight(night: dark)
        .on(change) { v in dark = v }
        .preferredColorScheme(dark ? .dark : .light)
}
```

- `night`: whether it is on; `change(Bool)` gives the new state.
- `width` (its height is half of it).
- `label`: its name for a screen reader. Space turns it on or off.

# Veka Material System

A material is placed behind a view and transforms what is drawn behind it with its own shader. Capture
of the background, shapes, SDF fusion, groups and the flat fallback are shared by every material and by
the glass. The list of materials is closed, so every renderer knows how to draw each of them. The first
material is **Abstract Waves**.

## Abstract Waves

A translucent, refractive, undulating matter, ported from the Flow 6.0 prototype (its shader formulas and
constants are unchanged). Its wave field lives in window points and is shared by the whole window: the
waves stay continuous from one surface to the next, while a surface moves, resizes or fuses.

```swift
// .vk
Text("Controls")
    .padding(15)
    .material(.abstractWaves(cornerRadius: 24))

HStack(spacing: 10) {
    Panel().material(.abstractWaves(cornerRadius: 24))
    Text("+").frame(44, 44).material(.abstractWaves(shape: .circle))
}
.materialGroup(.abstractWaves(amplitude: 0.65, chroma: .focus), smoothness: 18)
```

```rust
// Rust
Text("Controls").padding(16.0).material(Material::abstract_waves().amplitude(0.7));
row.material_group(18.0, Material::abstract_waves().palette(WavesPalette::Ocean));
```

```c
// C
VekaAbstractWaves w = veka_abstract_waves_default();
w.chroma = VEKA_WAVES_CHROMA_FOCUS;
VekaElement *panel = veka_abstract_waves(content, &w, NULL);
VekaElement *bar = veka_abstract_waves_group(row, 18.0f, NULL, NULL);
```

`VekaAbstractWaves` can't grow without breaking compiled plugins. In C, `VekaMaterial` gives every style
(`.panel` and the five levels of the blurred material too) with every setting of the table below:

```c
VekaMaterial *m = veka_material_new(VEKA_MATERIAL_STYLE_REGULAR);
veka_material_set(m, VEKA_MATERIAL_SETTING_EDGE_LIGHT, 0.5f);
veka_material_set_shape(m, VEKA_BACKDROP_SHAPE_ROUNDED_RECTANGLE, 24.0f);
VekaElement *card = veka_material(content, m); // consumes both
VekaElement *bar = veka_material_group(row, 18.0f, veka_material_new(VEKA_MATERIAL_STYLE_PANEL));
```

`veka_material_copy` lays the same material on several views.

### Settings

Every setting is optional. The defaults are Veka's look, tuned in the Abstract Waves Studio from the Flow 6.0
prototype; the V6.0 column gives the prototype's values (Rust `AbstractWavesMaterial::v6()`,
`WavesTuning::V6`).

| `.vk` | Default | V6.0 | Effect |
| --- | --- | --- | --- |
| `amplitude` | 2 | 0.65 | Height of the waves. |
| `waveSize` | 81 | 81 | Size of the waves, in points. |
| `speed` | 1.571 | 1 | Speed of the field; 0 freezes it. |
| `intensity` | 1 | 1 | Relief of this surface (small controls use 0.4 to 0.8). |
| `refraction` | 26.703 | 26 | Displacement of the background by the relief. An edge reads no farther than 32 points: past that, what is right outside it. |
| `dispersion` | 8 | 1.9 | Separation of colors by the relief. |
| `highlight` | 1 | 1 | Specular highlights and rim, 0 to 1. |
| `magnification` | 0 | 0 | Magnifying lens, 0 to 1 (a slider thumb). |
| `blur` | 0 | 0 | Slight blur of what is seen through, in points. |
| `opacity` | 1 | 1 | Opacity of the matter (animatable: a selection that fades in). |
| `shape`, `cornerRadius` | rounded, 16 | rounded, 16 | `.capsule`, `.circle`, `.ellipse`, `.rectangle` or rounded corners. |
| `spectrum` | the Veka palette | the original palette | A color (two neighbours are drawn from it) or a gradient (its start, middle and end). |
| `palette` | `.veka`, or `.accent` under a `.tint` | `.original` | A preset: `.veka`, `.accent`, `.original`, `.amethyst`, `.ocean`, `.aurora`, `.sunset`, `.silver`. |
| `chroma` | `.always` | `.always` | `.focus`: colored when the surface holds the keyboard focus or the last press, eased in and out; `.monochrome`: never colored. |
| `interactive` | true | true | A press dents the field under the pointer and sends a pulse ring through it. |

By default the three colors are the gradient of the Veka logo, as on the website: #0A78FF, #12B4FF, #00F0D0.
`.accent` draws them from the app's accent instead: the prototype's spread (in OkLch) moved around the
accent, so the original accent #B34BDD gives the original palette back.

`.material(.panel)` (Rust `Material::panel()`) is the preset for panels: `chroma: .monochrome`, `speed: 0`,
`refraction: 2.2`, waves 3 times larger, `amplitude` at 22 % and `highlight` at 40 % of their defaults, no fibers and `foldLight: 0.18`: a few broad folds, barely seen (2.4 times higher in light mode, where white shows less), so that small text reads on it; its edge reaches 8 points at most (`edgeRefraction: 4.6`), the margin of a panel, so that it does not bring in a title or a line beside it. It takes the settings of
`.abstractWaves` too (`.panel(cornerRadius: 24, elastic: true)`). The sidebar of a `NavigationSplitView`, `Panel`, `GroupBox`,
menus, popovers, tooltips and sheets are made of it, the lists on it paint no background of their own, and a window showing
it draws no new frame at rest.

#### Finer constants

The shader's constants, as the Flow studio names them, are settings too (Rust `WavesTuning`, C
`VekaWavesTuning`).

| `.vk` | Default | V6.0 | Effect |
| --- | --- | --- | --- |
| `frequency`, `bend` | 0.953, 1.08 | 1, 1 | Frequency and bending of the waves. |
| `foldHeight` | 2.423 | 1.45 | Height of the folds. |
| `fiberHeight`, `fiberFrequency` | 0.173, 2.335 | 0.12, 3.5 | Height and frequency of the fine fibers. |
| `bezelHeight`, `bezelWidth` | 16, 0.5 | 4.8, 5.8 | Height and width (points) of the rounded edge. |
| `edgeRefraction`, `edgeWidth` | 9, 11 | 0, 11 | The edge lens: how far it reads at the very edge and its width, in points. |
| `foldLight` | 1 | 0 | How much the folds are seen by themselves, and not only by what they bend. |
| `edgeLight` | 1 | 0 | The light on the edge: a thin even line, brighter at the top; in light mode a gray hairline outside it draws the edge on white. |
| `pressure` | 0.714 | 1 | Depth of the dent under a press. |
| `pulse`, `pulseSpeed`, `pulseWidth`, `pulseDecay` | 1.571, 190.11, 39.929, 10 | 1, 175, 36, 1.95 | Strength, speed (pt/s), width (pt) and decay (1/s) of the pulse ring. |
| `reflection`, `reflectionOffset` | 2, 17.802 | 1, 29 | Strength of the reflection and how far it is taken. |
| `specular`, `shininess` | 0.387, 58.865 | 1, 29 | Strength and sharpness of the highlights. |
| `rim`, `shadow` | 0.799, 0 | 1, 0.13 | Rim light and shadow of the relief. |
| `tint`, `veil` | 1.442, 0.094 | 1, 0.10 | Strength of the spectrum's tint and of the neutral veil. |
| `clarity` | 0 | 0 | 0 the full matter, 1 only what is seen through, refracted. |
| `lens` | 4 | 1 | Strength of the lens of a magnifying surface. |

#### The edge

Every surface refracts at its edge in the same way, whatever its relief, its `refraction` and its opacity. A
large surface (a panel, a menu) brings in what is right outside it, so an opaque one refracts too. A sheet has no edge refraction: over the dimmed window it would read as a second frame. A
small one (less than about 50 points high: a button, a knob) bends its own inside, so that it keeps its shape and
its color up to the rim. The crests of the waves carry the lens farther: the edge undulates with them. The C API
does not have `edgeRefraction`, `edgeWidth`, `foldLight` and `edgeLight`: its surfaces use the defaults.

A thin line of light follows the edge, even along the sides and brighter at the top. In light mode a gray hairline
goes along it, outside, since white does not show on a white window. A sheet has none, for the same reason as above.

#### The blurred material

`.material(.regular)` (Rust `Material::regular()`, or `.material_thickness(Thickness::Regular)`) lays the matter of the
menus behind any view: neutral and still, its waves only bend what is behind, which it blurs. It has five levels:

| `.vk` | As SwiftUI writes it | Rust | C (`VEKA_MATERIAL_STYLE_…`) | Covers what is behind | Blur |
|---|---|---|---|---|---|
| `.material(.ultraThin)` | `.background(.ultraThinMaterial)` | `Material::ultra_thin()` | `ULTRA_THIN` | 2 % | 2.9 pt |
| `.material(.thin)` | `.background(.thinMaterial)` | `Material::thin()` | `THIN` | 14 % | 5 pt |
| `.material(.regular)` | `.background(.regularMaterial)` | `Material::regular()` | `REGULAR` | 34 % | 8.5 pt |
| `.material(.thick)` | `.background(.thickMaterial)` | `Material::thick()` | `THICK` | 57 % | 12.5 pt |
| `.material(.ultraThick)` | `.background(.ultraThickMaterial)` | `Material::ultra_thick()` | `ULTRA_THICK` | 77 % | 16 pt |

In `.material(…)`, a level takes the settings of `.abstractWaves` (`.regular(cornerRadius: 24, elastic: true)`). In
`.background(…)`, it fills the frame, as in SwiftUI, or the `shape` given (`shape: .capsule`). A theme changes a level
with `material.regular` and the others, from 0 to 1. With transparency reduced, a level is a plain fill.

#### Over content

Menus, popovers, sheets and floating panels are clear: a thin veil, a soft blur, and the full waves of the material,
seen by how they bend what is behind and not by themselves. On these surfaces and on `.panel`, the light seen through
is limited: past half of the limit it rises more and more slowly, so that white under a dark menu becomes a gray on
which white text keeps a contrast of 4.5. In light mode the same holds for what is dark. Colors keep their hue.

`.backdropQuality(.low)` on a subtree lowers the quality of its effects.

### Abstract Waves Studio

`cargo run --example abstract_waves_studio`: a live preview laid out like the prototype and a slider for
every value, with the spectrum, the activation, motion, multilayer refraction, quality and the preview
theme. It opens on Veka's defaults (group smoothness 9.725, spring stiffness 364.973 and damping
28.393 for the geometry). **Copy** and **Paste** exchange the settings with the Flow studio's format
(`material`, `spectrum`, `render`, `preview`); `amplitude` is in percent there. **Reset** brings back
Veka's defaults and **V6.0** loads the prototype's values and palette. The studio also holds the
controls (see [Design Lab](#design-lab)): **Material** in its list opens these settings.

### Groups, morphing and layers

- **Fusion**: in a `.materialGroup`, the shapes of the `.material()` (and `.glass()`) members fuse like
  drops closer than `smoothness` points, with one continuous matter and no inner edge.
- **Morphing**: the material follows animated geometry (frame, offset, matched geometry). While a surface
  is resized its waves stretch with the speed of the resize, then relax.
- **Layers**: a surface drawn over another one refracts it (the engine recaptures the composed area). A
  `.material()` inside a member of a group, such as a slider's track and thumb inside a panel, stays a
  surface of its own drawn over the group.

### Custom views (experimental)

The five things SwiftUI's *Applying Liquid Glass to custom views* does, with Abstract Waves. The last
three rows are **experimental**: their API may change, and a view that does not use them is drawn as before.

| Liquid Glass | Rust | `.vk` |
| --- | --- | --- |
| `.glassEffect(in:)`, `.tint` | `.material(Material::abstract_waves().shape(Shape::Capsule).spectrum(color))` | `.material(.abstractWaves(shape: .capsule, spectrum: .Orange))` |
| `GlassEffectContainer(spacing:)` | `.material_group(spacing, material)` | `.materialGroup(.abstractWaves(), smoothness: 40)` |
| `.interactive()` | `Material::abstract_waves().elastic(true)` | `.abstractWaves(elastic: true)` |
| `.glassEffectUnion(id:namespace:)` | `.material_union("weather")` | `.materialUnion("weather")` |
| `.glassEffectID`, `.glassEffectTransition` | `.material_id("eraser")`, `.material_transition(MaterialTransition::Materialize)` | `.materialID("eraser")`, `.materialTransition(.materialize)` |

- A press always dents the matter and sends a pulse (`interactive`). With `elastic`, the surface also swells
  as a button and reaches toward the pointer: the side near it moves out (up to 12 % of the view's size, 12
  points at most) while the far side holds, on each axis, so that a diagonal pull shows too. It springs back.
  Taps and drags on the view still reach it, and pressing a button inside it deforms it too. It stops 1 point
  short of the matter and controls beside it, and of the window's edges: leave 16 points around it for its full reach.
- A union is one shape, the bounding box of its views, with the shape of the first one (circles make a
  capsule).
- With `.materialID`, a view that appears or disappears under an animation (`withAnimation`) has its shape
  grow out of the nearest one closer than the group's `smoothness`, and go back into it, content included.
  Farther, or with `.materialize`, it condenses in place with its matter fading in. Brought back while its
  shape is still leaving, a view grows again from where it was. A view leaving while
  another with the same id enters hands it its shape. `.identity` leaves only the content's transition.
- With « Reduce motion », shapes do not move: they fade in place, and nothing stretches.
- These modifiers go after `.material`, inside the `material_group`. A group fuses at most eight shapes.
  In C: `veka_material_union`, `veka_material_id` and `veka_material_transition`.

`cargo run --example vk -- abstract_waves_custom` shows them all
(`crates/veka/examples/vk/abstract_waves_custom.vk`).

### Controls

Veka's controls are made of Abstract Waves by default (`ControlStyle::AbstractWaves`); the previous look
stays available, unchanged, with `ControlStyle::Classic`:

```rust
App::new().control_style(ControlStyle::Classic);          // the whole app
form.control_style(ControlStyle::Classic);                 // a part of it
Button("Save", save).button_style(ButtonStyle::Prominent); // the main action of a screen
```

```swift
// .vk
Form().controlStyle(.classic)
Button("Save") { save() }.buttonStyle(.prominent)
```

| Control | At rest | While touched |
| --- | --- | --- |
| `Button` | A capsule of neutral matter (`.prominent`: over the spectrum's gradient, white label; `.plain`: no background) | Swells with a spring; the press dents the matter and sends a pulse |
| `Toggle` | Flat track, the spectrum's gradient when on; white knob | The knob turns into colored matter and stretches |
| `Slider` | Flat rail, filled with the spectrum's gradient; white knob | The knob becomes colored matter and swells |
| `Stepper` | Flat capsule | The held half turns into colored matter |
| `Picker` (segmented) | A capsule of neutral waves, the selection a lighter drop under its label | The selection takes the colors of the app and swells while it is held or slides, stretched toward the chosen segment |
| `Picker` (menu) | A capsule of matter | More relief |
| `TextField`, `SecureField`, `TextEditor` | A flat, rounded well, a hairline around it | With the focus: the matter of a menu, whose waves only bend and blur what is behind, and a ring of the spectrum around it |
| `TabView` | The tabs are a segmented capsule, centered over the content | As the segmented `Picker` |
| `ColorPicker` | Round swatches; its panel is a popover of matter | The panel grows out of the picker |
| Scroll bars | A thin flat capsule | The dragged thumb turns into matter |
| `.sheet` | A surface of matter over the window's color; the window dims | Grows out of the button that presented it (or zooms in when it was put on a whole window), and back |

The matter of controls is calm (`speed` 0: no permanent loop, `intensity` 0.4 to 0.8). Its waves are 46 points,
so that a button shows whole folds. At rest they are neutral; a control takes its colors while it is pressed,
dragged or focused (`.vibrance(.vivid)` colors everything at rest, large surfaces softly). The spectrum is Veka's,
or the app's tint when it set one (`.tint`), for panels, menus and the text caret too. The title of a filled button
is black on a light tint, such as a yellow. Only buttons are matter at rest, so a form stays within
the guidelines' few surfaces at once. The focus ring is a ring of the spectrum.

#### Tuning the controls (`ControlTuning`)

As with Liquid Glass, an app adapts a few global settings of the controls, and the material's optics stay
inside Veka. `ControlLook` has four: **clarity** (-1 tinted, 0 Veka's, 1 clear: the base under the matter),
**relief** (0 flat, 1 Veka's, 2 deep), **roundness** (0 square, 1 Veka's capsules) and **bounce** (0 none,
1 Veka's, 2 lively: presses and morphs). They apply to every control, or to one `ControlKind` (buttons,
toggles, sliders, menus, sheets…):

```rust
App::new().control_tuning(
    ControlTuning::new()
        .all(ControlLook::default().clarity(0.4))
        .set(ControlKind::Button, ControlLook::default().roundness(0.5)),
);
form.control_tuning(ControlTuning::new().all(ControlLook::default().relief(0.6))); // a part of it
```

The default tuning is Veka's look, unchanged. The technical settings (relief, waves, refraction, dispersion,
highlights, lens, blur, opacity, swell, base, corner radius, spring of each kind) are tuned in the studio
only, then become Veka's defaults: each kind has its own (clear buttons with strong highlights, clear
menus and popovers with a light blur, a flatter toggle…), and a tuning's settings are relative to them
(clarity 0 and every factor 1 are Veka's look of that kind).

#### Design Lab (in the Abstract Waves Studio)

`cargo run --example abstract_waves_studio` tests the controls one by one (buttons, toggle, slider,
stepper, pickers, menu, context menu, popover, tooltip, text fields, text editor, tabs, color picker,
scroll bar, sheet): pick one in the list (or **Previous** /
**Next**), see it in Abstract Waves, in the classic look or both side by side, on a dark, light or colored
background, with Veka's spectrum or an app tint, enabled or disabled. Under the stage, **What to check**
lists what to verify on that control (rest, press, release, disabled). **Normal** shows it alone, **Large**
adds a magnified copy (×2 or ×3, with the same values; use the control at its size), **In context** puts
it in a use case: **Simple** (a sign-in form), **Medium** (a settings window with tabs and menus) or
**Complex** (a dense inspector beside a list, with menus, a popover and a sheet). On the right, its
tuning: which controls share it (**Same tuning**) and which kinds are linked to it (**Linked**: a menu
grows out of its menu button, popovers and sheets start from its look…), a click opening them; the
public look, for every control or this kind only, and Veka's internals, each with a line on what it
changes, and only those the kind uses; **Copy** / **Paste** exchange the tuning as JSON (`{"all": {…}, "controls": {"button": {"look": {…}, "internals": {…}}}}`).
### Morph

A control and what it presents share one surface of matter (Apple's morph, with Abstract Waves): a
`Picker` in menu style or a `Menu` grows into its menu, a context menu grows out of the point of the click,
a `.popover` out of its view, a `.sheet` out of its button. The surface follows a spring (response 0.4 s, damping 0.82); the rows come
once it is mostly there. Closed, the menu takes no more clicks and its matter shrinks back into the control.
It reads as one widget changing, not two crossfading: the control is not drawn under the surface while it
grows, and the surface blends from the control's look to the menu's. Submenus grow out of their line.
With « Reduce motion », menus, popovers and sheets only fade.

### Accessibility and quality

- Reduced motion: the field is frozen, presses neither dent it nor send pulses; the focus color still
  follows (instantly).
- Reduced transparency, or backdrop quality `Off`: a flat tone (the window background mixed with the
  middle color of the spectrum).
- Backdrop quality `Low`: one texture read per pixel instead of four, without fibers.

### Performance

Surfaces further apart than their reach (about 115 points: what their refraction and reflection read
around them) share one capture of the background. Closer surfaces recapture what the previous one
composed, so that each refracts its neighbours: at most one capture (a copy of the area, no blur pyramid
unless `blur` is set) and two passes per surface. Nothing is allocated per frame and nothing is read back
from the GPU. Only the field's clock changes from frame to frame: the tree is not repainted. The load test
`a_hundred_surfaces_stay_bounded` (`veka-render-wgpu/tests/abstract_waves.rs`) checks these bounds.

Waves that nobody touches are drawn 30 to 48 times a second, not at the rate of the display, and stand still in a window
that is not in front. A host of your own gets this by drawing when `Surface::needs_frame_now` is true, and otherwise
after `Surface::next_frame_delay`. `Surface::needs_frame` alone asks for every picture.

### Tools

`describe_component material` (MCP, editor) lists the settings above. `render_vk` renders a view that uses
the material.

### Reference

`veka-render-wgpu/tests/abstract_waves.rs` compares Veka with frames of the prototype rendered by Chromium
(mean difference below 0.2 / 255), and checks fusion, continuity, layers, focus and the glass (unchanged).
The demo is `crates/veka/examples/vk/abstract_waves.vk` (`cargo run --example vk -- abstract_waves`).

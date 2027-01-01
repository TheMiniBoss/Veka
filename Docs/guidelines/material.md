# Material and depth

### VG-MATERIAL-01 (should) Choose the lightest surface that keeps content legible.

The blurred material is the matter of the menus for any view: neutral, still, seen by how its waves bend and blur what is behind. It has five levels, from the clearest to the most opaque: `.material(.ultraThin)`, `.thin`, `.regular`, `.thick` and `.ultraThick`, or, as SwiftUI writes them, `.background(.regularMaterial, shape: .capsule)`. In C, `veka_material_new` takes the same levels. Start from `.regular`. Go thinner for a few words over a picture that should stay recognizable, thicker for longer text or over a busy picture. Every level keeps text in the foreground color readable over any content. Secondary text reads better on the thicker ones, but keep it for what can be missed. Use one level for all the surfaces of a region. A level shows only where something is behind it: on a plain window, use `.panel` (VG-MATERIAL-05).

A theme changes how much a level covers what is behind, from zero to one, and its blur follows: `material.ultraThin` (0.02), `material.thin` (0.14), `material.regular` (0.34), `material.thick` (0.57) and `material.ultraThick` (0.77). Keep them in this order.

Check reduced transparency as well as both appearances. Apply a corner clip after the material to contain the entire surface.

### VG-MATERIAL-02 (should) Reserve depth for controls and floating surfaces.

Let a toolbar, an inspector or a transient menu float above a plain reading surface. Start with one expressive material per region. If a window already shows two or three distinct surfaces, try removing one before adding another. A long document or table benefits from a stable background. A still panel (VG-MATERIAL-05) is not an expressive material: it does not count against that one.

Use glass when the main cue is separation from the background. Use Abstract Waves when a press, drag or change in focus should be felt across a surface. A quiet backdrop gives refraction something to reveal without competing with the label.

### VG-MATERIAL-03 (must) Keep text legible as the background changes.

Move a floating panel across a bright image, a dark image and a detailed pattern. Read the smallest label at each position. Try `.focus` or `.monochrome` for text-heavy controls. If a label still disappears, use a solid backing. Repeat with transparency reduced.

### VG-MATERIAL-04 (should) Group surfaces that behave as one object.

Waves that flow keep the window drawing, though less often while nobody touches them, and not at all in a window that is not in front. Keep them for one or two surfaces, and lay the others on still matter (`.panel` or a level of the blurred material), which costs nothing at rest.

Use a material group when neighboring controls should merge as they approach. Keep an independently draggable thumb distinct from its parent panel. Reduce local backdrop quality if a dense group slows resizing or scrolling. Check the effect at normal window size before changing the quality of the whole app.

### VG-MATERIAL-05 (should) Lay sidebars, cards and toolbar capsules on still, neutral matter.

`NavigationSplitView` draws its sidebar as a panel, `Panel` is the surface of every other panel ([VG-PANEL-01](navigation-and-panels.md)), `GroupBox` puts related content on a card, menus, popovers, sheets and floating panels lie over content on a clearer matter with the same edge (VG-MATERIAL-08), and `.material(.panel)` lays the same matter under a toolbar capsule or a card of your own. Start from `.panel` for every surface that holds text, and add only what it needs (`.panel(cornerRadius: 24, elastic: true)`): settings copied from `.abstractWaves(…)` keep the strong waves of a control and drift from the other panels. Lay it on `.WindowBackground`: on a white `.Background`, neutral matter doesn't show in light mode. It stays still until pressed, takes no color (but softly in a `.vivid` subtree) and hardly bends what is behind it except at its edge, so it neither competes with the content nor keeps the window drawing. Keep reading surfaces, such as a document, a code editor or a long table, on a plain background. With transparency reduced, the matter becomes a plain fill. `.controlStyle(.classic)` brings back flat sidebars and cards.

### VG-MATERIAL-06 (should) Unite and morph only the shapes that act as one tool.

Experimental: `.materialUnion`, `.materialID`, `.materialTransition` and `elastic` may change. Unite views that work as one control, such as two related tools. Let a shape grow out of its neighbour when the new view comes from it, as a toolbar that expands (in Veka Editor, **Stop** comes out of **Run**), and let one that appears far away materialize. Give a group a smoothness close to its layout's spacing, so that shapes are apart at rest unless they belong together. Make elastic only what answers a press, such as a button, or a card that opens something wherever it is pressed (keep a button in that card for the keyboard and screen readers). Pulled, an elastic view reaches up to 16 points past its frame toward the pointer, and stops short of the matter and controls beside it, and of the window's edges: give it that room where its stretch should show. With reduced motion, shapes fade in place.

### VG-MATERIAL-07 (should) Keep the same edge and visible waves on every surface.

Every Abstract Waves surface refracts at its edge with the same strength, and its folds are visible even without color. A thin, even light follows the edge, brighter at the top, with a gray hairline in light mode: it separates a surface from what is behind without a border, so don't add a stroke around one. Leave `edgeRefraction`, `edgeWidth`, `foldLight` and `edgeLight` at their defaults: a surface with another edge looks made of another material. `.material(.panel)`, and with it every docked panel, card and tooltip, is the exception: small text lies on it, so it has only a few broad folds, barely seen. What lies over content (VG-MATERIAL-08) shows no folds of its own, only what they bend. Lay text on that preset, not on stronger or finer waves. The edge of these surfaces reaches no farther than a panel's margin (8 points), so that it does not pick up the title above a card or the line of a toolbar beside it: keep that distance around one. Its edge shows all around: lay a picture or a cover inside it, `.xs` from the sides with corners of `.medium` in a card, not up to its edge. Only a sheet has no edge refraction and no edge light: over the dimmed window they would read as a second frame. Don't remove the waves to make a control calmer. Use smaller, gentler ones, as Veka's controls do. Check a new component over text and over a colored shape, in light and in dark: the edge is clean, without dots or fragments, and the label reads.

### VG-MATERIAL-08 (should) Let what is behind show through what lies over it.

Menus, popovers, sheets and floating panels are clear: the content under them keeps its colors, bent by the waves and softly blurred, over a thin veil (a sheet has a denser one, since people read it longer). An alert blurs more, since it opens over anything and must read at once. Don't fill one with an opaque background, which hides the material. Text on them stays readable without it: in dark mode what is seen through never gets too light, and in light mode never too dark, so that text in the foreground color keeps a contrast of at least 4.5 over any content. `.material(.panel)`, secondary buttons, menu buttons and text fields have the same limit. Text of ordinary size behind never keeps its shape, on a screen of any density; the large letters of a title can still be made out through `.ultraThin` and `.thin`, so take `.regular` or thicker over one. For a surface of your own over content, use a level of the blurred material (VG-MATERIAL-01), which is the same matter. Use the foreground color for what must be read there, and keep secondary text for what can be missed. A tooltip stays solid: it is small and shows over text. With transparency reduced, all of them are solid.

### VG-MATERIAL-09 (should) Bend the real desktop behind a window, or use the system's blur.

A dock, a bar or a panel in a transparent window looks made of the same matter as the rest when its material bends what is really behind it. Give that picture with `.behind_window(&image, frame)` (`.behindWindow` in `.vk`), from an app that already draws the desktop or captures it, and keep it up to date with a live image: an old picture shows a desktop that is no longer there. Leave the window itself out of the picture, and lay the picture at the frame of its screen, so that nothing jumps at the edge of the material. Without such a picture, take the blur of the system (`SystemBackdrop`) rather than a picture that only resembles the desktop, and don't ask for the permission to record the screen for decoration alone. Keep `.capture_behind(true)`, which makes Veka capture the screen, for an app where that look is the point, such as a desktop shell: give a panel that fills its window a system backdrop for the people who refuse (it fills the whole window, so a capsule alone goes without), and a setting that turns the capture off. Text keeps the same contrast limits as over content (VG-MATERIAL-08).

See [control states](abstract-waves-controls.md) for what should change during a gesture.

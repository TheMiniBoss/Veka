# Veka kit for Figma

The components of Veka in Figma, in light and dark: buttons, toggle, slider, stepper, segmented picker, text field,
menu and surface. Everything is read from what Veka draws, so the kit follows Veka: run the plugin again after a new
version.

## Use it

1. In the Figma **desktop** app, open the design file that will hold the kit.
2. **Plugins → Development → Import plugin from manifest…**, then choose `figma/plugin/manifest.json`.
3. Run **Veka → Create or update the kit**. It adds a **Veka kit** page with the components, the variables of the
   **Veka** collection and a preview.
4. **Veka → Switch light / dark** changes the whole kit. Figma's free plan has one mode per variable collection, so
   the plugin keeps both palettes as variables and switches which one is used.

A second run updates the kit in place: components keep their identity, and what was changed on an instance stays.

## Veka's font

Install the fonts of `fonts/LTFlodeNeue` on your computer before running the plugin, to have Veka's own type.
Without them the plugin uses Inter, and buttons are a little wider or narrower than in Veka.

## Live waves

`shader/waves-refraction.ts` is Veka's Abstract Waves as a Figma shader. With it, the waves bend what is behind them
and follow a component's size. Without it, the plugin uses pictures of the waves in `waves/`.

To add it, give the code to Figma's agent and keep the name **Waves refraction**, then run the plugin again. A plugin
cannot create or change a shader, so this is done by hand again when Veka changes its waves: the plugin says so.

**Limit:** an instance of a surface made larger than its component is cut about 4 points short on its right and
bottom sides, on screen and in exports, with square corners there. At the component's own size it is whole. Neither
the plugin nor the shader sets a fixed size there, so this seems to be how Figma draws the effect.

## Change the kit

`kit.json` and `waves/` are generated from the controls: don't edit them. After a change to a control's look, run
`cargo xtask figma-kit` (it needs a GPU, or a software one) and commit `figma/`. On Linux, `cargo test` fails while
they no longer match.

The components are listed in `crates/veka-render-wgpu/tests/figma_kit.rs`.

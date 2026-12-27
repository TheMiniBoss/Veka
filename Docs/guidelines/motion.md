# Motion

### VG-MOTION-03 (must) Respect reduced motion.

Keep the final state readable without animation. Use quick for local feedback, standard for a change of state and slow for a larger rearrangement. The Colora keys use seconds.

| Key | Seconds |
| --- | ---: |
| duration.quick | 0.15 |
| duration.standard | 0.35 |
| duration.slow | 0.60 |

Use `.animation(.quick, value: count)` for ease-in-out or `.animation(.linear(duration: .slow), value: count)` for a timed curve. In Rust, use `.animation_duration(Animation::linear(0.6), DurationToken::Slow, count)`. Keep spring motion on the existing smooth, snappy and bouncy presets.

### VG-MOTION-01 (must) Keep idle content still.

A loop in the content area is appropriate only while work is in progress. Stop it on success, failure and cancellation. A progress label such as “Copying 4 of 12 files” must remain readable throughout. Keep any slow ambient drift behind the content and pause it when the window loses focus.

In `.vk`, give that drift to a looping `timeline`, which pauses by itself; a `@Clock` goes on. A decoration such as Koi Pond or Fireflies suits a welcome, a pause or an empty state, one at a time, and never sits under text to read or work in progress.

### VG-MOTION-02 (should) Use at most one celebration per completed action.

For a first successful publish, a single symbol bounce can draw attention to the result. Keep the confirmation visible after it settles. A routine autosave only needs a quiet change from “Saving…” to “Saved”. Reopening the window should never replay the celebration.

Give an Abstract Waves surface that shows the result `.celebrate(value)` (`.celebrate(value: exports)` in `.vk`), with a value that changes once per finished action, such as a counter. Its color rises at once and fades out in under a second. It does not play when the view first appears.

### VG-MOTION-04 (should) Match the motion to the change.

| Change | Starting point | What to check |
| --- | --- | --- |
| A button opens a panel | `.transition(.zoom(sourceID:))` with `.snappy` | The panel comes out of that button and goes back into it |
| A panel opens by itself | `.smooth` | The panel settles without bouncing over its text |
| A selection snaps into place | `.snappy` | A small rebound reinforces the destination |
| A playful milestone | `.bouncy` | The effect ends after one response |
| An item moves between layouts | `matchedGeometryEffect` | Its identity remains clear across both positions |
| A value or color changes | A timed curve | The final value stays easy to read |

Controls already move by themselves: a button lights up under the pointer and springs back from a press, a menu highlight and the disk of a calendar slide to the next choice, a focus ring closes in on its field, and a progress bar glides to its new value. Do not add a second animation to the same change.

### VG-MOTION-05 (should) Bring a panel out of the button that opens it.

People then see where the panel comes from, and where to click to put it away. Mark the button with `.matchedTransitionSource(id: "library")`, give the panel `.transition(.zoom(sourceID: "library"))`, and animate the state that shows it with `.animation(.snappy, value: libraryOpen)` on a view around both. A drop of matter leaves the button, holds on to it for a moment, and becomes the panel, with its content. Clicked again on the way, it turns back.

Put the transition last on the panel, after its padding and its frame. When "Show" and "Hide" are two buttons, give both the same id. The panel goes back into the one that stays on screen. Without its button on screen, the panel grows a little in place.

Menus, pickers, date and color pickers, popovers, sheets and alerts already do this, as does the sidebar of a `NavigationSplitView`. For `.inspector(isPresented:)`, mark its button `.matchedTransitionSource(id: "inspector")`. Do not add a transition to them. With reduced motion, all of them only fade.

A sheet or an alert that opens far from its button (more than 320 points between their edges), or that no button opened, fades in its place instead: a dialog that crosses the window takes the eye away from its question. You have nothing to set.

Anima's three spring presets share a 0.5 second response and use damping of 1.0, 0.85 and 0.7 respectively. Response describes the spring, so use a timed curve when the end time matters. Use a timeline for a sequence whose stages have distinct meanings.

Timelines follow these rules for you: with reduced motion, a timeline that ends jumps to its end and still fires its events, and a looping timeline holds still. A looping timeline also holds while its window is inactive.

With reduced motion, keep the same final layout and focus. A fade or immediate change can replace travel and scaling. For essential progress, provide a count or status label that works even when the wave field is still.

---
title: Rolling digits, phases, waiting and sharing
summary: contentTransition(.numericText()), phaseAnimator, redacted while loading, and ShareLink.
order: 103
---
Four SwiftUI tools to bring an interface to life: digits that roll when they change, an animation in several steps, gray placeholders while content arrives, and a button that opens the system's share.

This example shows an order card: its total rolls, the icon bounces at each send, the card is gray while it loads, and a button shares it.

```rust tab
use veka::prelude::*;

fn order(loading: bool) -> impl View {
    component(move || {
        let mut total = State::new(12);
        let mut sends = State::new(0u32);
        VStack![alignment: Alignment::Leading, spacing: 12;
            Text(format!("{} €", total.get()))
                .font(Font::Title)
                .content_transition(ContentTransition::numeric_text_value(total.get() as f64)),
            SystemImage("paperplane").phase_animator(
                vec![1.0f32, 1.4, 1.0],
                Some(sends.get()),
                |view, &scale| view.scale_effect(scale),
                |_| Animation::snappy(),
            ),
            Button("Add", move || total += 3),
            Button("Send", move || sends += 1),
            ShareLink("https://veka.dev/order/12").subject("My order"),
        ]
        .redacted(if loading { RedactionReasons::PLACEHOLDER } else { RedactionReasons::NONE })
        .padding(16)
    })
}
```

```vk tab
view Order {
    @Param var loading = false
    @State var total = 12
    @State var sends = 0

    VStack(alignment: .leading, spacing: 12) {
        Text("\(total) €")
            .font(.title)
            .contentTransition(.numericText(value: total))
        Image(systemName: "paperplane")
            .phaseAnimator([1.0, 1.4, 1.0], trigger: sends, animation: .snappy) { content, scale in
                content.scaleEffect(scale)
            }
        Button("Add") { total += 3 }
        Button("Send") { sends += 1 }
        ShareLink(item: "https://veka.dev/order/12", subject: "My order")
    }
    .redacted(reason: loading ? .placeholder : .none)
    .padding(16)
}
```

```c tab
#include <stdio.h>
#include "veka.h"

static VekaElement *phase(VekaElement *content, size_t phase, void *user) {
    (void)user;
    static const float scales[] = {1.0f, 1.4f, 1.0f};
    return veka_scale_effect(content, scales[phase]);
}

VekaElement *card(int total, int sends, bool loading) {
    char text[32];
    snprintf(text, sizeof text, "%d €", total);
    const char *items[] = {"https://veka.dev/order/12"};
    VekaElement *views[] = {
        veka_content_transition_numeric_value(veka_text(text), total),
        veka_phase_animator(veka_image_system("paperplane"), 3, true, sends, NULL, phase, NULL),
        veka_share_link(items, 1, NULL, "My order", NULL),
    };
    VekaElement *v = veka_vstack(12, views, 3);
    return veka_redacted(v, loading ? VEKA_REDACTION_REASON_PLACEHOLDER : VEKA_REDACTION_REASON_NONE);
}
```

## Rolling digits

- `.content_transition(ContentTransition::numeric_text())` (`.contentTransition(.numericText())` in `.vk`) rolls the characters of a `Text` that change: the old digit leaves upward, the new one comes from below. The characters that stay slide to their new place (from 99 to 100, for instance).
- `numeric_text_counts_down(true)` (`.numericText(countsDown: true)`) rolls them the other way, and `numeric_text_value(v)` (`.numericText(value: v)`) picks the direction according to whether the value goes up or down.
- `ContentTransition::OPACITY` (`.opacity`) fades the old text into the new one. `IDENTITY` changes at once.
- The transition plays each time the characters change, like symbol replacement. When the system asks to reduce motion, the digits fade instead of rolling.
- In C: `veka_content_transition(view, "numericText")`, `"numericText.countsDown"`, `"opacity"`, and `veka_content_transition_numeric_value(view, value)`.

## Animation in several steps

- `.phase_animator(phases, trigger, content, animation)` draws the view for each phase and animates it from one phase to the next, with the animation of the phase it arrives at.
- With a trigger, each change plays the phases once, from the first until it comes back to the first. Without a trigger (`None::<u32>` in Rust, no `trigger:` in `.vk`), they loop as long as the view is shown.
- In `.vk`, the closure receives the view (`content`) and the phase, and a single animation (`animation: .snappy`) serves every phase. By default, it is `.smooth`.
- In C, `veka_phase_animator` gives the index of the phase to the function that draws.

## While loading

- `.redacted(RedactionReasons::PLACEHOLDER)` (`.redacted(reason: .placeholder)`) replaces texts with rounded bars, one per line, and images and symbols with gray shapes, at the size of the real content. The views stay clickable.
- `.unredacted()` shows a view as it is inside.
- With `RedactionReasons::PRIVACY` (`.privacy`), only the views marked `.privacy_sensitive()` (`.privacySensitive()`) are hidden: a code, a balance.
- The color of the placeholders is that of the text, much dimmed. So it follows light or dark mode.

## Share

- `ShareLink(item)` shows a "Share" button with the `square.and.arrow.up` symbol. A click opens the system's share next to the button: `NSSharingServicePicker` on macOS, Windows sharing on Windows.
- An address (`https://…`) is shared as a link, `file:///…` (or a `PathBuf` in Rust) as a file, the rest as text. `ShareLinkItems(vec![…])` (`ShareLink(items: […])`) shares several items.
- `.subject("…")` gives a title to mails and messages, `.message("…")` a text that goes with it. `.title("Share")` changes the label, `.label(view)` replaces it with a view.
- A host (Unreal, Unity) that shares by itself plugs in its function with `veka_ui::set_share`.

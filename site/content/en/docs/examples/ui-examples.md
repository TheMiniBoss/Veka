---
title: Choose an interface example
summary: Run the counter, a form, a materials demo or a canvas.
order: 10
---
Start with the same form in Rust and then in `.vk`. Type a name, move to the next field with Tab and confirm with Enter. The examples open native windows on Windows and macOS.

```sh
cargo run --example sign_up_form
cargo run --example vk -- sign_up_form
```

On Linux, try the [windowless counter](@/docs/reference/rust-api.md) to see the effect of three clicks.

## Pick an interaction to study

| To… | Example |
|---|---|
| Follow a state and change it on click | `counter`, in Rust and .vk |
| Compare the controls of a form | `controls`, in Rust and .vk |
| Search and select in a long list | `contacts`, in Rust and .vk |
| Compare springs, transitions and timelines | `anima`, in Rust and .vk |
| Blur or bend what is behind a view | `backdrop`, in Rust and .vk |
| Look at blend modes | `blend_modes`, in Rust and .vk |
| Resize an image or draw a curve | `images` and `canvas`, in .vk |
| Work with panels and menus | `panels` and `menus`, in .vk |

The Rust sources are in [`crates/veka/examples/`](https://github.com/TheMiniBoss/Veka/tree/main/crates/veka/examples). The `vk.rs` program picks the starting view and the window size for each file of the [`vk/`](https://github.com/TheMiniBoss/Veka/tree/main/crates/veka/examples/vk) folder. With a `.vk` example open, save a change to see the view update.

To call Veka from another program, [try the integration examples](@/docs/examples/integration-examples.md).

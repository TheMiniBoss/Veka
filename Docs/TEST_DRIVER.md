# Testing an app by commands

`cargo xtask drive` opens a development build of a Veka app and tests it: clicks, keys, drags, sizes, light and
dark, pictures. The commands go to the app itself, which acts on its own windows. So it needs neither
Accessibility nor Screen Recording on macOS, nor anyone in front of the computer, and it cannot see nor touch
another app.

```sh
cargo xtask drive start hub                 # or: editor, example backdrop, vk path/to/file.vk
cargo xtask drive tree                      # the views, with their names, states and places
cargo xtask drive click "New project…"
cargo xtask drive click MyApp               # the field that shows this text
cargo xtask drive key cmd+a
cargo xtask drive type "Weather"
cargo xtask drive resize 1300x800
cargo xtask drive appearance dark reduce-motion
cargo xtask drive shot target/hub-dark.png
cargo xtask drive stop
```

`cargo xtask drive help` lists every command. A command that fails says why and ends with an error, so a
script stops there.

- **Names.** A view is named by its identifier (`.accessibilityIdentifier`), its label or its text, whole or in
  part. When several have the name, the command lists them: add `#1`, `#2`… (not needed when only
  one of them can be clicked). A place works too: `120,45`.
  A view without a name in `tree` has none for a screen reader either: give it one.
- **Language.** English, whatever the language of the computer, so that names stay the same:
  `start hub --locale fr-FR` for another one.
- **Sizes.** `resize` answers the size the window got: the screen may limit it.
- **Places.** As its settings, an app finds its windows where the last run left them: `resize` first when a size matters.
- **Data.** The app gets settings, projects and a library of its own, in `target/drive/<session>/home`, kept
  from one start to the next. `--real-data` uses those of the person: only when the test is about them.
- **Panels.** Open, Save and Choose a folder never show: `panel FILE` gives the next answer, before the click.
  Without one, the panel is cancelled. `panel` alone says what was asked.
- **Held controls.** `press "Save"`, `shot held.png --now`, `release "Save"`.
- **Several apps.** `--session NAME` before the command.
- **Launch.** The hub plays its opening first, and the editor its loading screen: `settle` after `start`.
- **Linux.** Same commands, with windows drawn in memory (a software GPU is enough). The hub, the examples and
  `.vk` files open. The editor opens too, without the keys of its suggestion list (Tab, Return).

## What it cannot test

The events enter Veka just after the part that listens to the system. What is before, or drawn by the system,
still needs a person or control of the screen:

- the menu bar of macOS as it looks and opens (`menu` runs its lines), the menu bar icon, the Dock;
- the title bar, its three buttons, moving the window or resizing it by its edge, full screen as it looks,
  Snap Layouts;
- the real trackpad and mouse (inertia, pressure, natural direction), the keyboard layout, dead keys, input methods;
- the panels of the system (Open, Save, print, share), notifications, permission requests;
- a drag that leaves for another app, or comes from one (`drop` only gives the files);
- the material of the system behind a window, and the window among the others: pictures hold what Veka draws;
- VoiceOver itself (`tree` is what Veka gives it);
- the installed app: signature, installer, updates. The driver is only in development builds.

While a test runs, a mouse moved over the window also reaches it.

## How it works

`crates/veka-app/src/drive` is compiled with `debug_assertions` only, and does nothing without the variable
`VEKA_DRIVE`, the folder where the commands arrive. `xtask` makes that folder readable by its user alone. For a
test at the speed of a release: `CARGO_PROFILE_DEV_OPT_LEVEL=3 cargo xtask drive start editor`.

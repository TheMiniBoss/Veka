# Settings

### VG-SETTINGS-01 (should) Place a setting where its effect is easiest to understand.

| Scope | Location | Example |
| --- | --- | --- |
| Entire app | Settings window or page | Default export folder |
| Current project | Project settings | Output format for this project |
| Selected object | Inspector | Width of the selected image |
| One operation | Options in the task | File name for this export |

Declare the Settings window with `App::settings` in Rust, `veka_app_settings` in C, or `window Settings { … }` in .vk. Veka adds the Settings… command in the expected place on each platform, with Command or Ctrl and comma, and opens or brings forward one window. Fill it with a `Form`, or a `TabView` of forms for several categories.

Use stable category names such as General, Appearance and Shortcuts. Keep the same category order in the sidebar and search results. Distinguish a project override from the inherited app value. “Use app default (PDF)” makes the source visible.

### VG-SETTINGS-02 (must) Make it clear when a change takes effect.

Use a toggle for an immediate preference and a picker for mutually exclusive values. Show a live preview when it helps people judge the change. Label settings that require a restart before the person changes them.

For a batch of changes that must be committed together, keep a draft and offer Cancel and Save changes. For immediately applied preferences, use Done or Close. A button labeled Cancel promises that the changes can still be abandoned.

### VG-SETTINGS-03 (should) Make defaults recoverable at a predictable scope.

Offer “Reset appearance” within Appearance. Show which preferences will change and leave shortcuts untouched. If a reset removes custom work, use the [destructive action pattern](presentations.md).

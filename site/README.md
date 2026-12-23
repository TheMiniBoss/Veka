# Veka website

Static site published at <https://theminiboss.github.io/Veka/>, built by `cargo xtask site`.

```text
site/
├─ content/<lang>/   Markdown pages (fr; en has the guides only). `_index.md` is the page of a folder.
├─ templates/        HTML templates (`{{name}}`, `{{t:ui.key}}` UI string, `{{m:key}}` front matter)
├─ i18n/<lang>.txt   UI strings, `key = value`. Same keys in every language.
└─ assets/           copied as is: css/, js/, img/
```

- Preview: `cargo xtask site --serve` then <http://localhost:8000/fr/index.html>.
- To include the live Abstract Waves controls, install `cargo install --locked wasm-bindgen-cli --version 0.2.130`,
  then run `cargo xtask site --web-controls --serve`. The site workflow includes this option. On a browser
  with WebGPU in a secure context, Veka draws the action buttons, theme switch, segmented pickers,
  code tabs, search field and sheet, and the mobile navigation popover on canvases.
  Their HTML elements still provide keyboard navigation, accessible labels and links, and work with the
  site styles in browsers without WebGPU.
- A page starts with front matter: `title` and `summary` (required), `order`, `layout`
  (`home`, `section`, `hub`, `doc`, `page`, `downloads`), `group`, `status` (`available`, `usable`, `planned`).
- The build writes `changelog.json` from `Docs/CHANGELOG.md`: the Downloads page shows the changes of each release
  below its download actions, collapsed, with a segmented picker per kind of change.
- The build also writes `llms.txt`, `llms-full.txt` and `guidelines/*.md` from `Docs/guidelines/`, for AIs without
  the MCP server.
- `guidelines: color, writing` in the front matter of a Design page appends the rules of those pages of
  `Docs/guidelines/`, in the page's language from `i18n/<lang>-rules.txt` (the build checks it covers every rule);
  `<!-- rules: all -->` is replaced by the index of every rule.
- Link to another page with `[text](@/docs/start/install.md)`: a broken link fails the build.
- Code blocks: ` ```rust ` highlights; add `tab` to several adjacent blocks to get tabs (` ```rust tab `).
- Callouts: `> [!NOTE]`, `> [!TIP]`, `> [!IMPORTANT]`, `> [!WARNING]`, `> [!CAUTION]`.
- A new language: add `content/<lang>/` and `i18n/<lang>.txt`. It is published once it has its home page,
  `content/<lang>/_index.md`. A page that is not translated is not published in that language (the language
  switcher then goes to its home page).
- `content/en/docs/` is built into Veka Documentation, the window of the editor (`crates/veka-docs`): each
  folder is a section of its sidebar. It is not on the website yet, so its `@/design/…` and `@/downloads/…`
  links open the French pages. A change to a French guide comes with the same change to its English one.

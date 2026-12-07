# Versioning

Veka's version is `major.minor.fix` in `[workspace.package]` of `Cargo.toml`, plus a build number
`YYMMDD.N` given by the Releases workflow (the date in Paris time, then the Nth Release of that day).
All crates share the workspace version.

## Which number to raise

| Change | What happens |
| --- | --- |
| A big feature or a step (new material, host mode, plugins…) | **Minor**: `cargo xtask bump minor` (0.2.0 → 0.3.0). Done in the PR that completes it. |
| Bug fixes | **Fix**: `cargo xtask bump patch` (0.3.0 → 0.3.1). |
| Anything else (docs, CI, tests, refactors, small additions) | **Nothing.** Only the build number moves, at every merge into `main`. |
| 1.0 | **Major**: only when TheMiniBoss decides. |

`cargo xtask bump …` edits `Cargo.toml` and `Cargo.lock`. The same PR adds the version to its CHANGELOG
entry title: `## 0.3.0: Library tab in the editor`. The `Version` check refuses a PR that lowers the version
or raises it without that CHANGELOG title.

## Two kinds of Releases

- **Test builds (beta)**: every merge into `main` publishes a pre-release `v0.3.0-261208.2`, titled
  "Veka v0.3 (261208.2)". The build number is shown (editor, `veka --version`, installer name, file names).
  The 10 most recent are kept.
- **Stable (public)**: a human pushes the tag `v0.3.0` (it must equal the version in `Cargo.toml`). It
  publishes a full Release titled "Veka v0.3". The build number is **hidden**: not in the title, the file
  names, the installer, or the editor (it only stays in the technical file properties, for support).
  Usually done at the end of a step, from a merge that raised the minor or fix number.

## Updates in the editor

- A stable editor only offers newer **stable** Releases.
- A test build offers every newer Release (test builds and stable). Versions compare on
  `major.minor.fix`, then on the build.
- A local build (no build number) never updates.

## For Claude threads

Before opening a PR, decide the row of the table it falls in. Bump only for a big feature/step (minor) or a
fix (patch), name the CHANGELOG entry with the version, and never edit the build number (the workflow does).
Never push a `v*` tag without TheMiniBoss's go-ahead.

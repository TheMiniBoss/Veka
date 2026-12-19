# Versioning

Veka's version is `major.minor.fix` in `[workspace.package]` of `Cargo.toml`, plus a build number
`YYMMDD.N` given by the Releases workflow (the date in Paris time, then the Nth Release of that day).
All crates share the workspace version.

## Which number to raise

| Change | What happens |
| --- | --- |
| A big feature or a step (new material, host mode, plugins…) | **Minor**: `cargo xtask bump minor` (0.2.0 → 0.3.0). Done in the PR that completes it. |
| Bug fixes | **Fix**: `cargo xtask bump patch` (0.3.0 → 0.3.1). |
| Anything else (docs, CI, tests, refactors, small additions) | **Nothing.** No Release is published for the merge. |
| Website or docs only (`site/`, `Docs/`, `README.md`) | **Never.** The `Version` check refuses a raise in such a PR. |
| 1.0 | **Major**: only when TheMiniBoss decides. |

`cargo xtask bump …` edits `Cargo.toml` and `Cargo.lock`. The same PR adds the version to its CHANGELOG
entry title: `## 0.3.0: Library tab in the editor`. The `Version` check refuses a PR that lowers the version
or raises it without that CHANGELOG title.

## CHANGELOG entries

Each entry sorts its points under `### Added`, `### Changed` (fixes included), `### Removed` and
`### Known issues`, in that order, and leaves out a heading with no point. The Downloads page of the website
shows these categories under each release (`changelog.json`, built by `cargo xtask site`). An entry without a
version (docs, website, CI) is released with the next versioned entry written above it.

```markdown
## 0.3.1: The editor opens on older graphics
### Changed
- …
### Known issues
- …
```

## Two kinds of Releases

- **Test builds (beta)**: a merge into `main` that **raises the version** (at least a fix) publishes a
  pre-release `v0.3.1-261208.2`, titled "Veka v0.3.1 (261208.2)". A merge that leaves the version unchanged
  publishes nothing (and builds no installers). The build number is shown (editor, `veka --version`,
  installer name, file names), and the Nth Release of the day counts only real Releases. The 10 most recent
  are kept. A manual run of the workflow on `main` always publishes.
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

A Release only goes out when the version rises, so a PR whose change should reach TheMiniBoss's editor
needs at least a fix bump. Before opening a PR, decide the row of the table it falls in. Bump only for a big feature/step (minor) or a
fix (patch), name the CHANGELOG entry with the version, and never edit the build number (the workflow does).
Never push a `v*` tag without TheMiniBoss's go-ahead.

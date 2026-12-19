# Veka

- Code, commits, branches, PR titles/descriptions and Releases are in English.
- **Versions**: follow `Docs/VERSIONING.md` in every PR (minor for a big feature or step, fix for fixes,
  nothing otherwise, and a merge without a bump publishes no Release; `cargo xtask bump minor|patch`; CHANGELOG entry titled `## X.Y.Z: …`, its points under `### Added`, `### Changed`, `### Removed`, `### Known issues`). Never push a
  `v*` tag (stable Release) without TheMiniBoss's go-ahead.
- **Branches**: a clear English name `type/subject` (`feature/canvas`, `fix/popover-position`,
  `chore/ci-cache`, `docs/…`), never a generic name like `claude/project-thread-…`.
- Add every change to `Docs/CHANGELOG.md` (newest first).

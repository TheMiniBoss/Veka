# Releases and automatic updates

## Version format

- `major.minor.fix`: set by hand in `Cargo.toml` (`[workspace.package]`).
- Build `YYMMDD.N`: the date in Paris time, then the Release's number on that day. Computed by the
  `package.yml` workflow and passed to the build in `VEKA_BUILD`.
- Display: `v1.0.2 (260801.2)`, `v2.3 (261214.1)` (a trailing `.0` is dropped), `v0.1 (dev)` for a local build
  (`veka::version::display()`). Git tag: `v2.3.0-261214.1`.
- Updates compare the version, then the build.

## Releases

- Every merge into `main` publishes a GitHub pre-release "Veka v0.1 (261207.1)" with `VekaSetup-….exe`,
  `Veka-….dmg` and `SHA256SUMS.txt`. The 10 most recent pre-releases are kept.
- A `v*` tag pushed by hand publishes a full Release on that tag.
- One channel for now (all pre-releases).

## Updates in Veka Editor

- At launch, and with the "Check for Updates" button, a thread reads
  `GET /repos/TheMiniBoss/Veka/releases` and keeps the newest Release that has an installer for the platform.
  A local build (no build number) never checks.
- A banner offers "Update" ("Save and Update" when the open file is modified). One click downloads the
  installer, checks its SHA-256 sum, then:
  - Windows: runs `VekaSetup-….exe /SILENT /relaunch=yes`, with `/CURRENTUSER` or `/ALLUSERS` depending on
    where Veka is installed; Inno Setup reopens the editor at the end.
  - macOS: mounts the `.dmg`, copies `VekaEditor.app` next to the current app, quits, and a script swaps the
    two and reopens the app. A file downloaded by the editor carries no quarantine flag.
- Network access uses `curl` (shipped with Windows 10+ and macOS): system certificates and proxy, no TLS
  library in the editor.
- `.vk` functions provided by the editor: `appVersion()`, `updateStatus()` (`{ state, version, message }`,
  states `none`, `dev`, `checking`, `upToDate`, `available`, `downloading`, `error`), `checkForUpdates()`,
  `installUpdate()`. Other hosts answer "nothing to update".
- `veka-app`: `App::host_system(…)` (the host's own system functions, tried first) and `App::refresher()`
  (re-evaluate the `.vk` views from any thread).

## Later

- Sign Releases (ed25519 key in a GitHub secret, public key in the editor), together with Windows code signing
  and Apple notarization.
- A "Receive test versions" setting once there are stable Releases.

# Releases and automatic updates

## Version format

- `major.minor.fix`: set by hand in `Cargo.toml` (`[workspace.package]`).
- Build `YYMMDD.N`: the date in Paris time, then the Release's number on that day. Computed by the
  `package.yml` workflow and passed to the build in `VEKA_BUILD`.
- Display: `v1.0.2 (260801.2)`, `v2.3 (261214.1)` (a trailing `.0` is dropped), `v0.1 (dev)` for a local build
  (`veka::version::display()`). Git tag: `v2.3.0-261214.1`.
- Updates compare the version, then the build.

## Releases

- A merge into `main` that raises the version publishes a GitHub pre-release "Veka v0.1 (261207.1)" with
  `VekaSetup-….exe` and `Veka-….dmg` (Veka, the hub), the editor archives Veka installs
  (`VekaEditor-….zip`) and `SHA256SUMS.txt`. Releases are never deleted.
- A `v*` tag pushed by hand publishes a full Release on that tag.
- One channel for now (all pre-releases).

## Updates

Veka, the hub, updates itself and the editors it installs: see [`VEKA_HUB.md`](VEKA_HUB.md).

An editor that Veka did not install (an older installation, before Veka) still updates itself: at launch and
with "Check for Updates", it looks for a newer installer, downloads it, checks its SHA-256 sum and runs it.
The new installer installs Veka, which takes over.

- Network access uses `curl` (shipped with Windows 10+ and macOS): system certificates and proxy, no TLS
  library in the editor.
- `.vk` functions provided by the editor: `appVersion()`, `updateStatus()` (`{ state, version, message }`,
  states `none`, `dev`, `checking`, `upToDate`, `available`, `downloading`, `error`, `managed`),
  `checkForUpdates()`, `installUpdate()`. Other hosts answer "nothing to update".
- `veka-app`: `App::host_system(…)` (the host's own system functions, tried first) and `App::refresher()`
  (re-evaluate the `.vk` views from any thread).

## Later

- Sign Releases (ed25519 key in a GitHub secret, public key in the editor), next to Windows code signing
  and Apple notarization ([`SIGNING.md`](SIGNING.md)).
- A "Receive test versions" setting once there are stable Releases.

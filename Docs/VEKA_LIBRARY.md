# The Veka Library

The Library is where people find add-ons and plugins: the **Library** page of Veka, and the Library of the
[website](https://theminiboss.github.io/Veka/). It is free and open to all. Every package is reviewed before
it is listed.

The list is the `registry/` folder of this repository. The website builds `library.json` from it, and Veka
reads that file.

## Publish a package

1. Write an add-on (`Docs/ADDONS.md`) or a plugin (`Docs/PLUGINS.md`). Its id is `author/name`, in lowercase
   letters, digits, `-` and `_`. `veka/` is kept for the official packages.
2. Zip it, with `addon.vk` or `plugin.vk` at the root of the archive (or in its only folder). Name the file
   `<name>-<version>.vkaddon` or `.vkplugin`.
3. Attach that file to a GitHub Release of your own repository.
4. Get its sum: `sha256sum <file>`, or `(Get-FileHash <file>).Hash.ToLower()` in PowerShell.
5. Open a pull request here that adds `registry/<author>/<name>.vk`:

```
{
    kind: "addon",                  // "addon" or "plugin"
    name: "Clock",
    description: "A clock that follows the theme.",
    author: "Ada",
    license: "MIT",
    versions: [
        {
            version: "1.0.0",       // the version of the manifest
            url: "https://github.com/ada/clock/releases/download/v1.0.0/clock-1.0.0.vkaddon",
            sha256: "…",            // 64 hexadecimal digits, lowercase
            veka: "^0.103",         // the Veka versions it works with (optional)
        },
    ],
}
```

6. Check it with `cargo xtask registry`. It downloads each file and compares its sum, id, kind and version
   with the entry. The pull request runs the same check.

Once the pull request is merged, the website publishes the package a few minutes later.

## Update or remove a package

To publish a new version, add it to `versions`. Keep the earlier ones: a listed file never changes, because
its sum would no longer match. To remove a package, delete its entry. Copies already installed stay.

## Official packages

`registry/veka/<name>/` is the folder of an official add-on. The website zips and serves it, so there is no
Release or sum to write. They are add-ons only: the official plugins, Dock and Lyoka, ship with Veka
(`Docs/PLUGINS.md`). The Library lists them too, marked **Comes with Veka**, with nothing to install: the website
adds them to `library.json` with `"bundled": true`, from `plugins/`.

## Install

Veka downloads the archive, checks it against the entry and unpacks it into the user's library
(`Docs/ADDONS.md` says where). Installing runs nothing:

- An add-on is used once a project activates it, in Veka Editor under **Add-ons and plugins**, which asks for the
  permissions the add-on declares.
- A plugin runs native code with all the rights of the person, so Veka asks before installing one.

A file whose sum, id, kind or version differs from its entry is refused, and nothing is installed.

**Update** adds the new version next to the earlier ones: a project keeps the one its `veka.lock` names
(`Docs/ADDONS.md`). **Remove** deletes every version.

## Links

`veka://library/<author>/<name>` opens the package in Veka, and `veka://library` opens the Library. A link
installs nothing: the person chooses **Install** in Veka. The Windows setup and `Veka.app` register the
`veka` scheme.

## Lyoka releases

Lyoka ships with Veka, as `veka/lyoka` (`Docs/PLUGINS.md`), so the Library offers no download for it.
`plugins/lyoka/release.json` names the release in the packages: its version, address and sha256.

The **Propose Lyoka releases** workflow in Veka checks public Lyoka releases
hourly, at minute 23 UTC. You can also run it from Actions on main. It uses
Veka's own GitHub token. In Settings → Actions → General, allow GitHub Actions
to create pull requests. No cross-repository secret is needed.

Publish a stable release tagged `vX.Y.Z` with both
`Lyoka-X.Y.Z-windows-macos.vkplugin` and its matching `.sha256` file.
The workflow proposes the newest complete release, if it is newer than the one
Veka ships, and runs `cargo xtask registry` before opening a PR. If an asset is
missing it checks again on the next run. A failed check blocks the proposal.

Before merging, review the archive's origin and compatibility, raise the version
of Veka and add its CHANGELOG entry (`Docs/VERSIONING.md`): without them, the merge
publishes no Release. Closing a proposal without merging skips that version on
future runs. If PR creation fails after pushing the branch, fix the permission and
rerun the workflow.

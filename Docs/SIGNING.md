# Signing what a Release holds

The code is ready on both systems. It does nothing until the certificates exist: without them a Release goes out as
before, unsigned on Windows and with an ad hoc signature on macOS.

## macOS: no warning

Needs the [Apple Developer Program](https://developer.apple.com/support/enrollment/) ($99 a year). An individual
enrolls with their legal name, which the signature shows.

Then, in the repository's settings (Secrets and variables > Actions > Secrets):

| Secret | What it holds |
| --- | --- |
| `MACOS_CERTIFICATE` | the **Developer ID Application** certificate and its private key, a `.p12` in Base64 |
| `MACOS_CERTIFICATE_PASSWORD` | the password of the `.p12` |
| `MACOS_NOTARY_KEY` | the text of an App Store Connect API key (`.p8`) |
| `MACOS_NOTARY_KEY_ID`, `MACOS_NOTARY_ISSUER` | its key ID and its issuer ID |

`cargo xtask package` then signs each program with the hardened runtime, sends the editor, the command, the SDK and the
disk image to Apple's notary service, and attaches the answer to the editor and to the disk image. A refusal stops the
build. `installer/macos/entitlements.plist` lets the editor load the plugins of the Library, which other people sign.

## Windows: a name, then a reputation

A signature replaces "Unknown publisher" with a name. It does not remove the SmartScreen warning at once:
[Microsoft](https://learn.microsoft.com/windows/apps/package-and-deploy/smartscreen-reputation) ties it to the
reputation of the certificate, which grows with the installs and carries over to the next versions. An EV certificate
no longer changes this.

`VEKA_SIGNTOOL_ARGS` says which certificate `signtool` uses, without the file nor `/fd`:

```text
/sha1 <thumbprint> /tr http://time.certum.pl /td sha256
```

It works with any certificate Windows sees: a card, a key, or the cloud of a certificate authority. For Releases, put it
in the repository variable `WINDOWS_SIGNTOOL_ARGS`, and add to `package.yml` the step that signs in to the
certificate's provider, which differs for each one.

Signed: every program and library of the archives, `Veka.exe`, the setup and its uninstaller. `VekaPlayer.exe` is not: an
exported app is a copy of it, with its own icon and its own author.

A pull request signs with a throwaway certificate, so that this path is always tested.

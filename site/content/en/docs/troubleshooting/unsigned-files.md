---
title: Handle a signature warning
summary: Identify the system's warning before allowing Veka to open.
order: 20
---
Compare the name of the downloaded file with that of the version chosen in [Downloads](@/downloads/_index.md). Veka's distributions are currently published without a recognized publisher signature or notarization. The system may ask for a confirmation.

## Windows shows "Windows protected your PC"

If you downloaded the installer from the official Releases, open **More info**, then choose **Run anyway** if Windows offers that option. On a managed computer, the local policy may prevent this.

## macOS cannot verify the developer

Drag `VekaEditor.app` to Applications before opening it. On versions that offer it, choose **Open** in the Finder's context menu. If macOS points to **Privacy & Security**, look for **Open Anyway** after the first attempt. The permission applies to this application.

A message saying the application is damaged may ask you to download the file again. If the system reports malware, stop the installation.

When the application opens but the file or the view fails, [read Veka's diagnostic](@/docs/troubleshooting/common-errors.md).

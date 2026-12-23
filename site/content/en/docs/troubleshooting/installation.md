---
title: Find the command and the SDK
summary: Check the installation of Veka and give CMake the path of the C SDK.
order: 10
---
Open a new terminal after the installation, then check that the command answers.

```sh
veka --version
```

## The command is not found

**On Windows**, the installer adds the `bin` folder of the newest editor to `PATH` if you ticked that option. The command comes with the editor, which Veka installs at its first launch. In PowerShell, use `Get-Command veka` to see where it is loaded from. For a per-user installation without that option, try the full path:

```powershell
& "$env:LOCALAPPDATA\Veka\Editors\current\bin\veka.exe" --version
```

**On macOS**, the program ships inside the editor that Veka installs:

```sh
"$HOME/Library/Application Support/Veka/Editors/current/VekaEditor.app/Contents/Resources/bin/veka" --version
```

## CMake does not find Veka

Check that the SDK holds `include/veka.h` and `cmake/VekaConfig.cmake`. On Windows, the installer sets `VEKA_SDK` to that SDK. On macOS, the SDK is under `Contents/Resources/sdk` in `VekaEditor.app`. Pass that folder to CMake if your project does not find it.

```powershell
cmake -S . -B build "-DCMAKE_PREFIX_PATH=$env:VEKA_SDK"
```

```sh
cmake -S . -B build -DCMAKE_PREFIX_PATH="$HOME/Library/Application Support/Veka/Editors/current/VekaEditor.app/Contents/Resources/sdk"
```

These commands assume the current folder holds your program's `CMakeLists.txt`. If CMake finds Veka but the program fails at launch, compare your linking with the [C setup of the SDK](@/docs/reference/c-api.md).

If the system blocks the opening, [identify the signature warning](@/docs/troubleshooting/unsigned-files.md).

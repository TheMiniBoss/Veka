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

The command comes with Veka Editor, or on its own: install one of the two on the **Installs** page of Veka.

**On Windows**, the installer adds `%LOCALAPPDATA%\Veka\bin` to `PATH` if you ticked that option; Veka points that folder to the newest command installed. In PowerShell, use `Get-Command veka` to see where it is loaded from. For an installation without that option, try the full path:

```powershell
& "$env:LOCALAPPDATA\Veka\bin\veka.exe" --version
```

**On macOS**, try the full path:

```sh
"$HOME/Library/Application Support/Veka/bin/veka" --version
```

## CMake does not find Veka

Install the **C and C++ SDK** on the **Installs** page of Veka, and check that it holds `include/veka.h` and `cmake/VekaConfig.cmake`. On Windows, the installer sets `VEKA_SDK` to it. On macOS, it is in `~/Library/Application Support/Veka/SDK/current`. Pass that folder to CMake if your project does not find it.

```powershell
cmake -S . -B build "-DCMAKE_PREFIX_PATH=$env:VEKA_SDK"
```

```sh
cmake -S . -B build -DCMAKE_PREFIX_PATH="$HOME/Library/Application Support/Veka/SDK/current"
```

These commands assume the current folder holds your program's `CMakeLists.txt`. If CMake finds Veka but the program fails at launch, compare your linking with the [C setup of the SDK](@/docs/reference/c-api.md).

If the system blocks the opening, [identify the signature warning](@/docs/troubleshooting/unsigned-files.md).

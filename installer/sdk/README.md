# Veka's C and C++ SDK

- `include/veka.h`: the C interface (C, C++, C# through P/Invoke, Unreal, Unity); `include/veka_plugin.h`: the
  interface of a plugin.
- `lib/`: the dynamic library (`veka.dll` and `veka.dll.lib`, or `libveka.dylib`) and the static one
  (`veka.lib`, `libveka.a`).
- `cmake/VekaConfig.cmake`: `find_package(Veka)`, then `Veka::veka`.
- `examples/compteur`: a whole example.

Installed by Veka, this folder is `%LOCALAPPDATA%\Veka\SDK\current` (the installer sets `VEKA_SDK` to it) or
`~/Library/Application Support/Veka/SDK/current`. Downloaded by hand, give it to CMake:
`cmake -S examples/compteur -B build -DCMAKE_PREFIX_PATH=<this folder>`.

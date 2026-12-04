# SDK Veka

- `include/veka.h` : l'API C (C, C++, C# par P/Invoke, Unreal, Unity).
- `lib/` : la bibliothèque dynamique (`veka.dll` + `veka.dll.lib`, ou `libveka.dylib`) et statique (`veka.lib`,
  `libveka.a`).
- `cmake/VekaConfig.cmake` : `find_package(Veka)` puis `Veka::veka`.
- `examples/compteur` : un exemple complet.

Windows : l'installateur définit `VEKA_SDK` vers ce dossier. macOS : il est dans
`VekaEditor.app/Contents/Resources/sdk`.

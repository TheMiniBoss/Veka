---
title: C et C++
summary: Une interface C complète (`veka.h`), utilisable telle quelle en C++.
order: 40
group: hosts
status: available
---
La bibliothèque `veka-ffi` fournit `veka.dll` (Windows) ou `libveka.dylib` (macOS) et l'en-tête `veka.h`. Elle donne accès à presque tout : vues, animations, matériaux, `.vk`. Le C++ utilise la même interface.

```c
#include "veka.h"
/* Voir examples/c/compteur.c dans le dépôt. */
```

Les exemples C se construisent avec CMake 3.20 ou plus (voir [Installer Veka](@/docs/start/install.md)).

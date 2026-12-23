---
title: Retrouver la commande et le SDK
summary: Vérifiez l'installation de Veka et donnez à CMake le chemin du SDK C.
order: 10
---
Ouvrez un nouveau terminal après l'installation, puis vérifiez que la commande répond.

```sh
veka --version
```

## La commande est introuvable

La commande arrive avec Veka Editor, ou seule : installez l'un des deux dans la page **Installations** de Veka.

**Sous Windows**, l'installateur ajoute `%LOCALAPPDATA%\Veka\bin` au `PATH` si vous avez coché cette option ; Veka fait pointer ce dossier vers la commande installée la plus récente. Dans PowerShell, utilisez `Get-Command veka` pour voir d'où elle est chargée. Pour une installation sans cette option, essayez le chemin complet :

```powershell
& "$env:LOCALAPPDATA\Veka\bin\veka.exe" --version
```

**Sous macOS**, essayez le chemin complet :

```sh
"$HOME/Library/Application Support/Veka/bin/veka" --version
```

## CMake ne trouve pas Veka

Installez le **SDK C et C++** dans la page **Installations** de Veka, et vérifiez qu'il contient `include/veka.h` et `cmake/VekaConfig.cmake`. Sous Windows, l'installateur définit `VEKA_SDK` vers lui. Sous macOS, il est dans `~/Library/Application Support/Veka/SDK/current`. Passez ce dossier à CMake si votre projet ne le trouve pas.

```powershell
cmake -S . -B build "-DCMAKE_PREFIX_PATH=$env:VEKA_SDK"
```

```sh
cmake -S . -B build -DCMAKE_PREFIX_PATH="$HOME/Library/Application Support/Veka/SDK/current"
```

Ces commandes supposent que le dossier courant contient le `CMakeLists.txt` de votre programme. Si CMake trouve Veka mais que le programme échoue au lancement, comparez votre lien avec la [configuration C du SDK](@/docs/reference/c-api.md).

Si le système bloque l'ouverture, [identifiez l'avertissement de signature](@/docs/troubleshooting/unsigned-files.md).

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

**Sous Windows**, l'installateur ajoute le dossier `bin` au `PATH` si vous avez coché cette option. Dans PowerShell, utilisez `Get-Command veka` pour voir d'où elle est chargée. Pour une installation par utilisateur sans cette option, essayez le chemin complet :

```powershell
& "$env:LOCALAPPDATA\Programs\Veka\bin\veka.exe" --version
```

Pour une installation dans un autre dossier, adaptez le chemin au dossier choisi.

**Sous macOS**, le programme est fourni dans l'application. Si vous avez glissé l'application dans Applications, essayez :

```sh
"/Applications/VekaEditor.app/Contents/Resources/bin/veka" --version
```

## CMake ne trouve pas Veka

Vérifiez que le SDK contient `include/veka.h` et `cmake/VekaConfig.cmake`. Sous Windows, l'installateur définit `VEKA_SDK` vers ce SDK. Sous macOS, le SDK se trouve sous `Contents/Resources/sdk` dans l'application. Passez ce dossier à CMake si votre projet ne le trouve pas.

```powershell
cmake -S . -B build "-DCMAKE_PREFIX_PATH=$env:VEKA_SDK"
```

```sh
cmake -S . -B build -DCMAKE_PREFIX_PATH="/Applications/VekaEditor.app/Contents/Resources/sdk"
```

Ces commandes supposent que le dossier courant contient le `CMakeLists.txt` de votre programme. Si CMake trouve Veka mais que le programme échoue au lancement, comparez votre lien avec la [configuration C du SDK](@/docs/reference/c-api.md).

Si le système bloque l'ouverture, [identifiez l'avertissement de signature](@/docs/troubleshooting/unsigned-files.md).

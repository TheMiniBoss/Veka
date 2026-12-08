---
title: Windows
summary: Fenêtres Win32, rendu DirectX 12, installateur et éditeur.
order: 10
group: systems
status: available
---
Sur Windows, Veka ouvre des fenêtres natives (Win32) et dessine avec DirectX 12 grâce à `wgpu`. Les barres de titre personnalisées prennent en charge les Snap Layouts de Windows 11, et les fenêtres transparentes laissent passer les clics là où rien n'est dessiné.

## Installer

Téléchargez l'installateur `VekaSetup-<version>-x64.exe` dans la page [Téléchargements](@/downloads/_index.md). Il installe Veka Editor, la commande `veka` et le SDK C dans `%LOCALAPPDATA%\Programs\Veka`, associe les fichiers `.veka` à l'éditeur et définit la variable `VEKA_SDK`.

> [!NOTE]
> Les fichiers ne sont pas encore signés. Au premier lancement, choisissez « Informations complémentaires », puis « Exécuter quand même ».

## Construire soi-même

Il faut Rust (la version est fixée par le dépôt) et les outils C++ de Visual Studio avec le SDK Windows. La suite est dans [Installer Veka](@/docs/start/install.md).

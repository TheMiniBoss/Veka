---
title: Installer Veka
summary: Avec l'installateur, ou en construisant depuis les sources.
order: 10
---
## Avec l'installateur

Le plus simple, sans Rust : téléchargez l'installateur dans la page [Téléchargements](@/downloads/_index.md).

- **Windows** : `VekaSetup-<version>-x64.exe`. Installe Veka Editor, la commande `veka` et le SDK C.
- **macOS** : `Veka-<version>-macOS.dmg`. Glissez `VekaEditor.app` dans Applications.

La commande `veka` s'utilise ainsi :

```sh
veka app.vk                 # ouvre un .vk dans une fenêtre
veka editor MonApp.veka     # ouvre Veka Editor
veka mcp                    # serveur MCP pour les agents
veka --version
```

> [!NOTE]
> Les fichiers ne sont pas encore signés : au premier lancement, Windows demande « Exécuter quand même » et macOS un clic droit puis « Ouvrir ».

## Depuis les sources

Il faut :

- Rust, via `rustup` : le fichier `rust-toolchain.toml` du dépôt fixe la version ;
- Windows : les outils C++ de Visual Studio avec le SDK Windows ; macOS : les Xcode Command Line Tools ;
- pour l'exemple C : CMake 3.20 ou plus.

```sh
git clone https://github.com/TheMiniBoss/Veka.git
cd Veka
cargo run --example compteur
```

Une fenêtre s'ouvre : suite dans [Votre première fenêtre](@/docs/start/first-window.md).

---
title: Installer Veka
summary: Avec l'installateur, ou en construisant depuis les sources.
order: 10
---
## Avec l'installateur

Le plus simple, sans Rust : téléchargez l'installateur dans la page [Téléchargements](@/downloads/_index.md).

- **Windows** : `VekaSetup-<version>-x64.exe`. Installe Veka.
- **macOS** : `Veka-<version>-macOS.dmg`. Glissez `Veka.app` dans Applications.

Au premier lancement, Veka installe Veka Editor, avec la commande `veka` et le SDK C. Il les tient à jour et peut garder plusieurs versions : chaque projet s'ouvre avec la sienne.

La commande `veka` s'utilise ainsi :

```sh
veka app.vk                 # ouvre un .vk dans une fenêtre
veka editor MonApp.veka     # ouvre Veka Editor
veka mcp                    # serveur MCP pour les agents
veka --version
```

> [!NOTE]
> Consultez [les étapes d'ouverture](@/docs/troubleshooting/unsigned-files.md) si le système affiche un avertissement de signature.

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

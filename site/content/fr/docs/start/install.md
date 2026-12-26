---
title: Installer Veka
summary: Avec l'installateur, ou en construisant depuis les sources.
order: 10
---
## Avec l'installateur

Le plus simple, sans Rust : téléchargez l'installateur dans la page [Téléchargements](@/downloads/_index.md).

- **Windows** : `VekaSetup-<version>-x64.exe`. Installe Veka.
- **macOS** : `Veka-<version>-macOS.dmg`. Glissez `Veka.app` dans Applications.

Ensuite, dans la page **Installations** de Veka, installez ce dont vous avez besoin :

| Partie | Pour |
| --- | --- |
| Veka Editor | concevoir et construire des apps. Il est fourni avec la commande `veka` |
| Commande veka | lancer et vérifier des apps `.vk`, sans l'éditeur |
| SDK C et C++ | utiliser Veka depuis C ou C++ (et C#, Unreal, Unity par l'interface C) |

Rien ne se télécharge tout seul. Veka peut garder plusieurs versions de chaque partie : chaque projet s'ouvre avec la version de son éditeur.
Chaque partie est aussi une archive des [versions publiées](https://github.com/TheMiniBoss/Veka/releases), utilisable sans Veka : `VekaCLI-…-cli.zip` et `VekaSDK-…-cpp.zip`.

La commande `veka` s'utilise ainsi :

```sh
veka app.vk                 # ouvre un .vk dans une fenêtre
veka editor MonApp.veka     # ouvre Veka Editor
veka mcp                    # serveur MCP pour les agents
veka --version
```

> [!NOTE]
> Consultez [les étapes d'ouverture](@/docs/troubleshooting/unsigned-files.md) si le système affiche un avertissement de signature.

## Avec Rust

Il n'y a rien à installer à part Rust (et, sur Windows, les outils C++ de Visual Studio avec « C++ ATL »). Dans les réglages de Veka, **Installer…** à côté de Rust ajoute Veka à l'app que vous choisissez. À la main, ajoutez cette ligne à votre `Cargo.toml`, sur le tag d'une version publiée :

```toml
veka = { git = "https://github.com/TheMiniBoss/Veka", tag = "v0.108.0-AAMMJJ.N" }
```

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

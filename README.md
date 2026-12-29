# Veka

Bibliothèque d’interface utilisateur en Rust pour Windows et macOS, utilisable depuis Rust, C, C++, C#, Unreal et Unity.

État : **0.8.0** (version de test), étape 14 terminée : contrôles d'éditeur (tableaux, grilles, champs nombre
déplaçables, menus), thèmes par états, matériau Abstract Waves et son Studio. Le détail de chaque version est dans
[`Docs/CHANGELOG.md`](Docs/CHANGELOG.md), la conception de l'architecture dans [`Docs/VEKA_ETAPE1.md`](Docs/VEKA_ETAPE1.md).
Site et documentation : GitHub Pages du dépôt (`site/`).

## Installer

Sans Rust : téléchargez l’installateur dans les Releases GitHub du dépôt.

- **Windows** : `VekaSetup-<version>-x64.exe`. Installe Veka dans `%LOCALAPPDATA%\Programs\Veka` (ou
  `C:\Program Files\Veka` pour tous) et associe `.veka` à Veka. Désinstallation : Paramètres > Applications.
- **macOS** : `Veka-<version>-macOS.dmg`. Glissez `Veka.app` dans Applications. Désinstallation : la corbeille.

Au premier lancement, Veka propose d’installer l’éditeur, sans l’imposer. Dans les réglages de Veka, on installe ce qu’il faut : Veka Editor (avec la commande `veka`), la
commande `veka` seule, ou le SDK C et C++. Rien ne se télécharge tout seul. Ils vont dans
`%LOCALAPPDATA%\Veka` (macOS : `~/Library/Application Support/Veka`). La commande et le SDK sont aussi des
archives de chaque Release, utilisables sans Veka ([`Docs/VEKA_SDKS.md`](Docs/VEKA_SDKS.md)). En Rust, rien à
installer : `veka = { git = "https://github.com/TheMiniBoss/Veka", tag = "…" }` dans `Cargo.toml`.

La commande `veka` (Windows : dans le `PATH` si l’option est cochée ; macOS :
`~/Library/Application Support/Veka/bin/veka`) :

```text
veka app.vk                    ouvre un .vk dans une fenêtre (aussi : veka run app.vk --size 800x600)
veka editor MonApp.veka        ouvre Veka Editor
veka mcp [--root DOSSIER]      serveur MCP pour Claude et les autres agents
veka --version | help
```

Les fichiers ne sont pas encore signés : au premier lancement, « Informations complémentaires > Exécuter quand
même » (Windows) ou clic droit > Ouvrir (macOS). Construire soi-même : `cargo xtask package` (voir
[`Docs/VEKA_INSTALLER.md`](Docs/VEKA_INSTALLER.md)).

## En Rust

```rust
use veka::prelude::*;

fn compteur() -> impl View {
    let mut clics = State::new(0);

    VStack![spacing: 16;
        Text("Bonjour Veka").font(Font::Title),
        HStack![spacing: 12;
            RoundedRectangle(12).fill(Color::Blue).frame(80, 48),
            Capsule().fill(Color::Orange).frame(96, 48),
            Circle().fill(Color::Green).frame(48, 48),
        ],
        Button(format!("Clics : {clics}"), move || clics += 1),
    ]
    .padding(24)
}

fn main() {
    App::new().window("Compteur", compteur).run().unwrap();
}
```

```sh
cargo run --example compteur              # la fenêtre
cargo run --example compteur_sans_fenetre # sans fenêtre : simule 3 clics
```

## En C

L’en-tête est [`crates/veka-ffi/include/veka.h`](crates/veka-ffi/include/veka.h), l’exemple
[`examples/c/compteur.c`](examples/c/compteur.c). CMake construit la bibliothèque (`cargo build -p veka-ffi`)
puis l’exemple :

```sh
cmake -S examples/c -B build/c
cmake --build build/c
build/c/compteur                 # Windows : build\c\Debug\compteur.exe
```

## En `.vk`

Le langage de Veka, rechargé à chaud : `veka app.vk`. Exemples dans [`crates/veka/examples/vk/`](crates/veka/examples/vk/)
et [`apps/editor/editor.vk`](apps/editor/editor.vk) (Veka Editor est lui-même écrit en `.vk`).

## Avec une IA (ChatGPT, Claude, Cursor…)

Pour que l’app ait l’air d’aujourd’hui et pas d’un formulaire de 2010, donnez à l’IA
[`Docs/guidelines/modern-apps.md`](Docs/guidelines/modern-apps.md) : des écrans complets à copier et les règles qui vont
avec. `veka guide` l’écrit dans l’`AGENTS.md` d’un projet Veka ou d’une app Rust ; les nouveaux projets l’ont déjà.

**For AI assistants:** read [`Docs/guidelines/modern-apps.md`](Docs/guidelines/modern-apps.md) before writing any Veka
screen, start from one of its complete screens, and look at the result in light and dark before you say it is done.

## Ce que contient Veka

- **Colora** (couleurs, thèmes, modes de fusion), **Anima** (animations, timelines), **matériaux** (verre, Abstract Waves) :
  [`Docs/VEKA_MATERIALS.md`](Docs/VEKA_MATERIALS.md).
- **Veka Editor** et les projets `.veka` : [`Docs/VEKA_EDITEUR.md`](Docs/VEKA_EDITEUR.md).
- **Plugins** et **add-ons** : [`Docs/PLUGINS.md`](Docs/PLUGINS.md), [`Docs/ADDONS.md`](Docs/ADDONS.md).
- **Mode hôte** (Veka dans un jeu ou un moteur existant, ex. SFML) : [`Docs/HOST_MODE.md`](Docs/HOST_MODE.md).
- **Serveur MCP** pour les agents : [`crates/veka-mcp`](crates/veka-mcp/README.md).
- Versions et mises à jour : [`Docs/VERSIONING.md`](Docs/VERSIONING.md), [`Docs/VEKA_UPDATES.md`](Docs/VEKA_UPDATES.md),
  [`Docs/VEKA_INSTALLER.md`](Docs/VEKA_INSTALLER.md).

## Prérequis

- Rust : la version est fixée par `rust-toolchain.toml` (rustup l’installe tout seul).
- Windows : outils C++ de Visual Studio (17.11 ou plus récent), avec le composant « C++ ATL ». macOS : Xcode Command Line Tools.
- Pour l’exemple C : CMake 3.20 ou plus.

## Organisation

| Crate | Rôle |
|---|---|
| `veka` | façade : `use veka::prelude::*` |
| `veka-foundation`, `veka-graphics`, `veka-text`, `veka-ui`, `veka-colora`, `veka-anima`, `veka-lang` | le cœur, sans aucun appel au système (compile pour WebAssembly) |
| `veka-render`, `veka-render-wgpu` | rendu GPU (DirectX 12, Metal) |
| `veka-platform`, `veka-platform-windows`, `veka-platform-macos`, `veka-system` | fenêtres natives (Win32, AppKit) et réglages du système |
| `veka-app`, `veka-run` | l'hôte : plateforme → vue → rendu ; lancement des `.vk` |
| `veka-ffi`, `veka-plugin` | l'interface C (`veka.h`) et l'interface des plugins (`veka_plugin.h`) |
| `veka-project`, `veka-editor`, `veka-tooling`, `veka-mcp` | projets `.veka`, Veka Editor, outils, serveur MCP |

Tâches du dépôt (`cargo xtask …`) : `check-core` (cœur sans OS), `header` (régénère `veka.h`), `bump`, `package`, `site`.

## Contribuer

Branches `type/sujet` (`feature/…`, `fix/…`, `chore/…`), commits et PR en anglais. Chaque PR suit
[`Docs/VERSIONING.md`](Docs/VERSIONING.md) et ajoute une entrée au CHANGELOG (la plus récente en premier).

## Feuille de route

- Liaisons C++, C#, Unreal et Unity sur `veka.h`.
- Langage `.vk` : tout faire sans autre langage (maths, hasard, temps…).
- Interface multilingue (Veka et l'éditeur), licence de Veka, `OFL.txt` de la police.
- Essais sur le Mac : mode clair / sombre en direct, vibrancy, étape 2 (transparence, plein écran).
- Texte et teinte en dégradé, images comme remplissage, chiffres qui défilent, morphing de formes.
- Verre : clics sur la forme fusionnée, plus de 8 formes par groupe, calques à la taille du groupe.
- Performances : un seul GPU partagé entre les fenêtres, mesure du coût GPU, rechargement par événements système.
- Accessibilité : dites ce dont votre projet a besoin en ouvrant une issue.

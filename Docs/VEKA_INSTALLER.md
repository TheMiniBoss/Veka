# VekaEditor.exe et installateur Veka : conception

Statut : **validé** par TheMiniBoss (2026-12-04).
Noms des fichiers et des programmes en anglais.

> Since Veka, the hub, the installer installs Veka, which installs the editor, the veka command or the SDK:
> see [`VEKA_HUB.md`](VEKA_HUB.md) and [`VEKA_SDKS.md`](VEKA_SDKS.md) for what is installed now.

## 1. L'éditeur en exécutable autonome

Nouveau crate `crates/veka-editor` (binaire `VekaEditor`) :

- Il **embarque** `apps/editor/editor.vk` dans l'exécutable (`include_str!`). Aucun fichier `.vk` à côté, aucune commande.
  Les polices sont déjà embarquées par `veka-text`.
- Il reprend la mécanique de `veka-run` (même moteur), avec une fenêtre de 1280×780 et le titre « Veka Editor ».
- Windows : `windows_subsystem = "windows"` (pas de console noire au double-clic), icône et version dans les
  propriétés du fichier (ressource Windows, `.ico`).
- macOS : `VekaEditor.app` (dossier `.app` avec `Info.plist` et icône `.icns`), créé par `cargo xtask bundle`.
- **Ouvrir un `.veka` au lancement** : Windows passe le chemin en argument ; macOS l'envoie par un événement
  Apple (`application:openURLs:`), y compris quand l'éditeur est déjà ouvert. J'ajoute ce côté hôte
  (`veka-app` / `veka-platform-macos`) et une fonction `.vk` `launchFiles()` (liste des chemins reçus). Le fil
  « Construire l'éditeur Veka » branche ensuite `editeur.vk` dessus pour ouvrir le projet.
- En développement, `cargo run -p veka-run -- apps/editor/editor.vk` reste possible (rechargement à chaud).

Icône : provisoire (un « V » sur fond d'accent) tant que tu n'en fournis pas une.

## 2. Ce que l'installateur installe

| Élément | Rôle |
|---|---|
| `VekaEditor` | L'éditeur, ouvert par double-clic sur un `.veka` |
| `veka` | La commande : `veka app.vk`, `veka editor`, `veka mcp` (le serveur MCP) |
| SDK : `include/veka.h`, `lib/veka.dll` + `veka.dll.lib` (Windows), `lib/libveka.dylib` (macOS), bibliothèque statique, exemple CMake | Utiliser Veka depuis C, C++, C#, Unreal, Unity |

Pas de Rust nécessaire chez l'utilisateur.

## 3. Windows : installateur `.exe` (Inno Setup)

Fichier produit : `VekaSetup-0.1.0-x64.exe`.

Pourquoi Inno Setup plutôt qu'un `.msi` (WiX) : un seul script lisible, installation sans droits administrateur,
désinstallateur intégré, association de fichiers et ajout au `PATH` en quelques lignes. Le `.msi` sert surtout au
déploiement en entreprise ; on pourra l'ajouter plus tard.

Emplacement :

- Par défaut, **pour l'utilisateur seul, sans admin** : `%LOCALAPPDATA%\Programs\Veka\`.
- Au choix dans l'installateur, **pour tous les utilisateurs** (admin) : `C:\Program Files\Veka\`.

```
Veka\
├─ VekaEditor.exe
├─ bin\        veka.exe
├─ sdk\        include\veka.h, lib\veka.dll, veka.dll.lib, veka.lib, examples\c\
└─ unins000.exe
```

Ce que l'installateur fait :

- Raccourci « Veka Editor » dans le menu Démarrer (bureau en option).
- `.veka` associé à VekaEditor (icône de projet, « Ouvrir avec Veka Editor »).
- Option cochée : ajouter `Veka\bin` au `PATH` (pour la commande `veka` dans un terminal).
- Variable `VEKA_SDK` qui pointe vers `Veka\sdk` (pour CMake, Unreal, Unity).
- Désinstallation : « Paramètres > Applications » ou le menu Démarrer. Elle retire les fichiers, l'association,
  le `PATH` et `VEKA_SDK`. Tes projets ne sont jamais touchés.

## 4. macOS : image disque `.dmg`

Fichier produit : `Veka-0.1.0-macOS.dmg` (binaire universel : Apple Silicon et Intel).

Le `.dmg` contient `VekaEditor.app` et un raccourci vers `Applications` : on glisse, c'est installé. C'est l'usage
normal sur Mac, et désinstaller revient à mettre l'app à la corbeille.

Tout est **dans** l'app :

```
VekaEditor.app/Contents/
├─ MacOS/VekaEditor
├─ Resources/bin/        veka
├─ Resources/sdk/        include/veka.h, lib/libveka.dylib, libveka.a, examples/c/
└─ Info.plist            déclare le type « Projet Veka » (.veka, paquet) et l'ouvre avec l'éditeur
```

Le Finder affiche alors un projet `MonApp.veka` comme un seul élément, et le double-clic l'ouvre dans l'éditeur.
Pour la ligne de commande, l'éditeur proposera plus tard « Installer les commandes dans le terminal » (lien dans
`/usr/local/bin`, comme VS Code). Un `.pkg` n'apporterait rien de plus et macOS n'a pas de désinstallateur pour lui.

## 5. Construction

- `cargo xtask package` construit tout en release et produit l'installateur de la plateforme courante
  (dossier `target/package/`).
- Nouveau workflow GitHub `release.yml` : sur Windows et macOS, à chaque tag `v*` (et à la demande). Il publie
  `VekaSetup-….exe` et `Veka-….dmg` dans une **Release GitHub** du dépôt. Pour les PR, la CI vérifie seulement que
  l'empaquetage fonctionne.

## 6. Signature

Pas de signature pour commencer :

- Windows : SmartScreen affichera « Windows a protégé votre ordinateur » au premier lancement (« Informations
  complémentaires > Exécuter quand même »).
- macOS : signature ad hoc ; au premier lancement, clic droit > Ouvrir.

Pour supprimer ces avertissements, il faudra plus tard un certificat de signature de code (Windows) et un compte
Apple Developer à 99 $/an pour la notarisation (macOS). Le workflow prévoit l'emplacement pour ces secrets.

## 7. Découpage en PR

1. `veka-editor` : `VekaEditor.exe` / `VekaEditor.app`, icône, `launchFiles()` et l'ouverture d'un fichier au
   lancement (Windows et macOS).
2. Installateur Windows (Inno Setup) + `.dmg` macOS + `cargo xtask package` + workflow de Release.

Dépend de la PR #38 (l'éditeur) : la PR 1 attend sa fusion, ou part de sa branche.

## État
- PR 1 (#43) : `veka-editor` (`VekaEditor.exe`, `VekaEditor.app`), `launchFiles()`, `cargo xtask bundle`.
- PR 2 : `cargo xtask package [--universal]` → `target/package/VekaSetup-<version>-x64.exe` (script
  `installer/windows/Veka.iss`) ou `Veka-<version>-macOS.dmg`. SDK : `installer/sdk` (`VekaConfig.cmake`,
  exemple `compteur`) + `veka.h` + bibliothèques + `lib/veka-static-libs.txt`. Workflow `package.yml` : à chaque PR,
  installation silencieuse, vérifications (fichiers, association, PATH, exemple CMake du SDK) et désinstallation
  sur Windows ; `.app` universelle, signature ad hoc et exemple du SDK sur macOS. Tag `v*` : Release GitHub.
- PR 3 : une seule commande `veka` (crate `veka-run`, installée sous le nom `veka`) : `veka app.vk` /
  `veka run app.vk`, `veka editor [MonApp.veka]`, `veka mcp [--root]`, `veka --version`, `veka help`.
  `veka-run` et `veka-mcp` ne sont plus installés (le binaire `veka-mcp` disparaît ; son serveur est
  `veka_mcp::serve`). SDK macOS : `libveka.dylib` non strippée (refusée par le linker d'Xcode 27 sinon) et
  identifiée `@rpath/libveka.dylib`.

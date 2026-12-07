# Mise à jour automatique et Releases GitHub : conception

Statut : **validée** par TheMiniBoss (2026-12-07), avec le format de version ci-dessous.

## Format de version

- `majeur.mineur.fix` : choisie à la main dans `Cargo.toml`.
- Build `AAMMJJ.N` : date du jour (heure de Paris), puis le numéro de la Release ce jour-là.
- Affichage `v1.0.2 (260801.2)`, `v2.3 (261214.1)` (le `.0` final est omis) ; tag `v2.3.0-261214.1`.
- La mise à jour compare la version, puis le build.

## Où on en est

- Le workflow `package.yml` construit déjà `VekaSetup-….exe` (Windows) et `Veka-….dmg` (macOS) et sait
  publier une Release GitHub, mais **seulement sur un tag `v*`**. Aucun tag n'a encore été poussé : le dépôt n'a
  aucune Release.
- Le dépôt est public : l'éditeur peut lire les Releases sans jeton ni compte.

## Choix 1 : quand publier une Release

**Recommandé : une Release de test à chaque fusion dans `main`, automatiquement.**

- Version et build comme ci-dessus, inscrits dans l'exe, l'installateur, l'app et la barre de l'éditeur.
- Marquée « pré-version » sur GitHub. On garde les 10 dernières, les plus anciennes sont supprimées.
- Plus tard, une vraie version (`v0.2.0`…) se publie en poussant un tag, comme prévu dans `package.yml`.

Autre possibilité : seulement quand tu le demandes (tag ou bouton « Run workflow »). Moins de bruit, mais il faut
y penser à chaque fois.

## Choix 2 : comment l'éditeur se met à jour

**Recommandé : il réutilise les installateurs déjà construits, avec un petit code maison.**

- Au lancement (et via un menu « Rechercher des mises à jour »), l'éditeur interroge l'API GitHub :
  `GET /repos/TheMiniBoss/Veka/releases`. Si une version plus récente existe, une **bannière discrète** apparaît :
  « Veka v0.1 (261207.3) est disponible. Mettre à jour ».
- Un clic : téléchargement, vérification, puis :
  - **Windows** : l'éditeur lance `VekaSetup-….exe /VERYSILENT` et se ferme ; l'installateur remplace les fichiers
    (éditeur, `veka`, SDK) et **relance l'éditeur**. Si Veka est installé « pour tous » dans Program Files,
    Windows demande l'autorisation administrateur.
  - **macOS** : l'éditeur monte le `.dmg`, remplace `VekaEditor.app` à sa place actuelle, se ferme et se relance.
    Bonus : un fichier téléchargé par l'éditeur lui-même n'a pas l'étiquette « quarantaine », donc pas de
    clic droit > Ouvrir à chaque mise à jour.
- Réseau : `curl`, livré avec Windows 10+ et macOS (certificats et proxy du système, aucune bibliothèque TLS
  ajoutée) ; `serde_json` et `sha2`. Le code vit dans un module
  `update` de `veka-editor` (pas dans la bibliothèque Veka : tes apps n'en héritent pas).
- Pourquoi pas une crate toute faite : `self_update` remplace un binaire seul, pas un `.app` ni une installation
  complète avec SDK et `PATH` ; les updaters de Tauri ou Sparkle supposent leur propre empaquetage.

Pourquoi un clic plutôt que tout silencieux : la mise à jour ferme l'éditeur, et un projet non enregistré
serait perdu. Option possible : une case « Installer automatiquement au lancement » dans les réglages.

## Choix 3 : vérification du fichier téléchargé

**Recommandé pour commencer : HTTPS + somme SHA-256** publiée avec chaque Release (`SHA256SUMS.txt`). Ça protège
d'un téléchargement corrompu.

Plus solide, plus tard : signer chaque Release avec une clé ed25519 (secret GitHub), la clé publique étant
dans l'éditeur. À faire en même temps que la signature de code Windows / la notarisation Apple.

## Choix 4 : canal

**Recommandé : un seul canal « test » pour l'instant** (toutes les pré-versions). Quand il y aura des versions
stables, un réglage « Recevoir les versions de test » choisira entre les deux.

## Découpage

1. PR « Releases » : version `0.1.N`, publication automatique sur `main`, `SHA256SUMS.txt`, nettoyage des
   anciennes. Dès sa fusion, la première Release apparaît et tu peux installer depuis GitHub.
2. PR « Mise à jour dans l'éditeur » : vérification, bannière, menu, installation Windows et macOS. La première
   vraie mise à jour se teste en installant la Release N puis en fusionnant la PR suivante.

Coût en minutes GitHub Actions : le dépôt est public, donc gratuit.

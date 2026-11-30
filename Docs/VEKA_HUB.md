# Veka Hub : le catalogue des composants, écrit en `.vk`

Statut : **construit** (toutes les recommandations retenues). Les manques de la section 2 ont été comblés avant (PR #25 à #31).

## 1. Objectif

Une app qui rassemble tous les composants et tous les exemples de Veka, dans l'esprit des catalogues
interactifs de macOS : une barre latérale par thèmes, une page par composant avec un aperçu vivant, des
réglages qui changent l'aperçu en direct, et le code de l'exemple à côté. On reprend l'ergonomie, pas le
nom, les visuels ni le contenu d'une app existante.

L'app est **écrite uniquement en `.vk`** : aucune ligne de Rust propre au hub. C'est aussi la preuve que le
langage suffit pour une vraie app, et chaque manque trouvé en route devient une amélioration du `.vk`.

```
┌──────────────────────┬─────────────────────────────────────────────┬──────────────────┐
│ 🔍 Rechercher         │  Liquid Glass                               │  Réglages        │
│                      │  Verre qui réfracte et fusionne les formes. │                  │
│ DÉMARRER             │ ┌─────────────────────────────────────────┐ │  Forme   ◉ ○ ○   │
│   Compteur           │ │                                         │ │  Flou    ━━●━━   │
│ FORMES ET PILES      │ │            aperçu vivant                │ │  Teinte  ● ● ●   │
│ TEXTE                │ │                                         │ │  Fusion  [✓]     │
│ COLORA               │ └─────────────────────────────────────────┘ │                  │
│ ANIMA                │ ┌ verre.vk ─────────────────────────────────┐│  Clair │ Sombre  │
│ EFFETS               │ │ view Verre {                             ││                  │
│ ▸ Liquid Glass       │ │     ...            (modifiable en direct) ││  Réinitialiser   │
│ SAISIE               │ └──────────────────────────────────────────┘│                  │
│ DÉFILEMENT ET LISTES │                                             │                  │
│ FENÊTRES             │                                             │                  │
└──────────────────────┴─────────────────────────────────────────────┴──────────────────┘
```

## 2. Ce que le `.vk` sait déjà faire, et ce qui manque

Déjà là : vues, `@State`, `@Param`, `@Slot`, `import`, tableaux et enregistrements, `if`, `ForEach`,
`TextField` (recherche), `TextEditor` (code), `ScrollView`, verre, fonds du système,
`.preferredColorScheme`, et tous les exemples ont déjà leur version `.vk`.

Ce qui manque pour écrire le hub en `.vk` seul :

| Manque | Pourquoi |
|---|---|
| **Contrôles** `Toggle`, `Slider`, `Picker`, `Stepper`, `Divider` | les réglages en direct |
| **Imports nommés** `import "anima.vk" as Anima` → `Anima.Liste()` | `anima.vk` et `liste.vk` ont tous deux une vue `Liste`, `anima.vk` et `verre.vk` une vue `Carte` : aujourd'hui l'un écrase l'autre |
| **Chaînes et tableaux** : `lowercased()`, `contains`, `hasPrefix`, `filter`, `sorted` | la recherche dans la barre latérale |
| **`source("verre.vk")`** : le texte d'un fichier, lu par le même chargeur que `import` | afficher le code de la fiche |
| **`VkPreview(source: code, view: "Verre", params: …)`** : compile un texte `.vk` et l'affiche, avec un bandeau d'erreur qui garde le dernier aperçu valide | modifier le code dans le hub et voir l'aperçu suivre |
| **`TextEditor(…).readOnly()`** et texte sélectionnable | le code qu'on lit sans le modifier |
| **Un lanceur générique** : `cargo run -p veka-run -- apps/hub/hub.vk` | ouvrir n'importe quel `.vk` sans Rust (le lanceur d'exemples actuel a une liste fixe) |
| Plus tard : `List` avec sélection (étape 11), ouverture d'une fenêtre (`openWindow`) | barre latérale au clavier, fiches « Fenêtres » |

Tout cela sert bien au-delà du hub : n'importe quelle app en `.vk` en aura besoin.

## 3. Fonctionnement proposé

### 3.1 Les fichiers

```
apps/hub/
├─ hub.vk            l'app : barre latérale, recherche, page d'une fiche
├─ catalogue.vk      la liste des fiches (un tableau d'enregistrements)
├─ page.vk           en-tête, aperçu, réglages, code
└─ fiches/           les fiches courtes des composants sans exemple (formes, piles, contrôles…)
```

Les fiches des exemples existants importent directement `crates/veka/examples/vk/*.vk` par un import nommé :
**le code affiché est exactement celui qui tourne**, et il n'y a qu'une source.

### 3.2 Une fiche

```swift
let fiches = [
    {
        id: "liquid-glass",
        titre: "Liquid Glass",
        theme: "Effets",
        resume: "Verre qui réfracte et fusionne les formes.",
        mots: ["verre", "glass", "flou"],
        fichier: "../../crates/veka/examples/vk/verre.vk",
        vue: "Verre",
        reglages: [
            { nom: "forme", titre: "Forme", choix: ["Capsule", "Cercle", "Carré"] },
            { nom: "flou", titre: "Flou", min: 0, max: 40, defaut: 20 },
        ],
    },
    …
]
```

Les réglages deviennent les `@Param` de la vue : `VkPreview(source: code, view: f.vue, params: valeurs)`.
Les exemples qui n'ont pas encore de `@Param` en reçoivent quelques-uns (avec des valeurs par défaut, leur
dessin ne change pas).

### 3.3 Les thèmes et les premières fiches

| Thème | Fiches |
|---|---|
| Démarrer | Bienvenue (ce que contient Veka), Compteur |
| Formes et piles | Formes, `VStack` / `HStack` / `ZStack`, `Spacer`, `frame` et `padding` |
| Texte | Polices et styles, hiérarchie (`secondary`…) |
| Colora | Couleurs, thèmes, dégradés, clair et sombre, accent du système |
| Anima | Ressorts, courbes, timelines, transitions, `matchedGeometryEffect` |
| Effets | Flou d'arrière-plan, verre dépoli, Liquid Glass, groupes de verre, modes de fusion |
| Saisie | Clavier et focus, `TextField` / `SecureField`, `TextEditor`, formulaire |
| Contrôles | `Toggle`, `Slider`, `Picker`, `Stepper`, `Divider` |
| Défilement et listes | `ScrollView`, `ScrollViewReader`, puis `LazyVStack`, `List`, contacts (étape 11) |
| Fenêtres | Barre de titre cachée ou perso, fenêtre transparente (avec `openWindow`) |
| Langage `.vk` | Feux d'artifice, un bac à sable vide |

### 3.4 La page d'une fiche

- **En-tête** : titre et résumé.
- **Aperçu** : la vue sur un fond neutre, en clair ou en sombre (pour l'aperçu seul).
- **Réglages** (colonne de droite) : les contrôles de la fiche, et « Réinitialiser ».
- **Code** : le `.vk` de la fiche, modifiable ; chaque frappe recharge l'aperçu, une erreur s'affiche en
  bandeau sans casser l'aperçu précédent. « Rétablir » revient au fichier d'origine (le fichier n'est jamais
  écrit).

## 4. Plan

- **PR 1, les contrôles** : `Toggle`, `Slider`, `Picker` (segmenté et menu simple), `Stepper`, `Divider`, en
  Rust, `.vk` et C, avec leurs tests. Nouveau fichier `views/controls.rs`, pour ne pas croiser l'étape 11
  (seul le schéma est commun).
- **PR 2, le `.vk` pour les apps** : imports nommés, chaînes et tableaux, `source(…)`, `VkPreview`,
  `TextEditor` en lecture seule, lanceur `veka-run`, avec leurs tests.
- **PR 3, le hub** : `apps/hub/*.vk`, toutes les fiches des exemples existants et des composants, et un test
  sans fenêtre : chaque fiche se charge et se dessine sans erreur.
- **PR 4, après l'étape 11** : barre latérale en `List` avec sélection au clavier, fiches `LazyVStack`, `List`
  et contacts, `openWindow` pour les fiches « Fenêtres ».
- Essais sur le PC et le Mac mini à chaque PR, avec des captures.

## 5. Choix à valider

1. **Lancement** :
   - *recommandé* : un lanceur générique `veka-run` qui ouvre n'importe quel `.vk` (le hub n'a aucun Rust) ;
   - autre possibilité : ajouter `hub` à la liste du lanceur d'exemples actuel.
2. **Contenu des fiches** :
   - *recommandé* : importer les `.vk` des exemples (une seule source) et écrire des fiches courtes pour les
     composants sans exemple ;
   - autre possibilité : des fiches écrites exprès pour le hub, plus pédagogiques, mais en double.
3. **Réglages en direct** :
   - *recommandé* : de vrais contrôles dans Veka (PR 1), qui manquent de toute façon et ont leurs fiches ;
   - autre possibilité : des réglages faits de boutons en `.vk` dans le hub (plus vite, mais jetés ensuite).
4. **Code dans le hub** :
   - *recommandé* : modifiable, l'aperçu suit à chaque frappe, sans jamais écrire le fichier ;
   - autre possibilité : en lecture seule.
5. **Équivalents Rust et C** :
   - *recommandé* : seulement le `.vk` pour l'instant ;
   - autre possibilité : des onglets Rust et C en lecture, quand l'exemple existe (lus par `source(…)`).
6. **Coloration du code** :
   - *recommandé* : plus tard (il faut d'abord du texte en plusieurs couleurs dans `TextEditor`) ;
   - autre possibilité : dès la PR 3.
7. **Fiches « Fenêtres »** :
   - *recommandé* : `openWindow` en `.vk` (PR 4), utile bien au-delà du hub ;
   - autre possibilité : seulement une image et la commande à lancer.
8. **Nom** :
   - *recommandé* : « Veka Hub » ;
   - autres possibilités : « Veka Atelier », « Veka Vitrine ».

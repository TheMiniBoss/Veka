# Étape 11 : listes longues (`LazyVStack`, `List`)

Statut : **validé** (les 6 choix recommandés) ; PR X faite.

## 1. Objectif

Aujourd'hui, une `ScrollView` construit, place et dessine tout son contenu : ça suffit pour quelques milliers
de lignes, pas pour 100 000. Cette étape ajoute les vues qui ne construisent que ce qui se voit, puis la
`List` de SwiftUI, avec les mêmes noms :

```rust
// Rust
ScrollView![
    LazyVStack![ForEach(0..100_000, |i| ligne(i))],
]

List(selection: choisi)![
    Section("Fruits")![ForEach(fruits, |f| Text(f.nom))],
    Section("Légumes")![ForEach(legumes, |l| Text(l.nom))],
]
.on_delete(|lignes| supprimer(lignes))
```

```swift
// .vk : mêmes noms qu'en SwiftUI
List(selection: $choisi) {
    Section("Fruits") {
        ForEach(fruits) { f in Text(f.nom) }
    }
}
.listStyle(.inset)
```

## 2. Comment ça marche aujourd'hui

- `ScrollView` propose `None` sur l'axe qui défile, mesure tout le contenu et le place en entier ; le
  dessin coupe ce qui dépasse (`PushClip`).
- Une vue reconstruite garde ses nœuds grâce aux `.id(…)` et à la réconciliation (étape 4), ce qui sert aussi
  aux transitions d'entrée et de sortie.
- `ForEach` existe en `.vk`. En Rust, on passe un `Vec<Element>` à une pile.

## 3. Fonctionnement proposé

### 3.1 `LazyVStack` et `LazyHStack`

- Dans une `ScrollView`, elles ne construisent que les lignes visibles, plus une marge d'environ un écran
  au-dessus et au-dessous. Les autres n'existent pas (pas de nœud, pas d'état).
- La hauteur d'une ligne pas encore vue est estimée (moyenne des lignes déjà mesurées), puis corrigée quand
  elle apparaît, sans faire sauter ce qui est à l'écran. La barre de défilement suit cette estimation.
- Une ligne qui sort de la vue est détruite : son état local est perdu (comme dans SwiftUI), sauf l'état tenu
  plus haut.
- `scroll_to(id)` va aussi à une ligne pas encore construite.
- `ForEach(données, |d| …)` arrive en Rust, avec un id par élément (`Identifiable`, ou `.id(…)`).

### 3.2 `List`

- Une `ScrollView` + `LazyVStack` avec le style d'une liste : lignes de hauteur minimum, séparateurs, marges.
- `Section("Titre") { … }` avec un en-tête (et un pied facultatif).
- `.list_style(.plain | .inset)` : `.inset` pour des groupes aux coins arrondis, comme sur macOS et iOS.
- Sélection : `List(selection: état)` avec une ligne (`Option<Id>`) ou plusieurs (`HashSet<Id>`). Clic,
  ↑ ↓, Maj et Ctrl (⌘ sur Mac) pour en prendre plusieurs ; la ligne choisie est surlignée avec l'accent.
- `.on_delete(|lignes| …)` : Suppr (ou ⌫) efface les lignes choisies.

### 3.3 `.vk` et C

- En `.vk` : `LazyVStack`, `LazyHStack`, `List`, `Section`, `.listStyle`, `.onDelete` et `ForEach` avec id.
- En C : `veka_lazy_vstack(count, build, user)`, où Veka rappelle `build(i)` pour chaque ligne visible,
  `veka_list`, `veka_section` et la sélection par un état entier.

## 4. Exemple et tests

- Exemple `contacts` en Rust, en `.vk` et en C : 100 000 contacts dans une `List` par lettre, une recherche
  (`TextField`) qui filtre, la sélection, Suppr pour effacer.
- Tests sans fenêtre : seules les lignes visibles sont construites (compte des nœuds), défilement rapide au
  bout de la liste, hauteurs variables, `scroll_to` vers une ligne jamais vue, sélection au clavier, le dessin
  `.vk` identique au Rust.
- Mesure : temps d'une image en défilant dans 100 000 lignes (cible : sous 2 ms en release).
- Essais sur le PC et sur le Mac.

## 5. Plan

- **PR X, le défilement paresseux** : `LazyVStack`, `LazyHStack`, `ForEach` en Rust, estimation des hauteurs,
  `scroll_to`, `.vk`, C et tests.
  - Fait. Mesure : 0,43 ms par image en moyenne (0,99 ms à 95 %) en défilant dans 100 000 lignes, en
    release, sans le GPU. Écarts :
    - l'exemple de cette PR est `milliers` (100 000 lignes de deux hauteurs) ; `contacts` vient avec `List` ;
    - `ForEach` en Rust ne sert que dans les piles paresseuses (et bientôt `List`) ; ailleurs, on garde un
      `Vec` d'éléments ;
    - Fin suit le bout de la liste même s'il s'allonge en route (les lignes du bas sont mesurées en
      arrivant).
- **PR Y, `List`** : sections, styles, sélection, suppression, exemple `contacts`.
  - Fait. Écarts :
    - deux styles pour commencer, `.plain` et `.inset` (`.insetGrouped` est pris pour `.inset`) ;
    - en `.vk`, la sélection vaut `-1` ou `""` quand rien n'est choisi (le langage n'a pas de `nil`) ;
    - `.onDelete` reçoit les identités des lignes choisies (pas leurs places, comme `IndexSet` dans SwiftUI),
      car une sélection peut couvrir plusieurs sections ; `remove(ids:)` les enlève d'un tableau en `.vk` ;
    - en C, la sélection est d'une seule ligne (un état entier) ;
    - les fonctions de tableaux et de textes du `.vk` (`filter`, `lowercased`…, prévues avec les manques du
      hub) sont arrivées ici, pour la recherche de `contacts`.

## 6. Choix à valider

1. **Contenu de l'étape** :
   - *recommandé* : les listes longues (`LazyVStack`, puis `List`), annoncées à l'étape 10 ;
   - autre possibilité : d'abord les contrôles qui manquent encore (`Toggle`, `Slider`, `Picker`, `Stepper`,
     `ProgressView`, `Divider`, `Image`), et les listes ensuite.
2. **État d'une ligne qui sort de l'écran** :
   - *recommandé* : perdu, comme SwiftUI (simple, et la mémoire reste petite) ;
   - autre possibilité : gardé pour les lignes déjà vues (plus de mémoire).
3. **Hauteurs des lignes** :
   - *recommandé* : variables, estimées puis corrigées ;
   - autre possibilité : une hauteur fixe donnée par le code (plus simple, moins souple).
4. **`List`** :
   - *recommandé* : sections, deux styles (`.plain`, `.inset`), sélection simple et multiple, suppression au
     clavier ;
   - autre possibilité : en plus, le glisser pour réordonner et les actions au balayage (`swipeActions`), qui
     viendraient sinon plus tard.
5. **API C pour les lignes** :
   - *recommandé* : un rappel `build(i)` appelé pour chaque ligne visible ;
   - autre possibilité : le C fournit toutes les lignes, et Veka n'en garde qu'une partie (plus simple, mais
     pas pour 100 000).
6. **Découpage** :
   - *recommandé* : deux PR (le défilement paresseux, puis `List`) ;
   - autre possibilité : une seule PR.

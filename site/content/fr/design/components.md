---
title: Composants
summary: Le bon contrôle pour chaque tâche : boutons, champs, sélections, listes, menus et fenêtres.
order: 70
group: design-components
guidelines: components, presentations
---
Veka fournit les contrôles habituels, avec les mêmes noms que SwiftUI. Cette page aide à choisir le bon.

## Actions

- **`Button`** : une action immédiate. Un seul bouton principal par écran ; les autres sont secondaires. Le libellé est un verbe (« Enregistrer », « Ouvrir »).
- **Icône seule** : un bouton qui ne montre qu'un symbole est un cercle. Réunissez les commandes liées (Précédent et Suivant) dans un `ControlGroup`.
- **Tailles** : tous les contrôles d'une ligne ont la même hauteur, 32 pt. Changez la taille du groupe avec `.controlSize`, pas la marge d'un seul bouton.
- **Raccourcis** : donnez un raccourci clavier aux actions fréquentes (`.keyboard_shortcut`).

## Saisie

- **`TextField`** pour un texte court, **`SecureField`** pour un mot de passe, **`TextEditor`** pour un texte long. Un champ numérique (`TextField` avec un format) accepte aussi un nombre.
- **`Toggle`** pour un réglage oui ou non qui s'applique tout de suite.
- **`Slider`** pour une valeur continue dont on veut sentir la plage ; **`Stepper`** pour de petits pas exacts.
- **`Picker`** pour choisir parmi quelques options : une liste de choix (`.menu`) quand il y en a plus de trois ou quatre.
- **`ColorPicker`** pour une couleur.

```vk
VStack(spacing: 12) {
    Toggle("Afficher les formes", isOn: $visible)
    HStack(spacing: 12) {
        Text("Taille")
        Slider(value: $taille, in: 20.0...80.0, step: 5)
    }
    Stepper("Nombre : \(nombre)", value: $nombre, in: 1...4)
}
```

## Données

- **`List`** pour une suite d'éléments, **`Table`** quand les éléments ont plusieurs colonnes triables, **`OutlineGroup`** et **`DisclosureGroup`** pour une hiérarchie.
- **`Chart`** pour un graphique simple.
- Pour des centaines d'éléments, préférez les versions paresseuses (`LazyStack`, `ForEach`) : seule la partie visible est dessinée.

## Navigation et organisation

- **`TabView`** pour passer d'une zone à une autre ; **`HSplitView`** et **`VSplitView`** pour des volets redimensionnables (un explorateur à gauche, un éditeur à droite).
- **`Menu`** et les menus contextuels pour les actions secondaires.

## Fenêtres secondaires

Les **feuilles** (sheets) bloquent la fenêtre pour une tâche courte qui demande une réponse. Les **popovers** s'ouvrent près de ce qui les a déclenchés et se ferment en cliquant à côté. Ne mettez pas dans une feuille ce qui peut rester dans la fenêtre.

## États

- **Désactivé** : `.disabled(true)` rend un sous-arbre inerte et plus clair. Expliquez pourquoi dans un texte ou une infobulle plutôt que de laisser l'utilisateur deviner.
- **Focus** : les champs de texte prennent le focus clavier, `.focusable()` le donne à une autre vue, et `@FocusState` permet de le placer (par exemple dans le premier champ d'un formulaire).
- **Infobulles** : donnez un `tooltip` aux boutons qui n'ont qu'une icône.

Pour organiser les champs, les erreurs et la confirmation, consultez [Formulaires et retours](@/design/forms-and-feedback.md).

Pour distinguer les liens, les choix segmentés et les panneaux, consultez [Navigation et panneaux](@/design/navigation-and-panels.md).

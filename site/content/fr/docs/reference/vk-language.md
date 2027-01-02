---
title: Lire et écrire un fichier .vk
summary: Déclarez une vue, réutilisez-la avec des paramètres et faites-la réagir à un clic.
order: 10
---
Enregistrez ce fichier sous `creneaux.vk`, puis lancez `veka creneaux.vk`. La vue `App` affiche un bouton qui permet de montrer ou de masquer les créneaux.

```vk
func places(n: Int) -> String {
    "\(n) places"
}

view Creneau {
    @Param var heure: String
    @Param var nombre: Int = 3

    HStack(spacing: 8) {
        Text(heure)
        Text(places(nombre))
    }
}

view App {
    @State var visible = true
    let horaires = ["09 h", "14 h"]

    VStack(spacing: 12) {
        Button(visible ? "Masquer" : "Afficher") { visible.toggle() }
        if visible {
            ForEach(horaires) { heure in
                Creneau(heure: heure).id(heure)
            }
        }
    }
    .padding(24)
}
```

## Retrouvez le rôle de chaque déclaration

| À écrire | Effet |
|---|---|
| `view Nom { … }` | Déclare une vue réutilisable. Appelez-la par son nom. |
| `@Param var nom: Type` | Déclare un paramètre nommé. Une valeur après `=` le rend facultatif. |
| `@State var nom = valeur` | Donne une valeur initiale conservée entre les reconstructions de la vue. |
| `let nom = expression` | Donne un nom à une valeur calculée dans le bloc. |
| `func nom(param: Type) -> Type { … }` | Déclare une fonction. La dernière expression peut fournir le résultat. Dans une vue ou une classe, elle change aussi ses états. |

`Int`, `Float`, `Bool` et `String` servent aux entiers, décimaux, booléens et textes. `["09 h", "14 h"]` est une liste et `{ heure: "09 h", places: 3 }` un enregistrement dont vous lisez les champs avec un point. `["Ana": 31]` est un dictionnaire, `nil` une valeur absente et `String?` le type d'un texte qui peut manquer. Dans une chaîne, `\(expression)` insère la valeur calculée.

## Composez la vue

Le bloc entre accolades dépend du composant. Pour `VStack`, il contient les enfants de la pile. Pour `Button`, il contient l'action à exécuter au clic. Un bouton peut montrer ses propres vues à la place d'un titre : `Button { play() } label: { Circle() }`. Ajoutez un modificateur après la vue avec un point. Dans `TextField("Nom", text: $nom)`, le préfixe `$` forme une liaison qui permet au champ de modifier l'état.

Utilisez `if` pour afficher des enfants sous condition et `ForEach` pour construire une vue par élément. Lorsque les éléments peuvent changer de place, donnez-leur une identité stable avec `.id(…)`. Une plage comme `0..<3` va de 0 à 2. `0...3` inclut 3.

Les actions ont des boucles, `switch` et des valeurs locales : [Écrire des actions et des fonctions](@/docs/guides/actions-and-functions.md).

Pour réutiliser un autre fichier, écrivez par exemple `import "creneau.vk" as UI` puis appelez `UI.Creneau(heure: "09 h")`. Le chemin d'un import local est relatif au fichier qui l'écrit. L'[outil `describe_component`](@/docs/reference/mcp.md) donne les paramètres et les enfants acceptés par les composants du schéma.

Au niveau du fichier, `theme` déclare un [thème](@/docs/guides/themes-and-dark-mode.md), `timeline` définit une [ligne de temps](@/docs/guides/animation.md) et `window` déclare une [fenêtre](@/docs/guides/custom-windows.md) que la vue peut ouvrir par son nom.

Pour construire la même interface depuis un programme, [repérez les API Rust](@/docs/reference/rust-api.md).

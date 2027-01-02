---
title: Écrire des actions et des fonctions
summary: Boucles, switch, dictionnaires, valeurs absentes et fonctions qui changent les états d'une vue.
order: 99
---
Une action est le bloc exécuté lors d'un clic, d'une touche ou d'un changement. Cette page donne ce qu'elle peut contenir en `.vk`. En Rust et en C, les actions s'écrivent dans le langage lui-même.

```vk
@Observable class Panier {
    var articles: [String: Int] = [:]

    func ajouter(nom: String) {
        articles[nom] = (articles[nom] ?? 0) + 1
    }

    func total() -> Int {
        var nombre = 0
        for (_, quantite) in articles {
            nombre += quantite
        }
        return nombre
    }
}

view App {
    @State var panier = Panier()

    VStack(spacing: 12) {
        switch panier.total() {
        case 0: Text("Le panier est vide")
        case 1: Text("1 article")
        default: Text("\(panier.total()) articles")
        }
        ForEach(panier.articles) { ligne in
            Text("\(ligne.key) : \(ligne.value)")
        }
        Button("Ajouter un stylo") {
            panier.ajouter("Stylo")
        }
        Button("Vider") {
            panier.articles.removeAll()
        }
    }
    .padding(24)
}
```

## Répéter et choisir

| À écrire | Effet |
|---|---|
| `var total = 0` | Une valeur locale qui peut changer. `let` en donne une qui ne change pas. |
| `for x in liste { … }` | Parcourt une liste, une plage (`0..<3`), un dictionnaire ou les lettres d'un texte. |
| `for (i, x) in liste.enumerated() { … }` | Donne aussi la position de chaque élément. |
| `while condition { … }` | Répète tant que la condition est vraie. |
| `break`, `continue` | Quitte la boucle, ou passe à son tour suivant. |
| `switch valeur { case 1, 2: … default: … }` | Exécute le premier cas qui a cette valeur. Un cas accepte aussi une plage : `case 3...9:`. |
| `return` | Termine l'action ou la fonction, avec une valeur si elle suit. |

`if` et `switch` vont aussi parmi les vues. Pour répéter des vues, utilisez `ForEach` : `for` ne va que dans les actions et les fonctions. Une boucle qui tourne encore après 5 secondes est arrêtée avec une erreur : une condition toujours vraie ne fige donc pas l'app.

## Les dictionnaires

`["Ana": 31, "Bo": 27]` relie des valeurs à des clés, et `[:]` est un dictionnaire vide. Les clés sont des textes, des entiers ou des booléens, et gardent l'ordre dans lequel elles ont été ajoutées.

- `ages["Ana"]` lit une valeur, ou donne `nil` si la clé n'existe pas.
- `ages["Ana"] = 32` l'ajoute ou la change. `ages["Ana"] = nil` ou `ages.removeValue(forKey: "Ana")` l'enlève.
- `ages.keys`, `ages.values`, `ages.count` et `ages.isEmpty` le décrivent.

La même écriture change une partie de n'importe quelle valeur : `personnes[0].nom = "Ana"`, `groupes["a"].append(3)`.

## Les valeurs absentes

`nil` veut dire « pas de valeur ». `??` en donne une autre à la place : `nom ?? "Personne"`. Un état qui peut être vide le dit avec un `?` après son type : `@State var choix: String? = nil`. `Int("12")` et `Float("1.5")` lisent un nombre dans un texte, et donnent `nil` s'il n'y en a pas.

## Les fonctions

- Une `func` au niveau du fichier ne voit que ses paramètres. Elle calcule une valeur.
- Une `func` dans une vue lit et change les états de cette vue. Appelez-la par son nom : `ajouter()`.
- Une `func` dans une `@Observable class` lit et change les champs de l'objet, que `self` désigne aussi. Appelez-la sur l'objet : `panier.ajouter("Stylo")`.

Une fonction qui change un état s'appelle depuis une action. Appelée pendant que la vue est décrite, elle donne une erreur.

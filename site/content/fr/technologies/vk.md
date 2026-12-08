---
title: Le langage .vk
summary: Décrire une interface en quelques lignes, rechargée à chaud pendant que la fenêtre tourne.
order: 20
---
`.vk` est le langage de description de vues de Veka, dans l'esprit de SwiftUI. Un fichier déclare des vues, de l'état (`@State`), des paramètres (`@Param`), des événements et des timelines d'animation. Enregistrez le fichier pendant que la fenêtre est ouverte : elle se met à jour, en gardant l'état.

```vk
view Compteur {
    @State var clics = 0

    VStack(spacing: 16) {
        Text("Bonjour Veka").font(.title)
        Button("Clics : \(clics)") {
            clics += 1
        }
    }
    .padding(24)
}
```

Pour l'essayer : `veka compteur.vk`. Le détail est dans la [documentation](@/docs/index.md).

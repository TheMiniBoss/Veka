---
title: Formulaires et retours
summary: Rendez la saisie prévisible et aidez la personne à corriger ce qui bloque.
order: 75
group: design-patterns
guidelines: forms-and-feedback, states, settings, search
---
Une personne doit pouvoir lire ce qui est demandé, corriger une erreur et savoir quand son action a abouti. Dans cet exemple, « Nom complet » reste visible pendant la saisie. Le bouton « Vérifier le nom » contrôle seulement que le champ est rempli.

```vk
view Validation {
    @State var nom = ""
    @State var tentative = false
    @State var focusNom = false

    VStack(alignment: .leading, spacing: 12) {
        Text("Nom complet")
        TextField("Ana Martin", text: $nom)
            .focused($focusNom)
            .frame(width: 260)
        if tentative {
            if nom.trimmed() == "" {
                Text("Saisissez votre nom complet.")
                    .foregroundColor(.Red)
            } else {
                Text("Le nom est renseigné.")
            }
        }
        Button("Vérifier le nom") {
            tentative = true
            if nom.trimmed() == "" { focusNom = true }
        }
    }
    .onSubmit { tentative = true }
    .onChange(of: nom) { valeur in tentative = false }
    .padding(24)
}
```

## Rendez la saisie prévisible

Placez un libellé près de chaque champ. Gardez-le visible après la première frappe. Utilisez l'indication dans le champ pour un exemple, et un texte séparé pour une contrainte que la personne devra relire pendant la saisie.

Proposez les champs dans l'ordre où la personne connaît les réponses. Réservez une action principale à l'étape en cours et nommez-la selon son effet, par exemple « Enregistrer l'adresse ».

## Indiquez où corriger

Affichez le message près du champ concerné. Nommez le problème et la correction. « Saisissez votre nom complet » donne une action précise. La couleur renforce le signal et le texte reste lisible à lui seul.

Après une tentative, donnez le focus au premier champ qui demande une correction. Conservez les autres valeurs. Pendant la correction, laissez la personne finir sa saisie avant de déplacer le focus à nouveau.

## Confirmez le résultat

Affichez la confirmation à l'endroit où la personne vient d'agir. Si la tâche prend du temps, indiquez qu'elle est en cours et empêchez un second envoi tant que le premier est actif. Quand l'action échoue, laissez à disposition les données saisies et l'action qui permet de reprendre.

Pour assembler les contrôles, reprenez le [guide du formulaire](@/docs/guides/form.md). Vérifiez ensuite le contraste des messages et le parcours au clavier avec la page [Accessibilité](@/design/accessibility.md).

Pour le choix d'un fichier et la reprise après une erreur réseau, voir [Téléchargements et mises à jour](@/design/downloads-and-updates.md).

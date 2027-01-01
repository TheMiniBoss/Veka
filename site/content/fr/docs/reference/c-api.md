---
title: Intégrer Veka depuis C
summary: Chargez une vue et repérez les fonctions, les rappels et les règles de propriété de veka.h.
order: 30
---
Incluez `veka.h` et liez le programme à la bibliothèque du SDK. Ce premier essai charge une vue en mémoire et libère les deux objets obtenus. Il ne demande ni fenêtre ni GPU.

```c
#include <stdio.h>
#include "veka.h"

int main(void) {
    VekaVk *fichier = veka_vk_load("view App { Text(\"Bonjour Veka\") }");
    if (!fichier) {
        fprintf(stderr, "%s\n", veka_last_error());
        return 1;
    }
    VekaElement *vue = veka_vk_view(fichier, "App");
    if (!vue) {
        fprintf(stderr, "%s\n", veka_last_error());
        veka_vk_free(fichier);
        return 1;
    }
    veka_vk_free(fichier);
    veka_element_free(vue);
    puts("Vue chargee.");
    return 0;
}
```

Pour compiler avec CMake, reprenez la cible `compteur` du SDK. Son `CMakeLists.txt` utilise `find_package(Veka REQUIRED CONFIG)`, lie `Veka::veka` et appelle `veka_copy_dll`. Sous Windows, cette dernière fonction copie la DLL à côté de l'exécutable. Sous macOS, elle ajoute le dossier de la bibliothèque au chemin de recherche du programme construit. Retrouvez [l'emplacement du SDK](@/docs/troubleshooting/installation.md).

## Repérez les familles de fonctions

| À faire | Point d'entrée |
|---|---|
| Construire des éléments | `veka_text`, `veka_button`, `veka_vstack` |
| Composer une vue depuis le schéma .vk | `veka_element`, `veka_modifier` |
| Relier un contrôle à un état | `veka_state_new_*`, puis le contrôle et les fonctions de lecture ou d'écriture du type correspondant |
| Poser un matériau derrière une vue | `veka_material_new`, `veka_material_set`, `veka_material`, `veka_material_group` |
| Ouvrir une fenêtre | `veka_app_new`, `veka_app_add_window` ou `veka_app_add_window_ex`, puis `veka_app_run` |
| Partager la fenêtre et le rendu de votre programme | `veka_host_new`, `veka_host_event`, `veka_host_render_rgba` |
| Charger ou remplacer une vue .vk | `veka_vk_load_file`, `veka_vk_view`, `veka_vk_reload` |

## Suivez la durée de vie des objets

- Une pile consomme les éléments qu'elle reçoit. Libérez avec `veka_element_free` un élément que vous n'avez donné à personne.
- Dans une fenêtre, `setup` déclare les états dans un ordre stable, `body` construit la vue et les rappels d'action modifient l'état. Gardez les données pointées par `user` valides tant que la vue ou ses rappels les utilisent.
- `veka_app_run` rend la main quand la dernière fenêtre ferme et libère l'application. `veka_host_free` libère un hôte. Consultez le commentaire de la fonction pour les autres objets.
- Après un échec, lisez `veka_last_error()` avant qu'une nouvelle erreur ne remplace le message. Le texte appartient à Veka.

Les signatures et les règles de propriété figurent dans [`veka.h`](https://github.com/TheMiniBoss/Veka/blob/main/crates/veka-ffi/include/veka.h). Pour lancer un fichier sans écrire de programme C, [utilisez la commande Veka](@/docs/reference/cli.md).

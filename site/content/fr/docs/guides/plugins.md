---
title: Appeler une fonction d'un plugin
summary: Activez le plugin d'exemple dans un projet et appelez sa fonction de salutation.
order: 90
---
Utilisez le plugin `veka/hello-c` du dépôt pour afficher « Hello from C, Ada! ». Le même appel est disponible dans une vue `.vk` et dans un programme hôte qui charge le plugin.

```rust tab
use std::path::Path;
// Dans Cargo.toml, utilisez le paquet veka-ffi, dont la bibliothèque s'appelle veka.
fn main() -> Result<(), String> {
    veka::load_plugin(Path::new("build/plugin-c/hello-c"))?;
    let message = veka::plugin_call("hello_c.greet", vec!["Ada".into()])?;
    println!("{message}");
    Ok(())
}
```

```vk tab
view App {
    Text(hello_c.greet("Ada"))
}
```

```c tab
#include <stdio.h>
#include "veka.h"

int main(void) {
    if (veka_plugin_load("build/plugin-c/hello-c") != 0) {
        fprintf(stderr, "%s\n", veka_last_error());
        return 1;
    }
    VekaValue args[] = {veka_string("Ada")};
    const char *message = veka_plugin_call_text("hello_c.greet", args, 1);
    if (!message) {
        fprintf(stderr, "%s\n", veka_last_error());
        return 1;
    }
    puts(message);
    return 0;
}
```

## Préparez le plugin

Depuis la racine du dépôt, construisez l'exemple. CMake place le manifeste `plugin.vk` et la bibliothèque du système dans `build/plugin-c/hello-c/`.

```sh
cmake -S examples/plugin-c -B build/plugin-c
cmake --build build/plugin-c --config Release
```

## Activez-le dans votre projet

1. Dans Veka Editor, créez un projet en dossier. Copiez le dossier `hello-c` sous `Plugins/veka/` à la racine du projet. Vérifiez que le manifeste se trouve à `Plugins/veka/hello-c/plugin.vk`.
2. Activez `Hello C` dans **Modules et plugins** et redémarrez l'éditeur avec **Restart**. L'activation ajoute `veka/hello-c` à la liste `plugins` du fichier `.veka`.
3. Placez la vue d'exemple dans `Sources/App.vk`. Dans l'aperçu, Veka résout `hello_c` à partir du préfixe déclaré dans le manifeste.

En Rust et en C, les exemples chargent directement le dossier construit par CMake. Lancez-les depuis la racine du dépôt, ou adaptez le chemin au paquet installé. Chargez le plugin sur le fil de l'interface, avant de démarrer la boucle de la fenêtre.

> [!NOTE]
> Un plugin exécute du code natif avec les droits de votre application. Installez des plugins dont vous connaissez la provenance.

Pour créer vos propres fonctions et vues, consultez la [documentation des plugins du dépôt](https://github.com/TheMiniBoss/Veka/blob/main/Docs/PLUGINS.md). Pour intégrer un plugin dans un moteur, reprenez le [guide du mode hôte](@/docs/concepts/host-mode.md).

Pour retrouver les signatures, les commandes et les outils, consultez la [Référence](@/docs/reference/_index.md).

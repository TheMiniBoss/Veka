---
title: Matériaux et Abstract Waves
summary: Des surfaces qui lisent ce qu'il y a derrière elles. Abstract Waves est le premier matériau de Veka.
order: 10
---
Le système de matériaux de Veka (Veka Material System) décrit comment une surface se comporte : elle capture ce qui est derrière elle, le déforme et le teinte. La liste des matériaux est fermée, pour rester portable vers d'autres moteurs de rendu.

**Abstract Waves** est le premier matériau : des vagues de verre colorées qui réfractent le fond, fusionnent entre elles et se superposent. Le fond de la page d'accueil de ce site est le même shader, dans le navigateur.

```vk
VStack {
    Text("Bonjour")
}
.padding(24)
.material(.abstractWaves())
```

Tous les réglages du shader sont ajustables (fréquence, relief, reflets, teinte, clarté…). L'exemple `abstract_waves_studio` du dépôt les expose avec un curseur chacun.

Découvrez le rendu des contrôles dans le [catalogue des composants Abstract Waves](@/design/abstract-waves-controls.md).

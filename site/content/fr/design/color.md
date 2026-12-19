---
title: Couleurs
summary: Les jetons de Colora, leurs valeurs claires et sombres, la hiérarchie et les thèmes.
order: 20
group: design-principles
guidelines: color
---
Veka colore tout avec **Colora**. On ne donne presque jamais une couleur en dur : on nomme un **jeton**, et Colora choisit la bonne valeur selon le thème et le mode clair ou sombre.

## Les jetons

Chaque jeton a une valeur claire et une valeur sombre. Les couleurs de base reprennent la palette système :

| Jeton | Clair | Sombre |
|---|---|---|
| `Blue` (et `Accent`, `Tint`) | `#007AFF` | `#0A84FF` |
| `Green` | `#34C759` | `#30D158` |
| `Orange` | `#FF9500` | `#FF9F0A` |
| `Red` | `#FF3B30` | `#FF453A` |
| `Yellow` | `#FFCC00` | `#FFD60A` |
| `Purple` | `#AF52DE` | `#BF5AF2` |
| `Teal` | `#30B0C7` | `#40C8E0` |
| `Gray` | `#8E8E93` | `#8E8E93` |

Les couleurs de rôle disent à quoi sert la couleur plutôt que son nom :

| Jeton | Rôle | Clair | Sombre |
|---|---|---|---|
| `WindowBackground` | fond de la fenêtre | `#F2F2F7` | `#1C1C1E` |
| `Background` | fond d'un contenu | `#FFFFFF` | `#000000` |
| `Foreground` | texte et icônes | `#000000` | `#FFFFFF` |
| `Separator` | filets | `#3C3C43` à 29 % | `#545458` à 60 % |
| `Selection` | sélection | `#007AFF` à 25 % | `#0A84FF` à 35 % |
| `Placeholder` | texte d'aide | `#3C3C43` à 30 % | `#EBEBF5` à 30 % |

Les contrôles ont aussi leurs jetons (`ButtonBackground`, `ToggleAccent`, `SliderKnob`…). Tant qu'aucun thème ne les change, ils renvoient à `Tint`.

```vk
ZStack {
    Rectangle()
        .fill(.WindowBackground)
    Circle()
        .fill(.Blue)
        .frame(28, 28)
}
```

> [!IMPORTANT]
> Un jeton qui n'existe pas s'affiche en **magenta**, avec un avertissement. C'est voulu : une faute de frappe se voit tout de suite.

## La hiérarchie du texte

Pour distinguer le principal du secondaire, ne changez pas de couleur : changez l'**opacité** d'un même jeton. Veka en propose quatre niveaux.

| Niveau | Opacité | Usage |
|---|---|---|
| `primary` | 100 % | le contenu |
| `secondary` | 60 % | les légendes, les sous-titres |
| `tertiary` | 30 % | les éléments discrets |
| `quaternary` | 18 % | les fonds très légers |

```rust
Text("Titre").foreground(Token::Foreground),
Text("Sous-titre").foreground(Token::Foreground.secondary()),
```

## Le bleu Veka et la couleur du système

Par défaut l'accent est le bleu du tableau ci-dessus. Une application peut prendre à la place la couleur d'accentuation choisie par l'utilisateur dans son système (jeton `SystemAccent`), ce qui la fait paraître plus native. Les matériaux comme Abstract Waves tirent leur spectre de l'accent.

## Les dégradés

Un dégradé est interpolé par défaut dans l'espace **Oklab**, qui évite les milieux boueux : un dégradé du bleu au vert reste net en son centre. Il en existe cinq sortes : linéaire, radial, elliptique, angulaire et maillé.

```vk
RoundedRectangle(24)
    .fill(LinearGradient([.Indigo, .Pink], from: .topLeading, to: .bottomTrailing))
    .frame(300, 120)
```

> [!TIP]
> Un dégradé de deux couleurs voisines (bleu et indigo, orange et rose) est presque toujours plus élégant qu'un arc-en-ciel. Gardez le dégradé pour un seul élément d'accent par écran.

## Vos propres couleurs : les thèmes

Un thème ne redéfinit que ce qui change, avec une valeur claire et une valeur sombre, et s'applique à une partie de l'arbre ou à toute la fenêtre.

```vk tab
theme Marque {
    Tint: #FF6A00 / #FF8A33
}
```

```rust tab
fn mon_theme() -> Theme {
    Theme::new("Marque")
        .color(Token::Tint, Color::hex(0xFF6A00), Color::hex(0xFF8A33))
        .metric("CornerRadius.Card", 20.0)
}
```

## Forcer clair ou sombre

Laissez le système décider. Si une partie de l'interface doit rester sombre (un lecteur vidéo, un éditeur de code), forcez-la seulement là avec `.color_scheme()`, et laissez le reste suivre l'utilisateur.

> [!WARNING]
> Ne forcez pas le mode d'une fenêtre entière sans raison : un utilisateur en mode sombre qui ouvre une application toute claire le remarque.

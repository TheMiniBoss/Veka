# TODO

## Pour finir l’étape 1
- [ ] Essayer la plateforme macOS sur le Mac mini M2 (fenêtre, Retina, clics, 0 % CPU au repos) et l’exemple C avec clang.
- [ ] Captures Windows et macOS dans `Docs/Screens/`.
- [x] Menu d’application minimal sur macOS (Quitter, ⌘Q).
- [ ] Ajouter `OFL.txt` dans `fonts/LTFlodeNeue/` (licence de la police).
- [ ] Choisir la licence de Veka.

## Juste après l’étape 1
- [x] Fenêtres `Chrome::Hidden` et `Chrome::Custom`, avec Snap Layouts sur Windows 11 (étape 2, essayé sur le PC).
- [ ] Étape 2 sur le Mac : `Hidden`, `Custom`, transparence, plein écran.
- [x] Fenêtre transparente : laisser passer les clics là où Veka ne dessine rien (région de fenêtre sur Windows,
  `ignoresMouseEvents` suivi au pointeur sur macOS, à essayer sur le Mac).
- [x] Clavier et focus (étape 9, PR T).
- [x] Saisie de texte : `TextField`, `SecureField`, IME, presse-papiers (étape 9, PR U).
- [ ] Champs : curseur qui clignote, double-clic pour un mot, IME TSF sur Windows.
- [ ] Touche physique (`code`) dans les événements clavier, si un jeu en a besoin.
- [ ] Un seul GPU partagé entre les fenêtres.

## Étape 3 (Colora)
- [x] PR G : `VekaPaint`, dégradés et thèmes en C ; peintures dans le schéma ; clair / sombre et accent de macOS.
- [ ] Colora sur le Mac : mode clair / sombre en direct, accent, exemples Rust et C.
- [ ] Constantes `VEKA_UNIT_*` de `veka.h` : littéraux composés du C99, à revoir pour les liaisons C++.
- [x] Hiérarchie (`secondary` 60 %…) : alphas compensés, le texte a le contraste d'un mélange en sRGB comme chez Apple.
- [x] `.preferred_color_scheme` : l'app impose clair ou sombre, la barre de titre suit (Windows et macOS).
- [ ] Texte en dégradé (aujourd'hui : couleur moyenne du dégradé).
- [x] Modes de fusion (étape 8).
- [ ] Images comme remplissage (avec la vue `Image`).

## Étape 4 (Anima)
- [x] PR I : timelines, `matched_geometry_effect`, `.on_animation_end`, interface C et exemple C, schéma,
  « réduire les animations » de l'OS.
- [x] macOS : relire « Réduire les animations » dès qu'il change.
- [ ] `matched_geometry_effect` : fondu croisé entre la source et la cible, espaces de noms ; aujourd'hui la
  vue liée doit être la racine de ce qui apparaît (sinon la transition de la racine s'ajoute).
- [ ] `.id()` dans le schéma (le C a `veka_id`, qui ne passe pas par le schéma).
- [ ] Pointeur : suivre `offset`, `scale_effect` et `rotation_effect` (aujourd'hui : zone du layout).
- [ ] Couleur du texte animée sans refaire son layout.
- [ ] Chiffres qui défilent (`content_transition`), morphing de formes.

## Étape 5 (le langage `.vk`)
- [x] PR J : parseur, imprimeur, interpréteur, `App::window_vk`, rechargement à chaud, exemples.
- [x] PR K : `@Param`, `@Slot`, `@Event` / `.on`, `import`, `model`, fonctions, maths, `random`, `@Clock`,
  timelines dans le fichier, interface C, feux d'artifice en `.vk`.
- [ ] `@Clock` : n'avancer que si la vue lit l'horloge (aujourd'hui : à chaque image).
- [ ] Plusieurs `@Slot` remplis par fermetures nommées (aujourd'hui : le premier par `{ … }`, les autres par
  `nom: Vue(…)`).
- [ ] Timelines et horloges retrouvées par nom au rechargement (aujourd'hui : relancées si leur liste change).
- [ ] Rechargement : surveiller le dossier (événements du système) plutôt que la date toutes les 250 ms.

## Étape 6 (Liquid Glass)
- [x] PR L : flou d'arrière-plan, verre dépoli, qualité et repli, schéma, `.vk` et C.
- [x] PR M : verre liquide (`glass`, `glass_group`, `liquid_distortion`), fonds du système, exemple `verre`
  complet en Rust, `.vk` et C.
- [ ] Verre qui gonfle à l'appui (Liquid Glass 26 / 27 sur iOS).
- [ ] Clics sur la forme fusionnée d'un `glass_group` (aujourd'hui : chaque vue garde sa boîte).
- [ ] Plus de 8 formes par groupe.
- [ ] Fonds du système : essayer la vibrancy sur le Mac (écrite, pas encore vue à l'écran).
- [ ] Teinte en dégradé (aujourd'hui : couleur moyenne de la peinture).
- [ ] Forme prise du fond ou du découpage de la vue (aujourd'hui : paramètre `shape`).
- [ ] Mesurer le coût GPU (requêtes de temps) et l'afficher dans l'exemple.

## Étape 7 (un `.vk` rapide)
- [x] PR N : cœur optimisé en debug, gains côté interface, allocations de l'interpréteur, mesure et `VEKA_STATS`.
- [x] PR O : caches par nœud (constantes, places des variables, schéma et fonctions résolus), fonctions pures
  mémorisées, allocations du layout et de la réconciliation.
- [ ] Traduction complète en fermetures (cible de départ : feux ≤ 1,5 ms en release), si le besoin s'en fait
  sentir : les feux tiennent déjà 60 images/s avec de la marge.
- [ ] Plus tard : ne pas réévaluer les sous-arbres qui ne lisent pas l'horloge.

## Étape 8 (modes de fusion)
- [x] PR P : calques, 21 modes, `blend_mode` et `compositing_group` en Rust et en `.vk`, exemple `fusion`.
- [x] PR Q : interface C (utilisable telle quelle en C++), exemple C. Le C# viendra avec ses liaisons (voir « Plus tard »).
- [ ] Calques à la taille du groupe (aujourd'hui : de la fenêtre, vidés en entier à chaque groupe).

## Veka Hub (`apps/hub/`, en `.vk`)
- [x] Barre latérale (recherche, `List` par thème), page d'une fiche (aperçu, réglages, code `.vk` modifiable),
  18 fiches, test sans fenêtre.
- [ ] Essais sur le PC et sur le Mac, captures.
- [ ] `veka-run` : prendre la taille, le titre et le fond (`backdrop: .mica`) d'une `window` du fichier pour la
  fenêtre principale (aujourd'hui : `--size` et `--title`).
- [ ] `.vk` : un enregistrement sur plusieurs lignes (aujourd'hui : `{ a: 1,` doit tenir sur la ligne de `{`),
  et `{}` pour un enregistrement vide.
- [ ] `.vk` : `theme` comme nom de champ d'un enregistrement (aujourd'hui : mot réservé).
- [ ] Un découpage (`.clipped()`) : l'aperçu passe par une `ScrollView` à la taille de la fiche pour ne pas
  déborder.
- [ ] `split` sur les textes.
- [ ] Les symboles (remis à plus tard), puis des icônes dans la barre latérale.
- [ ] Fiches à venir : chaque nouveau composant arrive avec la sienne.

## Plus tard
- [ ] Langage `.vk` : tout faire sans autre langage (maths, hasard, temps…).
- [ ] Liaisons C++, C#, Unreal, Unity sur `veka.h`.

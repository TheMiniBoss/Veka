# Étape 14 : les contrôles d'un éditeur

Statut : **validé** (2026-12-08). Choix 2 et 3 comme SwiftUI, le reste recommandé. Trois PR ; la PR 1 est faite.

## 1. Objectif

Veka a les contrôles d'une app (boutons, champs, listes, menus simples). Un éditeur de jeu ou d'outil en
demande davantage : des tableaux à colonnes, des champs nombre qu'on fait glisser, des menus complets, des
commandes grisées, ses propres polices. Cette étape ajoute ces contrôles, avec les noms de SwiftUI et d'AppKit
quand ils existent.

Manques de l'audit KrampusEngine couverts : **#10 à #21**, et le reste de **#14** (catalogue des touches).
Ce que l'audit range dans Veka mais qui reste à l'hôte : l'horloge (#22, l'hôte donne déjà l'heure) et la
logique d'un filtre de journal (#20, une simple recherche de texte).

## 2. Ce que ça ajoute, contrôle par contrôle

| # | Besoin | Proposé (Rust / `.vk`) | En C |
|---|---|---|---|
| 10 | Tableaux | `Table(rows, selection:) { TableColumn("Nom") { … } }` : en-tête figé, colonnes redimensionnables (largeur fixe, mini, maxi, extensible), lignes alternées, bordures, tri au clic sur l'en-tête, lignes paresseuses comme `List` | `veka_table`, `veka_table_column` |
| 11 | Menus complets | `Menu` imbriqué (sous-menus), `Toggle` dans un menu (coche), `Picker` dans un menu (choix unique), raccourci affiché à droite (`.keyboard_shortcut` le montre tout seul), `Section` et titres ; `context_menu` qui ne s'ouvre que sur le fond (`.context_menu(on: .background)`) | `veka_menu` accepte des menus, `veka_menu_toggle`, `veka_menu_picker` |
| 12 | Grisé | `.disabled(bool)` sur toute vue et tout sous-arbre : plus d'action, aspect grisé, **infobulle toujours visible** (étape 13) | `veka_disabled` |
| 13 | Champs nombre | Comme SwiftUI : `TextField("X", value: $x, format: .number)` (aussi `.number.precision(2)`, `.percent`) ; Entrée ou la perte du focus valide, une saisie invalide revient à la dernière valeur ; bornes en option ; `.onEditingChanged(début/fin)` pour **un seul undo par édition**. Un vecteur s'écrit avec plusieurs champs dans un `HStack` | `veka_number_field` |
| 14 | Touches | Catalogue des touches (nom stable, nom affiché selon le clavier et la plateforme), `.on_key_press(any)` qui reçoit n'importe quelle touche, et une vue `ShortcutRecorder` pour saisir un raccourci | `veka_key_name`, `veka_on_any_key`, `veka_shortcut_recorder` |
| 15 | Polices et taille du texte | Charger une police TTF/OTF (fichier ou octets), lui fusionner une police de symboles, `Font.custom(nom, size:)` ; taille du texte comme SwiftUI : `.dynamicTypeSize(.xLarge)` (de `.xSmall` à `.accessibility5`), qui agrandit les polices de style (`.body`, `.title`…), pas les marges | `veka_font_register`, `veka_font_custom`, `veka_dynamic_type_size` |
| 16 | Défilement | Position et taille du contenu lisibles (`.on_scroll_geometry_change`), et « rester en bas » d'une liste qui s'allonge (`.default_scroll_anchor(.bottom)`, comme une console) | `veka_on_scroll_geometry`, `veka_scroll_anchor` |
| 17 | Arbre | `OutlineGroup` avec sélection (simple ou multiple), **état ouvert/fermé par nœud** dans un état, et `reveal(id)` qui ouvre les parents et fait défiler jusqu'au nœud | `veka_outline_group` avec `selection` et `expanded`, `veka_reveal` |
| 18 | Presse-papiers | `Clipboard.read_text()`, `write_text()`, et des données typées (`krampus/actor`) en plus du texte | `veka_clipboard_get`, `veka_clipboard_set` |
| 19 | Couleur | `ColorPicker` avec saisie numérique (RGB, RGBA, HSV, hexadécimal, 0-1 ou 0-255) et aperçu de l'alpha sur damier | options de `veka_color_picker` |
| 20 | Champs texte | `.on_editing_changed` (fin d'édition aussi par clic ailleurs), sélection par le code (`select_all`, plage), tabulation dans `TextEditor` | `veka_on_editing_changed`, `veka_text_select` |
| 21 | Feuilles | `.interactive_dismiss_disabled()` : Échap et clic à côté ne ferment plus ; ou un rappel qui peut refuser la fermeture | `veka_dismiss_disabled`, `veka_on_dismiss_request` |

Tout arrive en même temps en Rust, en `.vk` (mêmes noms qu'en SwiftUI) et en C, avec le schéma et le MCP à jour.

## 3. Exemple et tests

- Exemple `inspecteur` en Rust, `.vk` et C : un faux inspecteur d'éditeur de jeu, avec un arbre (sélection,
  révélation), un tableau trié, des champs nombre, une couleur, un menu complet avec raccourcis,
  des commandes grisées avec leur infobulle, un réglage de taille du texte et une police chargée.
- Tests sans fenêtre pour chaque contrôle (clavier compris), et images de référence pour les nouveaux visuels.
- Essais sur le PC et sur le Mac (menus, polices, noms des touches selon le clavier).

## 4. Plan

- **PR 1, édition** : `.disabled`, champs nombre (`TextField(value:format:)`), fin d'édition et sélection des champs texte,
  couleur numérique, feuilles à fermeture contrôlée.
- **PR 2, structure** : `Table`, arbre avec sélection et révélation, défilement lisible et ancré en bas.
- **PR 3, menus, clavier et texte** : menus complets, catalogue des touches et enregistreur de raccourci,
  presse-papiers, polices et échelle, exemple `inspecteur`.

## 5. Hors de cette étape

- Docking : plugin `veka/dock`.
- Graphiques complets : plus tard.
- Relancer ensuite l'audit KrampusEngine : il ne devrait rester que #5 (docking).

## 6. Choix validés

1. Contenu : les 12 manques en une étape, en trois PR.
2. Champs nombre : comme SwiftUI, `TextField(value:format:)` (pas de champ à part qu'on fait glisser).
3. Taille : comme SwiftUI, la taille du texte (`dynamicTypeSize`), pas une échelle globale.
4. Tableaux : `Table` paresseux, avec tri et colonnes redimensionnables.
5. Polices : fichiers et octets, plus fusion d'une police de symboles.
6. Presse-papiers : texte et données typées.

## 6 bis. Ajouts de l'audit KrampusEngine n° 7 (validés)

- PR 3 : clic droit qui sélectionne et ouvre le menu (#16), étiquette près du curseur pendant un dépôt (#8),
  échantillon survolé de `Chart` avec infobulle (#14), composantes de couleur en ligne et aperçu de l'alpha en
  deux moitiés (#11).
- PR 4 : grille paresseuse `LazyVGrid` (#3), thème par états (#10), `.draggable` sur le champ nombre (glisser
  change la valeur, cliquer pour taper ; en plus du champ SwiftUI) (#4). La version 0.8.0 vient avec la PR 4.

## 6 ter. Ajouts de l'audit KrampusEngine n° 8 (dans la PR 4)

- #2 : poids des colonnes de `Table` (le Profiler, l'Input Mapping, les Raccourcis).
- #19 : annuler un glisser en cours avec Échap, ou par l'app (aperçu d'un asset glissé dans le Viewport).
- #8 : lire l'asset glissé à chaque déplacement, pour dessiner l'aperçu de pose.
- #16 : clic droit du Viewport qui sélectionne l'acteur sous le curseur avant d'ouvrir le menu.

## 7. Construit

### PR 1, édition

- `.disabled(bool)` (`DisabledPrim`) : le pointeur s'arrête sur la vue grisée (rien dedans ni derrière ne le
  reçoit) ; le clavier, le focus, Tab, les raccourcis, les dépôts et la saisie ignorent le sous-arbre ; un champ
  grisé pendant qu'il a le focus le perd. Le sous-arbre est dessiné à 40 % d'opacité. Les infobulles
  cherchent toujours sous le pointeur, donc elles restent.
- Champs nombre : `TextFieldValue(placeholder, State<T>, NumberFormat)` (T : f64, f32, i64, i32…),
  `value_field` pour une liaison quelconque. Le texte est un brouillon tant qu'on tape ; Entrée, un clic
  ailleurs ou Tab l'écrivent (bornes appliquées), un texte qui n'est pas un nombre et Échap rendent la dernière
  valeur. Virgule ou point, espaces ignorés, `%` permis.
- `Primitive::focus_changed` : la vue qui perd puis celle qui prend le focus. Les champs s'en servent pour
  écrire le brouillon et appeler `.on_editing_changed`.
- `.text_selection(Bind<Option<Range<usize>>>)` : la sélection en octets, lue après chaque événement et
  appliquée quand le code la change.
- `ColorPicker` : RGB ou HSB (sélecteur), champs nombre à côté des curseurs, champ hexadécimal (`#RGB`,
  `#RRGGBB`, `#RRGGBBAA`), damier sous la pastille, `.channel_range(Byte | Unit)`.
- `.interactive_dismiss_disabled(bool)` sur le contenu d'une feuille ou d'une bulle : Échap et le clic à côté
  sont ignorés.
- Tab dans `TextEditor` indentait déjà (étape 12).

### PR 2, structure

- `Table(rows, id, columns)` : un en-tête fixe, puis les lignes paresseuses d'une `List` (sélection simple ou
  multiple, clavier, lignes alternées par défaut). `TableColumn(titre, cellule)` avec `.width(n)` (fixe),
  `.width_range(min, idéale, max)` (la poignée entre deux titres la tire, curseur ↔), `.sort_by` ou
  `.sort_by_key` (un clic sur le titre trie, un second inverse, ▲ ou ▼). `.sort_order(Bind)` garde le tri dans
  l'app. La largeur se mesure depuis la poignée, qui suit la colonne : largeur dessinée + déplacement.
- `.alternating_row_backgrounds(bool)` pour toutes les listes du sous-arbre.
- `.vk` : `Table(données, selection:, id: .champ, alternatingRows:) { TableColumn("Nom", value: .nom)
  TableColumn("Taille", value: .taille) { f in … }.width(80) }` ; `value:` montre le champ et trie par lui.
  C : `veka_table(rows, columns, count, cell, compare, user, selection)`, une ligne est connue par son numéro.
- `OutlineGroup` : `.selection(…)` (l'arbre se montre alors dans une liste), `.expanded_items(Bind<HashSet<Key>>)`
  (les nœuds ouverts gardés par l'app) et `.reveal(Bind<Option<Key>>)` (ouvre les parents, fait défiler, puis
  remet `None`). `.vk` : `selection:`, `expanded: $ouverts` (un tableau) et `reveal: $cible`. C :
  `veka_outline_group_ex(…, selection, expanded, reveal)`, `expanded` un tableau de booléens.
- `.on_scroll_geometry_change(f)` sur une `ScrollView` ou une `List` : décalage, taille du contenu et de la
  vue (`ScrollGeometry`), envoyés quand ils changent. `.vk` `.onScrollGeometryChange { g in … }`
  (`g.offsetY`, `g.contentHeight`, `g.atBottom`…), C `veka_on_scroll_geometry`.
- `.default_scroll_anchor(UnitPoint::BOTTOM)` : la vue commence en bas et y reste quand le contenu s'allonge
  tant qu'elle y était (`.vk` `.defaultScrollAnchor(.bottom)`, C `veka_default_scroll_anchor(el, x, y)`).

### PR 3, menus, clavier, presse-papiers, polices

- Menus complets : `Menu` dans un `Menu` ouvre un sous-menu sur le côté au survol ; `Toggle` donne une ligne
  cochée, `Picker` un sous-menu de choix cochés, `Section!["Titre"; …]` un groupe titré sous un filet ; le
  raccourci d'un bouton (`.keyboard_shortcut`) s'affiche à droite (`⇧⌘S` sur Mac, `Ctrl+Shift+S` ailleurs) et
  marche menu fermé. `.vk` : `Menu`, `Toggle`, `Picker`, `Section` dans le menu ; C : `veka_menu`,
  `veka_toggle`, `veka_picker`, `veka_section`.
- Menu contextuel : un clic droit part de la vue la plus profonde sous le pointeur ; sur une ligne de
  `List`, il choisit d'abord la ligne si elle ne l'est pas (#16). `.context_menu_on(ContextMenuTarget::Background,
  …)` ne s'ouvre que sur le fond de la liste (`.vk` `.contextMenu(on: .background)`, C
  `veka_context_menu_on`). `RowContext` dit sur quelle ligne le menu s'est ouvert.
- Clavier : `Key::catalog()` (les touches nommées et F1 à F24), `Key::id`, `Key::label(mac)`,
  `shortcut_label`, `shortcut_id` / `parse_shortcut_id` (`"ctrl+shift+s"`). `ShortcutRecorder(Bind<Shortcut>)`
  enregistre un raccourci (Ctrl, ⌘ ou Alt, ou une touche F ; Échap abandonne, Retour arrière efface).
  `.vk` : `.onKeyPress { press in }` sans touche reçoit toutes les touches (`press.key`, `press.shortcut`,
  `press.label`…), `ShortcutRecorder($texte)` ; C : `veka_on_any_key`, `veka_key_label`,
  `veka_shortcut_recorder`.
- Presse-papiers : texte et données typées (`write_clipboard(ClipboardContent::text("Lampe").with_data(
  "krampus/actor", octets))`, `clipboard_data(kind)`, `clipboard_has(kind)`) ; les données restent valables
  tant que le texte du système n'a pas changé. `.vk` : `clipboardText()`, `setClipboardText(t)`,
  `setClipboard(text:, kind:, data:)`, `clipboardData(kind)`, `clipboardHas(kind)` ; C :
  `veka_clipboard_text`, `veka_clipboard_set_text`, `veka_clipboard_set`, `veka_clipboard_data`.
- Polices : `register_font(octets)` et `register_font_file(chemin)` rendent les familles ajoutées ;
  `Font::custom("Inter", 17)` ; `merge_font(famille)` comble les glyphes manquants de toutes les polices
  (emoji, symboles). `.vk` : `registerFont("Inter.ttf")`, `mergeFont(…)`, `.font(custom: famille, size: 17)` ;
  C : `veka_font_register_file`, `veka_font_register`, `veka_font_merge`, `veka_font_custom`.
- Taille du texte : `.dynamic_type_size(DynamicTypeSize::XLarge)` (de `XSmall` à `Accessibility5`, `.body` de
  14 à 53 points) ; les styles et les polices custom suivent, pas `Font::System`. `.vk`
  `.dynamicTypeSize(.xLarge)`, C `veka_dynamic_type_size`.
- Dépôt (#8) : `.drop_hint(|items, lieu| …)` montre une étiquette près du curseur pendant qu'un glisser est
  sur la cible (`DropHint::Label("Attacher Lampe à Pièce")`), ou la raison d'un refus en rouge
  (`DropHint::Refused(…)`, qui refuse aussi le dépôt). `.vk` `.dropHint { items, location in "…" }` ou
  `.refused("…")` ; C `veka_drop_hint`.
- `Chart` (#14) : l'échantillon sous le pointeur est marqué (trait, points) avec ses valeurs dans une
  infobulle ; `.x_selection(Bind<Option<usize>>)` comme `chartXSelection`, `.sample_label(|i| …)`,
  `.hover_tooltip(false)`. `.vk` `Chart(…, selection: $survol, tooltip: true)` (-1 : aucun) ; C
  `veka_chart_ex(…, selection, tooltip)`.
- `ColorPicker` (#11) : `.inline_components(true)` met les champs R, V, B, A dans la ligne à côté de la
  pastille (pour un inspecteur) ; la pastille montre la couleur opaque à gauche et avec son alpha sur le damier
  à droite. `.vk` `ColorPicker(…, inline: true)`, C `veka_color_picker_inline`.
- Exemple `inspecteur` en Rust, `.vk` et C : le même dessin en Rust et en `.vk` (testé).

### PR 4, grille, thème par états, champ nombre glissable

- `LazyVGrid(colonnes, cases)` comme celle de SwiftUI : `GridItem::fixed(w)`, `GridItem::flexible()` (et
  `flexible_range`), `GridItem::adaptive(min)` (autant de colonnes que la place permet). Seules les lignes
  proches de la vue qui défile sont construites ; la grille suit la largeur. `.spacing` (entre les lignes),
  `.column_spacing`, `.alignment`. `grid_column_widths` donne les largeurs. `.vk` :
  `LazyVGrid(adaptive: 80) { ForEach(…) { … } }` ou `LazyVGrid(columns: [120, .flexible, .flexible])` ;
  C : `veka_lazy_vgrid(colonnes, n, spacing, column_spacing, items, count)` avec `VekaGridItem`.
- Thème par états (#10) : un thème donne à un jeton de contrôle une couleur par état, avec le suffixe
  `.Hovered`, `.Pressed`, `.Focused` ou `.Disabled` (`ButtonAccent.Hovered: #FF0000` en `.vk`,
  `Theme::state_color(Token::ButtonAccent, ControlState::Hovered, clair, sombre)` en Rust,
  `veka_theme_set_color(t, "ButtonAccent.Hovered", …)` en C). Le jeton suit la chaîne des jetons de contrôle
  (`ButtonAccent` → `ThemeAccent` → `Tint`) tant que le thème ne fixe pas le jeton lui-même ; sans couleur
  d'état, le contrôle garde son ombrage. Boutons, interrupteurs, curseurs et champs de texte.
- Champ nombre glissable (#4) : `NumberFormat::…draggable(pas)` : glisser sur le champ sur le côté change la
  valeur de `pas` par point (Maj : ×10, Alt : ×0,1), dans la plage et à la précision du format ; un clic sans
  glisser donne le focus pour taper ; le curseur est ↔. `.vk` `TextField("X", value: $x, dragStep: 0.1)`,
  C `format.drag_step`.
- Poids des colonnes (#2 du 8e audit) : `TableColumn::weight(w)` étire la colonne ; les colonnes étirées se
  partagent la largeur que laissent les colonnes fixes selon leur poids, chacune au moins à son minimum
  (`width_range`, 40 par défaut). Tirer le bord d'une colonne étirée change son poids. Sans aucun poids, la
  dernière colonne s'étire comme avant. `table_column_widths` donne les largeurs. `.vk`
  `TableColumn("Nom", value: .nom).weight(2)`, C `VekaTableColumn.weight` (0 : aucun).
- Annuler un glisser (#19) : Échap arrête le glisser en cours avant toute autre chose ; rien n'est déposé et
  la destination sous le pointeur reçoit `targeted(false)`. L'app le fait aussi avec `cancel_drag()` (depuis
  une action ou un rappel, effet à la fin de l'événement), `Surface::cancel_drag()` ; `Surface::is_dragging()`.
  `.vk` `cancelDrag()`, C `veka_drag_cancel()`.
- Lire le contenu glissé (#8) : `.on_drop_move(|items, lieu| …)` après `.drop_destination`, appelé à chaque
  déplacement d'un glisser que la destination prend, avec les éléments (sorte et octets) et le lieu dans la
  vue, comme `dropUpdated` du `DropDelegate` de SwiftUI. `.vk` `.onDropMove { items, location in … }`, C
  `veka_on_drop_move(el, f, user)` (même rappel que le dépôt).
- Clic droit qui sélectionne (#16) : `.on_right_click(|lieu| …)` à l'intérieur de `.context_menu` est appelé
  au clic droit, avant que le menu s'ouvre ; le menu se construit ensuite avec la sélection à jour.
  `.vk` `.onRightClick { location in … }`, C `veka_on_right_click(el, f, user)`.

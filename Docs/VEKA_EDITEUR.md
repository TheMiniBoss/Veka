# Éditeur Veka (« Xcode pour Veka »)

Statut : **validé** par TheMiniBoss (conception du 2026-12-04). Écrit uniquement en `.vk` ; chaque manque du `.vk` devient une PR séparée.

## Objectif
Créer, ouvrir et modifier des projets `.veka`, avec le code à gauche et un aperçu vivant et cliquable à droite, un
explorateur de solution, les ressources du projet (images, audio, vidéo, icônes, couleurs, accent), puis l'export par
plateforme. Plus accessible qu'Xcode pour un débutant. Version 2.0 : faire des apps sans coder.

## Le projet `.veka`
```
Windows / Linux                    macOS
MonApp/                            MonApp.veka/   (paquet)
├─ MonApp.veka  ← double-clic      ├─ projet.veka
├─ Sources/                        ├─ Sources/
└─ Ressources/                     └─ Ressources/
   Images/ Audio/ Video/ Icones/ Polices/
```
Le manifeste est un enregistrement `.vk` (crate `veka-project`) : `nom`, `id`, `version`, `entree`, `vue`,
`fenetre { titre, largeur, hauteur }`, `plateformes` (`windows`, `macos`, `web`), `icone`, `couleurs`.

## Organisation de l'éditeur
Explorateur (arbre) | code | aperçu en direct (`VkPreview`) ; erreurs en français sous le code ; barre : Nouveau, Ouvrir,
Enregistrer, Lancer, Exporter ; projet modèle « Bonjour » à la création.

## Export
Natif : lanceur Veka précompilé + `.vk` + ressources + icône, empaquetés en `.exe` + dossier ou `.app`
(aucune compilation Rust chez l'utilisateur). Web : en attente de la conversion `.vk` → HTML/CSS/JS ; l'éditeur
prévoit la case « Web » grisée et un point d'accroche `export_web(projet)`.

## Cœur partagé avec le MCP
Crate `veka-tooling` (créé par le fil du MCP) : `components()`, `check()`, `render()`, puis `check_project()`
qui s'appuie sur `veka-project`.

## Ce qui manque dans `.vk` (une PR chacun, dans cet ordre)
1. Fichiers et chemins (lire, écrire, créer, renommer, supprimer, lister, surveiller).
2. Dialogues système (Ouvrir, Enregistrer, choisir un dossier).
3. Actions natives (export et empaquetage, lancer l'app du projet).
4. Vues : `NavigationSplitView` et séparateurs, `TabView`, `OutlineGroup`, menus et barre d'outils, `sheet`, `ColorPicker`.
5. Glisser-déposer de fichiers.
6. `Image`, audio, vidéo.

## Plan des PR
1. **Format `.veka`** (`veka-project`) ← cette PR. Au passage : les enregistrements `{ … }` multilignes se lisent.
2. Manques `.vk` 1 à 3.
3. L'éditeur : ouvrir, créer, enregistrer, explorateur, code et aperçu.
4. Ressources, couleurs et accent, icône.
5. Export Windows et macOS.
6. Doc intégrée, projet modèle, associations `.veka` (registre Windows, paquet macOS).

## État
- PR 1 (#34) : format `.veka` (`veka-project`).
- PR 2 : fichiers et chemins dans `.vk`. Chemins purs dans le cœur (`joinPath`, `fileName`, `fileStem`,
  `fileExtension`, `parentPath`) ; fonctions système fournies par l'hôte (trait `System` de `veka-lang`,
  implémenté par `veka-system::FsSystem`) : `readFile`, `writeFile`, `listDir` (→ `name`, `path`, `isDir`),
  `createDir`, `removePath`, `renamePath`, `fileExists`, `isDirectory`, `fileSize`. Sans hôte, l'appel donne une
  erreur claire. 
  Surveillance de dossier : plus tard, avec le rechargement par événements du système.
- PR 3 : dialogues du système dans `.vk` : `openFileDialog(["vk"])`, `saveFileDialog("Nom.vk", ["vk"])`,
  `chooseFolderDialog()` ; chemin choisi ou `""` si l'on annule. Windows : `IFileOpenDialog` / `IFileSaveDialog`
  (COM) ; macOS : `NSOpenPanel` / `NSSavePanel`. Trait `Dialogs` de `veka-system`, branché par `veka-app`.
  Exemple : `cargo run --example vk -- fichiers`.
- PR 4 : première version de l'éditeur, `apps/editor/editor.vk` (`cargo run -p veka-run -- apps/editor/editor.vk
  --size 1280x780`) : nouveau projet (nom + dossier), ouvrir un `.veka`, liste des sources, nouveau fichier ou dossier,
  ressources listées, code coloré, aperçu en direct cliquable (clair ou sombre), enregistrer (⌘S / Ctrl+S, et avant
  de changer de fichier). `openProject(chemin)` et `createProject(dossier, nom)` dans `.vk` (via `veka-project`).
  `VkPreview` : `folder:` (les imports du projet affiché) et `view` facultatif (`App`, sinon la dernière vue).
  Depuis 0.65 : `window: true` ou `window: "Main"`, `platform:` et `size: $taille` montrent l'app dans sa fenêtre
  (barre du système de la plateforme, poignée de redimensionnement).
  Testé sans fenêtre (créer, rouvrir, enregistrer).
- PR 5 : panneaux redimensionnables (`HSplitView`) et arbre repliable des sources et des ressources (`OutlineGroup`) ; `fileTree(dossier)` dans `.vk` (`{ id, name, path, isDir, children }`).
- PR 6 : l'éditeur en exécutable autonome (conception : `VEKA_INSTALLER.md` du projet). Crate `veka-editor`,
  binaire `VekaEditor` : `editeur.vk` embarqué (`App::window_vk_source`), pas de console sur Windows, icône
  provisoire. macOS : `cargo xtask bundle [--universal]` → `target/package/VekaEditor.app`, qui déclare le type
  « Veka Project » (paquet `.veka`, `com.theminiboss.veka.project`). Les fichiers à ouvrir arrivent dans
  `launchFiles()` : arguments sur Windows, `application:openURLs:` sur macOS (aussi quand l'app tourne déjà ; la
  liste grandit et les vues sont ré-évaluées). Reste à brancher `editeur.vk` sur `launchFiles()`.
- PR 6 : menu contextuel de l'arbre (Dupliquer, Supprimer ; le fichier d'entrée et les dossiers sont protégés) et onglets Aperçu / Projet (infos du manifeste, l'ouvrir pour le modifier).
- PR 7 : l'éditeur ouvre tout seul le projet reçu du système (`launchFiles()`, au lancement par `.onAppear`, puis par `.onChange`). Correctif du langage : un appel système (`readFile("x")`, `launchFiles()`…) n'est plus mis en cache comme une constante.
- PR 8 : corrections après l'essai sur le Mac (indentation et Tab, couleurs du code, aperçu sombre, feuille « Nouveau projet », confirmation de suppression, arbre avec icônes, dialogues titrés et en français, premier plan au double-clic).
- PR 9 : fermer la fenêtre avec des changements ouvre la feuille « Enregistrer / Ne pas enregistrer / Annuler » (`.onCloseRequest`) ; « Dupliquer » crée `EcranCopie.vk` et renomme sa vue.
- Plugin panels, step 1 (0.55.0): one undo history per open file, kept after saving, and also taken from the
  preview (`.windowUndo()`); a change of the code made elsewhere (a completion, a plugin's edit) is one step.
- Plugin panels, step 2 (0.56.0): the shared selection. The view declared where the cursor is is outlined in
  the preview; with « Select views » on, a click in the preview selects that view in the code instead of using
  it (`.sourcePicker(picking:selected:) { place in … }`). `vkDeclarations(code)` lists the views written in a
  file (`{ name, start, end, line, column }`, bytes from the name to the end of the modifiers) and
  `vkDeclarationAt(code, offset)` / `vkDeclarationAt(code, line, column)` find one.
- Plugin panels, step 3 (0.57.0): plugin interface 1.5 (see `PLUGINS.md`, « Panels in Veka Editor »); the code
  view publishes the document with `.editorDocument(text:selection:path:project:)`.
- Plugin panels, step 4 (0.58.0): the panels show in the editor when the open file uses an active plugin loaded for the current project
  (`pluginPanels(code, root)`, `PluginView(name:)`): `center` and `right` as tabs beside Preview, Project and Library,
  `left` under the explorer, `bottom` under the code. Deactivation hides panels immediately.
  Restarting the editor unloads the library. Switching projects hides panels from the previous project.
- Veka Editor 2.0, PR 1 (0.63.0): the edit engine of the Design mode (see `VEKA_EDITOR_V2.md`, section 8).
  `vkSetArgument`, `vkInsertChild`, `vkRemove`, `vkDuplicate`, `vkMove`, `vkSetModifier`, `vkRemoveModifier` and
  `vkAddState` rewrite one declaration and return `{ ok, code, id }`; `vkArgument` and `vkModifiers` read one.
- Veka Editor 2.0, PR 2 (0.64.0): the modes Design, Side by side and Code (toolbar, Command 1/2/3), remembered per
  project in `.veka-editor` at its root (new projects open in Design, older ones in Code). In Design and Side by side
  the canvas selects views and edits them (Select parent, Move up/down, Duplicate, Delete, with shortcuts), previews
  phone, tablet or window sizes, and stops with a banner while the code has an error (`vkErrors(code)`). Declarations
  of `vkDeclarations` also give `parent` and `index`. Guidelines: `designing-in-veka-editor.md`.
- Veka Editor 2.0, PR 3 (0.67.0): in Design and Side by side, the leading panel shows the **Outline** (the views of
  the file, nested, a click selects one), the **Library** (20 views in 5 groups, searchable; a click inserts one with
  a conforming default, and a `@State` for a control) and the files. Declarations give their `view`.
- Veka Editor 2.0, PR 4 (0.69.0): the **Inspector** (`.inspector`, open by itself in Design, ⌘⌥I) edits the selected
  view: its own arguments from the schema (`vkComponent(name)`), padding and frame, font, color, background, corner
  radius, opacity, accessibility label and hint, tokens first with **Custom…**, and lists the other modifiers with
  **Remove**. Only literals are edited (`vkLiteral(code)`, `vkQuote(text)`); `vkArgument` and `vkSetArgument` take
  `""` for the first unlabeled argument.
- Veka Editor 2.0, PR 5 (0.71.0): **Data** under the Outline lists the screen's `@State` values (`vkStates(code,
  view)`) and **Add value…** writes one; the Inspector's **Value** binds a control to one (`$name`) and its
  **Behavior** edits a Button's action as steps (`vkAction(code, id)`, `vkSetAction(code, id, lines)`,
  `vkStep(line)`): set, add, switch, go to a page, go back, open a link, and custom code kept as written. MCP:
  `design_edit` `set_action`.
- Veka Editor 2.0, PR 6 (0.72.0): **New screen…** above the Outline writes `Sources/<Name>.vk` from one of 7
  templates (Blank, List, Detail, Form, Settings, Empty state, Sign in) that follow the Guidelines, and opens it.
- Veka Editor 2.0, PR 7 (0.74.0): drag and drop. Library rows drag onto the canvas (`.onSourceDrop`, before, after or
  inside the view under the pointer); Outline rows drag onto another row (inside a container, else after it) or
  onto the canvas (`vkMove`). A click on a Library item and a drop share one insertion (`libraryRequest`).
- Veka Editor 2.0, PR 8 (0.75.0): navigation between screens. **Screen link** in the Library writes
  `NavigationLink("Open", value: "")`; **Opens** in the Inspector picks one of the screens (the `.vk` files at the top
  of `Sources`). The Behavior step **Go to a screen** writes `path.append("Name")`, on the entry screen only. Both go
  through `screenRequest`, then `vkRouteScreen(code, view, screen, file, id)` prepares the entry view (written to its
  file when another file is open): `import`, `@State var path: [String] = []`, `NavigationStack(path: $path)` and a
  branch in `.navigationDestination(for: String.self)`. MCP: `design_edit` `route_screen`.
- Suggestion list at the caret (0.83.0): `design.suggestions` (veka-editor's `assistance.rs`, up to 12, each with
  its `kind`) shows in an `.overlay` of the whole window (0.118.5), so that the preview neither cuts nor covers it,
  placed with `.position` from `.onCursorChange` (`caret`), the frames of the editor, of the visible code and of
  the window (`.onGeometryChange`), above the caret when there's no room below and always inside the window. While it is open
  (`completionActive`), `input.rs` turns Tab and Return into Ctrl/⌘+J (Accept suggestion), ↓ ↑ into ⌘⌥⇧N / ⌘⌥⇧P
  (Next, Previous) and Escape into ⌘⌥⇧K (Close), letters TextEditor leaves to the menus. Ctrl+Space (Show
  suggestions) passes `force` to `designCheck`. `veka_tooling::complete` reads the file once per line being typed
  (the line left empty, cached by hash).
- Snippets (0.84.0): `veka_tooling::complete` adds snippets (kind `Snippet`) where a view or a statement starts
  (button, text, vstack, hstack, zstack, list, foreach, if, ifelse, nav, toggle, textfield, state) and at the top
  level (view, func, import, window); `expand_snippet` reads their fields (`${1:Title}`, `$0`). A suggestion
  carries its first field as `selection` and the others as `stops`, distances in bytes from the end of the code
  (`design.length`), which typing in a field doesn't change. While `snippetStops` holds fields and the list is
  closed (`snippetActive`), `input.rs` turns Tab into ⌘⌥⇧L (Next field) and Escape into ⌘⌥⇧K.
- Context and fuzzy matching (0.85.0): `veka_tooling::fuzzy_score` (starts with 4, initials 3, holds 2, letters in
  order 1) ranks the list; `assistance.rs` counts the suggestions accepted (the next text equals one item's `text`)
  and puts them first among equal matches. `complete` knows closure parameters (`{ item in`), the fields of a
  `@State` record after `name.`, those of a `ForEach(items) { item in` item, the views of imported files (read by
  `Assistance::import`, cached until their date changes) and the colors for a color or paint parameter.
- Suggestions of the packages (0.118.5): `veka_tooling::Packages` holds what the project's plugins (`views` and
  `signatures` of `plugin.vk`, and the functions a loaded one registered) and add-ons (the views of their entry)
  bring; `complete_in` suggests it. `Assistance` reads it once per file, and again when the manifest or
  `veka.lock` changes. A `Completion` with `import` (a view of an add-on not imported yet) writes the import too.
- The list and the pointer (0.119.3): a press on the list takes the focus from the code, so `listPressed` keeps the
  list until the release. The caret is kept from the corner of the whole code (`caret`), and the code is 40 points
  wider than its longest line, so that a new letter never wraps before the next frame.
- Window preview (0.66.0): in every mode the preview shows the app in its window (`VkPreview(window: true,
  platform:, size: $previewSize)`): title bar and buttons of this computer, Windows or macOS (Platform picker), or
  the app's own chrome; the Size picker (Window, Phone, Tablet) and the window's resize handle set its size.
  A window that gives no size is no larger than the canvas (`fit:`, 0.124.3); any other scrolls.
- Preview state (0.113.12): the previewed app keeps its values while the editor's layout changes. The canvas
  column and the preview carry an `.id`, and `VkPreview(document: file)` starts another file fresh. Run and Stop
  start the app again. In Code the canvas is only hidden (a pane of width 0, which `HSplitView` hides with its
  handle), so that the values are still there on the way back.
- View on the canvas (0.113.14): the start view in the entry file, else the view named after the file, else the last
  one. A menu above the canvas picks another view of the file. Behind an error, `VkPreview` dims the last preview
  that worked, not its error banner.
- Quick Help (0.104.0): `.onOptionClick { c in }` on a TextEditor (Option click, Alt on Windows; the cursor
  doesn't move) gives the place clicked, and `docsQuickHelp(code, offset)` (veka-docs' `quick_help.rs`) the page
  of the name there. The card is in an overlay of the TextEditor, above the place when there's no room below.
  The inspector's Quick Help tab shows the same summary for the selected view, and `showDocumentation(id)` turns
  the Documentation window to its page.
- Free values (0.122.0): each number of the Inspector has a slider, a field and its tokens as shortcuts
  (`NumberSetting`), each color a picker, a gradient and its tokens (`ColorSetting`). They write a part of a modifier:
  `vkPart(arguments, label)`, `vkWithPart(arguments, label, value)`, `vkNumberOf(code, family)` (the number a token
  stands for), `vkNumberCode(x)`, `vkPaint(code)` (`{ kind, first, second, angle }`) and
  `vkGradientCode(first, second, angle)`. The rows the view has when it is picked come first, and none moves while it
  is changed. The editor leaves out the findings on a distance, a radius, a size or a color that no token writes;
  `veka check --design` still lists them.

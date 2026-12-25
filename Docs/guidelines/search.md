# Search

### VG-SEARCH-01 (should) State the scope of the search.

Place `.searchable` near the collection it filters. “Search this folder” and “Search all projects” describe different result sets. Keep active filters visible while typing. A scope switch should preserve the query.

### VG-SEARCH-02 (must) Keep the query and the route back to the results.

On opening search, focus the field. Let people move through suggestions with the keyboard. Make the current suggestion distinct from the committed result. A completion fills the query. A destination opens the item. Label the two clearly if both appear together.

When a result opens, remember the selected row and scroll position. Back restores both. Escape dismisses the active suggestion or panel first. Clearing a query restores the unfiltered collection. Closing a search panel returns focus to the control that opened it.

### VG-SEARCH-03 (should) Give a specific way out of an empty result.

For “No projects match ‘winter’ in Favorites”, offer “Search all projects” or “Clear filters”. Keep “winter” available to edit. If the search service fails, say so and offer Retry. Only show “No results” after the current query has completed. Ignore late responses to an older query.

### VG-SEARCH-04 (should) Show completions at the caret, and let the keyboard drive them.

When a text field or a code editor suggests how to finish what is being typed, open the list right under the
caret (above it when there's no room below), not in a far panel, so the eyes stay on the text. Draw it over
everything around the field, whole: a pane beside the text never cuts it, and near an edge it moves back inside the
window. Filter it at each
key and keep it short (about eight rows, scrolling for more), each row with what it is (a symbol or a kind), its
name, and its type or detail; show the chosen row's explanation in the list. ↑ and ↓ choose, Tab or Return
accepts, Escape closes it until the text changes, and a shortcut (Ctrl+Space in Veka Editor) opens it before a
word is typed. Don't open it when the word is already complete, so Return still starts a new line. A snippet
(a block such as a button and its action) writes its code with fields to fill in, the first one selected: Tab goes
to the next field, the last one is where the caret ends, and Escape leaves the fields as they are. Match loosely
(the initials `fs` find `foregroundStyle`, letters in order are enough) but rank what starts with the typed text
first, then what people accepted most often; know the context (the fields of a record value after its name and a
dot, the item of a `ForEach`, the views of imported files, those the plugins and add-ons of the project bring, only colors where a color goes, semantic colors first). Answer each key
before the next frame: read the file once per line being typed, not once per key.

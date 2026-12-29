# Typography

### VG-TYPE-01 (should) Choose a text role before choosing a size.

Use LargeTitle for the screen name, Headline for a group and Body for reading. Let the existing Font roles respond to the reader's text size setting.

One text of a screen can be far larger than the roles: the figure or the sentence people came for, from 40 to 112 points (`.font(size: 76)`), in `.semibold`. Use it once ([VG-MODERN-01](modern-apps.md)).

Use `.monospaced()` for code: Veka's apps set it in the system's monospaced font, and `set_monospace_font` picks another. Use `.numeric()` for counters and aligned amounts. It selects the configured monospaced family for the whole run, so keep units and prose in a separate label when they should remain proportional.

## Choosing a style

These are the base sizes at the default text scale. Body is the default. Headline uses semibold weight. The other roles use regular weight.

| .vk role | Points | Typical use |
| --- | ---: | --- |
| `largeTitle` | 34 | Name of a top-level screen |
| `title` | 28 | Page title |
| `title2` | 22 | Major section |
| `title3` | 20 | Subsection |
| `headline` | 17 | Name of a row or group |
| `body` | 17 | Instructions and reading text |
| `callout` | 16 | Short highlighted note |
| `subheadline` | 15 | Supporting line under a heading |
| `footnote` | 13 | Extra detail about a setting |
| `caption` | 12 | Description of an image |
| `caption2` | 11 | Compact supplementary metadata |

### VG-TYPE-02 (should) Limit a view to three levels of text hierarchy.

The one giant text of a screen (VG-TYPE-01) comes on top of these three levels. For a recent projects screen, try a title, body text for project names and secondary captions for dates. Place the dates on a common edge. Before adding another size or weight, try grouping related rows more closely.

### VG-TYPE-03 (must) Preserve meaning when text grows.

Let instructions wrap and keep the beginning of each line aligned. Reserve single-line truncation for values people can inspect in full elsewhere. Check long file names with the same prefix. Keep enough of the extension or parent folder visible to tell them apart.

### VG-TYPE-04 (should) Check translated screens in the scripts they will show.

Veka draws text in its own font, or in the one you register. On Windows and macOS, the system's fonts take over only for the characters that font lacks: Arabic, Hebrew, Chinese, Japanese, Korean, emoji and symbols such as ⌘ or ✓. There is nothing to set up, and a system font is not picked by its name. To use a font of your own for missing characters, register it with `register_font_file` and merge it with `merge_font`: it then comes before the system's.

These scripts have their own heights and widths, and the fonts differ between Windows and macOS. Try line breaks and truncation with real text on both, and check the right-to-left layout in Arabic and Hebrew. Keep the meaning in words: an emoji looks different on each system and should not be the only name of a command.

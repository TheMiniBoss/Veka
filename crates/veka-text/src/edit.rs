//! Un texte qu'on édite (étape 9) : curseur, sélection, composition IME, avec le `PlainEditor` de Parley.
//! Le champ de texte de l'interface (`TextField`) n'en voit que [`EditBuffer`] et [`EditOp`].

use std::ops::Range;
use std::rc::Rc;

use parley::{FontWeight, PlainEditor, StyleProperty};
use veka_foundation::{Color, Point, Rect, Size};

use crate::{TextLayout, TextStyle, TextSystem, convert};

/// Le caractère qui cache le texte d'un champ secret.
const BULLET: char = '•';

/// Une modification ou un déplacement dans un [`EditBuffer`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EditOp<'a> {
    /// Écrit à la place de la sélection.
    Insert(&'a str),
    /// Efface le caractère avant le curseur (ou la sélection).
    Backspace,
    /// Efface le caractère après le curseur (ou la sélection).
    Delete,
    /// Efface le mot avant le curseur.
    BackspaceWord,
    /// Efface le mot après le curseur.
    DeleteWord,
    /// Un caractère (ou un mot) à gauche ; `select` étend la sélection.
    Left {
        select: bool,
        word: bool,
    },
    Right {
        select: bool,
        word: bool,
    },
    /// Début et fin du texte.
    Home {
        select: bool,
    },
    End {
        select: bool,
    },
    /// Début et fin de la ligne affichée (texte sur plusieurs lignes).
    LineStart {
        select: bool,
    },
    LineEnd {
        select: bool,
    },
    /// La ligne du dessus ou du dessous, à la même place.
    Up {
        select: bool,
    },
    Down {
        select: bool,
    },
    SelectAll,
    /// Sélectionne une plage d'octets du texte (vide : y place le curseur).
    Select {
        start: usize,
        end: usize,
    },
    /// Place le curseur au point (coordonnées du texte, depuis son coin haut-gauche).
    MoveTo(Point),
    /// Étend la sélection jusqu'au point (glisser, Maj+clic).
    ExtendTo(Point),
    /// Sélectionne le mot sous le point (double-clic).
    SelectWordAt(Point),
    /// Texte en cours de composition (IME), avec la place du curseur dedans (octets).
    Compose {
        text: &'a str,
        cursor: Option<(usize, usize)>,
    },
    /// La composition est validée telle quelle.
    FinishCompose,
    /// La composition est abandonnée.
    ClearCompose,
}

impl EditOp<'_> {
    /// L'opération change le texte (une lecture seule l'ignore).
    pub fn modifies(&self) -> bool {
        matches!(
            self,
            EditOp::Insert(_)
                | EditOp::Backspace
                | EditOp::Delete
                | EditOp::BackspaceWord
                | EditOp::DeleteWord
                | EditOp::Compose { .. }
                | EditOp::FinishCompose
        )
    }
}

/// Ce qu'il faut pour dessiner un [`EditBuffer`], en coordonnées du texte.
#[derive(Clone, Debug, Default)]
pub struct EditView {
    /// Shared with the buffer: kept while the text, its width, style and colors stay the same (moving
    /// the caret lays nothing out again).
    pub layout: Rc<TextLayout>,
    /// There is no text (the layout may have no glyphs although there is: only the lines in view get them).
    pub empty: bool,
    /// Le curseur (barre fine), s'il est visible.
    pub cursor: Option<Rect>,
    /// Les rectangles de la sélection.
    pub selection: Vec<Rect>,
    pub warnings: Vec<Rect>,
    /// The words the spell checker does not know, to underline in red.
    pub misspelled: Vec<Rect>,
    /// Le texte en composition, à souligner.
    pub compose: Option<Rect>,
    /// La zone à donner à la fenêtre de l'IME.
    pub ime_area: Rect,
}

/// Un texte qu'on édite.
pub struct EditBuffer {
    editor: PlainEditor<Color>,
    style: TextStyle,
    /// Le style a changé depuis la dernière mise en page.
    restyle: bool,
    /// Champ secret : chaque caractère est dessiné comme un point.
    secure: bool,
    /// Les couleurs par plage (coloration du code), sinon la couleur du style partout.
    colors: Option<Vec<(Range<usize>, Color)>>,
    /// La largeur où les lignes se coupent.
    width: Option<f32>,
    /// Counts the editor's layouts and the changes of `colors`: what [`Self::shown`] was made from.
    layouts: u64,
    colorings: u64,
    /// The rows of the text to draw (`set_visible`), in blocks of [`ROWS_BLOCK`].
    rows: Option<(i32, i32)>,
    /// The layout drawn (colored when there are colors), and what it was made from.
    shown: Option<(ShownKey, Rc<TextLayout>)>,
}

/// What [`EditBuffer::shown`] was made from: the editor's layout, the colors, the rows.
type ShownKey = (u64, u64, Option<(i32, i32)>);

/// The rows drawn are rounded out to blocks this tall, so that scrolling a little reuses them.
const ROWS_BLOCK: f32 = 1024.0;

impl std::fmt::Debug for EditBuffer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EditBuffer")
            .field("text", &self.text())
            .field("selection", &self.selection())
            .finish()
    }
}

impl EditBuffer {
    pub fn new(style: TextStyle, secure: bool) -> Self {
        let mut editor = PlainEditor::new(style.size);
        // Une seule ligne : pas de retour à la ligne automatique.
        editor.set_width(None);
        // Same coordinates as `TextSystem::layout_colored`, which draws the colored code over this layout:
        // rounded line heights would drift a little further from the drawn text on every line.
        editor.set_quantize(false);
        Self {
            editor,
            style,
            restyle: true,
            secure,
            colors: None,
            width: None,
            layouts: 0,
            colorings: 0,
            rows: None,
            shown: None,
        }
    }

    /// La largeur où les lignes se coupent (`None` : une seule ligne, sans retour automatique).
    pub fn set_width(&mut self, width: Option<f32>) {
        // The editor lays its whole text out again after any `set_width`, even the same one.
        if width != self.width {
            self.width = width;
            self.editor.set_width(width);
            self.layouts += 1;
        }
    }

    pub fn set_style(&mut self, style: &TextStyle) {
        if *style != self.style {
            self.style = style.clone();
            self.restyle = true;
        }
    }

    pub fn is_secure(&self) -> bool {
        self.secure
    }

    /// Le texte (sans la composition en cours).
    pub fn text(&self) -> String {
        self.editor.text().chars().collect()
    }

    /// Remplace le texte (s'il est différent) ; la sélection est gardée, ramenée dans le texte.
    pub fn set_text(&mut self, text: &str) {
        if self.editor.raw_text() != text && !self.editor.is_composing() {
            self.editor.set_text(text);
            self.layouts += 1;
        }
    }

    /// La sélection, en octets du texte (vide : le curseur).
    pub fn selection(&self) -> Range<usize> {
        self.editor.raw_selection().text_range()
    }

    /// Le texte sélectionné (jamais pour un champ secret).
    pub fn selected_text(&self) -> Option<String> {
        if self.secure {
            return None;
        }
        self.editor.selected_text().map(str::to_owned)
    }

    pub fn is_composing(&self) -> bool {
        self.editor.is_composing()
    }

    fn apply_style(&mut self, ts: &TextSystem) {
        if !self.restyle {
            return;
        }
        self.restyle = false;
        self.layouts += 1;
        // The same families as the drawn layouts (the fallbacks too), so the lines have the same metrics.
        let family = ts.family_of(&self.style);
        let families = ts.families(&family).into_owned();
        let styles = self.editor.edit_styles();
        styles.insert(StyleProperty::FontFamily(families));
        styles.insert(StyleProperty::FontSize(self.style.size));
        styles.insert(StyleProperty::FontWeight(FontWeight::new(self.style.weight.0)));
        styles.insert(StyleProperty::Brush(self.style.color));
        // Un mot plus long que la largeur se coupe où il faut (sinon il dépasserait du bord).
        styles.insert(StyleProperty::OverflowWrap(parley::OverflowWrap::Anywhere));
    }

    /// Un point du texte affiché vers un point du vrai texte (le même, sauf pour un champ secret, où
    /// la position est retrouvée par le nombre de points).
    fn real_point(&mut self, ts: &mut TextSystem, p: Point) -> Option<usize> {
        if !self.secure {
            return None;
        }
        let bullet = ts
            .layout(&BULLET.to_string(), &self.style, None)
            .size
            .width
            .max(1.0);
        let n = (p.x / bullet).round().max(0.0) as usize;
        let text = self.text();
        Some(text.char_indices().nth(n).map_or(text.len(), |(i, _)| i))
    }

    /// Applique une modification ou un déplacement.
    pub fn apply(&mut self, ts: &mut TextSystem, op: EditOp<'_>) {
        self.apply_style(ts);
        // Champ secret : les points visés à la souris sont retrouvés dans le vrai texte.
        let secure_point = match op {
            EditOp::MoveTo(p) | EditOp::ExtendTo(p) | EditOp::SelectWordAt(p) => self.real_point(ts, p),
            _ => None,
        };
        // The editor lays its text out again inside a change (not through `refresh`).
        if op.modifies() || matches!(op, EditOp::ClearCompose) {
            self.layouts += 1;
        }
        // Before the change: the editor lays its text out inside it.
        ts.cover(self.editor.raw_text());
        if let EditOp::Insert(text) | EditOp::Compose { text, .. } = op {
            ts.cover(text);
        }
        let (fonts, layout) = ts.contexts();
        let mut d = self.editor.driver(fonts, layout);
        match op {
            EditOp::Insert(s) => d.insert_or_replace_selection(s),
            EditOp::Backspace => d.backdelete(),
            EditOp::Delete => d.delete(),
            EditOp::BackspaceWord => d.backdelete_word(),
            EditOp::DeleteWord => d.delete_word(),
            EditOp::Left { select, word } => match (select, word) {
                (false, false) => d.move_left(),
                (false, true) => d.move_word_left(),
                (true, false) => d.select_left(),
                (true, true) => d.select_word_left(),
            },
            EditOp::Right { select, word } => match (select, word) {
                (false, false) => d.move_right(),
                (false, true) => d.move_word_right(),
                (true, false) => d.select_right(),
                (true, true) => d.select_word_right(),
            },
            EditOp::Home { select: false } => d.move_to_text_start(),
            EditOp::Home { select: true } => d.select_to_text_start(),
            EditOp::End { select: false } => d.move_to_text_end(),
            EditOp::End { select: true } => d.select_to_text_end(),
            EditOp::LineStart { select: false } => d.move_to_line_start(),
            EditOp::LineStart { select: true } => d.select_to_line_start(),
            EditOp::LineEnd { select: false } => d.move_to_line_end(),
            EditOp::LineEnd { select: true } => d.select_to_line_end(),
            EditOp::Up { select: false } => d.move_up(),
            EditOp::Up { select: true } => d.select_up(),
            EditOp::Down { select: false } => d.move_down(),
            EditOp::Down { select: true } => d.select_down(),
            EditOp::SelectAll => d.select_all(),
            EditOp::Select { start, end } => d.select_byte_range(start, end),
            EditOp::MoveTo(p) => match secure_point {
                Some(i) => d.move_to_byte(i),
                None => d.move_to_point(p.x, p.y),
            },
            EditOp::ExtendTo(p) => match secure_point {
                Some(i) => d.extend_selection_to_byte(i),
                None => d.extend_selection_to_point(p.x, p.y),
            },
            // Pas de mots dans un champ secret : tout est sélectionné.
            EditOp::SelectWordAt(_) if self.secure => d.select_all(),
            EditOp::SelectWordAt(p) => d.select_word_at_point(p.x, p.y),
            EditOp::Compose { text, cursor } => d.set_compose(text, cursor),
            EditOp::FinishCompose => d.finish_compose(),
            EditOp::ClearCompose => d.clear_compose(),
        }
    }

    /// Des couleurs par plage d'octets du texte (la coloration du code), ou `None`.
    pub fn set_colors(&mut self, colors: Option<Vec<(Range<usize>, Color)>>) {
        if colors != self.colors {
            self.colors = colors;
            self.colorings += 1;
        }
    }

    /// Only the lines between `top` and `bottom` (in the text's coordinates, a scrolled part) get glyphs in
    /// the next views; `None`: all of them. A long text that changes lays out only what is in view.
    pub fn set_visible(&mut self, rows: Option<(f32, f32)>) {
        self.rows = rows.map(|(top, bottom)| {
            let block = |y: f32| (y / ROWS_BLOCK).floor().clamp(-1e6, 1e6) as i32;
            (block(top - ROWS_BLOCK / 2.0), block(bottom + ROWS_BLOCK / 2.0))
        });
    }

    /// Lays the editor's text out again if it changed, and counts it.
    fn refresh(&mut self, ts: &mut TextSystem) {
        self.apply_style(ts);
        if self.editor.try_layout().is_none() {
            ts.cover(self.editor.raw_text());
            let (fonts, layout_cx) = ts.contexts();
            self.editor.refresh_layout(fonts, layout_cx);
            self.layouts += 1;
        }
    }

    /// The height of the text laid out at the buffer's width (at least one line).
    pub fn height(&mut self, ts: &mut TextSystem) -> f32 {
        self.refresh(ts);
        let h = self.editor.try_layout().map_or(0.0, |l| l.height());
        h.max(self.style.size * 1.2)
    }

    /// La mise en page, le curseur et la sélection, en coordonnées du texte.
    pub fn view(&mut self, ts: &mut TextSystem) -> EditView {
        self.view_with_warnings(ts, &[])
    }

    /// Map UTF-8 byte ranges to visible fragments using the same wrapped layout as the caret.
    pub fn view_with_warnings(&mut self, ts: &mut TextSystem, ranges: &[Range<usize>]) -> EditView {
        self.view_with_marks(ts, ranges, &[])
    }

    /// The byte of the text nearest to `p` (in the coordinates of the text).
    pub fn offset_at(&mut self, ts: &mut TextSystem, p: Point) -> usize {
        if let Some(i) = self.real_point(ts, p) {
            return i;
        }
        self.refresh(ts);
        let layout = self.editor.try_layout().expect("laid out");
        parley::Cursor::from_point(layout, p.x, p.y).index()
    }

    /// [`EditBuffer::view_with_warnings`], with the misspelled words (`misspelled`, byte ranges) too.
    pub fn view_with_marks(
        &mut self,
        ts: &mut TextSystem,
        ranges: &[Range<usize>],
        misspelled: &[Range<usize>],
    ) -> EditView {
        let height = self.height(ts);
        if self.secure {
            return self.secure_view(ts, height);
        }
        let layout = self.editor.try_layout().expect("laid out");
        let rect = |b: parley::BoundingBox| {
            Rect::new(
                b.x0 as f32,
                b.y0 as f32,
                (b.x1 - b.x0) as f32,
                (b.y1 - b.y0) as f32,
            )
        };
        let cursor = if self.editor.is_cursor_visible() {
            self.editor.cursor_geometry(1.5).map(rect)
        } else {
            None
        };
        let selection = self
            .editor
            .selection_geometry()
            .into_iter()
            .map(|(b, _)| rect(b))
            .collect();
        let compose = self.editor.raw_compose().clone().map(|r| {
            let start = parley::Cursor::from_byte_index(layout, r.start, parley::Affinity::Downstream);
            let end = parley::Cursor::from_byte_index(layout, r.end, parley::Affinity::Upstream);
            let g = parley::Selection::new(start, end).geometry(layout);
            g.into_iter()
                .map(|(b, _)| rect(b))
                .reduce(|a, b| a.union(&b))
                .unwrap_or_default()
        });
        let text_len = self.editor.raw_text().len();
        let marks = |ranges: &[Range<usize>]| {
            let mut out = Vec::new();
            if ranges.is_empty() || compose.is_some() {
                return out;
            }
            let raw = self.editor.raw_text();
            for r in ranges {
                if r.is_empty() || r.end > text_len || raw.get(r.clone()).is_none() {
                    continue;
                }
                let start = parley::Cursor::from_byte_index(layout, r.start, parley::Affinity::Downstream);
                let end = parley::Cursor::from_byte_index(layout, r.end, parley::Affinity::Upstream);
                out.extend(
                    parley::Selection::new(start, end)
                        .geometry(layout)
                        .into_iter()
                        .map(|(b, _)| rect(b)),
                );
            }
            out
        };
        let warnings = marks(ranges);
        let misspelled = marks(misspelled);
        let ime_area = rect(self.editor.ime_cursor_area());
        // Colored (not while composing: the composed text is not in the colored one).
        let colored = self.colors.is_some() && compose.is_none();
        // While composing, all of it with the composed text underlined.
        let rows = if compose.is_none() { self.rows } else { None };
        let key = (
            self.layouts,
            if colored { self.colorings } else { u64::MAX },
            rows,
        );
        let layout = match &self.shown {
            Some((k, l)) if *k == key => l.clone(),
            _ => {
                let rows = rows.map(|(a, b)| (a as f32 * ROWS_BLOCK, (b + 1) as f32 * ROWS_BLOCK));
                let mut shown = match &self.colors {
                    // Colored: the editor's own glyphs, painted by range (the editor has one style).
                    Some(colors) if colored => {
                        crate::rich::convert_colored(layout, self.editor.raw_text().len(), colors, rows)
                    }
                    _ if compose.is_none() => {
                        crate::rich::convert_colored(layout, self.editor.raw_text().len(), &[], rows)
                    }
                    _ => convert(layout),
                };
                shown.size.height = height;
                let shown = Rc::new(shown);
                self.shown = Some((key, shown.clone()));
                shown
            }
        };
        EditView {
            layout,
            empty: text_len == 0,
            cursor,
            selection,
            warnings,
            misspelled,
            compose,
            ime_area,
        }
    }

    /// Un champ secret : des points, un par caractère ; curseur et sélection retrouvés par leur rang.
    fn secure_view(&mut self, ts: &mut TextSystem, height: f32) -> EditView {
        let text = self.text();
        let count = text.chars().count();
        let shown: String = std::iter::repeat_n(BULLET, count).collect();
        let mut layout = ts.layout(&shown, &self.style, None);
        let bullet = ts.layout(&BULLET.to_string(), &self.style, None).size.width;
        let rank = |byte: usize| text[..byte.min(text.len())].chars().count() as f32;
        let sel = self.selection();
        let x0 = rank(sel.start) * bullet;
        let x1 = rank(sel.end) * bullet;
        let focus = self.editor.raw_selection().focus().index();
        let cursor = Rect::new(rank(focus) * bullet, 0.0, 1.5, height);
        layout.size = Size::new(layout.size.width, height);
        EditView {
            layout: Rc::new(layout),
            empty: count == 0,
            cursor: self.editor.is_cursor_visible().then_some(cursor),
            selection: if sel.is_empty() {
                Vec::new()
            } else {
                vec![Rect::new(x0, 0.0, x1 - x0, height)]
            },
            compose: None,
            ime_area: cursor,
            warnings: vec![],
            misspelled: vec![],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn buffer(secure: bool) -> (TextSystem, EditBuffer) {
        (TextSystem::new(), EditBuffer::new(TextStyle::default(), secure))
    }

    #[test]
    fn ecrire_effacer_deplacer() {
        let (mut ts, mut b) = buffer(false);
        b.apply(&mut ts, EditOp::Insert("bonjour monde"));
        assert_eq!(b.text(), "bonjour monde");
        b.apply(&mut ts, EditOp::Backspace);
        assert_eq!(b.text(), "bonjour mond");
        b.apply(
            &mut ts,
            EditOp::Left {
                select: false,
                word: true,
            },
        );
        b.apply(&mut ts, EditOp::Insert("le "));
        assert_eq!(b.text(), "bonjour le mond");
        b.apply(&mut ts, EditOp::Home { select: false });
        b.apply(
            &mut ts,
            EditOp::Right {
                select: true,
                word: true,
            },
        );
        assert_eq!(b.selected_text().as_deref(), Some("bonjour"));
        b.apply(&mut ts, EditOp::Insert("salut"));
        assert_eq!(b.text(), "salut le mond");
        b.apply(&mut ts, EditOp::SelectAll);
        b.apply(&mut ts, EditOp::Delete);
        assert_eq!(b.text(), "");
    }

    #[test]
    fn composition() {
        let (mut ts, mut b) = buffer(false);
        b.apply(&mut ts, EditOp::Insert("a"));
        b.apply(
            &mut ts,
            EditOp::Compose {
                text: "に",
                cursor: None,
            },
        );
        assert!(b.is_composing());
        // La composition n'est pas encore dans le texte.
        assert_eq!(b.text(), "a");
        assert!(b.view(&mut ts).compose.is_some());
        b.apply(&mut ts, EditOp::FinishCompose);
        assert_eq!(b.text(), "aに");
    }

    #[test]
    fn la_vue_suit_le_curseur() {
        let (mut ts, mut b) = buffer(false);
        b.apply(&mut ts, EditOp::Insert("abc"));
        let v = b.view(&mut ts);
        let fin = v.cursor.expect("curseur").x();
        b.apply(&mut ts, EditOp::Home { select: false });
        let debut = b.view(&mut ts).cursor.expect("curseur").x();
        assert!(fin > debut + 10.0, "{debut} {fin}");
        assert!(!v.layout.runs.is_empty());
    }

    #[test]
    fn plusieurs_lignes() {
        let (mut ts, mut b) = buffer(false);
        b.set_width(Some(120.0));
        b.apply(
            &mut ts,
            EditOp::Insert("une\ndeux trois quatre cinq six sept huit"),
        );
        let v = b.view(&mut ts);
        // Le retour à la ligne et la largeur coupent le texte en plusieurs lignes.
        assert!(v.layout.line_count >= 3, "{} lignes", v.layout.line_count);
        let bas = v.cursor.expect("curseur").y();
        b.apply(&mut ts, EditOp::Up { select: false });
        let haut = b.view(&mut ts).cursor.expect("curseur").y();
        assert!(haut < bas, "{haut} {bas}");
        b.apply(&mut ts, EditOp::Home { select: false });
        b.apply(&mut ts, EditOp::LineEnd { select: true });
        assert_eq!(b.selected_text().as_deref(), Some("une"));
        b.apply(&mut ts, EditOp::Down { select: false });
        b.apply(&mut ts, EditOp::LineStart { select: false });
        b.apply(&mut ts, EditOp::Insert("> "));
        assert!(b.text().starts_with("une\n> deux"), "{:?}", b.text());
    }

    #[test]
    fn un_mot_trop_long_se_coupe() {
        let (mut ts, mut b) = buffer(false);
        b.set_width(Some(120.0));
        b.apply(&mut ts, EditOp::Insert(&"abcdefghij".repeat(7)));
        let v = b.view(&mut ts);
        assert!(v.layout.line_count >= 3, "{} lignes", v.layout.line_count);
        assert!(v.layout.size.width <= 121.0, "{}", v.layout.size.width);
    }

    #[test]
    fn colored_text_stays_under_its_selection() {
        // A code editor: the text drawn is the colored layout, the selection comes from the editor's own
        // layout. Both must put every line at the same place, however many lines there are.
        let mut ts = TextSystem::new();
        let style = TextStyle {
            size: 13.0,
            ..TextStyle::default()
        };
        let mut b = EditBuffer::new(style, false);
        b.set_width(Some(600.0));
        let text: String = (0..80).map(|i| format!("    clics += {i} // line\n")).collect();
        b.apply(&mut ts, EditOp::Insert(&text));
        b.set_colors(Some(vec![(0..text.len(), Color::Black)]));
        let last = text.trim_end().rfind('\n').expect("lines") + 1;
        let start = last + 4;
        b.apply(
            &mut ts,
            EditOp::Select {
                start,
                end: text.trim_end().len(),
            },
        );
        let v = b.view(&mut ts);
        let sel = v.selection.first().copied().expect("selection");
        // The last glyph drawn is on the last line, in its selected part.
        let g = v
            .layout
            .runs
            .iter()
            .flat_map(|r| r.glyphs.iter())
            .max_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)))
            .copied()
            .expect("glyphs");
        assert!(
            g.y > sel.y() && g.y <= sel.max_y(),
            "baseline {} outside the selection {}..{}",
            g.y,
            sel.y(),
            sel.max_y()
        );
        // The selection starts on a glyph of that line (the first selected character).
        let starts = v
            .layout
            .runs
            .iter()
            .flat_map(|r| r.glyphs.iter())
            .filter(|q| (q.y - g.y).abs() < 0.5)
            .any(|q| (q.x - sel.x()).abs() < 0.5);
        assert!(starts, "no glyph where the selection starts ({})", sel.x());
    }

    #[test]
    fn moving_the_caret_lays_nothing_out_again() {
        let (mut ts, mut b) = buffer(false);
        b.set_width(Some(300.0));
        let text: String = (0..200).map(|i| format!("let x{i} = {i}\n")).collect();
        b.apply(&mut ts, EditOp::Insert(&text));
        b.set_colors(Some(vec![(0..3, Color::Black)]));
        let first = b.view(&mut ts);
        let layouts = b.layouts;
        // The same width again, the caret moved: the same layout, shared.
        b.set_width(Some(300.0));
        b.apply(&mut ts, EditOp::Home { select: false });
        let second = b.view(&mut ts);
        assert_eq!(b.layouts, layouts);
        assert!(Rc::ptr_eq(&first.layout, &second.layout));
        assert_ne!(first.cursor, second.cursor);
        // A change of the text lays it out again.
        b.apply(&mut ts, EditOp::Insert("a"));
        let third = b.view(&mut ts);
        assert!(b.layouts > layouts);
        assert!(!Rc::ptr_eq(&second.layout, &third.layout));
    }

    #[test]
    fn colored_glyphs_are_the_plain_glyphs() {
        let (mut ts, mut b) = buffer(false);
        b.set_width(Some(200.0));
        b.apply(
            &mut ts,
            EditOp::Insert("Text(\"Hello\")\n    .padding()  // a long comment that wraps"),
        );
        let plain = b.view(&mut ts).layout;
        let red = Color::rgb(1.0, 0.0, 0.0);
        b.set_colors(Some(vec![(0..4, red), (5..12, Color::Black)]));
        let colored = b.view(&mut ts).layout;
        let glyphs = |l: &TextLayout| {
            l.runs
                .iter()
                .flat_map(|r| r.glyphs.iter().map(|g| (g.id, g.x, g.y)))
                .collect::<Vec<_>>()
        };
        assert_eq!(glyphs(&plain), glyphs(&colored));
        assert_eq!(colored.runs[0].color, red);
        assert!(colored.runs.len() > plain.runs.len());
        assert_eq!(plain.size, colored.size);
    }

    #[test]
    fn only_the_rows_in_view_get_glyphs() {
        let (mut ts, mut b) = buffer(false);
        b.set_width(Some(400.0));
        let text: String = (0..2000).map(|i| format!("line {i}\n")).collect();
        b.apply(&mut ts, EditOp::Insert(&text));
        let all = b.view(&mut ts);
        b.set_visible(Some((5000.0, 5600.0)));
        let some = b.view(&mut ts);
        let count = |v: &EditView| v.layout.runs.iter().map(|r| r.glyphs.len()).sum::<usize>();
        assert!(
            count(&some) > 0 && count(&some) < count(&all) / 4,
            "{} of {}",
            count(&some),
            count(&all)
        );
        // The rows in view have their glyphs, at the same places; the size is the whole text's.
        let ys: Vec<f32> = some.layout.runs.iter().map(|r| r.baseline).collect();
        assert!(ys.iter().any(|&y| y > 5000.0 && y < 5600.0));
        assert_eq!(all.layout.size, some.layout.size);
        assert!(!some.empty);
        // Scrolling a little keeps them.
        b.set_visible(Some((5010.0, 5610.0)));
        assert!(Rc::ptr_eq(&some.layout, &b.view(&mut ts).layout));
    }

    #[test]
    fn champ_secret() {
        let (mut ts, mut b) = buffer(true);
        b.apply(&mut ts, EditOp::Insert("mot2passe"));
        assert_eq!(b.text(), "mot2passe");
        assert_eq!(b.selected_text(), None);
        let v = b.view(&mut ts);
        assert!(v.cursor.expect("curseur").x() > 0.0);
        // Un clic au début met le curseur au début du vrai texte.
        b.apply(&mut ts, EditOp::MoveTo(Point::new(0.0, 5.0)));
        assert_eq!(b.selection(), 0..0);
    }
}

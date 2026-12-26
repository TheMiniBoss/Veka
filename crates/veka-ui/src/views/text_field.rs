//! Champs de texte (étapes 9 et 10) : `TextField`, `SecureField` et `TextEditor`, avec l'éditeur de
//! `veka-text`.

use super::Bind;
use std::ops::Range;
use std::rc::Rc;

use veka_colora::Token;
use veka_foundation::{Insets, Key, Modifiers, Point, Rect, Size};
use veka_graphics::{CornerRadii, DrawCommand, Shape};
use veka_text::{EditBuffer, EditOp, EditView, TextLayout, TextStyle, TextSystem};

use crate::element::{Action, Element};
use crate::primitive::{
    EventCx, EventResult, KeyEvent, LayoutCx, PaintCx, PointerEvent, Primitive, Proposal, TextInput,
};
use crate::state::State;

/// Marge du cadre autour du texte (`.roundedBorder`).
/// Largeur idéale d'un champ (quand le parent ne propose rien).
const IDEAL_WIDTH: f32 = 180.0;
/// Marge du texte d'un `TextEditor`, dans son cadre.
const EDITOR_PADDING: Insets = Insets::new(6.0, 8.0, 6.0, 8.0);
/// Taille idéale d'un `TextEditor` (quand le parent ne propose rien).
const EDITOR_IDEAL: Size = Size::new(240.0, 120.0);
/// Le temps entre deux appuis d'un double-clic (secondes).
const DOUBLE_CLICK: f64 = 0.5;
/// Annulations gardées.
const UNDO_DEPTH: usize = 100;

/// Le primitive des champs de texte.
#[derive(Clone)]
pub struct TextFieldPrim {
    pub placeholder: String,
    /// Le texte de l'état relié.
    pub get: Rc<dyn Fn() -> String>,
    /// Écrit le texte dans l'état relié.
    pub set: Rc<dyn Fn(String)>,
    pub secure: bool,
    /// Plusieurs lignes (`TextEditor`) : Entrée va à la ligne, les lignes se coupent à la largeur.
    pub multiline: bool,
    /// The text is written to the state only at the end of editing (Enter, focus lost), as with a value
    /// and a format (`TextField(value:format:)`); Escape gives the last value back.
    pub deferred: bool,
    /// A number field one drags sideways to change the value (`NumberFormat::draggable`); a click
    /// without dragging types in it.
    pub number_drag: Option<NumberDrag>,
}

/// How a draggable number field changes its value.
#[derive(Clone)]
pub struct NumberDrag {
    pub get: Rc<dyn Fn() -> f64>,
    pub set: Rc<dyn Fn(f64)>,
    pub format: NumberFormat,
    /// Value per point dragged (Shift: ×10, Alt: ×0.1).
    pub step: f64,
}

/// Points the pointer moves before a press on a draggable number field becomes a drag.
const DRAG_START: f32 = 3.0;

impl std::fmt::Debug for TextFieldPrim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TextFieldPrim")
            .field("placeholder", &self.placeholder)
            .field("secure", &self.secure)
            .field("multiline", &self.multiline)
            .field("deferred", &self.deferred)
            .finish()
    }
}

/// L'état d'un champ : l'éditeur, ce qui est dessiné, le défilement et les annulations.
#[derive(Default)]
pub struct TextFieldState {
    /// The focus ring as it comes and goes (Abstract Waves).
    ring: super::waves_controls::Ring,
    buffer: Option<EditBuffer>,
    view: EditView,
    warnings: Rc<[Range<usize>]>,
    /// The misspelled words (`.spell_checking`), and the text they were found in.
    spell: Vec<Range<usize>>,
    spell_text: Option<(String, u64)>,
    placeholder: Option<Rc<TextLayout>>,
    /// Décalage du texte vers la gauche, pour garder le curseur visible.
    scroll: f32,
    /// La zone du texte (sans le cadre), au dernier placement.
    area: Rect,
    dragging: bool,
    undo: Vec<(String, Range<usize>)>,
    redo: Vec<(String, Range<usize>)>,
    /// La dernière modification était une frappe (les frappes d'affilée s'annulent ensemble).
    typing: bool,
    /// `undo::typing_break` when the run of typing began.
    typing_break: u64,
    /// La largeur où les lignes se coupent (`TextEditor`).
    wrap: Option<f32>,
    /// Le dernier appui (instant, point) : un deuxième appui proche choisit le mot.
    last_down: Option<(f64, Point)>,
    /// La coloration du code (langage, mode clair ou sombre), et le texte déjà coloré.
    syntax: Option<(super::CodeSyntax, veka_foundation::ColorScheme)>,
    colored: Option<(String, Option<(super::CodeSyntax, veka_foundation::ColorScheme)>)>,
    /// Le dernier curseur donné à `.on_cursor_change`.
    reported: Option<CursorInfo>,
    /// An Option press told to `.on_option_click`: its moves and release belong to it.
    option_press: bool,
    /// The text being edited of a deferred field, not yet written to the state.
    draft: Option<String>,
    /// A press on a draggable number field: where it started, the value then, and whether it drags.
    number_press: Option<(f32, f64, bool)>,
    /// It has the focus (for the cursor of a draggable number field).
    has_focus: bool,
    /// The selection last read from or written to `.text_selection`.
    synced: Option<Range<usize>>,
    /// The buffer has followed the bound text once (the first text is not an undo step).
    followed: bool,
    /// The edit group (`document::begin_edit_group`) of the last change made elsewhere: the next ones of
    /// the same group join its undo step.
    group: Option<u64>,
    /// The text when the field took the focus: when it loses it, its typing becomes one step of the
    /// window's history.
    focus_value: Option<String>,
    /// The count of the window's Undo and Redo at the last follow (the text they put back is not a
    /// step of the field's own).
    seen_undo: u64,
}

/// Où est le curseur d'un `TextEditor` : la ligne et la colonne (à partir de 1, en caractères), l'octet, et
/// le rectangle du curseur dans la fenêtre (pour placer une complétion ou une infobulle).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CursorInfo {
    pub line: usize,
    pub column: usize,
    pub offset: usize,
    pub rect: Rect,
}

/// The function of `.on_editing_changed`: `true` when editing begins, `false` when it ends.
#[derive(Clone)]
pub struct EditingHandler(pub Rc<dyn Fn(bool)>);

impl std::fmt::Debug for EditingHandler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("EditingHandler")
    }
}

impl PartialEq for EditingHandler {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// The state of `.text_selection`: the selection of the field, in bytes of its text (empty: the cursor),
/// `None` while nothing is known.
#[derive(Clone)]
pub struct SelectionBinding(pub Bind<Option<Range<usize>>>);

impl std::fmt::Debug for SelectionBinding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SelectionBinding")
    }
}

impl PartialEq for SelectionBinding {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0.get, &other.0.get)
    }
}

/// La fonction de `.on_cursor_change`.
#[derive(Clone)]
pub struct CursorHandler(pub Rc<dyn Fn(CursorInfo)>);

impl std::fmt::Debug for CursorHandler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("CursorHandler")
    }
}

impl PartialEq for CursorHandler {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl CursorInfo {
    /// La place du curseur `offset` (octets) dans `text`.
    pub fn locate(text: &str, offset: usize, rect: Rect) -> CursorInfo {
        let offset = offset.min(text.len());
        let before = text.get(..offset).unwrap_or("");
        let line = before.matches('\n').count() + 1;
        let column = before.rsplit('\n').next().map_or(0, |l| l.chars().count()) + 1;
        CursorInfo {
            line,
            column,
            offset,
            rect,
        }
    }
}

impl TextFieldState {
    /// Follows the bound text. A change made elsewhere (a plugin's edit, a reload) becomes one undo step of a
    /// `TextEditor`, so Undo gives the text back as it was.
    fn follow(&mut self, style: &TextStyle, secure: bool, value: &str, record: bool) {
        let first = !self.followed;
        self.followed = true;
        let performed = crate::undo::performed();
        let from_undo = std::mem::replace(&mut self.seen_undo, performed) != performed;
        let b = self.buffer(style, secure);
        let before = (b.text(), b.selection());
        if before.0 == value {
            return;
        }
        b.set_text(value);
        let group = crate::document::edit_group();
        let joined = group.is_some() && self.group == group;
        self.group = group;
        if record && !first && !joined && !from_undo {
            self.undo.push(before);
            if self.undo.len() > UNDO_DEPTH {
                self.undo.remove(0);
            }
            self.redo.clear();
            self.typing = false;
        }
    }

    fn buffer(&mut self, style: &TextStyle, secure: bool) -> &mut EditBuffer {
        let b = self
            .buffer
            .get_or_insert_with(|| EditBuffer::new(style.clone(), secure));
        b.set_style(style);
        b.set_width(self.wrap);
        b
    }

    /// Recalcule ce qui est dessiné et garde le curseur visible.
    fn refresh(&mut self, text: &mut TextSystem) {
        let Some(b) = self.buffer.as_mut() else { return };
        // Le code coloré suit le texte (recoloré seulement quand il change).
        let current = b.text();
        if self
            .colored
            .as_ref()
            .is_none_or(|(t, s)| *t != current || *s != self.syntax)
        {
            b.set_colors(
                self.syntax
                    .map(|(syntax, scheme)| super::highlight_colors(syntax, &current, scheme)),
            );
            self.colored = Some((current, self.syntax));
        }
        // The word being typed is not underlined yet.
        let cursor = b.selection();
        let typing = |r: &Range<usize>| self.has_focus && cursor.is_empty() && r.end == cursor.start;
        let spell: Vec<Range<usize>> = self.spell.iter().filter(|r| !typing(r)).cloned().collect();
        self.view = b.view_with_marks(text, &self.warnings, &spell);
        if self.wrap.is_some() {
            // Plusieurs lignes : rien ne dépasse de côté, c'est la `ScrollView` qui suit le curseur.
            self.scroll = 0.0;
            return;
        }
        let width = self.area.width().max(1.0);
        let content = self.view.layout.size.width;
        if let Some(c) = self.view.cursor {
            if c.x() - self.scroll > width - 2.0 {
                self.scroll = c.x() - width + 2.0;
            } else if c.x() < self.scroll {
                self.scroll = c.x();
            }
        }
        self.scroll = self.scroll.clamp(0.0, (content - width + 2.0).max(0.0));
    }
}

impl TextFieldPrim {
    fn style(&self, env: &crate::env::Environment) -> TextStyle {
        let mut style = env.text_style();
        if !env.text_field_plain {
            style.color = env.color(&Token::TextFieldText.into());
        }
        style
    }

    fn insets(&self, env: &crate::env::Environment) -> Insets {
        if self.multiline {
            EDITOR_PADDING
        } else if env.text_field_plain {
            Insets::all(0.0)
        } else {
            // Its height is the one of the controls beside it: see `size_that_fits`.
            let side = env.control_size.field_margin();
            let least = env.control_size.least_margin();
            Insets::new(least, side, least, side)
        }
    }

    /// Applique une modification, puis renvoie l'action qui écrit le nouveau texte s'il a changé.
    fn edit(&self, cx: &mut EventCx<'_>, ops: &[EditOp<'_>], typing: bool) -> Option<Action> {
        let style = self.style(cx.env());
        let secure = self.secure;
        let read_only = cx.env().text_read_only;
        let (st, text) = cx.state_and_text::<TextFieldState>();
        let b = st.buffer(&style, secure);
        let before = (b.text(), b.selection());
        for op in ops {
            if read_only && op.modifies() {
                continue;
            }
            b.apply(text, *op);
        }
        let after = b.text();
        let changed = after != before.0;
        if changed {
            st.group = None;
            // Une frappe qui suit une frappe s'annule avec elle.
            let group = crate::undo::typing_break();
            if !(typing && st.typing && st.typing_break == group) {
                st.typing_break = group;
                st.undo.push(before);
                if st.undo.len() > UNDO_DEPTH {
                    st.undo.remove(0);
                }
            }
            st.redo.clear();
        }
        st.typing = typing && changed;
        st.refresh(text);
        if self.deferred {
            if changed {
                st.draft = Some(after);
            }
            return None;
        }
        changed.then(|| self.write(after))
    }

    /// Une modification d'indentation (`super::indent`) : remplace une plage et place la sélection, en une
    /// seule étape d'annulation. `None` : `f` n'a rien à faire (la touche suit son cours).
    fn indent(
        &self,
        cx: &mut EventCx<'_>,
        f: impl FnOnce(&str, Range<usize>) -> Option<super::indent::Change>,
    ) -> Option<Option<Action>> {
        let style = self.style(cx.env());
        let secure = self.secure;
        let (st, _) = cx.state_and_text::<TextFieldState>();
        let b = st.buffer(&style, secure);
        if b.is_composing() {
            return None;
        }
        let change = f(&b.text(), b.selection())?;
        Some(self.edit(
            cx,
            &[
                EditOp::Select {
                    start: change.replace.start,
                    end: change.replace.end,
                },
                EditOp::Insert(&change.with),
                EditOp::Select {
                    start: change.select.start,
                    end: change.select.end,
                },
            ],
            false,
        ))
    }

    fn write(&self, text: String) -> Action {
        let set = self.set.clone();
        Action::new(move || set(text.clone()))
    }

    /// Annule (ou refait) la dernière modification.
    fn undo(&self, cx: &mut EventCx<'_>, redo: bool) -> Option<Action> {
        if cx.env().text_read_only {
            return None;
        }
        let style = self.style(cx.env());
        let secure = self.secure;
        let (st, text) = cx.state_and_text::<TextFieldState>();
        let (old, sel) = if redo { st.redo.pop() } else { st.undo.pop() }?;
        let b = st.buffer(&style, secure);
        let current = (b.text(), b.selection());
        b.set_text(&old);
        // The selection comes back with the text.
        b.apply(
            text,
            EditOp::Select {
                start: sel.start.min(old.len()),
                end: sel.end.min(old.len()),
            },
        );
        // Told even when it is the one last seen: the code may have cleared it since (a view deleted).
        st.synced = None;
        if redo {
            st.undo.push(current);
        } else {
            st.redo.push(current);
        }
        st.typing = false;
        st.refresh(text);
        if self.deferred {
            st.draft = Some(old);
            return None;
        }
        Some(self.write(old))
    }

    /// Un point de la fenêtre vers le texte (coordonnées de l'éditeur).
    fn text_point(st: &TextFieldState, p: Point) -> Point {
        Point::new(p.x - st.area.x() + st.scroll, (p.y - st.area.y()).max(0.0))
    }
}

/// A wavy line from `x0` to `x1` around `y`: a misspelled word.
fn squiggle(x0: f32, x1: f32, y: f32) -> veka_graphics::Path {
    let mut path = veka_graphics::Path::new();
    path.move_to(Point::new(x0, y));
    let (step, amp) = (2.0, 1.0);
    let mut x = x0;
    let mut up = true;
    while x < x1 {
        x = (x + step).min(x1);
        path.line_to(Point::new(x, if up { y - amp } else { y + amp }));
        up = !up;
    }
    path
}

fn result(handled: bool, action: Option<Action>) -> EventResult {
    EventResult {
        handled,
        repaint: true,
        action,
        animate: false,
        reveal: false,
        ..Default::default()
    }
}

/// Un éditeur à plusieurs lignes qui a pris l'événement fait défiler sa vue jusqu'au curseur.
fn reveal_if(multiline: bool, mut r: EventResult) -> EventResult {
    r.reveal = multiline && r.handled;
    r
}

impl Primitive for TextFieldPrim {
    fn accessibility(
        &self,
        _: &dyn std::any::Any,
        env: &crate::env::Environment,
    ) -> Option<crate::access::AccessInfo> {
        let role = if self.secure {
            accesskit::Role::PasswordInput
        } else if self.multiline {
            accesskit::Role::MultilineTextInput
        } else {
            accesskit::Role::TextInput
        };
        let mut info = crate::access::AccessInfo::new(role);
        if !self.secure {
            info.value = Some((self.get)());
        }
        if !self.placeholder.is_empty() {
            info.placeholder = Some(self.placeholder.clone());
        }
        info.read_only = env.text_read_only;
        if !info.read_only {
            info.actions.push(accesskit::Action::SetValue);
        }
        info.leaf = true;
        Some(info)
    }

    fn accessibility_request(
        &self,
        _: &dyn std::any::Any,
        request: &crate::access::AccessRequest,
    ) -> Option<crate::Action> {
        let crate::access::AccessRequest::SetValue(v) = request else {
            return None;
        };
        let (set, v) = (self.set.clone(), v.clone());
        Some(crate::Action::new(move || set(v.clone())))
    }

    fn name(&self) -> &'static str {
        if self.multiline {
            "TextEditor"
        } else if self.secure {
            "SecureField"
        } else {
            "TextField"
        }
    }

    fn create_state(&self) -> Box<dyn std::any::Any> {
        Box::<TextFieldState>::default()
    }

    fn focusable(&self) -> bool {
        true
    }

    fn accepts_text(&self) -> bool {
        true
    }

    fn hit_shape(&self) -> Option<Shape> {
        Some(Shape::Rectangle)
    }

    fn cursor_at(
        &self,
        state: &dyn std::any::Any,
        _rect: Rect,
        _p: Point,
    ) -> Option<veka_foundation::Cursor> {
        // A draggable number field that is not being typed in: ↔.
        let editing = state
            .downcast_ref::<TextFieldState>()
            .is_some_and(|st| st.has_focus);
        if self.number_drag.is_some() && !editing {
            return Some(veka_foundation::Cursor::ResizeHorizontal);
        }
        Some(veka_foundation::Cursor::Text)
    }

    fn focus_on_press(&self) -> bool {
        self.number_drag.is_none()
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        if self.multiline {
            let value = (self.get)();
            return cx.state_and_text(|st: &mut TextFieldState, text, env| {
                let insets = self.insets(env);
                let style = self.style(env);
                let width = p.width.unwrap_or(EDITOR_IDEAL.width);
                st.wrap = Some((width - insets.horizontal()).max(1.0));
                st.follow(&style, false, &value, true);
                let height = st.buffer(&style, false).height(text);
                Size::new(width, height + insets.vertical())
            });
        }
        cx.state_and_text(|_: &mut TextFieldState, text, env| {
            let insets = self.insets(env);
            let style = self.style(env);
            let line = text.layout("Ag", &style, None).size.height;
            let least = if env.text_field_plain {
                0.0
            } else {
                env.control_size.height()
            };
            Size::new(
                p.width.unwrap_or(IDEAL_WIDTH),
                (line + insets.vertical()).max(least),
            )
        })
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let value = (self.get)();
        let visible = cx.scroll_visible_rect();
        cx.state_and_text(|st: &mut TextFieldState, text, env| {
            let value = st.draft.clone().unwrap_or(value);
            let insets = self.insets(env);
            let style = self.style(env);
            st.area = rect.inset(insets);
            if !self.multiline && !env.text_field_plain {
                // One line, in the middle of the frame.
                let line = text.layout("Ag", &style, None).size.height;
                let area = Rect::new(st.area.x(), rect.y(), st.area.width(), rect.height());
                st.area = area.centered(Size::new(area.width(), line));
            }
            // A long text scrolled: only the lines in view get glyphs.
            let rows = visible
                .filter(|_| self.multiline)
                .map(|v| (v.y() - st.area.y(), v.max_y() - st.area.y()));
            st.warnings = env.code_warnings.clone();
            if env.spell_checking && !self.secure {
                let generation = crate::spell::generation();
                if st
                    .spell_text
                    .as_ref()
                    .is_none_or(|(t, g)| *t != value || *g != generation)
                {
                    st.spell = crate::spell::misspelled(&value);
                    st.spell_text = Some((value.clone(), generation));
                }
            } else {
                st.spell.clear();
                st.spell_text = None;
            }
            st.syntax = env
                .code_syntax
                .filter(|_| !self.secure)
                .map(|s| (s, env.color_scheme));
            if self.multiline {
                st.wrap = Some(st.area.width().max(1.0));
            }
            // L'état a pu changer ailleurs : l'éditeur le suit.
            let record = self.multiline && st.draft.is_none();
            st.follow(&style, self.secure, &value, record);
            st.buffer(&style, self.secure).set_visible(rows);
            // A selection set by the code.
            if let Some(want) = env.text_selection.as_ref().and_then(|b| (b.0.get)())
                && st.synced.as_ref() != Some(&want)
            {
                let len = value.len();
                let (start, end) = (want.start.min(len), want.end.min(len));
                if value.is_char_boundary(start) && value.is_char_boundary(end) {
                    st.buffer(&style, self.secure)
                        .apply(text, EditOp::Select { start, end });
                }
                st.synced = Some(want);
            }
            let mut ph = style.clone();
            ph.color = env.color(&Token::Placeholder.into());
            st.placeholder = Some(Rc::new(text.layout(&self.placeholder, &ph, None)));
            st.refresh(text);
        });
    }

    fn paints_from_layout(&self) -> bool {
        true
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        let env = cx.env().clone();
        let focused = cx.is_focused();
        // Le cadre d'un `TextEditor` est dessiné autour de sa `ScrollView`.
        let plain = env.text_field_plain || self.multiline;
        let waves = env.waves_controls();
        if !plain && waves {
            let state = super::button::control_state(env.disabled, false, false, focused);
            let themed = env.state_color(&Token::TextFieldBackground, state);
            let ring = cx.state::<TextFieldState>().ring.shown(&env, focused);
            super::waves_controls::field(cx, rect, focused, ring, themed);
        } else if !plain {
            let shape = Shape::RoundedRectangle(CornerRadii::all(6.0));
            let state = super::button::control_state(env.disabled, false, false, focused);
            let bg = env
                .state_color(&Token::TextFieldBackground, state)
                .unwrap_or_else(|| env.color(&Token::TextFieldBackground.into()));
            cx.list().fill(shape, rect, bg);
            cx.list()
                .stroke(shape, rect, env.color(&Token::Separator.into()), 1.0);
        }
        let st = cx.state::<TextFieldState>();
        let area = st.area;
        let origin = Point::new(area.x() - st.scroll, area.y());
        let view = st.view.clone();
        let placeholder = st.placeholder.clone();
        let empty = view.empty && view.compose.is_none();
        let list = cx.list();
        list.push(DrawCommand::PushClip {
            shape: Shape::Rectangle,
            rect: area,
        });
        if focused {
            let sel = env.color(&Token::Selection.into());
            for r in &view.selection {
                list.fill(
                    Shape::Rectangle,
                    r.translate(veka_foundation::Vector::new(origin.x, origin.y)),
                    sel,
                );
            }
        }
        if empty {
            if let Some(p) = placeholder {
                p.draw(list, area.origin);
            }
        } else {
            view.layout.draw(list, origin);
        }
        for r in &view.warnings {
            let line = Rect::new(origin.x + r.x(), origin.y + r.max_y() - 2.0, r.width(), 2.);
            list.fill(Shape::Rectangle, line, env.color(&Token::Yellow.into()));
        }
        if !view.misspelled.is_empty() {
            let red = env.color(&Token::Red.into());
            for r in &view.misspelled {
                let path = squiggle(origin.x + r.x(), origin.x + r.max_x(), origin.y + r.max_y() - 1.5);
                list.stroke_path(
                    std::sync::Arc::new(path),
                    red,
                    veka_graphics::StrokeStyle::new(1.0),
                );
            }
        }
        if let Some(c) = view.compose {
            let line = Rect::new(c.x(), c.max_y() - 1.5, c.width(), 1.0)
                .translate(veka_foundation::Vector::new(origin.x, origin.y));
            list.fill(Shape::Rectangle, line, env.text_style().color);
        }
        // En lecture seule, pas de curseur : seulement la sélection.
        if focused
            && !env.text_read_only
            && let Some(c) = view.cursor
        {
            let accent = env.accent_for(Token::TextFieldAccent);
            list.fill(
                Shape::Rectangle,
                c.translate(veka_foundation::Vector::new(origin.x, origin.y)),
                accent,
            );
        }
        list.push(DrawCommand::PopClip);
        // In Abstract Waves the field draws its own ring, under the text.
        if focused && !plain && !waves {
            crate::views::paint_focus_ring(cx, rect);
        }
    }

    fn pointer(&self, cx: &mut EventCx<'_>, event: PointerEvent) -> EventResult {
        if let Some(r) = self.option_click(cx, event) {
            return r;
        }
        let r = self.pointer_inner(cx, event);
        let r = reveal_if(self.multiline && !matches!(event, PointerEvent::Up { .. }), r);
        let r = self.report_selection(cx, r);
        self.report_cursor(cx, r)
    }

    fn key(&self, cx: &mut EventCx<'_>, event: &KeyEvent) -> EventResult {
        let r = self.key_inner(cx, event);
        let r = reveal_if(self.multiline, r);
        let r = self.report_selection(cx, r);
        self.report_cursor(cx, r)
    }

    fn message(&self, cx: &mut EventCx<'_>, message: &dyn std::any::Any) -> EventResult {
        let Some(c) = message.downcast_ref::<crate::views::ContextRequest>() else {
            return EventResult::default();
        };
        let Some(menu) = cx.env().spell_menu.clone() else {
            return EventResult::default();
        };
        let p = Self::text_point(cx.state::<TextFieldState>(), c.position);
        let (state, text) = cx.state_and_text::<TextFieldState>();
        let at = state.buffer.as_mut().map(|b| b.offset_at(text, p));
        let range = at.and_then(|at| state.spell.iter().find(|r| r.start <= at && at <= r.end).cloned());
        let value = state.spell_text.clone().map(|(t, _)| t).unwrap_or_default();
        let target = range.and_then(|r| {
            let word = value.get(r.clone())?.to_owned();
            let (get, set) = (self.get.clone(), self.set.clone());
            let replace = Rc::new(move |with: &str| {
                let now = get();
                if now.get(r.clone()).is_some() {
                    set(format!("{}{}{}", &now[..r.start], with, &now[r.end..]));
                }
            });
            Some(crate::spell::SpellTarget {
                suggestions: crate::spell::suggestions(&word),
                word,
                replace,
            })
        });
        menu.hit.set(target.is_some());
        EventResult {
            handled: true,
            action: Some(Action::new(move || (menu.target)(target.clone()))),
            // The request goes on to the menu around.
            message: Some(Rc::new(*c)),
            ..Default::default()
        }
    }

    fn window_undo(&self, cx: &mut EventCx<'_>, redo: bool) -> Option<EventResult> {
        if !self.multiline || !cx.env().window_undo {
            return None;
        }
        let action = self.undo(cx, redo);
        let r = reveal_if(true, result(true, action));
        let r = self.report_selection(cx, r);
        Some(self.report_cursor(cx, r))
    }

    fn text_input(&self, cx: &mut EventCx<'_>, input: &TextInput) -> EventResult {
        let r = self.text_input_inner(cx, input);
        let r = reveal_if(self.multiline, r);
        let r = self.report_selection(cx, r);
        self.report_cursor(cx, r)
    }

    fn focus_changed(&self, cx: &mut EventCx<'_>, focused: bool) -> EventResult {
        // As on macOS: the typing of the field becomes one step of the window's history when it loses
        // the focus (a code editor under `.window_undo` keeps its own).
        let env = cx.env();
        let track = !self.secure && !env.text_read_only && !(self.multiline && env.window_undo);
        let manager = env.undo_manager.clone();
        let motion = env.waves_controls() && !env.text_field_plain && !env.reduces_motion();
        let get = self.get.clone();
        let st = cx.state::<TextFieldState>();
        let value = st.draft.clone().unwrap_or_else(|| get());
        let typed = if focused {
            st.focus_value = track.then_some(value);
            None
        } else {
            st.focus_value
                .take()
                .filter(|old| track && *old != value)
                .map(|old| (old, value))
        };
        if typed.is_some() {
            st.undo.clear();
            st.redo.clear();
        }
        st.has_focus = focused;
        st.ring.start();
        let animate = !self.multiline && motion;
        let commit = if focused { None } else { self.commit(cx) };
        let editing = cx.env().on_editing_changed.clone();
        if commit.is_none() && editing.is_none() && typed.is_none() {
            return EventResult {
                animate,
                ..Default::default()
            };
        }
        let set = self.set.clone();
        let action = Action::new(move || {
            if let Some(c) = &commit {
                c.call();
            }
            if let Some((old, new)) = &typed {
                let m = manager.clone().unwrap_or_else(crate::UndoManager::current);
                register_typing(&m, set.clone(), old.clone(), new.clone());
            }
            if let Some(e) = &editing {
                (e.0)(focused);
            }
        });
        EventResult {
            repaint: true,
            relayout: true,
            action: Some(action),
            animate,
            ..Default::default()
        }
    }

    fn tick(&self, cx: &mut EventCx<'_>) -> crate::primitive::TickResult {
        let now = cx.now();
        let st = cx.state::<TextFieldState>();
        let focused = st.has_focus;
        crate::primitive::TickResult {
            repaint: true,
            active: st.ring.step(focused, now),
            ..Default::default()
        }
    }

    fn update_env(&self, env: &mut crate::env::EnvironmentEdit<'_>) -> bool {
        if !self.multiline && !env.text_field_plain {
            super::ControlSize::apply(env);
        }
        true
    }

    fn reveal_rect(&self, state: &dyn std::any::Any, _rect: Rect) -> Option<Rect> {
        let st = state.downcast_ref::<TextFieldState>()?;
        let c = st.view.cursor.or(st.view.selection.last().copied())?;
        Some(c.translate(veka_foundation::Vector::new(st.area.x() - st.scroll, st.area.y())))
    }
}

/// Registers the step that puts `old` back in a field's text, and whose own undo puts back `new`.
fn register_typing(m: &crate::UndoManager, set: Rc<dyn Fn(String)>, old: String, new: String) {
    let manager = m.clone();
    m.register(crate::undo::TYPING, move || {
        set(old.clone());
        register_typing(&manager, set.clone(), new.clone(), old.clone());
    });
}

impl TextFieldPrim {
    /// Writes the draft of a deferred field to its state (the end of editing), and forgets it.
    /// Writes the draft of a value field. Its typing is then one change of the bound value, so the field
    /// forgets its own undo steps: the next Undo goes to the window (the document a plugin's inspector
    /// edits), like the field editor of AppKit at the end of editing.
    fn commit(&self, cx: &mut EventCx<'_>) -> Option<Action> {
        let st = cx.state::<TextFieldState>();
        let draft = st.draft.take()?;
        st.undo.clear();
        st.redo.clear();
        Some(self.write(draft))
    }

    /// The field has an undo (or redo) step of its own.
    fn can_undo(&self, cx: &mut EventCx<'_>, redo: bool) -> bool {
        if cx.env().text_read_only {
            return false;
        }
        let st = cx.state::<TextFieldState>();
        if redo {
            !st.redo.is_empty()
        } else {
            !st.undo.is_empty()
        }
    }

    /// If the selection moved, writes it to `.text_selection`.
    fn report_selection(&self, cx: &mut EventCx<'_>, mut r: EventResult) -> EventResult {
        let Some(binding) = cx.env().text_selection.clone() else {
            return r;
        };
        let st = cx.state::<TextFieldState>();
        let Some(sel) = st.buffer.as_ref().map(EditBuffer::selection) else {
            return r;
        };
        if st.synced.as_ref() == Some(&sel) {
            return r;
        }
        st.synced = Some(sel.clone());
        let previous = r.action.take();
        r.action = Some(Action::new(move || {
            if let Some(a) = &previous {
                a.call();
            }
            if (binding.0.get)() != Some(sel.clone()) {
                (binding.0.set)(Some(sel.clone()));
            }
        }));
        r
    }

    /// Si le curseur a bougé depuis le dernier appel, ajoute l'appel de `.on_cursor_change` aux actions.
    fn report_cursor(&self, cx: &mut EventCx<'_>, mut r: EventResult) -> EventResult {
        let Some(handler) = cx.env().on_cursor.clone() else {
            return r;
        };
        let st = cx.state::<TextFieldState>();
        let Some(b) = st.buffer.as_ref() else { return r };
        let Some(local) = st.view.cursor.or(st.view.selection.last().copied()) else {
            return r;
        };
        let rect = local.translate(veka_foundation::Vector::new(st.area.x() - st.scroll, st.area.y()));
        let info = CursorInfo::locate(&b.text(), b.selection().end, rect);
        if st.reported == Some(info) {
            return r;
        }
        st.reported = Some(info);
        let previous = r.action.take();
        r.action = Some(Action::new(move || {
            if let Some(a) = &previous {
                a.call();
            }
            (handler.0)(info);
        }));
        r
    }

    /// A press on a draggable number field that is not focused: a drag changes the value, a click
    /// takes the focus to type.
    fn number_pointer(&self, cx: &mut EventCx<'_>, event: PointerEvent) -> Option<EventResult> {
        let drag = self.number_drag.as_ref()?;
        if cx.is_focused() {
            return None;
        }
        let modifiers = cx.modifiers();
        Some(match event {
            PointerEvent::Down { position } => {
                let v = (drag.get)();
                cx.state::<TextFieldState>().number_press = Some((position.x, v, false));
                result(true, None)
            }
            PointerEvent::Move { position, .. } => {
                let Some((x0, v0, active)) = cx.state::<TextFieldState>().number_press else {
                    return Some(EventResult::default());
                };
                let dx = position.x - x0;
                if !active && dx.abs() < DRAG_START {
                    return Some(result(true, None));
                }
                cx.state::<TextFieldState>().number_press = Some((x0, v0, true));
                let mut step = drag.step;
                if modifiers.contains(Modifiers::SHIFT) {
                    step *= 10.0;
                }
                if modifiers.contains(Modifiers::ALT) {
                    step *= 0.1;
                }
                let mut v = v0 + f64::from(dx) * step;
                if drag.format.style == NumberStyle::Integer {
                    v = v.round();
                } else if let Some(p) = drag.format.precision {
                    let k = 10f64.powi(p as i32);
                    v = (v * k).round() / k;
                }
                if let Some((lo, hi)) = drag.format.range {
                    v = v.clamp(lo, hi);
                }
                let set = drag.set.clone();
                let get = drag.get.clone();
                let mut r = result(true, None);
                if (get() - v).abs() > f64::EPSILON {
                    r.action = Some(Action::new(move || set(v)));
                }
                r.repaint = true;
                r.relayout = true;
                r
            }
            PointerEvent::Up { .. } => {
                let press = cx.state::<TextFieldState>().number_press.take();
                let mut r = result(true, None);
                // A click: type in the field, its text all chosen.
                r.take_focus = matches!(press, Some((_, _, false)));
                r
            }
            _ => EventResult::default(),
        })
    }

    /// An Option press with `.on_option_click`: tells where, without moving the cursor or scrolling to it.
    fn option_click(&self, cx: &mut EventCx<'_>, event: PointerEvent) -> Option<EventResult> {
        let position = match event {
            PointerEvent::Down { position } => position,
            // The rest of the gesture: nothing moves, no cursor is reported.
            PointerEvent::Up { .. } if cx.state::<TextFieldState>().option_press => {
                cx.state::<TextFieldState>().option_press = false;
                return Some(result(true, None));
            }
            PointerEvent::Move { .. } if cx.state::<TextFieldState>().option_press => {
                return Some(result(true, None));
            }
            _ => return None,
        };
        if self.secure || !cx.modifiers().contains(Modifiers::ALT) {
            return None;
        }
        let handler = cx.env().on_option_click.clone()?;
        cx.state::<TextFieldState>().option_press = true;
        let style = self.style(cx.env());
        let p = Self::text_point(cx.state::<TextFieldState>(), position);
        let (st, text) = cx.state_and_text::<TextFieldState>();
        let b = st.buffer(&style, false);
        let offset = b.offset_at(text, p);
        let info = CursorInfo::locate(&b.text(), offset, Rect::new(position.x, position.y, 1.0, 1.0));
        Some(result(true, Some(Action::new(move || (handler.0)(info)))))
    }

    fn pointer_inner(&self, cx: &mut EventCx<'_>, event: PointerEvent) -> EventResult {
        if let Some(r) = self.number_pointer(cx, event) {
            return r;
        }
        match event {
            PointerEvent::Down { position } => {
                let now = cx.now();
                let p = Self::text_point(cx.state::<TextFieldState>(), position);
                let st = cx.state::<TextFieldState>();
                // Double-clic : le mot sous le pointeur (pas pour un champ secret).
                let double = !self.secure
                    && st.last_down.is_some_and(|(t, at)| {
                        now - t <= DOUBLE_CLICK
                            && (at.x - position.x).abs() <= 4.0
                            && (at.y - position.y).abs() <= 4.0
                    });
                st.last_down = if double { None } else { Some((now, position)) };
                st.dragging = !double;
                let op = if double {
                    EditOp::SelectWordAt(p)
                } else {
                    EditOp::MoveTo(p)
                };
                let a = self.edit(cx, &[op], false);
                result(true, a)
            }
            PointerEvent::Move { position, .. } if cx.state::<TextFieldState>().dragging => {
                let p = Self::text_point(cx.state::<TextFieldState>(), position);
                let a = self.edit(cx, &[EditOp::ExtendTo(p)], false);
                result(true, a)
            }
            PointerEvent::Up { .. } => {
                cx.state::<TextFieldState>().dragging = false;
                result(true, None)
            }
            _ => EventResult::default(),
        }
    }

    fn key_inner(&self, cx: &mut EventCx<'_>, event: &KeyEvent) -> EventResult {
        if !cx.is_focused() {
            return EventResult::default();
        }
        let m = event.modifiers;
        let shift = m.contains(Modifiers::SHIFT);
        let command = m.contains(Modifiers::COMMAND);
        // Aller de mot en mot : ⌥ sur le Mac, Ctrl ailleurs.
        let word_mod = if cfg!(target_os = "macos") {
            Modifiers::ALT
        } else {
            Modifiers::CONTROL
        };
        let word = m.contains(word_mod);
        // ⌘← et ⌘→ vont au début et à la fin de la ligne sur le Mac.
        let line = cfg!(target_os = "macos") && m.contains(Modifiers::META);
        let multi = self.multiline;
        // Plusieurs lignes : ⌘↑ / ⌘↓ (Mac) et Ctrl+Origine / Fin (ailleurs) vont au début et à la fin du
        // texte ; Origine, Fin, ⌘← et ⌘→ au début et à la fin de la ligne.
        let to_text = if cfg!(target_os = "macos") {
            m.contains(Modifiers::META)
        } else {
            m.contains(Modifiers::CONTROL)
        };
        let mac = cfg!(target_os = "macos");
        let ops: &[EditOp<'_>] = match event.key {
            Key::ArrowUp if multi && to_text && mac => &[EditOp::Home { select: shift }],
            Key::ArrowDown if multi && to_text && mac => &[EditOp::End { select: shift }],
            Key::ArrowUp if multi => &[EditOp::Up { select: shift }],
            Key::ArrowDown if multi => &[EditOp::Down { select: shift }],
            Key::Home if multi && to_text => &[EditOp::Home { select: shift }],
            Key::End if multi && to_text => &[EditOp::End { select: shift }],
            Key::ArrowLeft if line && multi => &[EditOp::LineStart { select: shift }],
            Key::ArrowRight if line && multi => &[EditOp::LineEnd { select: shift }],
            Key::Home if multi => &[EditOp::LineStart { select: shift }],
            Key::End if multi => &[EditOp::LineEnd { select: shift }],
            Key::Backspace if line && multi => &[EditOp::LineStart { select: true }, EditOp::Backspace],
            Key::Enter if multi => {
                let code = cx.env().code_syntax.is_some();
                return result(
                    true,
                    self.indent(cx, |t, sel| Some(super::indent::enter(t, sel, code)))
                        .flatten(),
                );
            }
            // Plusieurs lignes : Tab et Maj+Tab indentent au lieu de changer de champ (sauf en lecture seule).
            // A value field gives its last value back.
            Key::Escape
                if (self.deferred && cx.state::<TextFieldState>().draft.is_some())
                    || cx.env().on_cancel.is_some() =>
            {
                let cancel = cx.env().on_cancel.clone();
                let st = cx.state::<TextFieldState>();
                st.draft = None;
                st.undo.clear();
                st.redo.clear();
                return EventResult {
                    handled: true,
                    repaint: true,
                    relayout: true,
                    action: cancel,
                    ..Default::default()
                };
            }
            Key::Tab if multi && m.without_shift().is_empty() && !cx.env().text_read_only => {
                return result(
                    true,
                    self.indent(cx, |t, sel| Some(super::indent::tab(t, sel, shift)))
                        .flatten(),
                );
            }
            Key::ArrowLeft if line => &[EditOp::Home { select: shift }],
            Key::ArrowRight if line => &[EditOp::End { select: shift }],
            Key::ArrowLeft => &[EditOp::Left { select: shift, word }],
            Key::ArrowRight => &[EditOp::Right { select: shift, word }],
            Key::Home | Key::ArrowUp => &[EditOp::Home { select: shift }],
            Key::End | Key::ArrowDown => &[EditOp::End { select: shift }],
            Key::Backspace if line => &[EditOp::Home { select: true }, EditOp::Backspace],
            Key::Backspace if word => &[EditOp::BackspaceWord],
            Key::Backspace => &[EditOp::Backspace],
            Key::Delete if word => &[EditOp::DeleteWord],
            Key::Delete => &[EditOp::Delete],
            Key::Enter => {
                let submit = cx.env().on_submit.clone();
                if self.deferred {
                    let commit = self.commit(cx);
                    let action = Action::new(move || {
                        if let Some(c) = &commit {
                            c.call();
                        }
                        if let Some(s) = &submit {
                            s.call();
                        }
                    });
                    return EventResult {
                        handled: true,
                        repaint: true,
                        relayout: true,
                        action: Some(action),
                        ..Default::default()
                    };
                }
                return EventResult {
                    handled: submit.is_some(),
                    repaint: false,
                    action: submit,
                    animate: false,
                    reveal: false,
                    ..Default::default()
                };
            }
            Key::Character(c) if command => {
                return match c {
                    'a' => result(true, self.edit(cx, &[EditOp::SelectAll], false)),
                    'c' | 'x' => {
                        let style = self.style(cx.env());
                        let secure = self.secure;
                        let selected = cx
                            .state::<TextFieldState>()
                            .buffer(&style, secure)
                            .selected_text();
                        let Some(s) = selected else {
                            return result(true, None);
                        };
                        crate::set_clipboard_text(&s);
                        let a = if c == 'x' {
                            self.edit(cx, &[EditOp::Backspace], false)
                        } else {
                            None
                        };
                        result(true, a)
                    }
                    'v' => {
                        let pasted = crate::clipboard_text().unwrap_or_default();
                        // Une seule ligne : les retours à la ligne collés deviennent des espaces.
                        let text = if self.multiline {
                            pasted.replace("\r\n", "\n").replace('\r', "\n")
                        } else {
                            pasted.replace(['\r', '\n'], " ")
                        };
                        result(true, self.edit(cx, &[EditOp::Insert(&text)], false))
                    }
                    // Nothing of its own to undo: Undo goes on to the window (`.window_undo`).
                    'z' | 'y' if !self.can_undo(cx, shift || c == 'y') => EventResult::default(),
                    'z' => result(true, self.undo(cx, shift)),
                    'y' if !cfg!(target_os = "macos") => result(true, self.undo(cx, true)),
                    // Les autres raccourcis (⌘S…) restent aux boutons.
                    _ => EventResult::default(),
                };
            }
            // Les caractères arrivent par `text_input` : la touche est prise ici pour ne pas
            // déclencher un raccourci sans modificateur pendant la frappe.
            Key::Character(_) if !m.contains(Modifiers::CONTROL) && !m.contains(Modifiers::META) => {
                return result(true, None);
            }
            _ => return EventResult::default(),
        };
        let a = self.edit(cx, ops, false);
        result(true, a)
    }

    fn text_input_inner(&self, cx: &mut EventCx<'_>, input: &TextInput) -> EventResult {
        let a = match input {
            // Les caractères de contrôle (le '\t' qui suit Tab…) passent par `key`.
            TextInput::Char(c) if c.is_control() => None,
            TextInput::Char(c) => {
                // Une fermante en début de ligne recule d'un niveau (code seulement).
                let code = self.multiline && cx.env().code_syntax.is_some() && !cx.env().text_read_only;
                let c = *c;
                if code && let Some(a) = self.indent(cx, |t, sel| super::indent::close(t, sel, c)) {
                    return result(true, a);
                }
                let mut buf = [0u8; 4];
                self.edit(cx, &[EditOp::Insert(c.encode_utf8(&mut buf))], true)
            }
            TextInput::Compose { text, cursor } if text.is_empty() => {
                let _ = cursor;
                self.edit(cx, &[EditOp::ClearCompose], false)
            }
            TextInput::Compose { text, cursor } => self.edit(
                cx,
                &[EditOp::Compose {
                    text,
                    cursor: *cursor,
                }],
                false,
            ),
            TextInput::Commit(text) => self.edit(cx, &[EditOp::ClearCompose, EditOp::Insert(text)], false),
        };
        result(true, a)
    }
}

impl TextFieldPrim {
    /// La zone à donner à la fenêtre de l'IME, en coordonnées de la fenêtre.
    pub fn ime_area(st: &TextFieldState) -> Rect {
        let origin = Point::new(st.area.x() - st.scroll, st.area.y());
        let a = st
            .view
            .ime_area
            .translate(veka_foundation::Vector::new(origin.x, origin.y));
        if a.width() <= 0.0 && a.height() <= 0.0 {
            Rect::new(st.area.x(), st.area.y(), 1.0, st.area.height())
        } else {
            a
        }
    }
}

/// Un champ de texte d'une ligne, relié à un état : `TextField("Nom", nom)`, comme
/// `TextField("Nom", text: $nom)` de SwiftUI.
pub fn TextField(placeholder: impl Into<String>, text: impl Into<Bind<String>>) -> Element {
    field(
        crate::localization::localized(placeholder.into()),
        text.into(),
        false,
    )
}

/// Un champ dont le texte est caché par des points, comme `SecureField` de SwiftUI. Son texte ne se copie pas.
pub fn SecureField(placeholder: impl Into<String>, text: impl Into<Bind<String>>) -> Element {
    field(
        crate::localization::localized(placeholder.into()),
        text.into(),
        true,
    )
}

fn field(placeholder: String, text: Bind<String>, secure: bool) -> Element {
    Element::new(prim(placeholder, text, secure, false), Vec::new())
}

fn prim(placeholder: String, text: Bind<String>, secure: bool, multiline: bool) -> TextFieldPrim {
    TextFieldPrim {
        placeholder,
        get: text.get,
        set: text.set,
        secure,
        multiline,
        deferred: false,
        number_drag: None,
    }
}

/// Un texte sur plusieurs lignes, relié à un état : `TextEditor(notes)`, comme `TextEditor(text: $notes)`
/// de SwiftUI. Entrée va à la ligne, les lignes se coupent à la largeur, et sa `ScrollView` suit le
/// curseur. Il prend la place proposée (240 × 120 sans proposition) : `.frame(…)` règle sa taille.
///
/// On an [`AttributedString`](crate::views::AttributedString), the text keeps its styles and ⌘B, ⌘I and
/// ⌘U change them.
pub fn TextEditor<T: super::TextEditorValue>(text: impl Into<Bind<T>>) -> Element {
    T::text_editor(text.into())
}

impl super::TextEditorValue for String {
    fn text_editor(value: Bind<String>) -> Element {
        text_editor_element(prim(String::new(), value, false, true))
    }
}

/// Un `TextEditor` autour de son primitive (sert aussi au `.vk` et au C).
pub fn text_editor_element(prim: TextFieldPrim) -> Element {
    editor_frame(Element::new(prim, Vec::new()))
}

/// The frame and the scroll view around the inside of a `TextEditor`.
pub(crate) fn editor_frame(inside: Element) -> Element {
    let scroll = Element::new(
        crate::views::ScrollViewPrim {
            axes: crate::views::ScrollAxes::VERTICAL,
            on_offset: None,
            on_geometry: None,
            fill_viewport: true,
            position: None,
        },
        vec![inside],
    );
    Element::new(EditorFrame, vec![scroll])
}

/// Le cadre d'un `TextEditor` : le fond, le bord et l'anneau du focus, autour de sa `ScrollView`.
#[derive(Clone, Debug, PartialEq)]
pub struct EditorFrame;

impl Primitive for EditorFrame {
    fn name(&self) -> &'static str {
        "TextEditorFrame"
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        let size = Size::new(
            p.width.unwrap_or(EDITOR_IDEAL.width),
            p.height.unwrap_or(EDITOR_IDEAL.height),
        );
        if let Some(&child) = cx.children().first() {
            cx.measure(child, Proposal::exact(size));
        }
        size
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        if let Some(&child) = cx.children().first() {
            cx.measure(child, Proposal::exact(rect.size));
            cx.place(child, rect);
        }
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        let env = cx.env().clone();
        let plain = env.text_field_plain;
        let waves = env.waves_controls();
        let shape = Shape::RoundedRectangle(CornerRadii::all(if waves {
            super::waves_controls::field_radius(&env, rect)
        } else {
            6.0
        }));
        if !plain && waves {
            let focused = cx.contains_focus();
            super::waves_controls::field(cx, rect, focused, f32::from(u8::from(focused)), None);
        } else if !plain {
            cx.list()
                .fill(shape, rect, env.color(&Token::TextFieldBackground.into()));
        }
        // Le texte et ses barres restent dans les coins arrondis.
        cx.list().push(DrawCommand::PushClip {
            shape: if plain { Shape::Rectangle } else { shape },
            rect,
        });
        cx.paint_children();
        cx.list().push(DrawCommand::PopClip);
        if !plain && !waves {
            cx.list()
                .stroke(shape, rect, env.color(&Token::Separator.into()), 1.0);
            if cx.contains_focus() {
                crate::views::paint_focus_ring(cx, rect);
            }
        }
    }
}

/// Le primitive de `.on_submit` et `.text_field_style` : une valeur d'environnement pour les champs.
#[derive(Clone, Debug, PartialEq)]
pub enum FieldEnv {
    OnSubmit(Action),
    OnCancel(Action),
    Plain(bool),
    ReadOnly(bool),
    WindowUndo(bool),
    Syntax(Option<super::CodeSyntax>),
    Warnings(Rc<[Range<usize>]>),
    OnCursor(CursorHandler),
    OnOptionClick(CursorHandler),
    OnEditing(EditingHandler),
    Selection(SelectionBinding),
    SpellChecking(bool),
    SpellMenu(crate::spell::SpellMenu),
}

impl Primitive for FieldEnv {
    fn name(&self) -> &'static str {
        match self {
            FieldEnv::OnSubmit(_) => "onSubmit",
            FieldEnv::OnCancel(_) => "onCancel",
            FieldEnv::Plain(_) => "textFieldStyle",
            FieldEnv::ReadOnly(_) => "readOnly",
            FieldEnv::WindowUndo(_) => "windowUndo",
            FieldEnv::Warnings(_) => "codeWarnings",
            FieldEnv::Syntax(_) => "codeHighlighting",
            FieldEnv::OnCursor(_) => "onCursorChange",
            FieldEnv::OnOptionClick(_) => "onOptionClick",
            FieldEnv::OnEditing(_) => "onEditingChanged",
            FieldEnv::Selection(_) => "textSelection",
            FieldEnv::SpellChecking(_) => "spellChecking",
            FieldEnv::SpellMenu(_) => "spellMenu",
        }
    }

    fn update_env(&self, env: &mut crate::env::EnvironmentEdit<'_>) -> bool {
        match self {
            FieldEnv::OnSubmit(a) => env.on_submit = Some(a.clone()),
            FieldEnv::OnCancel(a) => env.on_cancel = Some(a.clone()),
            FieldEnv::Plain(p) => env.text_field_plain = *p,
            FieldEnv::ReadOnly(r) => env.text_read_only = *r,
            FieldEnv::WindowUndo(w) => env.window_undo = *w,
            FieldEnv::Warnings(ranges) => env.code_warnings = ranges.clone(),
            FieldEnv::Syntax(s) => env.code_syntax = *s,
            FieldEnv::OnCursor(h) => env.on_cursor = Some(h.clone()),
            FieldEnv::OnOptionClick(h) => env.on_option_click = Some(h.clone()),
            FieldEnv::OnEditing(h) => env.on_editing_changed = Some(h.clone()),
            FieldEnv::Selection(b) => env.text_selection = Some(b.clone()),
            FieldEnv::SpellChecking(on) => env.spell_checking = *on,
            FieldEnv::SpellMenu(m) => env.spell_menu = Some(m.clone()),
        }
        true
    }
}

impl Element {
    /// Action on Escape in a text field of the subtree, after a value field dropped what was typed.
    pub fn on_cancel(self, action: impl FnMut() + 'static) -> Element {
        self.wrap(FieldEnv::OnCancel(Action::new(action)))
    }

    /// Action à l'appui sur Entrée dans un champ de texte du sous-arbre, comme `.onSubmit` de SwiftUI.
    pub fn on_submit(self, action: impl FnMut() + 'static) -> Element {
        self.wrap(FieldEnv::OnSubmit(Action::new(action)))
    }

    /// Les champs de texte du sous-arbre sans cadre (`true`, `.textFieldStyle(.plain)`), ou avec le cadre
    /// arrondi (`false`, `.roundedBorder`, par défaut).
    pub fn text_field_style_plain(self, plain: bool) -> Element {
        self.wrap(FieldEnv::Plain(plain))
    }

    /// Le code des `Text` et `TextEditor` du sous-arbre est coloré (mots-clés, chaînes, nombres, commentaires…),
    /// en clair comme en sombre ; `None` l'enlève.
    pub fn code_highlighting(self, syntax: impl Into<Option<super::CodeSyntax>>) -> Element {
        self.wrap(FieldEnv::Syntax(syntax.into()))
    }

    /// Appelle `f` quand le curseur d'un `TextEditor` du sous-arbre bouge : sa ligne, sa colonne et son
    /// rectangle dans la fenêtre (de quoi placer une complétion avec `.popover`).
    pub fn on_cursor_change(self, f: impl Fn(CursorInfo) + 'static) -> Element {
        self.wrap(FieldEnv::OnCursor(CursorHandler(Rc::new(f))))
    }

    /// Calls `f` on an Option click (Alt click on Windows) in a text field of the subtree, with the place
    /// clicked: its line, column and byte offset, and the pointer as a rectangle of the window. The cursor
    /// does not move: a code editor shows help about the word there, as Xcode's Quick Help.
    pub fn on_option_click(self, f: impl Fn(CursorInfo) + 'static) -> Element {
        self.wrap(FieldEnv::OnOptionClick(CursorHandler(Rc::new(f))))
    }

    /// Calls `f(true)` when a text field of the subtree begins editing (takes the focus) and `f(false)` when
    /// it ends (Enter on a value field, another click, Tab), like SwiftUI's `onEditingChanged`: one undo
    /// step per edit.
    pub fn on_editing_changed(self, f: impl Fn(bool) + 'static) -> Element {
        self.wrap(FieldEnv::OnEditing(EditingHandler(Rc::new(f))))
    }

    /// The selection of the text fields of the subtree, both ways, in bytes of their text (an empty range
    /// is the cursor), like SwiftUI's `TextField(text:selection:)`. Set it to `Some(0..text.len())` to
    /// select everything.
    pub fn text_selection(self, selection: impl Into<super::Bind<Option<Range<usize>>>>) -> Element {
        self.wrap(FieldEnv::Selection(SelectionBinding(selection.into())))
    }

    /// The text fields of the subtree check their spelling in the language of the app (`true`), as
    /// SwiftUI's `.autocorrectionDisabled(false)` on macOS: the words the checker of the system does not
    /// know are underlined in red, and a right click on one offers its corrections, « Learn Spelling »
    /// and « Ignore Spelling ». Secure fields are never checked.
    pub fn spell_checking(self, on: bool) -> Element {
        let inner = self.wrap(FieldEnv::SpellChecking(on));
        if !on {
            return inner;
        }
        let key = inner.key.clone();
        let mut e = crate::component(move || {
            let target: crate::State<Option<crate::spell::SpellTarget>> = crate::State::new(None);
            // Read at once by `.context_menu_accepts`: the state changes only after the event.
            let hit: crate::State<Rc<std::cell::Cell<bool>>> = crate::State::new(Rc::default());
            let hit = hit.get();
            let seen = hit.clone();
            let menu = crate::spell::SpellMenu {
                hit,
                target: Rc::new(move |t: Option<crate::spell::SpellTarget>| target.set(t)),
            };
            let done: Rc<dyn Fn()> = Rc::new(move || target.set(None));
            let items = target
                .get()
                .map(|t| spell_menu_items(t, done))
                .unwrap_or_default();
            inner
                .clone()
                .wrap(FieldEnv::SpellMenu(menu))
                .context_menu_accepts(move |_| seen.get())
                .context_menu(items)
        });
        e.key = key;
        e
    }

    /// Les champs de texte du sous-arbre en lecture seule (`true`) : le texte se sélectionne et se copie
    /// (clic, glisser, Maj + flèches, ⌘A, ⌘C), mais la frappe, le collage et les annulations ne le changent pas.
    pub fn read_only(self, read_only: bool) -> Element {
        self.wrap(FieldEnv::ReadOnly(read_only))
    }

    /// The `TextEditor`s of the subtree also take Undo and Redo (menu or shortcut) when the focus is
    /// elsewhere in the window and nothing else takes them: the code of a document, undone from its preview
    /// or a panel as well.
    pub fn window_undo(self, window_undo: bool) -> Element {
        self.wrap(FieldEnv::WindowUndo(window_undo))
    }
}

/// The lines of the menu of a misspelled word: its corrections, then Learn and Ignore.
fn spell_menu_items(t: crate::spell::SpellTarget, done: Rc<dyn Fn()>) -> Vec<Element> {
    let mut items: Vec<Element> = Vec::new();
    if t.suggestions.is_empty() {
        items.push(super::Button("No Guesses Found", || {}).disabled(true));
    }
    for s in t.suggestions.iter().take(6) {
        let (replace, s, done) = (t.replace.clone(), s.clone(), done.clone());
        items.push(super::Button(s.clone(), move || {
            replace(&s);
            done();
        }));
    }
    items.push(super::Divider());
    let (word, d) = (t.word.clone(), done.clone());
    items.push(super::Button("Learn Spelling", move || {
        crate::spell::learn_spelling(&word);
        d();
    }));
    let word = t.word;
    items.push(super::Button("Ignore Spelling", move || {
        crate::spell::ignore_spelling(&word);
        done();
    }));
    items
}

// --- Value fields (`TextField(value:format:)`) ---------------------------------------------------------

/// How a value field shows its number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumberStyle {
    /// `12.5`.
    Number,
    /// `50%` for 0.5.
    Percent,
    /// A whole number: `12`.
    Integer,
}

/// The format of a value field, like SwiftUI's `.number`, `.percent`: `NumberFormat::number().precision(2)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NumberFormat {
    pub style: NumberStyle,
    /// Digits after the decimal point; `None`: as many as needed (up to 6).
    pub precision: Option<u8>,
    /// The values allowed: a value typed outside is brought back inside.
    pub range: Option<(f64, f64)>,
    /// Dragging the field sideways changes the value by this much per point (`.draggable(step)`).
    pub drag: Option<f64>,
}

impl NumberFormat {
    pub const fn number() -> Self {
        NumberFormat {
            style: NumberStyle::Number,
            precision: None,
            range: None,
            drag: None,
        }
    }

    pub const fn percent() -> Self {
        NumberFormat {
            style: NumberStyle::Percent,
            precision: None,
            range: None,
            drag: None,
        }
    }

    pub const fn integer() -> Self {
        NumberFormat {
            style: NumberStyle::Integer,
            precision: None,
            range: None,
            drag: None,
        }
    }

    /// Always `digits` after the decimal point.
    pub const fn precision(mut self, digits: u8) -> Self {
        self.precision = Some(digits);
        self
    }

    /// The field can be dragged sideways to change the value by `step` per point (Shift: ×10, Alt:
    /// ×0.1), as the number fields of an inspector; a click without dragging types in it.
    pub const fn draggable(mut self, step: f64) -> Self {
        self.drag = Some(step);
        self
    }

    /// The values allowed.
    pub fn range(mut self, range: std::ops::RangeInclusive<f64>) -> Self {
        self.range = Some((*range.start(), *range.end()));
        self
    }

    /// The text of `v`.
    pub fn format(&self, v: f64) -> String {
        let digits = |v: f64| match self.precision {
            Some(p) => format!("{:.*}", p as usize, v),
            None => {
                let s = format!("{v:.6}");
                let s = s.trim_end_matches('0').trim_end_matches('.');
                if s == "-0" { "0".to_owned() } else { s.to_owned() }
            }
        };
        match self.style {
            NumberStyle::Number => digits(v),
            NumberStyle::Percent => format!("{}%", digits(v * 100.0)),
            NumberStyle::Integer => format!("{}", v.round() as i64),
        }
    }

    /// The value of `text`, brought into the range; `None` if it is not a number. A comma works as a
    /// decimal point, spaces are ignored, and a percent may end with `%`.
    pub fn parse(&self, text: &str) -> Option<f64> {
        let t: String = text
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '\u{202f}')
            .map(|c| if c == ',' { '.' } else { c })
            .collect();
        let (t, percent) = match t.strip_suffix('%') {
            Some(t) => (t.to_owned(), true),
            None => (t, false),
        };
        let mut v: f64 = t.parse().ok().filter(|v: &f64| v.is_finite())?;
        if percent || self.style == NumberStyle::Percent {
            v /= 100.0;
        }
        if self.style == NumberStyle::Integer {
            v = v.round();
        }
        if let Some((lo, hi)) = self.range {
            v = v.clamp(lo, hi);
        }
        Some(v)
    }
}

/// A number a value field can edit.
pub trait FieldValue: Copy + PartialEq + 'static {
    fn to_f64(self) -> f64;
    fn from_f64(v: f64) -> Self;
}

macro_rules! field_value {
    ($($t:ty),*) => {$(
        impl FieldValue for $t {
            fn to_f64(self) -> f64 {
                self as f64
            }
            fn from_f64(v: f64) -> Self {
                v as $t
            }
        }
    )*};
}
field_value!(f64, f32, i64, i32, u32, u64, usize);

/// A field that edits a number, like SwiftUI's `TextField("Width", value: $width, format: .number)`. The
/// value is written at the end of editing (Enter, another click, Tab); text that is not a number gives
/// the last value back, and so does Escape.
pub fn TextFieldValue<T: FieldValue>(
    placeholder: impl Into<String>,
    value: State<T>,
    format: NumberFormat,
) -> Element {
    value_field(
        crate::localization::localized(placeholder.into()),
        super::Bind::new(
            move || value.try_with(|v| v.to_f64()).unwrap_or(0.0),
            move |v: f64| {
                let v = T::from_f64(v);
                if value.is_alive() && value.try_with(|old| *old != v).unwrap_or(false) {
                    value.set(v);
                }
            },
        ),
        format,
    )
}

/// A value field on any number binding (`.vk` and C).
pub fn value_field(placeholder: String, value: super::Bind<f64>, format: NumberFormat) -> Element {
    let get = value.get.clone();
    let set = value.set.clone();
    Element::new(
        TextFieldPrim {
            placeholder,
            get: Rc::new(move || format.format(get())),
            set: Rc::new(move |text: String| {
                if let Some(v) = format.parse(&text) {
                    set(v);
                }
            }),
            secure: false,
            multiline: false,
            deferred: true,
            number_drag: format.drag.map(|step| NumberDrag {
                get: value.get.clone(),
                set: value.set.clone(),
                format,
                step,
            }),
        },
        Vec::new(),
    )
}

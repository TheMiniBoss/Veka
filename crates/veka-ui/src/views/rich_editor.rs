//! `TextEditor` on an [`AttributedString`]: the selection keeps its styles, ⌘B, ⌘I and ⌘U (Ctrl outside
//! the Mac) and the Format menu change them.
//!
//! ```
//! # use veka_ui::prelude::*;
//! # fn note() -> impl View {
//! let text = State::new(AttributedString::markdown("A note in **bold**."));
//! TextEditor(text)
//!     .commands(TextFormattingCommands())
//!     .attributed_text_formatting_definition(TextFormattingDefinition {
//!         color: false,
//!         ..Default::default()
//!     })
//! # }
//! ```

use std::any::Any;
use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

use veka_colora::Token;
use veka_foundation::{Insets, Key, Modifiers, Point, Rect, Size, Vector};
use veka_graphics::{DrawCommand, Shape};
use veka_text::{EditOp, RichEditBuffer, RichView};

use super::rich_text::{AttributedString, TextAttributes};
use super::{Bind, TextEditor};
use crate::element::{Action, Element};
use crate::env::Environment;
use crate::primitive::{
    EventCx, EventResult, KeyEvent, LayoutCx, PaintCx, PointerEvent, Primitive, Proposal, TextInput,
};
use crate::state::State;

const PADDING: Insets = Insets::new(6.0, 8.0, 6.0, 8.0);
const IDEAL: Size = Size::new(240.0, 120.0);
const DOUBLE_CLICK: f64 = 0.5;
const UNDO_DEPTH: usize = 200;
/// The kind of the rich text on the clipboard.
pub const RTF: &str = "text/rtf";

/// The styles an editor lets the person give to text, as SwiftUI's
/// `attributedTextFormattingDefinition`: `.attributed_text_formatting_definition(…)`. A style left out
/// is not set by the shortcuts, the Format menu or a paste.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextFormattingDefinition {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strikethrough: bool,
    pub color: bool,
    /// Fonts and sizes.
    pub font: bool,
    pub link: bool,
}

impl Default for TextFormattingDefinition {
    fn default() -> Self {
        Self {
            bold: true,
            italic: true,
            underline: true,
            strikethrough: true,
            color: true,
            font: true,
            link: true,
        }
    }
}

impl TextFormattingDefinition {
    /// No style at all: a plain text.
    pub fn none() -> Self {
        Self {
            bold: false,
            italic: false,
            underline: false,
            strikethrough: false,
            color: false,
            font: false,
            link: false,
        }
    }

    /// `attributes` without what is not allowed.
    pub fn constrain(&self, mut a: TextAttributes) -> TextAttributes {
        if !self.bold {
            a.weight = None;
        }
        if !self.italic {
            a.italic = None;
        }
        if !self.underline {
            a.underline = None;
        }
        if !self.strikethrough {
            a.strikethrough = None;
        }
        if !self.color {
            a.color = None;
        }
        if !self.font {
            a.font = None;
            a.monospaced = None;
            a.tracking = None;
            a.baseline_offset = None;
        }
        if !self.link {
            a.link = None;
        }
        a
    }

    fn allows(&self, format: TextFormat) -> bool {
        match format {
            TextFormat::Bold => self.bold,
            TextFormat::Italic => self.italic,
            TextFormat::Underline => self.underline,
            TextFormat::Strikethrough => self.strikethrough,
        }
    }
}

/// The primitive of `.attributed_text_formatting_definition`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FormattingDefinitionPrim(pub TextFormattingDefinition);

impl Primitive for FormattingDefinitionPrim {
    fn name(&self) -> &'static str {
        "attributedTextFormattingDefinition"
    }

    fn update_env(&self, env: &mut crate::env::EnvironmentEdit<'_>) -> bool {
        env.formatting_definition = self.0;
        true
    }
}

impl Element {
    /// The styles the rich `TextEditor`s inside allow.
    pub fn attributed_text_formatting_definition(self, definition: TextFormattingDefinition) -> Element {
        self.wrap(FormattingDefinitionPrim(definition))
    }
}

/// A style that a shortcut turns on and off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextFormat {
    Bold,
    Italic,
    Underline,
    Strikethrough,
}

impl TextFormat {
    fn is_on(self, a: &TextAttributes) -> bool {
        match self {
            TextFormat::Bold => a.is_bold(),
            TextFormat::Italic => a.is_italic(),
            TextFormat::Underline => a.is_underlined(),
            TextFormat::Strikethrough => a.is_struck(),
        }
    }

    fn set(self, a: &mut TextAttributes, on: bool) {
        match self {
            TextFormat::Bold => a.weight = on.then_some(veka_text::Weight::Bold),
            TextFormat::Italic => a.italic = on.then_some(true),
            TextFormat::Underline => a.underline = on.then(|| Some(Default::default())),
            TextFormat::Strikethrough => a.strikethrough = on.then(|| Some(Default::default())),
        }
    }

    /// Its shortcut, with ⌘ (Ctrl outside the Mac).
    pub fn shortcut(self) -> (Key, Modifiers) {
        match self {
            TextFormat::Bold => (Key::Character('b'), Modifiers::COMMAND),
            TextFormat::Italic => (Key::Character('i'), Modifiers::COMMAND),
            TextFormat::Underline => (Key::Character('u'), Modifiers::COMMAND),
            TextFormat::Strikethrough => (Key::Character('x'), Modifiers::COMMAND | Modifiers::SHIFT),
        }
    }
}

thread_local! {
    static ASKED: RefCell<Vec<TextFormat>> = const { RefCell::new(Vec::new()) };
}

/// Turns `format` on or off in the editor with the focus, after the event: what a line of a menu does.
pub fn toggle_text_format(format: TextFormat) {
    ASKED.with(|a| a.borrow_mut().push(format));
}

pub(crate) fn take_text_formats() -> Vec<TextFormat> {
    ASKED.with(|a| std::mem::take(&mut *a.borrow_mut()))
}

/// The « Format » menu of a rich text editor (Bold, Italic, Underline, Strikethrough), as SwiftUI's
/// `TextFormattingCommands`: `.commands(TextFormattingCommands())`.
#[allow(non_snake_case)]
pub fn TextFormattingCommands() -> Vec<Element> {
    let line = |title: &str, format: TextFormat| {
        let (key, mut modifiers) = format.shortcut();
        // The menu shows the shortcut of this platform.
        if !cfg!(target_os = "macos") {
            let shift = modifiers.contains(Modifiers::SHIFT);
            modifiers = Modifiers::CONTROL;
            if shift {
                modifiers |= Modifiers::SHIFT;
            }
        }
        super::Button(crate::localization::localized(title.to_owned()), move || {
            toggle_text_format(format)
        })
        .wrap(super::MenuShortcutHint { key, modifiers })
    };
    vec![super::CommandMenu(
        "Format",
        vec![
            line("Bold", TextFormat::Bold),
            line("Italic", TextFormat::Italic),
            line("Underline", TextFormat::Underline),
            line("Strikethrough", TextFormat::Strikethrough),
        ],
    )]
}

/// The inside of a rich `TextEditor`.
#[derive(Clone)]
pub struct RichEditorPrim {
    pub get: Rc<dyn Fn() -> AttributedString>,
    pub set: Rc<dyn Fn(AttributedString)>,
}

impl std::fmt::Debug for RichEditorPrim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RichEditorPrim")
    }
}

/// The text being composed, its caret, and the bytes of the model it stands for.
type Composing = (String, Option<(usize, usize)>, Range<usize>);

/// The state of a rich `TextEditor`.
#[derive(Default)]
pub struct RichEditorState {
    buffer: RichEditBuffer,
    view: RichView,
    area: Rect,
    has_focus: bool,
    dragging: bool,
    last_down: Option<(f64, Point)>,
    undo: Vec<(AttributedString, Range<usize>)>,
    redo: Vec<(AttributedString, Range<usize>)>,
    typing: bool,
    typing_break: u64,
    /// The styles chosen for what is typed next (⌘B with nothing selected).
    pending: Option<TextAttributes>,
    /// The text being composed (IME), its caret, and the bytes it stands for.
    compose: Option<Composing>,
    marked: Vec<Rect>,
    /// The value when the field took the focus (its typing becomes one step of the window's history).
    focus_value: Option<AttributedString>,
    synced: Option<Range<usize>>,
}

impl RichEditorState {
    /// The zone of the caret, in the window (where the IME puts its own window).
    pub(crate) fn ime_area(&self) -> Rect {
        self.view
            .caret
            .translate(Vector::new(self.area.x(), self.area.y()))
    }
}

/// The spans of the layout for the attributes of `text`.
fn spans(text: &AttributedString, env: &Environment) -> Vec<(Range<usize>, veka_text::SpanStyle)> {
    text.flattened()
        .into_iter()
        .map(|(r, a)| {
            let link = a.link.as_ref().map(|_| 0);
            (r, a.span(env, link))
        })
        .collect()
}

impl RichEditorPrim {
    /// Lays out `model` (with the composed text in it), the selection kept.
    fn layout(
        st: &mut RichEditorState,
        text: &mut veka_text::TextSystem,
        env: &Environment,
        model: &AttributedString,
    ) {
        let style = env.text_style();
        let width = Some(st.area.width().max(1.0));
        let Some((composed, cursor, at)) = st.compose.clone() else {
            st.buffer
                .set_content(text, &model.text, &spans(model, env), &style, width);
            st.marked.clear();
            st.view = st.buffer.view();
            return;
        };
        let mut shown = model.clone();
        let attributes = st
            .pending
            .clone()
            .unwrap_or_else(|| model.typing_attributes(at.start));
        shown.replace_range(at.clone(), &composed, &attributes);
        st.buffer
            .set_content(text, &shown.text, &spans(&shown, env), &style, width);
        let caret = at.start + cursor.map_or(composed.len(), |c| c.1.min(composed.len()));
        st.buffer.select(caret, caret);
        st.marked = st.buffer.range_rects(at.start..at.start + composed.len());
        st.view = st.buffer.view();
    }

    /// The model, laid out, ready for an operation.
    fn sync(&self, cx: &mut EventCx<'_>) -> AttributedString {
        let model = (self.get)();
        let env = cx.env().clone();
        let (st, text) = cx.state_and_text::<RichEditorState>();
        Self::layout(st, text, &env, &model);
        model
    }

    fn write(&self, model: AttributedString) -> Action {
        let set = self.set.clone();
        Action::new(move || set(model.clone()))
    }

    /// Replaces `range` of the model with `with`, as one step of undo (typing joins the step before).
    fn change(
        &self,
        cx: &mut EventCx<'_>,
        range: Range<usize>,
        with: &AttributedString,
        typing: bool,
    ) -> Option<Action> {
        if cx.env().text_read_only {
            return None;
        }
        let before = self.sync(cx);
        let mut after = before.clone();
        after.replace_with(range.clone(), with);
        if after == before {
            return None;
        }
        let env = cx.env().clone();
        let (st, text) = cx.state_and_text::<RichEditorState>();
        let group = crate::undo::typing_break();
        if !(typing && st.typing && st.typing_break == group) {
            st.typing_break = group;
            st.undo.push((before, st.buffer.selection()));
            if st.undo.len() > UNDO_DEPTH {
                st.undo.remove(0);
            }
        }
        st.redo.clear();
        st.typing = typing;
        Self::layout(st, text, &env, &after);
        let end = range.start + with.text.len();
        st.buffer.select(end, end);
        st.view = st.buffer.view();
        Some(self.write(after))
    }

    /// Types `s` at the selection, with the styles of where it goes.
    fn insert(&self, cx: &mut EventCx<'_>, s: &str, typing: bool) -> Option<Action> {
        let model = self.sync(cx);
        let st = cx.state::<RichEditorState>();
        let range = st.buffer.selection();
        let attributes = st.pending.clone().unwrap_or_else(|| {
            if range.is_empty() {
                model.typing_attributes(range.start)
            } else {
                let mut a = model.attributes_at(range.start);
                a.link = None;
                a
            }
        });
        let mut with = AttributedString::default();
        with.push(s, attributes);
        self.change(cx, range, &with, typing)
    }

    /// Turns `format` on or off: over the selection, or for what is typed next.
    fn toggle(&self, cx: &mut EventCx<'_>, format: TextFormat) -> Option<Action> {
        if cx.env().text_read_only || !cx.env().formatting_definition.allows(format) {
            return None;
        }
        let model = self.sync(cx);
        let st = cx.state::<RichEditorState>();
        let range = st.buffer.selection();
        if range.is_empty() {
            let mut a = st
                .pending
                .clone()
                .unwrap_or_else(|| model.typing_attributes(range.start));
            let on = !format.is_on(&a);
            format.set(&mut a, on);
            st.pending = Some(a);
            return None;
        }
        let on = !model.all(range.clone(), |a| format.is_on(a));
        let mut piece = model.substring(range.clone());
        piece.update_attributes(0..piece.text.len(), |a| format.set(a, on));
        let action = self.change(cx, range.clone(), &piece, false);
        cx.state::<RichEditorState>()
            .buffer
            .select(range.start, range.end);
        let st = cx.state::<RichEditorState>();
        st.view = st.buffer.view();
        action
    }

    fn undo(&self, cx: &mut EventCx<'_>, redo: bool) -> Option<Action> {
        if cx.env().text_read_only {
            return None;
        }
        let current = self.sync(cx);
        let env = cx.env().clone();
        let (st, text) = cx.state_and_text::<RichEditorState>();
        let (old, sel) = if redo { st.redo.pop() } else { st.undo.pop() }?;
        let now = (current, st.buffer.selection());
        if redo {
            st.undo.push(now);
        } else {
            st.redo.push(now);
        }
        st.typing = false;
        st.pending = None;
        Self::layout(st, text, &env, &old);
        st.buffer.select(sel.start, sel.end);
        st.view = st.buffer.view();
        Some(self.write(old))
    }

    fn navigate(&self, cx: &mut EventCx<'_>, op: EditOp<'_>) {
        self.sync(cx);
        let st = cx.state::<RichEditorState>();
        st.buffer.navigate(op);
        st.view = st.buffer.view();
        st.pending = None;
        st.typing = false;
    }

    fn edit(&self, cx: &mut EventCx<'_>, op: EditOp<'_>) -> Option<Action> {
        self.sync(cx);
        let found = cx.state::<RichEditorState>().buffer.replacement(op);
        match found {
            Some((range, with)) => self.change(cx, range, &AttributedString::new(with), false),
            None => {
                self.navigate(cx, op);
                None
            }
        }
    }

    /// The selection as text, and as RTF for the apps that read it.
    fn copy(&self, cx: &mut EventCx<'_>) -> bool {
        let model = self.sync(cx);
        let range = cx.state::<RichEditorState>().buffer.selection();
        if range.is_empty() {
            return false;
        }
        let piece = model.substring(range);
        crate::write_clipboard(
            crate::ClipboardContent::text(piece.text.clone()).with_data(RTF, piece.to_rtf()),
        );
        true
    }

    fn paste(&self, cx: &mut EventCx<'_>) -> Option<Action> {
        let rich = crate::clipboard_data(RTF)
            .and_then(|d| String::from_utf8(d).ok())
            .and_then(|r| AttributedString::from_rtf(&r));
        let definition = cx.env().formatting_definition;
        let Some(mut piece) = rich else {
            let plain = crate::clipboard_text().unwrap_or_default();
            return self.insert(cx, &plain.replace("\r\n", "\n").replace('\r', "\n"), false);
        };
        piece.runs = piece
            .runs
            .into_iter()
            .map(|(r, a)| (r, definition.constrain(a)))
            .collect();
        self.sync(cx);
        let range = cx.state::<RichEditorState>().buffer.selection();
        self.change(cx, range, &piece, false)
    }

    fn key_inner(&self, cx: &mut EventCx<'_>, event: &KeyEvent) -> EventResult {
        if !cx.is_focused() {
            return EventResult::default();
        }
        let mac = cfg!(target_os = "macos");
        let m = event.modifiers;
        let shift = m.contains(Modifiers::SHIFT);
        let command = m.contains(Modifiers::COMMAND);
        let word = m.contains(if mac { Modifiers::ALT } else { Modifiers::CONTROL });
        let line = mac && m.contains(Modifiers::META);
        let to_text = m.contains(if mac { Modifiers::META } else { Modifiers::CONTROL });
        let op = match event.key {
            Key::ArrowUp if to_text && mac => EditOp::Home { select: shift },
            Key::ArrowDown if to_text && mac => EditOp::End { select: shift },
            Key::ArrowUp => EditOp::Up { select: shift },
            Key::ArrowDown => EditOp::Down { select: shift },
            Key::Home if to_text => EditOp::Home { select: shift },
            Key::End if to_text => EditOp::End { select: shift },
            Key::ArrowLeft if line => EditOp::LineStart { select: shift },
            Key::ArrowRight if line => EditOp::LineEnd { select: shift },
            Key::Home => EditOp::LineStart { select: shift },
            Key::End => EditOp::LineEnd { select: shift },
            Key::ArrowLeft => EditOp::Left { select: shift, word },
            Key::ArrowRight => EditOp::Right { select: shift, word },
            Key::Backspace if word => EditOp::BackspaceWord,
            Key::Backspace => EditOp::Backspace,
            Key::Delete if word => EditOp::DeleteWord,
            Key::Delete => EditOp::Delete,
            Key::Enter => return done(self.insert(cx, "\n", false)),
            Key::Tab if m.is_empty() && !cx.env().text_read_only => {
                return done(self.insert(cx, "\t", false));
            }
            Key::Character(c) if command => {
                let format = [
                    TextFormat::Bold,
                    TextFormat::Italic,
                    TextFormat::Underline,
                    TextFormat::Strikethrough,
                ]
                .into_iter()
                .find(|f| {
                    let (key, modifiers) = f.shortcut();
                    key == Key::Character(c) && modifiers.contains(Modifiers::SHIFT) == shift
                });
                if let Some(f) = format {
                    return done(self.toggle(cx, f));
                }
                return match c {
                    'a' => done(self.edit(cx, EditOp::SelectAll)),
                    'c' => {
                        self.copy(cx);
                        done(None)
                    }
                    'x' => {
                        let cut = self.copy(cx);
                        done(if cut {
                            self.edit(cx, EditOp::Backspace)
                        } else {
                            None
                        })
                    }
                    'v' => done(self.paste(cx)),
                    'z' | 'y' => {
                        let redo = shift || c == 'y';
                        let st = cx.state::<RichEditorState>();
                        let has = if redo { &st.redo } else { &st.undo };
                        if has.is_empty() {
                            EventResult::default()
                        } else {
                            done(self.undo(cx, redo))
                        }
                    }
                    _ => EventResult::default(),
                };
            }
            // Characters come by `text_input`: the key is taken so that it runs no shortcut.
            Key::Character(_) if !m.contains(Modifiers::CONTROL) && !m.contains(Modifiers::META) => {
                return done(None);
            }
            _ => return EventResult::default(),
        };
        done(self.edit(cx, op))
    }

    /// Tells `.text_selection` where the selection went.
    fn report(&self, cx: &mut EventCx<'_>, mut r: EventResult) -> EventResult {
        r.reveal = r.handled;
        let Some(binding) = cx.env().text_selection.clone() else {
            return r;
        };
        let st = cx.state::<RichEditorState>();
        let sel = st.buffer.selection();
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

    fn point(cx: &mut EventCx<'_>, position: Point) -> Point {
        let area = cx.state::<RichEditorState>().area;
        Point::new(position.x - area.x(), position.y - area.y())
    }
}

/// The key or the text was taken; `action` writes the new value.
fn done(action: Option<Action>) -> EventResult {
    EventResult {
        handled: true,
        repaint: true,
        relayout: true,
        action,
        ..Default::default()
    }
}

/// Registers the step that puts `old` back, and whose own undo puts back `new`.
fn register_typing(
    m: &crate::UndoManager,
    set: Rc<dyn Fn(AttributedString)>,
    old: AttributedString,
    new: AttributedString,
) {
    let manager = m.clone();
    m.register(crate::undo::TYPING, move || {
        set(old.clone());
        register_typing(&manager, set.clone(), new.clone(), old.clone());
    });
}

impl Primitive for RichEditorPrim {
    fn accessibility(&self, _: &dyn Any, env: &Environment) -> Option<crate::access::AccessInfo> {
        let mut info = crate::access::AccessInfo::new(accesskit::Role::MultilineTextInput);
        info.value = Some((self.get)().text);
        info.read_only = env.text_read_only;
        if !info.read_only {
            info.actions.push(accesskit::Action::SetValue);
        }
        Some(info)
    }

    fn accessibility_request(&self, _: &dyn Any, request: &crate::access::AccessRequest) -> Option<Action> {
        let crate::access::AccessRequest::SetValue(v) = request else {
            return None;
        };
        Some(self.write(AttributedString::new(v.clone())))
    }

    fn name(&self) -> &'static str {
        "TextEditor"
    }

    fn create_state(&self) -> Box<dyn Any> {
        Box::<RichEditorState>::default()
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

    fn cursor_at(&self, _: &dyn Any, _: Rect, _: Point) -> Option<veka_foundation::Cursor> {
        Some(veka_foundation::Cursor::Text)
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        let model = (self.get)();
        let width = p.width.unwrap_or(IDEAL.width);
        cx.state_and_text(|st: &mut RichEditorState, text, env| {
            st.area = Rect::new(
                st.area.x(),
                st.area.y(),
                (width - PADDING.horizontal()).max(1.0),
                st.area.height(),
            );
            Self::layout(st, text, env, &model);
            Size::new(width, st.view.height + PADDING.vertical())
        })
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let model = (self.get)();
        let mut shown = false;
        cx.state_and_text(|st: &mut RichEditorState, text, env| {
            st.area = rect.inset(PADDING);
            Self::layout(st, text, env, &model);
            // A selection set by the code.
            if let Some(want) = env.text_selection.as_ref().and_then(|b| (b.0.get)())
                && st.synced.as_ref() != Some(&want)
            {
                st.buffer.select(want.start, want.end);
                st.view = st.buffer.view();
                shown = want.start != want.end || st.synced.is_some();
                st.synced = Some(want);
            }
        });
        if shown {
            cx.reveal();
        }
    }

    fn paints_from_layout(&self) -> bool {
        true
    }

    fn paint(&self, cx: &mut PaintCx<'_>, _rect: Rect) {
        let env = cx.env().clone();
        let focused = cx.is_focused();
        let st = cx.state::<RichEditorState>();
        let area = st.area;
        let view = st.view.clone();
        let marked = st.marked.clone();
        let origin = Vector::new(area.x(), area.y());
        let list = cx.list();
        list.push(DrawCommand::PushClip {
            shape: Shape::Rectangle,
            rect: area,
        });
        if let Some(selection) = super::text_field::selection_color(&env, focused) {
            for r in &view.selection {
                list.fill(Shape::Rectangle, r.translate(origin), selection);
            }
        }
        view.layout.draw(list, area.origin);
        for r in marked {
            let line = Rect::new(r.x(), r.max_y() - 1.5, r.width(), 1.0);
            list.fill(Shape::Rectangle, line.translate(origin), env.text_style().color);
        }
        if focused && !env.text_read_only {
            let accent = env.accent_for(Token::TextFieldAccent);
            list.fill(Shape::Rectangle, view.caret.translate(origin), accent);
        }
        list.push(DrawCommand::PopClip);
    }

    fn pointer(&self, cx: &mut EventCx<'_>, event: PointerEvent) -> EventResult {
        let r = match event {
            PointerEvent::Down { position } => {
                let now = cx.now();
                let p = Self::point(cx, position);
                let st = cx.state::<RichEditorState>();
                let double = st.last_down.is_some_and(|(t, at)| {
                    now - t <= DOUBLE_CLICK
                        && (at.x - position.x).abs() <= 4.0
                        && (at.y - position.y).abs() <= 4.0
                });
                st.last_down = if double { None } else { Some((now, position)) };
                st.dragging = !double;
                self.navigate(
                    cx,
                    if double {
                        EditOp::SelectWordAt(p)
                    } else {
                        EditOp::MoveTo(p)
                    },
                );
                done(None)
            }
            PointerEvent::Move { position, .. } if cx.state::<RichEditorState>().dragging => {
                let p = Self::point(cx, position);
                self.navigate(cx, EditOp::ExtendTo(p));
                done(None)
            }
            PointerEvent::Up { .. } => {
                cx.state::<RichEditorState>().dragging = false;
                return done(None);
            }
            _ => return EventResult::default(),
        };
        self.report(cx, r)
    }

    fn key(&self, cx: &mut EventCx<'_>, event: &KeyEvent) -> EventResult {
        let r = self.key_inner(cx, event);
        self.report(cx, r)
    }

    fn text_input(&self, cx: &mut EventCx<'_>, input: &TextInput) -> EventResult {
        let action = match input {
            TextInput::Char(c) if c.is_control() => None,
            TextInput::Char(c) => {
                let mut buf = [0u8; 4];
                self.insert(cx, c.encode_utf8(&mut buf), true)
            }
            TextInput::Compose { text, cursor } => {
                if cx.env().text_read_only {
                    return done(None);
                }
                self.sync(cx);
                let st = cx.state::<RichEditorState>();
                let at = st.compose.take().map_or_else(|| st.buffer.selection(), |c| c.2);
                if text.is_empty() {
                    self.sync(cx);
                    cx.state::<RichEditorState>().buffer.select(at.start, at.end);
                } else {
                    st.compose = Some((text.clone(), *cursor, at));
                }
                self.sync(cx);
                None
            }
            TextInput::Commit(committed) => {
                if let Some((_, _, at)) = cx.state::<RichEditorState>().compose.take() {
                    self.sync(cx);
                    cx.state::<RichEditorState>().buffer.select(at.start, at.end);
                }
                self.insert(cx, committed, false)
            }
        };
        let r = done(action);
        self.report(cx, r)
    }

    fn focus_changed(&self, cx: &mut EventCx<'_>, focused: bool) -> EventResult {
        // As on macOS: the typing becomes one step of the window's history when the focus leaves.
        let env = cx.env().clone();
        let value = (self.get)();
        let st = cx.state::<RichEditorState>();
        st.has_focus = focused;
        let typed = if focused {
            st.focus_value = (!env.text_read_only).then_some(value);
            None
        } else {
            st.compose = None;
            st.focus_value
                .take()
                .filter(|old| *old != value)
                .map(|old| (old, value))
        };
        if typed.is_some() {
            st.undo.clear();
            st.redo.clear();
        }
        let editing = env.on_editing_changed.clone();
        let manager = env.undo_manager.clone();
        let set = self.set.clone();
        EventResult {
            repaint: true,
            relayout: true,
            action: Some(Action::new(move || {
                if let Some((old, new)) = &typed {
                    let m = manager.clone().unwrap_or_else(crate::UndoManager::current);
                    register_typing(&m, set.clone(), old.clone(), new.clone());
                }
                if let Some(e) = &editing {
                    (e.0)(focused);
                }
            })),
            ..Default::default()
        }
    }

    fn reveal_rect(&self, state: &dyn Any, _rect: Rect) -> Option<Rect> {
        let st = state.downcast_ref::<RichEditorState>()?;
        Some(st.ime_area())
    }
}

/// A rich `TextEditor` on a text written in Markdown, for `.vk` and C (`TextEditor(text: $notes,
/// markdown: true)`): bold, italic, strikethrough and links, the styles Markdown has.
#[allow(non_snake_case)]
pub fn MarkdownEditor(text: impl Into<Bind<String>>) -> Element {
    let text: Bind<String> = text.into();
    crate::element::component(move || {
        // The text with its styles, kept while the Markdown is the one it wrote: Markdown cannot say
        // everything (a bold space at the end of what is typed).
        let kept = State::new(Rc::new(RefCell::new((
            String::new(),
            AttributedString::default(),
        ))))
        .get();
        let (get, set) = (text.get.clone(), text.set.clone());
        let cache = kept.clone();
        let value = Bind::new(
            move || {
                let markdown = get();
                let mut kept = cache.borrow_mut();
                if kept.0 != markdown {
                    *kept = (markdown.clone(), AttributedString::markdown(&markdown));
                }
                kept.1.clone()
            },
            move |v: AttributedString| {
                let markdown = v.to_markdown();
                *kept.borrow_mut() = (markdown.clone(), v);
                set(markdown);
            },
        );
        TextEditor(value).attributed_text_formatting_definition(TextFormattingDefinition {
            underline: false,
            color: false,
            font: false,
            ..Default::default()
        })
    })
}

/// What a `TextEditor` can edit: a `String`, or an [`AttributedString`] with its styles.
pub trait TextEditorValue: Sized + 'static {
    #[doc(hidden)]
    fn text_editor(value: Bind<Self>) -> Element;
}

impl TextEditorValue for AttributedString {
    fn text_editor(value: Bind<Self>) -> Element {
        super::text_field::editor_frame(Element::new(
            RichEditorPrim {
                get: value.get,
                set: value.set,
            },
            Vec::new(),
        ))
    }
}

//! Undo and Redo for the whole app, as SwiftUI's `UndoManager`: one history per window, in the environment
//! (`Environment::undo_manager()`).
//!
//! A change registers the action that undoes it (`register`). When that action runs (Undo), what it
//! registers in turn is the Redo step, and the other way around. The changes of one event (a click, a key)
//! are one step; `group` makes one step of several events' changes, or names it.
//!
//! The Edit menu shows « Undo Rename », and ⌘Z / ⌘⇧Z (Ctrl+Z / Ctrl+Y outside the Mac) work without code.
//! A text field keeps its own history while it has the focus; when it loses it, its typing becomes one step
//! of the window.
//!
//! ```
//! # use veka_ui::prelude::*;
//! fn rename(title: State<String>, new: String) {
//!     title.set_undoable("Rename", new);
//! }
//!
//! fn view() -> impl View {
//!     let title = State::new(String::from("Draft"));
//!     let undo = Environment::undo_manager();
//!     VStack![
//!         Text(title.get()),
//!         Button("Rename", move || rename(title, "Final".into())),
//!         Button(undo.undo_menu_title(), {
//!             let undo = undo.clone();
//!             move || {
//!                 undo.undo();
//!             }
//!         })
//!         .disabled(!undo.can_undo()),
//!     ]
//! }
//! ```

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;

use crate::element::Element;
use crate::env::Environment;
use crate::shared::{ObservationRegistrar, Shared};
use crate::state::State;
use crate::views::EnvironmentKey;

/// One step of the history: its name (« Rename ») and the actions that undo it, in the order registered
/// (they run backwards).
struct Step {
    name: String,
    actions: Vec<Rc<dyn Fn()>>,
    /// Kept when the step moves between Undo and Redo: the same change.
    id: u64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Normal,
    Undoing,
    Redoing,
}

struct Inner {
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// The step being collected, and how many groups are open.
    open: Option<Step>,
    depth: usize,
    mode: Mode,
    /// The most steps kept (0: no limit).
    levels: usize,
    /// While false, nothing is registered.
    enabled: bool,
    registrar: ObservationRegistrar,
    /// The id of the next step.
    next_id: u64,
}

/// The history of Undo and Redo of a window (or of a document). Cheap to clone: the clones share it.
#[derive(Clone)]
pub struct UndoManager(Rc<RefCell<Inner>>);

impl PartialEq for UndoManager {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl fmt::Debug for UndoManager {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let i = self.0.borrow();
        f.debug_struct("UndoManager")
            .field(
                "undo",
                &i.undo.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(),
            )
            .field(
                "redo",
                &i.redo.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(),
            )
            .finish()
    }
}

impl Default for UndoManager {
    fn default() -> Self {
        Self::new()
    }
}

thread_local! {
    /// The history of each window (by surface).
    static MANAGERS: RefCell<HashMap<u32, UndoManager>> = RefCell::new(HashMap::new());
    /// The window handling an event or making a frame.
    static ACTIVE: Cell<Option<u32>> = const { Cell::new(None) };
    /// The history used without a window (tests, tools).
    static FALLBACK: UndoManager = UndoManager::new();
    /// How many times an Undo or a Redo ran (a text field does not take the change it brings as its own).
    static PERFORMED: Cell<u64> = const { Cell::new(0) };
}

/// The history of the window `surface` (made the first time).
pub(crate) fn for_surface(surface: u32) -> UndoManager {
    MANAGERS.with(|m| m.borrow_mut().entry(surface).or_default().clone())
}

/// Forgets the history of a closed window.
pub(crate) fn forget(surface: u32) {
    MANAGERS.with(|m| m.borrow_mut().remove(&surface));
    FOCUS.with(|f| f.borrow_mut().remove(&surface));
}

/// While it lives, `surface` is the window whose history `Environment::undo_manager()` gives.
pub(crate) struct Active(Option<u32>);

pub(crate) fn activate(surface: u32) -> Active {
    Active(ACTIVE.with(|a| a.replace(Some(surface))))
}

impl Drop for Active {
    fn drop(&mut self) {
        ACTIVE.with(|a| a.set(self.0));
    }
}

/// What has the focus in a window, for the Undo and Redo lines of its Edit menu.
#[derive(Clone, Copy, Default)]
pub(crate) struct EditFocus {
    /// A text field with the focus: it undoes its own typing first.
    pub text: bool,
    /// A `TextEditor` under `.window_undo` takes Undo when the focus is elsewhere.
    pub window_undo: bool,
}

thread_local! {
    static FOCUS: RefCell<HashMap<u32, EditFocus>> = RefCell::new(HashMap::new());
}

pub(crate) fn set_edit_focus(surface: u32, focus: EditFocus) {
    FOCUS.with(|f| f.borrow_mut().insert(surface, focus));
}

/// The Undo and Redo lines of the Edit menu of the active window: their titles, and whether they can be
/// chosen.
pub(crate) fn menu_lines() -> [(String, bool); 2] {
    let surface = crate::state::current_owner()
        .map(|o| o.surface)
        .or_else(|| ACTIVE.with(Cell::get));
    let focus = surface
        .and_then(|s| FOCUS.with(|f| f.borrow().get(&s).copied()))
        .unwrap_or_default();
    if focus.text || focus.window_undo {
        return [(menu_title("Undo", None), true), (menu_title("Redo", None), true)];
    }
    let m = UndoManager::current();
    [
        (m.undo_menu_title(), m.can_undo()),
        (m.redo_menu_title(), m.can_redo()),
    ]
}

thread_local! {
    /// Grows each time the typing that follows must be a step of its own.
    static TYPING_BREAK: Cell<u64> = const { Cell::new(0) };
}

/// Ends the run of typing that text fields undo at once, as `breakUndoCoalescing` of AppKit: call it when
/// the document is saved, so that Undo can come back to what was saved.
pub fn break_typing_coalescing() {
    TYPING_BREAK.with(|b| b.set(b.get() + 1));
}

pub(crate) fn typing_break() -> u64 {
    TYPING_BREAK.with(Cell::get)
}

thread_local! {
    /// The history of the part of the window whose action is running (`.undo_manager`).
    static WITHIN: RefCell<Option<UndoManager>> = const { RefCell::new(None) };
}

/// `action`, registering in `manager` while it runs.
pub(crate) fn within(manager: UndoManager, action: crate::Action) -> crate::Action {
    crate::Action::new(move || {
        let prev = WITHIN.with(|w| w.replace(Some(manager.clone())));
        action.call();
        WITHIN.with(|w| *w.borrow_mut() = prev);
    })
}

/// How many Undo and Redo ran so far.
pub(crate) fn performed() -> u64 {
    PERFORMED.with(Cell::get)
}

impl UndoManager {
    /// An empty history.
    pub fn new() -> Self {
        UndoManager(Rc::new(RefCell::new(Inner {
            undo: Vec::new(),
            redo: Vec::new(),
            open: None,
            depth: 0,
            mode: Mode::Normal,
            levels: 0,
            enabled: true,
            registrar: ObservationRegistrar::new(),
            next_id: 1,
        })))
    }

    /// The history of the view being evaluated or of the window handling an event: the one put above by
    /// `.undo_manager(…)`, otherwise the window's.
    pub fn current() -> UndoManager {
        if let Some(m) = Environment::get::<UndoManagerKey>().or_else(|| WITHIN.with(|w| w.borrow().clone()))
        {
            return m;
        }
        let surface = crate::state::current_owner()
            .map(|o| o.surface)
            .or_else(|| ACTIVE.with(Cell::get));
        match surface {
            Some(s) => for_surface(s),
            None => FALLBACK.with(Clone::clone),
        }
    }

    fn changed(&self) {
        self.0.borrow().registrar.changed(None);
    }

    fn read<R>(&self, f: impl FnOnce(&Inner) -> R) -> R {
        let i = self.0.borrow();
        i.registrar.access(None);
        f(&i)
    }

    /// Registers `undo`, the action that undoes a change, under `name` (« Rename », shown in the Edit menu
    /// as « Undo Rename »). What `undo` registers when it runs is the step that redoes the change.
    pub fn register(&self, name: impl Into<String>, undo: impl Fn() + 'static) {
        let name = name.into();
        {
            let mut i = self.0.borrow_mut();
            if !i.enabled {
                return;
            }
            let action: Rc<dyn Fn()> = Rc::new(undo);
            if let Some(open) = i.open.as_mut() {
                if open.name.is_empty() {
                    open.name = name;
                }
                open.actions.push(action);
                return;
            }
            let step = Step {
                name,
                actions: vec![action],
                id: i.new_id(),
            };
            i.push(step);
        }
        self.changed();
    }

    /// Opens a group: what is registered until `end_group` is one step, named `name` (or by the first
    /// change registered when `name` is empty). Groups nest: the outer one makes the step.
    pub fn begin_group(&self, name: impl Into<String>) {
        let name = name.into();
        let mut i = self.0.borrow_mut();
        i.depth += 1;
        match i.open.as_mut() {
            Some(open) => {
                if open.name.is_empty() {
                    open.name = name;
                }
            }
            None => {
                let id = i.new_id();
                i.open = Some(Step {
                    name,
                    actions: Vec::new(),
                    id,
                })
            }
        }
    }

    /// Closes the group opened by `begin_group`.
    pub fn end_group(&self) {
        let pushed = {
            let mut i = self.0.borrow_mut();
            if i.depth == 0 {
                return;
            }
            i.depth -= 1;
            if i.depth > 0 {
                return;
            }
            match i.open.take() {
                Some(step) if !step.actions.is_empty() => {
                    i.push(step);
                    true
                }
                _ => false,
            }
        };
        if pushed {
            self.changed();
        }
    }

    /// Runs `f` as one step named `name`.
    pub fn group<R>(&self, name: impl Into<String>, f: impl FnOnce() -> R) -> R {
        self.begin_group(name);
        let r = f();
        self.end_group();
        r
    }

    /// Undoes the last step. `false` when there is none.
    pub fn undo(&self) -> bool {
        self.perform(Mode::Undoing)
    }

    /// Redoes the last step undone. `false` when there is none.
    pub fn redo(&self) -> bool {
        self.perform(Mode::Redoing)
    }

    fn perform(&self, mode: Mode) -> bool {
        // The step runs alone: the group of the event that asked for it stays aside.
        let (step, outer) = {
            let mut i = self.0.borrow_mut();
            if i.mode != Mode::Normal {
                return false;
            }
            let step = match mode {
                Mode::Undoing => i.undo.pop(),
                _ => i.redo.pop(),
            };
            let Some(step) = step else { return false };
            let outer = (i.open.take(), std::mem::take(&mut i.depth));
            i.mode = mode;
            i.depth = 1;
            i.open = Some(Step {
                name: step.name.clone(),
                actions: Vec::new(),
                id: step.id,
            });
            (step, outer)
        };
        PERFORMED.with(|p| p.set(p.get() + 1));
        for a in step.actions.iter().rev() {
            a();
        }
        {
            let mut i = self.0.borrow_mut();
            if let Some(back) = i.open.take().filter(|s| !s.actions.is_empty()) {
                i.push(back);
            }
            i.mode = Mode::Normal;
            (i.open, i.depth) = outer;
        }
        self.changed();
        true
    }

    /// Names where the history stands: the same mark means the same changes are done (0: none). A
    /// document keeps the mark of its last save, and is edited while the mark differs.
    pub fn change_mark(&self) -> u64 {
        self.read(|i| i.undo.last().map_or(0, |s| s.id))
    }

    /// There is a step to undo.
    pub fn can_undo(&self) -> bool {
        self.read(|i| !i.undo.is_empty())
    }

    /// There is a step to redo.
    pub fn can_redo(&self) -> bool {
        self.read(|i| !i.redo.is_empty())
    }

    /// The name of the step Undo would undo (`None` when there is none).
    pub fn undo_action_name(&self) -> Option<String> {
        self.read(|i| i.undo.last().map(|s| s.name.clone()))
    }

    /// The name of the step Redo would redo.
    pub fn redo_action_name(&self) -> Option<String> {
        self.read(|i| i.redo.last().map(|s| s.name.clone()))
    }

    /// The title of the Undo line of a menu: « Undo Rename », or « Undo ».
    pub fn undo_menu_title(&self) -> String {
        menu_title("Undo", self.undo_action_name())
    }

    /// The title of the Redo line of a menu: « Redo Rename », or « Redo ».
    pub fn redo_menu_title(&self) -> String {
        menu_title("Redo", self.redo_action_name())
    }

    /// An Undo is running (what is registered now is a Redo step).
    pub fn is_undoing(&self) -> bool {
        self.0.borrow().mode == Mode::Undoing
    }

    /// A Redo is running.
    pub fn is_redoing(&self) -> bool {
        self.0.borrow().mode == Mode::Redoing
    }

    /// Keeps at most `levels` steps to undo (0: no limit, the default). The oldest are forgotten.
    pub fn set_levels_of_undo(&self, levels: usize) {
        let mut i = self.0.borrow_mut();
        i.levels = levels;
        i.trim();
    }

    /// The most steps kept (0: no limit).
    pub fn levels_of_undo(&self) -> usize {
        self.0.borrow().levels
    }

    /// Stops (`false`) or starts again (`true`) registering changes: while off, `register` does nothing
    /// (loading a file, for example).
    pub fn set_registration_enabled(&self, enabled: bool) {
        self.0.borrow_mut().enabled = enabled;
    }

    /// Forgets every step (after opening another document, for example).
    pub fn remove_all(&self) {
        {
            let mut i = self.0.borrow_mut();
            i.undo.clear();
            i.redo.clear();
        }
        self.changed();
    }

    /// Changes a shared model and registers the change: Undo gives the model back as it was, Redo as it
    /// is after `f`.
    pub fn update_undoable<T: Clone + 'static>(&self, name: &str, model: &Shared<T>, f: impl FnOnce(&mut T)) {
        let before = model.with_untracked(Clone::clone);
        model.update(f);
        register_restore(self, name.into(), model.clone(), before);
    }
}

impl Inner {
    fn new_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    /// Adds a finished step where it goes: Redo while undoing, Undo otherwise (a new change forgets what
    /// could be redone).
    fn push(&mut self, step: Step) {
        match self.mode {
            Mode::Undoing => self.redo.push(step),
            Mode::Redoing => self.undo.push(step),
            Mode::Normal => {
                self.undo.push(step);
                self.redo.clear();
            }
        }
        self.trim();
    }

    fn trim(&mut self) {
        if self.levels > 0 && self.undo.len() > self.levels {
            let extra = self.undo.len() - self.levels;
            self.undo.drain(..extra);
        }
    }
}

/// The name of the step registered by typing in a text field.
pub(crate) const TYPING: &str = "Typing";

fn menu_title(verb: &str, name: Option<String>) -> String {
    let verb = crate::views::menu_word(verb);
    match name.filter(|n| !n.is_empty()) {
        // The step that a text field registers itself; an app names its own steps in its language.
        Some(n) if n == TYPING => format!("{verb} {}", crate::views::menu_word(TYPING)),
        Some(n) => format!("{verb} {n}"),
        None => verb,
    }
}

/// Something whose value Undo puts back: a shared model or a state.
pub(crate) trait Restorable: Clone + 'static {
    type Value: Clone + 'static;
    fn current(&self) -> Option<Self::Value>;
    fn put(&self, v: Self::Value);
}

impl<T: Clone + 'static> Restorable for Shared<T> {
    type Value = T;
    fn current(&self) -> Option<T> {
        Some(self.with_untracked(Clone::clone))
    }
    fn put(&self, v: T) {
        self.set(v);
    }
}

impl<T: Clone + 'static> Restorable for State<T> {
    type Value = T;
    fn current(&self) -> Option<T> {
        self.is_alive().then(|| self.get())
    }
    fn put(&self, v: T) {
        if self.is_alive() {
            self.set(v);
        }
    }
}

/// Registers the step that puts `value` back in `target`, and whose own undo puts back what was there.
pub(crate) fn register_restore<R: Restorable>(undo: &UndoManager, name: Rc<str>, target: R, value: R::Value) {
    let manager = undo.clone();
    let n = name.clone();
    undo.register(&*name, move || {
        let Some(now) = target.current() else { return };
        target.put(value.clone());
        register_restore(&manager, n.clone(), target.clone(), now);
    });
}

impl<T: Clone + 'static> Shared<T> {
    /// Changes the model with `f` as one step of the window's history: Undo gives it back as it was.
    ///
    /// ```
    /// # use veka_ui::prelude::*;
    /// #[derive(Clone)]
    /// struct Doc { title: String }
    /// let doc = Shared::new(Doc { title: "Draft".into() });
    /// doc.update_undoable("Rename", |d| d.title = "Final".into());
    /// ```
    pub fn update_undoable(&self, name: &str, f: impl FnOnce(&mut T)) {
        UndoManager::current().update_undoable(name, self, f);
    }
}

impl<T: Clone + 'static> State<T> {
    /// Sets the state as one step of the window's history: Undo gives the old value back.
    pub fn set_undoable(&self, name: &str, value: T) {
        let before = self.get();
        self.set(value);
        register_restore(&UndoManager::current(), name.into(), *self, before);
    }
}

/// The key of `.undo_manager(…)`: a history for a part of the window (a document).
pub struct UndoManagerKey;

impl EnvironmentKey for UndoManagerKey {
    type Value = Option<UndoManager>;
    fn default_value() -> Self::Value {
        None
    }
    fn same(a: &Self::Value, b: &Self::Value) -> bool {
        a == b
    }
}

impl Environment {
    /// The history of Undo and Redo of the view being evaluated: the window's, or the one put above by
    /// `.undo_manager(…)`. As SwiftUI's `@Environment(\.undoManager)`.
    pub fn undo_manager() -> UndoManager {
        UndoManager::current()
    }
}

impl Element {
    /// Gives the views inside this one their own history (`Environment::undo_manager()`), such as one
    /// per document.
    pub fn undo_manager(self, manager: UndoManager) -> Element {
        self.wrap(UndoManagerPrim(manager.clone()))
            .environment::<UndoManagerKey>(Some(manager))
    }
}

/// The primitive of `.undo_manager(…)`, for the views that undo without being evaluated (text fields).
#[derive(Clone, Debug, PartialEq)]
pub struct UndoManagerPrim(pub UndoManager);

impl crate::primitive::Primitive for UndoManagerPrim {
    fn name(&self) -> &'static str {
        "undoManager"
    }

    fn update_env(&self, env: &mut crate::env::EnvironmentEdit<'_>) -> bool {
        env.undo_manager = Some(self.0.clone());
        true
    }
}

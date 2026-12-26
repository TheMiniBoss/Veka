//! Tips, as TipKit: a bubble that shows the user a feature, once.
//!
//! ```
//! # use veka_ui::prelude::*;
//! # fn view() -> impl View {
//! let favorite = Tip::new("favorite", "Keep it at hand")
//!     .message("Mark a photo as a favorite to find it again.")
//!     .image("star")
//!     .after_event("photo.opened", 3);
//! VStack![
//!     TipView(favorite.clone()),
//!     Button("Favorite", move || favorite.invalidate(TipInvalidationReason::ActionPerformed))
//!         .popover_tip(Tip::new("share", "Share it")),
//! ]
//! # }
//! ```
//!
//! A tip is shown while its rules pass and until it is invalidated. What is known of it (invalidated, how
//! many times shown, the events counted) is kept in [`UserDefaults::standard`](crate::UserDefaults), under
//! keys starting with `veka.tips.`: it stays after a restart when the app has a store (its id, `App::app_id`).

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use veka_colora::Token;

use crate::date::DateTime;
use crate::element::{Element, component};
use crate::env::Font;
use crate::storage::UserDefaults;
use crate::views::Bind;
use crate::{Alignment, Axis};

const PREFIX: &str = "veka.tips.";

/// Why a tip is not shown any more, as `Tips.InvalidationReason` of TipKit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TipInvalidationReason {
    /// The user did what the tip shows.
    ActionPerformed,
    /// The user closed it.
    Closed,
    /// It was shown as many times as its [`Tip::max_display_count`].
    DisplayCountExceeded,
}

impl TipInvalidationReason {
    fn name(self) -> &'static str {
        match self {
            Self::ActionPerformed => "actionPerformed",
            Self::Closed => "closed",
            Self::DisplayCountExceeded => "displayCountExceeded",
        }
    }

    /// `"actionPerformed"`, `"closed"` or `"displayCountExceeded"`.
    pub fn from_name(name: &str) -> Option<Self> {
        [Self::ActionPerformed, Self::Closed, Self::DisplayCountExceeded]
            .into_iter()
            .find(|r| r.name() == name)
    }
}

/// Where a tip is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TipStatus {
    /// Its rules do not pass yet, or another tip was shown too recently.
    Pending,
    /// It can be shown.
    Available,
    /// It will not be shown again.
    Invalidated(TipInvalidationReason),
}

/// How often a new tip may appear in the app, as `Tips.ConfigurationOption.displayFrequency`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TipFrequency {
    /// As soon as its rules pass.
    #[default]
    Immediate,
    Hourly,
    Daily,
    Weekly,
    Monthly,
}

impl TipFrequency {
    /// `"immediate"`, `"hourly"`, `"daily"`, `"weekly"` or `"monthly"`.
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "immediate" => Self::Immediate,
            "hourly" => Self::Hourly,
            "daily" => Self::Daily,
            "weekly" => Self::Weekly,
            "monthly" => Self::Monthly,
            _ => return None,
        })
    }

    fn seconds(self) -> i64 {
        match self {
            Self::Immediate => 0,
            Self::Hourly => 3_600,
            Self::Daily => 86_400,
            Self::Weekly => 7 * 86_400,
            Self::Monthly => 30 * 86_400,
        }
    }
}

#[derive(Default)]
struct Session {
    frequency: TipFrequency,
    show_all: bool,
    hide_all: bool,
    /// The tips whose display was already counted since the app started.
    counted: HashSet<String>,
    /// The new tip that took this period's place, before it appears.
    claimed: Option<(String, i64)>,
}

thread_local! {
    static SESSION: RefCell<Session> = RefCell::new(Session::default());
}

fn session<R>(f: impl FnOnce(&mut Session) -> R) -> R {
    SESSION.with(|s| f(&mut s.borrow_mut()))
}

fn store() -> UserDefaults {
    UserDefaults::standard()
}

fn key(id: &str, what: &str) -> String {
    format!("{PREFIX}tip.{id}.{what}")
}

fn event_key(name: &str) -> String {
    format!("{PREFIX}event.{name}")
}

fn now() -> i64 {
    DateTime::now().seconds_since_epoch()
}

/// The settings shared by every tip, as `Tips` of TipKit.
#[derive(Debug)]
pub struct Tips;

impl Tips {
    /// At most one new tip per `frequency`. The tips already seen stay until invalidated.
    pub fn set_frequency(frequency: TipFrequency) {
        session(|s| s.frequency = frequency);
        Self::changed();
    }

    /// Counts one more `event`, for the tips that wait for it ([`Tip::after_event`]).
    pub fn donate(event: &str) {
        let count = store().get::<i64>(&event_key(event)).unwrap_or(0);
        store().set(&event_key(event), &(count + 1));
    }

    /// How many times `event` was donated.
    pub fn event_count(event: &str) -> u32 {
        store().get::<i64>(&event_key(event)).unwrap_or(0).max(0) as u32
    }

    /// Forgets every tip and event: each tip is new again.
    pub fn reset_datastore() {
        session(|s| {
            s.counted.clear();
            s.claimed = None;
            s.show_all = false;
            s.hide_all = false;
        });
        let store = store();
        for k in store.keys() {
            if k.starts_with(PREFIX) {
                store.remove(&k);
            }
        }
    }

    /// Shows every tip, whatever its rules and history (`Tips.showAllTipsForTesting()`).
    pub fn show_all_tips_for_testing() {
        session(|s| (s.show_all, s.hide_all) = (true, false));
        Self::changed();
    }

    /// Hides every tip (`Tips.hideAllTipsForTesting()`).
    pub fn hide_all_tips_for_testing() {
        session(|s| (s.show_all, s.hide_all) = (false, true));
        Self::changed();
    }

    /// Invalidates the tip `id` for good.
    pub fn invalidate(id: &str, reason: TipInvalidationReason) {
        // Shown by `show_all_tips_for_testing`, it closes all the same.
        session(|s| s.show_all = false);
        store().set(&key(id, "invalidated"), &reason.name().to_owned());
    }

    /// The views that show tips are evaluated again.
    fn changed() {
        let k = format!("{PREFIX}generation");
        let n = store().get::<i64>(&k).unwrap_or(0);
        store().set(&k, &(n + 1));
    }
}

/// One button of a tip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TipAction {
    pub id: String,
    pub title: String,
}

/// Receives the id of the button clicked.
type OnTipAction = Rc<dyn Fn(&str)>;

/// A tip: its texts, its buttons and the rules that decide when it is shown, as `Tip` of TipKit.
#[derive(Clone)]
pub struct Tip {
    id: String,
    title: String,
    message: Option<String>,
    image: Option<String>,
    actions: Vec<TipAction>,
    events: Vec<(String, u32)>,
    condition: bool,
    max_display_count: Option<u32>,
    ignores_frequency: bool,
    on_action: Option<OnTipAction>,
}

impl Tip {
    /// `id` names the tip in the store: two tips with the same id are the same tip.
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Tip {
        Tip {
            id: id.into(),
            title: title.into(),
            message: None,
            image: None,
            actions: Vec::new(),
            events: Vec::new(),
            condition: true,
            max_display_count: None,
            ignores_frequency: false,
            on_action: None,
        }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn message(mut self, message: impl Into<String>) -> Self {
        self.message = Some(message.into());
        self
    }

    /// A symbol, by its name.
    pub fn image(mut self, system_name: impl Into<String>) -> Self {
        self.image = Some(system_name.into());
        self
    }

    /// A button under the message; [`on_action`](Self::on_action) receives its `id`.
    pub fn action(mut self, id: impl Into<String>, title: impl Into<String>) -> Self {
        self.actions.push(TipAction {
            id: id.into(),
            title: title.into(),
        });
        self
    }

    pub fn on_action(mut self, action: impl Fn(&str) + 'static) -> Self {
        self.on_action = Some(Rc::new(action));
        self
    }

    /// Rule: shown once `event` was donated `count` times ([`Tips::donate`]).
    pub fn after_event(mut self, event: impl Into<String>, count: u32) -> Self {
        self.events.push((event.into(), count));
        self
    }

    /// Rule: shown only while `condition` is true (several rules must all pass).
    pub fn rule(mut self, condition: bool) -> Self {
        self.condition &= condition;
        self
    }

    /// Invalidated after it was shown in this many launches of the app.
    pub fn max_display_count(mut self, count: u32) -> Self {
        self.max_display_count = Some(count);
        self
    }

    /// Not held back by [`Tips::set_frequency`].
    pub fn ignores_display_frequency(mut self) -> Self {
        self.ignores_frequency = true;
        self
    }

    /// The tip is not shown again (after the user did what it shows, for example).
    pub fn invalidate(&self, reason: TipInvalidationReason) {
        Tips::invalidate(&self.id, reason);
    }

    fn display_count(&self) -> u32 {
        store().get::<i64>(&key(&self.id, "shown")).unwrap_or(0).max(0) as u32
    }

    /// Where the tip is now. Read in a view, the view is evaluated again when it changes.
    pub fn status(&self) -> TipStatus {
        // Read first: a change of the testing flags or of the frequency evaluates the view again.
        let _ = store().get::<i64>(&format!("{PREFIX}generation"));
        let (show_all, hide_all, counted, frequency, claimed) = session(|s| {
            (
                s.show_all,
                s.hide_all,
                s.counted.contains(&self.id),
                s.frequency,
                s.claimed.clone(),
            )
        });
        let invalidated = store()
            .get::<String>(&key(&self.id, "invalidated"))
            .and_then(|r| TipInvalidationReason::from_name(&r));
        if hide_all {
            return TipStatus::Pending;
        }
        if show_all {
            return TipStatus::Available;
        }
        if let Some(reason) = invalidated {
            return TipStatus::Invalidated(reason);
        }
        let shown = self.display_count();
        if !counted && self.max_display_count.is_some_and(|max| shown >= max) {
            return TipStatus::Invalidated(TipInvalidationReason::DisplayCountExceeded);
        }
        let mut pass = self.condition;
        // Every event is read, so that the view follows each of them.
        for (event, count) in &self.events {
            pass &= Tips::event_count(event) >= *count;
        }
        if !pass {
            return TipStatus::Pending;
        }
        if shown == 0 && !self.ignores_frequency && frequency.seconds() > 0 {
            let other = claimed.filter(|(id, _)| *id != self.id).map(|(_, at)| at);
            let last = store().get::<i64>(&format!("{PREFIX}lastShown")).max(other);
            if last.is_some_and(|at| now() - at < frequency.seconds()) {
                return TipStatus::Pending;
            }
        }
        TipStatus::Available
    }

    /// Whether to show it now; a new tip takes this period's place.
    fn take_place(&self) -> bool {
        if self.status() != TipStatus::Available {
            return false;
        }
        if self.display_count() == 0 && !self.ignores_frequency {
            session(|s| s.claimed = Some((self.id.clone(), now())));
        }
        true
    }

    /// It appeared on screen.
    fn appeared(&self) {
        if session(|s| s.show_all || !s.counted.insert(self.id.clone())) {
            return;
        }
        let shown = self.display_count();
        if shown == 0 && !self.ignores_frequency {
            store().set(&format!("{PREFIX}lastShown"), &now());
        }
        store().set(&key(&self.id, "shown"), &i64::from(shown + 1));
    }

    /// `fill`: the texts take the width that is left, so the close button stays at the trailing edge.
    fn bubble(&self, fill: bool) -> Element {
        let mut texts = vec![super::Text(self.title.clone()).font(Font::Headline)];
        if let Some(message) = &self.message {
            texts.push(super::Text(message.clone()).font(Font::Subheadline).foreground(
                veka_colora::Ink::Token(Token::Gray, veka_colora::Hierarchy::Primary),
            ));
        }
        if !self.actions.is_empty() {
            let buttons = self
                .actions
                .iter()
                .map(|a| {
                    let (id, on_action) = (a.id.clone(), self.on_action.clone());
                    super::Button(a.title.clone(), move || {
                        if let Some(f) = &on_action {
                            f(&id);
                        }
                    })
                })
                .collect();
            texts.push(super::stack(Axis::Horizontal, Some(8.0), buttons));
        }
        let mut row = Vec::new();
        if let Some(image) = &self.image {
            row.push(super::SystemImage(image.clone()).font(Font::Title2));
        }
        let mut column = super::stack_aligned(Axis::Vertical, Alignment::Leading, Some(4.0), texts);
        if fill {
            column = column.wrap(crate::layout::FlexFrame {
                width: crate::layout::Flex::new().max(f32::INFINITY),
                height: crate::layout::Flex::new(),
                alignment: super::Alignment2D::LEADING,
            });
        }
        row.push(column);
        let id = self.id.clone();
        row.push(
            super::ButtonWith(super::SystemImage("xmark"), move || {
                Tips::invalidate(&id, TipInvalidationReason::Closed);
            })
            .button_style(super::ButtonStyle::Plain)
            .accessibility_label("Close"),
        );
        let tip = self.clone();
        super::stack_aligned(Axis::Horizontal, Alignment::FirstTextBaseline, Some(10.0), row)
            .padding(12.0)
            .on_appear(move || tip.appeared())
    }
}

impl std::fmt::Debug for Tip {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Tip({:?}, {:?})", self.id, self.title)
    }
}

/// The tip in the page, as `TipView` of TipKit: nothing while it is not to be shown.
#[allow(non_snake_case)]
pub fn TipView(tip: Tip) -> Element {
    component(move || {
        if !tip.take_place() {
            return super::stack(Axis::Vertical, None, Vec::new());
        }
        tip.bubble(false)
            .background_view(
                super::RoundedRectangle(crate::Radius::Large).fill(veka_colora::Ink::Token(
                    Token::Gray,
                    veka_colora::Hierarchy::Quaternary,
                )),
            )
    })
}

impl Element {
    /// The tip in a popover on this view, as `.popoverTip(_:)`. A click beside it closes it for good.
    pub fn popover_tip(self, tip: Tip) -> Element {
        let anchor = self;
        component(move || {
            let shown = tip.take_place();
            let id = tip.id.clone();
            let presented = Bind::new(
                move || shown,
                move |open| {
                    if !open {
                        Tips::invalidate(&id, TipInvalidationReason::Closed);
                    }
                },
            );
            let content = if shown {
                // As wide as its content, up to the width where its text wraps.
                tip.bubble(true)
                    .frame_flex(crate::layout::Flex::new().max(280.0), crate::layout::Flex::new())
            } else {
                super::stack(Axis::Vertical, None, Vec::new())
            };
            anchor.clone().popover_beside(presented, content)
        })
    }
}

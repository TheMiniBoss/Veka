//! Le défilement (étape 10) : `ScrollView`, ses barres, `ScrollViewReader`.
//!
//! La même sensation sur Windows et sur macOS :
//! - au pavé tactile, le contenu suit le doigt, puis Veka lance son élan quand les doigts se lèvent ;
//! - à la molette, chaque cran glisse en douceur ;
//! - les bords sont élastiques : au doigt, le contenu dépasse de plus en plus difficilement, et à la fin
//!   d'un élan (ou d'une molette rapide), il rebondit, puis revient avec un ressort.

// Les deux axes se traitent par indice (0 : horizontal, 1 : vertical), en parallèle sur plusieurs tableaux.
#![allow(clippy::needless_range_loop)]

use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

use veka_colora::UnitPoint;
use veka_foundation::{Key as KeyCode, Point, Rect, ScrollPhase, Size, Vector};
use veka_graphics::{CornerRadii, DrawCommand, Shape};

use crate::element::{Action, Element, Key};
use crate::layout::Axis;
use crate::primitive::{
    EventCx, EventResult, KeyEvent, LayoutCx, PaintCx, PointerEvent, Primitive, Proposal, ScrollEvent,
    ScrollResult, TickResult,
};
use crate::tree::NodeId;

/// Constante de temps de la molette : un cran fait 95 % du chemin en environ 150 ms.
const WHEEL_TAU: f32 = 0.05;
/// Constante de temps de l'élan : sa vitesse est divisée par e toutes les 0,45 s.
const MOMENTUM_TAU: f32 = 0.45;
/// Pulsation du ressort des bords (amorti critique).
const SPRING_OMEGA: f32 = 14.0;
/// Le rebond d'une molette rapide au bout, au plus.
const WHEEL_BOUNCE: f32 = 60.0;
/// Rigidité de l'élastique au doigt (celle d'iOS).
const RUBBER: f32 = 0.55;
/// Sans nouvelles d'un pavé qui ne dit pas quand le geste finit (Windows), le geste est fini.
const GESTURE_TIMEOUT: f64 = 0.12;
/// Barres : visibles une seconde après le dernier mouvement, puis elles s'effacent.
const INDICATOR_HOLD: f64 = 1.0;
const INDICATOR_FADE: f64 = 0.3;
const INDICATOR_THIN: f32 = 6.0;
const INDICATOR_WIDE: f32 = 10.0;
const INDICATOR_MARGIN: f32 = 2.0;
const INDICATOR_MIN: f32 = 24.0;
/// What a scroll bar takes on the side of a view that keeps its content beside it (a menu).
pub(crate) const INDICATOR_GUTTER: f32 = INDICATOR_WIDE + INDICATOR_MARGIN;
/// The speed of the finger is measured over at least this long: moves handled together, when the app was busy,
/// are almost at the same instant and would read as a huge speed.
const VELOCITY_SAMPLE: f64 = 0.004;
/// Une page au clavier laisse ce recouvrement.
const PAGE_OVERLAP: f32 = 40.0;
/// Marge gardée autour d'une vue qu'on fait apparaître (focus, `scroll_to`).
const REVEAL_MARGIN: f32 = 8.0;

/// Les axes qui défilent, comme `Axis.Set` de SwiftUI.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ScrollAxes {
    pub horizontal: bool,
    pub vertical: bool,
}

impl ScrollAxes {
    pub const VERTICAL: ScrollAxes = ScrollAxes {
        horizontal: false,
        vertical: true,
    };
    pub const HORIZONTAL: ScrollAxes = ScrollAxes {
        horizontal: true,
        vertical: false,
    };
    pub const BOTH: ScrollAxes = ScrollAxes {
        horizontal: true,
        vertical: true,
    };

    fn has(self, i: usize) -> bool {
        if i == 0 { self.horizontal } else { self.vertical }
    }
}

impl From<Axis> for ScrollAxes {
    fn from(a: Axis) -> Self {
        match a {
            Axis::Horizontal => ScrollAxes::HORIZONTAL,
            Axis::Vertical => ScrollAxes::VERTICAL,
            Axis::Depth => ScrollAxes::BOTH,
        }
    }
}

/// Les barres de défilement, comme `.scrollIndicators` de SwiftUI.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ScrollIndicators {
    /// Pendant le défilement et au survol.
    #[default]
    Automatic,
    /// Toujours, quand le contenu dépasse.
    Visible,
    Hidden,
}

/// Les bords élastiques, comme `.scrollBounceBehavior` de SwiftUI.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ScrollBounce {
    /// Toujours, même quand le contenu tient dans la vue (sur l'axe vertical).
    #[default]
    Always,
    /// Seulement quand le contenu dépasse.
    BasedOnSize,
    /// Jamais : le défilement s'arrête net aux bords.
    Never,
}

/// Le primitive de `ScrollView`.
#[derive(Clone)]
pub struct ScrollViewPrim {
    pub axes: ScrollAxes,
    /// `.on_scroll_offset_change` : appelé quand le décalage affiché change.
    pub on_offset: Option<Rc<dyn Fn(Vector)>>,
    /// `.on_scroll_geometry_change`: called when the offset, the size of the content or of the view change.
    pub on_geometry: Option<Rc<dyn Fn(ScrollGeometry)>>,
    /// Un contenu plus petit que la vue est étiré jusqu'à elle (le texte d'un `TextEditor`, qu'on
    /// peut cliquer sous la dernière ligne).
    pub fill_viewport: bool,
    /// `.scroll_position(id:)`: the id of the view at the start, shared with a state.
    pub position: Option<ScrollPositionBinding>,
}

/// The state of `.scroll_position(id:)`: its value when the view was built, and how to change it.
#[derive(Clone)]
pub struct ScrollPositionBinding {
    pub requested: Option<Key>,
    pub set: Rc<dyn Fn(Option<Key>)>,
}

/// Where a scroll view stops after a gesture, as SwiftUI's `ScrollTargetBehavior`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollTargetBehavior {
    /// A page (the size of the view) at a time.
    Paging,
    /// On the edge of a view of `.scroll_target_layout()`.
    ViewAligned,
}

impl ScrollTargetBehavior {
    pub const NAMES: &'static [&'static str] = &["paging", "viewAligned"];

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "paging" => Some(Self::Paging),
            "viewAligned" | "view_aligned" => Some(Self::ViewAligned),
            _ => None,
        }
    }
}

/// The primitive of `.scroll_target_layout()`: the views of the container it wraps are where a
/// `.view_aligned` scroll view stops, and what `.scroll_position(id:)` names.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollTargetLayoutPrim;

impl Primitive for ScrollTargetLayoutPrim {
    fn name(&self) -> &'static str {
        "scrollTargetLayout"
    }
}

/// The views of the `.scroll_target_layout()` under `id` (not those of a scroll view inside), with their
/// rectangle in the window and their id.
fn collect_targets(tree: &crate::tree::Tree, id: NodeId, inside: bool, out: &mut Vec<(Rect, Option<Key>)>) {
    for c in tree.live_children_iter(id) {
        let node = &tree.nodes[c];
        if node.state.is::<ScrollState>() {
            continue;
        }
        if !inside && !tree.may_hold(c, crate::tree::marks::SCROLL_TARGETS) {
            continue;
        }
        if inside {
            // A `ForEach` of a lazy stack holds the rows.
            if node.prim.name() == "ForEach" {
                collect_targets(tree, c, true, out);
            } else {
                out.push((node.layout_rect, node.key.clone()));
            }
            continue;
        }
        if (node.prim.as_ref() as &dyn Any).is::<ScrollTargetLayoutPrim>() {
            // Its container: the views it holds.
            if let Some(container) = tree.live_children_iter(c).next() {
                collect_targets(tree, container, true, out);
            }
            continue;
        }
        collect_targets(tree, c, false, out);
    }
}

/// Forgets the sizes measured under `id`: the container they may depend on changed.
fn clear_measures(tree: &mut crate::tree::Tree, id: NodeId) {
    // What depends only on itself does not read the container.
    if tree.nodes[id].local {
        return;
    }
    tree.nodes[id].cache.clear();
    let kids: Vec<NodeId> = tree.live_children_iter(id).collect();
    for c in kids {
        clear_measures(tree, c);
    }
}

impl std::fmt::Debug for ScrollViewPrim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ScrollViewPrim")
            .field("axes", &self.axes)
            .finish()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Motion {
    #[default]
    Idle,
    /// Vers `target`, en douceur (molette, clavier, `scroll_to`).
    Glide { target: f32, tau: f32 },
    /// Le doigt est posé : `raw` est la position sans l'élastique.
    Drag { raw: f32 },
    /// L'élan, après le doigt.
    Momentum,
    /// Le ressort vers `target` (un bord, ou un `scroll_to` animé).
    Spring { target: f32 },
}

/// Un axe de défilement : position, vitesse, mouvement.
#[derive(Clone, Copy, Debug, Default)]
struct AxisState {
    /// Position affichée (peut dépasser les bords pendant un rebond).
    pos: f32,
    vel: f32,
    motion: Motion,
    /// Défilement possible : `0..=max`.
    max: f32,
    /// Taille de la vue sur cet axe.
    view: f32,
    /// Taille du contenu sur cet axe.
    content: f32,
    /// Fin : le glissement suit le bout du contenu, même s'il s'allonge en route (`LazyVStack`).
    to_end: bool,
    /// Where the last gesture started (for a page at a time).
    from: f32,
}

impl AxisState {
    fn clamp(&self, v: f32) -> f32 {
        v.clamp(0.0, self.max)
    }

    fn over(&self) -> f32 {
        if self.pos < 0.0 {
            self.pos
        } else if self.pos > self.max {
            self.pos - self.max
        } else {
            0.0
        }
    }

    fn moving(&self) -> bool {
        self.motion != Motion::Idle
    }

    /// L'élastique : `x` au-delà du bord donne ce déplacement affiché.
    fn rubber(&self, x: f32) -> f32 {
        let d = self.view.max(1.0);
        let s = x.signum();
        let x = x.abs();
        s * (1.0 - 1.0 / (x * RUBBER / d + 1.0)) * d
    }

    /// L'inverse de [`rubber`](Self::rubber).
    fn unrubber(&self, y: f32) -> f32 {
        let d = self.view.max(1.0);
        let s = y.signum();
        let y = (y.abs() / d).min(0.95);
        s * (d / RUBBER) * (1.0 / (1.0 - y) - 1.0)
    }

    /// Position affichée pour une position brute du doigt.
    fn displayed(&self, raw: f32, bounce: bool) -> f32 {
        if !bounce {
            return self.clamp(raw);
        }
        if raw < 0.0 {
            self.rubber(raw)
        } else if raw > self.max {
            self.max + self.rubber(raw - self.max)
        } else {
            raw
        }
    }

    fn raw_of(&self, pos: f32) -> f32 {
        if pos < 0.0 {
            self.unrubber(pos)
        } else if pos > self.max {
            self.max + self.unrubber(pos - self.max)
        } else {
            pos
        }
    }

    /// Avance de `dt` secondes. Renvoie vrai si la position a changé.
    fn step(&mut self, dt: f32, bounce: bool) -> bool {
        let before = self.pos;
        match self.motion {
            Motion::Idle | Motion::Drag { .. } => {}
            Motion::Glide { target, tau } => {
                let k = 1.0 - (-dt / tau).exp();
                let next = self.pos + (target - self.pos) * k;
                self.vel = (next - self.pos) / dt.max(1e-4);
                self.pos = next;
                if (target - self.pos).abs() < 0.25 {
                    self.pos = target;
                    self.vel = 0.0;
                    self.motion = Motion::Idle;
                }
                // Une molette rapide qui arrive au bout rebondit un peu.
                if bounce && (self.pos <= 0.0 && self.vel < 0.0 || self.pos >= self.max && self.vel > 0.0) {
                    let bound = if self.pos <= 0.0 { 0.0 } else { self.max };
                    let limit = WHEEL_BOUNCE * SPRING_OMEGA * std::f32::consts::E;
                    self.vel = self.vel.clamp(-limit, limit) * 0.5;
                    self.motion = Motion::Spring { target: bound };
                }
            }
            Motion::Momentum => {
                self.pos += self.vel * dt;
                self.vel *= (-dt / MOMENTUM_TAU).exp();
                if self.pos < 0.0 || self.pos > self.max {
                    if bounce {
                        let bound = if self.pos < 0.0 { 0.0 } else { self.max };
                        self.motion = Motion::Spring { target: bound };
                    } else {
                        self.pos = self.clamp(self.pos);
                        self.vel = 0.0;
                        self.motion = Motion::Idle;
                    }
                } else if self.vel.abs() < 8.0 {
                    self.vel = 0.0;
                    self.motion = Motion::Idle;
                }
            }
            Motion::Spring { target } => {
                // Amorti critique, en petits pas pour rester stable.
                let mut left = dt;
                while left > 0.0 {
                    let h = left.min(1.0 / 240.0);
                    let x = self.pos - target;
                    let a = -SPRING_OMEGA * SPRING_OMEGA * x - 2.0 * SPRING_OMEGA * self.vel;
                    self.vel += a * h;
                    self.pos += self.vel * h;
                    left -= h;
                }
                if (self.pos - target).abs() < 0.3 && self.vel.abs() < 6.0 {
                    self.pos = target;
                    self.vel = 0.0;
                    self.motion = Motion::Idle;
                }
            }
        }
        self.pos != before
    }

    /// Le mouvement est fini et la position hors des bords : le ressort la ramène.
    fn settle(&mut self, bounce: bool) {
        if self.motion == Motion::Idle && self.over() != 0.0 {
            if bounce {
                let bound = self.clamp(self.pos);
                self.motion = Motion::Spring { target: bound };
            } else {
                self.pos = self.clamp(self.pos);
            }
        }
    }

    /// Va vers `target` en douceur (molette, clavier), depuis le mouvement en cours.
    fn glide_by(&mut self, delta: f32, bounce: bool) {
        self.to_end = false;
        let from = match self.motion {
            Motion::Glide { target, .. } => target,
            _ => self.pos,
        };
        let wanted = from + delta;
        let target = self.clamp(wanted);
        // Déjà au bout et on pousse encore : un petit rebond.
        if bounce && target == from && wanted != from && self.over() == 0.0 {
            let push = (wanted - from).clamp(-WHEEL_BOUNCE, WHEEL_BOUNCE);
            self.vel = push * SPRING_OMEGA * 0.6;
            self.motion = Motion::Spring { target };
            return;
        }
        self.motion = Motion::Glide {
            target,
            tau: WHEEL_TAU,
        };
    }
}

/// L'état d'une `ScrollView`.
#[derive(Default)]
pub struct ScrollState {
    axes: [AxisState; 2],
    /// L'heure du dernier pas.
    last_tick: Option<f64>,
    /// Le geste du pavé tactile : a-t-il commencé par `Began` (macOS) ? Heure du dernier `Changed`.
    gesture: Option<Gesture>,
    /// Le dernier mouvement (pour les barres).
    activity: f64,
    /// Le pointeur est sur une barre.
    hover: Option<usize>,
    /// Une barre est tenue : axe et décalage du pointeur dans le pouce.
    grab: Option<(usize, f32)>,
    viewport: Rect,
    /// Le dernier décalage envoyé à `.on_scroll_offset_change`.
    reported: Option<Vector>,
    /// `scroll_to` arrivé avant le premier layout.
    pending: Option<(Vector, bool)>,
    /// Le décalage du dernier placement du contenu.
    placed: Vector,
    /// The last geometry sent to `.on_scroll_geometry_change`.
    reported_geometry: Option<ScrollGeometry>,
    /// Laid out once: the default anchor is applied.
    laid_out: bool,
    /// Abstract Waves: each axis's thumb as a drop of matter while it is held (its start, in points),
    /// stretched by its speed.
    jelly: [super::jelly::Jelly; 2],
    /// The views of `.scroll_target_layout()`, in the scroll's coordinates, with their id.
    targets: Vec<(Rect, Option<Key>)>,
    /// The size of the view, for `.container_relative_frame` inside.
    container: Size,
    /// `.content_margins`.
    margins: veka_foundation::Insets,
    /// `.scroll_position(id:)`: the id last shown or asked for.
    position_seen: Option<Key>,
    /// Moving to the id asked for: the ids passed on the way are not reported.
    position_driving: bool,
    /// Laid out once: a new id is reached with an animation.
    position_animates: bool,
}

/// What a scroll view shows of its content, as SwiftUI's `ScrollGeometry`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScrollGeometry {
    /// How far the content has moved (positive: up or to the left).
    pub content_offset: Vector,
    /// The size of the content.
    pub content_size: Size,
    /// The size of the view.
    pub container_size: Size,
}

impl ScrollGeometry {
    /// The part of the content in view, in the content's coordinates.
    pub fn visible_rect(&self) -> Rect {
        Rect::new(
            self.content_offset.x,
            self.content_offset.y,
            self.container_size.width,
            self.container_size.height,
        )
    }

    /// The largest offset, without going past the edges.
    pub fn max_offset(&self) -> Vector {
        Vector::new(
            (self.content_size.width - self.container_size.width).max(0.0),
            (self.content_size.height - self.container_size.height).max(0.0),
        )
    }

    /// The bottom of the content is in view (to within half a point).
    pub fn is_at_bottom(&self) -> bool {
        self.content_offset.y >= self.max_offset().y - 0.5
    }
}

#[derive(Clone, Copy, Debug)]
struct Gesture {
    /// Le système dit quand le geste finit (macOS) : l'élan part de `Ended`.
    phased: bool,
    last: f64,
    /// How far the finger went since `last`, on each axis, not counted in the speed yet.
    travel: [f32; 2],
}

impl ScrollState {
    /// Le décalage affiché (positif : le contenu est monté ou parti à gauche).
    pub fn offset(&self) -> Vector {
        Vector::new(self.axes[0].pos, self.axes[1].pos)
    }

    /// Notes `g` as sent to `.on_scroll_geometry_change`: false when it was already.
    pub(crate) fn take_geometry_change(&mut self, g: ScrollGeometry) -> bool {
        self.reported_geometry.replace(g) != Some(g)
    }

    /// The offset, the size of the content and of the view.
    pub fn geometry(&self) -> ScrollGeometry {
        ScrollGeometry {
            content_offset: self.offset(),
            content_size: Size::new(self.axes[0].content, self.axes[1].content),
            container_size: Size::new(self.axes[0].view, self.axes[1].view),
        }
    }

    /// Le plus grand décalage, sans dépasser les bords.
    pub fn max_offset(&self) -> Vector {
        Vector::new(self.axes[0].max, self.axes[1].max)
    }

    /// Vrai pendant un mouvement (doigt, élan, molette, ressort).
    pub fn is_moving(&self) -> bool {
        self.axes.iter().any(AxisState::moving) || self.gesture.is_some()
    }

    /// Where the axis `i` may stop with `behavior`, sorted: each page, or the start of each target (less
    /// the margin), and both ends. Empty: it stops anywhere (`.view_aligned` without targets).
    fn snap_points(&self, i: usize, behavior: ScrollTargetBehavior) -> Vec<f32> {
        let a = &self.axes[i];
        let mut points = Vec::new();
        match behavior {
            ScrollTargetBehavior::Paging => {
                let page = a.view.max(1.0);
                let mut k = 0.0;
                while k * page < a.max {
                    points.push(k * page);
                    k += 1.0;
                }
            }
            ScrollTargetBehavior::ViewAligned => {
                if self.targets.is_empty() {
                    return points;
                }
                let margin = if i == 0 {
                    self.margins.leading
                } else {
                    self.margins.top
                };
                points.push(0.0);
                for (r, _) in &self.targets {
                    let start = if i == 0 { r.x() } else { r.y() };
                    points.push(a.clamp(start - margin));
                }
            }
        }
        points.push(a.max);
        points.sort_by(f32::total_cmp);
        points.dedup_by(|x, y| (*x - *y).abs() < 0.5);
        points
    }

    /// Where the axis `i` stops: near `projected`, at least one point further in `dir` (-1, 0, 1) from
    /// `from` for a page at a time, from where it is for the others.
    fn snap(&self, i: usize, behavior: ScrollTargetBehavior, projected: f32, dir: i8) -> Option<f32> {
        let points = self.snap_points(i, behavior);
        if points.is_empty() {
            return None;
        }
        let a = &self.axes[i];
        let nearest = |x: f32| {
            points
                .iter()
                .copied()
                .min_by(|p, q| (p - x).abs().total_cmp(&(q - x).abs()))
                .unwrap_or(0.0)
        };
        let after = |x: f32| points.iter().copied().find(|&p| p > x + 0.5);
        let before = |x: f32| points.iter().rev().copied().find(|&p| p < x - 0.5);
        Some(match behavior {
            ScrollTargetBehavior::Paging => {
                let base = nearest(a.from);
                match dir {
                    1 => after(base).unwrap_or(base),
                    -1 => before(base).unwrap_or(base),
                    _ => nearest(projected),
                }
            }
            ScrollTargetBehavior::ViewAligned => {
                let n = nearest(projected);
                match dir {
                    1 if n < a.pos - 0.5 => after(a.pos).unwrap_or(n),
                    -1 if n > a.pos + 0.5 => before(a.pos).unwrap_or(n),
                    _ => n,
                }
            }
        })
    }

    /// A glide of the wheel or the keyboard on the axis `i`, from `prev` (where it was going): it ends on
    /// a point of `behavior`.
    fn snap_glide(&mut self, i: usize, behavior: ScrollTargetBehavior, prev: f32, delta: f32) {
        let Motion::Glide { target, .. } = self.axes[i].motion else {
            return;
        };
        let dir = if delta > 0.0 { 1 } else { -1 };
        let to = match behavior {
            ScrollTargetBehavior::Paging => {
                // One page per turn: the turns that come while it moves keep the page it goes to.
                let a = &self.axes[i];
                if (prev - a.pos).abs() > a.view * 0.25 && (prev - a.pos).signum() == delta.signum() {
                    Some(prev)
                } else {
                    self.axes[i].from = prev;
                    self.snap(i, behavior, target, dir)
                }
            }
            ScrollTargetBehavior::ViewAligned => {
                let to = self.snap(i, behavior, target, 0);
                // At least one view further than where it was going.
                match to {
                    Some(t) if (t - prev) * delta <= 0.0 => {
                        let points = self.snap_points(i, behavior);
                        if delta > 0.0 {
                            points.into_iter().find(|&p| p > prev + 0.5).or(to)
                        } else {
                            points.into_iter().rev().find(|&p| p < prev - 0.5).or(to)
                        }
                    }
                    t => t,
                }
            }
        };
        if let Some(t) = to {
            self.axes[i].motion = Motion::Glide {
                target: t,
                tau: WHEEL_TAU,
            };
        }
    }

    fn component(v: Vector, i: usize) -> f32 {
        if i == 0 { v.x } else { v.y }
    }

    /// La zone visible, en coordonnées de la fenêtre (au dernier placement).
    pub(crate) fn viewport(&self) -> Rect {
        self.viewport
    }

    /// The size of the view, known before its content is measured.
    pub(crate) fn container_size(&self) -> Size {
        self.container
    }

    /// `.content_margins` of the view.
    pub(crate) fn content_margins(&self) -> veka_foundation::Insets {
        self.margins
    }

    /// Le contenu a grandi (ou rapetissé) de `delta` avant la zone visible, sur l'axe `i` (0 : x, 1 : y) :
    /// le décalage suit pour que rien ne saute à l'écran (une `LazyVStack` qui mesure ses lignes).
    pub(crate) fn shift(&mut self, i: usize, delta: f32) {
        let a = &mut self.axes[i];
        a.pos += delta;
        a.content += delta;
        a.max = (a.max + delta).max(0.0);
        match &mut a.motion {
            Motion::Glide { target, .. } => *target += delta,
            Motion::Drag { raw } => *raw += delta,
            Motion::Spring { target } if *target > 0.0 => *target += delta,
            _ => {}
        }
        if i == 0 {
            self.placed.x += delta;
        } else {
            self.placed.y += delta;
        }
    }

    /// Va vers ce décalage : animé (ressort) ou tout de suite.
    pub(crate) fn go_to(&mut self, target: Vector, animated: bool) {
        if self.viewport.width() <= 0.0 && self.viewport.height() <= 0.0 {
            self.pending = Some((target, animated));
            return;
        }
        for (i, a) in self.axes.iter_mut().enumerate() {
            let t = a.clamp(Self::component(target, i));
            if animated {
                a.motion = Motion::Glide { target: t, tau: 0.09 };
            } else {
                a.pos = t;
                a.vel = 0.0;
                a.motion = Motion::Idle;
            }
        }
    }

    /// Le décalage qui montre `r` (en coordonnées du contenu, origine en haut à gauche du contenu),
    /// aligné sur `anchor`, ou le plus petit déplacement qui le rend visible.
    fn reveal(&self, r: Rect, anchor: Option<UnitPoint>) -> Vector {
        let view = self.viewport.size;
        let mut out = [0.0f32; 2];
        for (i, a) in self.axes.iter().enumerate() {
            let (start, len, vlen) = if i == 0 {
                (r.x(), r.width(), view.width)
            } else {
                (r.y(), r.height(), view.height)
            };
            out[i] = match anchor {
                Some(u) => {
                    let f = if i == 0 { u.x } else { u.y };
                    start + len * f - vlen * f
                }
                None => {
                    let (lo, hi) = (start - REVEAL_MARGIN, start + len + REVEAL_MARGIN);
                    if lo < a.pos {
                        lo
                    } else if hi > a.pos + vlen {
                        (hi - vlen).min(lo)
                    } else {
                        a.pos
                    }
                }
            };
        }
        Vector::new(out[0], out[1])
    }
}

/// The direction a gesture asks for when it ends: its speed, or how far it went (a quarter of a page).
fn gesture_dir(a: &AxisState, behavior: ScrollTargetBehavior) -> i8 {
    let moved = a.pos - a.from;
    let far = match behavior {
        ScrollTargetBehavior::Paging => a.view * 0.25,
        ScrollTargetBehavior::ViewAligned => f32::INFINITY,
    };
    if a.vel.abs() > 150.0 {
        a.vel.signum() as i8
    } else if moved.abs() > far {
        moved.signum() as i8
    } else {
        0
    }
}

fn bounce_on(env: &crate::env::Environment, a: &AxisState, vertical: bool) -> bool {
    match env.scroll_bounce {
        ScrollBounce::Never => false,
        ScrollBounce::BasedOnSize => a.max > 0.0,
        ScrollBounce::Always => a.max > 0.0 || vertical,
    }
}

impl ScrollViewPrim {
    /// Le rectangle de la barre de l'axe `i` (le pouce), s'il y en a une.
    fn thumb(st: &ScrollState, rect: Rect, i: usize, wide: bool) -> Option<Rect> {
        let a = &st.axes[i];
        if a.max <= 0.0 || a.content <= 0.0 {
            return None;
        }
        let thick = if wide { INDICATOR_WIDE } else { INDICATOR_THIN };
        let other = st.axes[1 - i].max > 0.0;
        let track = a.view - 2.0 * INDICATOR_MARGIN - if other { INDICATOR_WIDE } else { 0.0 };
        // Le pouce rapetisse quand le contenu dépasse le bord.
        let visible = (a.view - a.over().abs()).max(INDICATOR_MIN);
        let len = (track * visible / a.content).clamp(INDICATOR_MIN.min(track), track);
        let t = (a.pos / a.max).clamp(0.0, 1.0);
        let start = INDICATOR_MARGIN + (track - len) * t;
        Some(if i == 1 {
            Rect::new(
                rect.max_x() - INDICATOR_MARGIN - thick,
                rect.y() + start,
                thick,
                len,
            )
        } else {
            Rect::new(
                rect.x() + start,
                rect.max_y() - INDICATOR_MARGIN - thick,
                len,
                thick,
            )
        })
    }

    /// La bande où vit la barre de l'axe `i` (pour le survol et le clic).
    fn track(st: &ScrollState, rect: Rect, i: usize) -> Option<Rect> {
        let a = &st.axes[i];
        if a.max <= 0.0 {
            return None;
        }
        let band = INDICATOR_WIDE + 2.0 * INDICATOR_MARGIN;
        Some(if i == 1 {
            Rect::new(rect.max_x() - band, rect.y(), band, rect.height())
        } else {
            Rect::new(rect.x(), rect.max_y() - band, rect.width(), band)
        })
    }

    fn indicator_alpha(st: &ScrollState, env: &crate::env::Environment, now: f64) -> f32 {
        match env.scroll_indicators {
            ScrollIndicators::Hidden => 0.0,
            ScrollIndicators::Visible => 1.0,
            ScrollIndicators::Automatic => {
                if st.grab.is_some() || st.hover.is_some() || st.is_moving() {
                    return 1.0;
                }
                if st.last_tick.is_none() {
                    // Jamais défilé : pas de barre.
                    return 0.0;
                }
                let idle = now - st.activity - INDICATOR_HOLD;
                if idle <= 0.0 {
                    1.0
                } else {
                    (1.0 - idle / INDICATOR_FADE).clamp(0.0, 1.0) as f32
                }
            }
        }
    }

    fn report(&self, st: &mut ScrollState) -> Option<Action> {
        let f = self.on_offset.clone()?;
        let off = st.offset();
        if st.reported == Some(off) {
            return None;
        }
        st.reported = Some(off);
        Some(Action::new(move || f(off)))
    }
}

impl Primitive for ScrollViewPrim {
    /// Its content keeps its offset as it is; right to left, a horizontal scroll starts at its right end.
    fn mirrors_children(&self) -> bool {
        false
    }

    fn accessibility(
        &self,
        _: &dyn std::any::Any,
        _: &crate::env::Environment,
    ) -> Option<crate::access::AccessInfo> {
        Some(crate::access::AccessInfo::new(accesskit::Role::ScrollView))
    }

    fn name(&self) -> &'static str {
        "ScrollView"
    }

    fn create_state(&self) -> Box<dyn Any> {
        Box::new(ScrollState::default())
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        let Some(&child) = cx.children().first() else {
            return Size::new(p.width.unwrap_or(0.0), p.height.unwrap_or(0.0));
        };
        let m = cx.env().content_margins;
        let (mw, mh) = (m.leading + m.trailing, m.top + m.bottom);
        let inner = Proposal::new(
            if self.axes.horizontal {
                None
            } else {
                p.width.map(|w| (w - mw).max(0.0))
            },
            if self.axes.vertical {
                None
            } else {
                p.height.map(|h| (h - mh).max(0.0))
            },
        );
        let container = cx.state_and_text(|st: &mut ScrollState, _, _| {
            let c = Size::new(
                p.width.unwrap_or(st.container.width),
                p.height.unwrap_or(st.container.height),
            );
            std::mem::replace(&mut st.container, c) != c
        });
        if container {
            clear_measures(cx.tree, child);
        }
        let s = cx.measure(child, inner);
        Size::new(p.width.unwrap_or(s.width + mw), p.height.unwrap_or(s.height + mh))
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let children = cx.children();
        let Some(&child) = children.first() else { return };
        let m = cx.env().content_margins;
        let (mw, mh) = (m.leading + m.trailing, m.top + m.bottom);
        let inner = Proposal::new(
            if self.axes.horizontal {
                None
            } else {
                Some((rect.width() - mw).max(0.0))
            },
            if self.axes.vertical {
                None
            } else {
                Some((rect.height() - mh).max(0.0))
            },
        );
        // The size of the container, for `.container_relative_frame` inside: known before the content is
        // measured.
        let container = cx.state_and_text(|st: &mut ScrollState, _, _| {
            st.viewport = rect;
            st.margins = m;
            std::mem::replace(&mut st.container, rect.size) != rect.size
        });
        if container {
            clear_measures(cx.tree, child);
        }
        let inner_size = cx.measure(child, inner);
        // The content with its margins: what scrolls.
        let size = Size::new(inner_size.width + mw, inner_size.height + mh);
        let axes = self.axes;
        let rtl = cx.env().layout_direction == crate::LayoutDirection::RightToLeft;
        let offset = cx.state_and_text(|st: &mut ScrollState, _, env| {
            let first = !std::mem::replace(&mut st.laid_out, true);
            let anchor = env.scroll_anchor;
            let rtl = env.layout_direction == crate::LayoutDirection::RightToLeft;
            for i in 0..2 {
                let a = &mut st.axes[i];
                // At the end before this layout (a console that keeps to its last line).
                let was_at_end = a.pos >= a.max - 0.5;
                let (content, view) = if i == 0 {
                    (size.width, rect.width())
                } else {
                    (size.height, rect.height())
                };
                a.content = content;
                a.view = view;
                a.max = if axes.has(i) {
                    (content - view).max(0.0)
                } else {
                    0.0
                };
                if a.to_end {
                    match &mut a.motion {
                        Motion::Glide { target, .. } => *target = a.max,
                        _ => a.to_end = false,
                    }
                }
                // Le contenu a rapetissé : on reste dans les bords (sauf pendant un mouvement).
                if !a.moving() && a.over() != 0.0 {
                    a.pos = a.clamp(a.pos);
                }
                if env.scroll_disabled && !a.moving() {
                    a.pos = a.clamp(a.pos);
                }
                // `.default_scroll_anchor`: the start, then the end kept when the content grows.
                if let Some(u) = anchor
                    && axes.has(i)
                    && !a.moving()
                {
                    let f = if i == 0 { u.x } else { u.y }.clamp(0.0, 1.0);
                    if first || (f >= 1.0 && was_at_end) {
                        a.pos = a.max * f;
                    }
                } else if i == 0 && rtl && first && axes.has(0) {
                    // Right to left, a row starts on the right: its first views.
                    a.pos = a.max;
                }
            }
            if let Some((t, animated)) = st.pending.take() {
                st.go_to(t, animated);
            }
            st.placed = st.offset();
            st.placed
        });
        let fill = self.fill_viewport;
        let content_rect = move |offset: Vector| {
            // Sur l'axe qui ne défile pas, un contenu plus étroit est centré, comme SwiftUI.
            let x = if axes.horizontal && rtl && size.width < rect.width() {
                // Narrower than the view, right to left: on the right.
                rect.max_x() - size.width
            } else if axes.horizontal {
                rect.x() - offset.x
            } else {
                rect.x() + (rect.width() - size.width) / 2.0
            };
            let y = if axes.vertical {
                rect.y() - offset.y
            } else {
                rect.y() + (rect.height() - size.height) / 2.0
            };
            let (w, h) = if fill {
                (
                    inner_size.width.max(rect.width() - mw),
                    inner_size.height.max(rect.height() - mh),
                )
            } else {
                (inner_size.width, inner_size.height)
            };
            Rect::new(x + m.leading, y + m.top, w, h)
        };
        cx.place(child, content_rect(offset));
        // The views of `.scroll_target_layout()`, in the scroll's coordinates (0: the start of the content).
        let mut targets = Vec::new();
        if (cx.tree.nodes[child].prim.as_ref() as &dyn Any).is::<ScrollTargetLayoutPrim>() {
            if let Some(container) = cx.tree.live_children_iter(child).next() {
                collect_targets(cx.tree, container, true, &mut targets);
            }
        } else {
            collect_targets(cx.tree, child, false, &mut targets);
        }
        let origin = Point::new(rect.x() - offset.x, rect.y() - offset.y);
        for (r, _) in &mut targets {
            *r = Rect::new(r.x() - origin.x, r.y() - origin.y, r.width(), r.height());
        }
        // `.scroll_position(id:)`: the view asked for, at the start of the view.
        let requested = self.position.as_ref().map(|p| p.requested.clone());
        let moved = cx.state_and_text(|st: &mut ScrollState, _, _| {
            st.targets = targets;
            let requested = requested?;
            if requested == st.position_seen {
                return None;
            }
            let Some(key) = requested.clone() else {
                st.position_seen = None;
                return None;
            };
            let r = st.targets.iter().find(|(_, k)| k.as_ref() == Some(&key))?.0;
            st.position_seen = requested;
            st.position_driving = true;
            let to = Vector::new(r.x() - st.margins.leading, r.y() - st.margins.top);
            let animated = st.position_animates;
            st.position_animates = true;
            let to = Vector::new(
                if axes.horizontal { to.x } else { st.offset().x },
                if axes.vertical { to.y } else { st.offset().y },
            );
            st.go_to(to, animated);
            st.placed = st.offset();
            Some((st.placed, animated))
        });
        if let Some((offset, animated)) = moved {
            if animated {
                cx.request_tick();
            } else {
                cx.place(child, content_rect(offset));
            }
        }
        // Once laid out, a change of the state is animated.
        cx.state_and_text(|st: &mut ScrollState, _, _| st.position_animates = true);
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        if cx.env().scroll_clip_disabled {
            cx.paint_children();
        } else {
            cx.list().push(DrawCommand::PushClip {
                shape: Shape::Rectangle,
                rect,
            });
            cx.tree.view.set(Some(rect));
            cx.paint_children();
            cx.list().push(DrawCommand::PopClip);
        }
        let st = cx.state::<ScrollState>();
        let env = cx.env();
        let alpha = Self::indicator_alpha(st, env, st.last_tick.unwrap_or(0.0));
        if alpha <= 0.0 {
            return;
        }
        let ink = env.text_style().color;
        let mut thumbs = Vec::new();
        for i in 0..2 {
            let grabbed = st.grab.is_some_and(|g| g.0 == i);
            let hovered = st.hover == Some(i);
            if let Some(t) = Self::thumb(st, rect, i, hovered || grabbed) {
                // The theme's `ScrollThumb`, `.Hovered`, `.Pressed`; otherwise the text color, faded.
                let state = if grabbed {
                    veka_colora::ControlState::Pressed
                } else if hovered {
                    veka_colora::ControlState::Hovered
                } else {
                    veka_colora::ControlState::Normal
                };
                let token = veka_colora::Token::ScrollThumb;
                let color = env.state_color(&token, state).unwrap_or_else(|| {
                    if env.theme_sets(&token) {
                        env.color(&veka_colora::Paint::from(token.clone()))
                    } else {
                        ink.with_alpha(0.45)
                    }
                });
                thumbs.push((i, t, color, grabbed));
            }
        }
        if env.waves_controls() {
            let jellies = st.jelly;
            for (i, t, color, grabbed) in thumbs {
                // Held, stretched along its axis by its speed (see `jelly`).
                let j = jellies[i];
                let t = if grabbed {
                    let (s, p) = (j.scale().0, j.pivot());
                    if i == 1 {
                        let (c, l) = super::jelly::deform(t.center().y, t.height(), s, p);
                        let w = t.width() / s.sqrt();
                        Rect::new(t.center().x - w * 0.5, c - l * 0.5, w, l)
                    } else {
                        let (c, l) = super::jelly::deform(t.center().x, t.width(), s, p);
                        let h = t.height() / s.sqrt();
                        Rect::new(c - l * 0.5, t.center().y - h * 0.5, l, h)
                    }
                } else {
                    t
                };
                super::waves_controls::scroll_thumb(cx, t, color, grabbed, alpha);
            }
            return;
        }
        for (_, t, color, _) in thumbs {
            cx.list().fill(
                Shape::RoundedRectangle(CornerRadii::all(t.width().min(t.height()) / 2.0)),
                t,
                color.with_alpha(color.a * alpha),
            );
        }
    }

    fn hit_shape(&self) -> Option<Shape> {
        Some(Shape::Rectangle)
    }

    fn clips_hits(&self) -> bool {
        true
    }

    fn hits_before_children(&self, state: &dyn Any, rect: Rect, p: Point) -> bool {
        let Some(st) = state.downcast_ref::<ScrollState>() else {
            return false;
        };
        (0..2).any(|i| Self::track(st, rect, i).is_some_and(|t| t.contains(p)))
    }

    fn pointer(&self, cx: &mut EventCx<'_>, event: PointerEvent) -> EventResult {
        let rect = cx.rect();
        let now = cx.now();
        let hidden = cx.env().scroll_indicators == ScrollIndicators::Hidden;
        let behavior = cx.env().scroll_target_behavior;
        let st = cx.state::<ScrollState>();
        let on_track = |st: &ScrollState, p: Point| {
            (0..2).find(|&i| Self::track(st, rect, i).is_some_and(|t| t.contains(p)))
        };
        match event {
            PointerEvent::Move { position, .. } => {
                if let Some((i, grab)) = st.grab {
                    let Some(t) = Self::thumb(st, rect, i, true) else {
                        return EventResult::default();
                    };
                    let a_len = if i == 1 { t.height() } else { t.width() };
                    let start = if i == 1 { rect.y() } else { rect.x() };
                    let p = if i == 1 { position.y } else { position.x };
                    let other = st.axes[1 - i].max > 0.0;
                    let a = &mut st.axes[i];
                    let track = a.view - 2.0 * INDICATOR_MARGIN - if other { INDICATOR_WIDE } else { 0.0 };
                    let free = (track - a_len).max(1.0);
                    let t = ((p - grab - start - INDICATOR_MARGIN) / free).clamp(0.0, 1.0);
                    a.pos = t * a.max;
                    a.vel = 0.0;
                    a.motion = Motion::Idle;
                    st.activity = now;
                    return EventResult {
                        handled: true,
                        repaint: true,
                        animate: true,
                        ..Default::default()
                    };
                }
                let hover = if hidden { None } else { on_track(st, position) };
                let changed = hover != st.hover;
                st.hover = hover;
                if hover.is_some() {
                    st.activity = now;
                }
                EventResult {
                    handled: false,
                    repaint: changed,
                    animate: changed,
                    ..Default::default()
                }
            }
            PointerEvent::Leave => {
                let changed = st.hover.take().is_some();
                EventResult {
                    repaint: changed,
                    animate: changed,
                    ..Default::default()
                }
            }
            PointerEvent::Down { position } => {
                let Some(i) = (if hidden { None } else { on_track(st, position) }) else {
                    return EventResult::default();
                };
                let Some(t) = Self::thumb(st, rect, i, true) else {
                    return EventResult::default();
                };
                let (p, t0, t1) = if i == 1 {
                    (position.y, t.y(), t.max_y())
                } else {
                    (position.x, t.x(), t.max_x())
                };
                if p >= t0 && p <= t1 {
                    st.grab = Some((i, p - t0));
                } else {
                    // Clic à côté du pouce : une page dans cette direction.
                    let a = &mut st.axes[i];
                    let page = (a.view - PAGE_OVERLAP).max(a.view * 0.5);
                    a.glide_by(if p < t0 { -page } else { page }, false);
                }
                st.activity = now;
                EventResult {
                    handled: true,
                    repaint: true,
                    animate: true,
                    ..Default::default()
                }
            }
            PointerEvent::Up { .. } => {
                // A thumb let go: on the nearest page or view.
                if let Some((i, _)) = st.grab
                    && let Some(b) = behavior
                    && let Some(t) = st.snap(i, b, st.axes[i].pos, 0)
                {
                    st.axes[i].motion = Motion::Glide { target: t, tau: 0.09 };
                }
                st.grab = None;
                st.activity = now;
                EventResult {
                    handled: true,
                    repaint: true,
                    animate: true,
                    ..Default::default()
                }
            }
        }
    }

    fn scroll(&self, cx: &mut EventCx<'_>, event: &ScrollEvent) -> ScrollResult {
        if cx.env().scroll_disabled {
            return ScrollResult::Passed;
        }
        let now = cx.now();
        let behavior = cx.env().scroll_target_behavior;
        let env_bounce: [bool; 2];
        {
            let env = cx.env().clone();
            let st = cx.state::<ScrollState>();
            env_bounce = [
                bounce_on(&env, &st.axes[0], false),
                bounce_on(&env, &st.axes[1], true),
            ];
        }
        let axes = self.axes;
        let st = cx.state::<ScrollState>();
        // Un geste commence ici seulement si cette vue peut défiler dans sa direction principale.
        let main = if event.delta.y.abs() >= event.delta.x.abs() {
            1
        } else {
            0
        };
        let starts = matches!(event.phase, ScrollPhase::Began)
            || (event.delta != Vector::new(0.0, 0.0) && st.gesture.is_none());
        if starts
            && event.phase != ScrollPhase::Began
            && !(axes.has(main) && (st.axes[main].max > 0.0 || env_bounce[main]))
        {
            return ScrollResult::Passed;
        }
        if event.phase == ScrollPhase::Began && !(axes.vertical || axes.horizontal) {
            return ScrollResult::Passed;
        }
        if !st.is_moving() {
            st.last_tick = Some(now);
        }
        st.activity = now;
        match event.phase {
            ScrollPhase::Wheel => {
                st.gesture = None;
                for i in 0..2 {
                    let d = ScrollState::component(event.delta, i);
                    if axes.has(i) && d != 0.0 {
                        let a = &st.axes[i];
                        let prev = match a.motion {
                            Motion::Glide { target, .. } => target,
                            _ => a.pos,
                        };
                        st.axes[i].glide_by(d, env_bounce[i]);
                        if let Some(b) = behavior {
                            st.snap_glide(i, b, prev, d);
                        }
                    }
                }
            }
            ScrollPhase::Began => {
                st.gesture = Some(Gesture {
                    phased: true,
                    last: now,
                    travel: [0.0; 2],
                });
                for a in &mut st.axes {
                    let raw = a.raw_of(a.pos);
                    a.vel = 0.0;
                    a.from = a.pos;
                    a.motion = Motion::Drag { raw };
                }
            }
            ScrollPhase::Changed => {
                let g = st.gesture.get_or_insert(Gesture {
                    phased: false,
                    last: now,
                    travel: [0.0; 2],
                });
                g.travel[0] += event.delta.x;
                g.travel[1] += event.delta.y;
                let dt = (now - g.last) as f32;
                let travel = (now - g.last >= VELOCITY_SAMPLE).then(|| {
                    g.last = now;
                    std::mem::take(&mut g.travel)
                });
                for i in 0..2 {
                    let a = &mut st.axes[i];
                    if !axes.has(i) {
                        continue;
                    }
                    let d = ScrollState::component(event.delta, i);
                    let raw = match a.motion {
                        Motion::Drag { raw } => raw,
                        _ => {
                            a.from = a.pos;
                            a.raw_of(a.pos)
                        }
                    } + d;
                    a.pos = a.displayed(raw, env_bounce[i]);
                    let raw = if env_bounce[i] { raw } else { a.pos };
                    a.motion = Motion::Drag { raw };
                    // La vitesse du doigt, lissée.
                    if let Some(travel) = travel {
                        a.vel = if dt < 0.1 {
                            0.6 * travel[i] / dt + 0.4 * a.vel
                        } else {
                            0.0
                        };
                    }
                }
            }
            ScrollPhase::Ended => {
                let stale = st.gesture.is_some_and(|g| now - g.last > 0.06);
                st.gesture = None;
                for i in 0..2 {
                    if !matches!(st.axes[i].motion, Motion::Drag { .. }) {
                        continue;
                    }
                    if stale {
                        st.axes[i].vel = 0.0;
                    }
                    // `.scroll_target_behavior`: the momentum ends on a page or a view.
                    let snapped = behavior.filter(|_| axes.has(i)).and_then(|b| {
                        let a = &st.axes[i];
                        let projected = a.pos + a.vel * MOMENTUM_TAU;
                        st.snap(i, b, projected, gesture_dir(a, b))
                    });
                    let a = &mut st.axes[i];
                    if let Some(target) = snapped {
                        a.motion = Motion::Spring { target };
                        continue;
                    }
                    a.motion = if a.over() != 0.0 && env_bounce[i] {
                        Motion::Spring {
                            target: a.clamp(a.pos),
                        }
                    } else if a.vel.abs() > 30.0 {
                        Motion::Momentum
                    } else {
                        Motion::Idle
                    };
                    a.settle(env_bounce[i]);
                }
            }
        }
        ScrollResult::Consumed
    }

    fn key(&self, cx: &mut EventCx<'_>, event: &KeyEvent) -> EventResult {
        // Les touches de page font défiler verticalement, comme sur macOS et Windows : une vue qui ne
        // défile que de côté les laisse à la vue qui la contient.
        if cx.env().scroll_disabled || !self.axes.vertical || !event.modifiers.without_shift().is_empty() {
            return EventResult::default();
        }
        let now = cx.now();
        let behavior = cx.env().scroll_target_behavior;
        let st = cx.state::<ScrollState>();
        let a = &mut st.axes[1];
        if a.max <= 0.0 {
            return EventResult::default();
        }
        let page = (a.view - PAGE_OVERLAP).max(a.view * 0.5);
        let delta = match event.key {
            KeyCode::PageDown => page,
            KeyCode::PageUp => -page,
            KeyCode::Home => -a.pos - a.max,
            KeyCode::End => a.max * 2.0,
            _ => return EventResult::default(),
        };
        let idle = !a.moving();
        let prev = match a.motion {
            Motion::Glide { target, .. } => target,
            _ => a.pos,
        };
        a.glide_by(delta, false);
        a.to_end = event.key == KeyCode::End;
        if let Some(b) = behavior
            && !matches!(event.key, KeyCode::Home | KeyCode::End)
        {
            st.snap_glide(1, b, prev, delta);
        }
        if idle {
            st.last_tick = Some(now);
        }
        st.activity = now;
        EventResult {
            handled: true,
            repaint: true,
            animate: true,
            ..Default::default()
        }
    }

    fn tick(&self, cx: &mut EventCx<'_>) -> TickResult {
        let now = cx.now();
        let env = cx.env().clone();
        let st = cx.state::<ScrollState>();
        let dt = (now - st.last_tick.unwrap_or(now)).clamp(0.0, 0.1) as f32;
        st.last_tick = Some(now);
        // Un pavé sans phases (Windows) : le geste finit quand plus rien n'arrive. Son élan vient du
        // système, déjà reçu : seul le ressort des bords reste à faire.
        if let Some(g) = st.gesture
            && !g.phased
            && now - g.last > GESTURE_TIMEOUT
        {
            st.gesture = None;
            for (i, a) in st.axes.iter_mut().enumerate() {
                if matches!(a.motion, Motion::Drag { .. }) {
                    a.motion = Motion::Idle;
                    a.vel = 0.0;
                    a.settle(bounce_on(&env, a, i == 1));
                }
            }
            // Its momentum came from the system: on the page or view it ended near.
            if let Some(b) = env.scroll_target_behavior {
                for i in 0..2 {
                    let a = &st.axes[i];
                    if self.axes.has(i)
                        && let Some(t) = st.snap(i, b, a.pos, gesture_dir(a, b))
                    {
                        st.axes[i].motion = Motion::Glide { target: t, tau: 0.09 };
                    }
                }
            }
        }
        // Stopped between two pages or views (its content changed size, a `scroll_to`): to the nearest.
        if let Some(b) = env.scroll_target_behavior
            && st.gesture.is_none()
            && st.grab.is_none()
        {
            for i in 0..2 {
                let a = &st.axes[i];
                if self.axes.has(i)
                    && a.motion == Motion::Idle
                    && a.over() == 0.0
                    && let Some(t) = st.snap(i, b, a.pos, 0)
                    && (t - a.pos).abs() > 0.5
                {
                    st.axes[i].motion = Motion::Glide { target: t, tau: 0.09 };
                }
            }
        }
        let mut moved = false;
        for (i, a) in st.axes.iter_mut().enumerate() {
            let bounce = bounce_on(&env, a, i == 1);
            if dt > 0.0 {
                moved |= a.step(dt, bounce);
            }
            if !matches!(a.motion, Motion::Drag { .. }) {
                a.settle(bounce);
            }
        }
        moved |= st.offset() != st.placed;
        if moved {
            st.activity = now;
        }
        let moving = st.is_moving();
        let alpha_before = env.scroll_indicators == ScrollIndicators::Automatic;
        let fading = alpha_before
            && st.grab.is_none()
            && st.hover.is_none()
            && now - st.activity < INDICATOR_HOLD + INDICATOR_FADE + 0.05
            && st.axes.iter().any(|a| a.max > 0.0);
        // Abstract Waves: a held thumb stretches with its speed and wobbles when it stops.
        let mut wobbling = false;
        if env.waves_controls() && !env.reduces_motion() {
            let rect = cx.rect();
            let st = cx.state::<ScrollState>();
            for i in 0..2 {
                let held = st.grab.is_some_and(|g| g.0 == i);
                let Some(t) = Self::thumb(st, rect, i, true) else {
                    continue;
                };
                let at = if i == 1 { t.y() } else { t.x() };
                let j = &mut st.jelly[i];
                if held || j.moving(at, 0.0) && j.placed() {
                    if !j.placed() {
                        j.place(at);
                    }
                    wobbling |= j.step(&super::jelly::JellyStyle::KNOB, at, true, 0.0, dt) || held;
                } else {
                    j.place(at);
                }
            }
        }
        let st = cx.state::<ScrollState>();
        let action = self.report(st);
        TickResult {
            // La position affichée vient du layout : le premier pas après un geste replace aussi.
            moved: moved || action.is_some(),
            repaint: fading || moved || wobbling,
            active: moving || fading || wobbling,
            action,
        }
    }
}

/// Une vue qui défile, comme `ScrollView` de SwiftUI : `ScrollView![contenu]` défile verticalement.
pub fn scroll_view(axes: impl Into<ScrollAxes>, content: Element) -> Element {
    Element::new(
        ScrollViewPrim {
            axes: axes.into(),
            on_offset: None,
            on_geometry: None,
            fill_viewport: false,
            position: None,
        },
        vec![content],
    )
}

impl From<ScrollIndicators> for crate::schema::Value {
    fn from(v: ScrollIndicators) -> Self {
        crate::schema::Value::Enum(Rc::from(match v {
            ScrollIndicators::Automatic => "automatic",
            ScrollIndicators::Visible => "visible",
            ScrollIndicators::Hidden => "hidden",
        }))
    }
}

/// Le primitive des réglages du défilement (`.scroll_indicators`, `.scroll_disabled`, `.scroll_bounce`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ScrollEnv {
    Indicators(ScrollIndicators),
    Disabled(bool),
    Bounce(ScrollBounce),
    Anchor(Option<UnitPoint>),
    TargetBehavior(Option<ScrollTargetBehavior>),
    ClipDisabled(bool),
    ContentMargins(veka_foundation::Insets),
}

impl Primitive for ScrollEnv {
    fn name(&self) -> &'static str {
        match self {
            ScrollEnv::Indicators(_) => "scrollIndicators",
            ScrollEnv::Disabled(_) => "scrollDisabled",
            ScrollEnv::Bounce(_) => "scrollBounceBehavior",
            ScrollEnv::Anchor(_) => "defaultScrollAnchor",
            ScrollEnv::TargetBehavior(_) => "scrollTargetBehavior",
            ScrollEnv::ClipDisabled(_) => "scrollClipDisabled",
            ScrollEnv::ContentMargins(_) => "contentMargins",
        }
    }

    fn update_env(&self, env: &mut crate::env::EnvironmentEdit<'_>) -> bool {
        match *self {
            ScrollEnv::Indicators(v) => env.scroll_indicators = v,
            ScrollEnv::Disabled(v) => env.scroll_disabled = v,
            ScrollEnv::Bounce(v) => env.scroll_bounce = v,
            ScrollEnv::Anchor(v) => env.scroll_anchor = v,
            ScrollEnv::TargetBehavior(v) => env.scroll_target_behavior = v,
            ScrollEnv::ClipDisabled(v) => env.scroll_clip_disabled = v,
            ScrollEnv::ContentMargins(v) => env.content_margins = v,
        }
        true
    }
}

impl Element {
    /// Les barres des vues qui défilent dans le sous-arbre, comme `.scrollIndicators` de SwiftUI.
    pub fn scroll_indicators(self, v: ScrollIndicators) -> Element {
        self.wrap(ScrollEnv::Indicators(v))
    }

    /// Les vues qui défilent dans le sous-arbre ne bougent plus (`true`), comme `.scrollDisabled`.
    pub fn scroll_disabled(self, disabled: bool) -> Element {
        self.wrap(ScrollEnv::Disabled(disabled))
    }

    /// Les bords élastiques des vues qui défilent dans le sous-arbre, comme `.scrollBounceBehavior`.
    pub fn scroll_bounce(self, v: ScrollBounce) -> Element {
        self.wrap(ScrollEnv::Bounce(v))
    }

    /// Where the scroll views of the subtree start (`UnitPoint::BOTTOM`: at the end), like SwiftUI's
    /// `.defaultScrollAnchor`. At the bottom (or trailing side), a view that is at the end stays there when
    /// its content grows: a console, a chat.
    pub fn default_scroll_anchor(self, anchor: UnitPoint) -> Element {
        self.wrap(ScrollEnv::Anchor(Some(anchor)))
    }

    /// Where the scroll views of the subtree stop after a gesture, the wheel or Page Down, as SwiftUI's
    /// `.scrollTargetBehavior`: a page at a time (`Paging`), or on the edge of a view of
    /// `.scroll_target_layout()` (`ViewAligned`).
    pub fn scroll_target_behavior(self, behavior: ScrollTargetBehavior) -> Element {
        self.wrap(ScrollEnv::TargetBehavior(Some(behavior)))
    }

    /// The views of this container (a stack, a `LazyHStack`) are where a `.view_aligned` scroll view
    /// stops, and the ids `.scroll_position(id:)` names, as SwiftUI's `.scrollTargetLayout()`.
    pub fn scroll_target_layout(self) -> Element {
        self.wrap(ScrollTargetLayoutPrim)
    }

    /// The scroll views of the subtree draw their content past their edges (a shadow, a card that
    /// grows), as SwiftUI's `.scrollClipDisabled()`. The pointer still reaches only what is inside.
    pub fn scroll_clip_disabled(self) -> Element {
        self.wrap(ScrollEnv::ClipDisabled(true))
    }

    /// Space around the content of the scroll views of the subtree, inside their edges, as SwiftUI's
    /// `.contentMargins(_:for: .scrollContent)`: the content scrolls under it, up to the edges.
    pub fn content_margins(self, insets: veka_foundation::Insets) -> Element {
        self.wrap(ScrollEnv::ContentMargins(insets))
    }

    /// Ties the view shown at the start of this `ScrollView` (or `List`) to `id`, as SwiftUI's
    /// `.scrollPosition(id:)`: the ids are those of the views of its `.scroll_target_layout()`. Scrolling
    /// changes the state; changing the state scrolls there.
    pub fn scroll_position<T: ScrollId>(self, id: impl Into<crate::views::Bind<Option<T>>>) -> Element {
        let bind: crate::views::Bind<Option<T>> = id.into();
        let requested = (bind.get)().map(|v| v.to_key());
        let set: Rc<dyn Fn(Option<Key>)> = Rc::new(move |k: Option<Key>| {
            (bind.set)(k.as_ref().and_then(T::from_key));
        });
        self.map_scroll_view(move |mut p| {
            p.position = Some(ScrollPositionBinding {
                requested: requested.clone(),
                set: set.clone(),
            });
            p
        })
    }

    /// Called when the offset of a `ScrollView`, the size of its content or its own size change (to apply
    /// to the `ScrollView` itself, or a `List`), like SwiftUI's `.onScrollGeometryChange`.
    pub fn on_scroll_geometry_change(self, f: impl Fn(ScrollGeometry) + 'static) -> Element {
        let f: Rc<dyn Fn(ScrollGeometry)> = Rc::new(f);
        self.map_scroll_view(move |mut p| {
            p.on_geometry = Some(f.clone());
            p
        })
    }

    /// Appelé quand le décalage d'une `ScrollView` change (à appliquer à la `ScrollView` elle-même),
    /// comme `.onScrollGeometryChange` de SwiftUI. Le décalage est positif quand le contenu est monté.
    pub fn on_scroll_offset_change(self, f: impl Fn(Vector) + 'static) -> Element {
        let f: Rc<dyn Fn(Vector)> = Rc::new(f);
        self.map_scroll_view(move |mut p| {
            p.on_offset = Some(f.clone());
            p
        })
    }
}

impl Element {
    /// Changes the `ScrollView` this element is, or the one of the `List` it is (otherwise, nothing).
    fn map_scroll_view(self, f: impl Fn(ScrollViewPrim) -> ScrollViewPrim) -> Element {
        self.map_scroll_view_in(&f, 0)
    }

    /// Through the modifiers put on it before (`.scroll_target_behavior(…)`, `.frame(…)`): their one
    /// child, down to the `ScrollView` or the `List`.
    fn map_scroll_view_in(self, f: &dyn Fn(ScrollViewPrim) -> ScrollViewPrim, depth: usize) -> Element {
        match self.map_primitive::<ScrollViewPrim>(f) {
            Ok(e) => e,
            Err(mut e) => {
                let list = e.primitive::<crate::views::ListPrim>().is_some();
                if let crate::element::ElementKind::Primitive { children, .. } = &mut e.kind
                    && (list || children.len() == 1 && depth < 16)
                    && let Some(c) = children.first_mut()
                {
                    let child = std::mem::replace(c, crate::views::Text(""));
                    *c = if list {
                        child.map_primitive::<ScrollViewPrim>(f).unwrap_or_else(|c| c)
                    } else {
                        child.map_scroll_view_in(f, depth + 1)
                    };
                }
                e
            }
        }
    }
}

/// A type of id for `.scroll_position(id:)`: the views' `.id(…)`.
pub trait ScrollId: Clone + PartialEq + 'static {
    fn to_key(&self) -> Key;
    fn from_key(key: &Key) -> Option<Self>;
}

impl ScrollId for i64 {
    fn to_key(&self) -> Key {
        Key::Int(*self)
    }
    fn from_key(key: &Key) -> Option<Self> {
        match key {
            Key::Int(v) => Some(*v),
            Key::Str(_) => None,
        }
    }
}

impl ScrollId for i32 {
    fn to_key(&self) -> Key {
        Key::Int(i64::from(*self))
    }
    fn from_key(key: &Key) -> Option<Self> {
        i64::from_key(key).and_then(|v| i32::try_from(v).ok())
    }
}

impl ScrollId for usize {
    fn to_key(&self) -> Key {
        Key::Int(*self as i64)
    }
    fn from_key(key: &Key) -> Option<Self> {
        i64::from_key(key).and_then(|v| usize::try_from(v).ok())
    }
}

impl ScrollId for Key {
    fn to_key(&self) -> Key {
        self.clone()
    }
    fn from_key(key: &Key) -> Option<Self> {
        Some(key.clone())
    }
}

impl ScrollId for String {
    fn to_key(&self) -> Key {
        Key::Str(self.as_str().into())
    }
    fn from_key(key: &Key) -> Option<Self> {
        match key {
            Key::Str(s) => Some(s.to_string()),
            Key::Int(_) => None,
        }
    }
}

impl ScrollState {
    /// `.scroll_position(id:)`: the id of the first target at least half in view, from the start (after
    /// the margin) of the main axis.
    pub(crate) fn visible_target(&self, vertical: bool) -> Option<Key> {
        let o = self.offset();
        let (start, margin) = if vertical {
            (o.y, self.margins.top)
        } else {
            (o.x, self.margins.leading)
        };
        self.targets
            .iter()
            .find(|(r, _)| {
                let (s, l) = if vertical {
                    (r.y(), r.height())
                } else {
                    (r.x(), r.width())
                };
                s + l * 0.5 >= start + margin
            })
            .and_then(|(_, k)| k.clone())
    }

    /// `.scroll_position(id:)`: the id to give to the state, when it changed by scrolling.
    pub(crate) fn take_position_change(&mut self, vertical: bool) -> Option<Option<Key>> {
        if self.position_driving {
            if self.is_moving() {
                return None;
            }
            self.position_driving = false;
        }
        let k = self.visible_target(vertical);
        if k.is_none() || k == self.position_seen {
            return None;
        }
        self.position_seen = k.clone();
        Some(k)
    }
}

// --- ScrollViewReader -------------------------------------------------------------------------

/// Une demande de `scroll_to`, traitée à la prochaine image.
#[derive(Clone, Debug)]
pub(crate) struct ScrollRequest {
    pub key: Key,
    pub anchor: Option<UnitPoint>,
    pub animated: bool,
}

thread_local! {
    static REQUESTS: RefCell<Vec<ScrollRequest>> = const { RefCell::new(Vec::new()) };
}

pub(crate) fn take_scroll_requests() -> Vec<ScrollRequest> {
    REQUESTS.with(|r| std::mem::take(&mut *r.borrow_mut()))
}

pub(crate) fn has_scroll_requests() -> bool {
    REQUESTS.with(|r| !r.borrow().is_empty())
}

/// De quoi faire défiler jusqu'à une vue, comme `ScrollViewProxy` de SwiftUI.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScrollViewProxy;

impl ScrollViewProxy {
    /// Fait défiler les `ScrollView` qui la contiennent jusqu'à la vue qui porte `.id(id)`, alignée sur
    /// `anchor` (`None` : juste assez pour la voir). Animé dans un `with_animation`.
    pub fn scroll_to(&self, id: impl Into<Key>, anchor: Option<UnitPoint>) {
        let animated = crate::state::current_transaction().is_some();
        REQUESTS.with(|r| {
            r.borrow_mut().push(ScrollRequest {
                key: id.into(),
                anchor,
                animated,
            })
        });
        crate::state::wake_all();
    }
}

/// Donne un [`ScrollViewProxy`] au contenu, comme `ScrollViewReader` de SwiftUI.
#[allow(non_snake_case)]
pub fn ScrollViewReader(content: impl FnOnce(ScrollViewProxy) -> Element) -> Element {
    content(ScrollViewProxy)
}

/// Le décalage qui montre `target` (un rectangle affiché) dans la `ScrollView` du nœud `sv`.
pub(crate) fn reveal_offset(st: &ScrollState, target: Rect, anchor: Option<UnitPoint>) -> Vector {
    let o = st.offset();
    // En coordonnées du contenu.
    let r = Rect::new(
        target.x() - st.viewport.x() + o.x,
        target.y() - st.viewport.y() + o.y,
        target.width(),
        target.height(),
    );
    st.reveal(r, anchor)
}

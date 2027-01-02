//! Conteneurs de layout : `Stack` (H / V / Depth), `Spacer`, et les modifiers `padding` et `frame`.

use veka_foundation::{Insets, Rect, Size};

use crate::primitive::{LayoutCx, Primitive, Proposal};
use crate::tree::NodeId;

/// Axe d'une pile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Horizontal,
    Vertical,
    /// Les enfants sont superposés (ZStack).
    Depth,
}

/// Alignement sur un axe.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Alignment {
    Leading,
    #[default]
    Center,
    Trailing,
    /// In a `HStack`, the first lines of text share their baseline (elsewhere: `Leading`).
    FirstTextBaseline,
    /// In a `HStack`, the last lines of text share their baseline (elsewhere: `Trailing`).
    LastTextBaseline,
}

impl Alignment {
    /// Position d'un objet de longueur `inner` dans `outer`, à partir de `start`.
    pub fn offset(self, start: f32, outer: f32, inner: f32) -> f32 {
        match self {
            Alignment::Leading | Alignment::FirstTextBaseline => start,
            Alignment::Center => start + (outer - inner) * 0.5,
            Alignment::Trailing | Alignment::LastTextBaseline => start + outer - inner,
        }
    }

    /// `FirstTextBaseline` or `LastTextBaseline`.
    pub fn is_baseline(self) -> bool {
        matches!(self, Alignment::FirstTextBaseline | Alignment::LastTextBaseline)
    }
}

/// Espacement par défaut entre les enfants d'une pile.
pub const DEFAULT_SPACING: Gap = Gap::Token(crate::Spacing::Small);

/// A stack gap or a padding axis. Explicit numbers stay fixed even when equal to a default.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gap {
    Points(f32),
    Token(crate::Spacing),
    /// An exact distance Veka's own views chose on purpose: Veka Design Check does not report it.
    Exact(f32),
}
impl From<Option<f32>> for Gap {
    fn from(value: Option<f32>) -> Self {
        value.map_or(DEFAULT_SPACING, Self::Points)
    }
}
impl From<crate::Spacing> for Gap {
    fn from(value: crate::Spacing) -> Self {
        Self::Token(value)
    }
}
impl<T: crate::views::Length> From<T> for Gap {
    fn from(value: T) -> Self {
        Self::Points(value.points())
    }
}
impl Gap {
    pub(crate) fn resolve(self, cx: &LayoutCx<'_>) -> f32 {
        match self {
            Self::Points(n) | Self::Exact(n) => n,
            Self::Token(t) => t.resolve(cx.env().palette().theme),
        }
    }
}
impl Gap {
    /// `self`, made exact when the code that wrote it is Veka's own (a `veka-…/src` file): Design Check
    /// reports the numbers of the app, not those of Veka's controls or of a `.vk` file (checked on its own).
    pub(crate) fn exact_if_veka(self, caller: &std::panic::Location<'_>) -> Self {
        match self {
            Self::Points(p) if is_veka_source(caller.file()) => Self::Exact(p),
            g => g,
        }
    }
}

fn is_veka_source(file: &str) -> bool {
    let parts: Vec<&str> = file.split(['/', '\\']).collect();
    parts
        .windows(2)
        .any(|w| w[0].starts_with("veka-") && w[1] == "src")
}

/// Longueur minimale par défaut d'un `Spacer`.
pub const DEFAULT_SPACER_MIN: f32 = 8.0;

fn main_of(axis: Axis, s: Size) -> f32 {
    if axis == Axis::Horizontal {
        s.width
    } else {
        s.height
    }
}
fn cross_of(axis: Axis, s: Size) -> f32 {
    if axis == Axis::Horizontal {
        s.height
    } else {
        s.width
    }
}
fn proposal_main(axis: Axis, p: Proposal) -> Option<f32> {
    if axis == Axis::Horizontal {
        p.width
    } else {
        p.height
    }
}
fn proposal_cross(axis: Axis, p: Proposal) -> Option<f32> {
    if axis == Axis::Horizontal {
        p.height
    } else {
        p.width
    }
}
fn make_size(axis: Axis, main: f32, cross: f32) -> Size {
    if axis == Axis::Horizontal {
        Size::new(main, cross)
    } else {
        Size::new(cross, main)
    }
}
fn make_proposal(axis: Axis, main: Option<f32>, cross: Option<f32>) -> Proposal {
    if axis == Axis::Horizontal {
        Proposal::new(main, cross)
    } else {
        Proposal::new(cross, main)
    }
}

/// Une pile : enfants les uns après les autres sur un axe, ou superposés.
#[derive(Clone, Debug, PartialEq)]
pub struct Stack {
    pub axis: Axis,
    pub spacing: Gap,
    /// Alignement sur l'axe croisé (pour `Depth` : sur les deux axes).
    pub alignment: Alignment,
}

impl Stack {
    /// Répartit la place sur l'axe principal, comme SwiftUI : les enfants les moins flexibles
    /// d'abord, chacun recevant une part égale de ce qui reste.
    /// Mesure un enfant ; un `Divider` fait 1 point sur l'axe de la pile et toute la place sur l'autre.
    pub(crate) fn measure(&self, cx: &mut LayoutCx<'_>, c: NodeId, p: Proposal) -> Size {
        if cx.child_name(c) == "Divider" {
            let cross = proposal_cross(self.axis, p)
                .filter(|v| v.is_finite())
                .unwrap_or(0.0);
            return make_size(self.axis, crate::views::DIVIDER_THICKNESS, cross);
        }
        cx.measure(c, p)
    }

    pub(crate) fn distribute(
        &self,
        cx: &mut LayoutCx<'_>,
        children: &[NodeId],
        p: Proposal,
    ) -> Vec<(NodeId, Size)> {
        let priorities: Vec<f32> = children.iter().map(|&c| cx.tree.layout_priority_of(c)).collect();
        let Some(main) = proposal_main(self.axis, p).filter(|_| priorities.windows(2).any(|w| w[0] != w[1]))
        else {
            return self.distribute_equal(cx, children, p);
        };
        // `.layout_priority`, as in SwiftUI: the views of the highest priority share the space first,
        // keeping for the others only their minimum; then the next priority shares what is left.
        let axis = self.axis;
        let cross = proposal_cross(axis, p);
        let mut levels = priorities.clone();
        levels.sort_by(|a, b| b.total_cmp(a));
        levels.dedup();
        let minimum: Vec<f32> = children
            .iter()
            .map(|&c| main_of(axis, self.measure(cx, c, make_proposal(axis, Some(0.0), cross))))
            .collect();
        let mut remaining =
            (main - self.spacing.resolve(cx) * children.len().saturating_sub(1) as f32).max(0.0);
        let mut sizes: Vec<Option<Size>> = vec![None; children.len()];
        for level in levels {
            let group: Vec<usize> = (0..children.len()).filter(|&i| priorities[i] == level).collect();
            let lower: f32 = (0..children.len())
                .filter(|&i| priorities[i] < level)
                .map(|i| minimum[i])
                .sum();
            let ids: Vec<NodeId> = group.iter().map(|&i| children[i]).collect();
            let own =
                (remaining - lower).max(0.0) + self.spacing.resolve(cx) * ids.len().saturating_sub(1) as f32;
            for (k, (_, s)) in self
                .distribute_equal(cx, &ids, make_proposal(axis, Some(own), cross))
                .into_iter()
                .enumerate()
            {
                remaining = (remaining - main_of(axis, s)).max(0.0);
                sizes[group[k]] = Some(s);
            }
        }
        children
            .iter()
            .zip(sizes)
            .map(|(&c, s)| (c, s.unwrap_or(Size::ZERO)))
            .collect()
    }

    /// Shares the space among `children` of the same priority.
    fn distribute_equal(
        &self,
        cx: &mut LayoutCx<'_>,
        children: &[NodeId],
        p: Proposal,
    ) -> Vec<(NodeId, Size)> {
        let axis = self.axis;
        let cross = proposal_cross(axis, p);
        let n = children.len();
        let spacing = self.spacing.resolve(cx) * n.saturating_sub(1) as f32;
        let Some(main) = proposal_main(axis, p) else {
            return children
                .iter()
                .map(|&c| {
                    let s = self.measure(cx, c, make_proposal(axis, None, cross));
                    let s = if cx.child_name(c) == "Spacer" {
                        make_size(axis, main_of(axis, s), 0.0)
                    } else {
                        s
                    };
                    (c, s)
                })
                .collect();
        };
        // Comme SwiftUI, les Spacers passent après les autres enfants : on leur réserve leur longueur
        // minimale, puis ils se partagent ce qui reste.
        let spacer: Vec<bool> = children.iter().map(|&c| cx.child_name(c) == "Spacer").collect();
        let spacer_min: Vec<f32> = children
            .iter()
            .zip(&spacer)
            .map(|(&c, &is)| {
                if is {
                    main_of(axis, self.measure(cx, c, make_proposal(axis, Some(0.0), cross)))
                } else {
                    0.0
                }
            })
            .collect();
        let mut reserved: f32 = spacer_min.iter().sum();
        // Flexibilité = taille maximale - taille minimale sur l'axe principal.
        let mut order: Vec<(usize, f32)> = children
            .iter()
            .enumerate()
            .filter(|&(i, _)| !spacer[i])
            .map(|(i, &c)| {
                let lo = main_of(axis, self.measure(cx, c, make_proposal(axis, Some(0.0), cross)));
                let hi = main_of(
                    axis,
                    self.measure(cx, c, make_proposal(axis, Some(f32::INFINITY), cross)),
                );
                (i, hi - lo)
            })
            .collect();
        order.sort_by(|a, b| a.1.total_cmp(&b.1));
        order.extend((0..n).filter(|&i| spacer[i]).map(|i| (i, f32::INFINITY)));
        let others = n - spacer.iter().filter(|&&b| b).count();
        let mut remaining = (main - spacing).max(0.0);
        // Taille idéale de chaque enfant. Si toutes tiennent, chacun la reçoit d'abord et seul le surplus
        // est partagé : un texte ne passe pas à la ligne quand la pile a la place de l'écrire.
        let ideal: Vec<f32> = (0..n)
            .map(|i| {
                if spacer[i] {
                    0.0
                } else {
                    main_of(
                        axis,
                        self.measure(cx, children[i], make_proposal(axis, None, cross)),
                    )
                }
            })
            .collect();
        let fits = ideal.iter().sum::<f32>() + reserved <= remaining + 0.01;
        let mut ideal_left: f32 = if fits { ideal.iter().sum() } else { 0.0 };
        let mut sizes = vec![Size::ZERO; n];
        for (k, &(i, _)) in order.iter().enumerate() {
            let share = if spacer[i] {
                reserved -= spacer_min[i];
                (remaining / (n - k) as f32).max(spacer_min[i])
            } else if fits {
                ideal_left -= ideal[i];
                let extra = (remaining - reserved - ideal_left - ideal[i]).max(0.0);
                ideal[i] + extra / (others - k) as f32
            } else {
                ((remaining - reserved).max(0.0)) / (others - k) as f32
            };
            let mut s = self.measure(cx, children[i], make_proposal(axis, Some(share), cross));
            if spacer[i] {
                // Un Spacer ne prend aucune place sur l'axe croisé d'une pile.
                s = make_size(axis, main_of(axis, s), 0.0);
            }
            remaining = (remaining - main_of(axis, s)).max(0.0);
            sizes[i] = s;
        }
        children.iter().copied().zip(sizes).collect()
    }
}

impl Primitive for Stack {
    fn local_layout(&self) -> bool {
        true
    }

    fn same_layout(&self, new: &dyn Primitive) -> bool {
        crate::primitive::same(self, new)
    }

    fn name(&self) -> &'static str {
        match self.axis {
            Axis::Horizontal => "HStack",
            Axis::Vertical => "VStack",
            Axis::Depth => "ZStack",
        }
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        let children = cx.children();
        if self.axis == Axis::Depth {
            let mut s = Size::ZERO;
            for c in children {
                let m = cx.measure(c, p);
                s = Size::new(s.width.max(m.width), s.height.max(m.height));
            }
            return s;
        }
        self.size_of(cx, &children, p)
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let children = cx.children();
        if self.axis == Axis::Depth {
            for c in children {
                let s = cx.measure(c, Proposal::exact(rect.size));
                let x = self.alignment.offset(rect.x(), rect.width(), s.width);
                let y = self.alignment.offset(rect.y(), rect.height(), s.height);
                cx.place(c, Rect::new(x, y, s.width, s.height));
            }
            return;
        }
        self.place_children(cx, &children, rect);
    }
}

impl Stack {
    /// The guide of each child on the cross axis (from its top or leading edge), when the children are
    /// not simply aligned by their edges or centers: text baselines or `.alignment_guide`.
    fn guides(&self, cx: &mut LayoutCx<'_>, sizes: &[(NodeId, Size)]) -> Option<Vec<f32>> {
        let axis = if self.axis == Axis::Horizontal {
            Axis::Vertical
        } else {
            Axis::Horizontal
        };
        let custom: Vec<_> = sizes
            .iter()
            .map(|&(c, _)| crate::views::alignment_guide::guide_of(cx.tree, c, axis, self.alignment))
            .collect();
        let baseline = axis == Axis::Vertical && self.alignment.is_baseline();
        if !baseline && custom.iter().all(Option::is_none) {
            return None;
        }
        Some(
            sizes
                .iter()
                .zip(custom)
                .map(|(&(c, s), g)| {
                    let wants_text = axis == Axis::Vertical && (baseline || g.is_some());
                    let (first, last) = if wants_text {
                        (
                            crate::tree::text_baseline(cx.tree, cx.text, c, s, false).unwrap_or(s.height),
                            crate::tree::text_baseline(cx.tree, cx.text, c, s, true).unwrap_or(s.height),
                        )
                    } else {
                        (s.height, s.height)
                    };
                    let d = crate::views::ViewDimensions {
                        width: s.width,
                        height: s.height,
                        first_text_baseline: first,
                        last_text_baseline: last,
                    };
                    match g {
                        Some(f) => f(d),
                        None => d.default_guide(axis, self.alignment),
                    }
                })
                .collect(),
        )
    }

    /// The room needed before and after the shared guide, on the cross axis.
    fn guide_extent(&self, sizes: &[(NodeId, Size)], guides: &[f32]) -> (f32, f32) {
        sizes
            .iter()
            .zip(guides)
            .fold((0.0f32, 0.0f32), |(a, d), (&(_, s), &g)| {
                (a.max(g), d.max(cross_of(self.axis, s) - g))
            })
    }

    /// The size of `children` (some of the node's children) one after the other on the stack's axis.
    pub(crate) fn size_of(&self, cx: &mut LayoutCx<'_>, children: &[NodeId], p: Proposal) -> Size {
        let sizes = self.distribute(cx, children, p);
        let main: f32 = sizes.iter().map(|(_, s)| main_of(self.axis, *s)).sum::<f32>()
            + self.spacing.resolve(cx) * sizes.len().saturating_sub(1) as f32;
        let cross = if let Some(g) = self.guides(cx, &sizes) {
            let (before, after) = self.guide_extent(&sizes, &g);
            before + after
        } else {
            sizes
                .iter()
                .map(|(_, s)| cross_of(self.axis, *s))
                .fold(0.0, f32::max)
        };
        make_size(self.axis, main, cross)
    }

    /// Places `children` (some of the node's children) one after the other in `rect`.
    pub(crate) fn place_children(&self, cx: &mut LayoutCx<'_>, children: &[NodeId], rect: Rect) {
        let sizes = self.distribute(cx, children, Proposal::exact(rect.size));
        let mut pos = if self.axis == Axis::Horizontal {
            rect.x()
        } else {
            rect.y()
        };
        // Guides (baselines, `.alignment_guide`): the line they share, its block centered across.
        let guides = self.guides(cx, &sizes).map(|g| {
            let (before, after) = self.guide_extent(&sizes, &g);
            let (start, len) = if self.axis == Axis::Horizontal {
                (rect.y(), rect.height())
            } else {
                (rect.x(), rect.width())
            };
            (start + (len - before - after) * 0.5 + before, g)
        });
        for (k, (c, s)) in sizes.into_iter().enumerate() {
            let at = |start: f32, len: f32, inner: f32| match &guides {
                Some((line, g)) => line - g[k],
                None => self.alignment.offset(start, len, inner),
            };
            let r = if self.axis == Axis::Horizontal {
                Rect::new(pos, at(rect.y(), rect.height(), s.height), s.width, s.height)
            } else {
                Rect::new(at(rect.x(), rect.width(), s.width), pos, s.width, s.height)
            };
            cx.place(c, r);
            pos += main_of(self.axis, s) + self.spacing.resolve(cx);
        }
    }
}

/// Espace flexible qui pousse ses voisins dans une pile.
#[derive(Clone, Debug, PartialEq)]
pub struct Spacer {
    pub min_length: f32,
}

impl Primitive for Spacer {
    fn local_layout(&self) -> bool {
        true
    }

    fn same_layout(&self, new: &dyn Primitive) -> bool {
        crate::primitive::same(self, new)
    }

    fn name(&self) -> &'static str {
        "Spacer"
    }

    fn size_that_fits(&self, _cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        // Sans connaître l'axe de la pile, un Spacer s'étend sur les deux axes proposés et vaut 0 sur
        // l'axe croisé d'une pile (la pile prend le maximum de ses enfants, et l'axe croisé n'est
        // pas proposé à l'infini).
        let w = p
            .width
            .map(|w| if w.is_finite() { w.max(self.min_length) } else { w })
            .unwrap_or(self.min_length);
        let h = p
            .height
            .map(|h| if h.is_finite() { h.max(self.min_length) } else { h })
            .unwrap_or(self.min_length);
        Size::new(w.min(f32::MAX), h.min(f32::MAX))
    }
}

/// Marges autour du contenu.
#[derive(Clone, Debug, PartialEq)]
pub enum Padding {
    Fixed(Insets),
    Axes(Gap, Gap),
}

impl Padding {
    fn resolved(&self, cx: &LayoutCx<'_>) -> Insets {
        match *self {
            Self::Fixed(insets) => insets,
            Self::Axes(h, v) => {
                let (h, v) = (h.resolve(cx), v.resolve(cx));
                Insets::new(v, h, v, h)
            }
        }
    }
}

impl Primitive for Padding {
    fn local_layout(&self) -> bool {
        true
    }

    fn same_layout(&self, new: &dyn Primitive) -> bool {
        crate::primitive::same(self, new)
    }

    fn name(&self) -> &'static str {
        "padding"
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        let i = self.resolved(cx);
        let inner = Proposal::new(
            p.width.map(|w| (w - i.horizontal()).max(0.0)),
            p.height.map(|h| (h - i.vertical()).max(0.0)),
        );
        let mut s = Size::ZERO;
        for c in cx.children() {
            let m = cx.measure(c, inner);
            s = Size::new(s.width.max(m.width), s.height.max(m.height));
        }
        Size::new(s.width + i.horizontal(), s.height + i.vertical())
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let inner = rect.inset(self.resolved(cx));
        for c in cx.children() {
            cx.place(c, inner);
        }
    }
}

/// Les bornes d'un axe d'un [`FlexFrame`] : `minWidth`, `idealWidth` et `maxWidth` de SwiftUI.
/// `f32::INFINITY` pour `max` : `.infinity`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Flex {
    pub min: Option<f32>,
    pub ideal: Option<f32>,
    pub max: Option<f32>,
}

impl Flex {
    pub const fn new() -> Self {
        Flex {
            min: None,
            ideal: None,
            max: None,
        }
    }

    pub fn min(mut self, v: impl crate::views::Length) -> Self {
        self.min = Some(v.points());
        self
    }

    pub fn ideal(mut self, v: impl crate::views::Length) -> Self {
        self.ideal = Some(v.points());
        self
    }

    pub fn max(mut self, v: impl crate::views::Length) -> Self {
        self.max = Some(v.points());
        self
    }

    fn is_set(&self) -> bool {
        self.min.is_some() || self.ideal.is_some() || self.max.is_some()
    }

    fn bounds(&self) -> (f32, f32) {
        (self.min.unwrap_or(0.0), self.max.unwrap_or(f32::INFINITY))
    }

    /// Ce qui est proposé à l'enfant : la proposition, bornée ; sans proposition, la taille idéale.
    fn propose(&self, p: Option<f32>) -> Option<f32> {
        if !self.is_set() {
            return p;
        }
        let (lo, hi) = self.bounds();
        match p {
            Some(v) => Some(v.max(lo).min(hi)),
            None => self.ideal.map(|i| i.max(lo).min(hi)),
        }
    }

    /// La taille de la vue, sachant la proposition et la taille de l'enfant. Avec un `max`, la vue
    /// prend toute la place proposée (jusqu'à ce `max`), comme `.frame(maxWidth: .infinity)`.
    fn resolve(&self, p: Option<f32>, child: f32) -> f32 {
        if !self.is_set() {
            return child;
        }
        let (lo, hi) = self.bounds();
        match p {
            Some(v) if self.max.is_some() => v.max(lo).min(hi),
            Some(_) => child.max(lo).min(hi),
            None => self.ideal.unwrap_or(child).max(lo).min(hi),
        }
    }
}

/// Une taille souple, comme `.frame(minWidth:idealWidth:maxWidth:minHeight:idealHeight:maxHeight:)` :
/// la vue reste entre un minimum et un maximum, et prend toute la place proposée quand elle a un
/// maximum. Le contenu est aligné dedans.
#[derive(Clone, Debug, PartialEq)]
pub struct FlexFrame {
    pub width: Flex,
    pub height: Flex,
    pub alignment: crate::views::Alignment2D,
}

impl Primitive for FlexFrame {
    fn local_layout(&self) -> bool {
        true
    }

    fn same_layout(&self, new: &dyn Primitive) -> bool {
        crate::primitive::same(self, new)
    }

    fn name(&self) -> &'static str {
        "frame"
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        let inner = Proposal::new(self.width.propose(p.width), self.height.propose(p.height));
        let mut s = Size::ZERO;
        for c in cx.children() {
            let m = cx.measure(c, inner);
            s = Size::new(s.width.max(m.width), s.height.max(m.height));
        }
        Size::new(
            self.width.resolve(p.width, s.width),
            self.height.resolve(p.height, s.height),
        )
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        for c in cx.children() {
            let s = cx.measure(c, Proposal::exact(rect.size));
            cx.place(c, self.alignment.place(rect, s));
        }
    }
}

/// Taille imposée (sur un axe ou les deux) ; le contenu est aligné dedans (centré par défaut).
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub width: Option<f32>,
    pub height: Option<f32>,
    pub alignment: crate::views::Alignment2D,
}

impl Primitive for Frame {
    fn local_layout(&self) -> bool {
        true
    }

    fn same_layout(&self, new: &dyn Primitive) -> bool {
        crate::primitive::same(self, new)
    }

    fn name(&self) -> &'static str {
        "frame"
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        let inner = Proposal::new(self.width.or(p.width), self.height.or(p.height));
        let mut s = Size::ZERO;
        for c in cx.children() {
            let m = cx.measure(c, inner);
            s = Size::new(s.width.max(m.width), s.height.max(m.height));
        }
        Size::new(self.width.unwrap_or(s.width), self.height.unwrap_or(s.height))
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        for c in cx.children() {
            let s = cx.measure(c, Proposal::exact(rect.size));
            cx.place(c, self.alignment.place(rect, s));
        }
    }
}

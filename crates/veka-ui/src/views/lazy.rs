//! Piles paresseuses (étape 11) : `LazyVStack` et `LazyHStack` ne construisent que les lignes proches de
//! la zone visible de la `ScrollView` qui les contient. Les autres n'ont ni nœud ni état.

use std::any::Any;
use std::collections::HashMap;
use std::rc::Rc;

use veka_foundation::{Rect, Size};

use crate::element::{Element, Key};
use crate::layout::{Alignment, Axis, DEFAULT_SPACING};
use crate::primitive::{LayoutCx, Primitive, Proposal};
use crate::tree::NodeId;

/// Longueur supposée d'une ligne quand aucune n'a encore été mesurée.
const FIRST_ESTIMATE: f32 = 44.0;

/// Des lignes construites à la demande : `ForEach(données, |d| ligne(d))`, comme `ForEach` de SwiftUI.
/// Dans une `LazyVStack`, seule la ligne `i` qui va se voir est construite.
#[derive(Clone)]
pub struct ForEach {
    pub(crate) count: usize,
    pub(crate) build: Rc<dyn Fn(usize) -> Element>,
}

impl std::fmt::Debug for ForEach {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ForEach({})", self.count)
    }
}

/// Une ligne par élément de `data`. L'identité d'une ligne est son `.id(…)`, sinon sa place.
pub fn ForEach<T: 'static>(
    data: impl IntoIterator<Item = T>,
    row: impl Fn(&T) -> Element + 'static,
) -> ForEach {
    let data: Rc<Vec<T>> = Rc::new(data.into_iter().collect());
    ForEach {
        count: data.len(),
        build: Rc::new(move |i| row(&data[i])),
    }
}

impl ForEach {
    /// `count` lignes, construites par `build(i)` (sert au C et au `.vk`).
    pub fn from_fn(count: usize, build: impl Fn(usize) -> Element + 'static) -> ForEach {
        ForEach {
            count,
            build: Rc::new(build),
        }
    }

    /// Les lignes de plusieurs morceaux, à la suite.
    pub fn chain(parts: Vec<ForEach>) -> ForEach {
        // Un morceau vide n'a pas de place : sans lui, chaque ligne trouve le sien.
        let parts: Vec<ForEach> = parts.into_iter().filter(|p| p.count > 0).collect();
        if parts.len() == 1 {
            return parts.into_iter().next().expect("un morceau");
        }
        let mut starts = Vec::with_capacity(parts.len());
        let mut count = 0;
        for p in &parts {
            starts.push(count);
            count += p.count;
        }
        ForEach {
            count,
            build: Rc::new(move |i| {
                let k = starts.partition_point(|&s| s <= i) - 1;
                (parts[k].build)(i - starts[k])
            }),
        }
    }
}

impl From<Element> for ForEach {
    fn from(e: Element) -> Self {
        ForEach::from_fn(1, move |_| e.clone())
    }
}

/// L'identité d'une ligne : son `.id(…)`, sinon sa place.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum RowId {
    Key(Key),
    Index(usize),
}

fn row_id(e: &Element, i: usize) -> RowId {
    e.key.clone().map_or(RowId::Index(i), RowId::Key)
}

/// Le primitive de `LazyVStack` et `LazyHStack`.
#[derive(Clone)]
pub struct LazyStack {
    pub axis: Axis,
    pub spacing: f32,
    pub alignment: Alignment,
    pub rows: ForEach,
}

impl std::fmt::Debug for LazyStack {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LazyStack")
            .field("axis", &self.axis)
            .field("rows", &self.rows)
            .finish()
    }
}

/// L'état d'une pile paresseuse : les longueurs mesurées et les lignes construites.
#[derive(Default)]
pub struct LazyState {
    /// La longueur de chaque ligne sur l'axe de la pile, si elle a été mesurée.
    lengths: Vec<Option<f32>>,
    measured_sum: f64,
    measured: usize,
    /// La plus grande largeur (en travers) mesurée.
    cross: f32,
    /// Les lignes construites, dans l'ordre : place, identité, nœud.
    built: Vec<(usize, RowId, NodeId)>,
    /// Les lignes de la dernière construction (pour savoir si les données ont changé).
    build: Option<Rc<dyn Fn(usize) -> Element>>,
}

impl LazyState {
    fn estimate(&self) -> f32 {
        if self.measured == 0 {
            FIRST_ESTIMATE
        } else {
            (self.measured_sum / self.measured as f64) as f32
        }
    }

    fn length(&self, i: usize) -> f32 {
        self.lengths[i].unwrap_or_else(|| self.estimate())
    }

    fn set_length(&mut self, i: usize, len: f32) -> bool {
        match self.lengths[i] {
            Some(old) if (old - len).abs() < 0.01 => false,
            Some(old) => {
                self.measured_sum += (len - old) as f64;
                self.lengths[i] = Some(len);
                true
            }
            None => {
                self.measured_sum += len as f64;
                self.measured += 1;
                self.lengths[i] = Some(len);
                true
            }
        }
    }

    /// Le début de la ligne `i`, depuis le début de la pile.
    fn start_of(&self, i: usize, spacing: f32) -> f32 {
        let est = self.estimate();
        let mut at = 0.0;
        for j in 0..i.min(self.lengths.len()) {
            at += self.lengths[j].unwrap_or(est) + spacing;
        }
        at
    }

    fn total(&self, spacing: f32) -> f32 {
        let n = self.lengths.len();
        if n == 0 {
            return 0.0;
        }
        self.start_of(n, spacing) - spacing
    }
}

fn main_of(axis: Axis, s: Size) -> f32 {
    if axis == Axis::Vertical { s.height } else { s.width }
}

fn cross_of(axis: Axis, s: Size) -> f32 {
    if axis == Axis::Vertical { s.width } else { s.height }
}

/// Début et longueur d'un rectangle sur l'axe.
fn span(axis: Axis, r: Rect) -> (f32, f32) {
    if axis == Axis::Vertical {
        (r.y(), r.height())
    } else {
        (r.x(), r.width())
    }
}

impl LazyStack {
    fn proposal(&self, cross: Option<f32>) -> Proposal {
        if self.axis == Axis::Vertical {
            Proposal::new(cross, None)
        } else {
            Proposal::new(None, cross)
        }
    }
}

impl Primitive for LazyStack {
    fn name(&self) -> &'static str {
        if self.axis == Axis::Vertical {
            "LazyVStack"
        } else {
            "LazyHStack"
        }
    }

    fn create_state(&self) -> Box<dyn Any> {
        Box::<LazyState>::default()
    }

    fn manages_children(&self) -> bool {
        true
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        let axis = self.axis;
        let spacing = self.spacing;
        let count = self.rows.count;
        cx.state_and_text(|st: &mut LazyState, _, _| {
            st.lengths.resize(count, None);
            let main = st.total(spacing);
            let cross = if axis == Axis::Vertical { p.width } else { p.height };
            let cross = cross.unwrap_or(st.cross);
            if axis == Axis::Vertical {
                Size::new(cross, main)
            } else {
                Size::new(main, cross)
            }
        })
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let axis = self.axis;
        let spacing = self.spacing;
        let count = self.rows.count;
        let (start, len) = span(axis, rect);
        // La zone à construire : la vue qui défile, plus une vue de chaque côté.
        let scroll = cx.scroll_ancestor().map(|s| (s.viewport(), s.offset()));
        let (lo, hi, view_start) = match scroll {
            Some((v, _)) => {
                let (vs, vl) = span(axis, v);
                (vs - vl - start, vs + 2.0 * vl - start, vs - start)
            }
            None => (0.0, len, 0.0),
        };
        let (changed, range, anchor) = {
            let build = self.rows.build.clone();
            cx.state_and_text(|st: &mut LazyState, _, _| {
                st.lengths.resize(count, None);
                let changed = !st.build.as_ref().is_some_and(|b| Rc::ptr_eq(b, &build));
                st.build = Some(build);
                // Les lignes dont une partie tombe dans `lo..hi`.
                let est = st.estimate();
                let mut at = 0.0;
                let mut first = count;
                let mut last = 0;
                let mut anchor = None;
                for i in 0..count {
                    let l = st.lengths[i].unwrap_or(est);
                    if at + l >= lo && first == count {
                        first = i;
                    }
                    // La première ligne visible : elle ne doit pas bouger à l'écran.
                    if anchor.is_none() && at + l > view_start {
                        anchor = Some((i, at));
                    }
                    if at > hi {
                        break;
                    }
                    last = i;
                    at += l + spacing;
                }
                (
                    changed,
                    first.min(count)..(last + 1).max(first).min(count),
                    anchor,
                )
            })
        };
        // Les lignes construites qu'on garde, par identité.
        let built = cx.state_and_text(|st: &mut LazyState, _, _| std::mem::take(&mut st.built));
        let mut by_index: HashMap<usize, (RowId, NodeId)> = HashMap::new();
        let mut by_id: HashMap<RowId, NodeId> = HashMap::new();
        for (i, id, n) in built {
            by_index.insert(i, (id.clone(), n));
            by_id.insert(id, n);
        }
        let mut rows = Vec::with_capacity(range.len());
        for i in range.clone() {
            // Les mêmes données : une ligne déjà là est gardée telle quelle.
            if !changed && let Some((id, n)) = by_index.get(&i).cloned() {
                by_id.remove(&id);
                rows.push((i, id, n));
                continue;
            }
            let element = (self.rows.build)(i);
            let id = row_id(&element, i);
            let node = match by_id.remove(&id) {
                Some(n) => cx.update_child(n, element),
                None => cx.insert_child(element),
            };
            rows.push((i, id, node));
        }
        // Les lignes trop loin : détruites, avec leur état.
        for (_, n) in by_id {
            cx.remove_child(n);
        }
        cx.set_children(rows.iter().map(|r| r.2).collect());
        // Mesure des lignes construites.
        let cross_len = cross_of(axis, rect.size);
        let proposal = self.proposal(Some(cross_len));
        let mut grew = false;
        let mut sizes = Vec::with_capacity(rows.len());
        for &(i, _, n) in &rows {
            let s = cx.measure(n, proposal);
            sizes.push(s);
            let (main, cross) = (main_of(axis, s), cross_of(axis, s));
            grew |= cx.state_and_text(|st: &mut LazyState, _, _| {
                st.cross = st.cross.max(cross);
                st.set_length(i, main)
            });
        }
        // Les lignes au-dessus de la première visible ont pu changer de taille : la vue qui défile suit,
        // pour que rien ne saute à l'écran.
        let mut delta = 0.0;
        if let Some((a, before)) = anchor {
            let after = cx.state_and_text(|st: &mut LazyState, _, _| st.start_of(a, spacing));
            delta = after - before;
            let at_top = scroll.is_none_or(|(_, o)| if axis == Axis::Vertical { o.y } else { o.x } <= 0.0);
            if delta.abs() > 0.01 && !at_top {
                let i = if axis == Axis::Vertical { 1 } else { 0 };
                if let Some(s) = cx.scroll_ancestor() {
                    s.shift(i, delta);
                }
            } else {
                delta = 0.0;
            }
        }
        if grew {
            cx.request_relayout();
        }
        // Placement.
        let origin = start - delta;
        let mut at = rows.first().map_or(0.0, |r| {
            cx.state_and_text(|st: &mut LazyState, _, _| st.start_of(r.0, spacing))
        });
        for (k, &(i, _, n)) in rows.iter().enumerate() {
            let s = sizes[k];
            let l = cx.state_and_text(|st: &mut LazyState, _, _| st.length(i));
            let r = if axis == Axis::Vertical {
                let x = self.alignment.offset(rect.x(), rect.width(), s.width);
                Rect::new(x, origin + at, s.width, l)
            } else {
                let y = self.alignment.offset(rect.y(), rect.height(), s.height);
                Rect::new(origin + at, y, l, s.height)
            };
            cx.place(n, r);
            at += l + spacing;
        }
        cx.state_and_text(|st: &mut LazyState, _, _| st.built = rows);
    }

    fn find_key(&self, state: &dyn Any, rect: Rect, key: &Key) -> Option<Rect> {
        let st = state.downcast_ref::<LazyState>()?;
        let i = (0..self.rows.count).find(|&i| {
            let e = (self.rows.build)(i);
            match &e.key {
                Some(k) => k == key,
                None => *key == Key::Int(i as i64),
            }
        })?;
        let est = st.estimate();
        let at = (0..i)
            .map(|j| st.lengths.get(j).copied().flatten().unwrap_or(est) + self.spacing)
            .sum::<f32>();
        let l = st.lengths.get(i).copied().flatten().unwrap_or(est);
        Some(if self.axis == Axis::Vertical {
            Rect::new(rect.x(), rect.y() + at, rect.width(), l)
        } else {
            Rect::new(rect.x() + at, rect.y(), l, rect.height())
        })
    }
}

/// Une pile paresseuse : `LazyVStack![ForEach(0..100_000, |i| ligne(*i))]` dans une `ScrollView`.
pub fn lazy_stack(axis: Axis, spacing: Option<f32>, alignment: Alignment, parts: Vec<ForEach>) -> Element {
    Element::new(
        LazyStack {
            axis,
            spacing: spacing.unwrap_or(DEFAULT_SPACING),
            alignment,
            rows: ForEach::chain(parts),
        },
        Vec::new(),
    )
}

/// Ce qu'on peut mettre dans une `LazyVStack` : une vue (une ligne) ou un [`ForEach`] (des lignes).
pub trait IntoRows {
    fn into_rows(self) -> ForEach;
}

impl IntoRows for ForEach {
    fn into_rows(self) -> ForEach {
        self
    }
}

impl<V: crate::element::View> IntoRows for V {
    fn into_rows(self) -> ForEach {
        ForEach::from(self.into_element())
    }
}

/// Un [`ForEach`] rangé dans un `Element`, pour passer par une liste d'enfants (le schéma, le `.vk`, le C) :
/// une pile paresseuse le reconnaît et ne construit ses lignes qu'à la demande. Ailleurs, il ne dessine rien.
#[derive(Clone, Debug)]
pub struct LazyRows(pub ForEach);

impl Primitive for LazyRows {
    fn name(&self) -> &'static str {
        "ForEach"
    }
}

impl ForEach {
    /// Le range dans un `Element` (voir [`LazyRows`]).
    pub fn into_element(self) -> Element {
        Element::new(LazyRows(self), Vec::new())
    }

    /// Un enfant d'une liste : ses lignes s'il porte un [`LazyRows`], sinon lui seul.
    pub fn from_child(e: Element) -> ForEach {
        match e.primitive::<LazyRows>() {
            Some(r) => r.0.clone().flatten(),
            None => ForEach::from(e),
        }
    }

    /// Des `ForEach` dans un `ForEach` (`ForEach(noms) { n in ForEach(…) }`) : les lignes de chacun, à la
    /// suite. Les lignes du dehors sont construites tout de suite (il y en a peu), celles du dedans
    /// restent paresseuses.
    pub fn flatten(self) -> ForEach {
        const MAX_OUTER: usize = 4096;
        if self.count == 0 || self.count > MAX_OUTER || (self.build)(0).primitive::<LazyRows>().is_none() {
            return self;
        }
        ForEach::chain(
            (0..self.count)
                .map(|i| ForEach::from_child((self.build)(i)))
                .collect(),
        )
    }
}

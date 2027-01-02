//! Anima dans l'arbre : animations de layout, de valeurs et transitions d'entrée / de sortie.
//!
//! Après chaque layout, [`after_layout`] compare l'arbre à ce qu'il affichait : sous une animation
//! (`with_animation` ou `.animation(spec, valeur)`), les rectangles et les valeurs animables qui ont
//! changé partent de ce qui est affiché vers leur nouvelle cible, les nœuds insérés entrent et les
//! nœuds retirés sortent avec leur transition. [`tick`] fait avancer le tout à chaque image.

use std::any::Any;
use std::rc::Rc;

use veka_anima::{AnimatableData, Animation, Animator, Transition, TransitionEffect, TransitionFrame};
use veka_foundation::{Rect, Transform2D};
use veka_graphics::{DrawCommand, DrawList};

use crate::tree::{NodeId, Tree};
use crate::views::MaterialGroup;
use crate::views::material_motion::MaterialMark;
use crate::views::zoom::Zoom;
use std::collections::HashMap;

use crate::views::{
    AnimationPrim, MatchedGeometryPrim, OffsetPrim, RotationPrim, ScaleEffectPrim, TransitionPrim,
};

/// Ce qui s'anime sur un nœud.
#[derive(Default)]
pub(crate) struct NodeAnims {
    rect: Option<Animator>,
    values: Option<Animator>,
    /// Signature des valeurs animées (voir `AnimatableData`).
    values_sig: u64,
    transition: Option<TransitionAnim>,
    /// `matched_geometry_effect` : le rectangle d'où la vue part, ramené vers le sien.
    geometry: Option<Animator>,
    geometry_rect: Option<Rect>,
}

struct TransitionAnim {
    animator: Animator,
    effects: Vec<TransitionEffect>,
    removal: bool,
    /// 1 = vue normale, 0 = absente.
    progress: f32,
    /// The control it comes from ([`TransitionEffect::Zoom`]).
    zoom: Option<Zoom>,
}

/// The key of a zoom among `effects`.
fn zoom_key(effects: &[TransitionEffect]) -> Option<u64> {
    effects.iter().find_map(|e| match e {
        TransitionEffect::Zoom(k) => Some(*k),
        _ => None,
    })
}

impl NodeAnims {
    fn is_empty(&self) -> bool {
        self.rect.is_none() && self.values.is_none() && self.transition.is_none() && self.geometry.is_none()
    }

    /// While it enters or leaves: how present the view is (0 absent, 1 in place; a spring may go beyond)
    /// and whether it leaves.
    pub(crate) fn presence(&self) -> Option<(f32, bool)> {
        self.transition.as_ref().map(|t| (t.progress, t.removal))
    }

    /// On its way out of a control or back into it, and how far.
    pub(crate) fn zoom(&self) -> Option<(&Zoom, f32)> {
        let t = self.transition.as_ref()?;
        Some((t.zoom.as_ref()?, t.progress))
    }

    /// Entre, sort ou vient d'ailleurs : dessiné au-dessus des frères.
    pub(crate) fn in_transition(&self) -> bool {
        self.transition.is_some() || self.geometry.is_some()
    }

    /// La transformation qui amène `rect` (la place de la vue) sur le rectangle animé de
    /// `matched_geometry_effect`.
    pub(crate) fn geometry_transform(&self, rect: Rect) -> Option<Transform2D> {
        let g = self.geometry_rect?;
        let sx = if rect.width() > 0.0 {
            g.width() / rect.width()
        } else {
            1.0
        };
        let sy = if rect.height() > 0.0 {
            g.height() / rect.height()
        } else {
            1.0
        };
        Some(
            Transform2D::translation(-rect.x(), -rect.y())
                .then(&Transform2D::scale(sx, sy))
                .then(&Transform2D::translation(g.x(), g.y())),
        )
    }

    /// L'état de la transition en cours, pour une vue affichée dans `rect`.
    pub(crate) fn transition_frame(&self, rect: Rect) -> Option<TransitionFrame> {
        let t = self.transition.as_ref()?;
        Some(TransitionFrame::evaluate(
            &t.effects,
            t.progress,
            (rect.width(), rect.height()),
        ))
    }
}

fn rect_data(r: Rect) -> Vec<f32> {
    vec![r.x(), r.y(), r.width(), r.height()]
}

fn rect_from(v: &[f32]) -> Rect {
    Rect::new(v[0], v[1], v[2].max(0.0), v[3].max(0.0))
}

fn downcast<P: 'static>(p: &Rc<dyn crate::Primitive>) -> Option<&P> {
    (p.as_ref() as &dyn Any).downcast_ref::<P>()
}

/// La vitesse d'une animation en cours, si la nouvelle est un ressort (il la garde).
fn carried_velocity(running: Option<&Animator>, spec: &Animation, now: f64) -> Option<Vec<f32>> {
    if !spec.is_spring() {
        return None;
    }
    running.map(|a| a.sample(now).velocity)
}

/// Après un layout : lance les animations de ce qui a changé. `spec` : la transaction de l'image
/// (`with_animation`), s'il y en a une.
pub(crate) fn after_layout(tree: &mut Tree, root: NodeId, spec: Option<Animation>, now: f64) {
    let mut cx = Walk {
        now,
        gone: Vec::new(),
        sources: HashMap::new(),
        deferred: Vec::new(),
        twins: Vec::new(),
    };
    collect_sources(tree, root, &mut cx.sources);
    if !tree.anims.is_empty() {
        collect_twins(tree, root, now, &mut cx.twins);
    }
    walk(tree, root, spec, false, &mut cx);
    // Les vues liées qui ne sont pas réapparues sortent normalement.
    for (id, spec) in std::mem::take(&mut cx.deferred) {
        if !cx.sources.values().any(|s| s.1 == id && s.2) {
            start_removal(tree, id, spec, now, &mut cx.gone);
        }
    }
    cx.gone.sort();
    cx.gone.dedup();
    for id in cx.gone {
        tree.detach(id);
    }
    tree.update_reach(root);
}

struct Walk {
    now: f64,
    gone: Vec<NodeId>,
    /// `matched_geometry_effect` : clé → (rectangle affiché, racine du sous-arbre qui sort, utilisée).
    sources: HashMap<u64, (Rect, NodeId, bool)>,
    /// Les sorties des sources, décidées après le parcours.
    deferred: Vec<(NodeId, Option<Animation>)>,
    /// Material shapes already on their way out, which a view with the same `.material_id` takes up again.
    twins: Vec<Twin>,
}

/// What a view goes on from, taking up the one leaving its place: how far that one got and how fast, and
/// how far it is drawn from the new one's place.
#[derive(Clone, Copy)]
struct TakenUp {
    progress: f32,
    speed: f32,
    offset: (f32, f32),
}

/// A `.material_id` in a subtree whose removal is running.
struct Twin {
    id: u64,
    /// Its `material_group`: an id means nothing outside it.
    group: Option<NodeId>,
    /// Where it is drawn: a view still on its way there is drawn off its layout.
    rect: Rect,
    root: NodeId,
    progress: f32,
    speed: f32,
}

/// The `.material_id` of `id`, if it is that mark.
fn material_id_of(tree: &Tree, id: NodeId) -> Option<u64> {
    match downcast::<MaterialMark>(&tree.nodes[id].prim) {
        Some(MaterialMark::Id(k)) => Some(*k),
        _ => None,
    }
}

fn material_group_of(tree: &Tree, id: NodeId) -> Option<NodeId> {
    std::iter::successors(Some(id), |&n| tree.nodes[n].parent)
        .find(|&n| downcast::<MaterialGroup>(&tree.nodes[n].prim).is_some())
}

/// The material ids of the views leaving since an earlier frame.
fn collect_twins(tree: &Tree, id: NodeId, now: f64, out: &mut Vec<Twin>) {
    fn inside(tree: &Tree, id: NodeId, root: NodeId, at_now: (f32, f32), out: &mut Vec<Twin>) {
        if let Some(k) = material_id_of(tree, id) {
            let (rect, drawn) = (
                tree.nodes[id].rect,
                tree.anims.get(&root).and_then(|a| a.geometry_rect),
            );
            let (dx, dy) = drawn.map_or((0.0, 0.0), |g| {
                let at = tree.nodes[root].rect;
                (g.x() - at.x(), g.y() - at.y())
            });
            out.push(Twin {
                id: k,
                group: material_group_of(tree, id),
                rect: Rect::new(rect.x() + dx, rect.y() + dy, rect.width(), rect.height()),
                root,
                progress: at_now.0,
                speed: at_now.1,
            });
        }
        for &c in &tree.nodes[id].children {
            inside(tree, c, root, at_now, out);
        }
    }
    for &c in &tree.nodes[id].children {
        let node = &tree.nodes[c];
        if node.leaving {
            let removal = tree.anims.get(&c).and_then(|a| a.transition.as_ref());
            if let Some(t) = removal.filter(|t| t.removal) {
                let s = t.animator.sample(now);
                inside(tree, c, c, (s.value[0], s.velocity[0]), out);
            }
        } else if node.last_layout.is_some() {
            collect_twins(tree, c, now, out);
        }
    }
}

/// A view inserted in the subtree `id` while shapes of the same `.material_id` are still leaving its group
/// (a toggle clicked again). They are removed, and the new one goes on from the most present of them.
fn take_up(tree: &Tree, id: NodeId, cx: &mut Walk) -> Option<TakenUp> {
    if cx.twins.is_empty() {
        return None;
    }
    if let Some(k) = material_id_of(tree, id) {
        let group = material_group_of(tree, id);
        let same = |t: &Twin| t.id == k && t.group == group;
        let most = cx
            .twins
            .iter()
            .filter(|t| same(t))
            .max_by(|a, b| a.progress.total_cmp(&b.progress));
        if let Some(twin) = most {
            let place = tree.nodes[id].layout_rect;
            let taken = TakenUp {
                progress: twin.progress.clamp(0.0, 1.0),
                speed: twin.speed,
                offset: (twin.rect.x() - place.x(), twin.rect.y() - place.y()),
            };
            cx.gone
                .extend(cx.twins.iter().filter(|t| same(t)).map(|t| t.root));
            cx.twins.retain(|t| !same(t));
            return Some(taken);
        }
    }
    tree.nodes[id].children.iter().find_map(|&c| take_up(tree, c, cx))
}

/// A panel opened again while the one before still goes back into the control `key`: that one is removed, and
/// the new one goes on from it.
fn take_up_zoom(tree: &Tree, key: u64, cx: &mut Walk) -> Option<TakenUp> {
    let (id, t) = tree.anims.iter().find_map(|(&id, a)| {
        let t = a.transition.as_ref()?;
        (t.removal && zoom_key(&t.effects) == Some(key)).then_some((id, t))
    })?;
    let s = t.animator.sample(cx.now);
    cx.gone.push(id);
    Some(TakenUp {
        progress: s.value[0].clamp(0.0, 1.0),
        speed: s.velocity[0],
        offset: (0.0, 0.0),
    })
}

fn matched_key(tree: &Tree, id: NodeId) -> Option<u64> {
    downcast::<MatchedGeometryPrim>(&tree.nodes[id].prim).map(|m| m.key)
}

/// Les vues à géométrie liée qui viennent de sortir de l'arbre (sortie pas encore lancée).
fn collect_sources(tree: &Tree, id: NodeId, out: &mut HashMap<u64, (Rect, NodeId, bool)>) {
    fn inside(tree: &Tree, id: NodeId, root: NodeId, out: &mut HashMap<u64, (Rect, NodeId, bool)>) {
        if let Some(k) = matched_key(tree, id) {
            out.insert(k, (tree.nodes[id].rect, root, false));
        }
        for &c in &tree.nodes[id].children {
            inside(tree, c, root, out);
        }
    }
    for &c in &tree.nodes[id].children {
        let node = &tree.nodes[c];
        if node.leaving {
            let started = tree
                .anims
                .get(&c)
                .and_then(|a| a.transition.as_ref())
                .is_some_and(|t| t.removal);
            if !started {
                inside(tree, c, c, out);
            }
        } else if node.last_layout.is_some() && node.stale {
            collect_sources(tree, c, out);
        }
    }
}

fn walk(tree: &mut Tree, id: NodeId, mut spec: Option<Animation>, fresh: bool, cx: &mut Walk) {
    // Nothing came, left, moved or changed there.
    if !std::mem::replace(&mut tree.nodes[id].stale, false) && !fresh {
        return;
    }
    let now = cx.now;
    // `.animation(spec, valeur)` : si la valeur a changé, ce sous-arbre prend sa spec.
    {
        let node = &tree.nodes[id];
        if let Some(a) = downcast::<AnimationPrim>(&node.prim)
            && let Some(prev) = node.prev.as_ref().and_then(downcast::<AnimationPrim>)
            && prev.value != a.value
        {
            spec = a.spec.map(|mut anim| {
                if let Some(duration) = a.duration {
                    anim.duration = duration.resolve(node.env.palette().theme);
                }
                anim
            });
        }
    }

    let inserted = tree.nodes[id].last_layout.is_none();
    if fresh || inserted {
        let target = {
            let node = &mut tree.nodes[id];
            node.last_layout = Some(node.layout_rect);
            node.rect = node.layout_rect;
            node.prev = None;
            node.shown = None;
            node.layout_rect
        };
        tree.mark_reach(id);
        let reduce = tree.nodes[id].env.reduces_motion();
        let mut matched = false;
        if let Some(s) = spec.filter(|_| !reduce)
            && let Some(k) = matched_key(tree, id)
            && let Some(src) = cx.sources.get_mut(&k)
            && !src.2
        {
            // La vue part de la place de celle qui vient de disparaître ; celle-ci est retirée.
            src.2 = true;
            matched = true;
            let a = tree.anims.entry(id).or_default();
            a.geometry = Some(Animator::new(s, now, rect_data(src.0), rect_data(target), None));
            a.geometry_rect = Some(src.0);
            cx.gone.push(src.1);
        }
        // Seule la racine d'un sous-arbre inséré joue la transition d'entrée.
        if !fresh
            && !matched
            && tree.nodes[id].parent.is_some()
            && let Some(s) = spec
        {
            let insertion = transition_of(&tree.nodes[id].prim).insertion;
            // `.identity`: at once in its place, without the way of its parent either.
            let at_once = insertion.is_empty();
            let effects = reduced(insertion, reduce);
            let mut taken = None;
            if !effects.is_empty() {
                let zoom = zoom_key(&effects);
                taken = match zoom {
                    Some(k) => take_up_zoom(tree, k, cx),
                    None => take_up(tree, id, cx),
                };
                let from = taken.map_or(0.0, |t| t.progress);
                let speed = taken.filter(|_| s.is_spring()).map(|t| vec![t.speed]);
                tree.anims.entry(id).or_default().transition = Some(TransitionAnim {
                    animator: Animator::new(s, now, vec![from], vec![1.0], speed),
                    effects,
                    removal: false,
                    progress: from,
                    zoom: zoom.map(|k| Zoom::find(tree, id, k)),
                });
            }
            // Le parent se déplace encore (une liste qui se recentre…) : la vue insérée part avec
            // lui, au lieu d'apparaître d'emblée à sa place finale, par-dessus ses voisins.
            let parent = &tree.nodes[tree.nodes[id].parent.expect("checked")];
            // Taken up again, it goes on from where it left instead.
            let (dx, dy) = taken.map_or_else(
                || {
                    (
                        parent.rect.x() - parent.layout_rect.x(),
                        parent.rect.y() - parent.layout_rect.y(),
                    )
                },
                |t| t.offset,
            );
            if !reduce && !at_once && (dx != 0.0 || dy != 0.0) {
                let from = Rect::new(target.x() + dx, target.y() + dy, target.width(), target.height());
                let a = tree.anims.entry(id).or_default();
                a.geometry = Some(Animator::new(s, now, rect_data(from), rect_data(target), None));
                a.geometry_rect = Some(from);
            }
        }
        let mut i = 0;
        while let Some(&c) = tree.nodes[id].children.get(i) {
            i += 1;
            // Removed before it was ever shown: nothing to fade out.
            if tree.nodes[c].leaving {
                cx.gone.push(c);
                continue;
            }
            walk(tree, c, spec, true, cx);
        }
        return;
    }

    // « Réduire les animations » : rien ne se déplace ni ne change de taille ; couleurs et opacité
    // s'animent toujours.
    let reduce = tree.nodes[id].env.reduces_motion();
    let moves = {
        let p = &tree.nodes[id].prim;
        downcast::<OffsetPrim>(p).is_some()
            || downcast::<ScaleEffectPrim>(p).is_some()
            || downcast::<RotationPrim>(p).is_some()
    };
    animate_values(tree, id, spec.filter(|_| !(reduce && moves)), now);
    animate_rect(tree, id, spec.filter(|_| !reduce), now);

    // Par indice, sans copier la liste : le parcours ne change pas les enfants (les sorties sont
    // détachées après).
    let mut i = 0;
    while let Some(&c) = tree.nodes[id].children.get(i) {
        i += 1;
        if tree.nodes[c].leaving {
            let started = tree
                .anims
                .get(&c)
                .and_then(|a| a.transition.as_ref())
                .is_some_and(|t| t.removal);
            if !started {
                if cx.sources.values().any(|s| s.1 == c) {
                    cx.deferred.push((c, spec));
                } else {
                    start_removal(tree, c, spec, now, &mut cx.gone);
                }
            }
            continue;
        }
        walk(tree, c, spec, false, cx);
    }
}

/// A leaving shape of a `material_group` whose place another view of its row now has. With reduced motion,
/// that view is there at once: the shape would fade over it.
fn place_taken(tree: &Tree, id: NodeId) -> bool {
    fn marked(tree: &Tree, id: NodeId) -> bool {
        let node = &tree.nodes[id];
        material_id_of(tree, id).is_some() || matches!(node.children[..], [only] if marked(tree, only))
    }
    let node = &tree.nodes[id];
    let Some(parent) = node.parent.filter(|_| marked(tree, id)) else {
        return false;
    };
    tree.nodes[parent].children.iter().any(|&c| {
        let other = &tree.nodes[c];
        c != id && !other.leaving && other.layout_rect.intersection(&node.rect).is_some()
    })
}

fn start_removal(tree: &mut Tree, id: NodeId, spec: Option<Animation>, now: f64, gone: &mut Vec<NodeId>) {
    let reduce = tree.nodes[id].env.reduces_motion();
    let effects = reduced(transition_of(&tree.nodes[id].prim).removal, reduce);
    let Some(s) = spec.filter(|_| !effects.is_empty() && !(reduce && place_taken(tree, id))) else {
        gone.push(id);
        return;
    };
    let zoom = zoom_key(&effects).map(|k| Zoom::find(tree, id, k));
    tree.mark_reach(id);
    let a = tree.anims.entry(id).or_default();
    // Une vue qui sort pendant son entrée repart d'où elle en est, et à sa vitesse.
    let from = a.transition.as_ref().map_or(1.0, |t| t.progress);
    let speed = carried_velocity(a.transition.as_ref().map(|t| &t.animator), &s, now);
    a.transition = Some(TransitionAnim {
        animator: Animator::new(s, now, vec![from], vec![0.0], speed),
        effects,
        removal: true,
        progress: from,
        zoom,
    });
}

/// Sous « Réduire les animations », une transition ne garde que son fondu.
fn reduced(effects: Vec<TransitionEffect>, reduce: bool) -> Vec<TransitionEffect> {
    if !reduce {
        return effects;
    }
    effects
        .into_iter()
        .map(|e| match e {
            TransitionEffect::Zoom(_) => TransitionEffect::Opacity,
            e => e,
        })
        .filter(|e| matches!(e, TransitionEffect::Opacity | TransitionEffect::Blur(_)))
        .collect()
}

fn transition_of(prim: &Rc<dyn crate::Primitive>) -> Transition {
    downcast::<TransitionPrim>(prim)
        .map(|t| t.transition.clone())
        .unwrap_or_default()
}

fn animate_values(tree: &mut Tree, id: NodeId, spec: Option<Animation>, now: f64) {
    let Some(prev) = tree.nodes[id].prev.take() else {
        return;
    };
    // Sans animation demandée ni en cours, la valeur affichée est la cible : rien à comparer (une vue
    // `.vk` réévaluée à chaque image passe ici pour chaque nœud).
    if spec.is_none() && tree.anims.get(&id).is_none_or(|a| a.values.is_none()) {
        if tree.nodes[id].shown.take().is_some() {
            tree.touch_env(id);
        }
        return;
    }
    let node = &tree.nodes[id];
    let env = node.env.clone();
    let target = node.prim.clone();
    let to = target.animatable(&env);
    let running = tree
        .anims
        .get(&id)
        .and_then(|a| a.values.as_ref().map(|v| (v.clone(), a.values_sig)));
    // Même cible qu'en ce moment : l'animation continue.
    if let (Some((r, sig)), Some(t)) = (&running, &to)
        && r.to == t.values
        && *sig == t.signature
    {
        return;
    }
    let from = match &running {
        Some((r, sig)) => Some(AnimatableData::with_values(r.sample(now).value, *sig)),
        None => prev.animatable(&env),
    };
    match (spec, from, to) {
        (Some(s), Some(f), Some(t)) if f.compatible(&t) && f != t => {
            let velocity = carried_velocity(running.as_ref().map(|(r, _)| r), &s, now);
            let shown = target.with_animatable(&env, &f);
            let a = tree.anims.entry(id).or_default();
            a.values = Some(Animator::new(s, now, f.values, t.values, velocity));
            a.values_sig = t.signature;
            tree.nodes[id].shown = shown;
            tree.touch_env(id);
        }
        _ => {
            if let Some(a) = tree.anims.get_mut(&id) {
                a.values = None;
            }
            if tree.nodes[id].shown.take().is_some() {
                tree.touch_env(id);
            }
        }
    }
}

fn animate_rect(tree: &mut Tree, id: NodeId, spec: Option<Animation>, now: f64) {
    let node = &mut tree.nodes[id];
    let target = node.layout_rect;
    let last = node.last_layout.unwrap_or(target);
    node.last_layout = Some(target);
    if tree.nodes[id].rect != target {
        tree.mark_reach(id);
    }
    let running = tree.anims.get(&id).and_then(|a| a.rect.as_ref());
    if target == last {
        if running.is_none() {
            tree.nodes[id].rect = target;
        }
        return;
    }
    match spec {
        Some(s) => {
            let from = rect_data(tree.nodes[id].rect);
            if from == rect_data(target) {
                if let Some(a) = tree.anims.get_mut(&id) {
                    a.rect = None;
                }
                return;
            }
            let velocity = carried_velocity(running, &s, now);
            tree.anims.entry(id).or_default().rect =
                Some(Animator::new(s, now, from, rect_data(target), velocity));
        }
        None => {
            if let Some(a) = tree.anims.get_mut(&id) {
                a.rect = None;
            }
            tree.nodes[id].rect = target;
        }
    }
}

/// Ce que l'image doit refaire après [`tick`].
#[derive(Default)]
pub(crate) struct Ticked {
    pub paint: bool,
    /// Une valeur animée change l'environnement (couleur du texte…) : refaire le layout.
    pub layout: bool,
}

/// Fait avancer les animations jusqu'à `now`.
pub(crate) fn tick(tree: &mut Tree, now: f64) -> Ticked {
    let mut out = Ticked::default();
    if tree.anims.is_empty() {
        return out;
    }
    out.paint = true;
    let ids: Vec<NodeId> = tree.anims.keys().copied().collect();
    let mut gone = Vec::new();
    let mut recolored = Vec::new();
    for id in ids {
        if !tree.nodes.contains_key(id) {
            tree.anims.remove(&id);
            continue;
        }
        tree.mark_reach(id);
        let a = tree.anims.get_mut(&id).expect("present");
        if let Some(r) = &a.rect {
            let s = r.sample(now);
            let node = &mut tree.nodes[id];
            if s.done {
                node.rect = node.layout_rect;
                a.rect = None;
            } else {
                node.rect = rect_from(&s.value);
            }
        }
        if let Some(v) = &a.values {
            let s = v.sample(now);
            let node = &mut tree.nodes[id];
            if s.done {
                node.shown = None;
                a.values = None;
            } else {
                let data = AnimatableData::with_values(s.value, a.values_sig);
                node.shown = node.prim.with_animatable(&node.env, &data);
            }
            let mut env = crate::env::EnvironmentEdit::new(&node.env);
            if node.prim.update_env(&mut env) {
                out.layout = true;
                recolored.push(id);
            }
        }
        if let Some(g) = &a.geometry {
            let s = g.sample(now);
            if s.done {
                a.geometry = None;
                a.geometry_rect = None;
            } else {
                a.geometry_rect = Some(rect_from(&s.value));
            }
        }
        if let Some(t) = &mut a.transition {
            let s = t.animator.sample(now);
            t.progress = s.value[0];
            if s.done {
                if t.removal {
                    gone.push(id);
                }
                a.transition = None;
            }
        }
        if a.is_empty() {
            tree.anims.remove(&id);
        }
    }
    for id in recolored {
        tree.touch_env(id);
    }
    for id in gone {
        tree.detach(id);
        out.layout = true;
    }
    out
}

/// Opacité, décalage et échelle d'une transition autour de `rect`. Renvoie le nombre de commandes à
/// refermer avec [`pop`].
pub(crate) fn push_frame(list: &mut DrawList, f: &TransitionFrame, rect: Rect) -> u8 {
    let mut pops = 0;
    if f.opacity < 1.0 {
        list.push(DrawCommand::PushLayer { opacity: f.opacity });
        pops |= 1;
    }
    if f.scale != 1.0 || f.offset != (0.0, 0.0) {
        let c = rect.center();
        let t = Transform2D::translation(-c.x, -c.y)
            .then(&Transform2D::scale(f.scale, f.scale))
            .then(&Transform2D::translation(c.x + f.offset.0, c.y + f.offset.1));
        list.push(DrawCommand::PushTransform(t));
        pops |= 2;
    }
    pops
}

pub(crate) fn pop(list: &mut DrawList, pops: u8) {
    if pops & 2 != 0 {
        list.push(DrawCommand::PopTransform);
    }
    if pops & 1 != 0 {
        list.push(DrawCommand::PopLayer);
    }
}

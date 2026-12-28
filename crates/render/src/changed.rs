//! Which frames of a composition an edit changes.
//!
//! The RAM preview and the project's preview file keep every other frame, so after an edit only
//! the changed part renders again. The answer may name too many frames (they render once more
//! for nothing) but never too few (the preview would show a picture that is no longer true):
//! whatever this module can't follow counts as [`Changed::Everything`].

use std::collections::HashMap;
use std::ops::RangeInclusive;

use effectcraft_effects::{READS_COMP_SCENE, is_time_dependent};
use effectcraft_project::{Comp, GroupKind, ItemId, ItemKind, Layer, LayerId, LayerSource, Node, Project, PropGroup, Property};
use effectcraft_time::Tick;

/// Motion blur samples up to two frames around a frame (shutter angle and phase up to 720°).
const PAD: i64 = 2;
/// Compositions nested deeper than this count as changed.
const MAX_DEPTH: usize = 16;

/// The frames of a composition that differ between two versions of a project.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Changed {
    Nothing,
    /// Frame numbers, in no particular order; ranges may overlap or reach past the comp.
    Frames(Vec<RangeInclusive<i64>>),
    Everything,
}

impl Changed {
    pub fn contains(&self, frame: i64) -> bool {
        match self {
            Changed::Nothing => false,
            Changed::Frames(r) => r.iter().any(|r| r.contains(&frame)),
            Changed::Everything => true,
        }
    }
}

/// A span of comp time, both ends included.
type Span = (Tick, Tick);
const ALWAYS: Span = (Tick(i64::MIN), Tick(i64::MAX));

fn hull(a: Option<Span>, b: Span) -> Span {
    a.map_or(b, |a| (a.0.min(b.0), a.1.max(b.1)))
}

/// The frames of `comp` that differ between `old` and `new`.
pub fn changed_frames(old: &Project, new: &Project, comp: ItemId) -> Changed {
    changed(old, new, comp, 0)
}

fn changed(old: &Project, new: &Project, comp: ItemId, depth: usize) -> Changed {
    if depth > MAX_DEPTH || old.settings != new.settings {
        return Changed::Everything;
    }
    let (Some(a), Some(b)) = (comp_arc(old, comp), comp_arc(new, comp)) else { return Changed::Everything };
    if !a.same_but_layers(b) || [a, b].iter().any(|c| c.layers.iter().any(unpredictable)) {
        return Changed::Everything;
    }
    let before: HashMap<LayerId, (usize, &Layer)> = a.layers.iter().enumerate().map(|(i, l)| (l.id, (i, l))).collect();
    let after: HashMap<LayerId, (usize, &Layer)> = b.layers.iter().enumerate().map(|(i, l)| (l.id, (i, l))).collect();
    if before.len() != a.layers.len() || after.len() != b.layers.len() {
        return Changed::Everything;
    }
    // One layer's Solo switch hides the others.
    let solo = |c: &Comp| c.layers.iter().filter(|l| l.switches.solo).map(|l| l.id).collect::<Vec<_>>();
    if solo(a) != solo(b) {
        return Changed::Everything;
    }

    // When each layer's own content changed. Not limited to its in and out points yet: a parent
    // moves its children outside them too.
    let mut when: HashMap<LayerId, Span> = HashMap::new();
    for l in &b.layers {
        let span = match before.get(&l.id) {
            None => Some(ALWAYS),
            Some((_, was)) => match layer_change(was, l) {
                Some(s) => Some(s),
                None => source_changed(old, new, l, depth).then_some(ALWAYS),
            },
        };
        if let Some(s) = span {
            when.insert(l.id, s);
        }
    }
    for l in a.layers.iter().filter(|l| !after.contains_key(&l.id)) {
        when.insert(l.id, ALWAYS);
    }
    // Stacking order: the layers that stand elsewhere among those in both versions.
    let order = |c: &Comp, other: &HashMap<LayerId, (usize, &Layer)>| c.layers.iter().map(|l| l.id).filter(|i| other.contains_key(i)).collect::<Vec<_>>();
    for (x, y) in order(a, &after).into_iter().zip(order(b, &before)) {
        if x != y {
            when.insert(x, ALWAYS);
            when.insert(y, ALWAYS);
        }
    }
    if when.is_empty() {
        return Changed::Nothing;
    }

    // Simulations that look at the scene replay it from the start.
    let scene = |l: &Layer| (l.is_camera() || l.is_light()) && when.contains_key(&l.id);
    if a.layers.iter().chain(&b.layers).any(scene) && a.layers.iter().chain(&b.layers).any(reads_scene) {
        return Changed::Everything;
    }

    // Layers that use a changed layer change with it: children for as long as the parent
    // differs, layers that take its pixels (track matte, effect inputs) whenever they show.
    for _ in 0..=a.layers.len() + b.layers.len() {
        let mut grew = false;
        for l in a.layers.iter().chain(&b.layers) {
            let mut span = when.get(&l.id).copied();
            if let Some(s) = l.parent.and_then(|p| when.get(&p)) {
                span = Some(if time_dependent(l) { ALWAYS } else { hull(span, *s) });
            }
            if l.track_matte.is_some_and(|m| when.contains_key(&m.layer)) || uses_layer(&l.props, &|id| when.contains_key(&id)) {
                span = Some(ALWAYS);
            }
            if let Some(s) = span
                && when.get(&l.id) != Some(&s)
            {
                when.insert(l.id, s);
                grew = true;
            }
        }
        if !grew {
            break;
        }
    }

    // What shows: the part of that inside the layer's in and out points.
    let rate = b.frame_rate;
    let end = b.duration.max(Tick::ZERO);
    let mut frames = Vec::new();
    for l in a.layers.iter().chain(&b.layers) {
        let Some((from, to)) = when.get(&l.id).copied() else { continue };
        if matches!(l.source, LayerSource::Null) {
            // Moves its children, but shows nothing itself.
            continue;
        }
        let (from, to) = (from.max(l.in_point).max(Tick::ZERO), to.min(l.out_point).min(end));
        if from <= to {
            frames.push(rate.frame_at(from).saturating_sub(PAD)..=rate.frame_at(to).saturating_add(PAD));
        }
    }
    if frames.is_empty() { Changed::Nothing } else { Changed::Frames(frames) }
}

fn comp_arc(p: &Project, id: ItemId) -> Option<&Comp> {
    match &p.item(id)?.kind {
        ItemKind::Comp(c) => Some(c),
        _ => None,
    }
}

/// Layers whose picture can depend on anything at any time: expressions, and adjustment layers
/// that show the layers below at other times.
fn unpredictable(l: &Layer) -> bool {
    has_expression(&l.props) || (l.switches.adjustment && time_dependent(l))
}

fn has_expression(g: &PropGroup) -> bool {
    g.children.iter().any(|c| match c {
        Node::Prop(p) => p.expr.is_some(),
        Node::Group(sub) => has_expression(sub),
    })
}

fn time_dependent(l: &Layer) -> bool {
    l.effects().is_some_and(|fx| fx.groups().any(|g| matches!(&g.kind, GroupKind::Effect { effect } if is_time_dependent(effect))))
}

fn reads_scene(l: &Layer) -> bool {
    l.effects().is_some_and(|fx| fx.groups().any(|g| matches!(&g.kind, GroupKind::Effect { effect } if READS_COMP_SCENE.contains(&effect.as_str()))))
}

/// Whether a property in `g` (its value or a keyframe) names a layer that `hit` accepts.
fn uses_layer(g: &PropGroup, hit: &dyn Fn(LayerId) -> bool) -> bool {
    g.children.iter().any(|c| match c {
        Node::Prop(p) => std::iter::once(&p.value).chain(p.keys.iter().map(|k| &k.value)).any(|v| v.as_layer().is_some_and(|id| hit(LayerId(id)))),
        Node::Group(sub) => uses_layer(sub, hit),
    })
}

/// The item behind a layer (footage, solid, nested comp) changed.
fn source_changed(old: &Project, new: &Project, l: &Layer, depth: usize) -> bool {
    let (LayerSource::Comp { item } | LayerSource::Footage { item } | LayerSource::Solid { item }) = l.source else { return false };
    let (Some(a), Some(b)) = (old.item(item), new.item(item)) else { return true };
    if a.proxy != b.proxy {
        return true;
    }
    match (&a.kind, &b.kind) {
        (ItemKind::Comp(x), ItemKind::Comp(y)) => !std::sync::Arc::ptr_eq(x, y) && changed(old, new, item, depth + 1) != Changed::Nothing,
        (x, y) => x != y,
    }
}

/// When `new` differs from `old` (comp time), `None` when it doesn't.
fn layer_change(old: &Layer, new: &Layer) -> Option<Span> {
    if old.same_pixels(new) {
        return None;
    }
    // Only keyframes differ: the times between the keyframes around them. Effects may look at
    // other times or replay from the start, so those layers count as a whole.
    let bare = |l: &Layer| Layer { props: PropGroup { children: Vec::new(), ..l.props.clone() }, ..l.clone() };
    if time_dependent(old) || time_dependent(new) || !bare(old).same_pixels(&bare(new)) {
        return Some(ALWAYS);
    }
    let mut span = None;
    if !keys_changed(&old.props, &new.props, &mut span) {
        return Some(ALWAYS);
    }
    let (from, to) = span?;
    let time = |t: Tick| if t == ALWAYS.0 || t == ALWAYS.1 { t } else { new.comp_time(t) };
    if new.stretch < 0.0 {
        let flip = |t: Tick| {
            if t == ALWAYS.0 {
                ALWAYS.1
            } else if t == ALWAYS.1 {
                ALWAYS.0
            } else {
                new.comp_time(t)
            }
        };
        return Some((flip(to), flip(from)));
    }
    Some((time(from), time(to)))
}

/// Adds the layer times where the keyframes of `a` and `b` differ to `span`; `false` when they
/// differ in more than keyframes.
fn keys_changed(a: &PropGroup, b: &PropGroup, span: &mut Option<Span>) -> bool {
    if a == b {
        return true;
    }
    let same_group = a.uid == b.uid && a.kind == b.kind && a.enabled == b.enabled && a.children.len() == b.children.len();
    same_group
        && a.children.iter().zip(&b.children).all(|(x, y)| match (x, y) {
            (Node::Group(x), Node::Group(y)) => keys_changed(x, y, span),
            (Node::Prop(x), Node::Prop(y)) => {
                if x != y {
                    match key_span(x, y) {
                        Some(s) => *span = Some(hull(*span, s)),
                        None => return false,
                    }
                }
                true
            }
            _ => false,
        })
}

/// The layer times an edit of keyframes reaches. A keyframe shapes the curve up to its
/// neighbours, and automatic tangents reach one keyframe further.
fn key_span(a: &Property, b: &Property) -> Option<Span> {
    let bare = |p: &Property| Property { keys: Vec::new(), value: b.value.clone(), ..p.clone() };
    if a.keys.is_empty() || b.keys.is_empty() || a.keys.iter().chain(&b.keys).any(|k| k.roving) || bare(a) != bare(b) {
        return None;
    }
    let head = a.keys.iter().zip(&b.keys).take_while(|(x, y)| x == y).count();
    let tail = a.keys.iter().rev().zip(b.keys.iter().rev()).take_while(|(x, y)| x == y).count();
    let from = head.checked_sub(2).and_then(|i| b.keys.get(i)).map_or(ALWAYS.0, |k| k.time);
    let to = tail.checked_sub(2).and_then(|i| b.keys.iter().rev().nth(i)).map_or(ALWAYS.1, |k| k.time);
    Some((from.min(to), to.max(from)))
}

//! The phone's timeline, made for one thumb: the playhead stays in place and time slides under it,
//! so a sideways drag anywhere scrubs and an up-and-down drag scrolls the layers. The selected
//! layer moves by its bar and trims by its white grips, a layer's name held down reorders it, two
//! fingers zoom in time, and an open layer lists its properties with their keyframes.
//!
//! Nothing here edits the project: every change is an engine command, and one drag is one undo
//! step (the steps of a drag share a merge key).

use egui::{Align2, Color32, CornerRadius, Id, Pos2, Rect, Sense, Shape, Stroke, Ui, pos2, vec2};
use serde_json::{Value, json};

use effectcraft_engine::project::{Comp, Layer, LayerId, LayerSource, props::Property};
use effectcraft_engine::time::Tick;

use crate::mobile_icons::Icon;
use crate::mobile_kit as kit;
use crate::mobile_props as props;
use crate::theme::Tokens;
use crate::{EffectcraftApp, widgets};

const RULER_H: f32 = 36.0;
const LAYER_H: f32 = 44.0;
const PROP_H: f32 = 38.0;
/// Where the playhead stands, as a share of the lane's width.
const HEAD_AT: f32 = 0.32;
/// Holding a name this long picks the layer up.
const HOLD_SECS: f64 = 0.42;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Drag {
    /// Sideways: time. Holds the time the drag started at.
    Scrub(Tick),
    Scroll,
    /// The selected bar: its In and Out points (seconds) at the start, and the frames moved so far.
    Move {
        from: f64,
        to: f64,
        applied: i64,
    },
    TrimIn {
        layer: u64,
        from: f64,
    },
    TrimOut {
        layer: u64,
        from: f64,
    },
    /// The selected keyframes: the grabbed key's comp time and the frames moved so far.
    Keys {
        from: f64,
        applied: i64,
    },
    /// Reorder: the layer picked up and the row index it would land on.
    Order {
        layer: u64,
        to: usize,
        moved: bool,
    },
    /// Two fingers, or a hold that already did its job: nothing until every finger is up.
    Done,
}

#[derive(Clone, Default)]
struct Tl {
    comp: u64,
    /// Points per second.
    pps: f32,
    scroll: f32,
    speed: f32,
    /// Layers whose properties show.
    open: Vec<u64>,
    /// Names cut down to icons, for more room.
    narrow: bool,
    drag: Option<Drag>,
    /// Counts gestures, so each drag is its own undo step.
    gesture: u64,
    pressed_at: f64,
    /// Tapping names adds and removes layers from the selection.
    many: bool,
    /// The ready moves of the layer being trimmed: they go to its new ends when the finger lifts.
    ends: Vec<(u64, crate::mobile_motion::Found)>,
}

fn key() -> Id {
    Id::unique("mobile-timeline")
}

fn load(ctx: &egui::Context) -> Tl {
    ctx.data(|d| d.get_temp(key())).unwrap_or_default()
}

/// Whether several layers are being chosen (a held name starts it).
pub fn choosing_many(ctx: &egui::Context) -> bool {
    load(ctx).many
}

pub fn set_many(ctx: &egui::Context, on: bool) {
    let mut st = load(ctx);
    st.many = on;
    ctx.data_mut(|d| d.insert_temp(key(), st));
}

/// Show or hide a layer's properties.
pub fn set_open(ctx: &egui::Context, layer: u64, on: bool) {
    let mut st = load(ctx);
    st.open.retain(|l| *l != layer);
    if on {
        st.open.push(layer);
    }
    ctx.data_mut(|d| d.insert_temp(key(), st));
}

pub fn layer_icon(l: &Layer) -> Icon {
    match &l.source {
        LayerSource::Footage { .. } => Icon::Footage,
        LayerSource::Comp { .. } => Icon::Comp,
        LayerSource::Solid { .. } if l.switches.adjustment => Icon::Adjustment,
        LayerSource::Solid { .. } => Icon::Solid,
        LayerSource::Text => Icon::Type,
        LayerSource::Shape => Icon::Shape,
        LayerSource::Camera => Icon::Camera,
        LayerSource::Light { .. } => Icon::Light,
        LayerSource::Model { .. } | LayerSource::Primitive { .. } => Icon::Cube,
        LayerSource::Null => Icon::Null,
    }
}

struct KeyDot {
    /// Comp time in seconds.
    at: f64,
    /// Layer time in seconds, as the key commands take it.
    layer_time: f64,
    hold: bool,
    linear: bool,
    selected: bool,
}

struct PropLine {
    uid: u64,
    name: String,
    value: String,
    keys: Vec<KeyDot>,
}

struct Line {
    layer: usize,
    id: u64,
    prop: Option<PropLine>,
    /// Distance from the top of the list.
    y: f32,
    h: f32,
}

fn dots(app: &EffectcraftApp, l: &Layer, pr: &Property) -> Vec<KeyDot> {
    use effectcraft_engine::keyframe::Interp;
    pr.keys
        .iter()
        .map(|k| KeyDot {
            at: l.comp_time(k.time).seconds(),
            layer_time: k.time.seconds(),
            hold: k.out_interp == Interp::Hold,
            linear: k.out_interp == Interp::Linear && k.in_interp == Interp::Linear,
            selected: app.session.state.selected_keys.iter().any(|s| s.layer == l.id && s.prop == pr.uid && s.time == k.time),
        })
        .collect()
}

/// The properties an open layer lists: the main transform ones, then whatever is animated.
fn listed(l: &Layer) -> Vec<&Property> {
    let three = l.is_3d();
    let mut out: Vec<&Property> = Vec::new();
    if let Some(tr) = l.transform() {
        for m in ["position", "scale", "rotation", "opacity"] {
            if let Some(p) = tr.get(m).filter(|p| props::shown(p, three)) {
                out.push(p);
            }
        }
    }
    l.props.walk("", &mut |_, p| {
        if (p.is_animated() || p.has_expression()) && !out.iter().any(|q| q.uid == p.uid) {
            out.push(p);
        }
    });
    out
}

fn lines(app: &EffectcraftApp, comp: &Comp, st: &Tl, u: f32) -> Vec<Line> {
    let mut out = Vec::with_capacity(comp.layers.len());
    let mut y = 0.0;
    let now = app.session.time();
    for (i, l) in comp.layers.iter().enumerate() {
        out.push(Line { layer: i, id: l.id.0, prop: None, y, h: LAYER_H * u });
        y += LAYER_H * u;
        if st.open.contains(&l.id.0) {
            for p in listed(l) {
                let line = PropLine { uid: p.uid, name: props::label(l, p), value: props::short_value(p, l.layer_time(now), l.is_3d()), keys: dots(app, l, p) };
                out.push(Line { layer: i, id: l.id.0, prop: Some(line), y, h: PROP_H * u });
                y += PROP_H * u;
            }
        }
    }
    out
}

/// Snap `secs` to nearby layer edges, markers and the playhead.
fn snap(comp: &Comp, skip: &[LayerId], now: f64, secs: f64, within: f64) -> f64 {
    let mut best = (within, secs);
    let mut offer = |t: f64| {
        if (t - secs).abs() < best.0 {
            best = ((t - secs).abs(), t);
        }
    };
    offer(0.0);
    offer(comp.duration.seconds());
    offer(now);
    for l in comp.layers.iter().filter(|l| !skip.contains(&l.id)) {
        offer(l.in_point.seconds());
        offer(l.out_point.seconds());
    }
    for m in &comp.markers {
        offer(m.time.seconds());
    }
    best.1
}

fn run(app: &mut EffectcraftApp, id: &str, params: Value) {
    if let Err(e) = app.session.execute(id, params) {
        app.ui.status = e.to_string();
    }
}

pub fn scrub_to(app: &mut EffectcraftApp, secs: f64) {
    if app.playback.playing {
        app.stop();
    }
    let Some(c) = app.session.active_comp() else { return };
    let last = c.duration - c.frame_duration();
    let t = c.frame_rate.snap_nearest(Tick::from_seconds_f64(secs)).clamp(Tick::ZERO, last.max(Tick::ZERO));
    if t != app.session.time() {
        app.session.set_time(t);
    }
}

pub fn diamond(p: &egui::Painter, c: Pos2, r: f32, fill: Color32, stroke: Stroke) {
    p.add(Shape::convex_polygon(vec![c - vec2(0.0, r), c + vec2(r, 0.0), c + vec2(0.0, r), c - vec2(r, 0.0)], fill, stroke));
}

/// The previous (`-1`) or next (`1`) keyframe of the marked property, or of the layer when that
/// property has none.
fn jump_key(app: &mut EffectcraftApp, dir: i32) {
    let Some(f) = props::focus_or_default(app) else { return };
    let now = app.session.time();
    let times: Vec<Tick> = {
        let Some(l) = app.session.active_comp().and_then(|c| c.layer(LayerId(f.layer))) else { return };
        let mut v: Vec<Tick> = l.props.find(f.uid).map(|p| p.keys.iter().map(|k| l.comp_time(k.time)).collect()).unwrap_or_default();
        if v.is_empty() {
            l.props.walk("", &mut |_, p| v.extend(p.keys.iter().map(|k| l.comp_time(k.time))));
        }
        v
    };
    let to = if dir > 0 { times.into_iter().filter(|t| *t > now).min() } else { times.into_iter().filter(|t| *t < now).max() };
    match to {
        Some(t) => scrub_to(app, t.seconds()),
        None => app.ui.status = if dir > 0 { "No later keyframe" } else { "No earlier keyframe" }.into(),
    }
}

/// `‹ ◇ ›` for the marked property, in `rect`. Shared by the timeline's corner and the panels.
pub fn key_buttons(app: &mut EffectcraftApp, ui: &mut Ui, rect: Rect, salt: &str, u: f32) {
    let t = app.tokens;
    let w = rect.width() / 3.0;
    let cell = |i: usize| Rect::from_min_size(pos2(rect.min.x + w * i as f32, rect.min.y), vec2(w, rect.height()));
    for (i, dir, name) in [(0, -1, "Previous keyframe"), (2, 1, "Next keyframe")] {
        let icon = if dir < 0 { Icon::ChevronLeft } else { Icon::ChevronRight };
        if kit::icon_tap(app, ui, cell(i), icon, name, false, true, &format!("mobile.{salt}.key.{}", if dir < 0 { "prev" } else { "next" }), u) {
            jump_key(app, dir);
        }
    }
    let r = cell(1);
    let state = props::focus_or_default(app).map(|f| (f, props::key_state(app, f.layer, f.uid)));
    let resp = kit::tap(app, ui, r, &format!("mobile.{salt}.key"), "Add or remove a keyframe here");
    if resp.is_pointer_button_down_on() {
        ui.painter().rect_filled(r.shrink(3.0 * u), 10.0 * u, t.pressed);
    }
    let (animated, here) = state.as_ref().map_or((false, false), |(_, s)| *s);
    let line = Stroke::new(1.8 * u, if animated { t.accent } else { t.icon });
    diamond(ui.painter(), r.center(), 7.5 * u, if here { t.accent } else { Color32::TRANSPARENT }, line);
    if resp.clicked()
        && let Some((f, _)) = state
    {
        props::toggle_key(app, f.layer, f.uid);
    }
}

/// Draw the timeline in `rect`.
pub fn show(app: &mut EffectcraftApp, ui: &mut Ui, rect: Rect, u: f32) {
    let t = app.tokens;
    let ctx = ui.ctx().clone();
    ui.painter().rect_filled(rect, 0.0, t.tl_bg);
    let (Some(cid), Some(comp)) = (app.session.active_comp_id(), app.session.active_comp_arc()) else {
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, "Create a composition to start", Tokens::ui(14.0), t.text_dim);
        return;
    };
    app.auto.add("mobile.timeline", rect, "Timeline");
    let mut st = load(&ctx);
    let names_w = if st.narrow { 46.0 * u } else { (rect.width() * 0.4).clamp(120.0 * u, 200.0 * u) };
    let lane = Rect::from_min_max(pos2(rect.min.x + names_w, rect.min.y), rect.max);
    let ruler = Rect::from_min_size(lane.min, vec2(lane.width(), RULER_H * u));
    let body = Rect::from_min_max(pos2(rect.min.x, ruler.max.y), rect.max);
    let head = (lane.min.x + lane.width() * HEAD_AT).round();
    let dur = comp.duration.seconds().max(0.01);
    let fps = comp.frame_rate.as_f64().max(1.0);
    // Zoomed all the way out, the whole composition fits right of the playhead.
    let least = (f64::from(lane.max.x - head - 10.0 * u) / dur).max(0.01) as f32;
    let most = ((36.0 * u) as f64 * fps) as f32;
    if st.comp != cid.0 || st.pps <= 0.0 {
        st = Tl { comp: cid.0, pps: least, narrow: st.narrow, gesture: st.gesture, ..Default::default() };
    }
    st.pps = st.pps.clamp(least, most.max(least));

    // Two fingers zoom in time, around the playhead.
    if let Some(mt) = ctx.multi_touch().filter(|m| rect.contains(m.start_pos)) {
        st.pps = (st.pps * mt.zoom_delta).clamp(least, most.max(least));
        st.drag = Some(Drag::Done);
    }

    let area = Rect::from_min_max(pos2(rect.min.x, rect.min.y), rect.max);
    let resp = ui.interact(area, Id::unique("m-timeline-area"), Sense::click_and_drag());
    let list = lines(app, &comp, &st, u);
    let total = list.last().map_or(0.0, |l| l.y + l.h) + 12.0 * u;
    let max_scroll = (total - body.height()).max(0.0);

    gestures(app, &ctx, &mut st, &resp, &comp, &list, Geo { body, ruler, names_w, head, u, max_scroll });

    let now_secs = app.session.time().seconds();
    let pps = f64::from(st.pps);
    let x_of = |secs: f64| head + ((secs - now_secs) * pps) as f32;

    paint_ruler(ui, app, &comp, ruler, &x_of, st.pps, u);

    // --- Rows ---
    let p = ui.painter().with_clip_rect(body.intersect(ui.clip_rect()));
    let lane_p = ui.painter().with_clip_rect(Rect::from_min_max(pos2(lane.min.x, body.min.y), body.max).intersect(ui.clip_rect()));
    let marked = props::focus_or_default(app);
    let order = match st.drag {
        Some(Drag::Order { layer, to, .. }) => Some((layer, to)),
        _ => None,
    };
    for ln in &list {
        let r = Rect::from_min_size(pos2(rect.min.x, body.min.y + ln.y - st.scroll), vec2(rect.width(), ln.h));
        if r.max.y < body.min.y || r.min.y > body.max.y {
            continue;
        }
        let Some(l) = comp.layers.get(ln.layer) else { continue };
        let selected = app.session.state.selected_layers.contains(&l.id);
        let track = Rect::from_min_max(pos2(lane.min.x, r.min.y), r.max);
        match &ln.prop {
            None => layer_row(app, ui, &p, &lane_p, l, r, track, names_w, selected, order.is_some_and(|(id, _)| id == l.id.0), &st, &x_of, u),
            Some(pl) => {
                prop_row(app, &p, &lane_p, l, pl, r, track, names_w, marked.as_ref().is_some_and(|f| f.layer == l.id.0 && f.uid == pl.uid), &x_of, st.narrow, u)
            }
        }
        p.line_segment([r.left_bottom(), r.right_bottom()], Stroke::new(1.0, t.separator));
    }
    if comp.layers.is_empty() {
        ui.painter().rect_filled(body, 0.0, t.tl_bg);
        let c = pos2(rect.center().x, body.center().y - 10.0 * u);
        p.text(c, Align2::CENTER_CENTER, "This composition is empty", Tokens::semibold(15.0), t.text);
        p.text(c + vec2(0.0, 24.0 * u), Align2::CENTER_CENTER, "Tap Add for a photo, video, text or shape", Tokens::ui(13.0), t.text_dim);
    }
    if let Some((_, to)) = order {
        let y = body.min.y - st.scroll + list.iter().filter(|l| l.prop.is_none()).nth(to).map_or(total - 12.0 * u, |l| l.y);
        p.rect_filled(Rect::from_min_max(pos2(rect.min.x, y - 1.5 * u), pos2(rect.max.x, y + 1.5 * u)), 1.0, t.accent);
    }
    let q = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let low = if comp.layers.is_empty() { body.min.y } else { rect.max.y };
    q.line_segment([pos2(lane.min.x, rect.min.y), pos2(lane.min.x, low)], Stroke::new(1.0, t.separator));
    if !comp.layers.is_empty() {
        q.line_segment([pos2(head, rect.min.y + 8.0 * u), pos2(head, rect.max.y)], Stroke::new(2.0 * u, t.accent));
        let k = Rect::from_center_size(pos2(head, rect.min.y + 8.0 * u), vec2(14.0 * u, 16.0 * u));
        let (top, low) = ((3.0 * u) as u8, (7.0 * u) as u8);
        app.auto.add("mobile.timeline.playhead", k, "Playhead");
        q.rect_filled(k, CornerRadius { nw: top, ne: top, sw: low, se: low }, t.accent);
    }

    // --- The corner: names, then the keyframe buttons or the zoom ---
    let corner = Rect::from_min_size(rect.min, vec2(names_w, RULER_H * u));
    ui.painter().rect_filled(corner, 0.0, t.panel_bg);
    ui.painter().line_segment([corner.left_bottom(), pos2(rect.max.x, corner.max.y)], Stroke::new(1.0, t.separator));
    let nw = if st.narrow { names_w } else { (36.0 * u).min(names_w / 4.0) };
    if kit::icon_tap(
        app,
        ui,
        Rect::from_min_size(corner.min, vec2(nw, corner.height())),
        Icon::SelectAll,
        "Show or hide layer names",
        false,
        true,
        "mobile.timeline.names",
        u,
    ) {
        st.narrow = !st.narrow;
    }
    let rest = Rect::from_min_max(pos2(corner.min.x + nw, corner.min.y), corner.max);
    if !st.narrow {
        if marked.is_some() {
            key_buttons(app, ui, rest, "timeline", u);
        } else {
            let half = vec2(rest.width() / 2.0, rest.height());
            if kit::icon_tap(app, ui, Rect::from_min_size(rest.min, half), Icon::Minus, "Zoom out in time", false, true, "mobile.timeline.zoomOut", u) {
                st.pps = (st.pps / 1.5).max(least);
            }
            if kit::icon_tap(
                app,
                ui,
                Rect::from_min_size(pos2(rest.center().x, rest.min.y), half),
                Icon::Plus,
                "Zoom in in time",
                false,
                true,
                "mobile.timeline.zoomIn",
                u,
            ) {
                st.pps = (st.pps * 1.5).min(most.max(least));
            }
        }
    }
    // A tap on a corner button may have opened or closed rows through `set_open`.
    let kept = load(&ctx);
    if kept.comp == st.comp && kept.many != st.many && st.drag.is_none() {
        st.many = kept.many;
    }
    ctx.data_mut(|d| d.insert_temp(key(), st));
}

#[derive(Clone, Copy)]
struct Geo {
    body: Rect,
    ruler: Rect,
    names_w: f32,
    head: f32,
    u: f32,
    max_scroll: f32,
}

fn gestures(app: &mut EffectcraftApp, ctx: &egui::Context, st: &mut Tl, resp: &egui::Response, comp: &Comp, list: &[Line], g: Geo) {
    let u = g.u;
    let pps = f64::from(st.pps.max(0.001));
    let fd = comp.frame_duration().seconds().max(1e-6);
    let now = app.session.time();
    let secs_at = |x: f32| now.seconds() + f64::from(x - g.head) / pps;
    let lane_x = g.body.min.x + g.names_w;
    let scroll = st.scroll;
    let line_at = |p: Pos2| (g.body.contains(p)).then(|| list.iter().find(|l| (l.y..l.y + l.h).contains(&(p.y - g.body.min.y + scroll)))).flatten();
    let (time, dt, down) = ctx.input(|i| (i.time, i.stable_dt.clamp(0.0, 0.1), i.pointer.any_down()));
    let press = ctx.input(|i| i.pointer.press_origin());
    let at = ctx.input(|i| i.pointer.latest_pos());

    if resp.is_pointer_button_down_on() && ctx.input(|i| i.pointer.any_pressed()) {
        st.pressed_at = time;
        st.speed = 0.0;
        st.gesture = st.gesture.wrapping_add(1);
    }

    // A name held down: pick the layer up.
    if st.drag.is_none()
        && resp.is_pointer_button_down_on()
        && let (Some(a), Some(b)) = (press, at)
        && a.x < lane_x
        && a.distance(b) < 9.0 * u
        && let Some(ln) = line_at(a).filter(|l| l.prop.is_none())
    {
        if time - st.pressed_at >= HOLD_SECS {
            st.drag = Some(Drag::Order { layer: ln.id, to: ln.layer, moved: false });
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(60));
        }
    }

    if resp.drag_started()
        && st.drag.is_none()
        && let (Some(a), Some(b)) = (press, at)
    {
        st.drag = Some(start_drag(app, st, comp, list, a, b - a, line_at(a), lane_x, g, now, &secs_at));
        if let Some(Drag::TrimIn { layer, .. } | Drag::TrimOut { layer, .. }) = st.drag {
            st.ends = crate::mobile_motion::ends(app, &[layer]);
        }
    }

    let merge = format!("m-timeline-{}", st.gesture);
    if let (Some(drag), Some(a), Some(b)) = (st.drag, press, at)
        && down
    {
        let dx = f64::from(b.x - a.x) / pps;
        match drag {
            Drag::Scrub(from) => scrub_to(app, from.seconds() - dx),
            Drag::Scroll => {
                let d = ctx.input(|i| i.pointer.delta().y);
                st.scroll -= d;
                st.speed = ctx.input(|i| i.pointer.velocity().y);
            }
            Drag::Move { from, to, applied } => {
                let sel = app.session.state.selected_layers.clone();
                let near = if app.session.state.snapping { f64::from(8.0 * u) / pps } else { 0.0 };
                let mut d = dx;
                if near > 0.0 {
                    let a = snap(comp, &sel, now.seconds(), from + dx, near) - from;
                    let b = snap(comp, &sel, now.seconds(), to + dx, near) - to;
                    d = if (a - dx).abs() > 1e-9 { a } else { b };
                }
                let frames = (d / fd).round() as i64;
                if frames != applied {
                    let ids: Vec<u64> = sel.iter().filter(|id| comp.layer(**id).is_some_and(|l| !l.switches.locked)).map(|l| l.0).collect();
                    run(app, "layer.timing", json!({"layers": ids, "delta": (frames - applied) as f64 * fd, "merge": merge}));
                    st.drag = Some(Drag::Move { from, to, applied: frames });
                }
            }
            Drag::TrimIn { layer, from } | Drag::TrimOut { layer, from } => {
                let near = if app.session.state.snapping { f64::from(8.0 * u) / pps } else { 0.0 };
                let to = snap(comp, &[LayerId(layer)], now.seconds(), from + dx, near);
                let side = if matches!(drag, Drag::TrimIn { .. }) { "in" } else { "out" };
                run(app, "layer.timing", json!({"layers": [layer], side: to, "merge": merge}));
            }
            Drag::Keys { from, applied } => {
                let near = f64::from(8.0 * u) / pps;
                let mut d = dx;
                if app.session.state.snapping && (from + dx - now.seconds()).abs() < near {
                    d = now.seconds() - from;
                }
                let frames = (d / fd).round() as i64;
                if frames != applied {
                    run(app, "keys.move", json!({"delta": (frames - applied) as f64 * fd, "merge": merge}));
                    st.drag = Some(Drag::Keys { from, applied: frames });
                }
            }
            Drag::Order { layer, .. } => {
                let y = b.y - g.body.min.y + st.scroll;
                let mut to = list.iter().filter(|l| l.prop.is_none() && l.y + l.h / 2.0 < y).count();
                if a.distance(b) < 9.0 * u {
                    to = list.iter().filter(|l| l.prop.is_none()).position(|l| l.id == layer).unwrap_or(0);
                }
                st.drag = Some(Drag::Order { layer, to, moved: a.distance(b) >= 9.0 * u });
                // Near an edge the list scrolls along.
                let edge = 40.0 * u;
                if b.y < g.body.min.y + edge {
                    st.scroll -= 300.0 * u * dt;
                } else if b.y > g.body.max.y - edge {
                    st.scroll += 300.0 * u * dt;
                }
                ctx.request_repaint();
            }
            Drag::Done => {}
        }
    }

    if !down && !st.ends.is_empty() {
        crate::mobile_motion::keep_ends(app, std::mem::take(&mut st.ends));
    }
    if !down
        && let Some(drag) = st.drag.take()
        && let Drag::Order { layer, to, moved } = drag
    {
        if moved {
            drop_layer(app, comp, layer, to);
        } else {
            // Held and let go: choose several layers, starting with this one.
            st.many = true;
            let _ = app.session.execute("layer.select", json!({"layers": [layer], "add": true}));
        }
        // Kept for one frame, so the release is not taken for a tap as well.
        st.drag = None;
        st.speed = 0.0;
        clamp_scroll(st, g.max_scroll);
        return;
    }

    if st.speed.abs() > 4.0 && !down {
        st.scroll -= st.speed * dt;
        st.speed *= (0.94_f32).powf(dt * 60.0);
        ctx.request_repaint();
    } else if !down {
        st.speed = 0.0;
    }
    clamp_scroll(st, g.max_scroll);

    if resp.clicked()
        && time - st.pressed_at < HOLD_SECS + 0.1
        && let Some(p) = resp.interact_pointer_pos()
    {
        tapped(app, ctx, st, comp, list, p, line_at(p), lane_x, g, &secs_at, resp.double_clicked());
    }
}

fn clamp_scroll(st: &mut Tl, max: f32) {
    st.scroll = st.scroll.clamp(0.0, max);
}

/// The key of `pl` under `x`, within a fingertip.
fn key_near<'a>(pl: &'a PropLine, x: f32, secs_at: &dyn Fn(f32) -> f64, pps: f64, u: f32) -> Option<&'a KeyDot> {
    let s = secs_at(x);
    let near = f64::from(20.0 * u) / pps;
    pl.keys.iter().filter(|k| (k.at - s).abs() < near).min_by(|a, b| (a.at - s).abs().total_cmp(&(b.at - s).abs()))
}

#[allow(clippy::too_many_arguments)]
fn start_drag(
    app: &mut EffectcraftApp,
    st: &Tl,
    comp: &Comp,
    _list: &[Line],
    a: Pos2,
    moved: egui::Vec2,
    line: Option<&Line>,
    lane_x: f32,
    g: Geo,
    now: Tick,
    secs_at: &dyn Fn(f32) -> f64,
) -> Drag {
    let pps = f64::from(st.pps.max(0.001));
    if g.ruler.contains(a) {
        return Drag::Scrub(now);
    }
    if a.x < lane_x {
        return Drag::Scroll;
    }
    let sideways = moved.x.abs() > moved.y.abs();
    if let Some(ln) = line
        && let Some(l) = comp.layers.get(ln.layer)
        && !l.switches.locked
    {
        if let Some(pl) = &ln.prop {
            if let Some(k) = key_near(pl, a.x, secs_at, pps, g.u) {
                if !k.selected {
                    let _ = app.session.execute("keys.select", json!({"keys": [{"layer": ln.id, "prop": pl.uid, "time": k.layer_time}]}));
                    props::set_focus(app, ln.id, pl.uid, 0);
                }
                return Drag::Keys { from: k.at, applied: 0 };
            }
        } else if sideways && app.session.state.selected_layers.contains(&l.id) {
            let (i, o) = (l.in_point.seconds(), l.out_point.seconds());
            let x_of = |s: f64| g.head + ((s - now.seconds()) * pps) as f32;
            let (xi, xo) = (x_of(i), x_of(o));
            // The grips are 22 dp inside the bar; a finger gets a little more on both sides.
            let grip = (22.0 * g.u).min((xo - xi) / 3.0).max(8.0 * g.u);
            if a.x >= xi - 14.0 * g.u && a.x <= xi + grip {
                return Drag::TrimIn { layer: l.id.0, from: i };
            }
            if a.x <= xo + 14.0 * g.u && a.x >= xo - grip {
                return Drag::TrimOut { layer: l.id.0, from: o };
            }
            if a.x > xi && a.x < xo {
                return Drag::Move { from: i, to: o, applied: 0 };
            }
        }
    }
    if sideways { Drag::Scrub(now) } else { Drag::Scroll }
}

/// Put `layer` before the `to`-th layer row (or at the bottom).
fn drop_layer(app: &mut EffectcraftApp, comp: &Comp, layer: u64, to: usize) {
    let Some(from) = comp.index_of(LayerId(layer)) else { return };
    if to == from || to == from + 1 {
        return;
    }
    let params = match comp.layers.get(to) {
        Some(above) => json!({"layers": [layer], "above": above.id.0}),
        None => json!({"layers": [layer], "to": "back"}),
    };
    run(app, "layer.arrange", params);
}

#[allow(clippy::too_many_arguments)]
fn tapped(
    app: &mut EffectcraftApp,
    ctx: &egui::Context,
    st: &mut Tl,
    comp: &Comp,
    _list: &[Line],
    p: Pos2,
    line: Option<&Line>,
    lane_x: f32,
    g: Geo,
    secs_at: &dyn Fn(f32) -> f64,
    double: bool,
) {
    let u = g.u;
    if g.ruler.contains(p) {
        scrub_to(app, secs_at(p.x));
        return;
    }
    let Some(ln) = line else {
        if g.body.contains(p) {
            st.many = false;
            run(app, "edit.deselectAll", json!({}));
        }
        return;
    };
    let Some(l) = comp.layers.get(ln.layer) else { return };
    let selected = app.session.state.selected_layers.contains(&l.id);
    if let Some(pl) = &ln.prop {
        props::set_focus(app, ln.id, pl.uid, 0);
        if p.x >= lane_x
            && let Some(k) = key_near(pl, p.x, secs_at, f64::from(st.pps.max(0.001)), u)
        {
            let at = k.at;
            run(app, "keys.select", json!({"keys": [{"layer": ln.id, "prop": pl.uid, "time": k.layer_time}]}));
            scrub_to(app, at);
        } else {
            if !selected {
                run(app, "layer.select", json!({"layers": [ln.id]}));
            }
            run(app, "keys.deselectAll", json!({}));
        }
        return;
    }
    if p.x < lane_x {
        if !st.narrow && p.x > lane_x - 36.0 * u {
            let (switch, on) = if l.switches.locked { ("lock", true) } else { ("video", l.switches.video) };
            run(app, "layer.setSwitch", json!({"layers": [ln.id], "switch": switch, "value": !on}));
            return;
        }
        if !st.narrow && p.x < g.body.min.x + 30.0 * u {
            if st.open.contains(&ln.id) {
                st.open.retain(|x| *x != ln.id);
            } else {
                st.open.push(ln.id);
            }
            return;
        }
        if st.many {
            run(app, "layer.select", json!({"layers": [ln.id], "toggle": true}));
            return;
        }
        if double {
            crate::mobile::open_layer_menu(ctx, ln.id);
        }
    } else if st.many {
        run(app, "layer.select", json!({"layers": [ln.id], "toggle": true}));
        return;
    } else if selected {
        scrub_to(app, secs_at(p.x));
        run(app, "keys.deselectAll", json!({}));
        return;
    }
    if !selected {
        run(app, "layer.select", json!({"layers": [ln.id]}));
        run(app, "keys.deselectAll", json!({}));
    }
}

fn paint_ruler(ui: &Ui, app: &EffectcraftApp, comp: &Comp, r: Rect, x_of: &dyn Fn(f64) -> f32, pps: f32, u: f32) {
    let t = app.tokens;
    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    p.rect_filled(r, 0.0, t.panel_bg);
    let fps = comp.frame_rate.as_f64().max(1.0);
    let frame = f64::from(pps) / fps;
    let nice = [1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 150.0, 300.0, 900.0, 1800.0, 9000.0, 18000.0, 108_000.0];
    let step = nice.into_iter().find(|s| s * frame >= f64::from(9.0 * u)).unwrap_or(108_000.0);
    let big = nice.into_iter().find(|s| s * frame >= f64::from(62.0 * u) && (s % step).abs() < 1e-9).unwrap_or(108_000.0);
    let dur = comp.duration.seconds();
    let frames = (dur * fps).round();
    let now = app.session.time().seconds();
    let first = (((now * fps) - f64::from(r.width()) / frame) / step).floor().max(0.0) * step;
    let mut f = first;
    let mut guard = 0;
    while f <= frames && guard < 600 {
        guard += 1;
        let x = x_of(f / fps).round();
        if x > r.max.x {
            break;
        }
        let major = (f % big).abs() < 1e-9;
        p.line_segment(
            [pos2(x, r.max.y - if major { 16.0 } else { 9.0 } * u), pos2(x, r.max.y - 3.0 * u)],
            Stroke::new(1.0, if major { t.tl_ruler_tick } else { t.separator }),
        );
        if major {
            let s = (f / fps).floor();
            let rest = (f - s * fps).round();
            let label = if (big / fps).fract().abs() < 1e-9 || rest < 0.5 { format!("{s:.0}s") } else { format!("{s:.0}s {rest:.0}") };
            p.text(pos2(x + 4.0 * u, r.min.y + 12.0 * u), Align2::LEFT_CENTER, label, Tokens::mono(11.5), t.text_dim);
        }
        f += step;
    }
    for m in &comp.markers {
        let x = x_of(m.time.seconds());
        let c = Color32::from_rgb(0xd9, 0xc2, 0x6a);
        let y = r.max.y - 15.0 * u;
        p.add(Shape::convex_polygon(
            vec![pos2(x - 5.0 * u, y), pos2(x + 5.0 * u, y), pos2(x + 5.0 * u, y + 7.0 * u), pos2(x, y + 12.0 * u), pos2(x - 5.0 * u, y + 7.0 * u)],
            c,
            Stroke::NONE,
        ));
    }
    // The composition's length; green where its preview is ready to play.
    let bar = |from: f64, to: f64, c: Color32| p.rect_filled(Rect::from_min_max(pos2(x_of(from), r.max.y - 3.0 * u), pos2(x_of(to), r.max.y)), 0.0, c);
    bar(0.0, dur, t.separator);
    let Some(cid) = app.session.active_comp_id() else { return };
    let series = app.shown_series(cid);
    let mut ready = app.frames.cached_frames(&series);
    let opts = app.frame_opts(cid, f64::from(series.scale) / 1000.0);
    ready.extend(app.frames.disk_frames(&app.render_source(), &series, 0..comp.frame_rate.frame_at(comp.duration), &opts));
    ready.sort_unstable();
    for run in ready.chunk_by(|a, b| b - a <= 1) {
        if let (Some(a), Some(b)) = (run.first(), run.last()) {
            bar(*a as f64 / fps, ((b + 1) as f64 / fps).min(dur), t.cache_green);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn layer_row(
    app: &mut EffectcraftApp,
    ui: &Ui,
    p: &egui::Painter,
    lane_p: &egui::Painter,
    l: &Layer,
    r: Rect,
    track: Rect,
    names_w: f32,
    selected: bool,
    lifted: bool,
    st: &Tl,
    x_of: &dyn Fn(f64) -> f32,
    u: f32,
) {
    let t = app.tokens;
    let cy = r.center().y;
    if selected || lifted {
        p.rect_filled(r, 0.0, if lifted { t.pressed } else { t.row_selected });
    }
    let label = t.label(l.label);
    let dim = if l.switches.video || !l.source.is_av() { 1.0 } else { 0.45 };
    let id = l.id.0;
    let icon_at = |x: f32, s: f32| Rect::from_center_size(pos2(x, cy), vec2(s * u, s * u));
    app.auto.add(&format!("mobile.layer.row.{id}"), Rect::from_min_size(r.min, vec2(names_w, r.height())), &l.name);
    if st.narrow {
        crate::mobile_icons::paint(p, icon_at(r.min.x + 23.0 * u, 18.0), layer_icon(l), label.lerp_to_gamma(Color32::WHITE, 0.35));
    } else {
        let open = st.open.contains(&id);
        crate::mobile_icons::paint(p, icon_at(r.min.x + 15.0 * u, 15.0), if open { Icon::ChevronDown } else { Icon::ChevronRight }, t.text_dim);
        crate::mobile_icons::paint(p, icon_at(r.min.x + 38.0 * u, 17.0), layer_icon(l), label.lerp_to_gamma(Color32::WHITE, 0.35));
        let eye = if l.switches.locked { Icon::Lock } else { Icon::Eye };
        let show = if l.switches.locked || l.switches.video { t.icon } else { t.pressed };
        crate::mobile_icons::paint(p, icon_at(r.min.x + names_w - 18.0 * u, 18.0), eye, show);
        let x = r.min.x + 51.0 * u;
        widgets::text_fit(
            p,
            pos2(x, cy),
            Align2::LEFT_CENTER,
            &l.name,
            Tokens::medium(13.0),
            (names_w - 51.0 * u - 34.0 * u).max(10.0),
            if selected { t.text } else { t.text.gamma_multiply(0.86) },
        );
        app.auto.add(&format!("mobile.layer.open.{id}"), Rect::from_min_size(r.min, vec2(30.0 * u, r.height())), "Show properties");
        app.auto.add(
            &format!("mobile.layer.eye.{id}"),
            Rect::from_min_max(pos2(r.min.x + names_w - 36.0 * u, r.min.y), pos2(r.min.x + names_w, r.max.y)),
            "Show or hide",
        );
    }
    let (xi, xo) = (x_of(l.in_point.seconds()), x_of(l.out_point.seconds()));
    let bar = Rect::from_min_max(pos2(xi, r.min.y + 5.0 * u), pos2(xo.max(xi + 3.0 * u), r.max.y - 5.0 * u));
    let _ = track;
    lane_p.rect_filled(bar, 5.0 * u, label.gamma_multiply(dim));
    // The name rides on the bar when the names column is down to icons.
    if st.narrow && bar.width() > 40.0 * u {
        let x = bar.min.x.max(lane_p.clip_rect().min.x) + if selected { 28.0 } else { 8.0 } * u;
        widgets::text_fit(
            lane_p,
            pos2(x, cy),
            Align2::LEFT_CENTER,
            &l.name,
            Tokens::medium(12.0),
            (bar.max.x - x - 28.0 * u).max(0.0),
            Color32::from_white_alpha(230),
        );
    }
    let mut at: Vec<f32> = Vec::new();
    l.props.walk("", &mut |_, pr| at.extend(pr.keys.iter().map(|k| x_of(l.comp_time(k.time).seconds()))));
    at.sort_by(f32::total_cmp);
    at.dedup_by(|a, b| (*a - *b).abs() < 1.0);
    for x in at.into_iter().filter(|x| *x > r.min.x && *x < r.max.x) {
        diamond(lane_p, pos2(x, bar.max.y - 5.0 * u), 4.0 * u, Color32::WHITE, Stroke::new(1.0, Color32::from_black_alpha(130)));
    }
    if selected && !st.many && !l.switches.locked {
        lane_p.rect_stroke(bar, 5.0 * u, Stroke::new(2.0 * u, t.text), egui::StrokeKind::Inside);
        let gw = (22.0 * u).min(bar.width() / 3.0);
        for (left, x) in [(true, bar.min.x), (false, bar.max.x - gw)] {
            let grip = Rect::from_min_size(pos2(x, bar.min.y), vec2(gw, bar.height()));
            lane_p.rect_filled(grip, 5.0 * u, t.text);
            lane_p.line_segment([pos2(grip.center().x, cy - 6.0 * u), pos2(grip.center().x, cy + 6.0 * u)], Stroke::new(2.0 * u, t.panel_bg));
            app.auto.add(&format!("mobile.layer.{}.{id}", if left { "trimIn" } else { "trimOut" }), grip, "Trim");
        }
    } else if selected {
        lane_p.rect_stroke(bar, 5.0 * u, Stroke::new(2.0 * u, t.accent), egui::StrokeKind::Inside);
    }
    app.auto.add(&format!("mobile.layer.bar.{id}"), bar.intersect(lane_p.clip_rect()), &l.name);
    let _ = ui;
}

#[allow(clippy::too_many_arguments)]
fn prop_row(
    app: &mut EffectcraftApp,
    p: &egui::Painter,
    lane_p: &egui::Painter,
    l: &Layer,
    pl: &PropLine,
    r: Rect,
    track: Rect,
    names_w: f32,
    marked: bool,
    x_of: &dyn Fn(f64) -> f32,
    narrow: bool,
    u: f32,
) {
    let t = app.tokens;
    let cy = r.center().y;
    p.rect_filled(r, 0.0, t.app_bg);
    if marked {
        p.rect_filled(Rect::from_min_size(r.min, vec2(3.0 * u, r.height())), 0.0, t.accent);
    }
    let vw = if narrow { 0.0 } else { p.layout_no_wrap(pl.value.clone(), Tokens::mono(11.5), t.text).size().x.min(names_w * 0.5) };
    widgets::text_fit(
        p,
        pos2(r.min.x + if narrow { 6.0 } else { 14.0 } * u, cy),
        Align2::LEFT_CENTER,
        &pl.name,
        Tokens::ui(if narrow { 11.0 } else { 12.5 }),
        (names_w - vw - 26.0 * u).max(10.0),
        if marked { t.text } else { t.text_dim },
    );
    if !narrow {
        widgets::text_fit(p, pos2(r.min.x + names_w - 8.0 * u, cy), Align2::RIGHT_CENTER, &pl.value, Tokens::mono(11.5), names_w * 0.5, t.text);
    }
    app.auto.add(&format!("mobile.layer.prop.{}.{}", l.id.0, pl.uid), Rect::from_min_size(r.min, vec2(names_w, r.height())), &pl.name);
    let _ = track;
    // The spans between keys, then the keys: a square holds, an outline is linear, solid is eased.
    if let (Some(a), Some(b)) = (pl.keys.first(), pl.keys.last()) {
        lane_p.line_segment([pos2(x_of(a.at), cy), pos2(x_of(b.at), cy)], Stroke::new(1.5 * u, t.pressed));
    }
    for (i, k) in pl.keys.iter().enumerate() {
        let c = pos2(x_of(k.at), cy);
        let fill = if k.selected { t.accent } else { t.keyframe };
        if k.hold {
            lane_p.rect_filled(Rect::from_center_size(c, vec2(11.0 * u, 11.0 * u)), 1.0, fill);
        } else if k.linear {
            diamond(lane_p, c, 7.5 * u, t.app_bg, Stroke::new(2.4 * u, fill));
        } else {
            diamond(lane_p, c, 8.0 * u, fill, Stroke::NONE);
        }
        app.auto.add(
            &format!("mobile.key.{}.{}.{i}", l.id.0, pl.uid),
            Rect::from_center_size(c, vec2(24.0 * u, r.height())).intersect(lane_p.clip_rect()),
            "Keyframe",
        );
    }
}

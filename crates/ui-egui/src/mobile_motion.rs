//! The Motion tool: ready moves for a layer. One tap brings a layer in, takes it out or keeps it
//! moving, and plays the result. In and out are ordinary keyframes and loops are expressions, so
//! everything a tap makes can be changed afterwards in Transform and Graph.

use effectcraft_engine::project::{Comp, Layer, LayerId};
use effectcraft_engine::time::Tick;
use egui::{Align2, Color32, Id, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use serde_json::{Value as Json, json};

use crate::mobile_icons::Icon;
use crate::mobile_kit as kit;
use crate::theme::Tokens;
use crate::{EffectcraftApp, widgets};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Kind {
    In,
    Out,
    Loop,
}

/// A ready move that is on a layer, recognised by the keyframes or the expression it made.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    choice: Choice,
    i: usize,
    /// Its keyframes in layer time, track by track (none for a loop).
    keys: Vec<(Track, Vec<f64>)>,
}

/// One keyframe of a ready move: when (0 to 1), how far from the layer's own look (x, y), and
/// whether the move is at rest there (eased) or passes through.
type Key = (f32, f32, f32, bool);

/// What a track changes. Distances are shares of the composition's shorter side, scale and
/// opacity are factors, rotation is in degrees.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Track {
    Move,
    Scale,
    Turn,
    Fade,
}

impl Track {
    const ALL: [Track; 4] = [Track::Move, Track::Scale, Track::Turn, Track::Fade];
    fn path(self) -> &'static str {
        match self {
            Track::Move => "transform/position",
            Track::Scale => "transform/scale",
            Track::Turn => "transform/rotation",
            Track::Fade => "transform/opacity",
        }
    }
    /// The value a layer has with this track at rest.
    fn rest(self) -> (f32, f32) {
        match self {
            Track::Move | Track::Turn => (0.0, 0.0),
            Track::Scale | Track::Fade => (1.0, 1.0),
        }
    }
}

/// A move, as it brings a layer in; taking it out is the same one backwards.
struct Move {
    name: &'static str,
    tracks: &'static [(Track, &'static [Key])],
}

const APPEAR: (Track, &[Key]) = (Track::Fade, &[(0.0, 0.0, 0.0, false), (0.45, 1.0, 1.0, false)]);

const MOVES: [Move; 12] = [
    Move { name: "Fade", tracks: &[(Track::Fade, &[(0.0, 0.0, 0.0, false), (1.0, 1.0, 1.0, true)])] },
    Move { name: "Slide up", tracks: &[(Track::Move, &[(0.0, 0.0, 0.35, false), (1.0, 0.0, 0.0, true)]), APPEAR] },
    Move { name: "Slide down", tracks: &[(Track::Move, &[(0.0, 0.0, -0.35, false), (1.0, 0.0, 0.0, true)]), APPEAR] },
    Move { name: "Slide left", tracks: &[(Track::Move, &[(0.0, 0.45, 0.0, false), (1.0, 0.0, 0.0, true)]), APPEAR] },
    Move { name: "Slide right", tracks: &[(Track::Move, &[(0.0, -0.45, 0.0, false), (1.0, 0.0, 0.0, true)]), APPEAR] },
    Move { name: "Pop", tracks: &[(Track::Scale, &[(0.0, 0.0, 0.0, false), (0.5, 1.18, 1.18, true), (0.78, 0.94, 0.94, true), (1.0, 1.0, 1.0, true)])] },
    Move { name: "Grow", tracks: &[(Track::Scale, &[(0.0, 0.5, 0.5, false), (1.0, 1.0, 1.0, true)]), APPEAR] },
    Move { name: "Shrink", tracks: &[(Track::Scale, &[(0.0, 1.7, 1.7, false), (1.0, 1.0, 1.0, true)]), APPEAR] },
    Move {
        name: "Drop",
        tracks: &[(
            Track::Move,
            &[
                (0.0, 0.0, -1.3, true),
                (0.45, 0.0, 0.0, false),
                (0.63, 0.0, -0.16, true),
                (0.8, 0.0, 0.0, false),
                (0.9, 0.0, -0.04, true),
                (1.0, 0.0, 0.0, false),
            ],
        )],
    },
    Move {
        name: "Spin",
        tracks: &[(Track::Turn, &[(0.0, -200.0, 0.0, false), (1.0, 0.0, 0.0, true)]), (Track::Scale, &[(0.0, 0.0, 0.0, false), (1.0, 1.0, 1.0, true)])],
    },
    Move {
        name: "Swing",
        tracks: &[(Track::Turn, &[(0.0, -38.0, 0.0, false), (0.35, 18.0, 0.0, true), (0.65, -8.0, 0.0, true), (1.0, 0.0, 0.0, true)]), APPEAR],
    },
    Move { name: "Stretch", tracks: &[(Track::Scale, &[(0.0, 0.1, 1.9, false), (0.5, 1.2, 0.82, true), (0.78, 0.95, 1.05, true), (1.0, 1.0, 1.0, true)])] },
];

/// A loop: its name, the track and the expression. `P` is the length of a round in seconds,
/// `A` the strength (1 = as shown), `S` the composition's shorter side.
const LOOPS: [(&str, Track, &str); 9] = [
    ("Float", Track::Move, "add(value, [0, Math.sin(time * 2 * Math.PI / P) * S * 0.035 * A])"),
    ("Drift", Track::Move, "add(value, [Math.sin(time * 2 * Math.PI / P) * S * 0.05 * A, Math.sin(time * 4 * Math.PI / P) * S * 0.02 * A])"),
    ("Shake", Track::Move, "wiggle(16 / P, S * 0.03 * A)"),
    ("Pulse", Track::Scale, "mul(value, 1 + 0.08 * A * Math.sin(time * 2 * Math.PI / P))"),
    (
        "Heartbeat",
        Track::Scale,
        "t = (time / P) % 1; mul(value, 1 + 0.16 * A * (Math.exp(-90 * Math.pow(t - 0.15, 2)) + 0.7 * Math.exp(-90 * Math.pow(t - 0.42, 2))))",
    ),
    ("Slow zoom", Track::Scale, "mul(value, 1 + 0.06 * A * (time - inPoint) / P)"),
    ("Sway", Track::Turn, "value + Math.sin(time * 2 * Math.PI / P) * 9 * A"),
    ("Turn", Track::Turn, "value + (time - inPoint) * 360 / P"),
    ("Blink", Track::Fade, "value * (1 - Math.min(1, 0.7 * A) * (0.5 - 0.5 * Math.cos(time * 2 * Math.PI / P)))"),
];

/// Speeds: name, the length of a move in or out, and of a loop's round, in seconds.
const SPEEDS: [(&str, f64, f64); 3] = [("Fast", 0.4, 1.0), ("Normal", 0.8, 2.0), ("Slow", 1.4, 4.0)];
const STRENGTHS: [(&str, f64); 3] = [("Soft", 0.5), ("Normal", 1.0), ("Strong", 1.8)];

#[derive(Clone, Copy, Debug, PartialEq)]
struct Choice {
    kind: Kind,
    speed: usize,
    strength: usize,
}

/// Playing what a tap made: from where it was started, and until when.
#[derive(Clone, Copy, PartialEq)]
struct Trying {
    back_to: Tick,
    until: Tick,
}

fn choice_key() -> Id {
    Id::unique("m-motion-choice")
}
fn trying_key() -> Id {
    Id::unique("m-motion-trying")
}

/// How a layer stands at `t` (0 to 1) of a move: x, y, scale x, scale y, degrees, opacity.
fn pose(tracks: &[(Track, &[Key])], t: f32) -> [f32; 6] {
    let mut out = [0.0, 0.0, 1.0, 1.0, 0.0, 1.0];
    for (track, keys) in tracks {
        let (Some(first), Some(last)) = (keys.first(), keys.last()) else { continue };
        let mut v = if t <= first.0 { (first.1, first.2) } else { (last.1, last.2) };
        for w in keys.windows(2) {
            let (a, b) = (w[0], w[1]);
            if t >= a.0 && t < b.0 {
                let x = (t - a.0) / (b.0 - a.0).max(1e-6);
                let f = match (a.3, b.3) {
                    (false, false) => x,
                    (true, true) => x * x * (3.0 - 2.0 * x),
                    (true, false) => x * x,
                    (false, true) => 1.0 - (1.0 - x) * (1.0 - x),
                };
                v = (a.1 + (b.1 - a.1) * f, a.2 + (b.2 - a.2) * f);
            }
        }
        match track {
            Track::Move => (out[0], out[1]) = v,
            Track::Scale => (out[2], out[3]) = v,
            Track::Turn => out[4] = v.0,
            Track::Fade => out[5] = v.0,
        }
    }
    out
}

/// How a loop's picture stands `t` rounds in.
fn loop_pose(i: usize, t: f32) -> [f32; 6] {
    let s = (t * std::f32::consts::TAU).sin();
    let beat = |at: f32| (-90.0 * (t.fract() - at).powi(2)).exp();
    let mut o = [0.0, 0.0, 1.0, 1.0, 0.0, 1.0];
    match i {
        0 => o[1] = s * 0.13,
        1 => (o[0], o[1]) = (s * 0.16, (2.0 * t * std::f32::consts::TAU).sin() * 0.07),
        2 => (o[0], o[1]) = ((t * 61.0).sin() * 0.07, (t * 83.0).cos() * 0.07),
        3 => (o[2], o[3]) = (1.0 + 0.16 * s, 1.0 + 0.16 * s),
        4 => {
            let k = 1.0 + 0.3 * (beat(0.15) + 0.7 * beat(0.42));
            (o[2], o[3]) = (k, k);
        }
        5 => (o[2], o[3]) = (0.8 + 0.4 * t.fract(), 0.8 + 0.4 * t.fract()),
        6 => o[4] = s * 16.0,
        7 => o[4] = t.fract() * 360.0,
        _ => o[5] = 0.55 + 0.45 * (t * std::f32::consts::TAU).cos(),
    }
    o
}

/// The panel.
pub fn body(app: &mut EffectcraftApp, ui: &mut Ui, w: f32, layer: u64, u: f32) {
    let ctx = ui.ctx().clone();
    let mut c: Choice = ctx.data(|d| d.get_temp(choice_key())).unwrap_or(Choice { kind: Kind::In, speed: 1, strength: 1 });
    let pad = 10.0 * u;
    ui.add_space(8.0 * u);
    let (r, _) = ui.allocate_exact_size(vec2(w, 40.0 * u), Sense::hover());
    let r = r.shrink2(vec2(pad, 0.0));
    let kinds = [("In", Some(Kind::In)), ("Out", Some(Kind::Out)), ("Always", Some(Kind::Loop)), ("Draw", None)];
    let drawing = Id::unique("m-motion-draw");
    let mut draw = ctx.data(|d| d.get_temp::<bool>(drawing)).unwrap_or(false);
    let on = kinds.iter().position(|k| if draw { k.1.is_none() } else { k.1 == Some(c.kind) });
    if let Some((_, kind)) = segments(app, ui, r, &kinds.map(|k| k.0), on, "mobile.motion.kind", true, u).and_then(|i| kinds.get(i)) {
        draw = kind.is_none();
        c.kind = kind.unwrap_or(c.kind);
        ctx.data_mut(|d| {
            d.insert_temp(drawing, draw);
            d.insert_temp(choice_key(), c);
        });
    }
    if draw {
        path_by_finger(app, ui, w, u);
        return;
    }
    // The move that is on the layer is marked, and its speed and strength can be changed.
    let on = found(app, layer, c.kind);
    if let Some(f) = &on {
        c = f.choice;
    }
    let on = on.map(|f| f.i);
    let shown = c;
    ui.add_space(6.0 * u);
    let (r, _) = ui.allocate_exact_size(vec2(w, 34.0 * u), Sense::hover());
    let r = r.shrink2(vec2(pad, 0.0));
    let half = (r.width() - 8.0 * u) / 2.0;
    let speeds = Rect::from_min_size(r.min, vec2(half, r.height()));
    let strengths = Rect::from_min_size(pos2(r.max.x - half, r.min.y), speeds.size());
    if let Some(i) = segments(app, ui, speeds, &SPEEDS.map(|s| s.0), Some(c.speed), "mobile.motion.speed", false, u) {
        c.speed = i;
    }
    if let Some(i) = segments(app, ui, strengths, &STRENGTHS.map(|s| s.0), Some(c.strength), "mobile.motion.strength", false, u) {
        c.strength = i;
    }
    ui.add_space(4.0 * u);
    ctx.data_mut(|d| d.insert_temp(choice_key(), c));

    // The moves, each shown by a small picture that makes it.
    let names: Vec<&str> = match c.kind {
        Kind::Loop => LOOPS.iter().map(|l| l.0).collect(),
        _ => MOVES.iter().map(|m| m.name).collect(),
    };
    let gap = 7.0 * u;
    let room = w - 2.0 * pad;
    let cols = (((room + gap) / (76.0 * u + gap)).floor() as usize).clamp(3, 8);
    let cw = (room - gap * (cols - 1) as f32) / cols as f32;
    let h = 78.0 * u;
    let t = app.tokens;
    let now = ctx.input(|i| i.time) as f32;
    let mut hit = if c != shown { on.map(Some) } else { None };
    let n = names.len() + 1;
    for row in 0..n.div_ceil(cols) {
        let (line, _) = ui.allocate_exact_size(vec2(w, h + gap), Sense::hover());
        if !ui.is_rect_visible(line) {
            continue;
        }
        for col in 0..cols {
            let i = row * cols + col;
            if i >= n {
                break;
            }
            let r = Rect::from_min_size(pos2(line.min.x + pad + col as f32 * (cw + gap), line.min.y + gap / 2.0), vec2(cw, h));
            let (id, name) = match i.checked_sub(1) {
                None => ("mobile.motion.none".to_string(), "None"),
                Some(k) => (format!("mobile.motion.{k}"), names[k]),
            };
            let resp = kit::tap(app, ui, r, &id, name);
            ui.painter().rect_filled(r, 10.0 * u, if resp.is_pointer_button_down_on() { t.pressed } else { t.hover });
            let stage = Rect::from_min_max(r.min + vec2(4.0 * u, 4.0 * u), pos2(r.max.x - 4.0 * u, r.max.y - 22.0 * u));
            match i.checked_sub(1) {
                None => {
                    let c = stage.center();
                    ui.painter().circle_stroke(c, 12.0 * u, Stroke::new(2.0 * u, t.text_dim));
                    let d = vec2(8.4, 8.4) * u;
                    ui.painter().line_segment([c - d, c + d], Stroke::new(2.0 * u, t.text_dim));
                }
                Some(k) => {
                    // A round of the picture: the move, then a rest.
                    let p = match c.kind {
                        Kind::Loop => loop_pose(k, now / SPEEDS[c.speed].2 as f32),
                        kind => {
                            let long = SPEEDS[c.speed].1 as f32;
                            let x = (now % (long + 0.9)) / long;
                            pose(MOVES[k].tracks, if kind == Kind::In { x } else { 1.0 - x }.clamp(0.0, 1.0))
                        }
                    };
                    figure(ui, stage, p, t.accent, u);
                }
            }
            let lit = i > 0 && on == i.checked_sub(1);
            if lit {
                ui.painter().rect_stroke(r, 10.0 * u, Stroke::new(2.0 * u, t.accent), StrokeKind::Inside);
            }
            let ink = if lit { t.accent } else { t.text };
            widgets::text_fit(ui.painter(), pos2(r.center().x, r.max.y - 12.0 * u), Align2::CENTER_CENTER, name, Tokens::medium(11.5), cw - 6.0 * u, ink);
            if resp.clicked() {
                hit = Some(i.checked_sub(1));
            }
        }
    }
    ctx.request_repaint_after(std::time::Duration::from_millis(33));
    if let Some(i) = hit {
        apply(app, &ctx, layer, c, i);
    }
}

/// How fast the composition runs while the finger draws: the name and percent.
const PACES: [(&str, f64); 3] = [("As it plays", 100.0), ("Half speed", 50.0), ("Quarter speed", 25.0)];
/// How much of the finger's shaking is taken out: the name and pixels.
const SMOOTH: [(&str, f64); 3] = [("Exact", 1.0), ("Smooth", 8.0), ("Very smooth", 24.0)];

/// Move the layer by drawing: the finger's way over the picture, with its speed, becomes the
/// layer's position keyframes.
fn path_by_finger(app: &mut EffectcraftApp, ui: &mut Ui, w: f32, u: f32) {
    let pad = 10.0 * u;
    let tools = &app.ui.anim_tools;
    let (pace, smooth, armed) = (tools.sketch_speed, tools.sketch_smoothing, tools.sketch_armed);
    crate::mobile_panels::note(app, ui, w, "The layer follows your finger over the picture, as fast as you draw, from the time you are at.", u);
    for (list, is, id) in [(PACES, pace, "mobile.motion.pace"), (SMOOTH, smooth, "mobile.motion.smooth")] {
        ui.add_space(6.0 * u);
        let (r, _) = ui.allocate_exact_size(vec2(w, 36.0 * u), Sense::hover());
        let on = list.iter().position(|p| (p.1 - is).abs() < 0.5);
        if let Some((_, v)) = segments(app, ui, r.shrink2(vec2(pad, 0.0)), &list.map(|p| p.0), on, id, false, u).and_then(|i| list.get(i)) {
            let tools = &mut app.ui.anim_tools;
            *(if id.ends_with("pace") { &mut tools.sketch_speed } else { &mut tools.sketch_smoothing }) = *v;
        }
    }
    ui.add_space(4.0 * u);
    let (label, kind) = if armed { ("Stop", kit::Btn::Secondary) } else { ("Start drawing", kit::Btn::Primary) };
    if crate::mobile_panels::wide_button(app, ui, w, "motion.draw", label, kind, u) {
        app.stop();
        app.ui.anim_tools.sketch_background = true;
        app.ui.anim_tools.sketch_armed = !armed;
        app.ui.status = if armed { String::new() } else { "Now drag on the picture".into() };
    }
}

/// The small picture: a card in the stage's middle, moved, turned and faded as in `p`.
fn figure(ui: &Ui, stage: Rect, p: [f32; 6], color: Color32, u: f32) {
    let clip = ui.painter().with_clip_rect(stage.intersect(ui.clip_rect()));
    let c = stage.center() + vec2(p[0], p[1]) * stage.height();
    let (s, k) = p[4].to_radians().sin_cos();
    let half = vec2(11.0 * p[2], 11.0 * p[3]) * u;
    let at = |x: f32, y: f32| c + vec2(x * half.x * k - y * half.y * s, x * half.x * s + y * half.y * k);
    let color = color.gamma_multiply(p[5].clamp(0.0, 1.0));
    clip.add(egui::Shape::convex_polygon(vec![at(-1.0, -1.0), at(1.0, -1.0), at(1.0, 1.0), at(-1.0, 1.0)], color, Stroke::NONE));
}

/// Choices side by side of which one is on.
#[allow(clippy::too_many_arguments)]
fn segments(app: &mut EffectcraftApp, ui: &mut Ui, r: Rect, names: &[&str], on: Option<usize>, id: &str, big: bool, u: f32) -> Option<usize> {
    let t = app.tokens;
    let mut hit = None;
    ui.painter().rect_filled(r, 9.0 * u, t.field_bg);
    let w = r.width() / names.len().max(1) as f32;
    for (i, name) in names.iter().enumerate() {
        let c = Rect::from_min_size(pos2(r.min.x + w * i as f32, r.min.y), vec2(w, r.height()));
        let resp = kit::tap(app, ui, c, &format!("{id}.{i}"), name);
        let on = on == Some(i);
        let inner = c.shrink(2.5 * u);
        if on {
            ui.painter().rect_filled(inner, 7.0 * u, if big { t.accent } else { t.pressed });
            if !big {
                ui.painter().rect_stroke(inner, 7.0 * u, Stroke::new(1.2 * u, t.accent), StrokeKind::Inside);
            }
        }
        let col = match (on, big) {
            (true, true) => kit::ON_ACCENT,
            (true, false) => t.text,
            _ => t.text_dim,
        };
        widgets::text_fit(ui.painter(), c.center(), Align2::CENTER_CENTER, name, Tokens::semibold(if big { 13.5 } else { 12.0 }), w - 6.0 * u, col);
        if resp.clicked() {
            hit = Some(i);
        }
    }
    hit
}

fn label(kind: Kind, name: &str) -> String {
    match kind {
        Kind::In => format!("Motion in: {name}"),
        Kind::Out => format!("Motion out: {name}"),
        Kind::Loop => format!("Motion: {name}"),
    }
}

/// Put move `i` on the layer (`None`: take it off again) as one undo step, then play it. When
/// several layers are selected with it, they all get it.
fn apply(app: &mut EffectcraftApp, ctx: &egui::Context, layer: u64, c: Choice, i: Option<usize>) {
    app.stop();
    ctx.data_mut(|d| d.remove::<Trying>(trying_key()));
    // Trying one after another replaces the last one.
    let ours = |label: &str| match c.kind {
        Kind::In => label.starts_with("Motion in: "),
        Kind::Out => label.starts_with("Motion out: "),
        Kind::Loop => label.starts_with("Motion: "),
    };
    let sel = &app.session.state.selected_layers;
    let layers: Vec<u64> = if sel.contains(&LayerId(layer)) { sel.iter().map(|l| l.0).collect() } else { vec![layer] };
    let last: Option<(Vec<u64>, Kind)> = ctx.data(|d| d.get_temp(Id::unique("m-motion-last")));
    if last.is_some_and(|l| l == (layers.clone(), c.kind)) && app.session.history.undo.last().is_some_and(|(l, _)| ours(l)) {
        crate::mobile_props::exec(app, "edit.undo", json!({}));
    }
    let mut all: Option<Plan> = None;
    for id in &layers {
        let old = found(app, *id, c.kind);
        let Some(p) = plan(app, *id, c, i, old) else { continue };
        all = Some(match all.take() {
            None => p,
            Some(mut a) => {
                a.steps.extend(p.steps);
                Plan { steps: a.steps, from: a.from.min(p.from), to: a.to.max(p.to) }
            }
        });
    }
    let Some(plan) = all else { return };
    if !plan.steps.is_empty() {
        if !batch(app, plan.steps, &label(c.kind, name_of(c.kind, i))) {
            return;
        }
        ctx.data_mut(|d| d.insert_temp(Id::unique("m-motion-last"), (layers, c.kind)));
    }
    if i.is_none() {
        return;
    }
    let back_to = app.session.time();
    ctx.data_mut(|d| d.insert_temp(trying_key(), Trying { back_to, until: plan.to }));
    app.session.set_time(plan.from);
    app.toggle_play(app.now);
}

fn name_of(kind: Kind, i: Option<usize>) -> &'static str {
    match (i, kind) {
        (None, _) => "None",
        (Some(i), Kind::Loop) => LOOPS.get(i).map_or("", |l| l.0),
        (Some(i), _) => MOVES.get(i).map_or("", |m| m.name),
    }
}

/// Run `steps` as one undo step, without moving the playhead.
fn batch(app: &mut EffectcraftApp, steps: Vec<(&'static str, Json)>, label: &str) -> bool {
    let steps: Vec<Json> = steps.into_iter().map(|(id, p)| json!({"command": id, "params": p})).collect();
    let was = app.session.time();
    let done = crate::mobile_props::exec(app, "engine.batch", json!({"steps": steps, "label": label}));
    app.session.set_time(was);
    done
}

/// The moves in and out that are on `layers`, noted before their ends are changed.
pub fn ends(app: &EffectcraftApp, layers: &[u64]) -> Vec<(u64, Found)> {
    layers.iter().flat_map(|l| [Kind::In, Kind::Out].into_iter().filter_map(|k| found(app, *l, k).map(|f| (*l, f)))).collect()
}

/// After a trim: the moves noted by `ends` go to where their layers begin and end now.
pub fn keep_ends(app: &mut EffectcraftApp, before: Vec<(u64, Found)>) {
    for (layer, f) in before {
        if found(app, layer, f.choice.kind).is_some_and(|n| n.i == f.i) {
            continue;
        }
        let (c, i) = (f.choice, Some(f.i));
        if let Some(p) = plan(app, layer, c, i, Some(f)) {
            batch(app, p.steps, &label(c.kind, name_of(c.kind, i)));
        }
    }
}

/// Each frame: end the playing that a tap here started, where it began.
pub fn follow(app: &mut EffectcraftApp, ctx: &egui::Context) {
    let Some(t) = ctx.data(|d| d.get_temp::<Trying>(trying_key())) else { return };
    let playing = app.playback.playing;
    if playing && app.session.time() < t.until {
        return;
    }
    ctx.data_mut(|d| d.remove::<Trying>(trying_key()));
    if playing {
        app.stop();
        app.session.set_time(t.back_to);
    }
}

struct Plan {
    steps: Vec<(&'static str, Json)>,
    /// Composition times to play.
    from: Tick,
    to: Tick,
}

/// Where a move in or out lies: its start in composition seconds, and its length. Never more
/// than half of the layer.
fn stretch(comp: &Comp, l: &Layer, c: Choice) -> Option<(f64, f64)> {
    let (a, b) = (l.in_point.max(Tick::ZERO).seconds(), l.out_point.min(comp.duration).seconds());
    let long = SPEEDS.get(c.speed)?.1.min((b - a) / 2.0).max(comp.frame_duration().seconds() * 2.0);
    Some((if c.kind == Kind::In { a } else { b - long }, long))
}

fn in_layer(l: &Layer, comp_secs: f64) -> f64 {
    l.layer_time(Tick::from_seconds_f64(comp_secs)).seconds()
}

/// The keyframes of a move in or out for this layer, track by track: layer time, value, eased.
/// They end at the look the layer has at rest: where `old`, the move they replace, rests, or
/// where they rest themselves. `None` when the layer lacks one of the properties.
fn keys_of(comp: &Comp, l: &Layer, c: Choice, m: &Move, old: Option<&Found>) -> Option<Vec<(Track, Vec<(f64, Vec<f64>, bool)>)>> {
    let short = f64::from(comp.width.min(comp.height));
    let (_, amount) = STRENGTHS.get(c.strength).copied()?;
    let (start, long) = stretch(comp, l, c)?;
    let frame = comp.frame_duration().seconds();
    let resting = in_layer(l, if c.kind == Kind::In { start + long } else { start });
    let mut out = Vec::new();
    for (track, keys) in m.tracks {
        let p = l.props.prop(track.path())?;
        let at = old.and_then(|f| f.rest(*track)).unwrap_or(resting);
        let base = p.value_at(Tick::from_seconds_f64(at)).components();
        let rest = track.rest();
        let mut list: Vec<Key> = keys.to_vec();
        if c.kind == Kind::Out {
            list = list.iter().rev().map(|k| (1.0 - k.0, k.1, k.2, k.3)).collect();
        }
        let made = list.iter().map(|k| {
            // Strength stretches the distance from the resting look; what vanishes still vanishes.
            let grow = |v: f32, r: f32| {
                let far = f64::from(v - r);
                f64::from(r) + if *track == Track::Fade || v == 0.0 && r == 1.0 { far } else { far * amount }
            };
            let (x, y) = (grow(k.1, rest.0), grow(k.2, rest.1));
            let value: Vec<f64> = base
                .iter()
                .enumerate()
                .map(|(d, v)| match (track, d) {
                    (Track::Move, 0) => v + x * short,
                    (Track::Move, 1) => v + y * short,
                    (Track::Move, _) => *v,
                    (Track::Turn, _) => v + x,
                    (Track::Scale, 1) => v * y.max(0.0),
                    (Track::Scale | Track::Fade, _) => v * x.max(0.0),
                })
                .collect();
            // On whole frames, where the engine puts them.
            let at = ((start + long * f64::from(k.0)) / frame).round() * frame;
            (in_layer(l, at), value, k.3)
        });
        out.push((*track, made.collect()));
    }
    Some(out)
}

/// The expression of loop `i`.
fn loop_text(comp: &Comp, l: &Layer, c: Choice, i: usize) -> Option<(Track, String)> {
    let (_, track, text) = LOOPS.get(i)?;
    let (_, amount) = STRENGTHS.get(c.strength)?;
    let (_, _, round) = SPEEDS.get(c.speed)?;
    let three = l.props.prop(track.path())?.value_at(Tick::ZERO).components().len() > 2;
    let text = if three && *track == Track::Move { text.replace(" * A])", " * A, 0])") } else { (*text).to_string() };
    Some((*track, format!("P = {round}; A = {amount}; S = {}; {text}", comp.width.min(comp.height))))
}

/// Keyframe times count as the same within this many seconds.
const NEAR: f64 = 0.004;

impl Found {
    /// When (in layer time) the layer is at rest with this move, on `track`.
    fn rest(&self, track: Track) -> Option<f64> {
        let times = &self.keys.iter().find(|k| k.0 == track)?.1;
        if self.choice.kind == Kind::In { times.last() } else { times.first() }.copied()
    }
}

/// The ready move that is on a layer now, if there is one.
fn found(app: &EffectcraftApp, layer: u64, kind: Kind) -> Option<Found> {
    let comp = app.session.active_comp()?;
    let l = comp.layer(LayerId(layer))?;
    let mut best: Option<(usize, Found)> = None;
    for (speed, strength) in [1, 0, 2].into_iter().flat_map(|a| [1, 0, 2].into_iter().map(move |b| (a, b))) {
        let choice = Choice { kind, speed, strength };
        if kind == Kind::Loop {
            let at = |i: &usize| {
                loop_text(comp, l, choice, *i)
                    .is_some_and(|(track, text)| l.props.prop(track.path()).and_then(|p| p.expr.as_ref()).is_some_and(|e| e.text == text))
            };
            if let Some(i) = (0..LOOPS.len()).find(at) {
                return Some(Found { choice, i, keys: Vec::new() });
            }
            continue;
        }
        for (i, m) in MOVES.iter().enumerate() {
            if !m.tracks.iter().all(|t| l.props.prop(t.0.path()).is_some_and(|p| p.keys.len() >= t.1.len())) {
                continue;
            }
            let Some(keys) = keys_of(comp, l, choice, m, None) else { continue };
            let is_there = |track: Track, at: f64, v: &[f64]| {
                l.props.prop(track.path()).is_some_and(|p| {
                    p.keys
                        .iter()
                        .any(|k| (k.time.seconds() - at).abs() < NEAR && k.value.components().iter().zip(v).all(|(a, b)| (a - b).abs() < 0.02 + b.abs() * 1e-4))
                })
            };
            if !keys.iter().all(|(track, list)| list.iter().all(|(at, v, _)| is_there(*track, *at, v))) {
                continue;
            }
            // A slide also fades: the move that explains the most keyframes is the one.
            let n = keys.iter().map(|k| k.1.len()).sum();
            if best.as_ref().is_none_or(|b| n > b.0) {
                let keys = keys.into_iter().map(|(t, list)| (t, list.into_iter().map(|k| k.0).collect())).collect();
                best = Some((n, Found { choice, i, keys }));
            }
        }
    }
    best.map(|b| b.1)
}

/// The steps that take keyframes at `times` off again; the value at rest stays.
fn take_off(l: &Layer, kind: Kind, track: Track, times: &[f64], steps: &mut Vec<(&'static str, Json)>) {
    let Some(p) = l.props.prop(track.path()) else { return };
    let mine = |t: f64| times.iter().any(|m| (m - t).abs() < NEAR);
    let inside: Vec<&effectcraft_engine::project::Keyframe> = p.keys.iter().filter(|k| mine(k.time.seconds())).collect();
    let Some(rest) = (if kind == Kind::In { inside.last() } else { inside.first() }) else { return };
    if inside.len() == p.keys.len() {
        steps.push(("prop.toggleAnimation", json!({"layer": l.id.0, "path": track.path(), "value": false})));
        steps.push(("prop.set", json!({"layer": l.id.0, "path": track.path(), "value": shape(rest.value.components())})));
        return;
    }
    // The resting keyframe is needed only when the ones left over say something else.
    let mut others = p.keys.iter().filter(|k| !mine(k.time.seconds()));
    let next = if kind == Kind::In { others.find(|k| k.time > rest.time) } else { others.rfind(|k| k.time < rest.time) };
    let spare = next.is_some_and(|n| n.value == rest.value);
    let gone = inside.iter().filter(|k| spare || k.time != rest.time);
    let keys: Vec<Json> = gone.map(|k| json!({"layer": l.id.0, "prop": p.uid, "time": k.time.seconds()})).collect();
    if !keys.is_empty() {
        steps.push(("keys.select", json!({"keys": keys})));
        steps.push(("keys.delete", json!({})));
    }
}

/// What to do to put move `i` on a layer in place of `old`, the ready move it has now.
fn plan(app: &mut EffectcraftApp, layer: u64, c: Choice, i: Option<usize>, old: Option<Found>) -> Option<Plan> {
    let comp = app.session.active_comp()?;
    let l = comp.layer(LayerId(layer))?;
    let (a, b) = (l.in_point.max(Tick::ZERO), l.out_point.min(comp.duration));
    let mut steps: Vec<(&'static str, Json)> = Vec::new();
    if l.props.prop(Track::Scale.path()).is_none() {
        app.ui.status = "This layer has nothing to move".into();
        return None;
    }
    if c.kind == Kind::Loop {
        for track in Track::ALL {
            if l.props.prop(track.path()).is_some_and(|p| p.expr.is_some()) {
                steps.push(("prop.setExpression", json!({"layer": layer, "path": track.path(), "expression": ""})));
            }
        }
        if let Some((track, text)) = i.and_then(|i| loop_text(comp, l, c, i)) {
            steps.push(("prop.setExpression", json!({"layer": layer, "path": track.path(), "expression": text})));
        }
        let from = app.session.time().clamp(a, b);
        let end = from + Tick::from_seconds_f64((SPEEDS.get(c.speed)?.2 * 2.0).min(5.0));
        return Some(Plan { steps, from, to: end.min(b) });
    }
    if let Some(f) = &old {
        for (track, times) in &f.keys {
            take_off(l, c.kind, *track, times, &mut steps);
        }
    }
    let Some(i) = i else {
        if old.is_none() {
            // Not one of ours as it stands: whatever moves at this end of the layer.
            let window = SPEEDS.iter().fold(0.0f64, |m, s| m.max(s.1)).min((b - a).seconds() / 2.0);
            let (from, to) = if c.kind == Kind::In { (a.seconds(), a.seconds() + window) } else { (b.seconds() - window, b.seconds()) };
            let (from, to) = (in_layer(l, from) - NEAR, in_layer(l, to) + NEAR);
            for track in Track::ALL {
                let Some(p) = l.props.prop(track.path()) else { continue };
                let inside: Vec<f64> = p.keys.iter().map(|k| k.time.seconds()).filter(|t| (from..=to).contains(t)).collect();
                take_off(l, c.kind, track, &inside, &mut steps);
            }
        }
        return Some(Plan { steps, from: a, to: a });
    };
    let Some(keys) = keys_of(comp, l, c, MOVES.get(i)?, old.as_ref()) else {
        app.ui.status = "This layer's position has separate X and Y, so ready moves can't use it".into();
        return None;
    };
    for (track, list) in keys {
        let influence = if list.len() == 2 { 75.0 } else { 40.0 };
        for (at, value, eased) in list {
            steps.push(("prop.addKey", json!({"layer": layer, "path": track.path(), "time": at, "value": shape(value)})));
            if eased {
                for side in ["in", "out"] {
                    let p = json!({"layer": layer, "path": track.path(), "time": at, "side": side, "speed": 0.0, "influence": influence});
                    steps.push(("keys.setEase", p));
                }
            }
        }
    }
    let (start, long) = stretch(comp, l, c)?;
    let frame = comp.frame_duration();
    let from = Tick::from_seconds_f64((start - 0.25).max(a.seconds()));
    let to = Tick::from_seconds_f64(start + long + 0.4).min(b - frame).max(from + frame);
    Some(Plan { steps, from, to })
}

/// One number, or the list of them.
fn shape(v: Vec<f64>) -> Json {
    match v.as_slice() {
        [one] => json!(one),
        _ => json!(v),
    }
}

/// The bar's icon for this tool.
pub const ICON: Icon = Icon::Motion;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_move_ends_at_the_layers_own_look() {
        for m in &MOVES {
            assert_eq!(pose(m.tracks, 1.0), [0.0, 0.0, 1.0, 1.0, 0.0, 1.0], "{}", m.name);
            assert_ne!(pose(m.tracks, 0.0), pose(m.tracks, 1.0), "{}", m.name);
        }
    }
}

//! The phone taps with a finger, not a mouse: egui-winit sends Touch events, then a pointer press
//! and release, and `PointerGone` as soon as the finger lifts (there is no hover on a touch
//! screen). These tests use that event sequence, so they catch controls that only work for a mouse.
use effectcraft_engine::Session;
use effectcraft_engine::project::{ItemId, Layer};
use effectcraft_ui_egui::EffectcraftApp;
use egui::{Event, Pos2, Rect, TouchDeviceId, TouchId, TouchPhase, pos2, vec2};
use egui_kittest::Harness;
use serde_json::json;

const W: f32 = 400.0;
const H: f32 = 860.0;
type App = Harness<'static, EffectcraftApp>;

fn session() -> Session {
    let mut s = Session::default();
    let main = s.execute("comp.new", json!({"name": "Main Comp", "width": 1080, "height": 1920, "duration": 8})).unwrap()["comp"].as_u64().unwrap();
    s.state.open_comps = vec![ItemId(main)];
    s.state.active_comp = Some(ItemId(main));
    s.execute("layer.newSolid", json!({"name": "Back", "color": "#1a1f4d"})).unwrap();
    s.execute("layer.newShape", json!({"kind": "star", "name": "Star"})).unwrap();
    s.execute("layer.newText", json!({"text": "Hello", "name": "Words"})).unwrap();
    s.execute("edit.deselectAll", json!({})).unwrap();
    s
}

fn phone() -> App {
    crate::shared_folder();
    let mut h =
        Harness::builder().with_size(vec2(W, H)).with_step_dt(1.0 / 60.0).with_context_setup(effectcraft_ui_egui::framework::install_headless).build_eframe(
            move |_| {
                let mut app = EffectcraftApp::new(session());
                app.ui.start_screen = false;
                app
            },
        );
    h.run_steps(10);
    h
}

fn find(h: &App, id: &str) -> Option<Rect> {
    h.state()
        .auto
        .previous
        .iter()
        .chain(h.state().auto.elements.iter())
        .find(|e| e.id == id)
        .map(|e| Rect::from_min_size(pos2(e.rect[0], e.rect[1]), vec2(e.rect[2], e.rect[3])))
}

fn touch(h: &mut App, finger: u64, phase: TouchPhase, pos: Pos2) {
    h.event(Event::Touch { device_id: TouchDeviceId(0), id: TouchId(finger), phase, pos, force: None });
}

fn press(h: &mut App, pos: Pos2, pressed: bool) {
    h.event(Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() });
}

fn drag(h: &mut App, from: Pos2, to: Pos2) {
    touch(h, 0, TouchPhase::Start, from);
    h.event(Event::PointerMoved(from));
    press(h, from, true);
    h.step();
    for i in 1..=8 {
        let p = from + (to - from) * (i as f32 / 8.0);
        touch(h, 0, TouchPhase::Move, p);
        h.event(Event::PointerMoved(p));
        h.step();
    }
    // Rest before lifting, so nothing glides on.
    h.run_steps(8);
    touch(h, 0, TouchPhase::End, to);
    press(h, to, false);
    h.event(Event::PointerGone);
    h.step();
    h.run_steps(6);
}

fn tap(h: &mut App, id: &str) {
    let r = find(h, id).unwrap_or_else(|| panic!("{id} is not on screen"));
    tap_at(h, r.center());
}

fn tap_at(h: &mut App, p: Pos2) {
    touch(h, 0, TouchPhase::Start, p);
    h.event(Event::PointerMoved(p));
    press(h, p, true);
    h.step();
    h.step();
    touch(h, 0, TouchPhase::End, p);
    press(h, p, false);
    h.event(Event::PointerGone);
    h.step();
    h.run_steps(8);
}

fn layer(h: &App, name: &str) -> Layer {
    h.state().session.active_comp().unwrap().layer_by_name(name).unwrap().clone()
}

fn names(h: &App) -> Vec<String> {
    h.state().session.active_comp().unwrap().layers.iter().map(|l| l.name.clone()).collect()
}

fn head_x(h: &App) -> f32 {
    find(h, "mobile.timeline.playhead").expect("the playhead").center().x
}

/// The layer's name on the left of the timeline.
fn row(h: &App, name: &str) -> Rect {
    let id = layer(h, name).id.0;
    find(h, &format!("mobile.layer.row.{id}")).unwrap_or_else(|| panic!("no row for {name}"))
}

#[test]
fn a_finger_on_the_ruler_scrubs_and_the_playhead_stays() {
    let mut h = phone();
    let x = head_x(&h);
    let tl = find(&h, "mobile.timeline").unwrap();
    let y = tl.min.y + 14.0;
    drag(&mut h, pos2(350.0, y), pos2(250.0, y));
    let t = h.state().session.time().seconds();
    assert!(t > 0.2, "sliding the ruler left goes forward in time: {t}");
    assert_eq!(head_x(&h), x, "the playhead stands still, the time moves under it");
    drag(&mut h, pos2(250.0, y), pos2(390.0, y));
    assert!(h.state().session.time().seconds() < t);
}

#[test]
fn tapping_a_layer_selects_it_and_empty_space_lets_go() {
    let mut h = phone();
    let id = layer(&h, "Star").id;
    let r = row(&h, "Star");
    tap_at(&mut h, r.center());
    assert_eq!(h.state().session.state.selected_layers, vec![id]);
    let tl = find(&h, "mobile.timeline").unwrap();
    tap_at(&mut h, pos2(300.0, tl.max.y - 8.0));
    assert!(h.state().session.state.selected_layers.is_empty());
}

#[test]
fn a_selected_layer_moves_and_trims_in_one_undo_step() {
    let mut h = phone();
    let r = row(&h, "Star");
    tap_at(&mut h, r.center());
    let undos = |h: &App| h.state().session.history.undo.len();
    let n = undos(&h);
    let start = layer(&h, "Star").in_point.seconds();
    let y = row(&h, "Star").center().y;
    drag(&mut h, pos2(250.0, y), pos2(310.0, y));
    let moved = layer(&h, "Star").in_point.seconds();
    assert!(moved > start + 0.1, "{start} -> {moved}");
    assert_eq!(undos(&h), n + 1);
    // The left edge trims: the start moves, the end stays.
    let out = layer(&h, "Star").out_point.seconds();
    let edge = find(&h, &format!("mobile.layer.trimIn.{}", layer(&h, "Star").id.0)).expect("the trim handle");
    drag(&mut h, edge.center(), edge.center() + vec2(60.0, 0.0));
    let l = layer(&h, "Star");
    assert!(l.in_point.seconds() > moved + 0.1 && (l.out_point.seconds() - out).abs() < 1e-6, "{moved} -> {:?}", l.in_point);
    assert_eq!(undos(&h), n + 2);
}

#[test]
fn an_unselected_layer_does_not_move_by_accident() {
    let mut h = phone();
    let before = layer(&h, "Star").in_point;
    let y = row(&h, "Star").center().y;
    drag(&mut h, pos2(330.0, y), pos2(230.0, y));
    assert_eq!(layer(&h, "Star").in_point, before);
    assert!(h.state().session.time().seconds() > 0.0, "it scrubs instead");
}

#[test]
fn holding_a_name_picks_the_layer_up() {
    let mut h = phone();
    assert_eq!(names(&h), ["Words", "Star", "Back"]);
    let from = row(&h, "Words").center();
    let to = pos2(from.x, row(&h, "Back").max.y + 4.0);
    // Hold, then drag.
    touch(&mut h, 0, TouchPhase::Start, from);
    h.event(Event::PointerMoved(from));
    press(&mut h, from, true);
    h.run_steps(40);
    for i in 1..=8 {
        let p = from + (to - from) * (i as f32 / 8.0);
        touch(&mut h, 0, TouchPhase::Move, p);
        h.event(Event::PointerMoved(p));
        h.step();
    }
    touch(&mut h, 0, TouchPhase::End, to);
    press(&mut h, to, false);
    h.event(Event::PointerGone);
    h.run_steps(8);
    assert_eq!(names(&h), ["Star", "Back", "Words"]);
}

#[test]
fn two_fingers_zoom_the_timeline() {
    let mut h = phone();
    let tl = find(&h, "mobile.timeline").unwrap();
    let y = tl.max.y - 60.0;
    // How far apart two keyframes are drawn is the zoom.
    let id = layer(&h, "Star").id.0;
    for t in [0.0, 1.0] {
        h.state_mut().session.execute("prop.addKey", json!({"layer": id, "path": "transform/opacity", "time": t, "value": t * 50.0})).unwrap();
    }
    h.run_steps(3);
    let uid = layer(&h, "Star").props.prop("transform/opacity").unwrap().uid;
    let key = |h: &App, i: usize| find(h, &format!("mobile.key.{id}.{uid}.{i}")).expect("a keyframe").center().x;
    tap(&mut h, &format!("mobile.layer.open.{id}"));
    let w0 = key(&h, 1) - key(&h, 0);
    let (a, b) = (pos2(200.0, y), pos2(260.0, y));
    touch(&mut h, 0, TouchPhase::Start, a);
    h.event(Event::PointerMoved(a));
    press(&mut h, a, true);
    h.step();
    touch(&mut h, 1, TouchPhase::Start, b);
    h.step();
    let time = h.state().session.time();
    for i in 1..=8 {
        let d = i as f32 * 8.0;
        touch(&mut h, 0, TouchPhase::Move, a - vec2(d, 0.0));
        touch(&mut h, 1, TouchPhase::Move, b + vec2(d, 0.0));
        h.step();
    }
    touch(&mut h, 1, TouchPhase::End, b);
    touch(&mut h, 0, TouchPhase::End, a);
    press(&mut h, a, false);
    h.event(Event::PointerGone);
    h.run_steps(8);
    assert!(h.state().session.time() == time, "pinching does not scrub");
    let w1 = key(&h, 1) - key(&h, 0);
    assert!(w1 > w0 * 1.5, "{w0} -> {w1}");
}

#[test]
fn lists_scroll_by_dragging_and_do_not_press_what_is_under_the_finger() {
    let mut h = phone();
    let r = row(&h, "Star");
    tap_at(&mut h, r.center());
    tap(&mut h, "mobile.dock.effects");
    tap(&mut h, "mobile.fx.add");
    let first = find(&h, "mobile.fx.add.ec.blur.gaussian").expect("the first effects").min.y;
    let p = find(&h, "mobile.fx.add.ec.blur.gaussian").unwrap().center();
    drag(&mut h, p, p - vec2(0.0, 120.0));
    let now = find(&h, "mobile.fx.add.ec.blur.gaussian").map_or(-1.0, |r| r.min.y);
    assert!(now < first - 60.0, "the list slid: {first} -> {now}");
    assert_eq!(layer(&h, "Star").effects().map_or(0, |g| g.groups().count()), 0, "and nothing was added");
}

#[test]
fn a_finger_on_the_picture_moves_the_selected_layer() {
    let mut h = phone();
    let r = row(&h, "Star");
    tap_at(&mut h, r.center());
    let pos = |h: &App| layer(h, "Star").props.prop("transform/position").unwrap().value.components();
    let before = pos(&h);
    let c = find(&h, "panel.Composition").unwrap().center();
    drag(&mut h, c, c + vec2(40.0, 30.0));
    let after = pos(&h);
    assert!(after[0] > before[0] + 20.0 && after[1] > before[1] + 20.0, "{before:?} -> {after:?}");
}

#[test]
fn the_strip_over_a_tool_moves_in_time_and_catches_keyframes() {
    let mut h = phone();
    let id = layer(&h, "Star").id.0;
    let s = &mut h.state_mut().session;
    s.execute("prop.addKey", json!({"layer": id, "path": "transform/rotation", "time": 4.0, "value": 90.0})).unwrap();
    s.execute("layer.select", json!({"layers": [id]})).unwrap();
    h.run_steps(4);
    tap(&mut h, "mobile.dock.transform");
    let strip = find(&h, "mobile.strip").expect("the strip shows while a tool is open");
    let undo = h.state().session.history.undo.len();
    drag(&mut h, strip.center() - vec2(150.0, 0.0), strip.center() + vec2(80.0, 0.0));
    let t = h.state().session.time().seconds();
    assert!(t > 4.5 && t < 7.0, "a drag to the right part of 8 seconds went to {t}");
    // The keyframe is in the middle; a finger lands beside it.
    tap_at(&mut h, strip.center() + vec2(5.0, 0.0));
    let t = h.state().session.time().seconds();
    assert!((t - 4.0).abs() < 0.02, "it catches the keyframe at 4 seconds, not {t}");
    assert_eq!(h.state().session.history.undo.len(), undo, "looking around changes nothing");
}

#[test]
fn a_layer_follows_the_path_a_finger_draws() {
    let mut h = phone();
    let id = layer(&h, "Star").id.0;
    h.state_mut().session.execute("layer.select", json!({"layers": [id]})).unwrap();
    h.run_steps(4);
    for b in ["mobile.dock.motion", "mobile.motion.kind.3", "mobile.motion.draw"] {
        tap(&mut h, b);
    }
    let c = find(&h, "panel.Composition").unwrap().center();
    drag(&mut h, c - vec2(50.0, 40.0), c + vec2(50.0, 60.0));
    let star = layer(&h, "Star");
    let p = star.props.prop("transform/position").unwrap();
    assert!(p.keys.len() > 1, "{} keyframes", p.keys.len());
    let (a, b) = (p.keys.first().unwrap().value.as_vec2(), p.keys.last().unwrap().value.as_vec2());
    assert!(b[0] > a[0] + 100.0 && b[1] > a[1] + 100.0, "from {a:?} to {b:?}");
    // The next drag is an ordinary one.
    assert!(!h.state().ui.anim_tools.sketch_armed);
}

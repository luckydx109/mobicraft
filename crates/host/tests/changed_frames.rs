//! After an edit the preview keeps the frames `changed_frames` doesn't name: each of them must
//! render exactly as before the edit, and a small edit must not name the whole composition.

use effectcraft_engine::Session;
use effectcraft_engine::project::{ItemId, Project};
use effectcraft_engine::render::changed::{Changed, changed_frames};
use effectcraft_engine::render::{RenderOpts, Renderer};
use serde_json::{Value, json};

const FRAMES: i64 = 60;

fn render(s: &Session, p: &Project, comp: ItemId, frame: i64) -> Vec<u32> {
    let r = Renderer::new(p, s.footage.as_ref(), RenderOpts { motion_blur: true, ..Default::default() });
    let t = p.comp(comp).unwrap().frame_rate.tick_of(frame);
    r.comp_frame(comp, t).data.iter().flat_map(|px| px.iter().map(|c| c.to_bits())).collect()
}

fn run(s: &mut Session, command: &str, params: Value) -> Value {
    s.execute(command, params.clone()).unwrap_or_else(|e| panic!("{command} {params}: {e}"))
}

fn id(v: Value) -> u64 {
    v["layer"].as_u64().unwrap()
}

/// Run the edits one by one; the frames each one changes, by name.
fn check(s: &mut Session, comp: ItemId, edits: &[(&str, Value)]) -> Vec<Changed> {
    let mut out = vec![];
    for (command, params) in edits {
        let old = s.project.clone();
        run(s, command, params.clone());
        let new = s.project.clone();
        for (a, b, what) in [(&old, &new, "edit"), (&new, &old, "undo")] {
            let changed = changed_frames(a, b, comp);
            for f in (0..FRAMES).step_by(3).filter(|f| !changed.contains(*f)) {
                assert!(render(s, a, comp, f) == render(s, b, comp, f), "{what} {command} {params}: frame {f} changed, said {changed:?}");
            }
        }
        out.push(changed_frames(&old, &new, comp));
    }
    out
}

fn count(c: &Changed) -> usize {
    (0..FRAMES).filter(|f| c.contains(*f)).count()
}

fn scene(s: &mut Session) -> (ItemId, [u64; 4]) {
    run(s, "comp.new", json!({"name": "Main", "width": 48, "height": 48, "frameRate": 30, "duration": 2}));
    let comp = s.active_comp_id().unwrap();
    let back = id(run(s, "layer.newSolid", json!({"name": "Back", "color": "#204080", "width": 48, "height": 48})));
    let boxy = id(run(s, "layer.newSolid", json!({"name": "Box", "color": "#ff8040", "width": 20, "height": 20})));
    let late = id(run(s, "layer.newSolid", json!({"name": "Late", "color": "#40ff80", "width": 12, "height": 12})));
    run(s, "layer.timing", json!({"layers": [late], "in": 1.0}));
    let parent = id(run(s, "layer.newNull", json!({})));
    for (t, x) in [(0.0, 10.0), (0.5, 40.0), (1.0, 10.0), (1.5, 40.0), (1.9, 24.0)] {
        run(s, "prop.addKey", json!({"layer": boxy, "path": "transform/position", "time": t, "value": [x, 24.0, 0.0]}));
    }
    (comp, [back, boxy, late, parent])
}

#[test]
fn frames_an_edit_leaves_out_do_not_change() {
    let mut s = effectcraft_host::session();
    let (comp, [back, boxy, late, parent]) = scene(&mut s);
    let c = check(
        &mut s,
        comp,
        &[
            ("prop.set", json!({"layer": late, "path": "transform/opacity", "value": 40})),
            ("prop.addKey", json!({"layer": boxy, "path": "transform/position", "time": 1.9, "value": [30.0, 30.0, 0.0]})),
            ("layer.setParent", json!({"layers": [late], "parent": parent})),
            ("prop.set", json!({"layer": parent, "path": "transform/position", "value": [30.0, 20.0, 0.0]})),
            ("layer.rename", json!({"layer": late, "name": "Later"})),
            ("effect.apply", json!({"layers": [late], "effect": "Gaussian Blur"})),
            ("layer.setBlendMode", json!({"layers": [late], "mode": "multiply"})),
            ("prop.set", json!({"layer": back, "path": "transform/opacity", "value": 60})),
            ("effect.apply", json!({"layers": [boxy], "effect": "ec.time.echo"})),
            ("prop.addKey", json!({"layer": boxy, "path": "transform/position", "time": 0.5, "value": [20.0, 30.0, 0.0]})),
            ("edit.duplicate", json!({"layers": [late]})),
            ("edit.clear", json!({"layers": [late]})),
        ],
    );
    // The late layer shows in the second half only; the last keyframe reaches back two keys.
    assert!(count(&c[0]) <= 33, "{:?}", c[0]);
    assert!(count(&c[1]) <= 33, "{:?}", c[1]);
    assert!(count(&c[3]) <= 33, "a parent moves its children: {:?}", c[3]);
    assert!(count(&c[5]) <= 33, "{:?}", c[5]);
    assert_eq!(count(&c[7]), FRAMES as usize, "the background shows all the time");
}

#[test]
fn an_expression_or_a_new_size_changes_everything() {
    let mut s = effectcraft_host::session();
    let (comp, [_, boxy, late, _]) = scene(&mut s);
    let old = s.project.clone();
    run(&mut s, "prop.setExpression", json!({"layer": boxy, "path": "transform/opacity", "expression": "wiggle(2, 30)"}));
    assert_eq!(changed_frames(&old, &s.project, comp), Changed::Everything);
    let old = s.project.clone();
    run(&mut s, "prop.set", json!({"layer": late, "path": "transform/opacity", "value": 10}));
    assert_eq!(changed_frames(&old, &s.project, comp), Changed::Everything, "an expression can read any layer");
}

#[test]
fn a_nested_composition_changes_the_layers_that_show_it() {
    let mut s = effectcraft_host::session();
    let (inner, [back, ..]) = scene(&mut s);
    run(&mut s, "comp.new", json!({"name": "Outer", "width": 48, "height": 48, "frameRate": 30, "duration": 2}));
    let outer = s.active_comp_id().unwrap();
    let l = id(run(&mut s, "layer.addItem", json!({"item": inner.0})));
    run(&mut s, "layer.timing", json!({"layers": [l], "in": 1.0}));
    let c = check(&mut s, outer, &[("prop.set", json!({"comp": inner.0, "layer": back, "path": "transform/opacity", "value": 30}))]);
    assert!((25..=33).contains(&count(&c[0])), "{:?}", c[0]);
}

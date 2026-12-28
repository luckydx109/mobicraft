//! The phone UI (egui_kittest): it lays out inside the screen at every size, clear of the system
//! bars, and the main flows work: Home to New Project to the editor, the bar of tools that follows
//! the selection, every tool, the desktop panels and menus, saving and the export page.

use effectcraft_engine::Session;
use effectcraft_engine::project::ItemId;
use effectcraft_ui_egui::EffectcraftApp;
use effectcraft_ui_egui::state::Tool;
use egui::{Event, Pos2, Rect, Vec2, pos2, vec2};
use egui_kittest::Harness;
use serde_json::json;

type H = Harness<'static, EffectcraftApp>;

fn session() -> Session {
    filled(Session::default())
}

fn filled(mut s: Session) -> Session {
    let main = s.execute("comp.new", json!({"name": "Main", "width": 1080, "height": 1920, "duration": 8})).unwrap()["comp"].as_u64().unwrap();
    s.state.open_comps = vec![ItemId(main)];
    s.state.active_comp = Some(ItemId(main));
    s.execute("layer.newSolid", json!({"name": "Back", "color": "#204080"})).unwrap();
    s.execute("layer.newShape", json!({"kind": "star", "name": "Star"})).unwrap();
    s.execute("layer.newCamera", json!({"name": "Camera"})).unwrap();
    let text = s.execute("layer.newText", json!({"text": "Hello"})).unwrap()["layer"].as_u64().unwrap();
    for (t, v) in [(0.0, 0.0), (1.0, 100.0)] {
        s.execute("prop.addKey", json!({"layer": text, "path": "transform/opacity", "time": t, "value": v})).unwrap();
    }
    s.execute("edit.deselectAll", json!({})).unwrap();
    s
}

fn phone(s: Session, size: Vec2, home: bool, insets: [f32; 4]) -> H {
    crate::shared_folder();
    let mut h = Harness::builder().with_size(size).with_context_setup(effectcraft_ui_egui::framework::install_headless).build_eframe(move |_| {
        let mut app = EffectcraftApp::new(s);
        app.ui.start_screen = home;
        app.hooks.phone.window_insets = Some(Box::new(move || Some(insets)));
        app
    });
    h.run_steps(6);
    h
}

fn upright() -> H {
    phone(session(), vec2(400.0, 860.0), false, [0.0; 4])
}

pub fn find(h: &H, id: &str) -> Option<Rect> {
    h.state()
        .auto
        .previous
        .iter()
        .chain(h.state().auto.elements.iter())
        .find(|e| e.id == id)
        .map(|e| Rect::from_min_size(pos2(e.rect[0], e.rect[1]), vec2(e.rect[2], e.rect[3])))
}

fn tap_at(h: &mut H, p: Pos2) {
    h.event(Event::PointerMoved(p));
    h.step();
    for pressed in [true, false] {
        h.event(Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() });
        h.step();
    }
    h.run_steps(3);
}

pub fn tap(h: &mut H, id: &str) {
    let r = find(h, id).unwrap_or_else(|| panic!("no element {id}"));
    tap_at(h, r.center());
}

/// Tap a tool of the bar, sliding the bar until it shows.
fn dock(h: &mut H, id: &str) {
    let id = format!("mobile.dock.{id}");
    for _ in 0..12 {
        let r = find(h, &id).unwrap_or_else(|| panic!("no element {id}"));
        if r.min.x >= 60.0 && r.max.x <= 400.5 {
            return tap_at(h, r.center());
        }
        h.event(Event::PointerMoved(pos2(230.0, 830.0)));
        h.event(Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(if r.min.x < 66.0 { 160.0 } else { -160.0 }, 0.0),
            modifiers: Default::default(),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
        });
        h.run_steps(12);
    }
    panic!("{id} never came into view");
}

/// Slide the open tool up until `id` can be tapped.
fn slide_to(h: &mut H, id: &str) -> bool {
    for _ in 0..25 {
        let panel = find(h, "mobile.panel").unwrap();
        if find(h, id).is_some_and(|r| panel.contains_rect(r)) {
            return true;
        }
        h.event(Event::PointerMoved(panel.center()));
        h.event(Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, -120.0),
            modifiers: Default::default(),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
        });
        h.run_steps(12);
    }
    false
}

fn select(h: &mut H, name: &str) -> u64 {
    let id = h.state().session.active_comp().unwrap().layer_by_name(name).unwrap_or_else(|| panic!("no layer {name}")).id.0;
    h.state_mut().session.execute("layer.select", json!({"layers": [id]})).unwrap();
    h.run_steps(4);
    id
}

fn layer(h: &H, name: &str) -> effectcraft_engine::project::Layer {
    h.state().session.active_comp().unwrap().layer_by_name(name).unwrap().clone()
}

const FIXED: [&str; 14] = [
    "mobile.home",
    "mobile.undo",
    "mobile.redo",
    "mobile.more",
    "mobile.export",
    "panel.Composition",
    "mobile.time",
    "mobile.frame.prev",
    "mobile.play",
    "mobile.frame.next",
    "mobile.view",
    "mobile.full",
    "mobile.timeline",
    "mobile.dock.add",
];

fn check(h: &H, safe: Rect, ids: &[&str], what: &str) {
    let mut seen: Vec<(&str, Rect)> = Vec::new();
    for id in ids {
        let r = find(h, id).unwrap_or_else(|| panic!("{what}: no element {id}"));
        assert!(safe.expand(0.6).contains_rect(r), "{what}: {id} {r:?} is outside {safe:?}");
        assert!(r.width() >= 34.0 && r.height() >= 33.5, "{what}: {id} {r:?} is too small to touch");
        for (other, o) in &seen {
            let both = r.intersect(*o);
            assert!(!(both.width() > 1.0 && both.height() > 1.0), "{what}: {id} {r:?} covers {other} {o:?}");
        }
        seen.push((id, r));
    }
}

#[test]
fn every_screen_size_fits_clear_of_the_system_bars() {
    // Size, then the system bars and cutout: left, top, right, bottom.
    let cases: [(Vec2, [f32; 4]); 9] = [
        (vec2(320.0, 568.0), [0.0, 24.0, 0.0, 48.0]),
        (vec2(360.0, 640.0), [0.0, 24.0, 0.0, 48.0]),
        (vec2(360.0, 800.0), [0.0, 28.0, 0.0, 24.0]),
        (vec2(393.0, 873.0), [0.0, 40.0, 0.0, 24.0]),
        (vec2(430.0, 932.0), [0.0, 50.0, 0.0, 34.0]),
        (vec2(640.0, 360.0), [0.0, 24.0, 48.0, 0.0]),
        (vec2(873.0, 393.0), [40.0, 0.0, 40.0, 24.0]),
        (vec2(800.0, 1280.0), [0.0, 24.0, 0.0, 48.0]),
        (vec2(1280.0, 800.0), [0.0, 24.0, 0.0, 48.0]),
    ];
    for (size, i) in cases {
        let mut h = phone(session(), size, false, i);
        let safe = Rect::from_min_max(pos2(i[0], i[1]), pos2(size.x - i[2], size.y - i[3]));
        check(&h, safe, &FIXED, &format!("{size:?} editor"));
        assert!(find(&h, "panel.Composition").unwrap().height() > 100.0, "{size:?}: the picture is too small");
        select(&mut h, "Hello");
        tap(&mut h, "mobile.dock.transform");
        let what = format!("{size:?} transform");
        check(&h, safe, &["mobile.home", "mobile.export", "panel.Composition", "mobile.play", "mobile.panel", "mobile.dock.add"], &what);
        check(&h, safe, &["mobile.dial.less", "mobile.dial", "mobile.dial.more", "mobile.dial.rate", "mobile.panel.back", "mobile.panel.key"], &what);
        assert!(find(&h, "panel.Composition").unwrap().height() > 90.0, "{what}: the picture is too small");
        // Full screen leaves only the picture and the play row.
        tap(&mut h, "mobile.full");
        check(&h, safe, &["panel.Composition", "mobile.play", "mobile.full"], &format!("{size:?} full screen"));
        assert!(find(&h, "mobile.dock.add").is_none());
        tap(&mut h, "mobile.full");
        assert!(find(&h, "mobile.dock.add").is_some(), "and back");
    }
}

#[test]
fn the_bar_follows_the_selection() {
    let mut h = upright();
    assert!(find(&h, "mobile.dock.media").is_some() && find(&h, "mobile.dock.split").is_none(), "nothing selected: things to add");
    select(&mut h, "Star");
    for id in ["shape", "transform", "effects", "graph", "split", "duplicate", "delete", "blend", "mask", "parent", "layer", "tools"] {
        assert!(find(&h, &format!("mobile.dock.{id}")).is_some(), "a shape offers {id}");
    }
    let id = select(&mut h, "Hello");
    assert!(find(&h, "mobile.dock.text").is_some() && find(&h, "mobile.dock.shape").is_none());
    let prop = layer(&h, "Hello").props.prop("transform/opacity").unwrap().uid;
    h.state_mut().session.execute("keys.select", json!({"keys": [{"layer": id, "prop": prop, "time": 0.0}]})).unwrap();
    h.run_steps(3);
    assert!(find(&h, "mobile.dock.ease").is_some() && find(&h, "mobile.dock.split").is_none(), "a keyframe: easing");
    dock(&mut h, "done");
    assert!(find(&h, "mobile.dock.split").is_some(), "Done goes back to the layer's tools");
}

#[test]
fn layer_tools_run() {
    let mut h = upright();
    select(&mut h, "Star");
    let n = |h: &H| h.state().session.active_comp().unwrap().layers.len();
    let before = n(&h);
    dock(&mut h, "duplicate");
    assert_eq!(n(&h), before + 1, "duplicate");
    dock(&mut h, "delete");
    assert_eq!(n(&h), before, "delete");
    tap(&mut h, "mobile.undo");
    assert_eq!(n(&h), before + 1, "undo");
    tap(&mut h, "mobile.redo");
    assert_eq!(n(&h), before, "redo");
    h.state_mut().session.execute("time.set", json!({"time": 2.0})).unwrap();
    select(&mut h, "Star");
    dock(&mut h, "split");
    assert_eq!(n(&h), before + 1, "split");
    select(&mut h, "Hello");
    dock(&mut h, "trimIn");
    assert!((layer(&h, "Hello").in_point.seconds() - 2.0).abs() < 0.05, "trim in");
}

#[test]
fn every_tool_opens_and_shows_its_controls() {
    let mut h = upright();
    for (name, tools) in [
        (
            "Hello",
            &[
                ("text", "mobile.text.edit"),
                ("transform", "mobile.place.0"),
                ("effects", "mobile.fx.add"),
                ("graph", "mobile.graph.start"),
                ("blend", "mobile.blend.0"),
                ("mask", "mobile.mask.add.0"),
                ("styles", "mobile.styles.add.0"),
                ("arrange", "mobile.arrange.anchor.8"),
                ("parent", "mobile.parent.layer"),
                ("layer", "mobile.layer.name"),
                ("tools", "mobile.tools.draw.0"),
            ][..],
        ),
        ("Star", &[("shape", "mobile.shape.add.0")][..]),
        ("Back", &[("color", "mobile.solid.color")][..]),
        ("Camera", &[("camera", "mobile.camera.tool.0")][..]),
    ] {
        for (tool, control) in tools {
            select(&mut h, name);
            dock(&mut h, tool);
            assert!(find(&h, "mobile.panel").is_some(), "{name}: {tool} opens");
            assert!(slide_to(&mut h, control), "{name}: {tool} shows {control}");
            tap(&mut h, "mobile.panel.back");
            assert!(find(&h, "mobile.panel").is_none(), "{name}: Back closes {tool}");
        }
    }
}

#[test]
fn text_is_typed_in_a_sheet_and_styled() {
    let mut h = upright();
    tap(&mut h, "mobile.dock.text");
    assert!(find(&h, "mobile.text.field").is_some(), "a new text asks for its words");
    h.event(Event::Text("Namaste".into()));
    h.run_steps(3);
    tap(&mut h, "mobile.text.done");
    let id = h.state().session.state.selected_layers[0];
    let doc = |h: &H| effectcraft_engine::commands::text_edit::layer_doc(&h.state().session, id).unwrap();
    assert!(doc(&h).text.contains("Namaste"), "{:?}", doc(&h).text);
    let size = doc(&h).size;
    tap(&mut h, "mobile.text.size.more");
    assert!(doc(&h).size > size, "+ makes the text larger");
    tap(&mut h, "mobile.text.size");
    for k in ["2", "0", "0", "OK"] {
        tap(&mut h, &format!("mobile.pad.{k}"));
    }
    assert_eq!(doc(&h).size, 200.0, "the keypad sets the size");
}

#[test]
fn the_system_text_dialog_is_used_when_there_is_one() {
    use std::sync::{Arc, Mutex};
    let mut h = upright();
    let asked = Arc::new(Mutex::new(Vec::<String>::new()));
    let answer: Arc<Mutex<Option<Option<String>>>> = Arc::default();
    let (a, b) = (asked.clone(), answer.clone());
    h.state_mut().hooks.phone.edit_text = Some(Box::new(move |_, text| {
        a.lock().unwrap().push(text.to_string());
        true
    }));
    h.state_mut().hooks.phone.take_text = Some(Box::new(move || b.lock().unwrap().take()));
    select(&mut h, "Hello");
    dock(&mut h, "text");
    tap(&mut h, "mobile.text.edit");
    assert_eq!(asked.lock().unwrap().as_slice(), ["Hello"]);
    assert!(find(&h, "mobile.text.field").is_none(), "no second text field");
    *answer.lock().unwrap() = Some(Some("नमस्ते".into()));
    h.run_steps(4);
    let id = h.state().session.state.selected_layers[0];
    let doc = effectcraft_engine::commands::text_edit::layer_doc(&h.state().session, id).unwrap();
    assert_eq!(doc.text, "नमस्ते");
    // Cancelled: nothing changes, and the next question still works.
    tap(&mut h, "mobile.text.edit");
    *answer.lock().unwrap() = Some(None);
    h.run_steps(4);
    assert_eq!(effectcraft_engine::commands::text_edit::layer_doc(&h.state().session, id).unwrap().text, "नमस्ते");
    assert_eq!(asked.lock().unwrap().len(), 2);
}

#[test]
fn effects_are_found_added_changed_and_removed() {
    let mut h = upright();
    select(&mut h, "Star");
    dock(&mut h, "effects");
    tap(&mut h, "mobile.fx.add");
    assert!(find(&h, "mobile.fx.add.ec.blur.gaussian").is_some());
    let ids: Vec<String> = h.state().auto.previous.iter().map(|e| e.id.to_lowercase()).collect();
    assert!(
        !ids.iter().any(|i| i.contains("rotobrush") || i.contains("cameratracker") || i.contains("warpstabilizer")),
        "desktop-only effects are not offered"
    );
    tap(&mut h, "mobile.fx.add.ec.blur.gaussian");
    let fx = |h: &H| layer(h, "Star").effects().unwrap().groups().map(|g| (g.uid, g.enabled)).collect::<Vec<_>>();
    assert_eq!(fx(&h).len(), 1);
    let uid = fx(&h)[0].0;
    // The dial is on the effect's first number.
    tap(&mut h, "mobile.dial.more");
    let blur = layer(&h, "Star").props.find_group(uid).unwrap().props().next().unwrap().value.components();
    assert!(blur[0] > 0.0, "the dial turns Blurriness: {blur:?}");
    tap(&mut h, &format!("mobile.fx.{uid}.eye"));
    assert!(!fx(&h)[0].1, "switched off");
    tap(&mut h, &format!("mobile.fx.{uid}.remove"));
    assert!(fx(&h).is_empty(), "removed");
}

#[test]
fn numbers_change_on_the_dial_by_dragging_and_on_the_keypad() {
    let mut h = upright();
    select(&mut h, "Star");
    dock(&mut h, "transform");
    let pos = |h: &H| layer(h, "Star").props.prop("transform/position").unwrap().value.components();
    let scale = |h: &H| layer(h, "Star").props.prop("transform/scale").unwrap().value.components();
    let undos = |h: &H| h.state().session.history.undo.len();
    let x0 = pos(&h)[0];
    let n = undos(&h);
    let dial = find(&h, "mobile.dial").unwrap();
    drag(&mut h, dial.center(), dial.center() + vec2(90.0, 0.0));
    assert!(pos(&h)[0] > x0 + 5.0, "{x0} -> {:?}", pos(&h));
    assert_eq!(undos(&h), n + 1, "one drag is one undo step");
    tap(&mut h, "mobile.undo");
    assert_eq!(pos(&h)[0], x0);
    // Scale keeps its proportions.
    let uid = layer(&h, "Star").props.prop("transform/scale").unwrap().uid;
    let id = format!("mobile.prop.{uid}.0");
    let r = find(&h, &id).unwrap();
    drag(&mut h, r.center(), r.center() + vec2(-80.0, 0.0));
    let s = scale(&h);
    assert!(s[0] < 100.0 && (s[0] - s[1]).abs() < 1e-6, "{s:?}");
    // A tap puts it on the dial, a second tap types.
    tap(&mut h, &id);
    h.run_steps(20);
    for k in ["5", "0", "OK"] {
        tap(&mut h, &format!("mobile.pad.{k}"));
    }
    assert_eq!(&scale(&h)[..2], [50.0, 50.0]);
}

#[test]
fn keyframes_are_added_at_the_playhead_and_eased_on_the_graph() {
    let mut h = upright();
    select(&mut h, "Star");
    dock(&mut h, "transform");
    let keys = |h: &H| layer(h, "Star").props.prop("transform/position").unwrap().keys.clone();
    tap(&mut h, "mobile.panel.key");
    assert_eq!(keys(&h).len(), 1, "the first diamond starts the animation");
    h.state_mut().session.execute("time.set", json!({"time": 1.0})).unwrap();
    h.run_steps(2);
    let dial = find(&h, "mobile.dial").unwrap();
    drag(&mut h, dial.center(), dial.center() + vec2(100.0, 0.0));
    assert_eq!(keys(&h).len(), 2, "moving at another time adds a keyframe");
    h.state_mut().session.execute("time.set", json!({"time": 0.5})).unwrap();
    h.run_steps(2);
    dock(&mut h, "graph");
    let before = keys(&h)[0].out_ease.clone();
    let r = find(&h, "mobile.graph.start").unwrap();
    drag(&mut h, r.center(), r.center() + vec2(60.0, 0.0));
    assert_ne!(keys(&h)[0].out_ease, before, "the curve's handle changes the easing");
    tap(&mut h, "mobile.graph.preset.1");
    let e = &keys(&h)[0].out_ease[0];
    assert!(e.speed.abs() < 1e-6 && (e.influence - 0.33).abs() < 0.01, "{e:?}");
}

#[test]
fn colours_masks_blending_and_parents() {
    let mut h = upright();
    select(&mut h, "Star");
    dock(&mut h, "blend");
    tap(&mut h, "mobile.blend.4");
    assert_eq!(layer(&h, "Star").blend_mode, effectcraft_color::BlendMode::ALL[4]);
    dock(&mut h, "mask");
    tap(&mut h, "mobile.mask.add.1");
    assert_eq!(layer(&h, "Star").masks().unwrap().groups().count(), 1);
    dock(&mut h, "parent");
    tap(&mut h, "mobile.parent.layer");
    tap(&mut h, "mobile.list.1");
    assert!(layer(&h, "Star").parent.is_some(), "a parent was picked from the list");
    select(&mut h, "Back");
    dock(&mut h, "color");
    tap(&mut h, "mobile.solid.color");
    let sv = find(&h, "mobile.color.sv").unwrap();
    let n = h.state().session.history.undo.len();
    drag(&mut h, sv.center(), sv.right_top() + vec2(-20.0, 20.0));
    assert!(h.state().session.history.undo.len() > n, "the colour changes while choosing");
    // Its code can be typed.
    tap(&mut h, "mobile.color.code");
    let field = find(&h, "mobile.text.field").unwrap();
    tap_at(&mut h, field.center());
    h.event(Event::Key { key: egui::Key::A, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND });
    h.event(Event::Text("ff8000".into()));
    h.run_steps(2);
    let effectcraft_engine::project::LayerSource::Solid { item } = layer(&h, "Back").source else { panic!("a solid") };
    let effectcraft_engine::project::ItemKind::Solid(solid) = &h.state().session.project.item(item).unwrap().kind else { panic!("a solid") };
    assert!((solid.color[0] - 1.0).abs() < 0.01 && solid.color[2] < 0.01, "{:?}", solid.color);
    tap(&mut h, "mobile.text.done");
    assert!(find(&h, "mobile.color.sv").is_none() && find(&h, "mobile.text.field").is_none());
}

#[test]
fn drawing_tools_replace_the_bar_until_done() {
    let mut h = upright();
    tap(&mut h, "mobile.dock.add");
    tap(&mut h, "mobile.add.7");
    assert_eq!(h.state().ui.tool, Tool::Pen);
    assert!(find(&h, "mobile.dock.Delete Vertex").is_some(), "the pen's variants");
    dock(&mut h, "done");
    assert_eq!(h.state().ui.tool, Tool::Selection);
}

#[test]
fn photos_come_from_the_phones_own_picker() {
    use std::sync::{Arc, Mutex};
    let mut h = upright();
    let asked = Arc::new(Mutex::new(Vec::<String>::new()));
    let a = asked.clone();
    h.state_mut().hooks.phone.pick_media = Some(Box::new(move |kind| {
        a.lock().unwrap().push(kind.to_string());
        true
    }));
    for (tile, kind) in [(0, "media"), (1, "audio")] {
        tap(&mut h, "mobile.dock.add");
        tap(&mut h, &format!("mobile.add.{tile}"));
        assert_eq!(asked.lock().unwrap().last().map(String::as_str), Some(kind));
        assert!(find(&h, "mobile.panel").is_none(), "back on the timeline");
    }
}

#[test]
fn typing_with_the_type_tool_asks_in_the_sheet() {
    let mut h = upright();
    h.state_mut().session.execute("layer.newText", json!({"text": "", "edit": true})).unwrap();
    h.run_steps(4);
    assert!(h.state().session.state.text_edit.is_none(), "no editing on the picture, a phone has no keys for it");
    assert!(find(&h, "mobile.text.field").is_some());
}

#[test]
fn all_tools_reach_the_desktop_panels_and_menus() {
    let mut h = upright();
    tap(&mut h, "mobile.more");
    let menus: Vec<String> = effectcraft_ui_egui::mobile_menu::names();
    for m in ["File", "Edit", "Composition", "Layer", "Effect", "Animation", "View", "Window"] {
        assert!(menus.iter().any(|n| n == m), "menu {m}");
    }
    assert!(slide_to(&mut h, "mobile.tools.section.0"), "the desktop panels");
    tap(&mut h, "mobile.tools.section.0");
    assert!(find(&h, "panel.Project").is_some(), "Assets shows the Project panel");
    tap(&mut h, "mobile.plus.close");
    assert!(find(&h, "mobile.timeline").is_some());
    tap(&mut h, "mobile.more");
    assert!(slide_to(&mut h, &format!("mobile.tools.menu.{}", menus.len() - 1)), "every menu");
}

#[test]
fn home_new_project_opens_the_editor_and_it_saves_itself() {
    let folder = crate::own_folder("home");
    let mut h = phone(Session::default(), vec2(400.0, 860.0), true, [0.0; 4]);
    for need in ["mobile.home.new", "mobile.home.open", "mobile.home.about"] {
        assert!(find(&h, need).is_some(), "{need}");
    }
    tap(&mut h, "mobile.home.new");
    tap(&mut h, "mobile.comp.duration");
    for k in ["6", "OK"] {
        tap(&mut h, &format!("mobile.pad.{k}"));
    }
    tap(&mut h, "mobile.comp.ok");
    assert!(!h.state().ui.start_screen, "OK opens the editor");
    let c = h.state().session.active_comp().expect("a composition was created");
    assert_eq!((c.width, c.height, c.duration.seconds().round()), (1080, 1920, 6.0), "the first preset, and the typed length");
    // The project is written shortly after each change, without a Save button.
    h.state_mut().session.execute("layer.newNull", json!({})).unwrap();
    h.run_steps(12);
    assert!(!h.state().session.is_dirty(), "saved by itself");
    // Leaving writes what is left.
    h.state_mut().session.execute("layer.newNull", json!({})).unwrap();
    tap(&mut h, "mobile.home");
    assert!(h.state().ui.start_screen && !h.state().session.is_dirty(), "back at Home, saved");
    tap(&mut h, "mobile.home.project.0");
    assert!(!h.state().ui.start_screen, "it is the first of the projects");
    assert_eq!(h.state().session.active_comp().unwrap().layers.len(), 2);
    let path = h.state().session.path.clone().unwrap();
    assert!(std::path::Path::new(&path).starts_with(folder.join("Projects")) && path.ends_with(".ecproj"), "{path}");
}

#[test]
fn projects_are_renamed_copied_and_deleted_on_home() {
    let folder = crate::own_folder("projects");
    let mut h = phone(Session::default(), vec2(400.0, 860.0), true, [0.0; 4]);
    tap(&mut h, "mobile.home.new");
    tap(&mut h, "mobile.comp.ok");
    h.state_mut().session.execute("layer.newNull", json!({})).unwrap();
    tap(&mut h, "mobile.home");
    let files = || {
        let mut all: Vec<_> = std::fs::read_dir(folder.join("Projects")).unwrap().flatten().map(|f| f.file_name().to_string_lossy().into_owned()).collect();
        all.sort();
        all
    };
    assert_eq!(files(), ["Comp 1.ecproj"]);

    // The project that is still open behind Home gets another name.
    tap(&mut h, "mobile.home.project.0.more");
    tap(&mut h, "mobile.home.action.rename");
    h.event(Event::Text("My reel".into()));
    h.run_steps(2);
    tap(&mut h, "mobile.text.done");
    assert_eq!(files(), ["My reel.ecproj"]);
    assert!(h.state().session.path.as_deref().is_some_and(|p| p.ends_with("My reel.ecproj")), "it saves under the new name from now on");

    tap(&mut h, "mobile.home.project.0.more");
    tap(&mut h, "mobile.home.action.copy");
    assert_eq!(files(), ["My reel copy.ecproj", "My reel.ecproj"]);

    // Deleting asks first, and does not come back by saving itself.
    for left in [1, 0] {
        tap(&mut h, "mobile.home.project.0.more");
        tap(&mut h, "mobile.home.action.delete");
        assert_eq!(files().len(), left + 1, "not before it is confirmed");
        if left == 1 {
            tap(&mut h, "mobile.home.delete.keep");
            assert_eq!(files().len(), 2);
            tap(&mut h, "mobile.home.project.0.more");
            tap(&mut h, "mobile.home.action.delete");
        }
        tap(&mut h, "mobile.home.delete.ok");
        h.run_steps(12);
        assert_eq!(files().len(), left);
    }
    assert!(find(&h, "mobile.home.project.0").is_none() && h.state().ui.start_screen);
}

#[test]
fn a_project_that_cannot_be_written_asks_before_leaving() {
    // A file where the folder should be.
    let dir = std::env::temp_dir().join(format!("mobicraft-blocked-{}", std::process::id()));
    std::fs::write(&dir, b"x").unwrap();
    let mut h = upright();
    h.state_mut().session.execute("file.save", json!({"path": dir.join("a.ecproj").to_string_lossy()})).unwrap_err();
    h.state_mut().session.path = Some(dir.join("a.ecproj").to_string_lossy().into());
    h.state_mut().session.execute("layer.newNull", json!({})).unwrap();
    h.run_steps(12);
    assert!(h.state().ui.status.contains("Not saved"), "{}", h.state().ui.status);
    tap(&mut h, "mobile.home");
    assert!(!h.state().ui.start_screen && find(&h, "mobile.leave.save").is_some());
    tap(&mut h, "mobile.leave.discard");
    assert!(h.state().ui.start_screen);
    let _ = std::fs::remove_file(&dir);
}

#[test]
fn no_brand_of_the_desktop_program_on_the_phone_screens() {
    let mut h = phone(Session::default(), vec2(400.0, 860.0), true, [0.0; 4]);
    let labels = |h: &H| h.state().auto.previous.iter().map(|e| format!("{} {}", e.id, e.label)).collect::<Vec<_>>().join("\n");
    let home = labels(&h).to_lowercase();
    assert!(!home.contains("artcraft") && !home.contains("discord") && !home.contains("effectcraft"), "{home}");
    tap(&mut h, "mobile.home.about");
    assert!(find(&h, "mobile.about.back").is_some(), "the licences are reachable from Home");
    tap(&mut h, "mobile.about.back");
    assert!(find(&h, "mobile.home.new").is_some());
}

#[test]
fn the_back_button_steps_out_one_thing_at_a_time() {
    let mut h = upright();
    select(&mut h, "Hello");
    dock(&mut h, "text");
    tap(&mut h, "mobile.text.size");
    let back = |h: &mut H| {
        for pressed in [true, false] {
            h.event(Event::Key { key: egui::Key::BrowserBack, physical_key: None, pressed, repeat: false, modifiers: Default::default() });
        }
        h.run_steps(4);
    };
    assert!(find(&h, "mobile.pad.1").is_some());
    back(&mut h);
    assert!(find(&h, "mobile.pad.1").is_none() && find(&h, "mobile.panel").is_some(), "the sheet closes first");
    back(&mut h);
    assert!(find(&h, "mobile.panel").is_none() && !h.state().session.state.selected_layers.is_empty(), "then the tool");
    back(&mut h);
    assert!(h.state().session.state.selected_layers.is_empty(), "then the selection");
    back(&mut h);
    assert!(h.state().ui.start_screen, "then the editor");
}

#[test]
fn export_page_shows_the_real_options() {
    // Without anything to write a movie with, it says so instead of offering formats.
    let mut h = upright();
    tap(&mut h, "mobile.export");
    assert!(find(&h, "mobile.export.start").is_some() && find(&h, "mobile.export.format.0").is_none());
    let mut h = phone(filled(effectcraft_host::session()), vec2(400.0, 860.0), false, [0.0; 4]);
    tap(&mut h, "mobile.export");
    assert!(find(&h, "mobile.export.start").is_some() && find(&h, "mobile.export.path").is_some());
    assert!(find(&h, "mobile.export.format.0").is_some());
    tap(&mut h, "mobile.export.back");
    assert!(find(&h, "mobile.export.start").is_none(), "back closes the page");
}

#[test]
fn a_shape_shows_its_usual_settings_and_the_rest_on_request() {
    let mut h = upright();
    select(&mut h, "Star");
    tap(&mut h, "mobile.dock.shape");
    let contents = layer(&h, "Star").props.group("contents").unwrap().clone();
    let of = |id: &str| {
        let mut found = None;
        contents.walk("", &mut |_, p| {
            if p.match_id == id {
                found.get_or_insert(p.uid);
            }
        });
        found.unwrap()
    };
    let top = |h: &H, id: &str| find(h, &format!("mobile.prop.{}.name", of(id))).map(|r| r.min.y);
    assert!(top(&h, "color").unwrap() < top(&h, "points").unwrap(), "the colour comes first");
    assert!(top(&h, "rule").is_none(), "a seldom used one waits");
    // Animated, it is always there.
    let id = layer(&h, "Star").id.0;
    h.state_mut().session.execute("prop.addKey", json!({"layer": id, "prop": of("rule"), "time": 0.0})).unwrap();
    h.run_steps(3);
    assert!(top(&h, "rule").is_some());
}

fn drag(h: &mut H, from: Pos2, to: Pos2) {
    h.event(Event::PointerMoved(from));
    h.step();
    h.event(Event::PointerButton { pos: from, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() });
    h.step();
    for i in 1..=8 {
        h.event(Event::PointerMoved(from + (to - from) * (i as f32 / 8.0)));
        h.step();
    }
    h.event(Event::PointerButton { pos: to, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() });
    h.step();
    h.run_steps(3);
}

/// Nothing a thumb can do may stop the app: thousands of taps and drags at random places, with
/// every screen reachable. The seed is fixed, so a failure repeats.
#[test]
fn random_taps_and_drags_never_crash() {
    for (seed, size) in [(1u64, vec2(360.0, 740.0)), (2, vec2(800.0, 360.0)), (3, vec2(400.0, 860.0))] {
        let mut h = phone(session(), size, false, [0.0, 24.0, 0.0, 24.0]);
        let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut next = |n: usize| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x % n.max(1) as u64) as usize
        };
        for step in 0..2500 {
            // Never start a render or write files from here.
            let ids: Vec<(String, Rect)> = h
                .state()
                .auto
                .previous
                .iter()
                .filter(|e| e.id.starts_with("mobile.") && !e.id.starts_with("mobile.export.start") && e.id != "mobile.export.frame")
                .map(|e| (e.id.clone(), Rect::from_min_size(pos2(e.rect[0], e.rect[1]), vec2(e.rect[2], e.rect[3]))))
                .filter(|(_, r)| r.center().x > 0.0 && r.center().x < size.x && r.center().y > 0.0 && r.center().y < size.y)
                .collect();
            let p =
                if ids.is_empty() || next(6) == 0 { pos2(next(size.x as usize) as f32, next(size.y as usize) as f32) } else { ids[next(ids.len())].1.center() };
            if next(4) == 0 {
                let to = p + vec2(next(240) as f32 - 120.0, next(240) as f32 - 120.0);
                drag(&mut h, p, to);
            } else {
                tap_at(&mut h, p);
            }
            if h.state().ui.start_screen && step % 7 == 0 {
                h.state_mut().ui.start_screen = false;
            }
            assert!(!h.state().ui.status.to_lowercase().contains("panic"), "step {step}: {}", h.state().ui.status);
        }
    }
}

/// The keyframe times of a property, in seconds.
fn times(h: &H, name: &str, path: &str) -> Vec<f64> {
    layer(h, name).props.prop(path).unwrap().keys.iter().map(|k| k.time.seconds()).collect()
}

#[test]
fn a_ready_move_can_be_changed_and_stays_at_the_layers_ends() {
    let mut h = upright();
    select(&mut h, "Star");
    dock(&mut h, "motion");
    let (scale, position, opacity) = ("transform/scale", "transform/position", "transform/opacity");
    let near = |a: Option<&f64>, b: f64| a.is_some_and(|a| (a - b).abs() < 0.02);
    // Pop, then slower, with other work in between: the same move, longer.
    tap(&mut h, "mobile.motion.5");
    let quick = times(&h, "Star", scale);
    let id = layer(&h, "Star").id.0;
    h.state_mut().session.execute("prop.set", json!({"layer": id, "path": "transform/rotation", "value": 10.0})).unwrap();
    h.run_steps(2);
    tap(&mut h, "mobile.motion.speed.2");
    let slow = times(&h, "Star", scale);
    assert_eq!(slow.len(), quick.len(), "{quick:?} {slow:?}");
    assert!(slow.last() > quick.last());
    let rest = layer(&h, "Star").props.prop(scale).unwrap().keys.last().unwrap().value.components();
    assert_eq!(&rest[..2], [100.0, 100.0], "it still ends at the layer's own size");
    // Another move takes its place.
    tap(&mut h, "mobile.motion.1");
    assert!(times(&h, "Star", scale).is_empty());
    assert!(!times(&h, "Star", position).is_empty());
    // Out, then a shorter layer: the way out goes along, the way in stays.
    let way_in = times(&h, "Star", opacity);
    tap(&mut h, "mobile.motion.kind.1");
    tap(&mut h, "mobile.motion.0");
    assert!(near(times(&h, "Star", opacity).last(), 8.0));
    h.state_mut().stop();
    h.state_mut().session.execute("time.set", json!({"time": 5.0})).unwrap();
    h.run_steps(3);
    dock(&mut h, "trimOut");
    let end = layer(&h, "Star").out_point.seconds();
    let now = times(&h, "Star", opacity);
    assert!(end < 5.2 && near(now.last(), end), "{end} {now:?}");
    assert_eq!(now[..way_in.len()], way_in[..]);
    assert_eq!(now.len(), way_in.len() + 2, "none are left where the layer ended before: {now:?}");
    tap(&mut h, "mobile.panel.back");
    let grip = find(&h, &format!("mobile.layer.{id}.trimOut")).or_else(|| find(&h, &format!("mobile.layer.trimOut.{id}"))).unwrap().center();
    drag(&mut h, grip, grip - vec2(40.0, 0.0));
    let shorter = layer(&h, "Star").out_point.seconds();
    assert!(shorter < end && near(times(&h, "Star", opacity).last(), shorter), "{shorter} {:?}", times(&h, "Star", opacity));
}

#[test]
fn several_layers_line_up_and_start_one_after_another() {
    let mut h = upright();
    let ids: Vec<u64> = ["Hello", "Star", "Back"].iter().map(|n| layer(&h, n).id.0).collect();
    h.state_mut().session.execute("layer.select", json!({"layers": ids})).unwrap();
    h.run_steps(4);
    assert!(find(&h, "mobile.dock.group").is_some(), "several layers have their own tools");
    dock(&mut h, "arrange");
    assert!(slide_to(&mut h, "mobile.arrange.edge.0"));
    let x = |h: &H| layer(h, "Star").props.prop("transform/position").unwrap().value_at(Default::default()).as_vec2()[0];
    let was = x(&h);
    tap(&mut h, "mobile.arrange.edge.0");
    assert!(x(&h) < was, "to the left edge");
    assert!(slide_to(&mut h, "mobile.arrange.stairs.3"));
    let undo = h.state().session.history.undo.len();
    tap(&mut h, "mobile.arrange.stairs.3");
    let starts: Vec<f64> = ["Hello", "Star", "Back"].iter().map(|n| layer(&h, n).in_point.seconds()).collect();
    assert!(starts.windows(2).all(|w| (w[1] - w[0] - 0.5).abs() < 0.04), "half a second between them: {starts:?}");
    assert_eq!(h.state().session.history.undo.len(), undo + 1, "one undo step");
}

#[test]
fn project_files_are_added_renamed_and_deleted() {
    let mut h = upright();
    h.state_mut().session.execute("comp.new", json!({"name": "Title", "width": 400, "height": 200, "duration": 2})).unwrap();
    let main = h.state().session.project.items.iter().find(|(_, i)| i.name == "Main").map(|(id, _)| id.0).unwrap();
    h.state_mut().session.execute("comp.open", json!({"comp": main})).unwrap();
    h.run_steps(4);
    dock(&mut h, "project");
    let card = |h: &H, name: &str| -> String {
        let all = &h.state().auto;
        let e = all.previous.iter().find(|e| e.id.starts_with("mobile.files.") && e.label == name);
        e.unwrap_or_else(|| panic!("no card for {name}")).id.clone()
    };
    let n = |h: &H| h.state().session.active_comp().unwrap().layers.len();
    let before = n(&h);
    let title = card(&h, "Title");
    tap(&mut h, &title);
    assert_eq!(n(&h), before + 1, "a tap adds it");

    tap(&mut h, &format!("{title}.more"));
    tap(&mut h, "mobile.list.2");
    h.event(Event::Text("Opening".into()));
    h.run_steps(2);
    tap(&mut h, "mobile.text.done");
    let opening = card(&h, "Opening");

    tap(&mut h, &format!("{opening}.more"));
    tap(&mut h, "mobile.list.4");
    assert_eq!(n(&h), before, "its layer goes with it");
    assert!(!h.state().session.project.items.values().any(|i| i.name == "Opening"));
    tap(&mut h, "mobile.undo");
    assert_eq!(n(&h), before + 1, "undo brings both back");
}

#[test]
fn the_frame_on_screen_is_saved_as_a_picture() {
    let folder = crate::own_folder("frame");
    let mut h = phone(session(), vec2(400.0, 860.0), false, [0.0; 4]);
    let saved = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let to = saved.clone();
    h.state_mut().hooks.phone.save_to_gallery = Some(Box::new(move |p| to.borrow_mut().push(p.to_string())));
    for _ in 0..2 {
        tap(&mut h, "mobile.view");
        tap(&mut h, "mobile.view.save");
        tap(&mut h, "mobile.panel.back");
    }
    let saved = saved.borrow();
    assert_eq!(saved.len(), 2);
    assert_ne!(saved[0], saved[1], "the second does not write over the first");
    for p in saved.iter() {
        assert!(std::path::Path::new(p).starts_with(folder.join("Exports")));
        let png = std::fs::read(p).unwrap();
        // A PNG's width and height are at bytes 16 to 24.
        assert_eq!((&png[1..4], &png[16..24]), (&b"PNG"[..], &[0, 0, 4, 56, 0, 0, 7, 128][..]), "the whole composition");
    }
}

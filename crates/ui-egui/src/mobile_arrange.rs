//! Lining layers up: edges and centres, even gaps, one after another in time, and the point a
//! layer turns and grows around. For one layer or several.

use effectcraft_engine::project::LayerId;
use egui::{Align2, Color32, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use serde_json::{Value as Json, json};

use crate::EffectcraftApp;
use crate::mobile_icons::Icon;
use crate::mobile_kit as kit;
use crate::mobile_panels::{grid, note};
use crate::mobile_props::exec;
use crate::theme::Tokens;

const EDGES: [(&str, Icon, &str); 6] = [
    ("Left", Icon::AlignLeft, "left"),
    ("Center", Icon::AlignCenter, "hcenter"),
    ("Right", Icon::AlignRight, "right"),
    ("Top", Icon::AlignTop, "top"),
    ("Middle", Icon::AlignMiddle, "vcenter"),
    ("Bottom", Icon::AlignBottom, "bottom"),
];

/// Delays between layers that start one after another, in seconds.
const DELAYS: [f64; 5] = [0.05, 0.1, 0.2, 0.5, 1.0];

const POINTS: [&str; 9] = ["topLeft", "top", "topRight", "left", "center", "right", "bottomLeft", "bottom", "bottomRight"];

pub fn body(app: &mut EffectcraftApp, ui: &mut Ui, w: f32, u: f32) {
    let n = app.session.state.selected_layers.len();
    let to_each_other = egui::Id::unique("m-arrange-each");
    let mut each = n > 1 && ui.data(|d| d.get_temp::<bool>(to_each_other)).unwrap_or(false);
    kit::heading(app, ui, w, if n > 1 { "Line up the selected layers" } else { "Line up in the frame" }, u);
    if n > 1 {
        match grid(app, ui, w, "arrange.to", 130.0, &[("In the frame", None, !each), ("With each other", None, each)], u) {
            Some(i) => {
                each = i == 1;
                ui.data_mut(|d| d.insert_temp(to_each_other, each));
            }
            None => ui.add_space(4.0 * u),
        }
    }
    let cells = EDGES.map(|e| (e.0, Some(e.1), false));
    if let Some((_, _, edge)) = grid(app, ui, w, "arrange.edge", 52.0, &cells, u).and_then(|i| EDGES.get(i)) {
        exec(app, "layer.align", json!({"edge": edge, "to": if each { "selection" } else { "composition" }}));
    }
    if n > 2 {
        kit::heading(app, ui, w, "Even gaps", u);
        let cells = [("Side by side", Some(Icon::SpreadAcross), false), ("One below another", Some(Icon::SpreadDown), false)];
        if let Some(i) = grid(app, ui, w, "arrange.spread", 130.0, &cells, u) {
            exec(app, "layer.distribute", json!({"mode": if i == 0 { "hcenter" } else { "vcenter" }}));
        }
    }
    if n > 1 {
        kit::heading(app, ui, w, "Start one after another", u);
        let mut cells: Vec<(String, Option<Icon>, bool)> = DELAYS.iter().map(|d| (format!("{d} s"), None, false)).collect();
        cells.push(("Full length".into(), None, false));
        match grid(app, ui, w, "arrange.stairs", 82.0, &cells, u) {
            Some(i) if i == DELAYS.len() => {
                exec(app, "layer.sequence", json!({}));
            }
            Some(i) => {
                if let Some(d) = DELAYS.get(i) {
                    stairs(app, *d);
                }
            }
            None => {}
        }
        note(app, ui, w, "In the order you selected them.", u);
    }
    anchor(app, ui, w, u);
}

/// Each selected layer starts `delay` seconds after the one selected before it.
fn stairs(app: &mut EffectcraftApp, delay: f64) {
    let Some(c) = app.session.active_comp() else { return };
    let starts: Vec<(u64, f64)> = app.session.state.selected_layers.iter().filter_map(|id| Some((id.0, c.layer(*id)?.in_point.seconds()))).collect();
    let Some(first) = starts.first().map(|s| s.1) else { return };
    let steps: Vec<Json> = starts
        .iter()
        .enumerate()
        .skip(1)
        .map(|(i, (id, at))| json!({"command": "layer.timing", "params": {"layers": [id], "delta": first + i as f64 * delay - at}}))
        .collect();
    exec(app, "engine.batch", json!({"steps": steps, "label": "Start one after another"}));
}

/// The nine points of a layer's box; the filled one is where it turns and grows from now.
fn anchor(app: &mut EffectcraftApp, ui: &mut Ui, w: f32, u: f32) {
    kit::heading(app, ui, w, "Turns and grows around", u);
    let t = app.tokens;
    let (row, _) = ui.allocate_exact_size(vec2(w, 138.0 * u), Sense::hover());
    let pad = Rect::from_min_size(pos2(row.min.x + 14.0 * u, row.min.y + 2.0 * u), vec2(168.0 * u, 132.0 * u));
    ui.painter().rect_filled(pad, 12.0 * u, t.hover);
    let cell = vec2(pad.width() / 3.0, pad.height() / 3.0);
    let box_r = Rect::from_center_size(pad.center(), cell * 2.0);
    ui.painter().rect_stroke(box_r, 0.0, Stroke::new(1.5 * u, t.text_faint), StrokeKind::Middle);
    let now = current(app);
    for (i, point) in POINTS.iter().enumerate() {
        let c = Rect::from_min_size(pad.min + vec2((i % 3) as f32 * cell.x, (i / 3) as f32 * cell.y), cell);
        let resp = kit::tap(app, ui, c, &format!("mobile.arrange.anchor.{i}"), point);
        let on = now == Some(i);
        let r = if resp.is_pointer_button_down_on() { 9.0 } else { 6.5 } * u;
        ui.painter().circle(c.center(), r, if on { t.accent } else { t.panel_bg }, Stroke::new(1.8 * u, if on { t.accent } else { t.icon }));
        if on {
            ui.painter().circle_filled(c.center(), 2.2 * u, Color32::BLACK);
        }
        if resp.clicked() && !exec(app, "layer.quickSetAnchor", json!({"point": point})) && !(i == 4 && exec(app, "layer.centerAnchor", json!({}))) {
            app.ui.status = "Choose this before the layer's scale or rotation is animated".into();
        }
    }
    let x = pad.max.x + 14.0 * u;
    ui.painter().with_clip_rect(row).text(pos2(x, pad.center().y), Align2::LEFT_CENTER, "The layer stays\nwhere it is.", Tokens::ui(12.0), t.text_dim);
}

/// Which of the nine points the first selected layer's anchor is on.
fn current(app: &EffectcraftApp) -> Option<usize> {
    let id: LayerId = *app.session.state.selected_layers.first()?;
    let cid = app.session.active_comp_id()?;
    let l = app.session.active_comp()?.layer(id)?;
    let now = app.session.time();
    let a = l.props.get("transform/anchor")?.value_at(l.layer_time(now)).components();
    let b =
        effectcraft_engine::render::content_bounds(&effectcraft_engine::render::EvalCtx::new(&app.session.project, cid, app.session.active_comp()?, now), l)?;
    let part = |v: f64, lo: f64, hi: f64| {
        let k = (v - lo) / (hi - lo).max(1e-6) * 2.0;
        let r = k.round();
        ((k - r).abs() < 0.02 && (0.0..=2.0).contains(&r)).then_some(r as usize)
    };
    Some(part(*a.first()?, b[0], b[2])? + 3 * part(*a.get(1)?, b[1], b[3])?)
}

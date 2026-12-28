//! Editing values with a thumb: a row per property (keyframe diamond, name, numbers), numbers
//! that change by dragging them, the dial at the bottom, and the sheets a value may need (keypad,
//! colour, a list, text). The same rows serve every property of every layer, effect and mask, so
//! whatever the engine can animate can be reached here. Every change is an engine command.

use std::cell::RefCell;

use egui::{Align2, Color32, CornerRadius, Id, Mesh, Rect, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
use serde_json::{Value as Json, json};

use effectcraft_engine::keyframe::{Value, key_at};
use effectcraft_engine::project::{Layer, LayerId, Node, ParamUi, PropGroup, props::Property};
use effectcraft_engine::time::Tick;

use crate::mobile_icons::Icon;
use crate::mobile_kit::{self as kit, Btn};
use crate::theme::Tokens;
use crate::{EffectcraftApp, widgets};

/// The number the dial turns: a property and one of its dimensions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Focus {
    pub layer: u64,
    pub uid: u64,
    pub dim: usize,
}

/// Not an engine command: the answer is kept for the page that asked, under the command's field.
const LOCAL: &str = "mobile.local";

/// Not an engine command either: a color typed as a code, for the command in the parameters.
const TYPED_COLOR: &str = "mobile.typedColor";

/// `#408CFF`, `408cff` or `48f` as a color.
fn color_of(text: &str) -> Option<[f32; 3]> {
    let hex = text.trim().trim_start_matches('#');
    let part = |a: usize, n: usize| hex.get(a..a + n).and_then(|h| u8::from_str_radix(&if n == 1 { h.repeat(2) } else { h.to_string() }, 16).ok());
    let n = match hex.len() {
        6 => 2,
        3 => 1,
        _ => return None,
    };
    let c = |i| part(i * n, n).map(|v| f32::from(v) / 255.0);
    Some([c(0)?, c(1)?, c(2)?])
}

/// Ask for text (or a number, on the keypad) for the page itself; `take_local(key)` has the
/// answer once it is given.
pub fn ask_local(app: &mut EffectcraftApp, title: &str, text: &str, numeric: bool, key: &str) {
    let cmd = Cmd::local(key);
    match text.trim().parse::<f64>() {
        Ok(v) if numeric => ask_value(title, v, cmd),
        _ if numeric => ask_value(title, 0.0, cmd),
        _ => ask_text(app, title, text, cmd),
    }
}

pub fn take_local(key: &str) -> Option<String> {
    with(|s| s.local.take_if(|l| l.0 == key)).map(|l| l.1)
}

/// Ask for a colour for the page itself; `take_local_color(key)` has it, also while it is being
/// chosen.
pub fn ask_local_color(title: &str, c: [f32; 3], key: &str) {
    ask_color(title, c, Cmd::local(key));
}

pub fn take_local_color(key: &str) -> Option<[f32; 3]> {
    take_local(key).and_then(|s| serde_json::from_str(&s).ok())
}

/// What the effect list is searched for (empty: not searching).
pub fn find() -> String {
    if let Some(text) = take_local("find") {
        set_find(&text);
    }
    with(|s| s.find.clone())
}

pub fn set_find(text: &str) {
    with(|s| s.find = text.trim().to_string());
}

pub fn ask_find(app: &mut EffectcraftApp, title: &str) {
    ask_local(app, title, "", false, "find");
}

/// A command that takes one value: what a sheet runs when something is chosen.
#[derive(Clone, Debug)]
pub struct Cmd {
    pub id: String,
    pub params: Json,
    pub field: String,
}

impl Cmd {
    /// It takes a name: one line, which is mostly replaced as a whole.
    fn is_name(&self) -> bool {
        matches!(self.id.as_str(), LOCAL | TYPED_COLOR | "layer.rename" | "markers.set" | "project.rename")
    }

    /// Keeps the answer for `take_local(key)`.
    pub fn local(key: &str) -> Cmd {
        Cmd::new(LOCAL, json!({}), key)
    }

    pub fn new(id: &str, params: Json, field: &str) -> Cmd {
        Cmd { id: id.into(), params, field: field.into() }
    }
    fn prop(layer: u64, uid: u64) -> Cmd {
        Cmd::new("prop.set", json!({"layer": layer, "prop": uid}), "value")
    }
    pub fn run(&self, app: &mut EffectcraftApp, v: Json, merge: Option<&str>) {
        if self.id == LOCAL {
            let text = v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string().trim_end_matches(".0").to_string());
            with(|s| s.local = Some((self.field.clone(), text)));
            return;
        }
        if self.id == TYPED_COLOR {
            let Some(c) = v.as_str().and_then(color_of) else { return };
            if with(|s| matches!(s.sheet, Some(Sheet::Color { .. }))) {
                with(|s| s.typed_color = Some(c));
            } else if let Some(id) = self.params.get("id").and_then(Json::as_str) {
                Cmd::new(id, self.params.get("params").cloned().unwrap_or_default(), &self.field).run(app, json!(c), merge);
            }
            return;
        }
        let mut p = self.params.clone();
        if let Some(o) = p.as_object_mut() {
            o.insert(self.field.clone(), v);
            if let Some(m) = merge {
                o.insert("merge".into(), json!(m));
            }
        }
        exec(app, &self.id, p);
    }
}

/// A sheet over the lower part of the screen.
#[derive(Clone)]
enum Sheet {
    Pad { title: String, typed: String, was: f64, to: PadTo },
    Color { title: String, hsv: [f32; 3], first: [f32; 3], cmd: Cmd, session: u64 },
    List { title: String, options: Vec<(String, Json)>, current: usize, cmd: Cmd },
    Text { title: String, text: String, cmd: Cmd, session: u64 },
    Prop { layer: u64, uid: u64 },
}

#[derive(Clone)]
enum PadTo {
    Number(Focus),
    Cmd(Cmd),
}

struct State {
    focus: Option<Focus>,
    sheet: Option<Sheet>,
    /// A number or the dial being dragged: the components at the start, and the distance so far.
    base: Vec<f64>,
    dragged: f32,
    upright: bool,
    session: u64,
    /// How far one step of the dial goes: ×0.1, ×1, ×10.
    rate: usize,
    /// Properties whose numbers were told to keep their proportions, or not to.
    links: std::collections::HashMap<u64, bool>,
    /// A color typed as a code, for the open color sheet.
    typed_color: Option<[f32; 3]>,
    /// When the keypad opened: the second tap of a double tap is not for its keys.
    pad_at: Option<f64>,
    /// The system's text dialog is open for this command.
    asking: Option<Cmd>,
    find: String,
    /// The last answer to `ask_local`: its key and the text.
    local: Option<(String, String)>,
}

impl Default for State {
    fn default() -> Self {
        State {
            focus: None,
            sheet: None,
            base: Vec::new(),
            dragged: 0.0,
            upright: false,
            session: 0,
            rate: 1,
            links: std::collections::HashMap::new(),
            typed_color: None,
            pad_at: None,
            asking: None,
            find: String::new(),
            local: None,
        }
    }
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    STATE.with(|s| f(&mut s.borrow_mut()))
}

const RATES: [f64; 3] = [0.1, 1.0, 10.0];

pub fn exec(app: &mut EffectcraftApp, id: &str, params: Json) -> bool {
    match app.session.execute(id, params) {
        Ok(_) => true,
        Err(e) => {
            app.ui.status = e.to_string();
            false
        }
    }
}

/// Forget the focus and any open sheet (another project or test).
pub fn reset() {
    with(|s| *s = State::default());
}

pub fn set_focus(_app: &EffectcraftApp, layer: u64, uid: u64, dim: usize) {
    with(|s| s.focus = Some(Focus { layer, uid, dim }));
}

/// The number last touched on the selected layer, else its Position (Volume for a sound).
pub fn focus_or_default(app: &EffectcraftApp) -> Option<Focus> {
    let sel = &app.session.state.selected_layers;
    let c = app.session.active_comp()?;
    if let Some(f) = with(|s| s.focus)
        && sel.contains(&LayerId(f.layer))
        && c.layer(LayerId(f.layer)).is_some_and(|l| l.props.find(f.uid).is_some())
    {
        return Some(f);
    }
    let l = c.layer(*sel.first()?)?;
    let p = l.props.prop("transform/position").or_else(|| l.props.prop("audio/levels"))?;
    Some(Focus { layer: l.id.0, uid: p.uid, dim: 0 })
}

pub fn shown(p: &Property, three_d: bool) -> bool {
    p.ui != ParamUi::Hidden && !(p.three_d_only && !three_d) && !(p.two_d_only && three_d)
}

/// The property's name, with the effect, mask or shape it belongs to in front.
/// A group's name as the phone shows it: the engine's own names for the parts of a shape in plain
/// words, and a number only from the second one on. A name the person gave stays as it is.
fn group_name(g: &PropGroup) -> String {
    let Some((base, n)) = g.name.rsplit_once(' ').and_then(|(b, n)| Some((b, n.parse::<u32>().ok()?))) else { return g.name.clone() };
    let polygon = g.prop("type").is_some_and(|p| p.value == Value::Enum(1));
    let plain = match (base, g.match_id.as_str()) {
        ("Rectangle Path", "rect") => "Rectangle",
        ("Ellipse Path", "ellipse") => "Circle",
        ("Polystar Path", "star") if polygon => "Polygon",
        ("Polystar Path", "star") => "Star",
        ("Fill", "fill") => "Fill",
        ("Gradient Fill", "gfill") => "Gradient fill",
        ("Stroke", "stroke") => "Outline",
        ("Gradient Stroke", "gstroke") => "Gradient outline",
        ("Path", "path") => "Path",
        _ => return g.name.clone(),
    };
    if n > 1 { format!("{plain} {n}") } else { plain.to_string() }
}

pub fn label(l: &Layer, p: &Property) -> String {
    let owner = l.props.parent_of(p.uid).filter(|g| g.is_instance() || !matches!(g.match_id.as_str(), "transform" | "text" | "audio" | "cameraOptions"));
    match owner {
        Some(g) if g.uid != l.props.uid && g.name != p.name && !g.name.is_empty() => format!("{}: {}", group_name(g), p.name),
        _ => p.name.clone(),
    }
}

pub fn fmt(v: f64) -> String {
    let r = (v * 100.0).round() / 100.0;
    let r = if r == 0.0 { 0.0 } else { r };
    if r.abs() >= 1000.0 {
        format!("{r:.0}")
    } else if r.abs() >= 100.0 {
        let s = format!("{r:.1}");
        s.trim_end_matches(".0").to_string()
    } else {
        let s = format!("{r:.2}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

/// How many numbers the property shows (none for a colour, a path, a list …).
fn dims(p: &Property, v: &Value, three_d: bool) -> usize {
    match v {
        Value::Scalar(_) if !matches!(p.ui, ParamUi::Mask) => 1,
        Value::Vec2(_) => 2,
        Value::Vec3(_) => {
            if p.shown_dims > 0 {
                usize::from(p.shown_dims).min(3)
            } else if three_d {
                3
            } else {
                2
            }
        }
        _ => 0,
    }
}

pub fn short_value(p: &Property, t: Tick, three_d: bool) -> String {
    let v = p.value_at(t);
    let n = dims(p, &v, three_d);
    if n > 0 {
        return v.components().iter().take(n).map(|x| fmt(if n > 1 { x.round() } else { *x })).collect::<Vec<_>>().join(", ");
    }
    match (&v, &p.ui) {
        (Value::Enum(i), ParamUi::Popup { options }) => options.get(*i as usize).cloned().unwrap_or_default(),
        (Value::Bool(b), _) => if *b { "On" } else { "Off" }.into(),
        (Value::Path(p), _) => format!("{} points", p.vertices.len()),
        _ => String::new(),
    }
}

/// (animated, a keyframe at the current time).
pub fn key_state(app: &EffectcraftApp, layer: u64, uid: u64) -> (bool, bool) {
    let Some(l) = app.session.active_comp().and_then(|c| c.layer(LayerId(layer))) else { return (false, false) };
    let Some(p) = l.props.find(uid) else { return (false, false) };
    (p.is_animated(), key_at(&p.keys, l.layer_time(app.session.time())).is_some())
}

pub fn toggle_key(app: &mut EffectcraftApp, layer: u64, uid: u64) {
    let (animated, _) = key_state(app, layer, uid);
    with(|s| {
        if s.focus.is_none_or(|f| f.layer != layer || f.uid != uid) {
            s.focus = Some(Focus { layer, uid, dim: 0 });
        }
    });
    if animated {
        exec(app, "prop.toggleKey", json!({"layer": layer, "prop": uid}));
    } else {
        exec(app, "prop.toggleAnimation", json!({"layer": layer, "prop": uid, "value": true}));
    }
}

fn nice_step(ui: &ParamUi) -> f64 {
    match ui {
        ParamUi::Slider { slider_min, slider_max, decimals, .. } => {
            let r = (slider_max - slider_min).abs();
            let s = if r <= 2.0 {
                0.01
            } else if r <= 5.0 {
                0.1
            } else if r <= 2000.0 {
                1.0
            } else {
                10.0
            };
            if *decimals == 0 { f64::max(s, 1.0) } else { s }
        }
        _ => 1.0,
    }
}

fn suffix(ui: &ParamUi) -> &'static str {
    match ui {
        ParamUi::Percent => "%",
        ParamUi::Angle => "°",
        _ => "",
    }
}

fn components(app: &EffectcraftApp, f: Focus) -> Option<(Vec<f64>, usize, ParamUi, String)> {
    let l = app.session.active_comp()?.layer(LayerId(f.layer))?;
    let p = l.props.find(f.uid)?;
    let v = p.value_at(l.layer_time(app.session.time()));
    let n = dims(p, &v, l.is_3d());
    (n > f.dim).then(|| (v.components(), n, p.ui.clone(), label(l, p)))
}

/// Whether X and Y of a size keep their proportions; `None` for what is not a size. Scale and a
/// circle do from the start.
fn linked(app: &EffectcraftApp, layer: u64, uid: u64) -> Option<bool> {
    let l = app.session.active_comp()?.layer(LayerId(layer))?;
    let from_start = match l.props.find(uid)?.match_id.as_str() {
        "scale" => true,
        "size" => l.props.parent_of(uid)?.match_id == "ellipse",
        _ => return None,
    };
    Some(with(|s| s.links.get(&uid).copied()).unwrap_or(from_start))
}

/// Set one number of a property from the components it had when the drag began. The others follow
/// when the property keeps its proportions.
fn put(app: &mut EffectcraftApp, f: Focus, base: &[f64], to: f64, merge: Option<&str>) {
    let Some((_, n, _, _)) = components(app, f) else { return };
    let mut v = base.to_vec();
    let linked = n > 1 && linked(app, f.layer, f.uid) == Some(true);
    let was = v.get(f.dim).copied().unwrap_or(0.0);
    for (i, x) in v.iter_mut().enumerate() {
        if i == f.dim {
            *x = to;
        } else if linked && i < n {
            *x = if was.abs() > 1e-9 { *x * to / was } else { to };
        }
    }
    let value = if v.len() == 1 { json!(to) } else { json!(v) };
    Cmd::prop(f.layer, f.uid).run(app, value, merge);
}

/// What a row needs, copied out so drawing may change the project.
struct RowData {
    name: String,
    value: Value,
    n: usize,
    ui: ParamUi,
    animated: bool,
    here: bool,
    driven: bool,
    fixed: bool,
    /// X and Y of a size: whether they keep their proportions.
    linked: Option<bool>,
}

fn row_data(app: &EffectcraftApp, layer: u64, uid: u64) -> Option<RowData> {
    let l = app.session.active_comp()?.layer(LayerId(layer))?;
    let p = l.props.find(uid)?;
    let t = l.layer_time(app.session.time());
    let value = p.value_at(t);
    Some(RowData {
        name: p.name.clone(),
        n: dims(p, &value, l.is_3d()),
        value,
        ui: p.ui.clone(),
        animated: p.is_animated(),
        here: key_at(&p.keys, t).is_some(),
        driven: p.has_expression(),
        fixed: p.static_only,
        linked: linked(app, layer, uid),
    })
}

/// A property's row: diamond, name, values. Also draws the values a drag is changing.
pub fn prop_row(app: &mut EffectcraftApp, ui: &mut Ui, w: f32, layer: u64, uid: u64, u: f32) {
    let Some(d) = row_data(app, layer, uid) else { return };
    let t = app.tokens;
    let (r, _) = ui.allocate_exact_size(vec2(w, 46.0 * u), Sense::hover());
    if !ui.is_rect_visible(r) {
        return;
    }
    let cy = r.center().y;
    ui.painter().line_segment([r.left_bottom(), r.right_bottom()], Stroke::new(1.0, t.separator));
    // The diamond.
    if !d.fixed {
        let kr = Rect::from_min_size(r.min, vec2(42.0 * u, r.height()));
        let resp = kit::tap(app, ui, kr, &format!("mobile.prop.{uid}.key"), "Keyframe here");
        if resp.is_pointer_button_down_on() {
            ui.painter().rect_filled(kr.shrink(4.0 * u), 10.0 * u, t.pressed);
        }
        let c = kr.center();
        let s = 7.0 * u;
        ui.painter().add(Shape::convex_polygon(
            vec![c - vec2(0.0, s), c + vec2(s, 0.0), c + vec2(0.0, s), c - vec2(s, 0.0)],
            if d.here { t.accent } else { Color32::TRANSPARENT },
            Stroke::new(1.8 * u, if d.animated { t.accent } else { t.text_faint }),
        ));
        if resp.clicked() {
            toggle_key(app, layer, uid);
        }
    }
    let cell_h = 36.0 * u;
    let mut right = r.max.x - 10.0 * u;
    match (&d.value, &d.ui) {
        _ if d.n > 0 => {
            let cw = if d.n == 3 { 58.0 } else { 74.0 } * u;
            let comps = d.value.components();
            for dim in (0..d.n).rev() {
                let c = Rect::from_min_size(pos2(right - cw, cy - cell_h / 2.0), vec2(cw, cell_h));
                right -= cw + 6.0 * u;
                let text = format!("{}{}", fmt(comps.get(dim).copied().unwrap_or(0.0)), suffix(&d.ui));
                number(app, ui, c, Focus { layer, uid, dim }, &text, u);
            }
            if let Some(on) = d.linked.filter(|_| d.n > 1) {
                let c = Rect::from_min_size(pos2(right - 34.0 * u, r.min.y), vec2(36.0 * u, r.height()));
                right -= 36.0 * u;
                let resp = kit::tap(app, ui, c, &format!("mobile.prop.{uid}.link"), "Keep proportions");
                crate::mobile_icons::paint(
                    ui.painter(),
                    Rect::from_center_size(c.center(), vec2(17.0 * u, 17.0 * u)),
                    Icon::Link,
                    if on { t.accent } else { t.text_faint },
                );
                if resp.clicked() {
                    with(|s| s.links.insert(uid, !on));
                }
            }
        }
        (Value::Color(c), _) => {
            let c3 = [c[0] as f32, c[1] as f32, c[2] as f32];
            let sw = Rect::from_min_size(pos2(right - 56.0 * u, cy - 15.0 * u), vec2(56.0 * u, 30.0 * u));
            right -= 62.0 * u;
            let resp = kit::tap(app, ui, sw.expand(6.0 * u), &format!("mobile.prop.{uid}.color"), "Color");
            ui.painter().rect_filled(sw, 8.0 * u, widgets::srgb32(c3));
            ui.painter().rect_stroke(sw, 8.0 * u, Stroke::new(1.5 * u, t.text_dim), StrokeKind::Inside);
            if resp.clicked() {
                ask_color(&d.name, c3, Cmd::prop(layer, uid));
            }
        }
        (Value::Bool(on), _) => {
            let sw = Rect::from_min_size(pos2(right - 48.0 * u, cy - 14.0 * u), vec2(48.0 * u, 28.0 * u));
            right -= 54.0 * u;
            if switch(app, ui, sw, *on, &format!("mobile.prop.{uid}.toggle"), &d.name, u) {
                Cmd::prop(layer, uid).run(app, json!(!on), None);
            }
        }
        (Value::Enum(i), ParamUi::Popup { options }) => {
            let cur = options.get(*i as usize).cloned().unwrap_or_default();
            let c = Rect::from_min_size(pos2(right - w * 0.42, cy - cell_h / 2.0), vec2(w * 0.42, cell_h));
            right = c.min.x - 6.0 * u;
            if chooser(app, ui, c, &cur, &format!("mobile.prop.{uid}.list"), u) {
                ask_list(
                    &d.name,
                    options.iter().enumerate().map(|(i, o)| (o.clone(), json!(i))).filter(|(o, _)| !o.is_empty() && o != "(-").collect(),
                    &json!(i),
                    Cmd::prop(layer, uid),
                );
            }
        }
        (Value::Layer(cur), _) => {
            let mut options = vec![("None".to_string(), Json::Null)];
            if let Some(c) = app.session.active_comp() {
                options.extend(c.layers.iter().enumerate().filter(|(_, l)| l.id.0 != layer).map(|(i, l)| (format!("{}  {}", i + 1, l.name), json!(l.id.0))));
            }
            let name = cur.and_then(|id| app.session.active_comp()?.layer(LayerId(id)).map(|l| l.name.clone())).unwrap_or_else(|| "None".into());
            let c = Rect::from_min_size(pos2(right - w * 0.42, cy - cell_h / 2.0), vec2(w * 0.42, cell_h));
            right = c.min.x - 6.0 * u;
            if chooser(app, ui, c, &name, &format!("mobile.prop.{uid}.layer"), u) {
                ask_list(&d.name, options, &json!(cur), Cmd::prop(layer, uid));
            }
        }
        (Value::Path(p), _) => {
            let s = format!("{} points", p.vertices.len());
            let g = ui.painter().text(pos2(right, cy), Align2::RIGHT_CENTER, s, Tokens::ui(12.0), t.text_dim);
            right = g.min.x - 6.0 * u;
        }
        (Value::Str(s), _) => {
            let shown = std::path::Path::new(s).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| s.clone());
            let c = Rect::from_min_size(pos2(right - w * 0.42, cy - cell_h / 2.0), vec2(w * 0.42, cell_h));
            right = c.min.x - 6.0 * u;
            if chooser(app, ui, c, if shown.is_empty() { "None" } else { &shown }, &format!("mobile.prop.{uid}.text"), u)
                && !matches!(d.ui, ParamUi::File { .. })
            {
                ask_text(app, &d.name, s, Cmd::prop(layer, uid));
            }
        }
        _ => {}
    }
    // The name: reset, loop, wiggle, remove keyframes.
    let nr = Rect::from_min_max(pos2(r.min.x + 42.0 * u, r.min.y), pos2(right.max(r.min.x + 80.0 * u), r.max.y));
    let resp = kit::tap(app, ui, nr, &format!("mobile.prop.{uid}.name"), &d.name);
    widgets::text_fit(
        ui.painter(),
        pos2(nr.min.x + 2.0 * u, cy),
        Align2::LEFT_CENTER,
        &d.name,
        Tokens::medium(13.5),
        nr.width() - 4.0 * u,
        if d.driven { t.accent } else { t.text },
    );
    if resp.clicked() {
        with(|s| s.sheet = Some(Sheet::Prop { layer, uid }));
    }
}

/// A switch; returns whether it was tapped.
pub fn switch(app: &mut EffectcraftApp, ui: &mut Ui, r: Rect, on: bool, id: &str, label: &str, u: f32) -> bool {
    let t = app.tokens;
    let resp = kit::tap(app, ui, r.expand(7.0 * u), id, label);
    ui.painter().rect_filled(r, r.height() / 2.0, if on { t.accent } else { t.pressed });
    let x = if on { r.max.x - r.height() / 2.0 } else { r.min.x + r.height() / 2.0 };
    ui.painter().circle_filled(pos2(x, r.center().y), r.height() / 2.0 - 3.0 * u, Color32::WHITE);
    resp.clicked()
}

/// A field that opens a list; returns whether it was tapped.
pub fn chooser(app: &mut EffectcraftApp, ui: &mut Ui, r: Rect, text: &str, id: &str, u: f32) -> bool {
    let t = app.tokens;
    let resp = kit::tap(app, ui, r, id, text);
    ui.painter().rect_filled(r, 8.0 * u, if resp.is_pointer_button_down_on() { t.pressed } else { t.hover });
    widgets::text_fit(ui.painter(), pos2(r.min.x + 10.0 * u, r.center().y), Align2::LEFT_CENTER, text, Tokens::medium(13.0), r.width() - 32.0 * u, t.text);
    crate::mobile_icons::paint(
        ui.painter(),
        Rect::from_center_size(pos2(r.max.x - 13.0 * u, r.center().y), vec2(12.0 * u, 12.0 * u)),
        Icon::ChevronDown,
        t.text_dim,
    );
    resp.clicked()
}

/// One number: drag it sideways to change it, tap it for the dial, tap it again to type.
fn number(app: &mut EffectcraftApp, ui: &mut Ui, r: Rect, f: Focus, text: &str, u: f32) {
    let t = app.tokens;
    let id = format!("mobile.prop.{}.{}", f.uid, f.dim);
    app.auto.add(&id, r, text);
    let resp = ui.interact(r.expand2(vec2(0.0, 5.0 * u)), Id::unique(("m", id.as_str(), f.layer)), Sense::click_and_drag());
    let on = with(|s| s.focus) == Some(f);
    ui.painter().rect_filled(r, 8.0 * u, if resp.is_pointer_button_down_on() { t.pressed } else { t.hover });
    if on {
        ui.painter().rect_stroke(r, 8.0 * u, Stroke::new(2.0 * u, t.accent), StrokeKind::Inside);
    }
    widgets::text_fit(ui.painter(), pos2(r.max.x - 9.0 * u, r.center().y), Align2::RIGHT_CENTER, text, Tokens::mono(13.0), r.width() - 14.0 * u, t.text);
    if resp.clicked() {
        if on {
            ask_number(app, f);
        }
        with(|s| s.focus = Some(f));
    }
    turn(app, ui, &resp, f, u);
}

/// Change `f` by a sideways drag on `resp`; an up-and-down drag scrolls the panel instead.
fn turn(app: &mut EffectcraftApp, ui: &Ui, resp: &egui::Response, f: Focus, u: f32) {
    if resp.drag_started() {
        let d = ui.input(|i| i.pointer.press_origin().zip(i.pointer.latest_pos())).map_or(vec2(1.0, 0.0), |(a, b)| b - a);
        let base = components(app, f).map(|c| c.0).unwrap_or_default();
        with(|s| {
            s.session = s.session.wrapping_add(1);
            s.upright = d.y.abs() > d.x.abs();
            s.dragged = 0.0;
            s.base = base;
            if !s.upright {
                s.focus = Some(f);
            }
        });
    }
    if !resp.dragged() {
        return;
    }
    let d = resp.drag_delta();
    if with(|s| s.upright) {
        ui.scroll_with_delta(vec2(0.0, d.y));
        return;
    }
    let Some((_, _, pui, _)) = components(app, f) else { return };
    let (base, far, session, rate) = with(|s| {
        s.dragged += d.x;
        (s.base.clone(), s.dragged, s.session, RATES[s.rate.min(2)])
    });
    let step = nice_step(&pui) * rate;
    let Some(was) = base.get(f.dim).copied() else { return };
    let steps = f64::from((far / (9.0 * u) * 4.0).round() / 4.0);
    let mut to = was + steps * step;
    // Whole numbers, so round values are easy to hit.
    if step >= 1.0 {
        to = to.round();
    }
    put(app, f, &base, to, Some(&format!("m-value-{session}")));
}

/// The dial for the marked number, across `r`.
pub fn dial(app: &mut EffectcraftApp, ui: &mut Ui, r: Rect, u: f32) {
    let t = app.tokens;
    ui.painter().rect_filled(r, 0.0, t.app_bg);
    ui.painter().line_segment([r.left_top(), r.right_top()], Stroke::new(1.0, t.separator));
    let Some(f) = focus_or_default(app) else { return };
    let Some((v, n, pui, name)) = components(app, f) else {
        ui.painter().text(r.center(), Align2::CENTER_CENTER, "Tap a number to turn it here", Tokens::ui(12.5), t.text_dim);
        return;
    };
    let b = vec2(44.0 * u, r.height());
    let rate = with(|s| s.rate.min(2));
    let step = nice_step(&pui) * RATES[rate];
    let cur = v.get(f.dim).copied().unwrap_or(0.0);
    let minus = Rect::from_min_size(r.min, b);
    let mul = Rect::from_min_size(pos2(r.max.x - b.x, r.min.y), b);
    let plus = Rect::from_min_size(pos2(mul.min.x - b.x, r.min.y), b);
    for (rect, icon, s, id) in [(minus, Icon::Minus, -1.0, "mobile.dial.less"), (plus, Icon::Plus, 1.0, "mobile.dial.more")] {
        if kit::icon_tap(app, ui, rect, icon, if s < 0.0 { "One step less" } else { "One step more" }, false, true, id, u) {
            put(app, f, &v, cur + s * step, None);
        }
    }
    let resp = kit::tap(app, ui, mul, "mobile.dial.rate", "Dial speed");
    ui.painter().text(mul.center(), Align2::CENTER_CENTER, ["×0.1", "×1", "×10"][rate], Tokens::mono(12.5), t.text);
    if resp.clicked() {
        with(|s| s.rate = (rate + 1) % 3);
    }
    let face = Rect::from_min_max(pos2(minus.max.x, r.min.y), pos2(plus.min.x, r.max.y));
    app.auto.add("mobile.dial", face, &name);
    let resp = ui.interact(face, Id::unique("m-dial"), Sense::drag());
    turn(app, ui, &resp, f, u);
    let p = ui.painter().with_clip_rect(face.intersect(ui.clip_rect()));
    let gap = 9.0 * u;
    let half = face.width() / 2.0;
    let at = cur / step;
    let first = (at - f64::from(half / gap)).ceil();
    for k in 0..((face.width() / gap) as usize + 2) {
        let i = first + k as f64;
        let x = face.center().x + ((i - at) as f32) * gap;
        let a = (1.0 - (x - face.center().x).abs() / half).clamp(0.0, 1.0);
        let h = if (i % 10.0).abs() < 1e-6 {
            20.0
        } else if (i % 5.0).abs() < 1e-6 {
            14.0
        } else {
            8.0
        } * u;
        p.line_segment([pos2(x, face.max.y - 6.0 * u - h), pos2(x, face.max.y - 6.0 * u)], Stroke::new(1.5 * u, t.text.gamma_multiply(0.15 + 0.6 * a)));
    }
    p.line_segment([pos2(face.center().x, face.max.y - 32.0 * u), pos2(face.center().x, face.max.y - 3.0 * u)], Stroke::new(3.0 * u, t.accent));
    let axis = if n > 1 { ["  X", "  Y", "  Z"][f.dim.min(2)] } else { "" };
    widgets::text_fit(
        &p,
        pos2(face.center().x, face.min.y + 10.0 * u),
        Align2::CENTER_CENTER,
        &format!("{name}{axis}"),
        Tokens::semibold(12.0),
        face.width() - 8.0 * u,
        t.text,
    );
}

/// A scrolling panel body with the dial under it.
pub fn body(app: &mut EffectcraftApp, ui: &mut Ui, r: Rect, salt: &str, with_dial: bool, u: f32, add: impl FnOnce(&mut EffectcraftApp, &mut Ui, f32)) {
    let dh = if with_dial { 54.0 * u } else { 0.0 };
    let top = Rect::from_min_max(r.min, pos2(r.max.x, r.max.y - dh));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(top).id_salt(("m-panel-body", salt)));
    child.set_clip_rect(top.intersect(ui.clip_rect()));
    egui::ScrollArea::vertical().id_salt(("m-panel-scroll", salt)).auto_shrink([false, false]).show(&mut child, |ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        add(app, ui, top.width());
    });
    if with_dial {
        dial(app, ui, Rect::from_min_max(pos2(r.min.x, top.max.y), r.max), u);
    }
}

fn collect(g: &PropGroup, three_d: bool, depth: usize, out: &mut Vec<(Option<String>, u64)>) {
    if depth > 8 {
        return;
    }
    for n in &g.children {
        match n {
            Node::Prop(p) if shown(p, three_d) => out.push((None, p.uid)),
            Node::Group(s) => {
                let at = out.len();
                out.push((Some(group_name(s)), s.uid));
                collect(s, three_d, depth + 1, out);
                if out.len() == at + 1 {
                    out.truncate(at);
                }
            }
            Node::Prop(_) => {}
        }
    }
}

fn find_group<'a>(root: &'a PropGroup, group: &str) -> Option<&'a PropGroup> {
    match group.strip_prefix('@').and_then(|n| n.parse().ok()) {
        Some(uid) => root.find_group(uid),
        None => root.group(group),
    }
}

/// Put the dial on a number of `group` when it is on something outside it, so a tool's dial
/// always turns one of that tool's own numbers.
pub fn focus_in(app: &EffectcraftApp, layer: u64, group: &str) {
    let Some(l) = app.session.active_comp().and_then(|c| c.layer(LayerId(layer))) else { return };
    let Some(g) = find_group(&l.props, group) else { return };
    if with(|s| s.focus).is_some_and(|f| f.layer == layer && g.find(f.uid).is_some()) {
        return;
    }
    let mut rows = Vec::new();
    collect(g, l.is_3d(), 0, &mut rows);
    let t = l.layer_time(app.session.time());
    let first = rows.iter().filter(|r| r.0.is_none()).find(|r| g.find(r.1).is_some_and(|p| !p.static_only && dims(p, &p.value_at(t), l.is_3d()) > 0));
    if let Some((_, uid)) = first {
        set_focus(app, layer, *uid, 0);
    }
}

/// Every property under `group` (a path such as `transform`, or `@uid`), with headings.
pub fn group_rows(app: &mut EffectcraftApp, ui: &mut Ui, w: f32, layer: u64, group: &str, u: f32) -> usize {
    let mut rows = Vec::new();
    if let Some(l) = app.session.active_comp().and_then(|c| c.layer(LayerId(layer)))
        && let Some(g) = find_group(&l.props, group)
    {
        collect(g, l.is_3d(), 0, &mut rows);
    }
    draw_rows(app, ui, w, layer, rows, u)
}

fn draw_rows(app: &mut EffectcraftApp, ui: &mut Ui, w: f32, layer: u64, rows: Vec<(Option<String>, u64)>, u: f32) -> usize {
    let n = rows.len();
    // A group that only holds other groups needs no heading of its own.
    let bare: Vec<bool> = (0..n).map(|i| rows.get(i).is_some_and(|r| r.0.is_some()) && rows.get(i + 1).is_none_or(|r| r.0.is_some())).collect();
    for ((head, uid), bare) in rows.into_iter().zip(bare) {
        if bare {
            continue;
        }
        match head {
            Some(name) => kit::heading(app, ui, w, &name, u),
            None => prop_row(app, ui, w, layer, uid, u),
        }
    }
    n
}

/// The settings of a shape that are seldom needed: shown only when asked for, or when they are
/// animated.
const SELDOM: [&str; 9] = ["composite", "rule", "miter", "cap", "join", "mode", "position", "highlightLength", "highlightAngle"];

/// Where a part of a shape stands in its list: colours first, then the form, then what changes it.
fn shape_place(id: &str) -> u8 {
    match id {
        "fill" | "gfill" => 0,
        "stroke" | "gstroke" => 1,
        "rect" | "ellipse" | "star" | "path" => 2,
        "group" => 4,
        _ => 3,
    }
}

fn collect_shape(g: &PropGroup, all: bool, depth: usize, out: &mut Vec<(Option<String>, u64)>) {
    if depth > 8 {
        return;
    }
    let corners = g.prop("perCorner").is_some_and(|p| p.value == Value::Bool(true));
    let touched = |p: &Property| !p.keys.is_empty() || p.expr.is_some();
    for n in &g.children {
        let Node::Prop(p) = n else { continue };
        let id = p.match_id.as_str();
        let of_corner = id.ends_with("Roundness") && matches!(id.get(..3), Some("top" | "bot"));
        let idle = if of_corner { !corners } else { id == "roundness" && corners };
        let seldom = SELDOM.contains(&id) || (id == "perCorner" && !corners);
        if shown(p, false) && (touched(p) || !(idle || !all && seldom)) {
            out.push((None, p.uid));
        }
    }
    let mut groups: Vec<&PropGroup> = g.children.iter().filter_map(|n| if let Node::Group(s) = n { Some(s) } else { None }).collect();
    groups.sort_by_key(|s| shape_place(&s.match_id));
    for s in groups {
        let extra = matches!(s.match_id.as_str(), "dashes" | "taper" | "wave") || (s.match_id == "transform" && g.match_id == "group");
        let mut any = false;
        s.walk("", &mut |_, p| any |= touched(p));
        if extra && !all && !any {
            continue;
        }
        let at = out.len();
        out.push((Some(group_name(s)), s.uid));
        collect_shape(s, all, depth + 1, out);
        if out.len() == at + 1 {
            out.truncate(at);
        }
    }
}

/// A shape layer's settings in the order a phone needs them; without `all` only the usual ones.
pub fn shape_rows(app: &mut EffectcraftApp, ui: &mut Ui, w: f32, layer: u64, all: bool, u: f32) -> usize {
    let mut rows = Vec::new();
    if let Some(g) = app.session.active_comp().and_then(|c| c.layer(LayerId(layer))).and_then(|l| l.props.group("contents")) {
        collect_shape(g, all, 0, &mut rows);
    }
    draw_rows(app, ui, w, layer, rows, u)
}

// ------------------------------------------------------------------------------------------------
// Sheets
// ------------------------------------------------------------------------------------------------

fn ask_number(app: &EffectcraftApp, f: Focus) {
    if let Some((v, _, _, name)) = components(app, f) {
        let was = v.get(f.dim).copied().unwrap_or(0.0);
        with(|s| s.sheet = Some(Sheet::Pad { title: name, typed: String::new(), was, to: PadTo::Number(f) }));
    }
}

/// The keypad for a number that is not a property (speed, a frame rate …).
pub fn ask_value(title: &str, was: f64, cmd: Cmd) {
    with(|s| s.sheet = Some(Sheet::Pad { title: title.into(), typed: String::new(), was, to: PadTo::Cmd(cmd) }));
}

pub fn ask_color(title: &str, c: [f32; 3], cmd: Cmd) {
    let hsv = widgets::rgb_to_hsv(c);
    with(|s| {
        s.session = s.session.wrapping_add(1);
        s.sheet = Some(Sheet::Color { title: title.into(), hsv, first: c, cmd, session: s.session });
    });
}

pub fn ask_list(title: &str, options: Vec<(String, Json)>, current: &Json, cmd: Cmd) {
    let current = options.iter().position(|(_, v)| v == current).unwrap_or(usize::MAX);
    with(|s| s.sheet = Some(Sheet::List { title: title.into(), options, current, cmd }));
}

/// Ask for text: the phone's own text dialog where there is one, else a sheet at the top.
pub fn ask_text(app: &mut EffectcraftApp, title: &str, text: &str, cmd: Cmd) {
    if app.hooks.phone.edit_text.as_ref().is_some_and(|open| open(title, text)) {
        with(|s| s.asking = Some(cmd));
        return;
    }
    with(|s| {
        s.session = s.session.wrapping_add(1);
        s.sheet = Some(Sheet::Text { title: title.into(), text: text.into(), cmd, session: s.session });
    });
}

pub fn sheet_open() -> bool {
    with(|s| s.sheet.is_some())
}

pub fn close_sheet() {
    with(|s| s.sheet = None);
}

/// Draw the open sheet, if any, inside `bounds`. Call last, above everything else.
pub fn sheets(app: &mut EffectcraftApp, ctx: &egui::Context, bounds: Rect, u: f32) {
    // The system text dialog answered.
    if with(|s| s.asking.is_some()) {
        ctx.request_repaint_after(std::time::Duration::from_millis(250));
        if let Some(answer) = app.hooks.phone.take_text.as_ref().and_then(|take| take())
            && let Some(cmd) = with(|s| s.asking.take())
            && let Some(text) = answer
        {
            cmd.run(app, json!(text), None);
        }
    }
    let Some(sheet) = with(|s| s.sheet.take()) else { return };
    if !matches!(sheet, Sheet::Pad { .. }) {
        with(|s| s.pad_at = None);
    }
    let keep = match sheet {
        Sheet::Pad { title, typed, was, to } => pad(app, ctx, bounds, u, title, typed, was, to),
        Sheet::Color { title, hsv, first, cmd, session } => color(app, ctx, bounds, u, title, hsv, first, cmd, session),
        Sheet::List { title, options, current, cmd } => list(app, ctx, bounds, u, title, options, current, cmd),
        Sheet::Text { title, text, cmd, session } => text_sheet(app, ctx, bounds, u, title, text, cmd, session),
        Sheet::Prop { layer, uid } => prop_menu(app, ctx, bounds, u, layer, uid),
    };
    with(|s| {
        // A choice may have opened the next sheet.
        if s.sheet.is_none() {
            s.sheet = keep;
        }
        if !matches!(s.sheet, Some(Sheet::Pad { .. })) {
            s.pad_at = None;
        }
    });
}

/// The sheet's title and close button; returns the room under them and whether to close.
fn head(app: &mut EffectcraftApp, ui: &mut Ui, inner: Rect, title: &str, u: f32) -> (Rect, bool) {
    let t = app.tokens;
    let h = 40.0 * u;
    widgets::text_fit(
        ui.painter(),
        pos2(inner.min.x + 6.0 * u, inner.min.y + h / 2.0),
        Align2::LEFT_CENTER,
        title,
        Tokens::semibold(16.0),
        inner.width() - 60.0 * u,
        t.text,
    );
    let x = Rect::from_min_size(pos2(inner.max.x - 44.0 * u, inner.min.y), vec2(44.0 * u, h));
    let close = kit::icon_tap(app, ui, x, Icon::Close, "Close", false, true, "mobile.sheet.close", u);
    (Rect::from_min_max(pos2(inner.min.x, inner.min.y + h + 4.0 * u), inner.max), close)
}

#[allow(clippy::too_many_arguments)]
fn pad(app: &mut EffectcraftApp, ctx: &egui::Context, bounds: Rect, u: f32, title: String, mut typed: String, was: f64, to: PadTo) -> Option<Sheet> {
    let t = app.tokens;
    let (mut done, mut ok) = (false, false);
    let now = ctx.input(|i| i.time);
    let opened = with(|s| *s.pad_at.get_or_insert(now));
    let h = (380.0 * u).min(bounds.height());
    let out = kit::sheet(t, ctx, "m-pad", bounds, h, u, |ui, inner| {
        let (r, close) = head(app, ui, inner, &title, u);
        done = close;
        let field = Rect::from_min_size(r.min, vec2(r.width(), 44.0 * u));
        ui.painter().rect_filled(field, 10.0 * u, t.app_bg);
        let (s, c) = if typed.is_empty() { (fmt(was), t.text_faint) } else { (typed.clone(), t.text) };
        ui.painter().text(pos2(field.max.x - 14.0 * u, field.center().y), Align2::RIGHT_CENTER, s, Tokens::mono(20.0), c);
        let keys = ["7", "8", "9", "⌫", "4", "5", "6", "−", "1", "2", "3", "C", "0", ".", "00", "OK"];
        let g = 7.0 * u;
        let grid = Rect::from_min_max(pos2(r.min.x, field.max.y + g), r.max);
        let (cw, ch) = ((grid.width() - 3.0 * g) / 4.0, (grid.height() - 3.0 * g) / 4.0);
        for (i, k) in keys.iter().enumerate() {
            let c = Rect::from_min_size(pos2(grid.min.x + (i % 4) as f32 * (cw + g), grid.min.y + (i / 4) as f32 * (ch + g)), vec2(cw, ch));
            let resp = kit::tap(app, ui, c, &format!("mobile.pad.{k}"), k);
            let main = *k == "OK";
            let fill = if main {
                t.accent
            } else if resp.is_pointer_button_down_on() {
                t.pressed
            } else {
                t.hover
            };
            ui.painter().rect_filled(c, 10.0 * u, fill);
            // The two symbols are drawn, so no font needs to have them.
            match *k {
                "⌫" => crate::mobile_icons::paint(ui.painter(), Rect::from_center_size(c.center(), vec2(20.0 * u, 20.0 * u)), Icon::ChevronLeft, t.text),
                "−" => {
                    ui.painter().text(c.center(), Align2::CENTER_CENTER, "+/-", Tokens::semibold(16.0), t.text);
                }
                _ => {
                    ui.painter().text(c.center(), Align2::CENTER_CENTER, *k, Tokens::semibold(18.0), if main { kit::ON_ACCENT } else { t.text });
                }
            }
            if resp.clicked() && now - opened > 0.25 {
                match *k {
                    "OK" => ok = true,
                    "⌫" => {
                        typed.pop();
                    }
                    "C" => typed.clear(),
                    "−" => {
                        if typed.is_empty() {
                            typed = fmt(was);
                        }
                        typed = typed.strip_prefix('-').map_or_else(|| format!("-{typed}"), str::to_string);
                    }
                    "." if typed.contains('.') => {}
                    k if typed.len() < 10 => typed.push_str(k),
                    _ => {}
                }
            }
        }
    });
    if ok {
        if let Ok(v) = typed.parse::<f64>() {
            match to {
                PadTo::Number(f) => {
                    let base = components(app, f).map(|c| c.0).unwrap_or_default();
                    put(app, f, &base, v, None);
                }
                PadTo::Cmd(c) => c.run(app, json!(v), None),
            }
        }
        return None;
    }
    (!done && !out).then_some(Sheet::Pad { title, typed, was, to })
}

const SWATCHES: [[u8; 3]; 14] = [
    [255, 255, 255],
    [0, 0, 0],
    [128, 128, 128],
    [239, 68, 68],
    [249, 115, 22],
    [250, 204, 21],
    [132, 204, 22],
    [34, 197, 94],
    [20, 184, 166],
    [14, 165, 233],
    [59, 130, 246],
    [139, 92, 246],
    [217, 70, 239],
    [244, 114, 182],
];

#[allow(clippy::too_many_arguments)]
fn color(
    app: &mut EffectcraftApp,
    ctx: &egui::Context,
    bounds: Rect,
    u: f32,
    title: String,
    mut hsv: [f32; 3],
    first: [f32; 3],
    cmd: Cmd,
    session: u64,
) -> Option<Sheet> {
    let t = app.tokens;
    let mut close = false;
    let was = hsv;
    if let Some(c) = with(|s| s.typed_color.take()) {
        hsv = widgets::rgb_to_hsv(c);
    }
    let wide = bounds.width() > bounds.height();
    let h = (if wide { 300.0 } else { 372.0 } * u).min(bounds.height());
    // Clear, so the result shows in the preview while choosing.
    let out = kit::sheet_clear(t, ctx, "m-color", bounds, h, u, |ui, inner| {
        let (r, x) = head(app, ui, inner, &title, u);
        close = x;
        let foot = 88.0 * u;
        let hue_h = 30.0 * u;
        let sv = Rect::from_min_max(r.min, pos2(r.max.x, (r.max.y - foot - hue_h - 12.0 * u).max(r.min.y + 40.0 * u)));
        let hue = Rect::from_min_size(pos2(r.min.x, sv.max.y + 10.0 * u), vec2(r.width(), hue_h));
        let pure = widgets::srgb32(widgets::hsv_to_rgb([hsv[0], 1.0, 1.0]));
        let mut m = Mesh::default();
        // White to the pure hue, then black from below, as two gradients.
        for (a, b, c, d) in [(Color32::WHITE, pure, pure, Color32::WHITE), (Color32::TRANSPARENT, Color32::TRANSPARENT, Color32::BLACK, Color32::BLACK)] {
            let i = m.vertices.len() as u32;
            m.colored_vertex(sv.left_top(), a);
            m.colored_vertex(sv.right_top(), b);
            m.colored_vertex(sv.right_bottom(), c);
            m.colored_vertex(sv.left_bottom(), d);
            m.add_triangle(i, i + 1, i + 2);
            m.add_triangle(i, i + 2, i + 3);
        }
        ui.painter().add(Shape::mesh(m));
        let mut m = Mesh::default();
        for i in 0..=24 {
            let f = i as f32 / 24.0;
            let c = widgets::srgb32(widgets::hsv_to_rgb([f.min(0.9999), 1.0, 1.0]));
            m.colored_vertex(pos2(hue.min.x + hue.width() * f, hue.min.y), c);
            m.colored_vertex(pos2(hue.min.x + hue.width() * f, hue.max.y), c);
            if i > 0 {
                let k = i * 2;
                m.add_triangle(k - 2, k - 1, k);
                m.add_triangle(k - 1, k, k + 1);
            }
        }
        ui.painter().add(Shape::mesh(m));
        app.auto.add("mobile.color.sv", sv, "Shade");
        app.auto.add("mobile.color.hue", hue, "Hue");
        let on_sv = ui.interact(sv, Id::unique("m-color-sv"), Sense::click_and_drag());
        let on_hue = ui.interact(hue.expand2(vec2(0.0, 5.0 * u)), Id::unique("m-color-hue"), Sense::click_and_drag());
        if let Some(p) = on_sv.interact_pointer_pos() {
            hsv[1] = ((p.x - sv.min.x) / sv.width().max(1.0)).clamp(0.0, 1.0);
            hsv[2] = 1.0 - ((p.y - sv.min.y) / sv.height().max(1.0)).clamp(0.0, 1.0);
        }
        if let Some(p) = on_hue.interact_pointer_pos() {
            hsv[0] = ((p.x - hue.min.x) / hue.width().max(1.0)).clamp(0.0, 0.9999);
        }
        let now = widgets::srgb32(widgets::hsv_to_rgb(hsv));
        for (c, fill) in
            [(pos2(sv.min.x + hsv[1] * sv.width(), sv.max.y - hsv[2] * sv.height()), now), (pos2(hue.min.x + hsv[0] * hue.width(), hue.center().y), pure)]
        {
            let c = pos2(c.x.clamp(r.min.x + 12.0 * u, r.max.x - 12.0 * u), c.y.clamp(sv.min.y + 12.0 * u, hue.max.y));
            ui.painter().circle_filled(c, 12.0 * u, fill);
            ui.painter().circle_stroke(c, 12.0 * u, Stroke::new(3.0 * u, Color32::WHITE));
            ui.painter().circle_stroke(c, 14.0 * u, Stroke::new(1.0 * u, Color32::from_black_alpha(140)));
        }
        // Before and after, then the swatches.
        let y = hue.max.y + 10.0 * u;
        let two = Rect::from_min_size(pos2(r.min.x, y), vec2(76.0 * u, 34.0 * u));
        let (l, rr) = two.split_left_right_at_fraction(0.5);
        let c = (8.0 * u) as u8;
        ui.painter().rect_filled(l, CornerRadius { nw: c, sw: c, ne: 0, se: 0 }, widgets::srgb32(first));
        ui.painter().rect_filled(rr, CornerRadius { nw: 0, sw: 0, ne: c, se: c }, now);
        if kit::tap(app, ui, l, "mobile.color.before", "Before").clicked() {
            hsv = widgets::rgb_to_hsv(first);
        }
        // The code can be typed.
        let code = format!("#{}", widgets::srgb_hex(widgets::hsv_to_rgb(hsv)).trim_start_matches('#').to_uppercase());
        let field = Rect::from_min_size(pos2(two.max.x + 8.0 * u, y), vec2(104.0 * u, 34.0 * u));
        let resp = kit::tap(app, ui, field, "mobile.color.code", "Color code");
        ui.painter().rect_filled(field, 8.0 * u, if resp.is_pointer_button_down_on() { t.pressed } else { t.hover });
        ui.painter().text(field.center(), Align2::CENTER_CENTER, &code, Tokens::mono(14.0), t.text);
        if resp.clicked() {
            ask_text(app, "Color code", &code, Cmd::new(TYPED_COLOR, json!({"id": cmd.id, "params": cmd.params}), &cmd.field));
        }
        let gap = 5.0 * u;
        let n = SWATCHES.len() as f32;
        let sw = ((r.width() - gap * (n - 1.0)) / n).min(40.0 * u);
        for (i, s) in SWATCHES.iter().enumerate() {
            let c = Rect::from_min_size(pos2(r.min.x + i as f32 * (sw + gap), two.max.y + 8.0 * u), vec2(sw, 34.0 * u));
            let resp = kit::tap(app, ui, c, &format!("mobile.color.{i}"), "Swatch");
            ui.painter().rect_filled(c, 6.0 * u, Color32::from_rgb(s[0], s[1], s[2]));
            ui.painter().rect_stroke(c, 6.0 * u, Stroke::new(1.0, t.separator), StrokeKind::Inside);
            if resp.clicked() {
                hsv = widgets::rgb_to_hsv([f32::from(s[0]) / 255.0, f32::from(s[1]) / 255.0, f32::from(s[2]) / 255.0]);
            }
        }
    });
    if hsv != was {
        let c = widgets::hsv_to_rgb(hsv);
        cmd.run(app, json!([c[0], c[1], c[2]]), Some(&format!("m-color-{session}")));
    }
    (!close && !out).then_some(Sheet::Color { title, hsv, first, cmd, session })
}

#[allow(clippy::too_many_arguments)]
fn list(
    app: &mut EffectcraftApp,
    ctx: &egui::Context,
    bounds: Rect,
    u: f32,
    title: String,
    options: Vec<(String, Json)>,
    current: usize,
    cmd: Cmd,
) -> Option<Sheet> {
    let t = app.tokens;
    let mut close = false;
    let mut pick = None;
    let row = 46.0 * u;
    let h = (options.len() as f32 * row + 84.0 * u).min(bounds.height() * 0.72);
    let first = ctx.data_mut(|d| {
        let id = Id::unique("m-list-first");
        let was: Option<String> = d.get_temp(id);
        d.insert_temp(id, title.clone());
        was.as_deref() != Some(title.as_str())
    });
    let out = kit::sheet(t, ctx, "m-list", bounds, h, u, |ui, inner| {
        let (r, x) = head(app, ui, inner, &title, u);
        close = x;
        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(r).id_salt("m-list-body"));
        c.set_clip_rect(r);
        let mut area = egui::ScrollArea::vertical().id_salt(("m-list-scroll", title.as_str())).auto_shrink([false, false]);
        if first && current != usize::MAX {
            area = area.vertical_scroll_offset((current as f32 * row - r.height() / 2.0).max(0.0));
        }
        area.show_rows(&mut c, row, options.len(), |ui, range| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for i in range {
                let Some((name, _)) = options.get(i) else { continue };
                if kit::list_row(app, ui, r.width(), row, None, name, None, Some(i == current), true, &format!("mobile.list.{i}"), u) {
                    pick = Some(i);
                }
            }
        });
    });
    if let Some((_, v)) = pick.and_then(|i| options.get(i)) {
        cmd.run(app, v.clone(), None);
        close = true;
    }
    if close || out {
        ctx.data_mut(|d| d.remove::<String>(Id::unique("m-list-first")));
        return None;
    }
    Some(Sheet::List { title, options, current, cmd })
}

#[allow(clippy::too_many_arguments)]
fn text_sheet(app: &mut EffectcraftApp, ctx: &egui::Context, bounds: Rect, u: f32, title: String, mut text: String, cmd: Cmd, session: u64) -> Option<Sheet> {
    let t = app.tokens;
    let mut close = kit::scrim(ctx, "m-text-scrim", bounds, 140);
    let was = text.clone();
    // At the top: a keyboard covers the bottom.
    let r = Rect::from_min_size(bounds.min, vec2(bounds.width(), (190.0 * u).min(bounds.height())));
    kit::overlay(ctx, "m-text", r, |ui| {
        ui.painter().rect_filled(r, 0.0, t.panel_bg);
        let inner = r.shrink(10.0 * u);
        let (b, x) = head(app, ui, inner, &title, u);
        let field = Rect::from_min_max(b.min, pos2(b.max.x, b.max.y - 48.0 * u));
        ui.painter().rect_filled(field, 10.0 * u, t.app_bg);
        app.auto.add("mobile.text.field", field, "Text");
        let id = Id::unique(("m-text-edit", session));
        let edit = if cmd.is_name() { egui::TextEdit::singleline(&mut text) } else { egui::TextEdit::multiline(&mut text).desired_rows(2) };
        let resp = ui.put(field.shrink(8.0 * u), edit.font(Tokens::ui(16.0)).frame(egui::Frame::NONE).id(id));
        close |= cmd.is_name() && resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let seen = Id::unique(("m-text-focus", session));
        if !ui.data(|d| d.get_temp::<bool>(seen)).unwrap_or(false) {
            resp.request_focus();
            crate::widgets::select_all(ctx, id, &text);
            ui.data_mut(|d| d.insert_temp(seen, true));
        }
        let ok = Rect::from_min_size(pos2(b.max.x - 110.0 * u, b.max.y - 40.0 * u), vec2(110.0 * u, 40.0 * u));
        close |= x | kit::button(app, ui, ok, "Done", Btn::Primary, true, "mobile.text.done", u);
    });
    if text != was {
        cmd.run(app, json!(text), Some(&format!("m-text-{session}")));
    }
    (!close).then_some(Sheet::Text { title, text, cmd, session })
}

/// What a property's name opens.
const MOVES: [(&str, &str, &str); 5] = [
    ("Loop", "Repeat its keyframes from the start", "loopOut(\"cycle\")"),
    ("Loop back and forth", "Play its keyframes forwards, then backwards", "loopOut(\"pingpong\")"),
    ("Carry on", "Keep going at the last speed", "loopOut(\"continue\")"),
    ("Wiggle a little", "2 times a second, by 15", "wiggle(2, 15)"),
    ("Shake", "8 times a second, by 30", "wiggle(8, 30)"),
];

fn prop_menu(app: &mut EffectcraftApp, ctx: &egui::Context, bounds: Rect, u: f32, layer: u64, uid: u64) -> Option<Sheet> {
    let t = app.tokens;
    let (name, expr, animated) = app
        .session
        .active_comp()
        .and_then(|c| c.layer(LayerId(layer)))
        .and_then(|l| l.props.find(uid).map(|p| (label(l, p), p.expr.as_ref().filter(|e| e.enabled).map(|e| e.text.clone()), p.is_animated())))?;
    let mut close = false;
    let mut act: Option<(&str, Json)> = None;
    let row = 50.0 * u;
    let h = (row * (MOVES.len() as f32 + 3.0) + 84.0 * u).min(bounds.height() * 0.8);
    let mut write = false;
    let out = kit::sheet(t, ctx, "m-prop-menu", bounds, h, u, |ui, inner| {
        let (r, x) = head(app, ui, inner, &name, u);
        close = x;
        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(r).id_salt("m-prop-menu-body"));
        c.set_clip_rect(r);
        egui::ScrollArea::vertical().id_salt("m-prop-menu-scroll").auto_shrink([false, false]).show(&mut c, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (i, (what, _, text)) in MOVES.iter().enumerate() {
                let on = expr.as_deref() == Some(*text);
                // Looping needs keyframes to repeat.
                let usable = animated || !text.starts_with("loop");
                if kit::list_row(
                    app,
                    ui,
                    r.width(),
                    row,
                    None,
                    what,
                    if usable { None } else { Some("needs keyframes") },
                    Some(on),
                    usable,
                    &format!("mobile.propmenu.{i}"),
                    u,
                ) {
                    act = Some(("prop.setExpression", json!({"layer": layer, "prop": uid, "expression": if on { "" } else { *text }})));
                }
            }
            let own = expr.as_deref().is_some_and(|e| !MOVES.iter().any(|m| m.2 == e));
            if kit::list_row(app, ui, r.width(), row, None, "Expression…", None, Some(own), true, "mobile.propmenu.expression", u) {
                write = true;
            }
            if kit::list_row(app, ui, r.width(), row, Some(Icon::Trash), "Remove all keyframes", None, None, animated, "mobile.propmenu.clear", u) {
                act = Some(("prop.toggleAnimation", json!({"layer": layer, "prop": uid, "value": false})));
            }
            if kit::list_row(app, ui, r.width(), row, Some(Icon::Undo), "Reset", None, None, true, "mobile.propmenu.reset", u) {
                act = Some(("prop.reset", json!({"layer": layer, "prop": uid})));
            }
        });
    });
    if write {
        ask_text(app, "Expression", expr.as_deref().unwrap_or(""), Cmd::new("prop.setExpression", json!({"layer": layer, "prop": uid}), "expression"));
        return None;
    }
    if let Some((id, p)) = act {
        exec(app, id, p);
        close = true;
    }
    (!close && !out).then_some(Sheet::Prop { layer, uid })
}

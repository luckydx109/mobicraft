//! The bar at the bottom of the phone editor and the tools it opens. The bar follows the
//! selection: nothing selected shows things to add, a layer shows its own tools, keyframes show
//! easing, and a drawing tool shows its variants and Done. A tool opens in the lower half in
//! place of the timeline, so the picture stays in view. Every change is an engine command.

use egui::{Align2, Id, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use serde_json::{Value as Json, json};

use effectcraft_engine::commands::text_edit::layer_doc;
use effectcraft_engine::keyframe::{Interp, side_ease, spatial_segment_length};
use effectcraft_engine::project::{ItemKind, Layer, LayerId, LayerSource, props::GroupKind};

use crate::mobile_icons::Icon;
use crate::mobile_kit::{self as kit, Btn};
use crate::mobile_props::{self as props, Cmd, exec};
use crate::mobile_timeline as tl;
use crate::state::Tool;
use crate::theme::Tokens;
use crate::{EffectcraftApp, widgets};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Panel {
    Add,
    Transform,
    Motion,
    Effects,
    AddEffect,
    Text,
    Shape,
    Color,
    Blend,
    Mask,
    Graph,
    Speed,
    Audio,
    Parent,
    Camera,
    Layer,
    Styles,
    Arrange,
    Markers,
    History,
    /// The project's files and compositions.
    Files,
    /// How the preview looks.
    View,
    Tools,
}

impl Panel {
    pub fn title(self) -> &'static str {
        match self {
            Panel::Add => "Add",
            Panel::Transform => "Transform",
            Panel::Effects => "Effects",
            Panel::AddEffect => "Add an effect",
            Panel::Text => "Text",
            Panel::Shape => "Shape",
            Panel::Color => "Color",
            Panel::Blend => "Blend",
            Panel::Mask => "Masks",
            Panel::Graph => "Graph",
            Panel::Speed => "Speed",
            Panel::Audio => "Audio",
            Panel::Parent => "Parent and matte",
            Panel::Motion => "Motion",
            Panel::Camera => "Camera and light",
            Panel::Layer => "Layer",
            Panel::Styles => "Shadow, glow and stroke",
            Panel::Arrange => "Line up",
            Panel::Files => "Project files",
            Panel::View => "Preview",
            Panel::Markers => "Markers",
            Panel::History => "History",
            Panel::Tools => "All tools",
        }
    }
    /// Whether the panel works on the selected layer (and so closes without one).
    pub fn needs_layer(self) -> bool {
        !matches!(self, Panel::Add | Panel::Markers | Panel::History | Panel::Files | Panel::View | Panel::Tools | Panel::AddEffect)
    }
    fn dial(self) -> bool {
        matches!(self, Panel::Transform | Panel::Effects | Panel::Shape | Panel::Mask | Panel::Audio | Panel::Camera | Panel::Styles | Panel::Speed)
    }
}

/// What the shell does after a tap here.
#[derive(Clone, Debug, PartialEq)]
pub enum Go {
    Open(Panel),
    Close,
    Media,
    /// Add an audio file.
    Sound,
    CompSettings,
    NewComp,
    /// One of the desktop panels, by its name in the shell's list.
    Section(&'static str),
    /// A desktop menu, by name.
    Menu(String),
}

/// What a button of the bar does.
#[derive(Clone)]
enum Do {
    Go(Go),
    Run(&'static str, Json),
    ManyOff,
    ToolDone,
    Pick(Tool),
}

struct Dock {
    id: &'static str,
    label: &'static str,
    icon: Icon,
    act: Do,
}

fn open(id: &'static str, label: &'static str, icon: Icon, p: Panel) -> Option<Dock> {
    Some(Dock { id, label, icon, act: Do::Go(Go::Open(p)) })
}
fn cmd(id: &'static str, label: &'static str, icon: Icon, c: &'static str, p: Json) -> Option<Dock> {
    Some(Dock { id, label, icon, act: Do::Run(c, p) })
}

/// The selected layer (the first of several).
pub fn selected(app: &EffectcraftApp) -> Option<(&Layer, u64)> {
    let id = *app.session.state.selected_layers.first()?;
    app.session.active_comp()?.layer(id).map(|l| (l, id.0))
}

fn has_audio(app: &EffectcraftApp, l: &Layer) -> bool {
    match &l.source {
        LayerSource::Footage { item } => match app.session.project.item(*item).map(|i| &i.kind) {
            Some(ItemKind::Footage(f)) => f.has_audio,
            _ => false,
        },
        LayerSource::Comp { .. } => true,
        _ => false,
    }
}

/// The entries of the bar; `None` is a divider.
fn items(app: &EffectcraftApp, ctx: &egui::Context) -> Vec<Option<Dock>> {
    if let Some(g) = crate::mobile::GROUPS.iter().find(|g| app.ui.tool != Tool::Selection && g.tools.iter().any(|(t, _)| *t == app.ui.tool)) {
        let mut v = vec![Some(Dock { id: "done", label: "Done", icon: Icon::Pc(crate::icons::Icon::Selection), act: Do::ToolDone }), None];
        v.extend(g.tools.iter().map(|(t, name)| Some(Dock { id: name, label: name, icon: Icon::Pc(t.icon()), act: Do::Pick(*t) })));
        return v;
    }
    if !app.session.state.selected_keys.is_empty() {
        return vec![
            cmd("ease", "Easy ease", Icon::Ease, "keys.easyEase", json!({})),
            cmd("linear", "Linear", Icon::Linear, "keys.interpolation", json!({"interpolation": "linear"})),
            cmd("hold", "Hold", Icon::Hold, "keys.interpolation", json!({"interpolation": "hold"})),
            open("graph", "Graph", Icon::Graph, Panel::Graph),
            None,
            cmd("reverse", "Reverse", Icon::Reverse, "keys.timeReverse", json!({})),
            cmd("copy", "Copy", Icon::Clone, "keys.copy", json!({})),
            cmd("paste", "Paste", Icon::Paste, "keys.paste", json!({})),
            cmd("delete", "Delete", Icon::Trash, "keys.delete", json!({})),
            cmd("done", "Done", Icon::Check, "keys.deselectAll", json!({})),
        ];
    }
    if tl::choosing_many(ctx) || app.session.state.selected_layers.len() > 1 {
        return vec![
            Some(Dock { id: "done", label: "Done", icon: Icon::Check, act: Do::ManyOff }),
            cmd("all", "All", Icon::SelectAll, "edit.selectAll", json!({})),
            None,
            cmd("group", "Group", Icon::Comp, "layer.precompose", json!({"mode": "move"})),
            cmd("duplicate", "Duplicate", Icon::Duplicate, "edit.duplicate", json!({})),
            cmd("split", "Split", Icon::Split, "edit.splitLayer", json!({})),
            cmd("delete", "Delete", Icon::Trash, "edit.clear", json!({})),
            open("arrange", "Line up", Icon::AlignLeft, Panel::Arrange),
            open("parent", "Parent", Icon::Link, Panel::Parent),
            open("blend", "Blend", Icon::Blend, Panel::Blend),
        ];
    }
    let Some((l, _)) = selected(app) else {
        return vec![
            Some(Dock { id: "media", label: "Media", icon: Icon::Image, act: Do::Go(Go::Media) }),
            cmd("text", "Text", Icon::Type, "layer.newText", json!({})),
            cmd("shape", "Shape", Icon::Shape, "layer.newShape", json!({"kind": "rect"})),
            cmd("solid", "Color", Icon::Solid, "layer.newSolid", json!({"color": "#3f7fd9"})),
            None,
            Some(Dock { id: "project", label: "Project", icon: Icon::Folder, act: Do::Go(Go::Open(Panel::Files)) }),
            Some(Dock { id: "comp", label: "Size", icon: Icon::Size, act: Do::Go(Go::CompSettings) }),
            open("markers", "Markers", Icon::Flag, Panel::Markers),
            open("history", "History", Icon::History, Panel::History),
            open("tools", "All tools", Icon::Grid, Panel::Tools),
        ];
    };
    let sound = has_audio(app, l);
    let seen = l.has_video() || l.is_camera() || l.is_light();
    let pixels = l.has_video() && !matches!(l.source, LayerSource::Null) && !l.is_camera() && !l.is_light();
    let timed = matches!(l.source, LayerSource::Footage { .. } | LayerSource::Comp { .. });
    let mut v = Vec::new();
    match &l.source {
        LayerSource::Text => v.push(open("text", "Text", Icon::Type, Panel::Text)),
        LayerSource::Shape => v.push(open("shape", "Shape", Icon::Shape, Panel::Shape)),
        LayerSource::Solid { .. } if !l.switches.adjustment => v.push(open("color", "Color", Icon::Solid, Panel::Color)),
        LayerSource::Camera => v.push(open("camera", "Camera", Icon::Camera, Panel::Camera)),
        LayerSource::Light { .. } => v.push(open("camera", "Light", Icon::Light, Panel::Camera)),
        LayerSource::Comp { .. } => v.push(cmd("open", "Open", Icon::Comp, "comp.open", json!({"comp": Json::Null}))),
        _ => {}
    }
    if seen {
        v.push(open("transform", "Transform", Icon::Move, Panel::Transform));
    }
    if seen && !l.is_camera() && !l.is_light() {
        v.push(open("motion", "Motion", crate::mobile_motion::ICON, Panel::Motion));
    }
    if sound || !seen {
        v.push(open("effects", "Effects", Icon::Fx, Panel::Effects));
        v.push(open("audio", "Audio", Icon::Speaker, Panel::Audio));
    } else if !l.is_camera() && !l.is_light() {
        v.push(open("effects", "Effects", Icon::Fx, Panel::Effects));
    }
    v.push(open("graph", "Graph", Icon::Graph, Panel::Graph));
    v.push(None);
    v.push(cmd("split", "Split", Icon::Split, "edit.splitLayer", json!({})));
    v.push(cmd("duplicate", "Duplicate", Icon::Duplicate, "edit.duplicate", json!({})));
    v.push(cmd("delete", "Delete", Icon::Trash, "edit.clear", json!({})));
    v.push(cmd("trimIn", "Trim in", Icon::First, "layer.timing", json!({"op": "trimInToTime"})));
    v.push(cmd("trimOut", "Trim out", Icon::Last, "layer.timing", json!({"op": "trimOutToTime"})));
    v.push(None);
    if pixels {
        v.push(open("blend", "Blend", Icon::Blend, Panel::Blend));
        v.push(open("mask", "Mask", Icon::Mask, Panel::Mask));
        v.push(open("styles", "Shadow", Icon::Style, Panel::Styles));
    }
    if pixels || matches!(l.source, LayerSource::Null) {
        v.push(open("arrange", "Line up", Icon::AlignLeft, Panel::Arrange));
    }
    if seen {
        v.push(open("parent", "Parent", Icon::Link, Panel::Parent));
    }
    if timed {
        v.push(open("speed", "Speed", Icon::Stopwatch, Panel::Speed));
    }
    v.push(open("layer", "Layer", Icon::Gear, Panel::Layer));
    v.push(open("tools", "All tools", Icon::Grid, Panel::Tools));
    v
}

#[allow(clippy::too_many_arguments)]
fn dock_button(app: &mut EffectcraftApp, ui: &mut Ui, r: Rect, id: &str, label: &str, icon: Icon, on: bool, main: bool, u: f32) -> bool {
    let t = app.tokens;
    let resp = kit::tap(app, ui, r, id, label);
    let inner = r.shrink2(vec2(2.0 * u, 4.0 * u));
    if resp.is_pointer_button_down_on() {
        ui.painter().rect_filled(inner, 10.0 * u, t.pressed);
    } else if on {
        ui.painter().rect_filled(inner, 10.0 * u, t.hover);
    }
    let c = r.center();
    let col = if on { t.accent } else { t.text };
    if main {
        ui.painter().circle_filled(c - vec2(0.0, 9.0 * u), 14.0 * u, t.accent);
    }
    crate::mobile_icons::paint(
        ui.painter(),
        Rect::from_center_size(c - vec2(0.0, 9.0 * u), vec2(21.0 * u, 21.0 * u)),
        icon,
        if main { kit::ON_ACCENT } else { col },
    );
    widgets::text_fit(
        ui.painter(),
        c + vec2(0.0, 15.0 * u),
        Align2::CENTER_CENTER,
        label,
        Tokens::medium(11.0),
        r.width() - 4.0 * u,
        if on { t.accent } else { t.text_dim },
    );
    resp.clicked()
}

/// The bar in `rect`, scrolling sideways (or down when `upright`, at the edge of a sideways phone).
pub fn dock(app: &mut EffectcraftApp, ui: &mut Ui, rect: Rect, upright: bool, now: Option<Panel>, u: f32) -> Option<Go> {
    let t = app.tokens;
    let ctx = ui.ctx().clone();
    ui.painter().rect_filled(rect, 0.0, t.header_bg);
    let edge = if upright { [rect.left_top(), rect.left_bottom()] } else { [rect.left_top(), rect.right_top()] };
    ui.painter().line_segment(edge, Stroke::new(1.0, t.separator));
    app.session.active_comp()?;
    let mut go = None;
    let cell = if upright { vec2(rect.width(), 58.0 * u) } else { vec2(66.0 * u, rect.height()) };
    let add = Rect::from_min_size(rect.min, cell);
    if dock_button(app, ui, add, "mobile.dock.add", "Add", Icon::Plus, now == Some(Panel::Add), true, u) {
        go = Some(if now == Some(Panel::Add) { Go::Close } else { Go::Open(Panel::Add) });
    }
    let rest = if upright { Rect::from_min_max(pos2(rect.min.x, add.max.y), rect.max) } else { Rect::from_min_max(pos2(add.max.x, rect.min.y), rect.max) };
    let list = items(app, &ctx);
    // Another selection starts at its first tool.
    let who = Id::unique(("m-dock", list.iter().flatten().map(|d| d.id).collect::<Vec<_>>().join(",")));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rest).id_salt("m-dock"));
    child.set_clip_rect(rest.intersect(ui.clip_rect()));
    let area = if upright { egui::ScrollArea::vertical() } else { egui::ScrollArea::horizontal() };
    let mut act = None;
    let out =
        area.id_salt(who).auto_shrink([false, false]).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(&mut child, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            let mut draw = |ui: &mut Ui| {
                for d in &list {
                    match d {
                        None => {
                            let size = if upright { vec2(cell.x, 9.0 * u) } else { vec2(9.0 * u, cell.y) };
                            let (r, _) = ui.allocate_exact_size(size, Sense::hover());
                            let (a, b) = if upright {
                                (pos2(r.min.x + 14.0 * u, r.center().y), pos2(r.max.x - 14.0 * u, r.center().y))
                            } else {
                                (pos2(r.center().x, r.min.y + 14.0 * u), pos2(r.center().x, r.max.y - 14.0 * u))
                            };
                            ui.painter().line_segment([a, b], Stroke::new(1.0, t.separator));
                        }
                        Some(d) => {
                            let (r, _) = ui.allocate_exact_size(cell, Sense::hover());
                            let on = match &d.act {
                                Do::Go(Go::Open(p)) => now == Some(*p),
                                Do::Pick(tool) => app.ui.tool == *tool,
                                _ => false,
                            };
                            if dock_button(app, ui, r, &format!("mobile.dock.{}", d.id), d.label, d.icon, on, false, u) {
                                act = Some(d.act.clone());
                            }
                        }
                    }
                }
            };
            if upright {
                ui.vertical(&mut draw)
            } else {
                ui.horizontal(&mut draw)
            };
        });
    // More to the side: a soft edge.
    if !upright && out.state.clamped_offset().x < out.content_size.x - out.inner_rect.width() - 1.0 {
        kit::fade(ui.painter(), Rect::from_min_max(pos2(rect.max.x - 22.0 * u, rect.min.y + 1.0), rect.max), true, t.header_bg);
    }
    match act {
        Some(Do::Go(g)) => go = Some(if matches!(&g, Go::Open(p) if now == Some(*p)) { Go::Close } else { g }),
        Some(Do::ManyOff) => {
            tl::set_many(&ctx, false);
            exec(app, "edit.deselectAll", json!({}));
        }
        Some(Do::ToolDone) => app.ui.tool = Tool::Selection,
        Some(Do::Pick(tool)) => app.ui.tool = tool,
        Some(Do::Run("comp.open", _)) => {
            if let Some(LayerSource::Comp { item }) = selected(app).map(|(l, _)| l.source.clone()) {
                exec(app, "comp.open", json!({"comp": item.0}));
            }
        }
        Some(Do::Run("layer.newText", _)) => go = new_text(app),
        Some(Do::Run("layer.newShape", p)) => {
            if exec(app, "layer.newShape", p) {
                go = Some(Go::Open(Panel::Shape));
            }
        }
        Some(Do::Run(id, p)) => {
            // A trimmed layer still comes and goes the way it did.
            let layers: Vec<u64> = app.session.state.selected_layers.iter().map(|l| l.0).collect();
            let ends = if id == "layer.timing" { crate::mobile_motion::ends(app, &layers) } else { Vec::new() };
            if exec(app, id, p) && id == "layer.precompose" {
                tl::set_many(&ctx, false);
            }
            crate::mobile_motion::keep_ends(app, ends);
        }
        None => {}
    }
    go
}

fn new_text(app: &mut EffectcraftApp) -> Option<Go> {
    // Large enough to read on a phone, whatever the composition's size.
    let size = app.session.active_comp().map_or(72.0, |c| (f64::from(c.width.min(c.height)) * 0.13).round());
    match app.session.execute("layer.newText", json!({"text": "Text", "justify": "center", "size": size})) {
        Ok(v) => {
            if let Some(layer) = v.get("layer").and_then(Json::as_u64) {
                edit_text(app, layer);
            }
            Some(Go::Open(Panel::Text))
        }
        Err(e) => {
            app.ui.status = e.to_string();
            None
        }
    }
}

/// Type into a text layer.
pub fn edit_text(app: &mut EffectcraftApp, layer: u64) {
    let text = layer_doc(&app.session, LayerId(layer)).map(|d| d.text).unwrap_or_default();
    props::ask_text(app, "Text", &text, Cmd::new("layer.setText", json!({"layer": layer}), "text"));
}

// ------------------------------------------------------------------------------------------------
// The panel frame
// ------------------------------------------------------------------------------------------------

/// Draw `p` in `rect`.
pub fn show(app: &mut EffectcraftApp, ui: &mut Ui, rect: Rect, p: Panel, u: f32) -> Option<Go> {
    let t = app.tokens;
    ui.painter().rect_filled(rect, 0.0, t.panel_bg);
    let head = Rect::from_min_size(rect.min, vec2(rect.width(), 42.0 * u));
    ui.painter().rect_filled(head, 0.0, t.header_bg);
    ui.painter().line_segment([head.left_bottom(), head.right_bottom()], Stroke::new(1.0, t.separator));
    let mut go = None;
    let back = Rect::from_min_size(head.min, vec2(44.0 * u, head.height()));
    if kit::icon_tap(app, ui, back, Icon::ChevronLeft, "Back", false, true, "mobile.panel.back", u) {
        go = Some(if p == Panel::AddEffect { Go::Open(Panel::Effects) } else { Go::Close });
    }
    let mut right = head.max.x - 10.0 * u;
    if p.dial() && p != Panel::Speed {
        let keys = Rect::from_min_max(pos2(head.max.x - 118.0 * u, head.min.y), head.max);
        tl::key_buttons(app, ui, keys, "panel", u);
        right = keys.min.x - 6.0 * u;
    }
    let many = app.session.state.selected_layers.len();
    let name = selected(app).filter(|_| p.needs_layer()).map(|(l, _)| if p == Panel::Arrange && many > 1 { format!("{many} layers") } else { l.name.clone() });
    let title = match name {
        Some(n) => format!("{}  ·  {n}", p.title()),
        None => p.title().to_string(),
    };
    widgets::text_fit(
        ui.painter(),
        pos2(back.max.x + 2.0 * u, head.center().y),
        Align2::LEFT_CENTER,
        &title,
        Tokens::semibold(14.5),
        right - back.max.x,
        t.text,
    );
    app.auto.add("mobile.panel", rect, p.title());
    let mut r = Rect::from_min_max(pos2(rect.min.x, head.max.y), rect.max);
    let layer = selected(app).map(|(_, id)| id);
    // (The graph has its own time.)
    if let Some(layer) = layer.filter(|_| p.needs_layer() && p != Panel::Graph && r.height() > 200.0 * u) {
        let strip = Rect::from_min_size(r.min, vec2(r.width(), crate::mobile_strip::H * u));
        crate::mobile_strip::show(app, ui, strip, layer, u);
        r.min.y = strip.max.y;
    }
    if p == Panel::Graph {
        if let Some(layer) = layer {
            graph(app, ui, r, layer, u);
        }
        return go;
    }
    let salt = format!("{p:?}-{}", layer.unwrap_or(0));
    // The dial turns one of the tool's own numbers; until there is one (no mask, no effect), no dial.
    let own = match p {
        Panel::Effects => Some("effects"),
        Panel::Mask => Some("masks"),
        Panel::Styles => Some("styles"),
        _ => None,
    };
    let dial = p.dial() && own.is_none_or(|g| selected(app).is_some_and(|(l, _)| l.props.group(g).is_some_and(|g| g.groups().next().is_some())));
    props::body(app, ui, r, &salt, dial, u, |app, ui, w| {
        let next = match (p, layer) {
            (Panel::Add, _) => add(app, ui, w, u),
            (Panel::Tools, _) => tools(app, ui, w, u),
            (Panel::Markers, _) => markers(app, ui, w, u),
            (Panel::History, _) => history(app, ui, w, u),
            (Panel::AddEffect, _) => add_effect(app, ui, w, u),
            (Panel::Files, _) => crate::mobile_files::body(app, ui, w, u),
            (Panel::View, _) => {
                crate::mobile_view::body(app, ui, w, u);
                None
            }
            (_, None) => None,
            (Panel::Transform, Some(l)) => transform(app, ui, w, l, u),
            (Panel::Effects, Some(l)) => effects(app, ui, w, l, u),
            (Panel::Text, Some(l)) => text(app, ui, w, l, u),
            (Panel::Shape, Some(l)) => shape(app, ui, w, l, u),
            (Panel::Color, Some(l)) => solid(app, ui, w, l, u),
            (Panel::Blend, Some(_)) => blend(app, ui, w, u),
            (Panel::Mask, Some(l)) => masks(app, ui, w, l, u),
            (Panel::Speed, Some(l)) => speed(app, ui, w, l, u),
            (Panel::Audio, Some(l)) => audio(app, ui, w, l, u),
            (Panel::Parent, Some(l)) => parent(app, ui, w, l, u),
            (Panel::Camera, Some(l)) => camera(app, ui, w, l, u),
            (Panel::Styles, Some(l)) => styles(app, ui, w, l, u),
            (Panel::Motion, Some(l)) => {
                crate::mobile_motion::body(app, ui, w, l, u);
                None
            }
            (Panel::Arrange, Some(_)) => {
                crate::mobile_arrange::body(app, ui, w, u);
                None
            }
            (Panel::Layer, Some(l)) => layer_panel(app, ui, w, l, u),
            (Panel::Graph, _) => None,
        };
        ui.add_space(10.0 * u);
        if next.is_some() {
            go = next;
        }
    });
    go
}

// ------------------------------------------------------------------------------------------------
// Parts of panels
// ------------------------------------------------------------------------------------------------

/// Buttons in even columns, each at least `least` wide; returns the one tapped.
pub(crate) fn grid<S: AsRef<str>>(
    app: &mut EffectcraftApp,
    ui: &mut Ui,
    w: f32,
    id: &str,
    least: f32,
    all: &[(S, Option<Icon>, bool)],
    u: f32,
) -> Option<usize> {
    let t = app.tokens;
    let gap = 7.0 * u;
    let room = w - 20.0 * u;
    let cols = (((room + gap) / (least * u + gap)).floor() as usize).clamp(1, all.len().max(1));
    let cw = (room - gap * (cols - 1) as f32) / cols as f32;
    let h = if all.iter().any(|a| a.1.is_some()) { 60.0 } else { 40.0 } * u;
    let mut hit = None;
    for (row, chunk) in all.chunks(cols).enumerate() {
        let (line, _) = ui.allocate_exact_size(vec2(w, h + gap), Sense::hover());
        if !ui.is_rect_visible(line) {
            continue;
        }
        for (i, (label, icon, on)) in chunk.iter().enumerate() {
            let r = Rect::from_min_size(pos2(line.min.x + 10.0 * u + i as f32 * (cw + gap), line.min.y + gap / 2.0), vec2(cw, h));
            let label = label.as_ref();
            let n = row * cols + i;
            let resp = kit::tap(app, ui, r, &format!("mobile.{id}.{n}"), label);
            ui.painter().rect_filled(r, 10.0 * u, if resp.is_pointer_button_down_on() { t.pressed } else { t.hover });
            if *on {
                ui.painter().rect_stroke(r, 10.0 * u, Stroke::new(2.0 * u, t.accent), StrokeKind::Inside);
            }
            let c = r.center();
            let col = if *on { t.accent } else { t.text };
            if let Some(icon) = icon {
                crate::mobile_icons::paint(ui.painter(), Rect::from_center_size(c - vec2(0.0, 10.0 * u), vec2(22.0 * u, 22.0 * u)), *icon, col);
                widgets::text_fit(ui.painter(), c + vec2(0.0, 17.0 * u), Align2::CENTER_CENTER, label, Tokens::medium(11.5), cw - 8.0 * u, col);
            } else {
                widgets::text_fit(ui.painter(), c, Align2::CENTER_CENTER, label, Tokens::medium(13.0), cw - 12.0 * u, col);
            }
            if resp.clicked() {
                hit = Some(n);
            }
        }
    }
    hit
}

fn row_frame(app: &EffectcraftApp, ui: &mut Ui, w: f32, name: &str, u: f32) -> Rect {
    let t = app.tokens;
    let (r, _) = ui.allocate_exact_size(vec2(w, 46.0 * u), Sense::hover());
    ui.painter().line_segment([r.left_bottom(), r.right_bottom()], Stroke::new(1.0, t.separator));
    widgets::text_fit(ui.painter(), pos2(r.min.x + 14.0 * u, r.center().y), Align2::LEFT_CENTER, name, Tokens::medium(13.5), w * 0.5, t.text);
    r
}

/// A number that is not a keyframed property: − value +, and a tap on the value types it.
#[allow(clippy::too_many_arguments)]
pub(crate) fn stepper(app: &mut EffectcraftApp, ui: &mut Ui, w: f32, id: &str, name: &str, v: f64, step: f64, least: f64, c: Cmd, u: f32) {
    let t = app.tokens;
    let r = row_frame(app, ui, w, name, u);
    let b = vec2(42.0 * u, r.height());
    let plus = Rect::from_min_size(pos2(r.max.x - 6.0 * u - b.x, r.min.y), b);
    let mid = Rect::from_min_size(pos2(plus.min.x - 74.0 * u, r.min.y + 5.0 * u), vec2(74.0 * u, r.height() - 10.0 * u));
    let minus = Rect::from_min_size(pos2(mid.min.x - b.x, r.min.y), b);
    for (r, icon, s, side) in [(minus, Icon::Minus, -1.0, "less"), (plus, Icon::Plus, 1.0, "more")] {
        if kit::icon_tap(app, ui, r, icon, side, false, true, &format!("mobile.{id}.{side}"), u) {
            c.run(app, json!((v + s * step).max(least)), None);
        }
    }
    let resp = kit::tap(app, ui, mid, &format!("mobile.{id}"), name);
    ui.painter().rect_filled(mid, 8.0 * u, if resp.is_pointer_button_down_on() { t.pressed } else { t.hover });
    ui.painter().text(mid.center(), Align2::CENTER_CENTER, props::fmt(v), Tokens::mono(13.0), t.text);
    if resp.clicked() {
        props::ask_value(name, v, c);
    }
}

#[allow(clippy::too_many_arguments)]
fn color_row(app: &mut EffectcraftApp, ui: &mut Ui, w: f32, id: &str, name: &str, c: [f32; 3], on: Option<bool>, run: Cmd, u: f32) -> bool {
    let t = app.tokens;
    let r = row_frame(app, ui, w, name, u);
    let sw = Rect::from_min_size(pos2(r.max.x - 66.0 * u, r.center().y - 15.0 * u), vec2(56.0 * u, 30.0 * u));
    let resp = kit::tap(app, ui, sw.expand(6.0 * u), &format!("mobile.{id}"), name);
    let show = on != Some(false);
    ui.painter().rect_filled(sw, 8.0 * u, if show { widgets::srgb32(c) } else { t.hover });
    ui.painter().rect_stroke(sw, 8.0 * u, Stroke::new(1.5 * u, t.text_dim), StrokeKind::Inside);
    if resp.clicked() {
        props::ask_color(name, c, run);
    }
    let Some(on) = on else { return false };
    let s = Rect::from_min_size(pos2(sw.min.x - 64.0 * u, r.center().y - 14.0 * u), vec2(48.0 * u, 28.0 * u));
    props::switch(app, ui, s, on, &format!("mobile.{id}.on"), name, u)
}

/// A name with a switch; returns whether it was tapped.
pub(crate) fn switch_row(app: &mut EffectcraftApp, ui: &mut Ui, w: f32, id: &str, name: &str, on: bool, u: f32) -> bool {
    let r = row_frame(app, ui, w, name, u);
    let s = Rect::from_min_size(pos2(r.max.x - 60.0 * u, r.center().y - 14.0 * u), vec2(48.0 * u, 28.0 * u));
    props::switch(app, ui, s, on, &format!("mobile.{id}"), name, u)
}

/// A name with a field that opens a list or a text sheet; returns whether it was tapped.
pub(crate) fn field_row(app: &mut EffectcraftApp, ui: &mut Ui, w: f32, id: &str, name: &str, value: &str, u: f32) -> bool {
    let r = row_frame(app, ui, w, name, u);
    let f = Rect::from_min_max(pos2(r.min.x + w * 0.42, r.min.y + 5.0 * u), pos2(r.max.x - 10.0 * u, r.max.y - 5.0 * u));
    props::chooser(app, ui, f, value, &format!("mobile.{id}"), u)
}

pub(crate) fn wide_button(app: &mut EffectcraftApp, ui: &mut Ui, w: f32, id: &str, name: &str, kind: Btn, u: f32) -> bool {
    let (r, _) = ui.allocate_exact_size(vec2(w, 56.0 * u), Sense::hover());
    kit::button(app, ui, r.shrink2(vec2(12.0 * u, 7.0 * u)), name, kind, true, &format!("mobile.{id}"), u)
}

pub(crate) fn note(app: &EffectcraftApp, ui: &mut Ui, w: f32, text: &str, u: f32) {
    let t = app.tokens;
    let g = ui.painter().layout(text.to_string(), Tokens::ui(13.0), t.text_dim, w - 28.0 * u);
    let (r, _) = ui.allocate_exact_size(vec2(w, g.size().y + 20.0 * u), Sense::hover());
    ui.painter().galley(r.min + vec2(14.0 * u, 10.0 * u), g, t.text_dim);
}

// ------------------------------------------------------------------------------------------------
// Adding things
// ------------------------------------------------------------------------------------------------

fn add(app: &mut EffectcraftApp, ui: &mut Ui, w: f32, u: f32) -> Option<Go> {
    let cells = [
        ("Media", Icon::Image),
        ("Audio", Icon::Speaker),
        ("Text", Icon::Type),
        ("Rectangle", Icon::Rectangle),
        ("Circle", Icon::Ellipse),
        ("Star", Icon::Star),
        ("Polygon", Icon::Polygon),
        ("Draw a path", Icon::Pen),
        ("Color", Icon::Solid),
        ("Adjustment", Icon::Adjustment),
        ("Null", Icon::Null),
        ("Camera", Icon::Camera),
        ("Light", Icon::Light),
        ("Composition", Icon::NewComp),
        ("From project", Icon::Folder),
    ];
    let all: Vec<_> = cells.iter().map(|(n, i)| (*n, Some(*i), false)).collect();
    let i = grid(app, ui, w, "add", 88.0, &all, u)?;
    let (id, p, then) = match i {
        0 => return Some(Go::Media),
        1 => return Some(Go::Sound),
        2 => return new_text(app),
        3 => ("layer.newShape", json!({"kind": "rect"}), Panel::Shape),
        4 => ("layer.newShape", json!({"kind": "ellipse"}), Panel::Shape),
        5 => ("layer.newShape", json!({"kind": "star"}), Panel::Shape),
        6 => ("layer.newShape", json!({"kind": "polygon"}), Panel::Shape),
        7 => {
            // With no layer selected the pen draws a new shape layer.
            exec(app, "edit.deselectAll", json!({}));
            app.ui.tool = Tool::Pen;
            app.ui.status = "Tap on the preview to place points".into();
            return Some(Go::Close);
        }
        8 => ("layer.newSolid", json!({"color": "#3f7fd9"}), Panel::Color),
        9 => ("layer.newAdjustment", json!({}), Panel::AddEffect),
        10 => ("layer.newNull", json!({}), Panel::Transform),
        11 => ("layer.newCamera", json!({}), Panel::Camera),
        12 => ("layer.newLight", json!({}), Panel::Camera),
        13 => return Some(Go::NewComp),
        _ => return Some(Go::Section("Assets")),
    };
    exec(app, id, p).then_some(Go::Open(then))
}

// ------------------------------------------------------------------------------------------------
// Layer tools
// ------------------------------------------------------------------------------------------------

fn transform(app: &mut EffectcraftApp, ui: &mut Ui, w: f32, layer: u64, u: f32) -> Option<Go> {
    // Position, Scale, Rotation and Opacity first: they are what most edits need.
    let order = ["position", "scale", "rotation", "opacity"];
    let mut rows: Vec<(usize, u64)> = Vec::new();
    if let Some((l, _)) = selected(app)
        && let Some(g) = l.props.group("transform")
    {
        for p in g.props().filter(|p| props::shown(p, l.is_3d())) {
            rows.push((order.iter().position(|o| *o == p.match_id).unwrap_or(order.len()), p.uid));
        }
    }
    rows.sort_by_key(|r| r.0);
    if let Some((_, first)) = rows.first()
        && props::focus_or_default(app).is_none_or(|f| !rows.iter().any(|r| r.1 == f.uid))
    {
        props::set_focus(app, layer, *first, 0);
    }
    for (_, uid) in rows {
        props::prop_row(app, ui, w, layer, uid, u);
    }
    kit::heading(app, ui, w, "Place", u);
    let ops = [
        ("Fit", "fit"),
        ("Fill width", "fitWidth"),
        ("Fill height", "fitHeight"),
        ("Center", "center"),
        ("Flip sideways", "flipH"),
        ("Flip upright", "flipV"),
        ("Center anchor", ""),
        ("Reset", "reset"),
    ];
    let all: Vec<_> = ops.iter().map(|o| (o.0, None, false)).collect();
    if let Some((_, op)) = grid(app, ui, w, "place", 92.0, &all, u).and_then(|i| ops.get(i)) {
        if op.is_empty() {
            exec(app, "layer.centerAnchor", json!({}));
        } else {
            exec(app, "layer.transform", json!({"op": op}));
        }
    }
    None
}

fn effects(app: &mut EffectcraftApp, ui: &mut Ui, w: f32, layer: u64, u: f32) -> Option<Go> {
    let list: Vec<(u64, String, bool)> =
        selected(app).and_then(|(l, _)| l.effects().map(|g| g.groups().map(|g| (g.uid, g.name.clone(), g.enabled)).collect())).unwrap_or_default();
    let ctx = ui.ctx().clone();
    // Which effect shows its settings: the last one until another is tapped.
    let key = Id::unique(("m-fx-open", layer));
    let shown = ctx.data(|d| d.get_temp::<u64>(key)).filter(|id| *id == 0 || list.iter().any(|f| f.0 == *id)).or(list.last().map(|f| f.0));
    if wide_button(app, ui, w, "fx.add", "Add an effect", Btn::Primary, u) {
        return Some(Go::Open(Panel::AddEffect));
    }
    if list.is_empty() {
        note(app, ui, w, "No effects on this layer yet.", u);
    }
    let t = app.tokens;
    let n = list.len();
    for (i, (uid, name, on)) in list.into_iter().enumerate() {
        let (r, _) = ui.allocate_exact_size(vec2(w, 48.0 * u), Sense::hover());
        ui.painter().rect_filled(r, 0.0, t.header_bg);
        ui.painter().line_segment([r.left_top(), r.right_top()], Stroke::new(1.0, t.separator));
        let is_open = shown == Some(uid);
        let b = 40.0 * u;
        let cell = |k: f32| Rect::from_min_size(pos2(r.max.x - 4.0 * u - b * k, r.min.y), vec2(b, r.height()));
        let nr = Rect::from_min_max(r.min, pos2(cell(4.0).min.x, r.max.y));
        let resp = kit::tap(app, ui, nr, &format!("mobile.fx.{uid}"), &name);
        crate::mobile_icons::paint(
            ui.painter(),
            Rect::from_center_size(pos2(r.min.x + 18.0 * u, r.center().y), vec2(14.0 * u, 14.0 * u)),
            if is_open { Icon::ChevronDown } else { Icon::ChevronRight },
            t.text_dim,
        );
        widgets::text_fit(
            ui.painter(),
            pos2(r.min.x + 34.0 * u, r.center().y),
            Align2::LEFT_CENTER,
            &name,
            Tokens::semibold(14.0),
            nr.width() - 38.0 * u,
            if on { t.text } else { t.text_faint },
        );
        if resp.clicked() {
            ctx.data_mut(|d| d.insert_temp(key, if is_open { 0 } else { uid }));
        }
        let p = json!({"layer": layer, "effect": uid});
        let up = cell(4.0);
        let resp = kit::tap(app, ui, up, &format!("mobile.fx.{uid}.up"), "Move up");
        let (c, line) = (up.center(), Stroke::new(2.0 * u, if i > 0 { t.icon_active } else { t.text_faint }));
        ui.painter().line_segment([c + vec2(0.0, 8.0 * u), c - vec2(0.0, 8.0 * u)], line);
        ui.painter().line_segment([c + vec2(-6.0 * u, -2.0 * u), c - vec2(0.0, 8.0 * u)], line);
        ui.painter().line_segment([c + vec2(6.0 * u, -2.0 * u), c - vec2(0.0, 8.0 * u)], line);
        if i > 0 && resp.clicked() {
            exec(app, "effect.reorder", json!({"layer": layer, "effect": uid, "index": i.saturating_sub(1)}));
        }
        if kit::icon_tap(app, ui, cell(3.0), Icon::Eye, "On or off", false, true, &format!("mobile.fx.{uid}.eye"), u) {
            exec(app, "effect.toggle", p.clone());
        }
        if !on {
            let c = cell(3.0).center();
            ui.painter().line_segment([c + vec2(-9.0 * u, 9.0 * u), c + vec2(9.0 * u, -9.0 * u)], Stroke::new(2.0 * u, t.text_dim));
        }
        if kit::icon_tap(app, ui, cell(2.0), Icon::Duplicate, "Duplicate", false, true, &format!("mobile.fx.{uid}.copy"), u) {
            exec(app, "effect.duplicate", p.clone());
        }
        if kit::icon_tap(app, ui, cell(1.0), Icon::Trash, "Remove", false, true, &format!("mobile.fx.{uid}.remove"), u) {
            exec(app, "effect.remove", p);
        }
        if is_open {
            props::focus_in(app, layer, &format!("@{uid}"));
        }
        if is_open && props::group_rows(app, ui, w, layer, &format!("@{uid}"), u) == 0 {
            note(app, ui, w, "This effect has no settings.", u);
        }
    }
    if n > 0 {
        note(app, ui, w, "Effects run from the top down.", u);
    }
    None
}

/// Effects a phone leaves out: tracking and matting tools that need a desktop.
fn heavy(id: &str, category: &str) -> bool {
    let id = id.to_ascii_lowercase();
    category.contains("Boris") || ["roto", "track", "warpstab", "warp_stab", "stabiliz", "mocha", "contentaware", "refine"].iter().any(|w| id.contains(w))
}

fn add_effect(app: &mut EffectcraftApp, ui: &mut Ui, w: f32, u: f32) -> Option<Go> {
    if app.session.state.selected_layers.is_empty() {
        note(app, ui, w, "Tap a layer first, then add an effect to it.", u);
        return None;
    }
    let t = app.tokens;
    let ctx = ui.ctx().clone();
    let key = Id::unique("m-fx-cat");
    let cat = ctx.data(|d| d.get_temp::<usize>(key)).unwrap_or(0);
    let popular = [
        "Gaussian Blur",
        "Glow",
        "Drop Shadow",
        "Lumetri Color",
        "Curves",
        "Hue/Saturation",
        "Fill",
        "Tint",
        "Keylight (1.2)",
        "Turbulent Displace",
        "Wave Warp",
        "Mosaic",
        "Fractal Noise",
        "Motion Tile",
        "Radial Blur",
        "Directional Blur",
        "Linear Wipe",
        "Echo",
        "Posterize Time",
        "Gradient Ramp",
        "Stroke",
        "Displacement Map",
        "Transform",
        "Noise",
    ];
    let all: Vec<_> = effectcraft_engine::effects::all().into_iter().filter(|e| !heavy(e.id, e.category)).collect();
    let cats: Vec<&'static str> = effectcraft_engine::effects::categories().into_iter().filter(|c| all.iter().any(|e| e.category == *c)).collect();
    let mut names = vec!["Popular"];
    names.extend(&cats);
    let find = props::find();
    let (row, _) = ui.allocate_exact_size(vec2(w, 46.0 * u), Sense::hover());
    let look = Rect::from_min_size(row.min, vec2(48.0 * u, row.height()));
    if kit::icon_tap(app, ui, look, Icon::Search, "Find an effect", !find.is_empty(), true, "mobile.fx.find", u) {
        if find.is_empty() {
            props::ask_find(app, "Find an effect");
        } else {
            props::set_find("");
        }
    }
    let cells: Vec<kit::Item> = names
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let cw = ui.painter().layout_no_wrap((*c).to_string(), Tokens::semibold(13.5), t.text).size().x + 26.0 * u;
            kit::Item::text(&format!("mobile.fx.cat.{i}"), c, cw).on(i == cat && find.is_empty())
        })
        .collect();
    if let Some(i) = kit::strip(app, ui, Rect::from_min_max(pos2(look.max.x, row.min.y), row.max), "fx-cats", &cells, u).clicked {
        ctx.data_mut(|d| d.insert_temp(key, i));
        props::set_find("");
    }
    let title = names.get(cat).copied().unwrap_or("Popular");
    let want = find.to_lowercase();
    let list: Vec<_> = if !want.is_empty() {
        all.iter().filter(|e| e.name.to_lowercase().contains(&want)).collect()
    } else if cat == 0 {
        popular.iter().filter_map(|n| all.iter().find(|e| e.name == *n)).collect()
    } else {
        all.iter().filter(|e| e.category == title).collect()
    };
    if list.is_empty() {
        note(app, ui, w, "No effect has that name.", u);
    }
    let mut picked = None;
    for e in list {
        if kit::list_row(app, ui, w, 44.0 * u, Some(Icon::Fx), e.name, None, None, true, &format!("mobile.fx.add.{}", e.id), u) {
            picked = Some(e.id);
        }
    }
    let id = picked?;
    if !exec(app, "effect.apply", json!({"effect": id})) {
        return None;
    }
    // Its settings show, and the dial turns its first number.
    if let Some((l, layer)) = selected(app)
        && let Some(g) = l.effects().and_then(|fx| fx.groups().last())
    {
        ctx.data_mut(|d| d.insert_temp(Id::unique(("m-fx-open", layer)), g.uid));
        if let Some(p) = g.props().find(|p| {
            props::shown(p, l.is_3d())
                && !p.value.components().is_empty()
                && !matches!(
                    p.value,
                    effectcraft_engine::keyframe::Value::Color(_) | effectcraft_engine::keyframe::Value::Bool(_) | effectcraft_engine::keyframe::Value::Enum(_)
                )
        }) {
            props::set_focus(app, layer, p.uid, 0);
        }
    }
    Some(Go::Open(Panel::Effects))
}

fn text(app: &mut EffectcraftApp, ui: &mut Ui, w: f32, layer: u64, u: f32) -> Option<Go> {
    let d = layer_doc(&app.session, LayerId(layer))?;
    let set = |field: &str| Cmd::new("layer.setText", json!({"layer": layer}), field);
    let line = d.text.replace(['\n', '\r'], " ");
    if field_row(app, ui, w, "text.edit", "Text", &line, u) {
        edit_text(app, layer);
    }
    if field_row(app, ui, w, "text.font", "Font", &d.font, u) {
        let all: Vec<(String, Json)> = app
            .session
            .execute("text.fonts", json!({}))
            .ok()
            .and_then(|v| {
                v.get("families")
                    .and_then(Json::as_array)
                    .map(|a| a.iter().filter_map(|f| f.get("family").and_then(Json::as_str)).map(|f| (f.to_string(), json!(f))).collect())
            })
            .unwrap_or_default();
        props::ask_list("Font", all, &json!(d.font), set("font"));
    }
    if field_row(app, ui, w, "text.style", "Style", &d.style, u) {
        let all: Vec<(String, Json)> = app
            .session
            .execute("text.fonts", json!({}))
            .ok()
            .and_then(|v| {
                let fams = v.get("families")?.as_array()?.clone();
                let f = fams.into_iter().find(|f| f.get("family").and_then(Json::as_str) == Some(d.font.as_str()))?;
                Some(f.get("styles")?.as_array()?.iter().filter_map(Json::as_str).map(|s| (s.to_string(), json!(s))).collect())
            })
            .unwrap_or_default();
        props::ask_list("Style", all, &json!(d.style), set("style"));
    }
    stepper(app, ui, w, "text.size", "Size", d.size, 4.0, 1.0, set("size"), u);
    let rgb = |c: [f32; 4]| [c[0], c[1], c[2]];
    if color_row(app, ui, w, "text.fill", "Fill", rgb(d.fill), Some(d.apply_fill), set("fill"), u) {
        set("applyFill").run(app, json!(!d.apply_fill), None);
    }
    if color_row(app, ui, w, "text.stroke", "Outline", rgb(d.stroke), Some(d.apply_stroke), set("stroke"), u) {
        set("applyStroke").run(app, json!(!d.apply_stroke), None);
    }
    if d.apply_stroke {
        stepper(app, ui, w, "text.strokeWidth", "Outline width", d.stroke_width, 1.0, 0.0, set("strokeWidth"), u);
    }
    stepper(app, ui, w, "text.tracking", "Letter spacing", d.tracking, 10.0, -1000.0, set("tracking"), u);
    stepper(app, ui, w, "text.leading", "Line height", d.leading.unwrap_or(d.size * 1.2), 4.0, 0.0, set("leading"), u);
    use effectcraft_engine::keyframe::Justify;
    let cells = [
        ("Left", None, d.justify == Justify::Left),
        ("Center", None, d.justify == Justify::Center),
        ("Right", None, d.justify == Justify::Right),
        ("Bold", None, d.faux_bold),
        ("Italic", None, d.faux_italic),
        ("CAPS", None, d.all_caps),
    ];
    match grid(app, ui, w, "text.look", 50.0, &cells, u) {
        Some(i @ 0..=2) => set("justify").run(app, json!(["left", "center", "right"][i]), None),
        Some(3) => set("fauxBold").run(app, json!(!d.faux_bold), None),
        Some(4) => set("fauxItalic").run(app, json!(!d.faux_italic), None),
        Some(5) => set("allCaps").run(app, json!(!d.all_caps), None),
        _ => {}
    }
    kit::heading(app, ui, w, "Animate, from the playhead on", u);
    let sets = [
        ("Typewriter", "typewriter"),
        ("Fade up", "fadeUpCharacters"),
        ("Bounce in", "bounceInWords"),
        ("Spread in", "trackingIn"),
        ("Scramble", "scramble"),
        ("Blur in", "blurIn"),
        ("Jitter", "jitter"),
        ("Drop in", "dropInLines"),
    ];
    let cells: Vec<_> = sets.iter().map(|s| (s.0, None, false)).collect();
    if let Some((_, id)) = grid(app, ui, w, "text.preset", 84.0, &cells, u).and_then(|i| sets.get(i)) {
        exec(app, "layer.applyTextPreset", json!({"layer": layer, "preset": id}));
    }
    let animators: Vec<(u64, String)> =
        selected(app).and_then(|(l, _)| l.props.group("text/animators").map(|g| g.groups().map(|g| (g.uid, g.name.clone())).collect())).unwrap_or_default();
    for (uid, name) in animators {
        kit::heading(app, ui, w, &name, u);
        props::group_rows(app, ui, w, layer, &format!("@{uid}"), u);
        if wide_button(app, ui, w, &format!("text.anim.{uid}.remove"), &format!("Remove {name}"), Btn::Secondary, u) {
            exec(app, "prop.removeGroup", json!({"layer": layer, "prop": uid}));
        }
    }
    None
}

fn shape(app: &mut EffectcraftApp, ui: &mut Ui, w: f32, layer: u64, u: f32) -> Option<Go> {
    props::focus_in(app, layer, "contents");
    let every = egui::Id::unique("m-shape-every");
    let mut all = ui.data(|d| d.get_temp::<bool>(every)).unwrap_or(false);
    if props::shape_rows(app, ui, w, layer, all, u) == 0 {
        note(app, ui, w, "This layer has no shape yet. Choose the pen or a shape and draw on the preview.", u);
    } else if switch_row(app, ui, w, "shape.every", "Show every setting", all, u) {
        all = !all;
        ui.data_mut(|d| d.insert_temp(every, all));
    }
    kit::heading(app, ui, w, "Add to this shape", u);
    let kinds = [
        ("Trim path", "trim"),
        ("Repeat", "repeater"),
        ("Round corners", "round"),
        ("Fill", "fill"),
        ("Outline", "stroke"),
        ("Gradient fill", "gfill"),
        ("Gradient line", "gstroke"),
        ("Offset", "offset"),
        ("Zig zag", "zigzag"),
        ("Pucker, bloat", "pucker"),
        ("Twist", "twist"),
        ("Wiggle path", "wiggle"),
        ("Merge paths", "merge"),
        ("Rectangle", "rect"),
        ("Circle", "ellipse"),
        ("Star", "star"),
    ];
    let cells: Vec<_> = kinds.iter().map(|k| (k.0, None, false)).collect();
    if let Some((_, k)) = grid(app, ui, w, "shape.add", 92.0, &cells, u).and_then(|i| kinds.get(i)) {
        exec(app, "layer.addShapeItem", json!({"layer": layer, "kind": k}));
    }
    kit::heading(app, ui, w, "Draw on the preview", u);
    let tools = [
        ("Pen", Icon::Pen, Tool::Pen),
        ("Rectangle", Icon::Rectangle, Tool::Rectangle),
        ("Circle", Icon::Ellipse, Tool::Ellipse),
        ("Star", Icon::Star, Tool::Star),
    ];
    let cells: Vec<_> = tools.iter().map(|k| (k.0, Some(k.1), false)).collect();
    if let Some((_, _, tool)) = grid(app, ui, w, "shape.draw", 72.0, &cells, u).and_then(|i| tools.get(i)) {
        app.ui.tool = *tool;
        return Some(Go::Close);
    }
    None
}

fn solid(app: &mut EffectcraftApp, ui: &mut Ui, w: f32, layer: u64, u: f32) -> Option<Go> {
    let c = selected(app).and_then(|(l, _)| match &l.source {
        LayerSource::Solid { item } => match &app.session.project.item(*item)?.kind {
            ItemKind::Solid(s) => Some([s.color[0], s.color[1], s.color[2]]),
            _ => None,
        },
        _ => None,
    });
    match c {
        Some(c) => {
            color_row(app, ui, w, "solid.color", "Color", c, None, Cmd::new("layer.settings", json!({"layer": layer, "affectAll": false}), "color"), u);
        }
        None => note(app, ui, w, "This layer has no color of its own.", u),
    }
    None
}

fn blend(app: &mut EffectcraftApp, ui: &mut Ui, w: f32, u: f32) -> Option<Go> {
    let (now, uid, layer) = selected(app).map(|(l, id)| (l.blend_mode, l.props.prop("transform/opacity").map(|p| p.uid), id))?;
    if let Some(uid) = uid {
        props::prop_row(app, ui, w, layer, uid, u);
    }
    let all = effectcraft_color::BlendMode::ALL;
    let cells: Vec<_> = all.iter().map(|m| (m.label(), None, *m == now)).collect();
    if let Some(m) = grid(app, ui, w, "blend", 104.0, &cells, u).and_then(|i| all.get(i)) {
        exec(app, "layer.setBlendMode", json!({"mode": m.label()}));
    }
    None
}

fn masks(app: &mut EffectcraftApp, ui: &mut Ui, w: f32, layer: u64, u: f32) -> Option<Go> {
    props::focus_in(app, layer, "masks");
    let kinds = [
        ("Rectangle", Icon::Rectangle, "rect"),
        ("Circle", Icon::Ellipse, "ellipse"),
        ("Rounded", Icon::RoundedRect, "rounded"),
        ("Star", Icon::Star, "star"),
        ("Draw it", Icon::Pen, ""),
    ];
    kit::heading(app, ui, w, "Add a mask", u);
    let cells: Vec<_> = kinds.iter().map(|k| (k.0, Some(k.1), false)).collect();
    if let Some((_, _, k)) = grid(app, ui, w, "mask.add", 60.0, &cells, u).and_then(|i| kinds.get(i)) {
        if k.is_empty() {
            app.ui.tool = Tool::Pen;
            app.ui.status = "Tap on the preview to draw the mask".into();
            return Some(Go::Close);
        }
        exec(app, "layer.addMask", json!({"layer": layer, "shape": k}));
    }
    let list: Vec<_> = selected(app)
        .and_then(|(l, _)| {
            l.masks().map(|g| {
                g.groups()
                    .filter_map(|m| match &m.kind {
                        GroupKind::Mask { mode, inverted, .. } => Some((m.uid, m.name.clone(), *mode, *inverted)),
                        _ => None,
                    })
                    .collect()
            })
        })
        .unwrap_or_default();
    for (uid, name, mode, inverted) in list {
        kit::heading(app, ui, w, &name, u);
        let p = json!({"layer": layer, "mask": uid});
        if field_row(app, ui, w, &format!("mask.{uid}.mode"), "Mode", mode.label(), u) {
            let all = ["None", "Add", "Subtract", "Intersect", "Lighten", "Darken", "Difference"].map(|m| (m.to_string(), json!(m)));
            props::ask_list("Mask mode", all.to_vec(), &json!(mode.label()), Cmd::new("layer.mask.mode", p.clone(), "mode"));
        }
        if switch_row(app, ui, w, &format!("mask.{uid}.invert"), "Inverted", inverted, u) {
            Cmd::new("layer.mask.invert", p.clone(), "value").run(app, json!(!inverted), None);
        }
        props::group_rows(app, ui, w, layer, &format!("@{uid}"), u);
        if wide_button(app, ui, w, &format!("mask.{uid}.remove"), &format!("Remove {name}"), Btn::Secondary, u) {
            exec(app, "layer.mask.remove", p);
        }
    }
    None
}

fn speed(app: &mut EffectcraftApp, ui: &mut Ui, w: f32, layer: u64, u: f32) -> Option<Go> {
    let (stretch, remap, blend) = selected(app).map(|(l, _)| {
        (
            l.stretch,
            l.props.prop("timeRemap").filter(|p| p.is_animated()).map(|p| p.uid),
            l.switches.frame_blend != effectcraft_engine::project::FrameBlend::Off,
        )
    })?;
    let now = if stretch.abs() > 1e-6 { 100.0 / stretch * 100.0 } else { 100.0 };
    kit::heading(app, ui, w, &format!("Speed: {}%", props::fmt(now.abs())), u);
    let rates = [25.0, 50.0, 75.0, 100.0, 150.0, 200.0, 300.0, 400.0];
    let cells: Vec<_> = rates.iter().map(|r| (format!("{}×", props::fmt(r / 100.0)), None, (now.abs() - r).abs() < 0.5)).collect();
    if let Some(r) = grid(app, ui, w, "speed", 66.0, &cells, u).and_then(|i| rates.get(i)) {
        exec(app, "layer.timeStretch", json!({"percent": 10_000.0 / r * stretch.signum()}));
    }
    if switch_row(app, ui, w, "speed.reverse", "Play backwards", stretch < 0.0, u) {
        exec(app, "layer.timeStretch", json!({"op": "reverse"}));
    }
    if switch_row(app, ui, w, "speed.blend", "Smooth slow motion", blend, u) {
        exec(app, "layer.setSwitch", json!({"switch": "frameBlend", "value": !blend}));
    }
    if switch_row(app, ui, w, "speed.remap", "Speed changes with keyframes", remap.is_some(), u) {
        exec(app, "layer.enableTimeRemap", json!({"value": remap.is_none()}));
    }
    if let Some(uid) = remap {
        props::prop_row(app, ui, w, layer, uid, u);
    }
    if wide_button(app, ui, w, "speed.freeze", "Freeze this frame", Btn::Secondary, u) {
        exec(app, "layer.freezeFrame", json!({}));
    }
    None
}

fn audio(app: &mut EffectcraftApp, ui: &mut Ui, w: f32, layer: u64, u: f32) -> Option<Go> {
    let (on, solo) = selected(app).map(|(l, _)| (l.switches.audio, l.switches.solo))?;
    if switch_row(app, ui, w, "audio.on", "Sound", on, u) {
        exec(app, "layer.setSwitch", json!({"switch": "audio", "value": !on}));
    }
    if switch_row(app, ui, w, "audio.solo", "Only this layer", solo, u) {
        exec(app, "layer.setSwitch", json!({"switch": "solo", "value": !solo}));
    }
    props::focus_in(app, layer, "audio");
    props::group_rows(app, ui, w, layer, "audio", u);
    kit::heading(app, ui, w, "Fade", u);
    if let Some(i) = grid(app, ui, w, "audio.fade", 120.0, &[("Fade in, 1 s", None, false), ("Fade out, 1 s", None, false)], u) {
        fade(app, layer, i == 0);
    }
    if wide_button(app, ui, w, "audio.keys", "Make keyframes from the beat", Btn::Secondary, u) {
        exec(app, "keys.audioToKeyframes", json!({}));
    }
    None
}

/// Two volume keyframes one second apart at the start or end of the layer, as one undo step each.
fn fade(app: &mut EffectcraftApp, layer: u64, from_start: bool) {
    let Some((a, b)) = selected(app).map(|(l, _)| (l.in_point.seconds(), l.out_point.seconds())) else { return };
    let was = app.session.time();
    let long = f64::min(1.0, (b - a) / 2.0);
    let level = selected(app).and_then(|(l, _)| l.props.prop("audio/levels").map(|p| p.value_at(l.layer_time(was)).components())).unwrap_or_default();
    let full = level.first().copied().unwrap_or(0.0).max(-24.0);
    let (quiet, loud) = if from_start { (a, a + long) } else { (b - 0.001, b - long) };
    let set = |app: &mut EffectcraftApp, at: f64, v: f64| {
        exec(app, "time.set", json!({"time": at}));
        exec(app, "prop.set", json!({"layer": layer, "path": "audio/levels", "value": [v, v]}));
    };
    exec(app, "time.set", json!({"time": loud}));
    let animated = selected(app).and_then(|(l, _)| l.props.prop("audio/levels").map(|p| p.is_animated())).unwrap_or(false);
    if !animated {
        exec(app, "prop.toggleAnimation", json!({"layer": layer, "path": "audio/levels", "value": true}));
    }
    set(app, loud, full);
    set(app, quiet, -48.0);
    app.session.set_time(was);
}

fn parent(app: &mut EffectcraftApp, ui: &mut Ui, w: f32, layer: u64, u: f32) -> Option<Go> {
    let (parent, matte, orient) =
        selected(app).map(|(l, _)| (l.parent.map(|p| p.0), l.track_matte.as_ref().map(|m| (m.layer.0, format!("{:?}", m.kind))), l.auto_orient))?;
    let others: Vec<(String, Json)> = app
        .session
        .active_comp()
        .map(|c| c.layers.iter().enumerate().filter(|(_, l)| l.id.0 != layer).map(|(i, l)| (format!("{}  {}", i + 1, l.name), json!(l.id.0))).collect())
        .unwrap_or_default();
    let with_none = || std::iter::once(("None".to_string(), Json::Null)).chain(others.iter().cloned()).collect::<Vec<_>>();
    let name = |id: Option<u64>| id.and_then(|id| others.iter().find(|o| o.1 == json!(id)).map(|o| o.0.clone())).unwrap_or_else(|| "None".into());
    if field_row(app, ui, w, "parent.layer", "Follow layer", &name(parent), u) {
        props::ask_list("Follow layer", with_none(), &json!(parent), Cmd::new("layer.setParent", json!({}), "parent"));
    }
    let kind = matte.as_ref().map(|m| m.1.clone()).unwrap_or_else(|| "Alpha".into());
    if field_row(app, ui, w, "parent.matte", "Cut out with", &name(matte.as_ref().map(|m| m.0)), u) {
        props::ask_list(
            "Cut out with",
            with_none(),
            &json!(matte.as_ref().map(|m| m.0)),
            Cmd::new("layer.setTrackMatte", json!({"layer": layer, "kind": kind}), "matte"),
        );
    }
    if let Some((m, _)) = &matte {
        let kinds = [("Its shape", "Alpha"), ("Outside it", "AlphaInverted"), ("Its bright parts", "Luma"), ("Its dark parts", "LumaInverted")];
        let cells: Vec<_> = kinds.iter().map(|k| (k.0, None, k.1 == kind)).collect();
        if let Some((_, k)) = grid(app, ui, w, "parent.kind", 120.0, &cells, u).and_then(|i| kinds.get(i)) {
            exec(app, "layer.setTrackMatte", json!({"layer": layer, "matte": m, "kind": k}));
        }
    }
    let on = orient != effectcraft_engine::project::AutoOrient::Off;
    if switch_row(app, ui, w, "parent.orient", "Turn along its path", on, u) {
        exec(app, "layer.autoOrient", json!({"mode": if on { "off" } else { "alongPath" }}));
    }
    if wide_button(app, ui, w, "parent.null", "Add a null to follow", Btn::Secondary, u) {
        let many = app.session.state.selected_layers.iter().map(|l| l.0).collect::<Vec<_>>();
        if let Ok(v) = app.session.execute("layer.newNull", json!({}))
            && let Some(new) = v.get("layer").and_then(Json::as_u64)
        {
            exec(app, "layer.setParent", json!({"layers": many, "parent": new}));
        }
    }
    None
}

fn camera(app: &mut EffectcraftApp, ui: &mut Ui, w: f32, layer: u64, u: f32) -> Option<Go> {
    let light = selected(app).is_some_and(|(l, _)| l.is_light());
    if !app.session.active_comp().is_some_and(|c| c.layers.iter().any(|l| l.is_3d() && l.has_video())) {
        note(app, ui, w, "Cameras and lights only change 3D layers. Turn on 3D in a layer's Layer tool.", u);
    }
    if !light {
        kit::heading(app, ui, w, "Move it on the preview", u);
        let tools = [
            ("Orbit", Icon::Pc(crate::icons::Icon::Orbit), Tool::Orbit),
            ("Slide", Icon::Move, Tool::PanCamera),
            ("Closer, further", Icon::Pc(crate::icons::Icon::Dolly), Tool::Dolly),
        ];
        let cells: Vec<_> = tools.iter().map(|k| (k.0, Some(k.1), app.ui.tool == k.2)).collect();
        if let Some((_, _, tool)) = grid(app, ui, w, "camera.tool", 90.0, &cells, u).and_then(|i| tools.get(i)) {
            app.ui.tool = *tool;
        }
    }
    props::group_rows(app, ui, w, layer, "transform", u);
    kit::heading(app, ui, w, if light { "Light" } else { "Lens" }, u);
    props::group_rows(app, ui, w, layer, if light { "lightOptions" } else { "cameraOptions" }, u);
    None
}

fn styles(app: &mut EffectcraftApp, ui: &mut Ui, w: f32, layer: u64, u: f32) -> Option<Go> {
    let kinds = [
        ("Drop shadow", "layer.style.dropShadow"),
        ("Inner shadow", "layer.style.innerShadow"),
        ("Outer glow", "layer.style.outerGlow"),
        ("Inner glow", "layer.style.innerGlow"),
        ("Bevel", "layer.style.bevelEmboss"),
        ("Satin", "layer.style.satin"),
        ("Color", "layer.style.colorOverlay"),
        ("Gradient", "layer.style.gradientOverlay"),
        ("Outline", "layer.style.stroke"),
    ];
    let cells: Vec<_> = kinds.iter().map(|k| (k.0, None, false)).collect();
    if let Some((_, k)) = grid(app, ui, w, "styles.add", 96.0, &cells, u).and_then(|i| kinds.get(i)) {
        exec(app, k, json!({}));
    }
    // The styles in use first; how they blend with the layer comes after them.
    let mut groups: Vec<(bool, u64, String)> = selected(app)
        .and_then(|(l, _)| l.props.group("layerStyles").map(|g| g.groups().map(|g| (g.name.contains("Blend"), g.uid, g.name.clone())).collect()))
        .unwrap_or_default();
    groups.sort_by_key(|g| g.0);
    if let Some((_, uid, _)) = groups.iter().find(|g| !g.0) {
        if ui.ctx().data(|d| d.get_temp::<usize>(Id::unique("m-styles-n"))) != Some(groups.len()) {
            props::focus_in(app, layer, &format!("@{uid}"));
        }
        ui.ctx().data_mut(|d| d.insert_temp(Id::unique("m-styles-n"), groups.len()));
    }
    for (_, uid, name) in &groups {
        kit::heading(app, ui, w, name, u);
        props::group_rows(app, ui, w, layer, &format!("@{uid}"), u);
    }
    if !groups.is_empty() && wide_button(app, ui, w, "styles.clear", "Remove them all", Btn::Secondary, u) {
        exec(app, "layer.style.removeAll", json!({}));
    }
    None
}

fn layer_panel(app: &mut EffectcraftApp, ui: &mut Ui, w: f32, layer: u64, u: f32) -> Option<Go> {
    let (name, s, is_3d) = selected(app).map(|(l, _)| (l.name.clone(), l.switches.clone(), l.is_3d()))?;
    if field_row(app, ui, w, "layer.name", "Name", &name, u) {
        props::ask_text(app, "Layer name", &name, Cmd::new("layer.rename", json!({"layer": layer}), "name"));
    }
    let av = selected(app).is_some_and(|(l, _)| l.has_video() && !l.is_camera() && !l.is_light());
    let mut rows = vec![("Visible", "video", s.video), ("Locked", "lock", s.locked), ("Only this layer", "solo", s.solo), ("Hide from the list", "shy", s.shy)];
    if av {
        rows.extend([
            ("3D", "threeD", is_3d),
            ("Motion blur", "motionBlur", s.motion_blur),
            ("Effects on", "fx", s.effects),
            ("Adjusts layers below", "adjustment", s.adjustment),
            ("Sharp when enlarged", "collapse", s.collapse),
            ("Guide, not exported", "guide", s.guide),
        ]);
    }
    for (name, id, on) in rows {
        if switch_row(app, ui, w, &format!("layer.switch.{id}"), name, on, u) {
            exec(app, "layer.setSwitch", json!({"layers": [layer], "switch": id, "value": !on}));
        }
    }
    kit::heading(app, ui, w, "Order and grouping", u);
    let ops = [
        ("To the front", "layer.arrange", json!({"to": "front"})),
        ("Forward", "layer.arrange", json!({"to": "forward"})),
        ("Backward", "layer.arrange", json!({"to": "backward"})),
        ("To the back", "layer.arrange", json!({"to": "back"})),
        ("Group", "layer.precompose", json!({"mode": "move"})),
        ("Copy", "edit.copy", json!({})),
        ("Paste", "edit.paste", json!({})),
        ("Add marker", "layer.addMarker", json!({})),
    ];
    let cells: Vec<_> = ops.iter().map(|o| (o.0, None, false)).collect();
    if let Some((_, id, p)) = grid(app, ui, w, "layer.op", 92.0, &cells, u).and_then(|i| ops.get(i)) {
        exec(app, id, p.clone());
    }
    None
}

// ------------------------------------------------------------------------------------------------
// The easing curve
// ------------------------------------------------------------------------------------------------

/// The part of a property between two keyframes, for the curve editor.
struct Span {
    uid: u64,
    name: String,
    /// Layer times of the two keys in seconds.
    a: f64,
    b: f64,
    hold: bool,
    /// The two handles of a cubic from (0, 0) to (1, 1).
    c: [f32; 4],
    /// How far the value goes per dimension (the path's length for a position).
    far: Vec<f64>,
    n: usize,
    i: usize,
}

fn span(app: &EffectcraftApp, layer: u64) -> Option<Span> {
    let f = props::focus_or_default(app)?;
    let l = app.session.active_comp()?.layer(LayerId(layer))?;
    // The marked property, or the first animated one.
    let mut p = l.props.find(f.uid).filter(|p| p.keys.len() > 1);
    if p.is_none() {
        let mut first = None;
        l.props.walk("", &mut |_, q| {
            if q.keys.len() > 1 && first.is_none() {
                first = Some(q.uid);
            }
        });
        p = first.and_then(|u| l.props.find(u));
    }
    let p = p?;
    let now = l.layer_time(app.session.time());
    let i = p.keys.iter().rposition(|k| k.time <= now).unwrap_or(0).min(p.keys.len().saturating_sub(2));
    let (ka, kb) = (p.keys.get(i)?, p.keys.get(i + 1)?);
    let (a, b) = (ka.time.seconds(), kb.time.seconds());
    let dur = (b - a).max(1e-6);
    let spatial = p.spatial && ka.value.components().len() > 1;
    let far: Vec<f64> =
        if spatial { vec![spatial_segment_length(&p.keys, i)] } else { ka.value.components().iter().zip(kb.value.components()).map(|(x, y)| y - x).collect() };
    // The dimension that moves most stands for the property.
    let d = (0..far.len()).max_by(|x, y| far.get(*x).map_or(0.0, |v: &f64| v.abs()).total_cmp(&far.get(*y).map_or(0.0, |v: &f64| v.abs()))).unwrap_or(0);
    let dv = far.get(d).copied().unwrap_or(0.0);
    let handle = |e: Option<effectcraft_engine::keyframe::Ease>| {
        let e = e.unwrap_or_default();
        let slope = if dv.abs() > 1e-9 { e.speed * dur / dv } else { 1.0 };
        (e.influence as f32, (e.influence * slope) as f32)
    };
    let (x1, y1) = handle(side_ease(&p.keys, i, d, p.spatial, true));
    let (x2, y2) = handle(side_ease(&p.keys, i + 1, d, p.spatial, false));
    Some(Span { uid: p.uid, name: props::label(l, p), a, b, hold: ka.out_interp == Interp::Hold, c: [x1, y1, 1.0 - x2, 1.0 - y2], far, n: p.keys.len(), i })
}

/// Shape one span: the handles as eases on its two keys, for every dimension.
fn set_curve(app: &mut EffectcraftApp, layer: u64, s: &Span, c: [f32; 4], merge: &str) {
    let dur = (s.b - s.a).max(1e-6);
    let (i1, i2) = (f64::from(c[0]).clamp(0.01, 1.0), f64::from(1.0 - c[2]).clamp(0.01, 1.0));
    let (s1, s2) = (f64::from(c[1]) / i1, f64::from(1.0 - c[3]) / i2);
    for (side, at, inf, slope) in [("out", s.a, i1, s1), ("in", s.b, i2, s2)] {
        for (d, dv) in s.far.iter().enumerate() {
            exec(
                app,
                "keys.setEase",
                json!({"layer": layer, "prop": s.uid, "time": at, "side": side, "dim": d, "influence": inf * 100.0, "speed": slope * dv / dur, "merge": merge}),
            );
        }
    }
}

const CURVES: [(&str, [f32; 4]); 12] = [
    ("Linear", [0.33, 0.33, 0.67, 0.67]),
    ("Ease", [0.33, 0.0, 0.67, 1.0]),
    ("Ease in", [0.5, 0.0, 0.8, 0.8]),
    ("Ease out", [0.2, 0.2, 0.5, 1.0]),
    ("Strong", [0.75, 0.0, 0.25, 1.0]),
    ("Fast start", [0.1, 0.8, 0.2, 1.0]),
    ("Slow start", [0.8, 0.0, 0.9, 0.2]),
    ("Snap", [0.9, 0.0, 0.1, 1.0]),
    ("Overshoot", [0.3, 0.6, 0.4, 1.3]),
    ("Pull back", [0.6, -0.3, 0.7, 0.4]),
    ("Both", [0.6, -0.3, 0.4, 1.3]),
    ("Hold", [0.0, 0.0, 1.0, 0.0]),
];

fn cubic(c: [f32; 4], t: f32) -> (f32, f32) {
    let v = 1.0 - t;
    let f = |a: f32, b: f32| 3.0 * v * v * t * a + 3.0 * v * t * t * b + t * t * t;
    (f(c[0], c[2]), f(c[1], c[3]))
}

fn graph(app: &mut EffectcraftApp, ui: &mut Ui, r: Rect, layer: u64, u: f32) {
    let t = app.tokens;
    let Some(s) = span(app, layer) else {
        ui.painter().text(
            r.center(),
            Align2::CENTER_CENTER,
            "Add two keyframes to a property,\nthen shape the move between them here.",
            Tokens::ui(13.5),
            t.text_dim,
        );
        return;
    };
    let wide = r.width() > r.height() * 1.5;
    let (area, side) = if wide {
        let x = r.min.x + r.width() * 0.52;
        (Rect::from_min_max(r.min, pos2(x, r.max.y)), Rect::from_min_max(pos2(x, r.min.y), r.max))
    } else {
        let y = r.max.y - (152.0 * u).min(r.height() * 0.5);
        (Rect::from_min_max(r.min, pos2(r.max.x, y)), Rect::from_min_max(pos2(r.min.x, y), r.max))
    };
    // Room above and below the 0..1 square for overshoot.
    let cap = 26.0 * u;
    let room = Rect::from_min_max(area.min + vec2(22.0 * u, cap + 4.0 * u), area.max - vec2(22.0 * u, 8.0 * u));
    let q = Rect::from_min_max(pos2(room.min.x, room.min.y + room.height() * 0.2), pos2(room.max.x, room.max.y - room.height() * 0.2));
    let at = |x: f32, y: f32| pos2(q.min.x + x * q.width(), q.max.y - y * q.height());
    let p = ui.painter().with_clip_rect(area);
    p.rect_filled(area, 0.0, t.app_bg);
    for i in 0..=4 {
        let f = i as f32 / 4.0;
        p.line_segment([at(f, 0.0), at(f, 1.0)], Stroke::new(1.0, t.separator));
        p.line_segment([at(0.0, f), at(1.0, f)], Stroke::new(1.0, t.separator));
    }
    widgets::text_fit(
        &p,
        pos2(area.min.x + 14.0 * u, area.min.y + 15.0 * u),
        Align2::LEFT_CENTER,
        &format!("{}: keyframe {} to {} of {}", s.name, s.i + 1, s.i + 2, s.n),
        Tokens::medium(12.5),
        area.width() - 28.0 * u,
        t.text_dim,
    );
    let ctx = ui.ctx().clone();
    // While a handle is held its own position shows, not what the engine rounded it to.
    let held = Id::unique("m-graph-held");
    let mut c = ctx.data(|d| d.get_temp::<[f32; 4]>(held)).unwrap_or(s.c);
    let mut moved = false;
    let mut busy = false;
    for (h, name) in [(0usize, "start"), (2, "end")] {
        let pos = at(c[h], c[h + 1].clamp(-0.32, 1.32));
        let hr = Rect::from_center_size(pos, vec2(48.0 * u, 48.0 * u));
        app.auto.add(&format!("mobile.graph.{name}"), hr, "Curve handle");
        let resp = ui.interact(hr, Id::unique(("m-graph", name)), Sense::drag());
        if resp.drag_started() {
            ctx.data_mut(|d| {
                let n = d.get_temp::<u64>(Id::unique("m-graph-n")).unwrap_or(0);
                d.insert_temp(Id::unique("m-graph-n"), n + 1);
            });
        }
        if resp.dragged() {
            busy = true;
            let m = resp.drag_delta();
            c[h] = (c[h] + m.x / q.width()).clamp(0.01, 0.99);
            c[h + 1] = (c[h + 1] - m.y / q.height()).clamp(-0.32, 1.32);
            moved |= m != egui::Vec2::ZERO;
        }
    }
    if busy {
        ctx.data_mut(|d| d.insert_temp(held, c));
    } else {
        ctx.data_mut(|d| d.remove::<[f32; 4]>(held));
    }
    if moved {
        let n = ctx.data(|d| d.get_temp::<u64>(Id::unique("m-graph-n"))).unwrap_or(0);
        set_curve(app, layer, &s, c, &format!("m-graph-{n}"));
    }
    if s.hold && !busy {
        p.line_segment([at(0.0, 0.0), at(1.0, 0.0)], Stroke::new(3.0 * u, t.accent));
        p.line_segment([at(1.0, 0.0), at(1.0, 1.0)], Stroke::new(3.0 * u, t.accent));
    } else {
        let pts: Vec<_> = (0..=48).map(|i| cubic(c, i as f32 / 48.0)).map(|(x, y)| at(x, y)).collect();
        p.add(egui::Shape::line(pts, Stroke::new(3.0 * u, t.accent)));
        for (from, h) in [((0.0, 0.0), 0usize), ((1.0, 1.0), 2)] {
            let end = at(c[h], c[h + 1].clamp(-0.32, 1.32));
            p.line_segment([at(from.0, from.1), end], Stroke::new(1.5 * u, t.text));
            p.circle_filled(end, 9.0 * u, t.text);
            p.circle_stroke(end, 9.0 * u, Stroke::new(3.0 * u, t.accent));
        }
    }
    for e in [(0.0, 0.0), (1.0, 1.0)] {
        p.circle_filled(at(e.0, e.1), 5.0 * u, t.accent);
    }
    // Where the playhead is in this move.
    let now = selected(app).map(|(l, _)| l.layer_time(app.session.time()).seconds()).unwrap_or(0.0);
    let x = ((now - s.a) / (s.b - s.a).max(1e-6)) as f32;
    if (0.0..=1.0).contains(&x) {
        p.line_segment([at(x, 0.0), at(x, 1.0)], Stroke::new(1.0, t.text_faint));
    }
    // Ready curves.
    ui.painter().rect_filled(side, 0.0, t.panel_bg);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(side).id_salt("m-graph-side"));
    child.set_clip_rect(side.intersect(ui.clip_rect()));
    egui::ScrollArea::vertical().id_salt("m-graph-presets").auto_shrink([false, false]).show(&mut child, |ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        ui.add_space(4.0 * u);
        let near = |k: &[f32; 4]| !s.hold && k.iter().zip(&s.c).all(|(a, b)| (a - b).abs() < 0.02);
        let cells: Vec<_> = CURVES.iter().map(|(n, k)| (*n, None, if *n == "Hold" { s.hold } else { near(k) })).collect();
        if let Some((name, k)) = grid(app, ui, side.width(), "graph.preset", 84.0, &cells, u).and_then(|i| CURVES.get(i)) {
            let keys = |app: &mut EffectcraftApp, id: &str, p: Json| {
                exec(app, "keys.select", json!({"keys": [{"layer": layer, "prop": s.uid, "time": s.a}]}));
                exec(app, id, p);
                exec(app, "keys.deselectAll", json!({}));
            };
            if *name == "Hold" {
                keys(app, "keys.interpolation", json!({"out": "hold"}));
            } else {
                if s.hold {
                    keys(app, "keys.interpolation", json!({"out": "bezier"}));
                }
                let n = ctx.data_mut(|d| {
                    let n = d.get_temp::<u64>(Id::unique("m-graph-n")).unwrap_or(0) + 1;
                    d.insert_temp(Id::unique("m-graph-n"), n);
                    n
                });
                set_curve(app, layer, &s, *k, &format!("m-graph-{n}"));
            }
        }
    });
}

// ------------------------------------------------------------------------------------------------
// Whole-composition tools
// ------------------------------------------------------------------------------------------------

fn markers(app: &mut EffectcraftApp, ui: &mut Ui, w: f32, u: f32) -> Option<Go> {
    if wide_button(app, ui, w, "markers.add", "Add a marker here", Btn::Primary, u) {
        exec(app, "comp.addMarker", json!({}));
    }
    let list: Vec<(f64, String)> =
        app.session.active_comp().map(|c| c.markers.iter().map(|m| (m.time.seconds(), m.comment.clone())).collect()).unwrap_or_default();
    if list.is_empty() {
        note(app, ui, w, "Markers show on the ruler. Layers and keyframes snap to them.", u);
    }
    for (i, (at, name)) in list.iter().enumerate() {
        let (r, _) = ui.allocate_exact_size(vec2(w, 46.0 * u), Sense::hover());
        let t = app.tokens;
        ui.painter().line_segment([r.left_bottom(), r.right_bottom()], Stroke::new(1.0, t.separator));
        let del = Rect::from_min_size(pos2(r.max.x - 46.0 * u, r.min.y), vec2(44.0 * u, r.height()));
        let edit = Rect::from_min_size(pos2(del.min.x - 90.0 * u, r.min.y + 5.0 * u), vec2(84.0 * u, r.height() - 10.0 * u));
        let go = Rect::from_min_max(r.min, pos2(edit.min.x, r.max.y));
        let resp = kit::tap(app, ui, go, &format!("mobile.markers.{i}"), "Go to marker");
        let label = if name.is_empty() { format!("{at:.2} s") } else { format!("{at:.2} s   {name}") };
        widgets::text_fit(
            ui.painter(),
            pos2(r.min.x + 14.0 * u, r.center().y),
            Align2::LEFT_CENTER,
            &label,
            Tokens::medium(13.5),
            go.width() - 20.0 * u,
            t.text,
        );
        if resp.clicked() {
            exec(app, "time.set", json!({"time": at}));
        }
        if kit::button(app, ui, edit, "Name", Btn::Secondary, true, &format!("mobile.markers.{i}.name"), u) {
            props::ask_text(app, "Marker name", name, Cmd::new("markers.set", json!({"index": i}), "comment"));
        }
        if kit::icon_tap(app, ui, del, Icon::Trash, "Remove", false, true, &format!("mobile.markers.{i}.remove"), u) {
            exec(app, "markers.delete", json!({"index": i}));
        }
    }
    None
}

fn history(app: &mut EffectcraftApp, ui: &mut Ui, w: f32, u: f32) -> Option<Go> {
    let v = app.session.execute("edit.history.list", json!({})).ok()?;
    let list: Vec<(u64, String, bool)> = v
        .get("states")
        .and_then(Json::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|s| {
                    Some((s.get("index")?.as_u64()?, s.get("label")?.as_str()?.to_string(), s.get("current").and_then(Json::as_bool).unwrap_or(false)))
                })
                .collect()
        })
        .unwrap_or_default();
    for (i, label, on) in list.into_iter().rev() {
        if kit::list_row(app, ui, w, 44.0 * u, None, &label, None, Some(on), true, &format!("mobile.history.{i}"), u) {
            exec(app, "edit.history.goto", json!({"index": i}));
        }
    }
    None
}

fn tools(app: &mut EffectcraftApp, ui: &mut Ui, w: f32, u: f32) -> Option<Go> {
    let mut go = None;
    kit::heading(app, ui, w, "Work on the preview", u);
    let has_3d = app.session.active_comp().is_some_and(|c| c.has_3d());
    let groups: Vec<_> = crate::mobile::GROUPS.iter().filter(|g| !g.needs_3d || has_3d).filter_map(|g| g.tools.first().map(|(t, _)| (g.name, *t))).collect();
    let cells: Vec<_> = groups.iter().map(|(n, t)| (*n, Some(Icon::Pc(t.icon())), app.ui.tool == *t)).collect();
    if let Some((_, t)) = grid(app, ui, w, "tools.draw", 76.0, &cells, u).and_then(|i| groups.get(i)) {
        app.ui.tool = *t;
        go = Some(Go::Close);
    }
    kit::heading(app, ui, w, "This composition", u);
    let quick = [
        ("Settings", Icon::Size, Go::CompSettings),
        ("New", Icon::NewComp, Go::NewComp),
        ("Files", Icon::Folder, Go::Open(Panel::Files)),
        ("Preview", Icon::Eye, Go::Open(Panel::View)),
        ("Markers", Icon::Flag, Go::Open(Panel::Markers)),
        ("History", Icon::History, Go::Open(Panel::History)),
    ];
    let mut cells: Vec<_> = quick.iter().map(|q| (q.0, Some(q.1), false)).collect();
    cells.push(("Save frame", Some(crate::mobile_view::SAVE_ICON), false));
    match grid(app, ui, w, "tools.quick", 76.0, &cells, u) {
        Some(i) if i == quick.len() => crate::mobile_view::save_frame(app),
        Some(i) => go = quick.get(i).map(|q| q.2.clone()),
        None => {}
    }
    kit::heading(app, ui, w, "More panels", u);
    let names = crate::mobile::section_names();
    let cells: Vec<_> = names.iter().map(|n| (*n, None, false)).collect();
    if let Some(n) = grid(app, ui, w, "tools.section", 120.0, &cells, u).and_then(|i| names.get(i)) {
        go = Some(Go::Section(n));
    }
    kit::heading(app, ui, w, "Every command", u);
    let menus = crate::mobile_menu::names();
    let cells: Vec<_> = menus.iter().map(|n| (n.as_str(), None, false)).collect();
    if let Some(n) = grid(app, ui, w, "tools.menu", 100.0, &cells, u).and_then(|i| menus.get(i)) {
        go = Some(Go::Menu(n.clone()));
    }
    go
}

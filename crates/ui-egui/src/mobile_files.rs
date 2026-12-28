//! The project's files and compositions on a phone: a picture for each, a tap adds it to the open
//! composition, and the dots open what else can be done with it.

use effectcraft_engine::project::{FootageKind, ItemId, ItemKind};
use egui::{Align2, Id, Rect, Sense, Ui, pos2, vec2};
use serde_json::json;

use crate::mobile_icons::Icon;
use crate::mobile_kit::{self as kit, Btn};
use crate::mobile_panels::Go;
use crate::mobile_props::{self as props, Cmd, exec};
use crate::theme::Tokens;
use crate::{EffectcraftApp, widgets};

struct Card {
    id: ItemId,
    name: String,
    detail: String,
    icon: Icon,
    comp: bool,
    file: bool,
    open: bool,
}

fn length(secs: f64) -> String {
    let s = secs.round().max(0.0);
    format!("{}:{:02}", (s / 60.0).floor(), s % 60.0)
}

/// Newest first; compositions, then files.
fn cards(app: &EffectcraftApp) -> Vec<Card> {
    let active = app.session.active_comp_id();
    let mut all: Vec<Card> = app
        .session
        .project
        .items
        .iter()
        .filter_map(|(id, it)| {
            let (detail, icon, comp, file) = match &it.kind {
                ItemKind::Folder => return None,
                ItemKind::Comp(c) => (format!("Composition  {}", length(c.duration.seconds())), Icon::Comp, true, false),
                ItemKind::Solid(_) => ("Colour".to_string(), Icon::Solid, false, false),
                ItemKind::Footage(f) if f.missing => ("File is missing".to_string(), Icon::Info, false, true),
                ItemKind::Footage(f) => match f.kind {
                    FootageKind::Still => ("Picture".to_string(), Icon::Image, false, true),
                    FootageKind::Audio => (format!("Sound  {}", length(f.duration.seconds())), Icon::Audio, false, true),
                    FootageKind::Model => ("3D model".to_string(), Icon::Cube, false, true),
                    FootageKind::Data => ("Data".to_string(), Icon::Grid, false, true),
                    FootageKind::Video | FootageKind::Sequence => (format!("Video  {}", length(f.duration.seconds())), Icon::Footage, false, true),
                },
            };
            Some(Card { id: *id, name: it.name.clone(), detail, icon, comp, file, open: Some(*id) == active })
        })
        .collect();
    all.sort_by_key(|c| (!c.comp, std::cmp::Reverse(c.id.0)));
    all
}

/// The item a picked file takes the place of ([`replacing`]).
fn replace_key() -> Id {
    Id::unique("m-files-replace")
}

/// A file was picked to take the place of this item (asked once).
pub fn replacing(ctx: &egui::Context) -> Option<u64> {
    ctx.data_mut(|d| d.remove_temp(replace_key()))
}

pub fn body(app: &mut EffectcraftApp, ui: &mut Ui, w: f32, u: f32) -> Option<Go> {
    let t = app.tokens;
    let ctx = ui.ctx().clone();
    let mut go = None;
    let pad = 10.0 * u;
    let gap = 8.0 * u;
    ui.add_space(8.0 * u);
    let (row, _) = ui.allocate_exact_size(vec2(w, 42.0 * u), Sense::hover());
    let half = (w - 2.0 * pad - gap) / 2.0;
    let left = Rect::from_min_size(pos2(row.min.x + pad, row.min.y), vec2(half, row.height()));
    if kit::button(app, ui, left, "Photo or video", Btn::Primary, true, "mobile.files.media", u) {
        go = Some(Go::Media);
    }
    if kit::button(app, ui, left.translate(vec2(half + gap, 0.0)), "Sound", Btn::Secondary, true, "mobile.files.sound", u) {
        go = Some(Go::Sound);
    }
    ui.add_space(6.0 * u);

    let all = cards(app);
    let cols = (((w - 2.0 * pad + gap) / (112.0 * u + gap)).floor() as usize).max(2);
    let cw = (w - 2.0 * pad - gap * (cols - 1) as f32) / cols as f32;
    let (pic_h, h) = (cw * 0.62, cw * 0.62 + 42.0 * u);
    let mut add = None;
    let mut more = None;
    for (n, chunk) in all.chunks(cols).enumerate() {
        let (line, _) = ui.allocate_exact_size(vec2(w, h + gap), Sense::hover());
        if !ui.is_rect_visible(line) {
            continue;
        }
        for (k, c) in chunk.iter().enumerate() {
            let i = n * cols + k;
            let r = Rect::from_min_size(pos2(line.min.x + pad + k as f32 * (cw + gap), line.min.y), vec2(cw, h));
            let resp = kit::tap(app, ui, r, &format!("mobile.files.{i}"), &c.name);
            ui.painter().rect_filled(r, 10.0 * u, if resp.is_pointer_button_down_on() { t.pressed } else { t.hover });
            let pic = Rect::from_min_size(r.min, vec2(cw, pic_h)).shrink(4.0 * u);
            ui.painter().rect_filled(pic, 7.0 * u, t.app_bg);
            let tex = app.session.project.item(c.id).cloned().and_then(|it| crate::panels::project::thumbnail(app, &ctx, &it));
            match tex.filter(|_| !matches!(c.icon, Icon::Audio | Icon::Info | Icon::Grid)) {
                Some(tex) => {
                    let s = tex.size_vec2();
                    let k = (pic.width() / s.x.max(1.0)).min(pic.height() / s.y.max(1.0));
                    let at = Rect::from_center_size(pic.center(), s * k);
                    ui.painter().image(tex.id(), at, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), egui::Color32::WHITE);
                }
                None => crate::mobile_icons::paint(ui.painter(), Rect::from_center_size(pic.center(), vec2(24.0 * u, 24.0 * u)), c.icon, t.text_dim),
            }
            let dots = Rect::from_min_max(pos2(r.max.x - 36.0 * u, r.max.y - 42.0 * u), r.max);
            let room = dots.min.x - r.min.x - 10.0 * u;
            widgets::text_fit(ui.painter(), pos2(r.min.x + 9.0 * u, r.max.y - 28.0 * u), Align2::LEFT_CENTER, &c.name, Tokens::semibold(12.0), room, t.text);
            let detail = if c.open { "Open now" } else { c.detail.as_str() };
            widgets::text_fit(ui.painter(), pos2(r.min.x + 9.0 * u, r.max.y - 13.0 * u), Align2::LEFT_CENTER, detail, Tokens::ui(10.5), room, t.text_dim);
            if kit::icon_tap(app, ui, dots, Icon::Dots, "More", false, true, &format!("mobile.files.{i}.more"), u) {
                more = Some(i);
            } else if resp.clicked() {
                add = Some(i);
            }
        }
    }
    if let Some(c) = add.and_then(|i| all.get(i)) {
        if c.open {
            app.ui.status = "This composition is open now".into();
        } else if exec(app, "layer.addItem", json!({"item": c.id.0, "time": app.session.time().seconds()})) {
            app.ui.status = format!("Added {}", c.name);
        }
    }
    if let Some(c) = more.and_then(|i| all.get(i)) {
        let id = c.id.0;
        let mut list = Vec::new();
        let mut offer = |name: &str, what: &str| list.push((name.to_string(), json!(format!("{what}:{id}"))));
        if !c.open {
            offer("Add to this composition", "add");
            if c.comp {
                offer("Open", "open");
            }
        }
        offer("Rename", "rename");
        if c.file && app.hooks.phone.pick_media.is_some() {
            offer("Replace with another file", "replace");
        }
        if c.comp {
            offer("Make a copy", "copy");
        }
        // The last composition stays: there would be nothing left to edit.
        if !(c.open && all.iter().filter(|c| c.comp).count() == 1) {
            offer("Delete", "delete");
        }
        props::ask_list(&c.name, list, &json!(null), Cmd::local("mobile.files.do"));
    }
    if let Some((what, id)) =
        props::take_local("mobile.files.do").and_then(|s| s.split_once(':').and_then(|(w, i)| Some((w.to_string(), i.parse::<u64>().ok()?))))
    {
        act(app, &ctx, &what, id);
    }
    go
}

fn act(app: &mut EffectcraftApp, ctx: &egui::Context, what: &str, id: u64) {
    let name = app.session.project.item(ItemId(id)).map(|i| i.name.clone()).unwrap_or_default();
    match what {
        "add" => {
            exec(app, "layer.addItem", json!({"item": id, "time": app.session.time().seconds()}));
        }
        "open" => {
            exec(app, "comp.open", json!({"comp": id}));
        }
        "rename" => props::ask_text(app, "Name", &name, Cmd::new("project.rename", json!({"item": id}), "name")),
        "copy" => {
            exec(app, "project.duplicate", json!({"items": [id]}));
        }
        "replace" => {
            if crate::mobile_import::pick(app, ctx, "anymany") {
                ctx.data_mut(|d| d.insert_temp(replace_key(), id));
            }
        }
        "delete" => {
            let layers = app
                .session
                .execute("project.usage", json!({"items": [id]}))
                .ok()
                .and_then(|v| v.get("layers").and_then(serde_json::Value::as_u64))
                .unwrap_or(0);
            if exec(app, "project.delete", json!({"items": [id]})) {
                app.ui.status = match layers {
                    0 => format!("Deleted {name}"),
                    n => format!("Deleted {name} and its {n} layer{}. Undo brings them back", if n == 1 { "" } else { "s" }),
                };
            }
        }
        _ => {}
    }
}

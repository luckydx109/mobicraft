//! The phone's export page, all on one screen: what to make (video, GIF, pictures, sound), its
//! size and quality and its name; then how far it is, and what became of it. It drives the Render
//! Queue (`renderQueue.add` / `.render` / `.stop`) and reads its state, so a render started here
//! also shows in the Render Queue panel. Success is only reported from the queue item's own
//! status.

use effectcraft_project::render_queue::{OutputFormat, RenderStatus};
use egui::{Align2, Color32, Id, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use serde_json::json;

use crate::mobile::data_dir;
use crate::mobile_comp::{Pen, caption, cells, choice, field};
use crate::mobile_icons::Icon;
use crate::mobile_kit::{self as kit, Btn};
use crate::mobile_props::{self as props, Cmd};
use crate::theme::Tokens;
use crate::{EffectcraftApp, widgets};

#[derive(Clone)]
struct Export {
    format: OutputFormat,
    res: usize,
    best: bool,
    path: String,
}

/// What a phone mostly needs: name, the format's label, detail.
const COMMON: [(&str, &str, &str, Icon); 4] = [
    ("Video", "H.264", "MP4, plays anywhere", Icon::Footage),
    ("Smaller video", "HEVC (H.265)", "MP4, HEVC", Icon::Download),
    ("GIF", "Animated GIF", "Loops, no sound", Icon::Image),
    ("Sound", "WAV", "WAV", Icon::Audio),
];

/// The render's sizes: part of the composition's, and the queue's name for it.
const SIZES: [(f64, &str); 4] = [(1.0, "full"), (0.5, "half"), (1.0 / 3.0, "third"), (0.25, "quarter")];

const GREEN: Color32 = Color32::from_rgb(0x4c, 0xc2, 0x7a);
const RED: Color32 = Color32::from_rgb(0xe8, 0x6a, 0x6a);

fn default_path(app: &EffectcraftApp, format: OutputFormat) -> String {
    let name = app.session.active_comp_id().and_then(|c| app.session.project.item(c)).map(|i| i.name.clone()).unwrap_or_else(|| "Composition".into());
    path_of(&name, format)
}

/// `name` in the exports folder, as `format` wants it.
fn path_of(name: &str, format: OutputFormat) -> String {
    let name = crate::mobile_projects::file_name(name);
    let numbers = if format.is_sequence() { "_[#####]" } else { "" };
    format!("{}/Exports/{name}{numbers}.{}", data_dir(), format.extension())
}

/// The name without folder, numbers and extension.
fn stem(path: &str, format: OutputFormat) -> String {
    let file = std::path::Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    format.output_stem(&file).trim_end_matches("_[#####]").to_string()
}

/// The render this page started: when, and whether its file went to the gallery.
#[derive(Clone, Copy)]
struct Started {
    at: f64,
    kept: bool,
}

fn started_key() -> Id {
    Id::unique("m-export-started")
}

/// Draw the page over `full`. Returns true when it should close.
pub fn show(app: &mut EffectcraftApp, ctx: &egui::Context, full: Rect, u: f32) -> bool {
    let t = app.tokens;
    let key = Id::unique("m-export-state");
    let formats: Vec<OutputFormat> = app.session.exporter.as_ref().map(|e| e.formats()).unwrap_or_default();
    let mut ex: Export = ctx.data(|d| d.get_temp(key)).unwrap_or_else(|| {
        let f = formats.first().copied().unwrap_or_default();
        Export { format: f, res: 0, best: true, path: default_path(app, f) }
    });
    let rendering = app.session.is_rendering();
    let started: Option<Started> = ctx.data(|d| d.get_temp(started_key()));
    if rendering {
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
    let mut close = false;
    let mut start = false;
    egui::Area::new(Id::unique("m-export")).order(egui::Order::Foreground).fixed_pos(full.min).constrain(false).show(ctx, |ui| {
        ui.set_clip_rect(full);
        let (r, _) = ui.allocate_exact_size(full.size(), Sense::click());
        ui.painter().rect_filled(r, 0.0, t.panel_bg);
        app.auto.add("mobile.export.page", r, "Export");
        let head = Rect::from_min_size(r.min, vec2(r.width(), 52.0 * u));
        ui.painter().rect_filled(head, 0.0, t.header_bg);
        ui.painter().line_segment([head.left_bottom(), head.right_bottom()], Stroke::new(1.0, t.separator));
        if kit::icon_tap(app, ui, Rect::from_min_size(head.min, vec2(52.0 * u, head.height())), Icon::ChevronLeft, "Back", false, true, "mobile.export.back", u)
        {
            close = true;
        }
        ui.painter().text(pos2(head.min.x + 54.0 * u, head.center().y), Align2::LEFT_CENTER, "Export", Tokens::semibold(17.0), t.text);
        let m = 16.0 * u;
        let body = Rect::from_min_max(pos2(r.min.x + m, head.max.y), pos2(r.max.x - m, r.max.y - 10.0 * u));
        if rendering {
            progress(app, ui, body, started, u);
        } else if started.is_some() {
            // (the page says it itself)
            app.ui.status.clear();
            app.toast = None;
            if result(app, ui, body, u) {
                close = true;
            }
        } else {
            let ok = Rect::from_min_size(pos2(head.max.x - 104.0 * u, head.center().y - 19.0 * u), vec2(92.0 * u, 38.0 * u));
            let can = !formats.is_empty() && app.session.active_comp().is_some();
            start = kit::button(app, ui, ok, "Export", Btn::Primary, can, "mobile.export.start", u);
            options(app, ui, body, &formats, &mut ex, u);
        }
    });

    keep(app, ctx, rendering, started);
    if start {
        begin(app, ctx, &ex);
    }
    if close {
        ctx.data_mut(|d| {
            d.remove::<Export>(key);
            // (a render goes on in the background; the page comes back to it)
            if !rendering {
                d.remove::<Started>(started_key());
            }
        });
    } else {
        ctx.data_mut(|d| d.insert_temp(key, ex));
    }
    close
}

/// One thing to make: symbol, name and detail. Returns true when it was tapped.
#[allow(clippy::too_many_arguments)]
fn tile(app: &mut EffectcraftApp, ui: &mut Ui, c: Rect, text: (&str, &str), icon: Icon, on: bool, id: &str, u: f32) -> bool {
    let t = app.tokens;
    let resp = kit::tap(app, ui, c, id, text.0);
    ui.painter().rect_filled(c, 12.0 * u, if on || resp.is_pointer_button_down_on() { t.pressed } else { t.hover });
    if on {
        ui.painter().rect_stroke(c, 12.0 * u, Stroke::new(1.8 * u, t.accent), StrokeKind::Inside);
    }
    let y = |part: f32| c.min.y + c.height() * part;
    crate::mobile_icons::paint(
        ui.painter(),
        Rect::from_center_size(pos2(c.center().x, y(0.29)), vec2(22.0, 22.0) * u),
        icon,
        if on { t.accent } else { t.icon_active },
    );
    widgets::text_fit(ui.painter(), pos2(c.center().x, y(0.62)), Align2::CENTER_CENTER, text.0, Tokens::semibold(12.5), c.width() - 8.0 * u, t.text);
    widgets::text_fit(ui.painter(), pos2(c.center().x, y(0.83)), Align2::CENTER_CENTER, text.1, Tokens::ui(10.5), c.width() - 8.0 * u, t.text_dim);
    resp.clicked()
}

fn options(app: &mut EffectcraftApp, ui: &mut Ui, body: Rect, formats: &[OutputFormat], ex: &mut Export, u: f32) {
    let t = app.tokens;
    let Some((w, h, fps, secs)) = app.session.active_comp().map(|c| (c.width, c.height, c.frame_rate.as_f64(), c.duration.seconds())) else {
        ui.painter().text(body.center(), Align2::CENTER_CENTER, "No composition open", Tokens::semibold(15.0), t.text_dim);
        return;
    };
    if formats.is_empty() {
        ui.painter().text(body.center(), Align2::CENTER_CENTER, "Export is not available in this build", Tokens::semibold(15.0), t.text_dim);
        return;
    }
    let mut pen = Pen::new(body, 480.0, 258.0, u);
    let g = 8.0 * u;

    // What to make: the usual formats, and a list of all of them.
    let row = pen.row(34.0);
    caption(app, ui, row, "Make", "", u);
    let usual: Vec<_> = COMMON.iter().filter_map(|c| formats.iter().find(|f| f.label() == c.1).map(|f| (*c, *f))).collect();
    let other = !usual.iter().any(|(_, f)| *f == ex.format);
    let mut to = None;
    for first in [0, 3] {
        let row = pen.row(82.0);
        let cell = cells(row, 3, g);
        for k in 0..3 {
            let c = cell(k);
            let i = first + k;
            // (one picture is made at once: a frame has no length or quality to choose)
            if i == usual.len() {
                if tile(app, ui, c, ("Picture", "Save this frame"), crate::mobile_view::SAVE_ICON, false, "mobile.export.frame", u) {
                    crate::mobile_view::save_frame(app);
                }
                continue;
            }
            let (name, detail, icon, on) = match usual.get(i) {
                Some(((name, _, detail, icon), f)) => (*name, *detail, *icon, *f == ex.format),
                None if i == usual.len() + 1 => {
                    (if other { ex.format.label() } else { "More" }, if other { "Tap for others" } else { "All formats" }, Icon::Dots, other)
                }
                None => continue,
            };
            if tile(app, ui, c, (name, detail), icon, on, &format!("mobile.export.format.{i}"), u) {
                match usual.get(i) {
                    Some((_, f)) => to = Some(*f),
                    None => {
                        let all = formats.iter().map(|f| (f.label().to_string(), json!(f.label()))).collect();
                        props::ask_list("Format", all, &json!(ex.format.label()), Cmd::local("mobile.export.format"));
                    }
                }
            }
        }
        pen.row(8.0);
    }
    if let Some(label) = props::take_local("mobile.export.format") {
        to = formats.iter().find(|f| f.label() == label).copied().or(to);
    }
    if let Some(f) = to {
        ex.path = path_of(&stem(&ex.path, ex.format), f);
        ex.format = f;
    }

    pen.next_column();
    if !ex.format.is_audio_only() {
        let row = pen.row(34.0);
        caption(app, ui, row, "Size in pixels", "", u);
        let row = pen.row(42.0);
        let cell = cells(row, SIZES.len(), g);
        for (i, (k, _)) in SIZES.iter().enumerate() {
            let px = |v: u32| (f64::from(v) * k).round();
            if choice(app, ui, cell(i), &format!("{} × {}", px(w), px(h)), ex.res == i, &format!("mobile.export.res.{i}"), u) {
                ex.res = i;
            }
        }
        let row = pen.row(34.0);
        caption(app, ui, row, "Quality", "", u);
        let row = pen.row(42.0);
        let cell = cells(row, 2, g);
        for (i, name) in ["Best", "Draft, faster"].into_iter().enumerate() {
            if choice(app, ui, cell(i), name, ex.best == (i == 0), &format!("mobile.export.quality.{i}"), u) {
                ex.best = i == 0;
            }
        }
    }
    pen.row(14.0);
    let row = pen.row(46.0);
    if let Some(n) = field(app, ui, row, "Name", &stem(&ex.path, ex.format), false, "mobile.export.path", u).filter(|n| !n.trim().is_empty()) {
        ex.path = path_of(&n, ex.format);
    }
    let row = pen.row(34.0);
    let place = if app.hooks.phone.save_to_gallery.is_some() && !ex.format.is_sequence() { "Goes to your gallery" } else { "Goes to the app's folder" };
    let text = format!("{}  ·  {} fps  ·  {place}", crate::mobile_comp::length_text(secs), props::fmt(fps));
    widgets::text_fit(ui.painter(), pos2(row.center().x, row.center().y), Align2::CENTER_CENTER, &text, Tokens::ui(12.0), row.width(), t.text_dim);
}

fn begin(app: &mut EffectcraftApp, ctx: &egui::Context, ex: &Export) {
    app.stop();
    if let Some(d) = std::path::Path::new(&ex.path).parent()
        && let Err(e) = std::fs::create_dir_all(d)
    {
        app.ui.status = format!("Cannot create {}: {e}", d.display());
        return;
    }
    let size = SIZES.get(ex.res).map_or("full", |s| s.1);
    let added = app.session.execute(
        "renderQueue.add",
        json!({"format": ex.format.label(), "output": ex.path, "quality": if ex.best { "best" } else { "draft" }, "resolution": size}),
    );
    match added.and_then(|_| app.session.execute("renderQueue.render", json!({"wait": false}))) {
        Ok(_) => {
            ctx.data_mut(|d| d.insert_temp(started_key(), Started { at: app.now, kept: false }));
        }
        Err(e) => app.ui.status = format!("Cannot start the export: {e}"),
    }
}

/// Once the page's render is done, its file goes to the phone's gallery.
fn keep(app: &mut EffectcraftApp, ctx: &egui::Context, rendering: bool, started: Option<Started>) {
    let Some(s) = started.filter(|s| !s.kept && !rendering) else { return };
    let Some((status, file)) = app.session.project.render_queue.last().map(|i| (i.status.clone(), i.last_output.clone())) else { return };
    if matches!(status, RenderStatus::Queued | RenderStatus::Rendering) {
        return;
    }
    ctx.data_mut(|d| d.insert_temp(started_key(), Started { kept: true, ..s }));
    if status == RenderStatus::Done
        && let Some(file) = file.filter(|f| !f.contains("[#"))
        && let Some(save) = app.hooks.phone.save_to_gallery.as_ref()
    {
        save(&file);
    }
}

fn wait_text(secs: f64) -> String {
    match secs.ceil() as u64 {
        s if s < 60 => format!("about {s} s left"),
        s => format!("about {} min left", s.div_ceil(60)),
    }
}

fn progress(app: &mut EffectcraftApp, ui: &mut Ui, body: Rect, started: Option<Started>, u: f32) {
    let t = app.tokens;
    let p = app.session.render_progress();
    let (done, total) = p.as_ref().map_or((0, 0), |p| (p.done, p.total));
    let part = if total > 0 { (done as f32 / total as f32).clamp(0.0, 1.0) } else { 0.0 };
    let c = body.center();
    let w = body.width().min(420.0 * u);
    ui.painter().text(pos2(c.x, c.y - 74.0 * u), Align2::CENTER_CENTER, format!("{:.0}%", part * 100.0), Tokens::semibold(40.0), t.text);
    let bar = Rect::from_center_size(pos2(c.x, c.y - 30.0 * u), vec2(w, 10.0 * u));
    ui.painter().rect_filled(bar, 5.0 * u, t.field_bg);
    ui.painter().rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * part, bar.height())), 5.0 * u, t.accent);
    let spent = started.map_or(0.0, |s| app.now - s.at);
    let left = (done > 0 && spent > 2.0).then(|| wait_text(spent * (total.saturating_sub(done)) as f64 / done as f64));
    let text = format!("Frame {done} of {total}{}", left.map(|l| format!("  ·  {l}")).unwrap_or_default());
    ui.painter().text(pos2(c.x, c.y - 4.0 * u), Align2::CENTER_CENTER, text, Tokens::ui(13.0), t.text_dim);
    ui.painter().text(pos2(c.x, c.y + 18.0 * u), Align2::CENTER_CENTER, "Keep the app open until it is done", Tokens::ui(12.0), t.text_faint);
    let b = Rect::from_center_size(pos2(c.x, c.y + 66.0 * u), vec2(w.min(240.0 * u), 46.0 * u));
    if kit::button(app, ui, b, "Stop", Btn::Danger, true, "mobile.export.stop", u) {
        props::exec(app, "renderQueue.stop", json!({}));
    }
}

/// What became of the render. Returns true to go back to editing.
fn result(app: &mut EffectcraftApp, ui: &mut Ui, body: Rect, u: f32) -> bool {
    let t = app.tokens;
    let Some((status, file)) = app.session.project.render_queue.last().map(|i| (i.status.clone(), i.last_output.clone().unwrap_or_default())) else {
        return true;
    };
    let gallery = app.hooks.phone.save_to_gallery.is_some() && !file.contains("[#");
    let name = std::path::Path::new(&file).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let (icon, col, title, detail) = match &status {
        RenderStatus::Done => {
            (Icon::Check, GREEN, if gallery { "Saved in your gallery" } else { "Export finished" }, if gallery { name } else { file.clone() })
        }
        RenderStatus::UserStopped => (Icon::Close, t.text_dim, "Export stopped", String::new()),
        RenderStatus::Failed(e) => (Icon::Close, RED, "Export failed", e.clone()),
        _ => (Icon::Dots, t.text_dim, "Finishing", String::new()),
    };
    let c = body.center();
    let w = body.width().min(420.0 * u);
    let mark = pos2(c.x, c.y - 92.0 * u);
    ui.painter().circle_filled(mark, 30.0 * u, col.gamma_multiply(0.18));
    crate::mobile_icons::paint(ui.painter(), Rect::from_center_size(mark, vec2(32.0, 32.0) * u), icon, col);
    ui.painter().text(pos2(c.x, c.y - 40.0 * u), Align2::CENTER_CENTER, title, Tokens::semibold(18.0), t.text);
    let g = ui.painter().layout(detail, Tokens::ui(12.5), t.text_dim, w);
    ui.painter().galley(pos2(c.x - g.size().x / 2.0, c.y - 22.0 * u), g, t.text_dim);
    let share = status == RenderStatus::Done && gallery && app.hooks.phone.share.is_some();
    let half = (w - 10.0 * u) / 2.0;
    let left = Rect::from_min_size(pos2(c.x - w / 2.0, c.y + 40.0 * u), vec2(half, 46.0 * u));
    let right = left.translate(vec2(half + 10.0 * u, 0.0));
    if share {
        if kit::button(app, ui, left, "Share", Btn::Primary, true, "mobile.export.share", u)
            && let Some(share) = app.hooks.phone.share.as_ref()
        {
            share(&file);
        }
    } else if kit::button(app, ui, left, "Export again", Btn::Secondary, true, "mobile.export.again", u) {
        ui.data_mut(|d| d.remove::<Started>(started_key()));
    }
    kit::button(app, ui, right, "Back to editing", if share { Btn::Secondary } else { Btn::Primary }, true, "mobile.export.done", u)
}

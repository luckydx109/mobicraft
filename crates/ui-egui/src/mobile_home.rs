//! Phone Home: New project, the projects with their pictures (open, rename, copy, delete), opening
//! a project file from anywhere, and About with the licences.
//! Also the unsaved-changes prompt used when leaving the editor, and the project save helper.

use egui::{Align2, Color32, Id, Rect, Sense, Stroke, Ui, pos2, vec2};
use serde_json::json;

use crate::mobile::data_dir;
use crate::mobile_icons::Icon;
use crate::mobile_kit::{self as kit, Btn};
use crate::mobile_projects::{self as projects, Project};
use crate::theme::Tokens;
use crate::{EffectcraftApp, widgets};

/// What About shows: the licences of the work this app is built from.
const LICENCES: [(&str, &str); 4] = [
    ("Notices", include_str!("../../../NOTICE")),
    ("MIT License", include_str!("../../../LICENSE-MIT")),
    ("Apache License 2.0", include_str!("../../../LICENSE-APACHE")),
    ("Fonts, icons and other parts", include_str!("../../../ATTRIBUTION.md")),
];

#[derive(Clone, Copy, PartialEq, Default)]
enum Screen {
    #[default]
    Main,
    New,
    Open,
    About,
}

fn screen_key() -> Id {
    Id::unique("m-home-screen")
}

/// Which Home screen to show next: 0 main, 1 New Project, 2 Open Project.
pub fn goto(ctx: &egui::Context, target: u8) {
    let s = match target {
        1 => Screen::New,
        2 => Screen::Open,
        _ => Screen::Main,
    };
    goto_screen(ctx, s);
}

fn goto_screen(ctx: &egui::Context, s: Screen) {
    ctx.data_mut(|d| d.insert_temp(screen_key(), s));
}

/// Where new projects are saved.
pub fn projects_dir() -> String {
    format!("{}/Projects", data_dir())
}

/// Save the open project: in place when it has a file, else into the projects folder under the
/// composition's name. Returns the saved path.
pub fn save_project(app: &mut EffectcraftApp, force_new: bool) -> Result<String, String> {
    if let Some(p) = app.session.path.clone().filter(|_| !force_new) {
        app.session.execute("file.save", json!({})).map_err(|e| e.to_string())?;
        return Ok(p);
    }
    let dir = projects_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("Cannot create {dir}: {e}"))?;
    let name = app.session.active_comp_id().and_then(|c| app.session.project.item(c)).map(|i| i.name.clone()).unwrap_or_default();
    let path = projects::free_path(std::path::Path::new(&dir), &name).to_string_lossy().into_owned();
    app.session.execute("file.saveAs", json!({"path": path})).map_err(|e| e.to_string())?;
    projects::refresh();
    Ok(path)
}

/// Seconds after the last change until the project is written.
const SAVE_AFTER: f64 = 1.5;

/// Write the project shortly after each change. A phone may end the app at any moment without
/// telling it, so nothing may wait for a Save button.
pub fn keep_saved(app: &mut EffectcraftApp, ctx: &egui::Context) {
    /// The revision seen last, since when, and whether writing it failed.
    #[derive(Clone, Copy)]
    struct Seen {
        revision: u64,
        since: f64,
        failed: bool,
    }
    if !app.session.is_dirty() {
        return;
    }
    let key = Id::unique("m-keep-saved");
    let (now, focused, touching) = ctx.input(|i| (i.time, i.focused, i.pointer.any_down()));
    let revision = app.session.revision;
    let seen = ctx.data(|d| d.get_temp::<Seen>(key)).filter(|s| s.revision == revision).unwrap_or(Seen { revision, since: now, failed: false });
    ctx.data_mut(|d| d.insert_temp(key, seen));
    if seen.failed {
        return;
    }
    // Another app came to the front: this may be the last frame for a long time.
    let waits = focused && (touching || app.playback.playing || now - seen.since < SAVE_AFTER);
    if waits {
        ctx.request_repaint_after(std::time::Duration::from_millis(500));
        return;
    }
    if !save_quietly(app) {
        ctx.data_mut(|d| d.insert_temp(key, Seen { failed: true, ..seen }));
    }
}

/// Save without a message, unless it fails.
pub fn save_quietly(app: &mut EffectcraftApp) -> bool {
    let before = app.session.events.len();
    match save_project(app, false) {
        Ok(_) => {
            let mut i = 0;
            app.session.events.retain(|e| {
                i += 1;
                i <= before || !matches!(e, effectcraft_engine::Event::Toast { error: false, .. })
            });
            true
        }
        Err(e) => {
            app.ui.status = format!("Not saved: {e}");
            false
        }
    }
}

/// The Home page.
pub fn show(app: &mut EffectcraftApp, ui: &mut Ui, ctx: &egui::Context, full: Rect, u: f32) {
    let t = app.tokens;
    let screen: Screen = ctx.data(|d| d.get_temp(screen_key())).unwrap_or_default();
    ui.painter().rect_filled(full, 0.0, t.app_bg);
    // The phone's Back: one step out of whatever is open.
    let asking = ctx.data(|d| d.get_temp::<Ask>(ask_key())).is_some();
    if (screen != Screen::Main || asking || crate::mobile_props::sheet_open())
        && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::BrowserBack))
    {
        if crate::mobile_props::sheet_open() {
            crate::mobile_props::close_sheet();
        } else if asking {
            ctx.data_mut(|d| d.remove::<Ask>(ask_key()));
        } else {
            goto_screen(ctx, Screen::Main);
            return;
        }
    }
    match screen {
        Screen::Main => main_screen(app, ui, ctx, full, u),
        Screen::New => {
            if let Some(created) = crate::mobile_comp::show(app, ctx, full, u, crate::mobile_comp::For::NewProject) {
                ctx.data_mut(|d| d.insert_temp(screen_key(), Screen::Main));
                if created {
                    app.ui.start_screen = false;
                }
            }
        }
        Screen::About => {
            if about(app, ctx, full, u) {
                ctx.data_mut(|d| d.insert_temp(screen_key(), Screen::Main));
            }
        }
        Screen::Open => {
            if open_picker(app, ctx, full, u) {
                ctx.data_mut(|d| d.insert_temp(screen_key(), Screen::Main));
            }
        }
    }
}

/// When a file was last saved, in words.
fn saved_when(at: Option<std::time::SystemTime>) -> String {
    let Some(ago) = at.and_then(|m| m.elapsed().ok()) else { return "Just now".into() };
    let of = |n: u64, what: &str| format!("{n} {what}{} ago", if n == 1 { "" } else { "s" });
    match ago.as_secs() / 60 {
        0 => "Just now".into(),
        m if m < 60 => of(m, "minute"),
        m if m < 60 * 24 => of(m / 60, "hour"),
        m => of(m / (60 * 24), "day"),
    }
}

/// What is asked about a project: its actions, or whether to delete it.
#[derive(Clone, PartialEq)]
enum Ask {
    Actions(Project),
    Delete(Project),
}

fn ask_key() -> Id {
    Id::unique("m-home-ask")
}

fn open_project(app: &mut EffectcraftApp, path: &str) {
    match app.session.execute("file.open", json!({"path": path})) {
        Ok(_) => app.ui.start_screen = false,
        Err(e) => app.ui.status = format!("Cannot open the project: {e}"),
    }
}

/// Home: a new project, and the ones there are with their pictures.
fn main_screen(app: &mut EffectcraftApp, ui: &mut Ui, ctx: &egui::Context, full: Rect, u: f32) {
    let t = app.tokens;
    let wide = full.width() > full.height();
    let m = 16.0 * u;
    let head = Rect::from_min_size(full.min + vec2(m, 6.0 * u), vec2(full.width() - 2.0 * m, 52.0 * u));
    ui.painter().text(pos2(head.min.x, head.center().y), Align2::LEFT_CENTER, "Mobicraft", Tokens::semibold(25.0), t.text);
    let b = vec2(46.0 * u, 46.0 * u);
    let cell = |i: f32| Rect::from_center_size(pos2(head.max.x + 8.0 * u - b.x * (i + 0.5), head.center().y), b);
    if kit::icon_tap(app, ui, cell(0.0), Icon::Info, "About and licences", false, true, "mobile.home.about", u) {
        goto_screen(ctx, Screen::About);
    }
    if kit::icon_tap(app, ui, cell(1.0), Icon::Folder, "Open a project file", false, true, "mobile.home.open", u) {
        goto_screen(ctx, Screen::Open);
    }
    let (new, top) = if wide {
        let r = Rect::from_min_max(pos2(cell(1.0).min.x - 196.0 * u, head.min.y + 5.0 * u), pos2(cell(1.0).min.x - 10.0 * u, head.max.y - 5.0 * u));
        (r, head.max.y + 6.0 * u)
    } else {
        let r = Rect::from_min_size(pos2(head.min.x, head.max.y + 8.0 * u), vec2(head.width(), 62.0 * u));
        (r, r.max.y + 12.0 * u)
    };
    let resp = kit::tap(app, ui, new, "mobile.home.new", "New project");
    ui.painter().rect_filled(new, 16.0 * u, if resp.is_pointer_button_down_on() { t.accent_hover } else { t.accent });
    let g = ui.painter().layout_no_wrap("New project".into(), Tokens::semibold(16.0), kit::ON_ACCENT);
    let x = new.center().x - (g.size().x + 32.0 * u) / 2.0;
    crate::mobile_icons::paint(ui.painter(), Rect::from_min_size(pos2(x, new.center().y - 12.0 * u), vec2(24.0, 24.0) * u), Icon::Plus, kit::ON_ACCENT);
    ui.painter().galley(pos2(x + 32.0 * u, new.center().y - g.size().y / 2.0), g, kit::ON_ACCENT);
    if resp.clicked() {
        goto_screen(ctx, Screen::New);
    }

    let offer = crate::mobile_update::card_height(app, ctx) * u;
    if offer > 0.0 {
        let r = Rect::from_min_size(pos2(head.min.x, top), vec2(head.width(), offer));
        crate::mobile_update::card(app, ui, r, u);
    }
    let top = top + if offer > 0.0 { offer + 12.0 * u } else { 0.0 };
    let list = projects::list(app);
    let body = Rect::from_min_max(pos2(full.min.x, top), full.max);
    if list.is_empty() {
        let c = body.center() - vec2(0.0, 24.0 * u);
        crate::mobile_icons::paint(ui.painter(), Rect::from_center_size(c - vec2(0.0, 40.0 * u), vec2(54.0, 54.0) * u), Icon::Footage, t.text_faint);
        ui.painter().text(c + vec2(0.0, 12.0 * u), Align2::CENTER_CENTER, "No projects yet", Tokens::semibold(16.0), t.text);
        ui.painter().text(c + vec2(0.0, 36.0 * u), Align2::CENTER_CENTER, "They save themselves and show up here", Tokens::ui(13.0), t.text_dim);
    } else {
        cards(app, ui, ctx, body, &list, u);
    }
    match ctx.data(|d| d.get_temp::<Ask>(ask_key())) {
        Some(Ask::Actions(p)) => actions(app, ctx, full, p, u),
        Some(Ask::Delete(p)) => confirm_delete(app, ctx, full, p, u),
        None => {}
    }
}

/// The projects, as cards in columns.
fn cards(app: &mut EffectcraftApp, ui: &mut Ui, ctx: &egui::Context, body: Rect, list: &[Project], u: f32) {
    let t = app.tokens;
    let (m, gap) = (16.0 * u, 12.0 * u);
    let room = body.width() - 2.0 * m;
    let cols = (((room + gap) / (150.0 * u + gap)).floor() as usize).max(2);
    let w = (room - gap * (cols - 1) as f32) / cols as f32;
    let (pic_h, h) = (w * 0.82, w * 0.82 + 50.0 * u);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body).id_salt("m-home-projects"));
    child.set_clip_rect(body);
    egui::ScrollArea::vertical().id_salt("m-home-projects-scroll").auto_shrink([false, false]).show(&mut child, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let (r, _) = ui.allocate_exact_size(vec2(body.width(), 28.0 * u), Sense::hover());
        ui.painter().text(pos2(r.min.x + m, r.center().y), Align2::LEFT_CENTER, "Projects", Tokens::semibold(13.5), t.text_dim);
        for (row, chunk) in list.chunks(cols).enumerate() {
            let (line, _) = ui.allocate_exact_size(vec2(body.width(), h + gap), Sense::hover());
            if !ui.is_rect_visible(line) {
                continue;
            }
            for (col, p) in chunk.iter().enumerate() {
                let i = row * cols + col;
                let r = Rect::from_min_size(pos2(line.min.x + m + col as f32 * (w + gap), line.min.y), vec2(w, h));
                let resp = kit::tap(app, ui, r, &format!("mobile.home.project.{i}"), &p.name);
                let down = resp.is_pointer_button_down_on();
                ui.painter().rect_filled(r, 14.0 * u, if down { t.pressed } else { t.panel_bg });
                ui.painter().rect_stroke(r, 14.0 * u, Stroke::new(1.0, t.separator), egui::StrokeKind::Inside);
                let pic = Rect::from_min_size(r.min, vec2(w, pic_h)).shrink(7.0 * u);
                ui.painter().rect_filled(pic, 9.0 * u, t.app_bg);
                if let Some(tex) = projects::picture(ctx, p) {
                    let k = (pic.width() / tex.size_vec2().x).min(pic.height() / tex.size_vec2().y);
                    let at = Rect::from_center_size(pic.center(), tex.size_vec2() * k);
                    ui.painter().add(
                        egui::epaint::RectShape::filled(at, 6.0 * u, Color32::WHITE).with_texture(tex.id(), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0))),
                    );
                } else {
                    crate::mobile_icons::paint(ui.painter(), Rect::from_center_size(pic.center(), vec2(34.0, 34.0) * u), Icon::Footage, t.text_faint);
                }
                let y = r.min.y + pic_h;
                let dots = Rect::from_min_max(pos2(r.max.x - 40.0 * u, y - 2.0 * u), r.max);
                let tw = w - 12.0 * u - dots.width();
                widgets::text_fit(ui.painter(), pos2(r.min.x + 11.0 * u, y + 13.0 * u), Align2::LEFT_CENTER, &p.name, Tokens::semibold(13.5), tw, t.text);
                widgets::text_fit(
                    ui.painter(),
                    pos2(r.min.x + 11.0 * u, y + 32.0 * u),
                    Align2::LEFT_CENTER,
                    &saved_when(p.saved),
                    Tokens::ui(11.5),
                    tw,
                    t.text_dim,
                );
                // (after the card, so it is on top of it)
                let more = kit::icon_tap(app, ui, dots, Icon::Dots, "Rename, copy or delete", false, true, &format!("mobile.home.project.{i}.more"), u);
                if more || resp.long_touched() {
                    ctx.data_mut(|d| d.insert_temp(ask_key(), Ask::Actions(p.clone())));
                } else if resp.clicked() {
                    open_project(app, &p.path);
                }
            }
        }
        ui.add_space(12.0 * u);
    });
}

/// What can be done with a project, from its dots or by holding it.
fn actions(app: &mut EffectcraftApp, ctx: &egui::Context, full: Rect, p: Project, u: f32) {
    let t = app.tokens;
    let row = 54.0 * u;
    let mut next = Some(Ask::Actions(p.clone()));
    // The new name, once it is typed.
    if let Some(name) = crate::mobile_props::take_local("mobile.home.rename") {
        if let Err(e) = projects::rename(app, &p.path, &name) {
            app.ui.status = format!("Not renamed: {e}");
        }
        ctx.data_mut(|d| d.remove::<Ask>(ask_key()));
        return;
    }
    if crate::mobile_props::sheet_open() {
        return;
    }
    let dismissed = kit::sheet(t, ctx, "m-home-actions", full, (52.0 * u + 4.0 * row + 14.0 * u).min(full.height()), u, |ui, inner| {
        let title = Rect::from_min_size(inner.min, vec2(inner.width(), 44.0 * u));
        widgets::text_fit(
            ui.painter(),
            pos2(title.min.x + 14.0 * u, title.center().y),
            Align2::LEFT_CENTER,
            &p.name,
            Tokens::semibold(16.0),
            title.width() - 28.0 * u,
            t.text,
        );
        let entries = [("Open", Icon::Footage), ("Rename", Icon::Pencil), ("Make a copy", Icon::Duplicate), ("Delete", Icon::Trash)];
        let room = (inner.max.y - title.max.y) / entries.len() as f32;
        for (i, (name, icon)) in entries.into_iter().enumerate() {
            let r = Rect::from_min_size(pos2(inner.min.x, title.max.y + row.min(room) * i as f32), vec2(inner.width(), row.min(room)));
            let id = format!("mobile.home.action.{}", ["open", "rename", "copy", "delete"][i]);
            let resp = kit::tap(app, ui, r, &id, name);
            if resp.is_pointer_button_down_on() {
                ui.painter().rect_filled(r, 10.0 * u, t.pressed);
            }
            let col = if i == 3 { RED } else { t.text };
            crate::mobile_icons::paint(ui.painter(), Rect::from_center_size(pos2(r.min.x + 28.0 * u, r.center().y), vec2(23.0, 23.0) * u), icon, col);
            ui.painter().text(pos2(r.min.x + 56.0 * u, r.center().y), Align2::LEFT_CENTER, name, Tokens::medium(15.0), col);
            if !resp.clicked() {
                continue;
            }
            match i {
                0 => {
                    next = None;
                    open_project(app, &p.path);
                }
                1 => crate::mobile_props::ask_local(app, "Project name", &p.name, false, "mobile.home.rename"),
                2 => {
                    next = None;
                    if let Err(e) = projects::duplicate(&p.path) {
                        app.ui.status = format!("Not copied: {e}");
                    }
                }
                _ => next = Some(Ask::Delete(p.clone())),
            }
        }
    });
    if dismissed {
        next = None;
    }
    ctx.data_mut(|d| match next {
        Some(a) => {
            d.insert_temp(ask_key(), a);
        }
        None => d.remove::<Ask>(ask_key()),
    });
}

const RED: Color32 = Color32::from_rgb(0xff, 0x7b, 0x72);

fn confirm_delete(app: &mut EffectcraftApp, ctx: &egui::Context, full: Rect, p: Project, u: f32) {
    let t = app.tokens;
    let mut done = kit::scrim(ctx, "m-delete-scrim", full, 160);
    let w = (full.width() - 40.0 * u).min(360.0 * u);
    let card = Rect::from_center_size(full.center(), vec2(w, 198.0 * u));
    kit::overlay(ctx, "m-delete", card, |ui| {
        ui.painter().rect_filled(card, 20.0 * u, t.panel_bg);
        ui.painter().rect_stroke(card, 20.0 * u, Stroke::new(1.0, t.separator), egui::StrokeKind::Inside);
        let x = card.min.x + 20.0 * u;
        let tw = w - 40.0 * u;
        widgets::text_fit(
            ui.painter(),
            pos2(x, card.min.y + 32.0 * u),
            Align2::LEFT_CENTER,
            &format!("Delete {}?", p.name),
            Tokens::semibold(17.0),
            tw,
            t.text,
        );
        let g = ui.painter().layout(
            "The project is removed from this phone for good. Your gallery and exported videos stay as they are.".into(),
            Tokens::ui(13.5),
            t.text_dim,
            tw,
        );
        ui.painter().galley(pos2(x, card.min.y + 52.0 * u), g, t.text_dim);
        let half = (tw - 10.0 * u) / 2.0;
        let y = card.max.y - 64.0 * u;
        if kit::button(app, ui, Rect::from_min_size(pos2(x, y), vec2(half, 46.0 * u)), "Keep", Btn::Secondary, true, "mobile.home.delete.keep", u) {
            done = true;
        }
        let r = Rect::from_min_size(pos2(x + half + 10.0 * u, y), vec2(half, 46.0 * u));
        if kit::button(app, ui, r, "Delete", Btn::Danger, true, "mobile.home.delete.ok", u) {
            done = true;
            if let Err(e) = projects::delete(app, &p.path) {
                app.ui.status = format!("Not deleted: {e}");
            }
        }
    });
    if done {
        ctx.data_mut(|d| d.remove::<Ask>(ask_key()));
    }
}

/// What this app is and the licences of what it is built from; returns true when done.
fn about(app: &mut EffectcraftApp, ctx: &egui::Context, full: Rect, u: f32) -> bool {
    let t = app.tokens;
    let mut close = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::BrowserBack));
    egui::Area::new(Id::unique("m-about")).order(egui::Order::Foreground).fixed_pos(full.min).constrain(false).show(ctx, |ui| {
        ui.set_clip_rect(full);
        let (r, _) = ui.allocate_exact_size(full.size(), Sense::click());
        ui.painter().rect_filled(r, 0.0, t.panel_bg);
        let head = Rect::from_min_size(r.min, vec2(r.width(), 52.0 * u));
        ui.painter().rect_filled(head, 0.0, t.header_bg);
        close |= kit::icon_tap(app, ui, Rect::from_min_size(head.min, vec2(48.0 * u, head.height())), Icon::ChevronLeft, "Back", false, true, "mobile.about.back", u);
        ui.painter().text(pos2(head.min.x + 50.0 * u, head.center().y), Align2::LEFT_CENTER, "About and licences", Tokens::semibold(17.0), t.text);
        let body = Rect::from_min_max(pos2(r.min.x + 16.0 * u, head.max.y), pos2(r.max.x - 16.0 * u, r.max.y));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body).id_salt("m-about-body"));
        child.set_clip_rect(body);
        egui::ScrollArea::vertical().id_salt("m-about-scroll").auto_shrink([false, false]).show(&mut child, |ui| {
            let w = ui.available_width() - 8.0 * u;
            let para = |ui: &mut Ui, text: &str, font: egui::FontId, col: Color32| {
                let g = ui.painter().layout(text.to_string(), font, col, w);
                let (r, _) = ui.allocate_exact_size(vec2(w, g.size().y + 12.0 * u), Sense::hover());
                ui.painter().galley(r.min, g, col);
            };
            ui.add_space(10.0 * u);
            let (row, _) = ui.allocate_exact_size(vec2(w, 60.0 * u), Sense::hover());
            crate::mobile_update::about_row(app, ui, row, u);
            ui.add_space(8.0 * u);
            para(ui, "Mobicraft is a phone editor based on EffectCraft, an open source program by the ArtCraft team and the EffectCraft contributors. Mobicraft is a separate project: the ArtCraft team does not make or support it.", Tokens::ui(14.0), t.text);
            para(ui, "EffectCraft's source: github.com/storytold/effectcraft", Tokens::ui(13.0), t.text_dim);
            for (name, text) in LICENCES {
                para(ui, name, Tokens::semibold(15.0), t.text);
                // In parts, so a long licence only lays out what is on screen.
                for part in text.split("\n\n") {
                    para(ui, part, Tokens::ui(11.5), t.text_dim);
                }
            }
        });
    });
    close
}

// ---------------------------------------------------------------------------------------------
// Open Project
// ---------------------------------------------------------------------------------------------

/// Pick a project file from the projects folder or any folder; returns true when done.
fn open_picker(app: &mut EffectcraftApp, ctx: &egui::Context, full: Rect, u: f32) -> bool {
    let t = app.tokens;
    let Some(browser) = app.session.media_browser() else {
        app.ui.status = "Browsing files is not available here".into();
        return true;
    };
    let did = Id::unique("m-open-dir");
    let default = if std::path::Path::new(&projects_dir()).is_dir() { projects_dir() } else { browser.home() };
    let dir: String = ctx.data(|d| d.get_temp(did)).unwrap_or(default);
    let listing = browser.list(&dir, false);
    let up = browser.parent(&dir);
    let mut close = false;
    let mut go: Option<String> = None;
    let mut open: Option<String> = None;
    egui::Area::new(Id::unique("m-open")).order(egui::Order::Foreground).fixed_pos(full.min).constrain(false).show(ctx, |ui| {
        ui.set_clip_rect(full);
        let (r, _) = ui.allocate_exact_size(full.size(), Sense::click());
        ui.painter().rect_filled(r, 0.0, t.panel_bg);
        let head = Rect::from_min_size(r.min, vec2(r.width(), 56.0 * u));
        ui.painter().rect_filled(head, 0.0, t.header_bg);
        if kit::icon_tap(app, ui, Rect::from_min_size(head.min, vec2(52.0 * u, head.height())), Icon::ChevronLeft, "Back", false, true, "mobile.open.back", u) {
            close = true;
        }
        ui.painter().text(pos2(head.min.x + 52.0 * u, head.center().y), Align2::LEFT_CENTER, "Open Project", Tokens::semibold(17.0), t.text);
        // Places, then the path row.
        let places = browser.places();
        let mut px = r.min.x + 12.0 * u;
        let py = head.max.y + 8.0 * u;
        let mut chips: Vec<(String, String)> = vec![("Projects".into(), projects_dir())];
        chips.extend(places);
        for (name, path) in &chips {
            let cw = ui.painter().layout_no_wrap(name.clone(), Tokens::medium(13.0), Color32::WHITE).size().x + 28.0 * u;
            if px + cw > r.max.x - 8.0 * u {
                break;
            }
            let cr = Rect::from_min_size(pos2(px, py), vec2(cw, 36.0 * u));
            px += cw + 8.0 * u;
            let on = *path == dir;
            let resp = kit::tap(app, ui, cr, &format!("mobile.open.place.{name}"), name);
            ui.painter().rect_filled(
                cr,
                cr.height() / 2.0,
                if on {
                    t.accent
                } else if resp.is_pointer_button_down_on() {
                    t.pressed
                } else {
                    t.hover
                },
            );
            ui.painter().text(cr.center(), Align2::CENTER_CENTER, name, Tokens::medium(13.0), if on { kit::ON_ACCENT } else { t.text });
            if resp.clicked() {
                go = Some(path.clone());
            }
        }
        let path_row = Rect::from_min_size(pos2(r.min.x, py + 44.0 * u), vec2(r.width(), 44.0 * u));
        let upr = Rect::from_min_size(path_row.min, vec2(48.0 * u, path_row.height()));
        if kit::icon_tap(app, ui, upr, Icon::ChevronLeft, "Up", false, up.is_some(), "mobile.open.up", u)
            && let Some(p) = &up
        {
            go = Some(p.clone());
        }
        widgets::text_fit(
            ui.painter(),
            pos2(upr.max.x, path_row.center().y),
            Align2::LEFT_CENTER,
            &dir,
            Tokens::mono(11.0),
            r.width() - upr.width() - 12.0 * u,
            t.text_dim,
        );
        // Folders and project files.
        let body = Rect::from_min_max(pos2(r.min.x, path_row.max.y), r.max);
        let entries: Vec<_> = match &listing {
            Ok(e) => e.iter().filter(|e| e.is_dir || e.name.ends_with(".ecproj")).cloned().collect(),
            Err(msg) => {
                ui.painter().text(body.center(), Align2::CENTER_CENTER, msg, Tokens::ui(12.0), t.text_dim);
                return;
            }
        };
        if entries.is_empty() {
            ui.painter().text(body.center(), Align2::CENTER_CENTER, "No projects in this folder", Tokens::ui(13.0), t.text_faint);
            return;
        }
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body).id_salt("m-open-list"));
        child.set_clip_rect(body);
        egui::ScrollArea::vertical().id_salt("m-open-scroll").auto_shrink([false, false]).show(&mut child, |ui| {
            for (i, e) in entries.iter().enumerate() {
                let icon = if e.is_dir { Icon::Folder } else { Icon::Comp };
                if kit::list_row(
                    app,
                    ui,
                    body.width(),
                    56.0 * u,
                    Some(icon),
                    &e.name,
                    if e.is_dir { Some("›") } else { None },
                    None,
                    true,
                    &format!("mobile.open.entry.{i}"),
                    u,
                ) {
                    if e.is_dir {
                        go = Some(e.path.clone());
                    } else {
                        open = Some(e.path.clone());
                    }
                }
            }
        });
    });
    if let Some(d) = go {
        ctx.data_mut(|data| data.insert_temp(did, d));
    }
    if let Some(p) = open {
        match app.session.execute("file.open", json!({"path": p})) {
            Ok(_) => {
                app.ui.start_screen = false;
                close = true;
            }
            Err(e) => app.ui.status = format!("Cannot open the project: {e}"),
        }
    }
    if close {
        ctx.data_mut(|d| d.remove::<String>(did));
    }
    close
}

// ---------------------------------------------------------------------------------------------
// Leaving the editor when saving failed
// ---------------------------------------------------------------------------------------------

/// Asked only when the project could not be written. `Some(true)`: go Home (saved or discarded); `Some(false)`: stay.
pub fn confirm_leave(app: &mut EffectcraftApp, ctx: &egui::Context, full: Rect, u: f32) -> Option<bool> {
    let t = app.tokens;
    let mut out: Option<bool> = None;
    let dismissed = kit::scrim(ctx, "m-leave-scrim", full, 160);
    if dismissed {
        return Some(false);
    }
    let w = (full.width() - 40.0 * u).min(360.0 * u);
    let card = Rect::from_center_size(full.center(), vec2(w, 232.0 * u));
    let mut save = false;
    kit::overlay(ctx, "m-leave", card, |ui| {
        ui.painter().rect_filled(card, 20.0 * u, t.panel_bg);
        ui.painter().rect_stroke(card, 20.0 * u, Stroke::new(1.0, t.separator), egui::StrokeKind::Inside);
        ui.painter().text(pos2(card.center().x, card.min.y + 34.0 * u), Align2::CENTER_CENTER, "Leave without saving?", Tokens::semibold(18.0), t.text);
        ui.painter().text(pos2(card.center().x, card.min.y + 64.0 * u), Align2::CENTER_CENTER, "The project could not be saved.", Tokens::ui(13.0), t.text_dim);
        let bw = w - 40.0 * u;
        let x = card.min.x + 20.0 * u;
        if kit::button(
            app,
            ui,
            Rect::from_min_size(pos2(x, card.min.y + 88.0 * u), vec2(bw, 44.0 * u)),
            "Try again",
            Btn::Primary,
            true,
            "mobile.leave.save",
            u,
        ) {
            save = true;
        }
        let half = (bw - 10.0 * u) / 2.0;
        if kit::button(
            app,
            ui,
            Rect::from_min_size(pos2(x, card.min.y + 140.0 * u), vec2(half, 44.0 * u)),
            "Leave",
            Btn::Danger,
            true,
            "mobile.leave.discard",
            u,
        ) {
            out = Some(true);
        }
        if kit::button(
            app,
            ui,
            Rect::from_min_size(pos2(x + half + 10.0 * u, card.min.y + 140.0 * u), vec2(half, 44.0 * u)),
            "Cancel",
            Btn::Secondary,
            true,
            "mobile.leave.cancel",
            u,
        ) {
            out = Some(false);
        }
    });
    if save {
        match save_project(app, false) {
            Ok(p) => {
                app.ui.status = format!("Saved to {p}");
                out = Some(true);
            }
            Err(e) => app.ui.status = format!("Not saved: {e}"),
        }
    }
    out
}

//! Touch-first phone UI: the same engine and commands as the desktop UI, arranged for thumbs
//! (`design/mobile/DESIGN.md`). From the top: a thin bar (home, composition, undo, redo, tools,
//! export), the preview, the play row, the timeline (`mobile_timeline`), and the bar of tools that
//! follows the selection (`mobile_panels`). A tool opens in place of the timeline, so the preview
//! always stays in view; nothing floats over either.
//!
//! Active on Android, or on any platform when `EFFECTCRAFT_MOBILE_UI=1` is set (to try it in a
//! narrow desktop window). Nothing here edits the project directly; every edit is a command
//! (`menus::invoke` / `Session::execute`), as in the desktop UI.
//!
//! The mobile UI lives in the `mobile*.rs` modules; the shared files carry only small, marked
//! hooks (see `docs/MOBILE_UI.md`), so updates from the desktop repository merge cleanly.

use egui::{Align2, Color32, Id, Rect, Stroke, Ui, pos2, vec2};
use serde_json::json;

use crate::dock::PanelKind;
use crate::icons::Icon;
use crate::mobile_kit::{self as kit, Btn, Item};
use crate::mobile_panels::{self as tools, Go, Panel};
use crate::state::Tool;
use crate::theme::Tokens;
use crate::{EffectcraftApp, menus, panels, widgets};

pub use crate::mobile_kit::dp;

static FORCED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Switch the phone layout on regardless of platform (tests, previews).
pub fn set_forced(on: bool) {
    FORCED.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Whether the phone layout replaces the docked desktop layout.
pub fn active() -> bool {
    static ENV: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    cfg!(target_os = "android")
        || FORCED.load(std::sync::atomic::Ordering::Relaxed)
        || *ENV.get_or_init(|| std::env::var_os("EFFECTCRAFT_MOBILE_UI").is_some_and(|v| v != "0"))
}

/// The status message or the latest toast, under the top bar, where it covers neither the picture's
/// middle nor the tools. It goes after a few seconds or at a tap.
pub(crate) fn toast(app: &mut EffectcraftApp, ctx: &egui::Context) {
    const SHOW: f64 = 3.5;
    let now = ctx.input(|i| i.time);
    let since = Id::new("m-toast");
    let msg = if app.ui.status.is_empty() { app.toast.as_ref().filter(|(_, at)| now - at < SHOW).map(|(m, _)| m.clone()) } else { Some(app.ui.status.clone()) };
    let Some(msg) = msg else {
        ctx.data_mut(|d| d.remove::<(String, f64)>(since));
        return;
    };
    let (was, at): (String, f64) = ctx.data(|d| d.get_temp(since)).unwrap_or_default();
    let at = if was == msg { at } else { now };
    ctx.data_mut(|d| d.insert_temp(since, (msg.clone(), at)));
    ctx.request_repaint_after(std::time::Duration::from_millis(500));
    let u = dp(ctx);
    let t = app.tokens;
    let full = safe_rect(app, ctx, ctx.content_rect());
    let g = ctx.fonts_mut(|f| f.layout(msg.clone(), Tokens::medium(13.0), t.text, full.width().min(480.0 * u) - 52.0 * u));
    let size = g.size() + vec2(28.0, 18.0) * u;
    let r = Rect::from_min_size(pos2(full.center().x - size.x / 2.0, full.min.y + 56.0 * u), size);
    app.auto.add("toast", r, &msg);
    let mut gone = now - at > SHOW;
    egui::Area::new(Id::new("m-toast-area")).order(egui::Order::Tooltip).fixed_pos(r.min).constrain(false).show(ctx, |ui| {
        let (r, resp) = ui.allocate_exact_size(size, egui::Sense::click());
        ui.painter().rect_filled(r, 12.0 * u, t.pressed);
        ui.painter().rect_stroke(r, 12.0 * u, Stroke::new(1.0, t.text_faint), egui::StrokeKind::Inside);
        ui.painter().galley(r.min + vec2(14.0, 9.0) * u, g, t.text);
        gone |= resp.clicked();
    });
    if gone {
        app.ui.status.clear();
        app.toast = None;
    }
}

/// Called by the timeline when a layer is double-tapped: open its action sheet.
pub fn open_layer_menu(ctx: &egui::Context, layer: u64) {
    ctx.data_mut(|d| d.insert_temp(Id::new("m-layer-menu"), layer));
    ctx.request_repaint();
}

static DATA_DIR: std::sync::RwLock<Option<String>> = std::sync::RwLock::new(None);

/// Set where projects and exports live (the Android entry point passes the app's storage).
pub fn set_data_dir(dir: &str) {
    if let Ok(mut d) = DATA_DIR.write() {
        *d = Some(dir.to_string());
    }
}

/// Where projects and exports live: the directory given to [`set_data_dir`], else
/// `EFFECTCRAFT_DATA_DIR`, else `~/Mobicraft`.
pub fn data_dir() -> String {
    DATA_DIR
        .read()
        .ok()
        .and_then(|d| d.clone())
        .or_else(|| std::env::var("EFFECTCRAFT_DATA_DIR").ok().filter(|s| !s.is_empty()))
        .unwrap_or_else(|| format!("{}/Mobicraft", std::env::var("HOME").unwrap_or_else(|_| ".".into())))
}

#[derive(Clone, Copy, PartialEq)]
enum Section {
    Assets,
    Effects,
    Settings,
    Preview,
    Properties,
    Align,
    Audio,
    RenderQueue,
    EssentialGraphics,
    Paint,
    /// Fill & Stroke (the PC header's tool options), not a panel of the PC version.
    Style,
    Other(PanelKind),
}

impl Section {
    fn panel(self) -> PanelKind {
        match self {
            Section::Assets => PanelKind::Project,
            Section::Effects => PanelKind::EffectsPresets,
            Section::Settings => PanelKind::EffectControls,
            Section::Preview => PanelKind::Preview,
            Section::Properties => PanelKind::Properties,
            Section::Align => PanelKind::Align,
            Section::Audio => PanelKind::Audio,
            Section::RenderQueue => PanelKind::RenderQueue,
            Section::EssentialGraphics => PanelKind::EssentialGraphics,
            Section::Paint => PanelKind::Paint,
            Section::Style => PanelKind::Properties,
            Section::Other(p) => p,
        }
    }
}

const SECTIONS: [(Section, &str); 25] = [
    (Section::Assets, "Assets"),
    (Section::Effects, "Effects & Presets"),
    (Section::Settings, "Effect Settings"),
    (Section::Preview, "Preview"),
    (Section::Properties, "Properties"),
    (Section::Style, "Fill & Stroke"),
    (Section::Align, "Align"),
    (Section::Audio, "Audio"),
    (Section::RenderQueue, "Render Queue"),
    (Section::EssentialGraphics, "Essential Graphics"),
    (Section::Paint, "Paint & Brushes"),
    (Section::Other(PanelKind::Character), "Character"),
    (Section::Other(PanelKind::Paragraph), "Paragraph"),
    (Section::Other(PanelKind::History), "History"),
    (Section::Other(PanelKind::Markers), "Markers"),
    (Section::Other(PanelKind::Info), "Info"),
    (Section::Other(PanelKind::Flowchart), "Flowchart"),
    // More PC panels that used to be only in the Window menu (Paint, Brushes and Essential
    // Graphics are above; the Layer panel is where the Paint tools paint).
    (Section::Other(PanelKind::Layer), "Layer"),
    (Section::Other(PanelKind::Brushes), "Brushes"),
    (Section::Other(PanelKind::Wiggler), "Wiggler"),
    (Section::Other(PanelKind::Smoother), "Smoother"),
    (Section::Other(PanelKind::MotionSketch), "Motion Sketch"),
    (Section::Other(PanelKind::MaskInterpolation), "Mask Interpolation"),
    (Section::Other(PanelKind::Footage), "Footage"),
    (Section::Other(PanelKind::CreateNullsFromPaths), "Create Nulls"),
];

/// Pages that cover the editor.
#[derive(Clone, Copy, PartialEq, Default)]
pub(crate) enum Page {
    #[default]
    Editor,
    Import,
    Export,
    NewComp,
    CompSettings,
    ConfirmHome,
}

#[derive(Clone, Copy, Default)]
struct MState {
    /// The preview's options, above the play row.
    view_row: bool,
    /// Only the picture and the play row.
    full: bool,
    /// The open menu popup: which menu and where it hangs from.
    menu: Option<(usize, Rect)>,
    /// The tool open in place of the timeline.
    panel: Option<Panel>,
    /// A desktop panel open in place of the timeline.
    plus: Option<Section>,
    /// Preview's share of the free height (width in landscape); `None`: the layout chooses.
    split: Option<f32>,
    page: Page,
}

fn load(ctx: &egui::Context) -> MState {
    ctx.data(|d| d.get_temp::<MState>(Id::new("mobile-state"))).unwrap_or_default()
}

fn store(ctx: &egui::Context, s: MState) {
    ctx.data_mut(|d| d.insert_temp(Id::new("mobile-state"), s));
}

/// Open one of the pages that cover the editor.
///
/// Queued, not written to the shell state: `show` holds its own copy of that state while it draws
/// and stores it back at the end, which wiped a page opened from inside the frame (the + next to
/// the comp tabs did nothing). `show` takes the queued page before it draws the pages.
pub(crate) fn open_page(ctx: &egui::Context, page: Page) {
    ctx.data_mut(|d| d.insert_temp(Id::new("mobile-open-page"), page));
    ctx.request_repaint();
}

fn run(app: &mut EffectcraftApp, ctx: &egui::Context, id: &str) {
    if let Err(e) = menus::invoke(app, ctx, id, json!({})) {
        app.ui.status = e;
    }
}

/// Touch sizes for the desktop panels that are embedded as they are: taller rows, taller
/// fields, a wider grab radius. Idempotent, so it can run every frame (preference changes
/// rebuild the tokens and the style).
fn touch_style(app: &mut EffectcraftApp, ctx: &egui::Context, u: f32) {
    // Neutral greys, so footage colours read true, and one accent.
    if !app.tokens.kind.is_light() {
        let c = Color32::from_rgb;
        let t = &mut app.tokens;
        (t.app_bg, t.panel_bg, t.header_bg, t.tl_bg) = (c(0x15, 0x16, 0x17), c(0x1e, 0x20, 0x22), c(0x1e, 0x20, 0x22), c(0x1a, 0x1c, 0x1e));
        (t.hover, t.pressed, t.separator, t.pasteboard) = (c(0x2a, 0x2c, 0x2f), c(0x38, 0x3b, 0x3f), c(0x34, 0x37, 0x3b), c(0x10, 0x11, 0x12));
        (t.text, t.text_dim, t.text_faint) = (c(0xf2, 0xf0, 0xec), c(0xb1, 0xb3, 0xb6), c(0x7d, 0x80, 0x85));
        (t.icon, t.icon_active) = (c(0xc8, 0xca, 0xcd), c(0xf2, 0xf0, 0xec));
        (t.accent, t.accent_hover) = (c(0xff, 0x8d, 0x63), c(0xff, 0xa8, 0x85));
    }
    let row = (32.0 * u).round();
    if app.tokens.row_h < row {
        app.tokens.row_h = row;
    }
    let tab = (40.0 * u).round();
    if app.tokens.tab_h < tab {
        app.tokens.tab_h = tab;
    }
    let h = (36.0 * u).round();
    if ctx.global_style().spacing.interact_size.y < h {
        ctx.global_style_mut(|s| {
            s.spacing.interact_size.y = h;
            s.spacing.button_padding = vec2(12.0 * u, 6.0 * u);
            s.spacing.item_spacing = vec2(8.0 * u, 6.0 * u);
            s.spacing.icon_width = 22.0 * u;
            s.spacing.slider_width = 160.0 * u;
            s.interaction.interact_radius = 10.0 * u;
        });
    }
}

fn text_w(ui: &Ui, s: &str, u: f32) -> f32 {
    ui.painter().layout_no_wrap(s.to_string(), Tokens::medium(13.5), Color32::WHITE).size().x + 28.0 * u
}

/// A drawing tool and its variants: choosing one puts all of them in the bar at the bottom.
pub(crate) struct Group {
    pub name: &'static str,
    pub tools: &'static [(Tool, &'static str)],
    pub needs_3d: bool,
}

pub(crate) const GROUPS: [Group; 10] = [
    Group { name: "Selection", tools: &[(Tool::Selection, "Selection")], needs_3d: false },
    Group { name: "Hand", tools: &[(Tool::Hand, "Hand"), (Tool::Zoom, "Zoom")], needs_3d: false },
    Group { name: "Rotation", tools: &[(Tool::Rotate, "Rotation")], needs_3d: false },
    Group { name: "Anchor", tools: &[(Tool::PanBehind, "Pan Behind (Anchor Point)")], needs_3d: false },
    Group {
        name: "Shape",
        tools: &[
            (Tool::Rectangle, "Rectangle"),
            (Tool::RoundedRect, "Rounded Rectangle"),
            (Tool::Ellipse, "Ellipse"),
            (Tool::Polygon, "Polygon"),
            (Tool::Star, "Star"),
        ],
        needs_3d: false,
    },
    Group {
        name: "Pen",
        tools: &[
            (Tool::Pen, "Pen"),
            (Tool::PenAdd, "Add Vertex"),
            (Tool::PenDelete, "Delete Vertex"),
            (Tool::PenConvert, "Convert Vertex"),
            (Tool::MaskFeather, "Mask Feather"),
        ],
        needs_3d: false,
    },
    Group { name: "Text", tools: &[(Tool::Type, "Horizontal Type"), (Tool::TypeVertical, "Vertical Type")], needs_3d: false },
    Group { name: "Paint", tools: &[(Tool::Brush, "Brush"), (Tool::Clone, "Clone Stamp"), (Tool::Eraser, "Eraser")], needs_3d: false },
    Group {
        name: "Puppet",
        tools: &[
            (Tool::Puppet, "Puppet Pin"),
            (Tool::PuppetStarch, "Puppet Starch"),
            (Tool::PuppetBend, "Puppet Bend"),
            (Tool::PuppetAdvanced, "Puppet Advanced Pin"),
            (Tool::PuppetOverlap, "Puppet Overlap"),
        ],
        needs_3d: false,
    },
    Group { name: "Camera", tools: &[(Tool::Orbit, "Orbit Camera"), (Tool::PanCamera, "Pan Camera"), (Tool::Dolly, "Dolly Camera")], needs_3d: true },
];

/// The desktop panels a phone can open, by name.
pub(crate) fn section_names() -> Vec<&'static str> {
    SECTIONS.iter().map(|(_, n)| *n).collect()
}

// ---------------------------------------------------------------------------------------------
// The frame
// ---------------------------------------------------------------------------------------------

/// After the system gallery / file manager was opened: wait for what the user picked (copied into
/// the app's storage by the host), then import it, into the open composition when there is one.
fn poll_picked(app: &mut EffectcraftApp, ctx: &egui::Context) {
    let pending = Id::new("mobile-pick-pending");
    let away = Id::new("mobile-pick-away");
    if !ctx.data(|d| d.get_temp::<bool>(pending)).unwrap_or(false) {
        return;
    }
    // Back from the picker: a long video takes a moment to copy.
    let focused = ctx.input(|i| i.focused);
    let was_away = ctx.data(|d| d.get_temp::<bool>(away)).unwrap_or(false);
    ctx.data_mut(|d| d.insert_temp(away, !focused));
    if focused && was_away {
        app.ui.status = "Adding what you picked...".into();
    }
    ctx.request_repaint_after(std::time::Duration::from_millis(300));
    let Some(take) = app.hooks.take_picked.as_ref() else { return };
    let Some(paths) = take() else { return };
    ctx.data_mut(|d| d.insert_temp(pending, false));
    if paths.is_empty() {
        app.ui.status.clear(); // cancelled
        return;
    }
    let add = app.session.active_comp_id().is_some();
    app.ui.status = match add_media(app, &paths, add) {
        Ok((n, longer)) => {
            let what = if n == 1 { "Added".into() } else { format!("Added {n} files") };
            let to = if add { "to the composition" } else { "to the project" };
            longer.map_or_else(|| format!("{what} {to}"), |secs| format!("{what} {to}, now {secs:.0} seconds long"))
        }
        Err(e) => e,
    };
}

/// Import `paths`, with `add` as layers of the open composition. A clip that runs past the
/// composition's end makes it longer: a phone project starts at 15 seconds, and the rest of a
/// video would silently be missing. Returns the number of files and the new length, if any.
/// All of it is one undo step.
pub(crate) fn add_media(app: &mut EffectcraftApp, paths: &[String], add: bool) -> Result<(usize, Option<f64>), String> {
    let s = &mut app.session;
    let before = s.project.clone();
    let done = s.execute("mediaBrowser.import", json!({"paths": paths, "addToComp": add})).map_err(|e| e.to_string())?;
    let n = done.get("items").and_then(|i| i.as_array()).map_or(paths.len(), |i| i.len());
    let end = s.active_comp_id().filter(|_| add).and_then(|cid| {
        let (old, new) = (before.comp(cid)?, s.project.comp(cid)?);
        let end = new.layers.iter().filter(|l| old.layer(l.id).is_none()).map(|l| l.out_point).max()?;
        (end > new.duration).then_some(end.seconds())
    });
    if let Some(secs) = end {
        s.execute("comp.settings", json!({"duration": secs})).map_err(|e| e.to_string())?;
    }
    s.collapse_undo("Import", &before);
    Ok((n, end))
}

/// The part of `full` that the system bars, a display cutout and the keyboard leave free (Android;
/// the host reports their size in pixels through `Hooks::window_insets`, read twice a second).
fn safe_rect(app: &EffectcraftApp, ctx: &egui::Context, full: Rect) -> Rect {
    let id = Id::new("mobile-insets");
    let now = ctx.input(|i| i.time);
    let (at, mut v): (f64, [f32; 4]) = ctx.data(|d| d.get_temp(id)).unwrap_or((f64::NEG_INFINITY, [0.0; 4]));
    if now - at > 0.4 {
        if let Some(read) = app.hooks.window_insets.as_ref() {
            let ppp = ctx.pixels_per_point().max(0.1);
            v = match read() {
                Some(px) => px.map(|n| n / ppp),
                // Not known yet (before the window's first layout): leave room for a navigation bar
                // rather than put buttons under it.
                None => [0.0, 0.0, 0.0, 28.0],
            };
        }
        ctx.data_mut(|d| d.insert_temp(id, (now, v)));
    }
    let free = Rect::from_min_max(full.min + vec2(v[0], v[1]), full.max - vec2(v[2], v[3]));
    if free.width() < 100.0 || free.height() < 100.0 { full } else { free }
}

/// Where the parts of the editor go.
struct Parts {
    top: Rect,
    preview: Rect,
    view: Rect,
    play: Rect,
    handle: Rect,
    timeline: Rect,
    /// Where a tool opens: over the timeline, or beside everything on a tablet.
    tool: Rect,
    dock: Rect,
    upright_dock: bool,
    body: Rect,
}

fn layout(app: &EffectcraftApp, full: Rect, st: &MState, u: f32) -> Parts {
    let cut = |r: &mut Rect, h: f32| {
        let top = Rect::from_min_size(r.min, vec2(r.width(), h));
        r.min.y += h;
        top
    };
    let landscape = full.width() > full.height() * 1.15;
    let tablet = full.width() >= 760.0 * u && full.height() >= 560.0 * u;
    let busy = st.panel.is_some() || st.plus.is_some();
    let view_h = if st.view_row { 44.0 * u } else { 0.0 };
    let play_h = 48.0 * u;
    let gap = 12.0 * u;
    let none = Rect::from_min_size(full.min, vec2(0.0, 0.0));
    if st.full {
        let play = Rect::from_min_max(pos2(full.min.x, full.max.y - play_h), full.max);
        let preview = Rect::from_min_max(full.min, pos2(full.max.x, play.min.y));
        return Parts { top: none, preview, view: none, play, handle: none, timeline: none, tool: none, dock: none, upright_dock: false, body: full };
    }
    let mut body = full;
    let top = cut(&mut body, 48.0 * u);
    let tall = app.session.active_comp().is_none_or(|c| c.height > c.width);
    if landscape && !tablet {
        let dock = Rect::from_min_max(pos2(body.max.x - 68.0 * u, body.min.y), body.max);
        body.max.x = dock.min.x;
        // The play row needs about 290 points.
        let left_w = (body.width() * st.split.unwrap_or(0.46).clamp(0.3, 0.65)).max((300.0 * u).min(body.width() * 0.56));
        let work = Rect::from_min_max(pos2(body.min.x + left_w, body.min.y), body.max);
        let left = Rect::from_min_max(body.min, pos2(work.min.x - gap, body.max.y));
        let play = Rect::from_min_max(pos2(left.min.x, left.max.y - play_h), left.max);
        let view = Rect::from_min_max(pos2(left.min.x, play.min.y - view_h), pos2(left.max.x, play.min.y));
        let preview = Rect::from_min_max(left.min, pos2(left.max.x, view.min.y));
        let handle = Rect::from_min_max(pos2(left.max.x, body.min.y), pos2(work.min.x, body.max.y));
        return Parts { top, preview, view, play, handle, timeline: work, tool: work, dock, upright_dock: true, body };
    }
    let dock = Rect::from_min_max(pos2(body.min.x, body.max.y - 62.0 * u), body.max);
    body.max.y = dock.min.y;
    let mut tool = Rect::NOTHING;
    if tablet && busy {
        tool = Rect::from_min_max(pos2(body.max.x - (body.width() * 0.4).clamp(320.0 * u, 420.0 * u), body.min.y), body.max);
        body.max.x = tool.min.x;
    }
    let free = (body.height() - view_h - play_h - gap).max(0.0);
    let auto = if busy && !tablet && full.height() < 700.0 * u {
        0.34
    } else if tall {
        0.52
    } else {
        0.4
    };
    let preview = cut(&mut body, (free * st.split.unwrap_or(auto)).clamp(free * 0.2, free * 0.75));
    let view = cut(&mut body, view_h);
    let play = cut(&mut body, play_h);
    let handle = cut(&mut body, gap);
    if !(tablet && busy) {
        tool = body;
    }
    let whole = Rect::from_min_max(preview.min, body.max);
    Parts { top, preview, view, play, handle, timeline: body, tool, dock, upright_dock: false, body: whole }
}

/// Draw the whole phone UI inside `full` (replaces the menu bar, header and dock area).
pub fn show(app: &mut EffectcraftApp, ui: &mut Ui, full: Rect) {
    let ctx = ui.ctx().clone();
    // The app draws behind the system bars (status bar, navigation bar / gesture area, notch):
    // black strips stay there, and everything is laid out in what they leave free.
    ui.painter().rect_filled(full, 0.0, Color32::BLACK);
    let full = safe_rect(app, &ctx, full);
    poll_picked(app, &ctx);
    if let Some(poll) = app.hooks.poll_host.as_ref() {
        poll();
    }
    let u = dp(&ctx);
    touch_style(app, &ctx, u);
    let t = app.tokens;
    ui.painter().rect_filled(full, 0.0, t.app_bg);
    if app.ui.start_screen {
        crate::mobile_home::show(app, ui, &ctx, full, u);
        crate::mobile_props::sheets(app, &ctx, full, u);
        return;
    }
    let mut st = load(&ctx);
    // A tool for a layer closes when no layer is selected.
    if st.panel.is_some_and(Panel::needs_layer) && tools::selected(app).is_none() {
        st.panel = None;
    }
    typed_on_preview(app);
    crate::mobile_home::keep_saved(app, &ctx);
    let r = layout(app, full, &st, u);

    preview_area(app, ui, &ctx, r.preview, u);
    if st.view_row && !st.full {
        crate::mobile_viewbar::show(app, ui, r.view, full, u);
    }
    play_row(app, ui, &ctx, r.play, &mut st, u);
    let mut go = None;
    let split_tool = r.tool != r.timeline;
    if !st.full {
        top_bar(app, ui, &ctx, r.top, &mut st, u);
        splitter(ui, r.handle, &mut st, r.upright_dock, r.preview, r.body, u, &t);
        let open = st.panel.is_some() || st.plus.is_some();
        if !open || split_tool {
            crate::mobile_timeline::show(app, ui, r.timeline, u);
        }
        if let Some(p) = st.panel {
            go = tools::show(app, ui, r.tool, p, u);
        } else if let Some(sec) = st.plus {
            plus_panel(app, ui, r.tool, &mut st, sec, u);
        }
        if let Some(g) = tools::dock(app, ui, r.dock, r.upright_dock, st.panel, u) {
            go = Some(g);
        }
    }
    app.dock_rects = vec![(PanelKind::Composition, r.preview), (st.plus.map_or(PanelKind::Timeline, Section::panel), r.tool)];
    if let Some(g) = go {
        // The phone's own picker, where there is one.
        let g = match g {
            Go::Media if crate::mobile_import::pick(app, &ctx, "media") => Go::Close,
            Go::Sound if crate::mobile_import::pick(app, &ctx, "audio") => Go::Close,
            g => g,
        };
        follow(&mut st, g, r.dock);
    }

    // --- Menus, sheets and pages (all closed until asked for) ---
    menu_popup(app, &ctx, full, &mut st, u);
    if let Some(layer) = ctx.data(|d| d.get_temp::<u64>(Id::new("m-layer-menu"))) {
        ctx.data_mut(|d| d.remove::<u64>(Id::new("m-layer-menu")));
        crate::mobile_props::exec(app, "layer.select", json!({"layers": [layer]}));
        st.plus = None;
        st.panel = main_tool(app);
    }
    let sheet_room = if r.upright_dock { Rect::from_min_max(r.tool.min, full.max) } else { full };
    crate::mobile_props::sheets(app, &ctx, sheet_room, u);
    // (`Page::Editor` is the default, so a missing entry reads as "no page queued".)
    let queued = ctx.data_mut(|d| d.remove_temp::<Page>(Id::new("mobile-open-page"))).unwrap_or_default();
    if queued != Page::Editor {
        st.page = queued;
    }
    pages(app, &ctx, full, &mut st, u);
    back_button(app, &ctx, &mut st);
    store(&ctx, st);
}

/// The tool a double tap on a layer opens.
fn main_tool(app: &EffectcraftApp) -> Option<Panel> {
    use effectcraft_engine::project::LayerSource as S;
    let (l, _) = tools::selected(app)?;
    Some(match &l.source {
        S::Text => Panel::Text,
        S::Shape => Panel::Shape,
        S::Camera | S::Light { .. } => Panel::Camera,
        _ if !l.has_video() => Panel::Audio,
        _ => Panel::Transform,
    })
}

fn follow(st: &mut MState, go: Go, dock: Rect) {
    match go {
        Go::Open(p) => (st.panel, st.plus) = (Some(p), None),
        Go::Close => (st.panel, st.plus) = (None, None),
        Go::Media | Go::Sound => st.page = Page::Import,
        Go::NewComp => st.page = Page::NewComp,
        Go::CompSettings => {
            st.panel = None;
            st.plus = None;
            st.page = Page::CompSettings;
        }
        Go::Section(name) => {
            st.panel = None;
            st.plus = SECTIONS.iter().find(|(_, n)| *n == name).map(|(s, _)| *s);
        }
        Go::Menu(name) => st.menu = crate::mobile_menu::names().iter().position(|n| *n == name).map(|i| (i, dock)),
    }
}

/// Text typed with the Type tool: a phone has no keyboard until something asks for text, so the
/// layer just made (or double tapped) gets the text sheet.
fn typed_on_preview(app: &mut EffectcraftApp) {
    let Some(layer) = app.session.state.text_edit.as_ref().map(|e| e.layer.0) else { return };
    let empty = effectcraft_engine::commands::text_edit::layer_doc(&app.session, effectcraft_engine::project::LayerId(layer)).is_none_or(|d| d.text.is_empty());
    if empty {
        // An empty layer is deleted when its editing ends.
        crate::mobile_props::exec(app, "layer.setText", json!({"layer": layer, "text": "Text"}));
    }
    crate::mobile_props::exec(app, "text.endEdit", json!({}));
    app.ui.tool = Tool::Selection;
    tools::edit_text(app, layer);
}

/// The phone's Back button or gesture: one step out of whatever is open.
fn back_button(app: &mut EffectcraftApp, ctx: &egui::Context, st: &mut MState) {
    if !ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::BrowserBack)) {
        return;
    }
    if crate::mobile_props::sheet_open() {
        crate::mobile_props::close_sheet();
    } else if st.page != Page::Editor {
        st.page = Page::Editor;
    } else if st.menu.is_some() {
        st.menu = None;
    } else if st.full {
        st.full = false;
    } else if app.ui.tool != Tool::Selection {
        app.ui.tool = Tool::Selection;
    } else if st.panel.is_some() || st.plus.is_some() {
        (st.panel, st.plus) = (None, None);
    } else if !app.session.state.selected_layers.is_empty() {
        crate::mobile_props::exec(app, "edit.deselectAll", json!({}));
    } else {
        go_home(app, st);
    }
}

fn go_home(app: &mut EffectcraftApp, st: &mut MState) {
    app.stop();
    if app.session.is_dirty() && !crate::mobile_home::save_quietly(app) {
        st.page = Page::ConfirmHome;
    } else {
        app.ui.start_screen = true;
    }
}

fn pages(app: &mut EffectcraftApp, ctx: &egui::Context, full: Rect, st: &mut MState, u: f32) {
    match st.page {
        Page::Editor => {}
        Page::Import => {
            if crate::mobile_import::show(app, ctx, full, u) {
                st.page = Page::Editor;
            }
        }
        Page::Export => {
            if crate::mobile_export::show(app, ctx, full, u) {
                st.page = Page::Editor;
            }
        }
        Page::NewComp => {
            if crate::mobile_home::new_comp_form(app, ctx, full, u, false).is_some() {
                st.page = Page::Editor;
            }
        }
        Page::CompSettings => {
            if comp_page(app, ctx, full, u) {
                st.page = Page::Editor;
            }
        }
        Page::ConfirmHome => match crate::mobile_home::confirm_leave(app, ctx, full, u) {
            Some(true) => {
                st.page = Page::Editor;
                app.ui.start_screen = true;
            }
            Some(false) => {
                crate::mobile_home::goto(ctx, 0);
                st.page = Page::Editor;
            }
            None => {}
        },
    }
}

// ---------------------------------------------------------------------------------------------
// Toolbar
// ---------------------------------------------------------------------------------------------

fn top_bar(app: &mut EffectcraftApp, ui: &mut Ui, ctx: &egui::Context, rect: Rect, st: &mut MState, u: f32) {
    let t = app.tokens;
    ui.painter().rect_filled(rect, 0.0, t.header_bg);
    ui.painter().line_segment([rect.left_bottom(), rect.right_bottom()], Stroke::new(1.0, t.separator));
    let b = vec2(44.0 * u, rect.height());
    let home = Rect::from_min_size(rect.min, b);
    if kit::icon_tap(app, ui, home, Icon::Home, "Home", false, true, "mobile.home", u) {
        go_home(app, st);
    }
    let ew = 74.0 * u;
    let export = Rect::from_min_size(pos2(rect.max.x - ew - 8.0 * u, rect.center().y - 17.0 * u), vec2(ew, 34.0 * u));
    if kit::button(app, ui, export, "Export", Btn::Primary, true, "mobile.export", u) {
        st.page = Page::Export;
    }
    let cell = |k: f32| Rect::from_min_size(pos2(export.min.x - 4.0 * u - b.x * k, rect.min.y), b);
    if kit::icon_tap(app, ui, cell(1.0), Icon::Hamburger, "All tools", st.panel == Some(Panel::Tools), true, "mobile.more", u) {
        st.plus = None;
        st.panel = if st.panel == Some(Panel::Tools) { None } else { Some(Panel::Tools) };
    }
    let can_redo = !app.session.history.redo.is_empty();
    if kit::icon_tap(app, ui, cell(2.0), Icon::Redo, "Redo", false, can_redo, "mobile.redo", u) {
        run(app, ctx, "edit.redo");
    }
    let can_undo = !app.session.history.undo.is_empty();
    if kit::icon_tap(app, ui, cell(3.0), Icon::Undo, "Undo", false, can_undo, "mobile.undo", u) {
        run(app, ctx, "edit.undo");
    }
    // The open composition; a tap lists them all.
    let name_r = Rect::from_min_max(pos2(home.max.x, rect.min.y), pos2(cell(3.0).min.x, rect.max.y));
    let active = app.session.active_comp_id();
    let name = active.and_then(|id| app.session.project.item(id)).map_or_else(|| "No composition".to_string(), |i| i.name.clone());
    let resp = kit::tap(app, ui, name_r, "mobile.comps", &name);
    let g = widgets::text_fit(
        ui.painter(),
        pos2(name_r.min.x + 4.0 * u, rect.center().y),
        Align2::LEFT_CENTER,
        &name,
        Tokens::semibold(14.0),
        name_r.width() - 24.0 * u,
        t.text,
    );
    crate::icons::paint(
        ui.painter(),
        Rect::from_center_size(pos2(g.max.x + 10.0 * u, rect.center().y), vec2(11.0 * u, 11.0 * u)),
        Icon::ChevronDown,
        t.text_dim,
    );
    if resp.clicked() {
        let all: Vec<(String, serde_json::Value)> =
            app.session.project.items.iter().filter(|(id, _)| app.session.project.comp(**id).is_some()).map(|(id, i)| (i.name.clone(), json!(id.0))).collect();
        crate::mobile_props::ask_list("Compositions", all, &json!(active.map(|a| a.0)), crate::mobile_props::Cmd::new("comp.open", json!({}), "comp"));
    }
}

fn clock(app: &EffectcraftApp) -> String {
    let Some(c) = app.session.active_comp() else { return String::new() };
    let one = |t: effectcraft_engine::time::Tick| {
        let fps = c.frame_rate.as_f64().max(1.0);
        let f = (t.seconds() * fps).round().max(0.0);
        let s = (f / fps + 1e-6).floor();
        format!("{}:{:02}.{:02}", (s / 60.0).floor(), s % 60.0, (f - s * fps).round().max(0.0))
    };
    one(app.session.time())
}

/// Time, one frame back, play, one frame on, preview options, full screen.
fn play_row(app: &mut EffectcraftApp, ui: &mut Ui, ctx: &egui::Context, rect: Rect, st: &mut MState, u: f32) {
    let t = app.tokens;
    ui.painter().rect_filled(rect, 0.0, t.header_bg);
    ui.painter().line_segment([rect.left_top(), rect.right_top()], Stroke::new(1.0, t.separator));
    if app.session.active_comp().is_none() {
        return;
    }
    let b = vec2(if rect.width() < 330.0 * u { 40.0 } else { 44.0 } * u, rect.height());
    // Play is in the middle, or further left when the buttons on the right need the room.
    let cx = rect.center().x.min(rect.max.x - b.x * if st.full { 2.5 } else { 3.5 } - 4.0 * u);
    let cell = |x: f32| Rect::from_min_size(pos2(x, rect.min.y), b);
    // Time: drag to step frames, tap to type.
    let tr = Rect::from_min_max(pos2(rect.min.x + 6.0 * u, rect.min.y + 6.0 * u), pos2(cx - b.x * 1.5, rect.max.y - 6.0 * u));
    app.auto.add("mobile.time", tr, "Time");
    let resp = ui.interact(tr, Id::new(("m", "mobile.time")), egui::Sense::click_and_drag());
    ui.painter().rect_filled(tr, 8.0 * u, if resp.is_pointer_button_down_on() { t.pressed } else { t.hover });
    widgets::text_fit(ui.painter(), tr.center(), Align2::CENTER_CENTER, &clock(app), Tokens::mono(14.0), tr.width() - 10.0 * u, t.text);
    let far = Id::new("m-time-drag");
    if resp.drag_started() {
        ctx.data_mut(|d| d.insert_temp(far, 0.0f32));
    }
    if resp.dragged() {
        let was = ctx.data(|d| d.get_temp::<f32>(far)).unwrap_or(0.0);
        let now = was + resp.drag_delta().x / (7.0 * u);
        let step = now.trunc();
        ctx.data_mut(|d| d.insert_temp(far, now - step));
        if step != 0.0 {
            app.stop();
            step_frames(app, step as i64);
        }
    }
    if resp.clicked() {
        crate::mobile_props::ask_value("Go to time, in seconds", app.session.time().seconds(), crate::mobile_props::Cmd::new("time.set", json!({}), "time"));
    }
    if kit::icon_tap(app, ui, cell(cx - b.x * 1.5), Icon::StepBack, "One frame back", false, true, "mobile.frame.prev", u) {
        app.stop();
        step_frames(app, -1);
    }
    let play = cell(cx - b.x * 0.5);
    let resp = kit::tap(app, ui, play, "mobile.play", "Play or pause");
    ui.painter().circle_filled(play.center(), 19.0 * u, if resp.is_pointer_button_down_on() { t.accent_hover } else { t.accent });
    crate::icons::paint(
        ui.painter(),
        Rect::from_center_size(play.center(), vec2(20.0 * u, 20.0 * u)),
        if app.playback.playing { Icon::Pause } else { Icon::Play },
        kit::ON_ACCENT,
    );
    if resp.clicked() {
        let now = ctx.input(|i| i.time);
        app.toggle_play(now);
    }
    if kit::icon_tap(app, ui, cell(cx + b.x * 0.5), Icon::StepFwd, "One frame on", false, true, "mobile.frame.next", u) {
        app.stop();
        step_frames(app, 1);
    }
    if kit::icon_tap(app, ui, cell(rect.max.x - b.x - 2.0 * u), Icon::Fullscreen, "Full screen", st.full, true, "mobile.full", u) {
        st.full = !st.full;
    }
    if !st.full && kit::icon_tap(app, ui, cell(rect.max.x - b.x * 2.0 - 2.0 * u), Icon::Eye, "Preview options", st.view_row, true, "mobile.view", u) {
        st.view_row = !st.view_row;
    }
}

fn step_frames(app: &mut EffectcraftApp, n: i64) {
    let Some(c) = app.session.active_comp() else { return };
    let last = c.duration - c.frame_duration();
    let to = c.frame_rate.snap_nearest(effectcraft_engine::time::Tick(app.session.time().0.saturating_add(c.frame_duration().0.saturating_mul(n))));
    let to = to.clamp(effectcraft_engine::time::Tick::ZERO, last.max(effectcraft_engine::time::Tick::ZERO));
    app.session.set_time(to);
}

/// The composition's size, speed and length.
fn comp_page(app: &mut EffectcraftApp, ctx: &egui::Context, full: Rect, u: f32) -> bool {
    use crate::mobile_props::{Cmd, ask_color, ask_text, ask_value, exec};
    let t = app.tokens;
    let Some((w, h, fps, secs, bg)) = app.session.active_comp().map(|c| (c.width, c.height, c.frame_rate.as_f64(), c.duration.seconds(), c.background)) else {
        return true;
    };
    let name = app.session.active_comp_id().and_then(|id| app.session.project.item(id)).map(|i| i.name.clone()).unwrap_or_default();
    let mut close = false;
    let out = kit::sheet(t, ctx, "m-comp", full, (480.0 * u).min(full.height() * 0.92), u, |ui, inner| {
        ui.painter().text(pos2(inner.min.x + 6.0 * u, inner.min.y + 20.0 * u), Align2::LEFT_CENTER, "Composition", Tokens::semibold(16.0), t.text);
        let x = Rect::from_min_size(pos2(inner.max.x - 44.0 * u, inner.min.y), vec2(44.0 * u, 40.0 * u));
        close = kit::icon_tap(app, ui, x, Icon::Close, "Close", false, true, "mobile.comp.close", u);
        let r = Rect::from_min_max(pos2(inner.min.x, inner.min.y + 44.0 * u), inner.max);
        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(r).id_salt("m-comp-body"));
        c.set_clip_rect(r);
        egui::ScrollArea::vertical().id_salt("m-comp-scroll").auto_shrink([false, false]).show(&mut c, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let set = |f: &str| Cmd::new("comp.settings", json!({}), f);
            let row = 46.0 * u;
            if kit::list_row(app, ui, r.width(), row, None, "Name", Some(&name), None, true, "mobile.comp.name", u) {
                ask_text(app, "Composition name", &name, set("name"));
                close = true;
            }
            kit::heading(app, ui, r.width(), "Shape", u);
            let shapes = [("9:16", 1080, 1920), ("16:9", 1920, 1080), ("1:1", 1080, 1080), ("4:5", 1080, 1350), ("4:3", 1440, 1080)];
            for (i, (label, sw, sh)) in shapes.iter().enumerate() {
                if kit::list_row(
                    app,
                    ui,
                    r.width(),
                    40.0 * u,
                    None,
                    label,
                    Some(&format!("{sw} × {sh}")),
                    Some(w == *sw && h == *sh),
                    true,
                    &format!("mobile.comp.shape.{i}"),
                    u,
                ) {
                    exec(app, "comp.settings", json!({"width": sw, "height": sh}));
                }
            }
            kit::heading(app, ui, r.width(), "Exact", u);
            for (id, label, v) in [
                ("width", "Width", f64::from(w)),
                ("height", "Height", f64::from(h)),
                ("frameRate", "Frames per second", fps),
                ("duration", "Length in seconds", secs),
            ] {
                if kit::list_row(app, ui, r.width(), row, None, label, Some(&crate::mobile_props::fmt(v)), None, true, &format!("mobile.comp.{id}"), u) {
                    ask_value(label, v, set(id));
                    close = true;
                }
            }
            if kit::list_row(app, ui, r.width(), row, None, "Background", Some(&crate::widgets::srgb_hex(bg)), None, true, "mobile.comp.background", u) {
                ask_color("Background", bg, set("background"));
                close = true;
            }
        });
    });
    close || out
}

fn menu_popup(app: &mut EffectcraftApp, ctx: &egui::Context, full: Rect, st: &mut MState, u: f32) {
    let Some((i, anchor)) = st.menu else { return };
    let names = crate::mobile_menu::names();
    let Some(name) = names.get(i).cloned() else {
        st.menu = None;
        return;
    };
    let nodes = crate::mobile_menu::children_of(&name);
    let mut chosen: Option<(String, serde_json::Value)> = None;
    let w = (full.width() - 16.0 * u).min(360.0 * u);
    let h = (full.height() * 0.7).min(620.0 * u);
    let dismissed = kit::popup(app.tokens, ctx, "m-menu-pop", anchor, full, vec2(w, h), u, |ui, inner| {
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).id_salt(("m-menu-body", i)));
        child.set_clip_rect(inner);
        egui::ScrollArea::vertical().id_salt(("m-menu-scroll", i)).auto_shrink([false, false]).show(&mut child, |ui| {
            crate::mobile_menu::menu_tree(app, ui, inner.width(), u, &nodes, &name, 0, &mut chosen);
        });
    });
    if let Some((id, params)) = chosen {
        if !intercept(app, ctx, st, &id, &params) {
            crate::mobile_menu::run(app, ctx, Some((id, params)));
        }
        st.menu = None;
    } else if dismissed {
        st.menu = None;
    }
}

/// Run a menu command the way the phone's menus do (the desktop-only ones go to the touch pages),
/// for the audit tests. Returns the engine's error, if the command failed.
pub fn run_menu_command(app: &mut EffectcraftApp, ctx: &egui::Context, id: &str, params: serde_json::Value) -> Result<(), String> {
    let mut st = load(ctx);
    let handled = intercept(app, ctx, &mut st, id, &params);
    store(ctx, st);
    if handled {
        return Ok(());
    }
    effectcraft_menus_invoke(app, ctx, id, params)
}

fn effectcraft_menus_invoke(app: &mut EffectcraftApp, ctx: &egui::Context, id: &str, params: serde_json::Value) -> Result<(), String> {
    menus::invoke(app, ctx, id, if params.is_null() { json!({}) } else { params }).map(|_| ())
}

/// Phone handling of the menu commands that would open desktop-only UI (a native file dialog,
/// a docked panel): they go to the touch pages instead. Returns true when handled here.
fn intercept(app: &mut EffectcraftApp, ctx: &egui::Context, st: &mut MState, id: &str, params: &serde_json::Value) -> bool {
    let leave = |app: &mut EffectcraftApp, st: &mut MState, target: u8| {
        crate::mobile_home::goto(ctx, target);
        go_home(app, st);
    };
    match id {
        "file.newProject" => leave(app, st, 1),
        "file.open" | "file.openProject" => leave(app, st, 2),
        "file.import" | "file.importMultiple" => {
            if !crate::mobile_import::pick(app, ctx, "anymany") {
                st.page = Page::Import;
            }
        }
        "renderQueue.add" => st.page = Page::Export,
        "file.save" | "file.saveAs" | "file.saveCopy" | "file.incrementAndSave" => match crate::mobile_home::save_project(app, id != "file.save") {
            Ok(p) => app.ui.status = format!("Saved to {p}"),
            Err(e) => app.ui.status = format!("Not saved: {e}"),
        },
        "window.panel" => {
            let kind = params.get("panel").and_then(|v| v.as_str()).and_then(PanelKind::from_name);
            match kind {
                Some(PanelKind::Timeline) => (st.plus, st.panel) = (None, None),
                Some(PanelKind::Composition) => {}
                Some(k) => (st.panel, st.plus) = (None, Some(SECTIONS.iter().map(|(s, _)| *s).find(|s| s.panel() == k).unwrap_or(Section::Other(k)))),
                None => return false,
            }
        }
        _ => return false,
    }
    true
}

// ---------------------------------------------------------------------------------------------
// Preview, composition navigation
// ---------------------------------------------------------------------------------------------

fn preview_area(app: &mut EffectcraftApp, ui: &mut Ui, ctx: &egui::Context, rect: Rect, u: f32) {
    let t = app.tokens;
    ui.painter().rect_filled(rect, 0.0, t.pasteboard);
    if app.session.active_comp().is_none() {
        let c = rect.center();
        ui.painter().text(pos2(c.x, c.y - 30.0 * u), Align2::CENTER_CENTER, "No composition open", Tokens::semibold(15.0), t.text);
        let b = Rect::from_center_size(pos2(c.x, c.y + 18.0 * u), vec2(200.0 * u, 44.0 * u));
        if kit::button(app, ui, b, "New composition", Btn::Primary, true, "mobile.preview.newComp", u) {
            open_page(ctx, Page::NewComp);
        }
        return;
    }
    // A tap in the preview makes it the focused panel (shortcuts, the active viewer).
    if ctx.input(|i| i.pointer.primary_pressed()) && ctx.input(|i| i.pointer.press_origin()).is_some_and(|p| rect.contains(p)) {
        app.ui.focused = PanelKind::Composition;
    }
    // Two fingers: pinch zooms (the viewer reads the zoom delta), the pair's movement pans.
    if let Some(mt) = ctx.multi_touch()
        && rect.contains(mt.start_pos)
    {
        app.ui.viewer.pan[0] += mt.translation_delta.x;
        app.ui.viewer.pan[1] += mt.translation_delta.y;
    }
    embed(app, ui, PanelKind::Composition, rect);
}

#[allow(clippy::too_many_arguments)]
fn splitter(ui: &mut Ui, handle: Rect, st: &mut MState, landscape: bool, preview: Rect, body: Rect, u: f32, t: &Tokens) {
    let resp = ui.interact(handle.expand2(if landscape { vec2(3.0 * u, 0.0) } else { vec2(0.0, 3.0 * u) }), Id::new("m-split"), egui::Sense::click_and_drag());
    ui.painter().rect_filled(handle, 0.0, t.app_bg);
    let grip = if landscape { vec2(4.0 * u, 34.0 * u) } else { vec2(34.0 * u, 4.0 * u) };
    ui.painter().rect_filled(Rect::from_center_size(handle.center(), grip), 2.0 * u, if resp.dragged() { t.accent } else { t.text_faint });
    if resp.double_clicked() {
        st.split = None;
    }
    if resp.dragged() {
        let d = resp.drag_delta();
        let share =
            if landscape { (preview.width() + 12.0 * u + d.x) / body.width().max(1.0) } else { (preview.height() + d.y) / (body.height() - 60.0 * u).max(1.0) };
        st.split = Some(share.clamp(0.2, 0.75));
    }
}

/// Run an existing desktop panel inside `rect`.
fn embed(app: &mut EffectcraftApp, ui: &mut Ui, kind: PanelKind, rect: Rect) {
    app.auto.add(&format!("panel.{}", kind.id()), rect, kind.title());
    let mut child = ui.new_child(
        egui::UiBuilder::new().max_rect(rect).id_salt(("m-panel", kind.id())).ui_stack_info(egui::UiStackInfo::default().with_tag(crate::widgets::PANEL_TAG)),
    );
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    panels::show(app, &mut child, kind, rect);
}

// ---------------------------------------------------------------------------------------------
// The desktop panels
// ---------------------------------------------------------------------------------------------

fn plus_panel(app: &mut EffectcraftApp, ui: &mut Ui, rect: Rect, st: &mut MState, sec: Section, u: f32) {
    let t = app.tokens;
    ui.painter().rect_filled(rect, 0.0, t.panel_bg);
    let head = Rect::from_min_size(rect.min, vec2(rect.width(), 46.0 * u));
    ui.painter().rect_filled(head, 0.0, t.header_bg);
    ui.painter().line_segment([head.left_bottom(), head.right_bottom()], Stroke::new(1.0, t.app_bg));
    // Back to the timeline, then the scrolling sections.
    let back = Rect::from_min_size(head.min, vec2(48.0 * u, head.height()));
    if kit::icon_tap(app, ui, back, Icon::Close, "Back to timeline", false, true, "mobile.plus.close", u) {
        st.plus = None;
        return;
    }
    let strip = Rect::from_min_max(pos2(back.max.x, head.min.y), head.max);
    // A panel opened from the Window menu that is not one of the usual sections gets its own tab.
    let mut secs: Vec<(Section, String)> = SECTIONS.iter().map(|(s, l)| (*s, l.to_string())).collect();
    if !secs.iter().any(|(s, _)| *s == sec) {
        secs.insert(0, (sec, sec.panel().title().to_string()));
    }
    let items: Vec<Item> = secs.iter().map(|(s, label)| Item::text(&format!("mobile.plus.{label}"), label, text_w(ui, label, u)).on(*s == sec)).collect();
    let out = kit::strip(app, ui, strip, "plus", &items, u);
    if let Some(i) = out.clicked {
        st.plus = Some(secs[i].0);
    }
    let body = Rect::from_min_max(pos2(rect.min.x, head.max.y), rect.max);
    app.ui.focused = sec.panel();
    if sec == Section::Style {
        crate::mobile_style::show(app, ui, body, u);
        return;
    }
    embed(app, ui, sec.panel(), body);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A silent mono WAV of `secs` seconds.
    fn wav(path: &std::path::Path, secs: u32) {
        let (rate, len) = (8_000u32, 8_000 * 2 * secs);
        let mut b = Vec::new();
        b.extend(b"RIFF");
        b.extend((36 + len).to_le_bytes());
        b.extend(b"WAVEfmt ");
        b.extend(16u32.to_le_bytes());
        b.extend([1, 0, 1, 0]);
        b.extend(rate.to_le_bytes());
        b.extend((rate * 2).to_le_bytes());
        b.extend([2, 0, 16, 0]);
        b.extend(b"data");
        b.extend(len.to_le_bytes());
        b.resize(b.len() + len as usize, 0);
        std::fs::write(path, b).unwrap();
    }

    /// A 54 second video in a new 15 second project was cut at 15 seconds.
    #[test]
    fn a_long_clip_makes_the_project_longer() {
        let dir = std::env::temp_dir().join(format!("mobicraft-long-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (long, short) = (dir.join("long.wav"), dir.join("short.wav"));
        wav(&long, 54);
        wav(&short, 3);
        let mut app = EffectcraftApp::new(effectcraft_host::session());
        app.session.execute("comp.new", json!({"name": "Main", "width": 180, "height": 320, "duration": 15, "frameRate": 30})).unwrap();
        let length = |app: &EffectcraftApp| {
            let c = app.session.active_comp().unwrap();
            (c.duration.seconds().round(), c.work_area.1.seconds().round(), c.layers.len())
        };
        let undo = app.session.history.undo.len();

        assert_eq!(add_media(&mut app, &[short.to_string_lossy().into()], true).unwrap(), (1, None));
        assert_eq!(length(&app), (15.0, 15.0, 1));

        let (n, secs) = add_media(&mut app, &[long.to_string_lossy().into()], true).unwrap();
        assert_eq!((n, secs.map(f64::round)), (1, Some(54.0)));
        assert_eq!(length(&app), (54.0, 54.0, 2));
        assert_eq!(app.session.history.undo.len(), undo + 2, "each import is one undo step");
        app.session.undo();
        assert_eq!(length(&app), (15.0, 15.0, 1));

        // Only into the project: the composition stays as it is.
        assert_eq!(add_media(&mut app, &[long.to_string_lossy().into()], false).unwrap(), (1, None));
        assert_eq!(length(&app), (15.0, 15.0, 1));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

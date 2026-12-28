//! How the preview looks (the eye beside the play button): quality, zoom, guides, channels, 3D
//! views, and saving the frame on screen as a picture. The same state and `view.*` commands as
//! the desktop viewer's bottom bar, with a name on everything. None of it changes the export.

use effectcraft_engine::commands::viewer_cmds::FastPreviews;
use effectcraft_engine::render::three_d::View3D;
use effectcraft_engine::viewer::Channel;
use egui::Ui;
use serde_json::json;

use crate::mobile_icons::Icon;
use crate::mobile_kit::{self as kit, Btn};
use crate::mobile_panels::{field_row, grid, stepper, switch_row, wide_button};
use crate::mobile_props::{self as props, Cmd, exec};
use crate::panels::{viewer, viewer_tools as vt};
use crate::state::Resolution;
use crate::{EffectcraftApp, menus};

const QUALITY: [(&str, &str, Resolution); 5] = [
    ("Auto", "view.res.auto", Resolution::Auto),
    ("Full", "view.res.full", Resolution::Full),
    ("Half", "view.res.half", Resolution::Half),
    ("Third", "view.res.third", Resolution::Third),
    ("Quarter", "view.res.quarter", Resolution::Quarter),
];

/// Zoom steps in percent; the first is the whole picture.
const ZOOMS: [(&str, f32); 5] = [("Fit", 0.0), ("50%", 50.0), ("100%", 100.0), ("200%", 200.0), ("400%", 400.0)];

pub fn body(app: &mut EffectcraftApp, ui: &mut Ui, w: f32, u: f32) {
    let ctx = ui.ctx().clone();
    ui.add_space(6.0 * u);
    if wide_button(app, ui, w, "view.save", "Save this frame as a picture", Btn::Secondary, u) {
        save_frame(app);
    }

    kit::heading(app, ui, w, "Quality while editing", u);
    let res = app.viewer_res();
    let cells: Vec<_> = QUALITY.iter().map(|q| (q.0, None, q.2 == res)).collect();
    if let Some((_, id, _)) = grid(app, ui, w, "view.res", 62.0, &cells, u).and_then(|i| QUALITY.get(i))
        && let Err(e) = menus::invoke(app, &ctx, id, json!({}))
    {
        app.ui.status = e;
    }

    kit::heading(app, ui, w, "Zoom", u);
    let ppp = ctx.pixels_per_point();
    let zoom = app.ui.viewer.zoom.map_or(0.0, |z| z * ppp * 100.0);
    let cells: Vec<_> = ZOOMS.iter().map(|z| (z.0, None, (z.1 - zoom).abs() < 0.5)).collect();
    if let Some((_, percent)) = grid(app, ui, w, "view.zoom", 62.0, &cells, u).and_then(|i| ZOOMS.get(i)) {
        app.ui.viewer.pan = [0.0, 0.0];
        app.ui.viewer.zoom = (*percent > 0.0).then_some(percent / 100.0 / ppp);
    }

    kit::heading(app, ui, w, "Show on the picture", u);
    let v = &app.ui.viewer;
    let rows = [
        ("safe", "Safe area for titles", v.safe_margins),
        ("thirds", "Rule of thirds", v.proportional_grid),
        ("grid", "Fine grid", v.grid),
        ("guides", "Guides", v.guides),
        ("rulers", "Rulers", v.rulers),
        ("transparency", "Transparent parts as squares", v.transparency_grid),
        ("masks", "Mask outlines", v.show_masks),
        ("handles", "Layer outlines and handles", v.show_layer_controls),
    ];
    for (id, name, on) in rows {
        if switch_row(app, ui, w, &format!("view.{id}"), name, on, u) {
            let v = &mut app.ui.viewer;
            match id {
                "safe" => v.safe_margins = !on,
                "thirds" => v.proportional_grid = !on,
                "grid" => v.grid = !on,
                "guides" => v.guides = !on,
                "rulers" => v.rulers = !on,
                "transparency" => v.transparency_grid = !on,
                "masks" => v.show_masks = !on,
                _ => v.show_layer_controls = !on,
            }
        }
    }

    kit::heading(app, ui, w, "Compare", u);
    let showing = vt::showing_snapshot(app, &ctx);
    let has = app.session.snapshot.is_some();
    let mut cells = vec![("Remember this picture", None, false)];
    if has {
        cells.push((if showing { "Back to now" } else { "Show the remembered" }, None, showing));
    }
    match grid(app, ui, w, "view.compare", 150.0, &cells, u) {
        Some(0) => {
            let scale = app.viewer_scale(app.ui.viewer.zoom.unwrap_or(viewer::last_fit(&ctx)), ppp).clamp(0.05, 1.0);
            if exec(app, "view.takeSnapshot", json!({"scale": scale})) {
                app.ui.status = "Remembered. Change something, then compare".into();
            }
        }
        Some(_) => {
            exec(app, "view.showSnapshot", json!({"value": !app.session.state.viewer.show_snapshot}));
        }
        None => {}
    }

    let has_3d = app.session.active_comp().is_some_and(|c| c.has_3d());
    if let Some(cid) = app.session.active_comp_id().filter(|_| has_3d) {
        kit::heading(app, ui, w, "3D", u);
        let now = app.session.state.views3d.get(&cid).map(|v| v.current).unwrap_or_default();
        if field_row(app, ui, w, "view.3d", "Seen from", now.label(), u) {
            let all = View3D::ALL.iter().map(|v| (v.label().to_string(), json!(v.id()))).collect();
            props::ask_list("Seen from", all, &json!(now.id()), Cmd::new("view.set3DView", json!({}), "view"));
        }
        let n = app.session.state.view_layout.max(1);
        let cells: Vec<_> = [1, 2, 4].iter().map(|k| (if *k == 1 { "1 view".to_string() } else { format!("{k} views") }, None, n == *k)).collect();
        if let Some(views) = grid(app, ui, w, "view.layout", 90.0, &cells, u).and_then(|k| [1, 2, 4].get(k).copied()) {
            exec(app, "view.layout", json!({"views": views}));
        }
        let axes = app.session.prefs.three_d.show_reference_axes;
        if switch_row(app, ui, w, "view.axes", "Axes in the corner", axes, u) {
            app.session.prefs.three_d.show_reference_axes = !axes;
        }
        if switch_row(app, ui, w, "view.extended", "Layers outside the frame", app.session.prefs.three_d.extended_viewer, u) {
            exec(app, "view.extendedViewer", json!({}));
        }
    }

    kit::heading(app, ui, w, "Checking colours and speed", u);
    let vo = app.session.state.viewer.clone();
    if field_row(app, ui, w, "view.channel", "Channel", vo.channel.label(), u) {
        let all = Channel::ALL.iter().map(|c| (c.label().to_string(), json!(c.id()))).collect();
        props::ask_list("Channel", all, &json!(vo.channel.id()), Cmd::new("view.channel", json!({}), "channel"));
    }
    stepper(
        app,
        ui,
        w,
        "view.exposure",
        "Brighter, only here",
        (f64::from(vo.exposure) * 10.0).round() / 10.0,
        0.5,
        -40.0,
        Cmd::new("view.exposure", json!({}), "stops"),
        u,
    );
    if field_row(app, ui, w, "view.fast", "Lighter preview", vo.fast_previews.label(), u) {
        let all = FastPreviews::ALL.iter().map(|m| (m.label().to_string(), json!(m.id()))).collect();
        props::ask_list("Lighter preview", all, &json!(vo.fast_previews.id()), Cmd::new("view.fastPreviewMode", json!({}), "mode"));
    }
    let region = app.session.state.region_of_interest.is_some() || app.ui.viewer.roi_draw;
    if switch_row(app, ui, w, "view.roi", "Only render a part of the picture", region, u) {
        if region {
            exec(app, "view.setRegionOfInterest", json!({"rect": null}));
            app.ui.viewer.roi_draw = false;
        } else {
            app.ui.viewer.roi_draw = true;
            app.ui.status = "Drag on the preview to mark the part".into();
        }
    }
}

/// The frame at the playhead as a PNG in the exports folder and the phone's gallery. The parts
/// without a layer are transparent in it only while they are shown so.
pub fn save_frame(app: &mut EffectcraftApp) {
    app.stop();
    let Some(cid) = app.session.active_comp_id() else { return };
    let name = app.session.project.item(cid).map(|i| i.name.clone()).unwrap_or_else(|| "Frame".into());
    let dir = std::path::PathBuf::from(crate::mobile::data_dir()).join("Exports");
    if let Err(e) = std::fs::create_dir_all(&dir) {
        app.ui.status = format!("Cannot save the picture: {e}");
        return;
    }
    let at = format!("{} {:.2}s", crate::mobile_projects::file_name(&name), app.session.time().seconds());
    let path = (1..1000)
        .map(|n| dir.join(if n == 1 { format!("{at}.png") } else { format!("{at} ({n}).png") }))
        .find(|p| !p.exists())
        .unwrap_or_else(|| dir.join(format!("{at}.png")));
    let path = path.to_string_lossy().into_owned();
    if exec(app, "comp.saveFrameAs", json!({"path": path, "transparent": app.ui.viewer.transparency_grid})) {
        match app.hooks.phone.save_to_gallery.as_ref() {
            Some(save) => {
                save(&path);
                app.ui.status = "Picture saved in your gallery".into();
            }
            None => app.ui.status = format!("Picture saved to {path}"),
        }
    }
}

/// The symbol of saving a frame, for the lists that offer it.
pub const SAVE_ICON: Icon = Icon::Image;

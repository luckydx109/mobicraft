//! Menus for fingers: the application menus (File … Help) as lists with expandable submenus. They
//! are built from the same definitions as the desktop menu bar (`effectcraft_engine::menus`), so
//! every entry keeps its label, enabled state and check mark, and runs the same command.

use effectcraft_engine::menus::MenuNode;
use egui::{Id, Rect, Sense, Ui, pos2, vec2};
use serde_json::{Value, json};

use crate::mobile_icons::Icon;
use crate::mobile_kit as kit;
use crate::{EffectcraftApp, menus};

type Chosen = Option<(String, Value)>;

/// Entries the phone app does not offer: the motion-tracking features that were left out on
/// purpose, and what only makes sense on a computer (a file manager, scripts, plug-in files,
/// keyboard shortcuts, docked panels and their settings).
pub fn hidden(e: &effectcraft_engine::menus::MenuEntry) -> bool {
    const IDS: [&str; 16] = [
        "file.installScript",
        "file.installScriptUIPanel",
        "file.runScript",
        "file.revealInFinder",
        "file.watchFolder",
        "file.importVanishingPoint",
        "file.openDemoProject",
        "edit.editOriginal",
        // This app has its own About on Home.
        "app.about",
        "app.quit",
        "app.settings",
        "app.templates",
        "app.keyboardShortcuts",
        "app.commandPalette",
        "prefs.open",
        "view.fullScreen",
    ];
    /// The PC program's own pages and links, and its plug-in files.
    const FAMILIES: [&str; 4] = ["track.", "help.", "effect.plugins.", "effect.helpers."];
    const EFFECTS: [&str; 4] = ["Warp Stabilizer", "3D Camera Tracker", "Face Track Points", "Roto Brush & Refine Edge"];
    const PANELS: [&str; 5] = ["Tracker", "Script Console", "Content-Aware Fill", "Tools", "Media Browser"];
    let id = e.command.as_str();
    FAMILIES.iter().any(|f| id.starts_with(f))
        || (id.starts_with("window.") && id.to_ascii_lowercase().contains("workspace"))
        || IDS.contains(&id)
        || (id == "effect.apply" && EFFECTS.contains(&e.label.as_str()))
        || (id == "window.panel" && PANELS.contains(&e.label.as_str()))
}

/// `nodes` without what the phone app does not offer: no empty submenus, and no line above or below
/// nothing.
fn offered(nodes: &[MenuNode]) -> Vec<MenuNode> {
    const LISTS: [&str; 5] = ["scripts", "recentScripts", "scriptPanels", "savedWorkspaces", "workspaceShortcuts"];
    let mut out: Vec<MenuNode> = Vec::new();
    for n in nodes {
        match n {
            MenuNode::Item(e) if hidden(e) => {}
            MenuNode::Dynamic { name } if LISTS.contains(&name.as_str()) => {}
            MenuNode::Separator if matches!(out.last(), None | Some(MenuNode::Separator)) => {}
            MenuNode::Submenu { label, children } => {
                let children = offered(children);
                if !children.is_empty() && label != "Motion Tracking" {
                    out.push(MenuNode::Submenu { label: label.clone(), children });
                }
            }
            n => out.push(n.clone()),
        }
    }
    if matches!(out.last(), Some(MenuNode::Separator)) {
        out.pop();
    }
    out
}

/// Draw `nodes` as touch rows; a chosen entry goes to `chosen`. Submenus expand in place.
#[allow(clippy::too_many_arguments)]
pub fn menu_tree(app: &mut EffectcraftApp, ui: &mut Ui, width: f32, u: f32, nodes: &[MenuNode], key: &str, depth: usize, chosen: &mut Chosen) {
    let t = app.tokens;
    let indent = 14.0 * u * depth as f32;
    for (i, n) in nodes.iter().enumerate() {
        match n {
            MenuNode::Separator => {
                let (r, _) = ui.allocate_exact_size(vec2(width, 9.0 * u), Sense::hover());
                ui.painter().line_segment(
                    [pos2(r.min.x + 12.0 * u + indent, r.center().y), pos2(r.max.x - 12.0 * u, r.center().y)],
                    egui::Stroke::new(1.0, t.separator),
                );
            }
            MenuNode::Item(e) => {
                let (label, en, check) = (menus::entry_label(app, e), menus::entry_enabled(app, e), menus::entry_checked(app, e));
                let id = format!("mobile.menu.{key}.{}", e.command);
                let mut hit = false;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.add_space(indent);
                    hit = kit::list_row(app, ui, width - indent, 46.0 * u, None, &label, None, check, en, &format!("{id}.{i}"), u);
                });
                if hit {
                    *chosen = Some((e.command.clone(), e.params_or_empty()));
                }
            }
            MenuNode::Dynamic { name } => {
                let ws = app.ui.workspace.clone();
                let saved = app.saved_workspace_names();
                let (entries, empty) = effectcraft_engine::menus::dynamic(&app.session, name, &menus::dyn_ctx(&ws, &saved));
                if entries.is_empty()
                    && let Some(msg) = empty
                {
                    kit::list_row(app, ui, width, 40.0 * u, None, msg, None, None, false, &format!("mobile.menu.{key}.{name}.empty"), u);
                }
                for (j, e) in entries.iter().enumerate().filter(|(_, e)| !hidden(e)) {
                    let id = format!("mobile.menu.{key}.{name}.{j}");
                    if kit::list_row(
                        app,
                        ui,
                        width - indent,
                        46.0 * u,
                        None,
                        &e.label,
                        None,
                        menus::entry_checked(app, e),
                        menus::entry_enabled(app, e),
                        &id,
                        u,
                    ) {
                        *chosen = Some((e.command.clone(), e.params_or_empty()));
                    }
                }
            }
            MenuNode::Submenu { label, children } => {
                let ws = app.ui.workspace.clone();
                let shown = crate::i18n::submenu(app, label, effectcraft_engine::menus::submenu_label(&app.session, label, &menus::dyn_ctx(&ws, &[])));
                let sid = Id::unique(("m-menu-open", key, label.as_str(), depth));
                let open: bool = ui.data(|d| d.get_temp(sid)).unwrap_or(false);
                let mut hit = false;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.add_space(indent);
                    hit = kit::list_row(app, ui, width - indent, 46.0 * u, None, &shown, None, None, true, &format!("mobile.menu.{key}.sub.{label}"), u);
                    let r = ui.min_rect();
                    let c = pos2(r.max.x - 22.0 * u, r.max.y - 23.0 * u);
                    crate::mobile_icons::paint(
                        ui.painter(),
                        Rect::from_center_size(c, vec2(18.0 * u, 18.0 * u)),
                        if open { Icon::ChevronDown } else { Icon::ChevronRight },
                        t.text_faint,
                    );
                });
                if hit {
                    ui.data_mut(|d| d.insert_temp(sid, !open));
                }
                if open {
                    menu_tree(app, ui, width, u, children, &format!("{key}.{label}"), depth + 1, chosen);
                }
            }
        }
    }
}

/// The top-level menu names, in order.
pub fn names() -> Vec<String> {
    effectcraft_engine::menus::menu_bar()
        .iter()
        .filter_map(|n| match n {
            // On a Mac the first menu carries the PC program's name.
            MenuNode::Submenu { label, children } if label != "EffectCraft" && !offered(children).is_empty() => Some(label.clone()),
            _ => None,
        })
        .collect()
}

/// The children of top-level menu `name`.
pub fn children_of(name: &str) -> Vec<MenuNode> {
    effectcraft_engine::menus::menu_bar()
        .iter()
        .find_map(|n| match n {
            MenuNode::Submenu { label, children } if label == name => Some(offered(children)),
            _ => None,
        })
        .unwrap_or_default()
}

/// Run a menu choice through the same path as the desktop menu bar.
pub fn run(app: &mut EffectcraftApp, ctx: &egui::Context, chosen: Chosen) {
    if let Some((id, params)) = chosen
        && let Err(e) = menus::invoke(app, ctx, &id, if params.is_null() { json!({}) } else { params })
    {
        app.ui.status = e;
    }
}

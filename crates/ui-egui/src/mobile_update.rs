//! The app's own updates. The repository's `download/version.json` names the newest version; when
//! it is newer than this one, Home offers it. One tap fetches the APK and hands it to Android's
//! installer, which asks and accepts only an APK signed with the same key. Each new EffectCraft
//! release reaches phones this way.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use egui::{Align2, Rect, Stroke, StrokeKind, Ui, pos2, vec2};
use serde_json::Value as Json;

use crate::mobile::data_dir;
use crate::mobile_icons::Icon;
use crate::mobile_kit::{self as kit, Btn};
use crate::theme::Tokens;
use crate::{EffectcraftApp, widgets};

type Call = Box<dyn Fn(&str, &str) -> Result<(), String>>;

/// What the Android app offers for this.
pub struct Host {
    /// This app's version, as Android counts it and as people read it.
    pub version_code: u64,
    pub version_name: &'static str,
    /// Where the newest version is described.
    pub note_url: &'static str,
    /// Fetch a URL into a file: `path.part` while it grows, `path` when whole, `path.error` when
    /// it failed.
    pub download: Call,
    /// Install an APK; a file with the reason appears when it was not.
    pub install: Call,
}

/// The newest version, as `download/version.json` has it.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Note {
    pub code: u64,
    pub name: String,
    /// The EffectCraft release it is built from.
    pub effectcraft: String,
    pub apk: String,
    pub size: u64,
    pub new: Vec<String>,
}

impl Note {
    pub fn read(text: &str) -> Option<Note> {
        let v: Json = serde_json::from_str(text).ok()?;
        let s = |k: &str| v.get(k).and_then(Json::as_str).unwrap_or_default().to_string();
        let n = |k: &str| v.get(k).and_then(Json::as_u64);
        let new = v.get("notes").and_then(Json::as_array).map(|a| a.iter().filter_map(Json::as_str).map(str::to_string).collect()).unwrap_or_default();
        Some(Note { code: n("versionCode")?, name: s("versionName"), effectcraft: s("effectcraft"), apk: s("apk"), size: n("size").unwrap_or(0), new })
            .filter(|n| !n.name.is_empty() && n.apk.starts_with("https://"))
    }
}

#[derive(Clone, PartialEq, Debug, Default)]
enum State {
    #[default]
    Idle,
    /// Asking which version is the newest; `quiet`: nobody asked for it, so failing says nothing.
    Looking {
        quiet: bool,
    },
    Newest,
    Found(Note),
    Fetching(Note),
    /// Fetched, and given to the installer.
    Installing(Note),
    Failed(String, Option<Note>),
}

thread_local! {
    static STATE: RefCell<(State, bool)> = const { RefCell::new((State::Idle, false)) };
}

fn state() -> State {
    STATE.with(|s| s.borrow().0.clone())
}
fn set(to: State) {
    STATE.with(|s| s.borrow_mut().0 = to);
}

fn file(name: &str) -> PathBuf {
    Path::new(&data_dir()).join("update").join(name)
}
fn with(p: &Path, end: &str) -> PathBuf {
    PathBuf::from(format!("{}{end}", p.display()))
}

fn fetch(host: &Host, url: &str, to: &Path) -> Result<(), String> {
    let dir = to.parent().ok_or("no folder")?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    for end in ["", ".part", ".error"] {
        let _ = std::fs::remove_file(with(to, end));
    }
    (host.download)(url, &to.to_string_lossy())
}

/// What became of a fetch: `None` while it runs.
fn fetched(path: &Path) -> Option<Result<(), String>> {
    if path.is_file() {
        return Some(Ok(()));
    }
    std::fs::read_to_string(with(path, ".error")).ok().map(Err)
}

/// Look for a newer version now.
pub fn look(app: &EffectcraftApp, quiet: bool) {
    let Some(host) = app.hooks.phone.updates.as_ref() else { return };
    // (the time of day keeps a cached answer from standing in for a new one)
    let stamp = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    set(match fetch(host, &format!("{}?t={stamp}", host.note_url), &file("version.json")) {
        Ok(()) => State::Looking { quiet },
        Err(_) if quiet => State::Idle,
        Err(e) => State::Failed(e, None),
    });
}

/// Each frame on Home: look once in a while without being asked, and move on what is running.
fn step(app: &EffectcraftApp, ctx: &egui::Context) {
    /// How often to look by itself.
    const EVERY: Duration = Duration::from_secs(12 * 3600);
    let Some(host) = app.hooks.phone.updates.as_ref() else { return };
    let first = STATE.with(|s| !std::mem::replace(&mut s.borrow_mut().1, true));
    if first {
        let last = std::fs::metadata(file("version.json")).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
        if last.is_none_or(|t| t > EVERY) {
            look(app, true);
        } else if let Some(n) = std::fs::read_to_string(file("version.json")).ok().and_then(|t| Note::read(&t)).filter(|n| n.code > host.version_code) {
            set(State::Found(n));
        } else {
            // This version is in: its APK is no longer needed.
            let _ = std::fs::remove_file(file("Mobicraft.apk"));
        }
    }
    let answer = file("install.txt");
    match state() {
        State::Looking { quiet } => match fetched(&file("version.json")) {
            None => ctx.request_repaint_after(Duration::from_millis(250)),
            Some(Ok(())) => {
                let note = std::fs::read_to_string(file("version.json")).ok().and_then(|t| Note::read(&t));
                set(match note {
                    Some(n) if n.code > host.version_code => State::Found(n),
                    Some(_) => State::Newest,
                    None if quiet => State::Idle,
                    None => State::Failed("The answer could not be read".into(), None),
                });
            }
            Some(Err(_)) if quiet => set(State::Idle),
            Some(Err(e)) => set(State::Failed(e, None)),
        },
        State::Fetching(n) => match fetched(&file("Mobicraft.apk")) {
            None => ctx.request_repaint_after(Duration::from_millis(250)),
            Some(Ok(())) => {
                let size = std::fs::metadata(file("Mobicraft.apk")).map_or(0, |m| m.len());
                if n.size != 0 && size != n.size {
                    let _ = std::fs::remove_file(file("Mobicraft.apk"));
                    set(State::Failed("The download is not whole".into(), Some(n)));
                } else {
                    install(host, n);
                }
            }
            Some(Err(e)) => set(State::Failed(e, Some(n))),
        },
        State::Installing(n) => {
            ctx.request_repaint_after(Duration::from_millis(500));
            if let Ok(why) = std::fs::read_to_string(&answer) {
                let _ = std::fs::remove_file(&answer);
                set(match why.trim() {
                    "cancelled" => State::Found(n),
                    "allow" => State::Failed("Switch on Allow for Mobicraft, come back and tap Install".into(), Some(n)),
                    e => State::Failed(e.to_string(), Some(n)),
                });
            }
        }
        _ => {}
    }
}

fn install(host: &Host, n: Note) {
    let answer = file("install.txt");
    let _ = std::fs::remove_file(&answer);
    set(match (host.install)(&file("Mobicraft.apk").to_string_lossy(), &answer.to_string_lossy()) {
        Ok(()) => State::Installing(n),
        Err(e) => State::Failed(e, Some(n)),
    });
}

/// Start with what was found: fetch it, or install what is fetched already.
fn go(app: &EffectcraftApp, n: Note) {
    let Some(host) = app.hooks.phone.updates.as_ref() else { return };
    let apk = file("Mobicraft.apk");
    if n.size != 0 && std::fs::metadata(&apk).is_ok_and(|m| m.len() == n.size) {
        install(host, n);
        return;
    }
    set(match fetch(host, &n.apk, &apk) {
        Ok(()) => State::Fetching(n),
        Err(e) => State::Failed(e, Some(n)),
    });
}

/// How high [`card`] is, in dp; 0 while there is nothing to offer.
pub fn card_height(app: &EffectcraftApp, ctx: &egui::Context) -> f32 {
    step(app, ctx);
    match state() {
        State::Found(_) | State::Fetching(_) | State::Installing(_) | State::Failed(_, Some(_)) => 66.0,
        _ => 0.0,
    }
}

/// The offer on Home.
pub fn card(app: &mut EffectcraftApp, ui: &mut Ui, r: Rect, u: f32) {
    let t = app.tokens;
    let s = state();
    let (note, line) = match &s {
        State::Found(n) if n.new.is_empty() => (n, format!("Built from EffectCraft {}", n.effectcraft)),
        State::Found(n) => (n, n.new.join(" · ")),
        State::Fetching(n) => {
            let got = std::fs::metadata(with(&file("Mobicraft.apk"), ".part")).map_or(0, |m| m.len());
            let mb = |b: u64| b as f64 / 1e6;
            (n, format!("{:.0} of {:.0} MB", mb(got), mb(n.size)))
        }
        State::Installing(n) => (n, "Android asks whether to install it".to_string()),
        State::Failed(e, Some(n)) => (n, e.clone()),
        _ => return,
    };
    app.auto.add("mobile.update", r, &line);
    ui.painter().rect_filled(r, 14.0 * u, t.panel_bg);
    ui.painter().rect_stroke(r, 14.0 * u, Stroke::new(1.2 * u, t.accent), StrokeKind::Inside);
    if let State::Fetching(n) = &s {
        let got = std::fs::metadata(with(&file("Mobicraft.apk"), ".part")).map_or(0, |m| m.len());
        let f = (got as f64 / n.size.max(1) as f64).clamp(0.0, 1.0) as f32;
        let bar = Rect::from_min_max(pos2(r.min.x + 14.0 * u, r.max.y - 8.0 * u), pos2(r.max.x - 14.0 * u, r.max.y - 5.0 * u));
        ui.painter().rect_filled(bar, 1.5 * u, t.field_bg);
        ui.painter().rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * f, bar.height())), 1.5 * u, t.accent);
    }
    crate::mobile_icons::paint(ui.painter(), Rect::from_center_size(pos2(r.min.x + 28.0 * u, r.center().y), vec2(24.0, 24.0) * u), Icon::Download, t.accent);
    let button = Rect::from_min_size(pos2(r.max.x - 104.0 * u, r.center().y - 19.0 * u), vec2(92.0, 38.0) * u);
    let x = r.min.x + 52.0 * u;
    let w = button.min.x - x - 10.0 * u;
    widgets::text_fit(
        ui.painter(),
        pos2(x, r.center().y - 10.0 * u),
        Align2::LEFT_CENTER,
        &format!("Mobicraft {} is here", note.name),
        Tokens::semibold(14.5),
        w,
        t.text,
    );
    widgets::text_fit(ui.painter(), pos2(x, r.center().y + 10.0 * u), Align2::LEFT_CENTER, &line, Tokens::ui(12.0), w, t.text_dim);
    let busy = matches!(s, State::Fetching(_) | State::Installing(_));
    let there = note.size != 0 && std::fs::metadata(file("Mobicraft.apk")).is_ok_and(|m| m.len() == note.size);
    if kit::button(app, ui, button, if there { "Install" } else { "Update" }, Btn::Primary, !busy, "mobile.update.go", u) {
        go(app, note.clone());
    }
}

/// The line in About: this version, and a button that looks for a newer one.
pub fn about_row(app: &mut EffectcraftApp, ui: &mut Ui, r: Rect, u: f32) {
    let t = app.tokens;
    let Some(version) = app.hooks.phone.updates.as_ref().map(|h| h.version_name) else { return };
    step(app, ui.ctx());
    let says = match state() {
        State::Looking { .. } => "Looking for a newer version…".to_string(),
        State::Newest => "This is the newest version".to_string(),
        State::Found(n) | State::Fetching(n) | State::Installing(n) | State::Failed(_, Some(n)) => format!("Mobicraft {} is on the Home page", n.name),
        State::Failed(e, None) => e,
        State::Idle => format!("Built from EffectCraft {}", env!("CARGO_PKG_VERSION")),
    };
    ui.painter().text(pos2(r.min.x, r.center().y - 10.0 * u), Align2::LEFT_CENTER, format!("Mobicraft {version}"), Tokens::semibold(16.0), t.text);
    let button = Rect::from_min_size(pos2(r.max.x - 128.0 * u, r.center().y - 19.0 * u), vec2(128.0, 38.0) * u);
    widgets::text_fit(
        ui.painter(),
        pos2(r.min.x, r.center().y + 12.0 * u),
        Align2::LEFT_CENTER,
        &says,
        Tokens::ui(12.5),
        button.min.x - r.min.x - 8.0 * u,
        t.text_dim,
    );
    let idle = !matches!(state(), State::Looking { .. } | State::Fetching(_) | State::Installing(_));
    if kit::button(app, ui, button, "Look for updates", Btn::Secondary, idle, "mobile.update.look", u) {
        look(app, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_repositorys_note_can_be_read() {
        let n = Note::read(include_str!("../../../download/version.json")).expect("a note");
        assert!(n.code > 0 && !n.effectcraft.is_empty());
        assert_eq!(Note::read("<html>"), None);
        assert_eq!(Note::read(r#"{"versionCode":9,"versionName":"9","apk":"http://elsewhere/x.apk"}"#), None);
    }
}

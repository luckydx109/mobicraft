//! The projects on this phone, for Home: each with a small picture of its first look, and
//! opening, renaming, copying and deleting them.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use serde_json::json;

use crate::EffectcraftApp;
use crate::mobile::data_dir;
use crate::mobile_home::projects_dir;

/// A project file.
#[derive(Clone, PartialEq, Debug)]
pub struct Project {
    pub path: String,
    pub name: String,
    pub saved: Option<SystemTime>,
}

/// The longer side of a project's picture, in pixels.
const PICTURE: u32 = 360;

#[derive(Default)]
struct Shown {
    /// The list and when it was read.
    list: Vec<Project>,
    read: Option<std::time::Instant>,
    pictures: HashMap<String, Picture>,
}

struct Picture {
    /// [`WRITTEN`] when it was looked for.
    seen: u64,
    /// When its file was written.
    at: Option<SystemTime>,
    texture: Option<TextureHandle>,
}

/// How many pictures were written so far: a new one shows as soon as it is there.
static WRITTEN: AtomicU64 = AtomicU64::new(0);

thread_local! {
    static SHOWN: RefCell<Shown> = RefCell::new(Shown::default());
}

/// Read the list again: something changed it.
pub fn refresh() {
    SHOWN.with(|s| s.borrow_mut().read = None);
}

/// The projects in the projects folder and those opened from elsewhere, latest first.
pub fn list(app: &EffectcraftApp) -> Vec<Project> {
    SHOWN.with(|s| {
        let mut s = s.borrow_mut();
        if s.read.is_none_or(|t| t.elapsed().as_secs() >= 5) {
            s.list = read_list(&app.session.prefs.recent_projects);
            s.read = Some(std::time::Instant::now());
        }
        s.list.clone()
    })
}

fn read_list(recent: &[String]) -> Vec<Project> {
    let own = std::fs::read_dir(projects_dir()).into_iter().flatten().flatten().map(|e| e.path());
    let mut all: Vec<Project> = Vec::new();
    for path in own.chain(recent.iter().map(PathBuf::from)) {
        let text = path.to_string_lossy().into_owned();
        if path.extension().is_none_or(|e| e != "ecproj") || !path.is_file() || all.iter().any(|p| p.path == text) {
            continue;
        }
        let name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        all.push(Project { name, saved: std::fs::metadata(&path).and_then(|m| m.modified()).ok(), path: text });
    }
    all.sort_by_key(|p| std::cmp::Reverse(p.saved));
    all
}

// ---------------------------------------------------------------------------------------------
// Pictures
// ---------------------------------------------------------------------------------------------

fn picture_file(project: &str) -> PathBuf {
    let dir = Path::new(&data_dir()).join("cache").join("pictures");
    crate::frame_file::path_for(&dir, Some(project)).with_extension("jpg")
}

/// Keep what the viewer shows as the picture of the open project.
pub fn keep_picture(app: &mut EffectcraftApp, ctx: &Context) {
    let Some(project) = app.session.path.clone() else { return };
    let Some(image) = app.viewer_pixels() else { return };
    let file = picture_file(&project);
    let ctx = ctx.clone();
    let write = move || {
        let [w, h] = image.size.map(|v| u32::try_from(v).unwrap_or(0));
        let bytes: Vec<u8> = image.pixels.iter().flat_map(|p| [p.r(), p.g(), p.b()]).collect();
        let Some(full) = image::RgbImage::from_raw(w, h, bytes).filter(|_| w > 0 && h > 0) else { return };
        let k = f64::from(PICTURE) / f64::from(w.max(h));
        let side = |v: u32| ((f64::from(v) * k).round() as u32).max(1);
        let small = if k < 1.0 { image::imageops::thumbnail(&full, side(w), side(h)) } else { full };
        let done = file.parent().map_or(Ok(()), std::fs::create_dir_all).map_err(image::ImageError::IoError).and_then(|()| small.save(&file));
        if let Err(e) = done {
            log::warn!("project picture: {e}");
        }
        WRITTEN.fetch_add(1, Ordering::Relaxed);
        ctx.request_repaint();
    };
    #[cfg(not(target_arch = "wasm32"))]
    std::thread::spawn(write);
    #[cfg(target_arch = "wasm32")]
    write();
}

/// The picture of a project, once there is one.
pub fn picture(ctx: &Context, project: &Project) -> Option<TextureHandle> {
    SHOWN.with(|s| {
        let mut s = s.borrow_mut();
        let seen = WRITTEN.load(Ordering::Relaxed);
        // Looked for again when the list is, or when one was written.
        let again = s.read.is_some_and(|t| t.elapsed().as_millis() < 40);
        if let Some(p) = s.pictures.get(&project.path).filter(|p| !again && p.seen == seen) {
            return p.texture.clone();
        }
        let file = picture_file(&project.path);
        let at = std::fs::metadata(&file).and_then(|m| m.modified()).ok();
        if let Some(p) = s.pictures.get_mut(&project.path).filter(|p| p.at == at) {
            p.seen = seen;
            return p.texture.clone();
        }
        let texture = image::open(&file).ok().map(|i| {
            let i = i.to_rgb8();
            let size = [i.width() as usize, i.height() as usize];
            ctx.load_texture(project.path.clone(), ColorImage::from_rgb(size, i.as_raw()), TextureOptions::LINEAR)
        });
        s.pictures.insert(project.path.clone(), Picture { seen, at, texture: texture.clone() });
        texture
    })
}

// ---------------------------------------------------------------------------------------------
// Rename, copy, delete
// ---------------------------------------------------------------------------------------------

/// `name` as a file name every file system takes.
pub fn file_name(name: &str) -> String {
    let clean: String = name.trim().chars().map(|c| if c.is_control() || r#"/\:*?"<>|"#.contains(c) { '_' } else { c }).take(60).collect();
    let clean = clean.trim_matches([' ', '.']).to_string();
    if clean.is_empty() { "Untitled".into() } else { clean }
}

/// A path in `dir` for `name` that no file has yet.
pub fn free_path(dir: &Path, name: &str) -> PathBuf {
    let base = file_name(name);
    (1..)
        .map(|n| dir.join(if n == 1 { format!("{base}.ecproj") } else { format!("{base} {n}.ecproj") }))
        .find(|p| !p.exists())
        .unwrap_or_else(|| dir.join(format!("{base}.ecproj")))
}

fn is_open(app: &EffectcraftApp, path: &str) -> bool {
    app.session.path.as_deref() == Some(path)
}

fn moved(from: &str, to: &str) {
    let _ = std::fs::rename(picture_file(from), picture_file(to));
    let frames = Path::new(&data_dir()).join("cache").join("projects");
    let _ = std::fs::rename(crate::frame_file::path_for(&frames, Some(from)), crate::frame_file::path_for(&frames, Some(to)));
}

pub fn rename(app: &mut EffectcraftApp, path: &str, name: &str) -> Result<(), String> {
    let from = Path::new(path);
    if from.file_stem().is_some_and(|s| s.to_string_lossy() == file_name(name)) {
        return Ok(());
    }
    let dir = from.parent().ok_or("The project has no folder")?;
    let to = free_path(dir, name);
    std::fs::rename(from, &to).map_err(|e| e.to_string())?;
    let to = to.to_string_lossy().into_owned();
    if is_open(app, path) {
        // Its preview file is in use under the old name: let go of it before it moves.
        app.frames.set_file(None);
        app.session.path = Some(to.clone());
    }
    moved(path, &to);
    for p in app.session.prefs.recent_projects.iter_mut().filter(|p| *p == path) {
        p.clone_from(&to);
    }
    app.session.prefs_changed();
    app.session.save_prefs();
    refresh();
    Ok(())
}

pub fn duplicate(path: &str) -> Result<(), String> {
    let from = Path::new(path);
    let stem = from.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let to = free_path(from.parent().ok_or("The project has no folder")?, &format!("{stem} copy"));
    std::fs::copy(from, &to).map_err(|e| e.to_string())?;
    let _ = std::fs::copy(picture_file(path), picture_file(&to.to_string_lossy()));
    refresh();
    Ok(())
}

/// Delete a project, its picture and preview, and the copies of photos, videos and music that
/// were imported for it and that no other project uses.
pub fn delete(app: &mut EffectcraftApp, path: &str) -> Result<(), String> {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    if is_open(app, path) {
        app.stop();
        app.frames.set_file(None);
        app.session.execute("file.newProject", json!({})).map_err(|e| e.to_string())?;
    }
    std::fs::remove_file(path).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(picture_file(path));
    let frames = Path::new(&data_dir()).join("cache").join("projects");
    let _ = std::fs::remove_file(crate::frame_file::path_for(&frames, Some(path)));
    app.session.prefs.recent_projects.retain(|p| p != path);
    app.session.prefs_changed();
    app.session.save_prefs();
    let others: Vec<String> = read_list(&app.session.prefs.recent_projects).iter().filter_map(|p| std::fs::read_to_string(&p.path).ok()).collect();
    for dir in only_here(&imports(), &text, &others) {
        if let Err(e) = std::fs::remove_dir_all(&dir) {
            log::warn!("{}: {e}", dir.display());
        }
    }
    refresh();
    Ok(())
}

/// The folders imported media are copied to, one for each file.
fn imports() -> Vec<PathBuf> {
    std::fs::read_dir(Path::new(&data_dir()).join("imports")).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect()
}

/// Those of `imports` that the project `text` uses and none of the `others` does.
fn only_here(imports: &[PathBuf], text: &str, others: &[String]) -> Vec<PathBuf> {
    let uses = |text: &str, dir: &Path| dir.file_name().is_some_and(|n| text.contains(&format!("imports/{}/", n.to_string_lossy())));
    imports.iter().filter(|d| uses(text, d) && !others.iter().any(|o| uses(o, d))).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_other_projects_use_stays() {
        let all: Vec<PathBuf> = ["11", "12", "13"].iter().map(|n| Path::new("/data/imports").join(n)).collect();
        let mine = r#"{"path":"/data/imports/11/a.mp4"},{"path":"/data/imports/12/b.jpg"}"#;
        let gone = only_here(&all, mine, &[r#"{"path":"/data/imports/12/b.jpg"}"#.to_string()]);
        assert_eq!(gone, [all[0].clone()]);
    }

    #[test]
    fn names_make_safe_files() {
        assert_eq!(file_name("  My/Reel: 1 "), "My_Reel_ 1");
        assert_eq!(file_name("../.."), "_");
        assert_eq!(file_name("..."), "Untitled");
        assert_eq!(file_name("मेरा शॉर्ट्स"), "मेरा शॉर्ट्स");
    }
}

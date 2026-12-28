//! The phone interface's tests. A binary of their own, because the phone layout is switched on for
//! the whole process (`mobile::set_forced`), which the desktop's tests must not see.

mod mobile;
mod mobile_audit;
mod mobile_play;
mod mobile_touch;

use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::{PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

/// The app's data folder is one for the process and the tests run side by side: most share one
/// temporary folder; a test that looks at the files has it to itself.
static FOLDER: RwLock<()> = RwLock::new(());

enum Held {
    Shared { _lock: RwLockReadGuard<'static, ()> },
    Own { _lock: RwLockWriteGuard<'static, ()>, dir: PathBuf },
}

impl Drop for Held {
    fn drop(&mut self) {
        if let Held::Own { dir, .. } = self {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

thread_local! {
    /// Held until the test's thread ends or its next test asks.
    static HELD: RefCell<Option<Held>> = const { RefCell::new(None) };
}

fn use_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mobicraft-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    effectcraft_ui_egui::mobile::set_forced(true);
    effectcraft_ui_egui::mobile::set_data_dir(&dir.to_string_lossy());
    effectcraft_ui_egui::mobile_props::reset();
    dir
}

/// The folder most tests share (a test that has its own stays in it).
fn shared_folder() -> PathBuf {
    if let Some(dir) = HELD.with(|h| h.borrow().as_ref().and_then(|h| if let Held::Own { dir, .. } = h { Some(dir.clone()) } else { None })) {
        return dir;
    }
    HELD.with(|h| {
        let mut h = h.borrow_mut();
        if !matches!(*h, Some(Held::Shared { .. })) {
            drop(h.take());
            *h = Some(Held::Shared { _lock: FOLDER.read().unwrap_or_else(PoisonError::into_inner) });
        }
    });
    use_dir("tests")
}

/// An empty folder no other test uses meanwhile.
fn own_folder(name: &str) -> PathBuf {
    HELD.with(|h| {
        let mut h = h.borrow_mut();
        drop(h.take());
        let lock = FOLDER.write().unwrap_or_else(PoisonError::into_inner);
        let dir = use_dir(name);
        *h = Some(Held::Own { _lock: lock, dir: dir.clone() });
        dir
    })
}

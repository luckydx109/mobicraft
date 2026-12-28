//! What the app does differently while the phone shell is up ([`crate::mobile`]): the preview that
//! plays in real time, the preview file of each project, and the services of the Android host.
//! The other files of `app` call in here at the lines marked `MOBILE-HOOK`.

use super::*;
use crate::{frame_file, live_preview};

/// See [`PhoneHooks::take_text`].
pub type TakeTextFn = Box<dyn Fn() -> Option<Option<String>>>;

/// What the Android app offers the phone shell.
#[derive(Default)]
pub struct PhoneHooks {
    /// The Photos / Videos / Music permission. `false`: is it granted? `true`: ask for it (the
    /// system dialog), then return what is granted so far.
    pub media_access: Option<Box<dyn Fn(bool) -> bool>>,
    /// The system bars' / cutout's / keyboard's reach into the window in pixels,
    /// `[left, top, right, bottom]`, or `None` when unknown. The touch shell stays inside it.
    pub window_insets: Option<Box<dyn Fn() -> Option<[f32; 4]>>>,
    /// Open the system gallery (`"media"`: photos and videos) or the system file manager
    /// (`"audio"`). The files the user picks are copied into the app's storage and reported later
    /// by `take_picked`. `false`: the picker could not be opened.
    pub pick_media: Option<Box<dyn Fn(&str) -> bool>>,
    /// `None` while the user is still picking; then, once, the paths of what was picked (empty
    /// when it was cancelled).
    pub take_picked: Option<Box<dyn Fn() -> Option<Vec<String>>>>,
    /// Called once per frame by the phone shell, so the host can finish work that waits on the
    /// system (a file dialog the user is answering in another app).
    pub poll_host: Option<Box<dyn Fn()>>,
    /// Show the system's text dialog with (title, text). `false`: it could not be opened (the
    /// phone shell then shows its own sheet).
    pub edit_text: Option<Box<dyn Fn(&str, &str) -> bool>>,
    /// `None` while the user is still typing; then, once, the text (`Some(None)`: cancelled).
    pub take_text: Option<TakeTextFn>,
    /// Copy a finished export into the phone's gallery (the system says so itself).
    pub save_to_gallery: Option<Box<dyn Fn(&str)>>,
    /// Offer a file saved in the gallery to another app (the system's share sheet).
    pub share: Option<Box<dyn Fn(&str)>>,
    /// Keep the screen on, while the preview plays or an export runs.
    pub keep_awake: Option<Box<dyn Fn(bool)>>,
    /// Finding, fetching and installing the app's own updates.
    pub updates: Option<crate::mobile_update::Host>,
}

/// The phone's own state beside the desktop's [`Playback`].
#[derive(Default)]
pub struct Phone {
    /// The preview plays in real time whatever is rendered (see [`live_preview`]).
    pub live: bool,
    /// Live: how far the sound has come.
    pub sound: live_preview::Sound,
    /// The project path the preview file was opened for ([`EffectcraftApp::follow_project_file`]).
    file_of: Option<Option<String>>,
    /// How far [`EffectcraftApp::fill_file`] got: the series and its number of frames, the frame
    /// it started from, and how many it went through.
    filled: (Option<(FrameKey, i64)>, i64, i64),
    /// Which opened project the preview file is of (`script_ui.project_epoch`).
    epoch: Option<u64>,
    /// What the host was last told about keeping the screen on.
    awake: bool,
    /// When this frame began, and how many seconds the one before took.
    frame: (Option<web_time::Instant>, f64),
}

impl EffectcraftApp {
    /// A phone's preview never waits: the clock and the sound start at once. `false`: the
    /// desktop's way (Cache Before Playback, or no video).
    pub(super) fn play_live(&mut self, now: f64) -> bool {
        self.phone.sound = live_preview::Sound::new(now);
        self.phone.live = crate::mobile::active() && self.playback.plan.is_some_and(|p| p.video);
        let Some(first) = self.playback.plan.filter(|_| self.phone.live && !self.playback.caching).map(|p| p.first) else { return false };
        let Some(fr) = self.session.active_comp().map(|c| c.frame_rate) else { return false };
        self.start_audio(fr.tick_of(first));
        true
    }

    /// A finger that goes down and up during one heavy frame is a tap all the same: egui sees both
    /// only afterwards, and would take the frame's length for a long press.
    pub(super) fn time_taps(&mut self, ctx: &egui::Context) {
        if !crate::mobile::active() {
            return;
        }
        let usual = egui::InputOptions::default().max_click_duration;
        let (_, took) = self.phone.frame;
        let want = if took > 0.1 { usual + took } else { usual };
        if ctx.options(|o| o.input_options.max_click_duration) != want {
            ctx.options_mut(|o| o.input_options.max_click_duration = want);
        }
        self.phone.frame.0 = Some(web_time::Instant::now());
    }

    /// The phone shell has drawn its frame.
    pub(crate) fn frame_done(&mut self) {
        self.phone.frame.1 = self.phone.frame.0.take().map_or(0.0, |t| t.elapsed().as_secs_f64());
    }

    /// The screen stays on while something plays or an export runs.
    pub(crate) fn stay_awake(&mut self) {
        let busy = self.playback.playing || self.session.is_rendering();
        if busy != self.phone.awake
            && let Some(tell) = self.hooks.phone.keep_awake.as_ref()
        {
            tell(busy);
            self.phone.awake = busy;
        }
    }

    /// The preview had to wait for its frames and has them now: on a phone it goes on in real time,
    /// where a sound that never starts can't hold up the picture.
    pub(super) fn live_again(&mut self, now: f64) {
        if crate::mobile::active() {
            self.phone.sound = live_preview::Sound::new(now);
            self.phone.live = true;
        }
    }

    /// The render scale of the frames a preview plays when the viewer renders at `scale`: the
    /// same, except on a phone with the Resolution on Auto (see [`live_preview::scale`]).
    pub(super) fn preview_scale(&self, scale: f64) -> f64 {
        match self.session.active_comp().filter(|c| crate::mobile::active() && c.resolution.is_auto()) {
            Some(c) => scale.min(live_preview::scale(c.width, c.height)),
            None => scale,
        }
    }

    /// Playback on a phone: see [`live_preview`].
    pub(super) fn advance_live(
        &mut self,
        ctx: &egui::Context,
        plan: &effectcraft_engine::preview::PreviewPlan,
        comp: (ItemId, effectcraft_engine::time::FrameRate),
        series: &FrameKey,
        scale: f64,
        now: f64,
    ) {
        let (cid, fr) = comp;
        let cur = fr.frame_at(self.session.time());
        let mut done = false;
        let mut sound = live_preview::Heard::Playing;
        if let Some(a) = &mut self.audio {
            // An edit while playing (mute, unmute, solo, levels): the sound follows it.
            if a.project().is_some_and(|p| !Arc::ptr_eq(&p, &self.session.project)) {
                a.follow_project(self.session.project.clone());
            }
            a.pump();
            self.meter.update(a.feed.take_peaks(), now);
            sound = self.phone.sound.heard(a.clock(), now);
        }
        match sound {
            live_preview::Heard::Playing => {}
            // Reading a movie's sound can take long the first time. The picture doesn't wait.
            live_preview::Heard::Stopped => (self.playback.start_wall, self.playback.start_frame) = (now, cur),
            live_preview::Heard::Back => self.start_audio(fr.tick_of(cur)),
            live_preview::Heard::Hopeless => self.audio = None,
        }
        let target = match self.audio.as_ref().filter(|_| !self.phone.sound.silent()) {
            Some(a) => {
                done = a.finished();
                let f = fr.frame_at(a.clock_time()).clamp(plan.start, plan.end);
                plan.start + (f - plan.start).div_euclid(plan.step.max(1)) * plan.step.max(1)
            }
            None => {
                let n = ((now - self.playback.start_wall).max(0.0) * self.playback.fps / plan.step.max(1) as f64).floor() as i64;
                plan.frame_after(self.playback.start_frame, n).unwrap_or_else(|| {
                    done = true;
                    plan.end
                })
            }
        };
        if done {
            self.session.set_time(fr.tick_of(plan.end));
            self.stop();
            return;
        }
        let cached: std::collections::HashSet<i64> = self.frames.cached_snapshot(series).iter().copied().collect();
        if let Some(f) = live_preview::show(plan, cur, target, |f| cached.contains(&f)) {
            self.session.set_time(fr.tick_of(f));
            self.playback.frame_shown(now);
        } else if live_preview::lost(plan, cur, target) {
            // Too heavy to follow in real time: the sound must not run away from a picture that
            // stands still. From here every frame shows as it renders, and the sound comes back
            // once the frames ahead are cached.
            self.phone.live = false;
            self.playback.waiting = true;
            self.playback.audio_held = self.audio.take().is_some();
            self.playback.shown_at.clear();
            self.playback.start_wall = now;
            self.playback.start_frame = cur;
            ctx.request_repaint();
            return;
        }
        // One frame more than are rendered at once waits, so no worker runs dry.
        let workers = self.frames_parallelism();
        let room = (workers + 1).saturating_sub(self.frames.inflight());
        let ms = match self.frames.pace_ms() {
            ms if ms > 0.0 => ms,
            _ => self.frames.last_ms.lock().map(|l| *l).unwrap_or(0.0),
        };
        let pace = live_preview::Pace::new(ms, workers, self.playback.fps / plan.step.max(1) as f64);
        for f in live_preview::wanted(plan, target, pace, room, |f| cached.contains(&f) || self.frames.is_pending(&FrameKey { frame: f, ..*series })) {
            self.request_frame(cid, f, scale);
        }
        ctx.request_repaint();
    }

    /// While idle, with a preview file: render the frames of the work area that are not in it yet,
    /// each once, then have those around the current time in memory.
    pub(super) fn fill_file(
        &mut self,
        ctx: &egui::Context,
        comp: &effectcraft_engine::project::Comp,
        series: &FrameKey,
        file: &frame_file::FrameFile,
        (wa, n): (i64, i64),
    ) {
        let scale = series.scale as f64 / 1000.0;
        let cid = ItemId(series.comp);
        let slots = (self.frames_parallelism() / 2).max(1);
        let mut free = slots.saturating_sub(self.frames.inflight());
        let place = FrameKey { revision: 0, frame: wa, ..*series };
        let cur = comp.frame_rate.frame_at(self.session.time()).clamp(wa, wa + n - 1);
        if self.phone.filled.0 != Some((place, n)) {
            self.phone.filled = (Some((place, n)), cur, 0);
        }
        let known: std::collections::HashSet<i64> =
            self.frames.disk_frames(&self.render_source(), series, 0..wa + n, &self.frame_opts(cid, scale)).into_iter().collect();
        let end = n.min(file.room_for());
        while free > 0 && self.phone.filled.2 < end {
            let f = wa + (self.phone.filled.1 - wa + self.phone.filled.2).rem_euclid(n);
            self.phone.filled.2 += 1;
            if !known.contains(&f) && !self.frames.is_cached(&FrameKey { frame: f, ..*series }) {
                self.request_frame_background(cid, f, scale);
                free -= 1;
            }
        }
        let mut pending = self.phone.filled.2 < end;
        if !pending {
            if let Err(e) = file.flush() {
                log::warn!("preview file: {e}");
            }
            for k in 0..(self.frames_that_fit(comp, scale) * 9 / 10).min(n) {
                let f = wa + (cur - wa + k).rem_euclid(n);
                if self.frames.is_cached(&FrameKey { frame: f, ..*series }) {
                    continue;
                }
                pending = true;
                if free == 0 {
                    break;
                }
                self.request_frame_background(cid, f, scale);
                free -= 1;
            }
        }
        if pending {
            ctx.request_repaint_after(std::time::Duration::from_millis(30));
        }
    }

    /// The caches were purged (Edit ▸ Purge, footage reloaded): the preview file starts over as
    /// well. Opening a project purges too, but its file is what makes it show at once.
    pub(super) fn clear_project_file(&mut self) {
        let epoch = Some(self.session.script_ui.project_epoch);
        if std::mem::replace(&mut self.phone.epoch, epoch) != epoch {
            return;
        }
        if let Some(Err(e)) = self.frames.file().map(|f| f.clear()) {
            log::warn!("preview file: {e}");
        }
        self.phone.filled = Default::default();
    }

    /// Phones: previews are kept in one file per project, in the app's cache folder.
    pub(super) fn follow_project_file(&mut self) {
        /// Largest preview file of a project, and of all projects together.
        const PER_PROJECT: u64 = 512 << 20;
        const TOGETHER: u64 = 1 << 30;
        self.phone.epoch.get_or_insert(self.session.script_ui.project_epoch);
        if !crate::mobile::active() || self.phone.file_of.as_ref() == Some(&self.session.path) {
            return;
        }
        let before = self.phone.file_of.replace(self.session.path.clone());
        let dir = std::path::Path::new(&crate::mobile::data_dir()).join("cache").join("projects");
        let path = frame_file::path_for(&dir, self.session.path.as_deref());
        // Saved for the first time: its preview goes along.
        if before == Some(None) && self.frames.file().is_some() && !path.exists() && std::fs::rename(frame_file::path_for(&dir, None), &path).is_ok() {
            return;
        }
        self.phone.filled = Default::default();
        self.frames.set_file(None);
        frame_file::tidy(&dir, &path, TOGETHER.saturating_sub(PER_PROJECT));
        match frame_file::FrameFile::open(&path, PER_PROJECT) {
            Ok(f) => self.frames.set_file(Some(Arc::new(f))),
            Err(e) => log::warn!("no preview file {}: {e}", path.display()),
        }
    }
}

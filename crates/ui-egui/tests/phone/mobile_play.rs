//! Playback on the phone: the picture must keep moving, however slowly frames render.
use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use effectcraft_ui_egui::EffectcraftApp;
use effectcraft_ui_egui::audio::{AudioDevice, AudioFeed};
use egui::{pos2, vec2};
use egui_kittest::Harness;
use serde_json::json;

/// An output that plays at the speed of the wall clock.
struct Speaker {
    on: Arc<AtomicBool>,
}

impl AudioDevice for Speaker {
    fn sample_rate(&self) -> u32 {
        48_000
    }
    fn start(&mut self, feed: Arc<AudioFeed>) -> Result<(), String> {
        let on = self.on.clone();
        on.store(true, Ordering::Relaxed);
        std::thread::spawn(move || {
            let (t0, mut played) = (Instant::now(), 0usize);
            while on.load(Ordering::Relaxed) {
                let due = (t0.elapsed().as_secs_f64() * 48_000.0) as usize;
                let mut out = vec![0.0; (due - played) * 2];
                feed.pull(&mut out);
                played = due;
                std::thread::sleep(Duration::from_millis(10));
            }
        });
        Ok(())
    }
    fn stop(&mut self) {
        self.on.store(false, Ordering::Relaxed);
    }
}

/// The one file a project's preview is kept in: filled while idle, and after an edit only the
/// frames it changed are rendered again, in place.
#[test]
fn an_edit_renders_only_what_it_changed() {
    let data = crate::own_folder("file");
    let mut s = effectcraft_host::session();
    s.prefs.disk.disk_cache_enabled = false;
    s.prefs.previews.cache_frames_when_idle = true;
    s.prefs_changed();
    s.execute("comp.new", json!({"name": "Main", "width": 180, "height": 320, "duration": 2, "frameRate": 30})).unwrap();
    s.execute("layer.newSolid", json!({"name": "Back", "color": "#1a4f7d"})).unwrap();
    s.execute("layer.newSolid", json!({"name": "Flash", "color": "#ffffff", "width": 60, "height": 60})).unwrap();
    s.execute("layer.timing", json!({"in": 1.0, "out": 1.5})).unwrap();
    let project = s.project.clone();
    let open = move |s: effectcraft_engine::Session| {
        Harness::builder()
            .with_size(vec2(400.0, 860.0))
            .with_step_dt(1.0 / 60.0)
            .with_context_setup(effectcraft_ui_egui::framework::install_headless)
            .build_eframe(move |_| {
                let mut app = EffectcraftApp::new(s);
                app.ui.start_screen = false;
                app
            })
    };
    let stored = |h: &Harness<'_, EffectcraftApp>| {
        let app = h.state();
        let cid = app.session.active_comp_id().unwrap();
        let series = app.shown_series(cid);
        let opts = app.frame_opts(cid, f64::from(series.scale) / 1000.0);
        // Ask with nothing in memory: only the file answers.
        let mut all = app.frames.disk_frames(&app.render_source(), &series, 0..60, &opts);
        all.extend(app.frames.cached_frames(&series));
        all.sort_unstable();
        all
    };
    let settle = |h: &mut Harness<'_, EffectcraftApp>, done: &dyn Fn(&Harness<'_, EffectcraftApp>) -> bool| {
        let t0 = Instant::now();
        while !done(h) {
            assert!(
                t0.elapsed() < Duration::from_secs(15),
                "{:?} in the file, {} rendering, ready {:?}",
                h.state().frames.file().map(|f| f.size()),
                h.state().frames.inflight(),
                stored(h)
            );
            h.step();
            std::thread::sleep(Duration::from_millis(2));
        }
    };
    // (The paused viewer's own frame is only in memory.)
    let full = |h: &Harness<'_, EffectcraftApp>| h.state().frames.file().is_some_and(|f| f.size().0 >= 59) && h.state().frames.inflight() == 0;
    let mut h = open(s);
    settle(&mut h, &full);
    let size = h.state().frames.file().unwrap().size();

    // An edit of the layer that is only there from 1 s to 1.5 s.
    h.state_mut().session.execute("prop.set", json!({"path": "transform/opacity", "value": 40})).unwrap();
    h.step();
    let t0 = Instant::now();
    let same: Vec<i64> = (0..30).chain(45..60).collect();
    settle(&mut h, &|h| stored(h).iter().filter(|f| same.contains(f)).count() == same.len() || t0.elapsed().as_secs() > 10);
    let left = stored(&h);
    assert!(same.iter().all(|f| left.contains(f)), "{left:?}");
    settle(&mut h, &|h| stored(h).len() == 60 && h.state().frames.inflight() == 0);
    assert_eq!(h.state().frames.file().unwrap().size(), size, "the file is updated in place");
    let files: Vec<_> = std::fs::read_dir(data.join("cache/projects")).unwrap().flatten().map(|f| f.file_name()).collect();
    assert_eq!(files.len(), 1, "{files:?}");

    // Undo, close and open again: what is on file plays without rendering.
    h.state_mut().session.execute("edit.undo", json!({})).unwrap();
    settle(&mut h, &|h| stored(h).len() == 60 && h.state().frames.inflight() == 0);
    h.run_steps(5);
    let session = std::mem::take(&mut h.state_mut().session);
    assert_eq!(session.project.to_json(), project.to_json());
    drop(h);
    let mut h = open(session);
    h.step();
    settle(&mut h, &|h| stored(h).len() >= 59);
    assert!(h.state().frames.cached_frames(&h.state().shown_series(h.state().session.active_comp_id().unwrap())).len() < 60, "from the file, not rendered");
}

/// An output that never gets a sample, as while a movie's sound is read for the first time.
struct Stuck;

impl AudioDevice for Stuck {
    fn sample_rate(&self) -> u32 {
        48_000
    }
    fn start(&mut self, _: Arc<AudioFeed>) -> Result<(), String> {
        Ok(())
    }
    fn stop(&mut self) {}
}

#[test]
fn the_picture_moves_before_the_sound_is_ready() {
    let data = crate::own_folder("stuck");
    let wav = data.join("tone.wav");
    let samples: u32 = 8_000 * 2 * 4;
    let mut b = b"RIFF".to_vec();
    b.extend((36 + samples).to_le_bytes());
    b.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    b.extend(8_000u32.to_le_bytes());
    b.extend(16_000u32.to_le_bytes());
    b.extend(b"\x02\0\x10\0data");
    b.extend(samples.to_le_bytes());
    b.resize(b.len() + samples as usize, 1);
    std::fs::write(&wav, b).unwrap();
    let mut s = effectcraft_host::session();
    s.execute("comp.new", json!({"name": "Main", "width": 90, "height": 160, "duration": 4, "frameRate": 30})).unwrap();
    s.execute("layer.newSolid", json!({"name": "Back", "color": "#1a4f7d"})).unwrap();
    s.execute("file.import", json!({"paths": [wav.to_string_lossy()], "addToComp": true})).unwrap();
    let mut h = Harness::builder()
        .with_size(vec2(400.0, 860.0))
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(effectcraft_ui_egui::framework::install_headless)
        .build_eframe(move |_| {
            let mut app = EffectcraftApp::new(s);
            app.ui.start_screen = false;
            app.hooks.audio_device = Some(Box::new(|_| Some(Box::new(Stuck))));
            app
        });
    h.run_steps(30);
    let play = h.state().auto.previous.iter().chain(&h.state().auto.elements).find(|e| e.id == "mobile.play").expect("the play button").rect;
    let play = pos2(play[0] + play[2] / 2.0, play[1] + play[3] / 2.0);
    for pressed in [true, false] {
        h.event(egui::Event::PointerMoved(play));
        h.event(egui::Event::PointerButton { pos: play, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() });
        h.step();
    }
    assert!(h.state().audio.is_some(), "it plays with sound");
    // Two seconds of the app's clock, at the speed of the wall's: the frames need the time.
    let t0 = Instant::now();
    for i in 1..=120 {
        h.step();
        std::thread::sleep(Duration::from_millis(i * 1000 / 60).saturating_sub(t0.elapsed()));
    }
    assert!(h.state().playback.playing);
    let at = h.state().session.time().seconds();
    assert!(at > 0.8, "the picture stands at {at:.2} s");
}

/// Play a real movie and print what the viewer shows. Run by hand, as a slow phone:
///   CLIP=movie.mp4 taskset -c 0,1 cargo test -p effectcraft-ui-egui --test phone play_a_movie -- --ignored --nocapture
#[test]
#[ignore = "needs a movie in CLIP"]
fn play_a_movie() {
    let clip = std::env::var("CLIP").expect("CLIP");
    let secs: f64 = std::env::var("SECS").ok().and_then(|s| s.parse().ok()).unwrap_or(12.0);
    crate::own_folder("play");
    let mut s = effectcraft_host::session();
    s.execute("comp.new", json!({"name": "Main", "width": 1080, "height": 1920, "duration": 54, "frameRate": 30})).unwrap();
    s.execute("file.import", json!({"paths": [clip], "addToComp": true})).unwrap();
    let mut h = Harness::builder()
        .with_size(vec2(400.0, 860.0))
        .with_pixels_per_point(2.6)
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(effectcraft_ui_egui::framework::install_headless)
        .build_eframe(move |_| {
            let mut app = EffectcraftApp::new(s);
            app.ui.start_screen = false;
            app.hooks.audio_device = Some(Box::new(|_| Some(Box::new(Speaker { on: Arc::default() }))));
            app
        });
    h.run_steps(30);
    let t0 = Instant::now();
    let mut steps = 0u64;
    let now = h.state().now();
    h.state_mut().play(now);
    let (mut last, mut pictures, mut ticks) = (0, HashSet::new(), HashSet::new());
    while t0.elapsed().as_secs_f64() < secs {
        h.step();
        steps += 1;
        let app = h.state_mut();
        ticks.insert(app.session.time());
        if let Some(img) = app.viewer_pixels() {
            pictures.insert(img.pixels.iter().step_by(101).fold(7u64, |h, p| h.wrapping_mul(31).wrapping_add(u32::from_le_bytes(p.to_array()) as u64)));
        }
        let now = t0.elapsed().as_secs_f64();
        if now as i64 > last {
            last = now as i64;
            println!(
                "{last:3} s: {steps} ui frames, at {:.2} s, {} times and {} pictures shown, sound {}, frame {:.0} ms",
                app.session.time().seconds(),
                ticks.len(),
                pictures.len(),
                app.audio.is_some(),
                app.frames.pace_ms()
            );
            (steps, ticks, pictures) = (0, HashSet::new(), HashSet::new());
        }
        // The app's clock is the harness's: 60 steps a second.
        let due = (h.ctx.input(|i| i.time) - 0.5).max(0.0);
        if let Ok(wait) = Duration::try_from_secs_f64(due - t0.elapsed().as_secs_f64()) {
            std::thread::sleep(wait);
        }
    }
}

/// The export page makes the file, reports it and hands it to the gallery once.
#[test]
fn an_export_goes_to_the_gallery() {
    let folder = crate::own_folder("export");
    let mut s = effectcraft_host::session();
    s.execute("comp.new", json!({"name": "Clip: 1", "width": 192, "height": 320, "duration": 0.4, "frameRate": 30})).unwrap();
    s.execute("layer.newSolid", json!({"name": "Back", "color": "#1a4f7d"})).unwrap();
    let mut h = Harness::builder()
        .with_size(vec2(400.0, 860.0))
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(effectcraft_ui_egui::framework::install_headless)
        .build_eframe(move |_| {
            let mut app = EffectcraftApp::new(s);
            app.ui.start_screen = false;
            app
        });
    let saved = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let to = saved.clone();
    h.state_mut().hooks.phone.save_to_gallery = Some(Box::new(move |p| to.borrow_mut().push(p.to_string())));
    h.run_steps(6);
    crate::mobile::tap(&mut h, "mobile.export");
    crate::mobile::tap(&mut h, "mobile.export.res.1");
    crate::mobile::tap(&mut h, "mobile.export.start");
    let end = Instant::now() + Duration::from_secs(60);
    while crate::mobile::find(&h, "mobile.export.done").is_none() {
        assert!(Instant::now() < end, "the export ends");
        h.step();
        std::thread::sleep(Duration::from_millis(5));
    }
    h.run_steps(5);
    let saved = saved.borrow().clone();
    assert_eq!(saved.len(), 1, "{saved:?}");
    let file = std::path::Path::new(&saved[0]);
    assert!(file.starts_with(folder.join("Exports")) && file.extension().is_some_and(|e| e == "mp4"), "{file:?}");
    assert!(std::fs::metadata(file).unwrap().len() > 500);
    crate::mobile::tap(&mut h, "mobile.export.done");
    assert!(crate::mobile::find(&h, "mobile.play").is_some() && crate::mobile::find(&h, "mobile.export.page").is_none(), "back in the editor");
    // The page starts afresh the next time.
    crate::mobile::tap(&mut h, "mobile.export");
    assert!(crate::mobile::find(&h, "mobile.export.start").is_some());
}

//! The phone's preview: it plays in real time whatever the phone can render.
//!
//! The desktop's RAM preview holds the clock until the next frame is ready. On a phone a heavy
//! composition then looks frozen. Here the clock and the sound go on: the preview shows the newest
//! frame that is ready, asks only for as many frames as the phone can finish in time, and fills
//! the gaps on later passes, until every frame is cached and plays. When even that can't follow
//! ([`lost`]), the preview goes on the desktop's way rather than run ahead of its picture.

use effectcraft_engine::preview::PreviewPlan;

/// How the frames asked for are spread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pace {
    /// Render every `stride`-th played frame first.
    pub stride: i64,
    /// Played frames that pass while one frame renders: nearer ones would come too late.
    pub lead: i64,
}

impl Pace {
    /// `ms`: what a frame takes on one of `workers` threads; `fps`: played frames per second.
    pub fn new(ms: f64, workers: usize, fps: f64) -> Pace {
        let passing = (ms.max(0.0) / 1000.0 * fps.max(1.0)).min(1.0e6);
        // At least six new pictures a second. Movies decode every frame in between anyway, so
        // spreading them further would not make them any faster.
        let most = ((fps / 6.0) as i64).max(1);
        let stride = (passing * 1.15 / workers.max(1) as f64).ceil() as i64;
        Pace { stride: stride.clamp(1, most), lead: (passing.ceil() as i64).clamp(0, most * 4) }
    }
}

/// The render scale a comp of `w` × `h` plays at: enough for a phone's screen, and a quarter of
/// the work for a 1080p video. (The paused picture is rendered at the screen's full resolution.)
pub fn scale(w: u32, h: u32) -> f64 {
    1.0 / f64::from(w.min(h).div_ceil(720).clamp(1, 4))
}

/// Played frames in the plan's range.
fn len(plan: &PreviewPlan) -> i64 {
    ((plan.end - plan.start) / plan.step.max(1) + 1).max(1)
}

/// The frame to show at `target`: the newest cached one after the frame on screen, `None` to
/// keep that one.
pub fn show(plan: &PreviewPlan, shown: i64, target: i64, cached: impl Fn(i64) -> bool) -> Option<i64> {
    let step = plan.step.max(1);
    let mut f = target;
    for _ in 0..len(plan) {
        if f == shown {
            return None;
        }
        if cached(f) {
            return Some(f);
        }
        f -= step;
        if f < plan.start {
            if !plan.looping {
                return None;
            }
            f = plan.start + (len(plan) - 1) * step;
        }
    }
    None
}

/// The picture (`shown`) has fallen too far behind the clock (`target`).
pub fn lost(plan: &PreviewPlan, shown: i64, target: i64) -> bool {
    let behind = (target - shown).rem_euclid((plan.end - plan.start + plan.step.max(1)).max(1));
    behind as f64 > plan.fps.max(1.0) * 0.8
}

/// Up to `room` frames to render next, the most useful first: those of the stride within the
/// next moments, then the gaps between them.
pub fn wanted(plan: &PreviewPlan, target: i64, pace: Pace, room: usize, cached: impl Fn(i64) -> bool) -> Vec<i64> {
    let n = len(plan);
    // Two seconds ahead is enough to stay in front; the rest of the range follows as time passes.
    let window = ((plan.fps / plan.step.max(1) as f64 * 2.0).ceil() as i64 + pace.lead).clamp(1, n);
    let index = |f: i64| (f - plan.start) / plan.step.max(1);
    let mut out = Vec::with_capacity(room);
    for gaps in [false, true] {
        for k in pace.lead.min(n - 1)..window {
            if out.len() >= room {
                return out;
            }
            let Some(f) = plan.frame_after(target, k) else { break };
            if (index(f).rem_euclid(pace.stride) != 0) == gaps && !cached(f) && !out.contains(&f) {
                out.push(f);
            }
        }
    }
    out
}

/// Whether the sound still leads the preview. Its clock stands while it has nothing to play (or a
/// device reports nonsense), and the picture would stand with it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sound {
    /// Where its clock is (a sample), and when that last changed.
    clock: i64,
    at: f64,
    silent: bool,
    /// How often the sound had to start again.
    again: u32,
}

/// What [`Sound::heard`] noticed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Heard {
    /// Nothing new.
    Playing,
    /// The sound has stopped: the wall clock leads from here.
    Stopped,
    /// There is sound again: start it where the picture is by now.
    Back,
    /// It stopped too often: this preview goes on without it.
    Hopeless,
}

impl Sound {
    pub fn new(now: f64) -> Sound {
        Sound { at: now, ..Default::default() }
    }

    pub fn silent(&self) -> bool {
        self.silent
    }

    /// The sound's clock is at `clock` at `now`.
    pub fn heard(&mut self, clock: i64, now: f64) -> Heard {
        if clock != self.clock {
            (self.clock, self.at) = (clock, now);
            if !std::mem::take(&mut self.silent) {
                return Heard::Playing;
            }
            self.again += 1;
            return if self.again > 3 { Heard::Hopeless } else { Heard::Back };
        }
        if self.silent || now - self.at < 0.6 {
            return Heard::Playing;
        }
        self.silent = true;
        Heard::Stopped
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use effectcraft_engine::time::Tick;
    use std::collections::HashSet;

    fn plan(end: i64, looping: bool) -> PreviewPlan {
        PreviewPlan { start: 0, end, first: 0, step: 1, fps: 30.0, looping, cache_first: false, video: true, audio: false, origin: Tick::ZERO }
    }

    #[test]
    fn a_fast_phone_renders_every_frame_and_a_slow_one_skips() {
        assert_eq!(Pace::new(10.0, 4, 30.0), Pace { stride: 1, lead: 1 });
        let slow = Pace::new(400.0, 4, 30.0);
        assert_eq!(slow, Pace { stride: 4, lead: 12 });
        assert_eq!(Pace::new(60_000.0, 1, 30.0).stride, 5, "still six pictures a second");
    }

    #[test]
    fn the_newest_ready_frame_shows_and_the_picture_never_goes_back() {
        let p = plan(99, true);
        let ready: HashSet<i64> = [4, 8, 97].into();
        let c = |f: i64| ready.contains(&f);
        assert_eq!(show(&p, 0, 10, c), Some(8));
        assert_eq!(show(&p, 8, 11, c), None, "nothing newer yet");
        assert_eq!(show(&p, 90, 2, c), Some(97), "around the loop");
        assert_eq!(show(&plan(99, false), 90, 2, c), None);
    }

    #[test]
    fn a_picture_left_behind_is_noticed() {
        assert!(!lost(&plan(299, true), 100, 120));
        assert!(lost(&plan(299, true), 100, 130));
        assert!(!lost(&plan(299, true), 295, 5), "around the loop");
        assert!(!lost(&plan(9, true), 9, 0), "a short loop");
    }

    #[test]
    fn the_picture_does_not_wait_for_sound() {
        let mut s = Sound::new(10.0);
        assert_eq!(s.heard(0, 10.3), Heard::Playing, "a moment to start");
        assert_eq!(s.heard(0, 10.7), Heard::Stopped);
        assert_eq!((s.heard(0, 11.0), s.silent()), (Heard::Playing, true));
        assert_eq!((s.heard(480, 12.0), s.silent()), (Heard::Back, false));
        assert_eq!(s.heard(0, 12.1), Heard::Playing, "started again");
        assert_eq!(s.heard(480, 12.2), Heard::Playing);
        for k in 1..=3 {
            let t = 20.0 * k as f64;
            assert_eq!(s.heard(480 * k, t), if k == 1 { Heard::Stopped } else { Heard::Playing });
            if k > 1 {
                assert_eq!(s.heard(480 * k, t + 1.0), Heard::Stopped);
            }
            assert_eq!(s.heard(480 * k + 1, t + 2.0), if k == 3 { Heard::Hopeless } else { Heard::Back });
        }
    }

    #[test]
    fn a_phone_plays_1080p_at_half_size() {
        assert_eq!([scale(1080, 1920), scale(720, 1280), scale(3840, 2160), scale(0, 0)], [0.5, 1.0, 1.0 / 3.0, 1.0]);
    }

    #[test]
    fn gaps_fill_once_the_spread_frames_are_there() {
        let p = plan(299, true);
        let pace = Pace { stride: 4, lead: 6 };
        assert_eq!(wanted(&p, 0, pace, 3, |_| false), [8, 12, 16]);
        assert_eq!(wanted(&p, 0, pace, 3, |f| f % 4 == 0), [6, 7, 9]);
        assert!(wanted(&p, 0, pace, 3, |_| true).is_empty());
        assert!(wanted(&plan(0, true), 0, pace, 3, |_| false).len() <= 1, "a single frame");
    }

    /// A phone that needs 300 ms a frame on 3 threads: a 3 s loop at 30 fps.
    #[test]
    fn playback_never_stops_and_ends_up_complete() {
        let p = plan(89, true);
        let (ms, workers, fps) = (300.0, 3usize, 30.0);
        let mut cached: HashSet<i64> = HashSet::new();
        let mut running: Vec<(f64, i64)> = vec![];
        let (mut shown, mut last_change, mut worst) = (0i64, 0.0f64, 0.0f64);
        for tick in 0..(30 * 30) {
            let now = tick as f64 / 30.0;
            running.retain(|(done, f)| {
                if *done <= now {
                    cached.insert(*f);
                }
                *done > now
            });
            let target = p.frame_after(0, tick).unwrap_or(0);
            if let Some(f) = show(&p, shown, target, |f| cached.contains(&f)) {
                (shown, last_change) = (f, now);
            }
            worst = worst.max(now - last_change);
            let busy: Vec<i64> = running.iter().map(|r| r.1).collect();
            for f in wanted(&p, target, Pace::new(ms, workers, fps), workers - running.len(), |f| cached.contains(&f) || busy.contains(&f)) {
                running.push((now + ms / 1000.0, f));
            }
        }
        assert!(worst < 0.6, "the picture stood still for {worst:.2} s");
        assert_eq!(cached.len(), 90, "every frame is cached in the end");
    }
}

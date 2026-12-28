//! The time strip above an open tool: the whole composition in one line, with the selected
//! layer's stretch and its keyframes. A tool covers the timeline; with the strip, moving in time
//! and going from keyframe to keyframe does not need the tool closed.

use effectcraft_engine::project::LayerId;
use egui::{Color32, Id, Rect, Sense, Stroke, Ui, pos2, vec2};

use crate::EffectcraftApp;
use crate::mobile_props as props;
use crate::mobile_timeline as tl;

/// Height in dp.
pub const H: f32 = 30.0;

pub fn show(app: &mut EffectcraftApp, ui: &mut Ui, r: Rect, layer: u64, u: f32) {
    let t = app.tokens;
    let Some(comp) = app.session.active_comp_arc() else { return };
    let Some(l) = comp.layer(LayerId(layer)) else { return };
    let long = comp.duration.seconds().max(1e-3);
    let track = Rect::from_center_size(r.center(), vec2(r.width() - 28.0 * u, 12.0 * u));
    let x = |secs: f64| track.min.x + ((secs / long) as f32).clamp(0.0, 1.0) * track.width();

    // Keyframes in composition time; those of the number on the dial stand out.
    let focus = props::focus_or_default(app).filter(|f| f.layer == layer).map(|f| f.uid);
    let mut keys: Vec<(f64, bool)> = Vec::new();
    l.props.walk("", &mut |_, p| keys.extend(p.keys.iter().map(|k| (l.comp_time(k.time).seconds(), Some(p.uid) == focus))));
    keys.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));

    app.auto.add("mobile.strip", r, "Time");
    let resp = ui.interact(r, Id::unique("m-strip"), Sense::click_and_drag());
    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    p.rect_filled(r, 0.0, t.app_bg);
    p.line_segment([r.left_bottom(), r.right_bottom()], Stroke::new(1.0, t.separator));
    p.rect_filled(track, 4.0 * u, t.hover);
    let bar =
        Rect::from_min_max(pos2(x(l.in_point.seconds()), track.min.y), pos2(x(l.out_point.seconds()).max(x(l.in_point.seconds()) + 2.0 * u), track.max.y));
    p.rect_filled(bar, 4.0 * u, t.label(l.label).gamma_multiply(0.75));
    for (at, ours) in &keys {
        let c = pos2(x(*at), track.center().y);
        tl::diamond(&p, c, 5.0 * u, if *ours { t.accent } else { Color32::WHITE }, Stroke::new(1.0 * u, t.app_bg));
    }
    let now = pos2(x(app.session.time().seconds()), track.center().y);
    p.line_segment([pos2(now.x, r.min.y + 3.0 * u), pos2(now.x, r.max.y - 3.0 * u)], Stroke::new(2.4 * u, t.accent));
    p.circle_filled(pos2(now.x, r.min.y + 5.0 * u), 4.0 * u, t.accent);

    if (resp.dragged() || resp.clicked() || resp.is_pointer_button_down_on())
        && let Some(at) = resp.interact_pointer_pos()
    {
        let secs = f64::from(((at.x - track.min.x) / track.width().max(1.0)).clamp(0.0, 1.0)) * long;
        // Keyframes and the layer's ends pull the finger in.
        let near = f64::from(9.0 * u / track.width().max(1.0)) * long;
        let ends = [l.in_point.seconds(), l.out_point.seconds()];
        let to = keys.iter().map(|k| k.0).chain(ends).filter(|k| (k - secs).abs() < near).min_by(|a, b| (a - secs).abs().total_cmp(&(b - secs).abs()));
        tl::scrub_to(app, to.unwrap_or(secs));
    }
}

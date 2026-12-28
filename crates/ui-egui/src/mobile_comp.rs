//! The composition settings page: name, shape, quality, size, speed, length and background, all of
//! them in view at once on a page of its own, so nothing has to be dragged or scrolled. The same
//! page makes a new project, makes a new composition and changes the open one.

use egui::{Align2, Id, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use serde_json::json;

use crate::mobile_icons::Icon;
use crate::mobile_kit::{self as kit, Btn};
use crate::theme::Tokens;
use crate::{EffectcraftApp, mobile_props as props, widgets};

/// What the page is open for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum For {
    /// A project with its first composition.
    NewProject,
    /// Another composition in the open project.
    NewComp,
    /// The open composition's settings.
    Edit,
}

/// Shapes: name, width : height.
const SHAPES: [(&str, u32, u32); 6] = [("9:16", 9, 16), ("4:5", 4, 5), ("1:1", 1, 1), ("4:3", 4, 3), ("16:9", 16, 9), ("21:9", 21, 9)];
/// Qualities: name, length of the short side.
const QUALITIES: [(&str, u32); 4] = [("720p", 720), ("1080p", 1080), ("1440p", 1440), ("4K", 2160)];
const RATES: [f64; 5] = [24.0, 25.0, 30.0, 50.0, 60.0];
const LENGTHS: [f64; 5] = [5.0, 10.0, 15.0, 30.0, 60.0];
const BACKGROUNDS: [[f32; 3]; 6] = [[0.0; 3], [1.0; 3], [0.12, 0.12, 0.13], [0.03, 0.04, 0.12], [1.0, 0.553, 0.388], [0.0, 0.69, 0.31]];

#[derive(Clone, PartialEq, Debug)]
struct Form {
    name: String,
    width: u32,
    height: u32,
    rate: f64,
    secs: f64,
    bg: [f32; 3],
}

impl Default for Form {
    fn default() -> Self {
        Form { name: "Comp 1".into(), width: 1080, height: 1920, rate: 30.0, secs: 15.0, bg: [0.0; 3] }
    }
}

impl Form {
    fn of_active(app: &EffectcraftApp) -> Option<Form> {
        let c = app.session.active_comp()?;
        let name = app.session.active_comp_id().and_then(|id| app.session.project.item(id)).map(|i| i.name.clone()).unwrap_or_default();
        Some(Form { name, width: c.width, height: c.height, rate: c.frame_rate.as_f64(), secs: c.duration.seconds(), bg: c.background })
    }

    /// The first name `Comp N` no item has yet.
    fn fresh(app: &EffectcraftApp) -> Form {
        let taken = |n: &str| app.session.project.items.values().any(|i| i.name == n);
        let name = (1..1000).map(|i| format!("Comp {i}")).find(|n| !taken(n)).unwrap_or_else(|| "Comp".into());
        // The next composition of a project usually matches the one that is open.
        Form { name, ..Form::of_active(app).unwrap_or_default() }
    }

    fn valid(&self) -> bool {
        !self.name.trim().is_empty()
            && (4..=30000).contains(&self.width)
            && (4..=30000).contains(&self.height)
            && (1.0..=240.0).contains(&self.rate)
            && (0.1..=10_800.0).contains(&self.secs)
    }

    fn short_side(&self) -> u32 {
        self.width.min(self.height)
    }

    fn is_shape(&self, w: u32, h: u32) -> bool {
        // (a size is whole, even pixels: 21:9 at 1080 is 2520 × 1080, at 720 it is 1680 × 720)
        self.width.abs_diff(size_of(w, h, self.short_side()).0) <= 2 && self.height.abs_diff(size_of(w, h, self.short_side()).1) <= 2
    }

    fn params(&self) -> serde_json::Value {
        json!({
            "name": self.name.trim(),
            "width": self.width,
            "height": self.height,
            "frameRate": self.rate,
            "duration": self.secs,
            "background": self.bg,
        })
    }
}

/// A shape's size in whole even pixels when its short side is `short`.
fn size_of(w: u32, h: u32, short: u32) -> (u32, u32) {
    let long = (f64::from(short) * f64::from(w.max(h)) / f64::from(w.min(h).max(1)) / 2.0).round() as u32 * 2;
    if w >= h { (long, short) } else { (short, long) }
}

/// Where the page's parts go: in one column, or two when the phone lies on its side.
pub(crate) struct Pen {
    cols: Vec<Rect>,
    at: usize,
    y: f32,
    /// Vertical room is short: everything a little closer together.
    pub k: f32,
    u: f32,
}

impl Pen {
    /// Over `body`; `one` is the height in dp of the rows in one column, `two` of the higher of
    /// two columns.
    pub fn new(body: Rect, one: f32, two: f32, u: f32) -> Pen {
        let side = body.width() > body.height() * 1.1;
        let k = (body.height() / u / if side { two } else { one }).clamp(0.62, 1.12);
        let cols = if side {
            let w = (body.width() - 28.0 * u) / 2.0;
            vec![Rect::from_min_size(body.min, vec2(w, body.height())), Rect::from_min_size(pos2(body.max.x - w, body.min.y), vec2(w, body.height()))]
        } else {
            let w = body.width().min(520.0 * u);
            vec![Rect::from_min_size(pos2(body.center().x - w / 2.0, body.min.y), vec2(w, body.height()))]
        };
        Pen { cols, at: 0, y: body.min.y, k, u }
    }
    pub fn two(&self) -> bool {
        self.cols.len() > 1
    }
    /// The next `h` dp of the column.
    pub fn row(&mut self, h: f32) -> Rect {
        let c = self.cols[self.at.min(self.cols.len() - 1)];
        let h = h * self.k * self.u;
        let r = Rect::from_min_size(pos2(c.min.x, self.y), vec2(c.width(), h));
        self.y += h;
        r
    }
    pub fn next_column(&mut self) {
        if self.at + 1 < self.cols.len() {
            self.at += 1;
            self.y = self.cols[self.at].min.y;
        }
    }
}

pub(crate) fn caption(app: &EffectcraftApp, ui: &Ui, r: Rect, text: &str, detail: &str, u: f32) {
    let t = app.tokens;
    let y = r.max.y - 9.0 * u;
    ui.painter().text(pos2(r.min.x + 2.0 * u, y), Align2::LEFT_CENTER, text, Tokens::semibold(12.5), t.text_dim);
    ui.painter().text(pos2(r.max.x - 2.0 * u, y), Align2::RIGHT_CENTER, detail, Tokens::ui(12.0), t.text_faint);
}

/// Equal cells across `r`.
pub(crate) fn cells(r: Rect, n: usize, gap: f32) -> impl Fn(usize) -> Rect {
    let w = (r.width() - gap * (n as f32 - 1.0)) / n as f32;
    move |i| Rect::from_min_size(pos2(r.min.x + i as f32 * (w + gap), r.min.y), vec2(w, r.height()))
}

pub(crate) fn choice(app: &mut EffectcraftApp, ui: &mut Ui, r: Rect, label: &str, on: bool, id: &str, u: f32) -> bool {
    let t = app.tokens;
    let resp = kit::tap(app, ui, r, id, label);
    let fill = match (on, resp.is_pointer_button_down_on()) {
        (true, _) => t.accent,
        (_, true) => t.pressed,
        _ => t.hover,
    };
    ui.painter().rect_filled(r, 10.0 * u, fill);
    widgets::text_fit(
        ui.painter(),
        r.center(),
        Align2::CENTER_CENTER,
        label,
        Tokens::semibold(13.0),
        r.width() - 4.0 * u,
        if on { kit::ON_ACCENT } else { t.text },
    );
    resp.clicked()
}

/// A labelled value; a tap asks for another one.
#[allow(clippy::too_many_arguments)]
pub(crate) fn field(app: &mut EffectcraftApp, ui: &mut Ui, r: Rect, label: &str, value: &str, numeric: bool, id: &str, u: f32) -> Option<String> {
    let t = app.tokens;
    let resp = kit::tap(app, ui, r, id, label);
    ui.painter().rect_filled(r, 10.0 * u, if resp.is_pointer_button_down_on() { t.pressed } else { t.field_bg });
    ui.painter().rect_stroke(r, 10.0 * u, Stroke::new(1.0, t.separator), StrokeKind::Inside);
    let lw = ui.painter().text(pos2(r.min.x + 12.0 * u, r.center().y), Align2::LEFT_CENTER, label, Tokens::ui(12.5), t.text_dim).width();
    widgets::text_fit(
        ui.painter(),
        pos2(r.max.x - 12.0 * u, r.center().y),
        Align2::RIGHT_CENTER,
        value,
        Tokens::semibold(14.5),
        (r.width() - lw - 32.0 * u).max(20.0 * u),
        t.text,
    );
    if resp.clicked() {
        props::ask_local(app, label, value, numeric, id);
    }
    props::take_local(id)
}

/// Shape, quality, width and height.
fn size_rows(app: &mut EffectcraftApp, ui: &mut Ui, pen: &mut Pen, f: &mut Form, u: f32) {
    let t = app.tokens;
    let g = 6.0 * u;
    let row = pen.row(30.0);
    caption(app, ui, row, "Shape", "", u);
    let row = pen.row(70.0);
    let cell = cells(row, SHAPES.len(), g);
    for (i, (label, w, h)) in SHAPES.iter().enumerate() {
        let c = cell(i);
        let on = f.is_shape(*w, *h);
        let resp = kit::tap(app, ui, c, &format!("mobile.comp.shape.{i}"), label);
        ui.painter().rect_filled(c, 10.0 * u, if on || resp.is_pointer_button_down_on() { t.pressed } else { t.hover });
        let col = if on { t.accent } else { t.text_dim };
        if on {
            ui.painter().rect_stroke(c, 10.0 * u, Stroke::new(1.5 * u, t.accent), StrokeKind::Inside);
        }
        let room = 28.0 * u * pen.k.min(1.0);
        let s = room / (*w).max(*h) as f32;
        let pic = Rect::from_center_size(pos2(c.center().x, c.min.y + c.height() * 0.38), vec2(*w as f32 * s, *h as f32 * s));
        ui.painter().rect_stroke(pic, 2.5 * u, Stroke::new(1.8 * u, col), StrokeKind::Inside);
        ui.painter().text(pos2(c.center().x, c.max.y - 12.0 * u), Align2::CENTER_CENTER, *label, Tokens::semibold(12.0), if on { t.text } else { t.text_dim });
        if resp.clicked() {
            (f.width, f.height) = size_of(*w, *h, f.short_side());
        }
    }

    let row = pen.row(30.0);
    caption(app, ui, row, "Quality", &format!("{} × {}", f.width, f.height), u);
    let row = pen.row(40.0);
    let cell = cells(row, QUALITIES.len(), g);
    for (i, (label, short)) in QUALITIES.iter().enumerate() {
        if choice(app, ui, cell(i), label, f.short_side() == *short, &format!("mobile.comp.quality.{i}"), u) {
            let scale = f64::from(*short) / f64::from(f.short_side().max(1));
            let long = (f64::from(f.width.max(f.height)) * scale / 2.0).round() as u32 * 2;
            (f.width, f.height) = if f.width >= f.height { (long, *short) } else { (*short, long) };
        }
    }
    pen.row(8.0);
    let row = pen.row(44.0);
    let cell = cells(row, 2, 2.0 * g);
    for (i, label) in ["Width", "Height"].into_iter().enumerate() {
        let v = if i == 0 { &mut f.width } else { &mut f.height };
        if let Some(n) =
            field(app, ui, cell(i), label, &v.to_string(), true, &format!("mobile.comp.{}", label.to_lowercase()), u).and_then(|s| s.parse::<f64>().ok())
        {
            *v = n.round().clamp(4.0, 30000.0) as u32;
        }
    }
}

/// Frames per second and length.
fn time_rows(app: &mut EffectcraftApp, ui: &mut Ui, pen: &mut Pen, f: &mut Form, u: f32) {
    let g = 6.0 * u;
    let row = pen.row(30.0);
    caption(app, ui, row, "Frames per second", "", u);
    let row = pen.row(40.0);
    let cell = cells(row, RATES.len() + 1, g);
    for (i, r) in RATES.iter().enumerate() {
        if choice(app, ui, cell(i), &format!("{r}"), (f.rate - r).abs() < 1e-6, &format!("mobile.comp.rate.{i}"), u) {
            f.rate = *r;
        }
    }
    let own = !RATES.iter().any(|r| (f.rate - r).abs() < 1e-6);
    if choice(app, ui, cell(RATES.len()), &if own { props::fmt(f.rate) } else { "Other".into() }, own, "mobile.comp.fps", u) {
        props::ask_local(app, "Frames per second", &f.rate.to_string(), true, "mobile.comp.fps");
    }
    if let Some(v) = props::take_local("mobile.comp.fps").and_then(|s| s.parse::<f64>().ok()) {
        f.rate = v.clamp(1.0, 240.0);
    }

    let row = pen.row(30.0);
    caption(app, ui, row, "Length", &length_text(f.secs), u);
    let row = pen.row(40.0);
    let cell = cells(row, LENGTHS.len() + 1, g);
    for (i, s) in LENGTHS.iter().enumerate() {
        if choice(app, ui, cell(i), &format!("{s} s"), (f.secs - s).abs() < 1e-3, &format!("mobile.comp.length.{i}"), u) {
            f.secs = *s;
        }
    }
    let own = !LENGTHS.iter().any(|s| (f.secs - s).abs() < 1e-3);
    if choice(app, ui, cell(LENGTHS.len()), &if own { format!("{} s", props::fmt(f.secs)) } else { "Other".into() }, own, "mobile.comp.duration", u) {
        props::ask_local(app, "Length in seconds", &props::fmt(f.secs), true, "mobile.comp.duration");
    }
    if let Some(v) = props::take_local("mobile.comp.duration").and_then(|s| s.parse::<f64>().ok()) {
        f.secs = v.clamp(0.1, 10_800.0);
    }
}

fn background_row(app: &mut EffectcraftApp, ui: &mut Ui, pen: &mut Pen, f: &mut Form, u: f32) {
    let t = app.tokens;
    let g = 6.0 * u;
    let row = pen.row(30.0);
    pen.row(4.0);
    caption(app, ui, row, "Background", &widgets::srgb_hex(f.bg).to_uppercase(), u);
    let row = pen.row(44.0);
    let cell = cells(row, BACKGROUNDS.len() + 1, g);
    let same = |a: [f32; 3], b: [f32; 3]| a.iter().zip(&b).all(|(a, b)| (a - b).abs() < 0.004);
    for (i, c) in BACKGROUNDS.into_iter().chain([f.bg]).enumerate() {
        let cr = cell(i);
        let last = i == BACKGROUNDS.len();
        let own = !BACKGROUNDS.iter().any(|b| same(*b, f.bg));
        let on = if last { own } else { same(c, f.bg) };
        let resp = kit::tap(
            app,
            ui,
            cr,
            &if last { "mobile.comp.background".to_string() } else { format!("mobile.comp.bg.{i}") },
            if last { "Other color" } else { "Background" },
        );
        ui.painter().rect_filled(cr, 10.0 * u, if last && !own { t.hover } else { widgets::srgb32(c) });
        ui.painter().rect_stroke(cr, 10.0 * u, Stroke::new(1.0, t.separator), StrokeKind::Inside);
        if on {
            ui.painter().rect_stroke(cr.expand(1.0 * u), 11.0 * u, Stroke::new(2.0 * u, t.accent), StrokeKind::Outside);
        }
        if last && !own {
            crate::mobile_icons::paint(ui.painter(), Rect::from_center_size(cr.center(), vec2(18.0 * u, 18.0 * u)), Icon::Plus, t.icon_active);
        }
        if resp.clicked() {
            if last {
                props::ask_local_color("Background", c, "mobile.comp.background");
            } else {
                f.bg = c;
                break;
            }
        }
    }
    if let Some(v) = props::take_local_color("mobile.comp.background") {
        f.bg = v;
    }
}

/// The page. `Some(true)`: made or changed, `Some(false)`: cancelled, `None`: still open.
pub fn show(app: &mut EffectcraftApp, ctx: &egui::Context, full: Rect, u: f32, what: For) -> Option<bool> {
    let t = app.tokens;
    let key = Id::unique(("m-comp-form", what as u8));
    let first = match what {
        For::NewProject => Some(Form::default()),
        For::NewComp => Some(Form::fresh(app)),
        For::Edit => Form::of_active(app),
    };
    let Some(first) = first else { return Some(false) };
    let mut f: Form = ctx.data(|d| d.get_temp(key)).unwrap_or(first);
    let mut result = None;
    let mut done = false;

    egui::Area::new(Id::unique("m-comp-page")).order(egui::Order::Foreground).fixed_pos(full.min).constrain(false).show(ctx, |ui| {
        ui.set_clip_rect(full);
        let (r, _) = ui.allocate_exact_size(full.size(), Sense::click());
        ui.painter().rect_filled(r, 0.0, t.panel_bg);
        app.auto.add("mobile.comp.page", r, "Composition settings");

        // The bar on top: close, title, OK.
        let head = Rect::from_min_size(r.min, vec2(r.width(), 52.0 * u));
        ui.painter().rect_filled(head, 0.0, t.header_bg);
        ui.painter().line_segment([head.left_bottom(), head.right_bottom()], Stroke::new(1.0, t.separator));
        if kit::icon_tap(app, ui, Rect::from_min_size(head.min, vec2(52.0 * u, head.height())), Icon::Close, "Cancel", false, true, "mobile.comp.close", u) {
            result = Some(false);
        }
        let (title, ok) = match what {
            For::NewProject => ("New project", "Create"),
            For::NewComp => ("New composition", "Create"),
            For::Edit => ("Composition settings", "Apply"),
        };
        ui.painter().text(pos2(head.min.x + 54.0 * u, head.center().y), Align2::LEFT_CENTER, title, Tokens::semibold(17.0), t.text);
        let okr = Rect::from_min_size(pos2(head.max.x - 104.0 * u, head.center().y - 19.0 * u), vec2(92.0 * u, 38.0 * u));
        if kit::button(app, ui, okr, ok, Btn::Primary, f.valid(), "mobile.comp.ok", u) {
            done = true;
        }

        let m = 16.0 * u;
        let body = Rect::from_min_max(pos2(r.min.x + m, head.max.y), pos2(r.max.x - m, r.max.y - 10.0 * u));
        let mut pen = Pen::new(body, 520.0, 262.0, u);
        pen.row(12.0);
        let row = pen.row(44.0);
        if let Some(v) = field(app, ui, row, "Name", &f.name.clone(), false, "mobile.comp.name", u) {
            f.name = v;
        }

        size_rows(app, ui, &mut pen, &mut f, u);
        pen.next_column();
        if pen.two() {
            pen.row(12.0);
        }
        time_rows(app, ui, &mut pen, &mut f, u);
        background_row(app, ui, &mut pen, &mut f, u);
    });

    if done {
        result = finish(app, what, &f);
    }
    match result {
        Some(_) => ctx.data_mut(|d| d.remove::<Form>(key)),
        None => ctx.data_mut(|d| {
            d.insert_temp(key, f);
        }),
    }
    result
}

pub(crate) fn length_text(secs: f64) -> String {
    let (m, s) = ((secs / 60.0).floor(), secs % 60.0);
    if m < 1.0 { format!("{} seconds", props::fmt(s)) } else { format!("{m:.0} min {} s", props::fmt(s)) }
}

fn finish(app: &mut EffectcraftApp, what: For, f: &Form) -> Option<bool> {
    let run = |app: &mut EffectcraftApp, id: &str, p| app.session.execute(id, p).map(|_| ()).map_err(|e| e.to_string());
    let done = match what {
        For::NewProject => run(app, "file.newProject", json!({})).and_then(|()| run(app, "comp.new", f.params())),
        For::NewComp => run(app, "comp.new", f.params()),
        For::Edit if Form::of_active(app).as_ref() == Some(f) => Ok(()),
        For::Edit => run(app, "comp.settings", f.params()),
    };
    match done {
        Ok(()) => {
            if what == For::NewProject {
                // Undo can't take the first composition away again.
                app.session.history.clear();
            }
            Some(true)
        }
        Err(e) => {
            app.ui.status = format!("Not possible: {e}");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shapes_keep_their_short_side_and_are_even() {
        for (_, w, h) in SHAPES {
            for (_, short) in QUALITIES {
                let (a, b) = size_of(w, h, short);
                assert_eq!(a.min(b), short);
                assert_eq!((a % 2, b % 2), (0, 0));
                assert_eq!(a > b, w > h);
                let f = Form { width: a, height: b, ..Form::default() };
                assert_eq!(SHAPES.iter().filter(|s| f.is_shape(s.1, s.2)).count(), 1, "{a}x{b}");
            }
        }
    }
}

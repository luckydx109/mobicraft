//! The phone's symbols: one family, drawn in code on a 24 × 24 grid with round line ends and a
//! light fill, large and plain enough to tell apart at a glance on a small screen. Tools that
//! only the desktop's panels have keep the desktop's symbols ([`Icon::Pc`]).

use egui::epaint::{PathShape, PathStroke};
use egui::{Color32, Painter, Pos2, Rect, Stroke, StrokeKind, pos2};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    /// One of the desktop's symbols.
    Pc(crate::icons::Icon),
    Adjustment,
    AlignBottom,
    AlignCenter,
    AlignLeft,
    AlignMiddle,
    AlignRight,
    AlignTop,
    Audio,
    Blend,
    Camera,
    Check,
    ChevronDown,
    ChevronLeft,
    ChevronRight,
    Clone,
    Close,
    Comp,
    Cube,
    Dots,
    Download,
    Duplicate,
    Ease,
    Ellipse,
    Eye,
    First,
    Flag,
    Folder,
    Footage,
    Fullscreen,
    Fx,
    Gear,
    Graph,
    Grid,
    Hamburger,
    History,
    Hold,
    Home,
    Image,
    Info,
    Last,
    Light,
    Linear,
    Link,
    Lock,
    Mask,
    Minus,
    Motion,
    Move,
    NewComp,
    Null,
    Paste,
    Pause,
    Pen,
    Pencil,
    Play,
    Plus,
    Polygon,
    Rectangle,
    Redo,
    Reverse,
    RoundedRect,
    Search,
    SelectAll,
    Shape,
    Size,
    Solid,
    Speaker,
    Split,
    SpreadAcross,
    SpreadDown,
    Star,
    StepBack,
    StepFwd,
    Stopwatch,
    Style,
    Trash,
    Type,
    Undo,
}

struct Ink<'a> {
    painter: &'a Painter,
    rect: Rect,
    color: Color32,
}

type P = (f32, f32);

impl Ink<'_> {
    fn s(&self) -> f32 {
        self.rect.width().min(self.rect.height()) / 24.0
    }
    fn width(&self) -> f32 {
        1.9 * self.s()
    }
    fn soft(&self) -> Color32 {
        self.color.gamma_multiply(0.28)
    }
    fn at(&self, p: P) -> Pos2 {
        let c = self.rect.center();
        pos2(c.x + (p.0 - 12.0) * self.s(), c.y + (p.1 - 12.0) * self.s())
    }
    fn line(&self, pts: &[P]) {
        let v: Vec<Pos2> = pts.iter().map(|p| self.at(*p)).collect();
        for end in [v.first(), v.last()].into_iter().flatten() {
            self.painter.circle_filled(*end, self.width() / 2.0, self.color);
        }
        self.painter.add(PathShape::line(v, PathStroke::new(self.width(), self.color)));
    }
    fn closed(&self, pts: &[P]) {
        self.painter.add(PathShape::closed_line(pts.iter().map(|p| self.at(*p)).collect(), PathStroke::new(self.width(), self.color)));
    }
    /// Fill a convex outline.
    fn fill(&self, pts: &[P], c: Color32) {
        self.painter.add(PathShape::convex_polygon(pts.iter().map(|p| self.at(*p)).collect(), c, Stroke::NONE));
    }
    fn dot(&self, x: f32, y: f32, r: f32) {
        self.painter.circle_filled(self.at((x, y)), r * self.s(), self.color);
    }
    fn circle(&self, x: f32, y: f32, r: f32) {
        self.painter.circle_stroke(self.at((x, y)), r * self.s(), Stroke::new(self.width(), self.color));
    }
    fn disc(&self, x: f32, y: f32, r: f32) {
        self.painter.circle_filled(self.at((x, y)), r * self.s(), self.soft());
    }
    fn rect(&self, a: P, b: P) -> Rect {
        Rect::from_min_max(self.at(a), self.at(b))
    }
    fn frame(&self, a: P, b: P, r: f32) {
        self.painter.rect_stroke(self.rect(a, b), r * self.s(), Stroke::new(self.width(), self.color), StrokeKind::Middle);
    }
    fn block(&self, a: P, b: P, r: f32, c: Color32) {
        self.painter.rect_filled(self.rect(a, b), r * self.s(), c);
    }
    fn arc(&self, cx: f32, cy: f32, r: f32, from: f32, to: f32) {
        self.line(&arc(cx, cy, r, from, to));
    }
    fn curve(&self, p: [P; 4]) {
        self.line(&cubic(p));
    }
}

fn arc(cx: f32, cy: f32, r: f32, from: f32, to: f32) -> Vec<P> {
    (0..=28)
        .map(|i| {
            let a = (from + (to - from) * i as f32 / 28.0).to_radians();
            (cx + r * a.cos(), cy + r * a.sin())
        })
        .collect()
}

fn cubic(p: [P; 4]) -> Vec<P> {
    (0..=20)
        .map(|i| {
            let t = i as f32 / 20.0;
            let v = 1.0 - t;
            let f = |a: f32, b: f32, c: f32, d: f32| v * v * v * a + 3.0 * v * v * t * b + 3.0 * v * t * t * c + t * t * t * d;
            (f(p[0].0, p[1].0, p[2].0, p[3].0), f(p[0].1, p[1].1, p[2].1, p[3].1))
        })
        .collect()
}

fn ring(cx: f32, cy: f32, r: f32, n: usize) -> Vec<P> {
    (0..n)
        .map(|i| {
            let a = std::f32::consts::TAU * i as f32 / n as f32 - std::f32::consts::FRAC_PI_2;
            (cx + r * a.cos(), cy + r * a.sin())
        })
        .collect()
}

fn mirror(pts: &[P]) -> Vec<P> {
    pts.iter().map(|p| (24.0 - p.0, p.1)).collect()
}

/// Draw `icon` as large as fits in `rect`.
pub fn paint(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let pen = Ink { painter, rect, color };
    // A four-pointed spark.
    let spark = |x: f32, y: f32, r: f32| {
        let k = r * 0.3;
        pen.fill(&[(x, y - r), (x + k, y - k), (x, y), (x - k, y - k)], color);
        pen.fill(&[(x + r, y), (x + k, y + k), (x, y), (x + k, y - k)], color);
        pen.fill(&[(x, y + r), (x - k, y + k), (x, y), (x + k, y + k)], color);
        pen.fill(&[(x - r, y), (x - k, y - k), (x, y), (x - k, y + k)], color);
    };
    use Icon::*;
    match icon {
        Pc(i) => crate::icons::paint(painter, rect, i, color),
        Adjustment => {
            pen.circle(12.0, 12.0, 8.0);
            pen.fill(&arc(12.0, 12.0, 7.4, -90.0, 90.0), color);
        }
        // A line and two bars against it; upright and mirrored for the other sides.
        AlignLeft | AlignRight | AlignCenter | AlignTop | AlignBottom | AlignMiddle => {
            let turned = matches!(icon, AlignTop | AlignBottom | AlignMiddle);
            let f = |p: P| {
                let p = if matches!(icon, AlignRight | AlignBottom) { (24.0 - p.0, p.1) } else { p };
                if turned { (p.1, p.0) } else { p }
            };
            let bar = |a: P, b: P| {
                let (a, b) = (f(a), f(b));
                pen.block((a.0.min(b.0), a.1.min(b.1)), (a.0.max(b.0), a.1.max(b.1)), 1.5, color);
            };
            if matches!(icon, AlignCenter | AlignMiddle) {
                pen.line(&[f((12.0, 3.2)), f((12.0, 20.8))]);
                bar((4.4, 6.0), (19.6, 10.6));
                bar((7.4, 13.4), (16.6, 18.0));
            } else {
                pen.line(&[f((3.8, 3.2)), f((3.8, 20.8))]);
                bar((7.0, 6.0), (20.4, 10.6));
                bar((7.0, 13.4), (15.0, 18.0));
            }
        }
        SpreadAcross | SpreadDown => {
            let f = |p: P| if icon == SpreadDown { (p.1, p.0) } else { p };
            pen.line(&[f((3.4, 3.8)), f((3.4, 20.2))]);
            pen.line(&[f((20.6, 3.8)), f((20.6, 20.2))]);
            pen.block(f((9.4, 6.4)), f((14.6, 17.6)), 1.5, color);
        }
        Reverse => {
            pen.line(&[(4.0, 8.2), (20.0, 8.2)]);
            pen.line(&[(8.0, 4.2), (4.0, 8.2), (8.0, 12.2)]);
            pen.dot(7.0, 17.6, 2.4);
            pen.circle(16.6, 17.6, 2.2);
        }
        Audio => {
            pen.line(&[(9.8, 17.5), (9.8, 6.2), (19.3, 4.2), (19.3, 15.4)]);
            pen.dot(7.2, 17.5, 3.2);
            pen.dot(16.7, 15.4, 3.2);
        }
        Blend => {
            pen.disc(9.2, 12.0, 5.8);
            pen.disc(14.8, 12.0, 5.8);
            pen.circle(9.2, 12.0, 5.8);
            pen.circle(14.8, 12.0, 5.8);
        }
        Camera => {
            pen.block((3.0, 6.8), (15.4, 17.2), 2.6, pen.soft());
            pen.frame((3.0, 6.8), (15.4, 17.2), 2.6);
            pen.closed(&[(15.6, 11.0), (21.0, 7.6), (21.0, 16.4), (15.6, 13.0)]);
        }
        Check => pen.line(&[(4.8, 12.6), (9.8, 17.6), (19.4, 7.0)]),
        ChevronDown => pen.line(&[(5.5, 9.0), (12.0, 15.5), (18.5, 9.0)]),
        ChevronLeft => pen.line(&[(15.0, 5.5), (8.5, 12.0), (15.0, 18.5)]),
        ChevronRight => pen.line(&[(9.0, 5.5), (15.5, 12.0), (9.0, 18.5)]),
        Clone | Duplicate => {
            pen.line(&[(5.0, 15.6), (4.0, 14.6), (4.0, 5.4), (5.4, 4.0), (14.6, 4.0), (15.6, 5.0)]);
            pen.block((8.2, 8.2), (20.4, 20.4), 2.8, pen.soft());
            pen.frame((8.2, 8.2), (20.4, 20.4), 2.8);
            if icon == Duplicate {
                pen.line(&[(14.3, 11.4), (14.3, 17.2)]);
                pen.line(&[(11.4, 14.3), (17.2, 14.3)]);
            }
        }
        Close => {
            pen.line(&[(6.0, 6.0), (18.0, 18.0)]);
            pen.line(&[(18.0, 6.0), (6.0, 18.0)]);
        }
        Comp => {
            pen.line(&[(7.6, 4.0), (18.6, 4.0), (20.0, 5.4), (20.0, 16.4)]);
            pen.block((3.8, 7.8), (16.2, 20.2), 2.6, pen.soft());
            pen.frame((3.8, 7.8), (16.2, 20.2), 2.6);
        }
        Cube => {
            pen.fill(&[(4.0, 7.6), (12.0, 12.0), (12.0, 21.0), (4.0, 16.4)], pen.soft());
            pen.closed(&[(12.0, 3.0), (20.0, 7.6), (20.0, 16.4), (12.0, 21.0), (4.0, 16.4), (4.0, 7.6)]);
            pen.line(&[(4.4, 7.8), (12.0, 12.0), (19.6, 7.8)]);
            pen.line(&[(12.0, 12.0), (12.0, 20.6)]);
        }
        Dots => [5.0, 12.0, 19.0].iter().for_each(|y| pen.dot(12.0, *y, 1.9)),
        Download => {
            pen.line(&[(12.0, 3.6), (12.0, 14.6)]);
            pen.line(&[(7.2, 10.2), (12.0, 15.0), (16.8, 10.2)]);
            pen.line(&[(4.4, 16.0), (4.4, 20.0), (19.6, 20.0), (19.6, 16.0)]);
        }
        Ease => {
            pen.curve([(4.6, 18.6), (13.6, 18.6), (10.4, 5.4), (19.4, 5.4)]);
            pen.dot(4.6, 18.6, 2.1);
            pen.dot(19.4, 5.4, 2.1);
        }
        Ellipse => {
            pen.disc(12.0, 12.0, 8.0);
            pen.circle(12.0, 12.0, 8.0);
        }
        Eye => {
            pen.curve([(2.6, 12.0), (7.4, 4.2), (16.6, 4.2), (21.4, 12.0)]);
            pen.curve([(2.6, 12.0), (7.4, 19.8), (16.6, 19.8), (21.4, 12.0)]);
            pen.dot(12.0, 12.0, 3.0);
        }
        First | Last => {
            let side = |p: &[P]| if icon == First { p.to_vec() } else { mirror(p) };
            pen.line(&side(&[(8.0, 4.0), (4.6, 4.0), (4.6, 20.0), (8.0, 20.0)]));
            let (a, b) = if icon == First { ((9.6, 8.0), (20.4, 16.0)) } else { ((3.6, 8.0), (14.4, 16.0)) };
            pen.block(a, b, 2.0, pen.color);
        }
        Flag => {
            pen.fill(&[(6.0, 4.4), (18.6, 4.4), (15.6, 8.8), (6.0, 8.8)], pen.soft());
            pen.fill(&[(6.0, 8.8), (15.6, 8.8), (18.6, 13.2), (6.0, 13.2)], pen.soft());
            pen.line(&[(6.0, 20.6), (6.0, 4.4), (18.6, 4.4), (15.6, 8.8), (18.6, 13.2), (6.0, 13.2)]);
        }
        Folder => {
            pen.block((3.4, 9.2), (20.6, 19.0), 1.6, pen.soft());
            pen.closed(&[(3.4, 18.0), (3.4, 6.2), (4.4, 5.2), (9.4, 5.2), (11.6, 8.2), (19.6, 8.2), (20.6, 9.2), (20.6, 18.0), (19.6, 19.0), (4.4, 19.0)]);
        }
        Footage => {
            pen.frame((3.2, 5.0), (20.8, 19.0), 3.2);
            pen.fill(&[(9.6, 8.4), (15.8, 12.0), (9.6, 15.6)], color);
        }
        Fullscreen => {
            for (x, y) in [(false, false), (true, false), (false, true), (true, true)] {
                let f = |p: P| (if x { 24.0 - p.0 } else { p.0 }, if y { 24.0 - p.1 } else { p.1 });
                pen.line(&[f((4.2, 9.2)), f((4.2, 4.2)), f((9.2, 4.2))]);
            }
        }
        Fx => {
            pen.line(&[(4.2, 19.8), (12.4, 11.6)]);
            spark(16.0, 8.0, 5.4);
            spark(6.6, 6.4, 2.8);
            spark(18.8, 17.2, 2.8);
        }
        Gear => {
            for (y, x) in [(6.0, 15.5), (12.0, 8.5), (18.0, 14.0)] {
                pen.line(&[(3.8, y), (20.2, y)]);
                pen.dot(x, y, 2.7);
            }
        }
        Graph => {
            pen.line(&[(4.0, 4.0), (4.0, 20.0), (20.0, 20.0)]);
            pen.curve([(7.6, 16.4), (14.6, 16.4), (12.4, 6.4), (19.6, 6.4)]);
            pen.dot(7.6, 16.4, 2.0);
            pen.dot(19.6, 6.4, 2.0);
        }
        Grid => {
            for (x, y) in [(4.0, 4.0), (4.0, 13.4), (13.4, 13.4)] {
                pen.frame((x, y), (x + 6.6, y + 6.6), 1.8);
            }
            pen.dot(16.7, 7.3, 3.9);
        }
        Hamburger => [6.2, 12.0, 17.8].iter().for_each(|y| pen.line(&[(4.2, *y), (19.8, *y)])),
        History => {
            pen.arc(12.6, 12.0, 7.8, -150.0, 150.0);
            pen.line(&[(3.6, 5.0), (5.6, 8.6), (9.6, 7.6)]);
            pen.line(&[(12.6, 7.8), (12.6, 12.4), (15.8, 14.2)]);
        }
        Hold => {
            pen.line(&[(4.6, 18.0), (12.4, 18.0), (12.4, 6.0), (19.4, 6.0)]);
            pen.dot(4.6, 18.0, 2.1);
            pen.dot(19.4, 6.0, 2.1);
        }
        Home => {
            pen.line(&[(3.2, 11.4), (12.0, 4.0), (20.8, 11.4)]);
            pen.line(&[(5.8, 9.8), (5.8, 19.8), (18.2, 19.8), (18.2, 9.8)]);
            pen.block((9.8, 13.4), (14.2, 19.8), 0.8, pen.color);
        }
        Image => {
            pen.frame((3.2, 4.8), (20.8, 19.2), 3.2);
            pen.dot(8.4, 9.4, 1.8);
            pen.fill(&[(4.4, 17.6), (9.2, 12.8), (13.6, 17.6)], pen.soft());
            pen.line(&[(4.2, 17.4), (9.2, 12.8), (12.6, 15.8), (15.6, 13.2), (20.0, 17.0)]);
        }
        Info => {
            pen.circle(12.0, 12.0, 8.4);
            pen.line(&[(12.0, 11.4), (12.0, 16.2)]);
            pen.dot(12.0, 7.8, 1.3);
        }
        Light => {
            pen.disc(12.0, 9.6, 6.0);
            pen.arc(12.0, 9.6, 6.0, 125.0, 415.0);
            pen.line(&[(8.6, 14.6), (9.4, 17.0), (14.6, 17.0), (15.4, 14.6)]);
            pen.line(&[(10.4, 20.6), (13.6, 20.6)]);
        }
        Linear => {
            pen.line(&[(4.6, 18.6), (19.4, 5.4)]);
            pen.dot(4.6, 18.6, 2.1);
            pen.dot(19.4, 5.4, 2.1);
        }
        Link => {
            pen.disc(6.4, 6.2, 3.0);
            pen.circle(6.4, 6.2, 3.0);
            pen.circle(17.8, 17.4, 3.0);
            pen.line(&[(6.4, 9.4), (6.4, 16.0), (7.8, 17.4), (14.6, 17.4)]);
        }
        Lock => {
            pen.line(&[&[(7.8, 10.4)][..], &arc(12.0, 7.8, 4.2, 180.0, 360.0), &[(16.2, 10.4)]].concat());
            pen.block((5.2, 10.4), (18.8, 20.6), 2.6, pen.soft());
            pen.frame((5.2, 10.4), (18.8, 20.6), 2.6);
            pen.dot(12.0, 15.4, 1.5);
        }
        Mask => {
            pen.frame((3.2, 4.4), (20.8, 19.6), 3.2);
            pen.dot(12.0, 12.0, 4.6);
        }
        Minus => pen.line(&[(5.0, 12.0), (19.0, 12.0)]),
        Motion => {
            pen.disc(15.6, 12.0, 5.2);
            pen.circle(15.6, 12.0, 5.2);
            pen.line(&[(4.2, 7.4), (9.0, 7.4)]);
            pen.line(&[(2.6, 12.0), (7.2, 12.0)]);
            pen.line(&[(4.2, 16.6), (9.0, 16.6)]);
        }
        Move => {
            pen.line(&[(12.0, 3.4), (12.0, 20.6)]);
            pen.line(&[(3.4, 12.0), (20.6, 12.0)]);
            pen.line(&[(9.2, 6.0), (12.0, 3.2), (14.8, 6.0)]);
            pen.line(&[(9.2, 18.0), (12.0, 20.8), (14.8, 18.0)]);
            pen.line(&[(6.0, 9.2), (3.2, 12.0), (6.0, 14.8)]);
            pen.line(&[(18.0, 9.2), (20.8, 12.0), (18.0, 14.8)]);
        }
        NewComp => {
            pen.frame((4.0, 4.0), (20.0, 20.0), 3.2);
            pen.line(&[(12.0, 8.2), (12.0, 15.8)]);
            pen.line(&[(8.2, 12.0), (15.8, 12.0)]);
        }
        Null => {
            pen.frame((4.4, 4.4), (19.6, 19.6), 1.4);
            pen.line(&[(12.0, 8.4), (12.0, 15.6)]);
            pen.line(&[(8.4, 12.0), (15.6, 12.0)]);
        }
        Paste => {
            pen.frame((5.0, 5.2), (19.0, 20.6), 2.4);
            pen.block((8.6, 3.0), (15.4, 7.2), 1.4, pen.color);
            pen.line(&[(8.8, 12.0), (15.2, 12.0)]);
            pen.line(&[(8.8, 16.0), (13.4, 16.0)]);
        }
        Pause => {
            pen.block((6.4, 5.0), (10.4, 19.0), 1.4, color);
            pen.block((13.6, 5.0), (17.6, 19.0), 1.4, color);
        }
        Pen => {
            pen.closed(&[(12.0, 3.2), (17.0, 11.0), (14.8, 16.4), (9.2, 16.4), (7.0, 11.0)]);
            pen.line(&[(12.0, 4.4), (12.0, 10.4)]);
            pen.dot(12.0, 11.4, 1.6);
            pen.line(&[(8.4, 20.4), (15.6, 20.4)]);
        }
        Pencil => {
            pen.fill(&[(4.4, 19.6), (5.4, 15.2), (15.8, 4.8), (19.2, 8.2), (8.8, 18.6)], pen.soft());
            pen.closed(&[(4.4, 19.6), (5.4, 15.2), (15.8, 4.8), (19.2, 8.2), (8.8, 18.6)]);
            pen.line(&[(13.2, 7.4), (16.6, 10.8)]);
        }
        Play => {
            let tri = [(8.4, 5.6), (18.8, 12.0), (8.4, 18.4)];
            pen.fill(&tri, color);
            pen.closed(&tri);
        }
        Plus => {
            pen.line(&[(12.0, 4.8), (12.0, 19.2)]);
            pen.line(&[(4.8, 12.0), (19.2, 12.0)]);
        }
        Polygon => {
            pen.fill(&ring(12.0, 12.4, 8.6, 5), pen.soft());
            pen.closed(&ring(12.0, 12.4, 8.6, 5));
        }
        Rectangle => {
            pen.block((4.0, 5.6), (20.0, 18.4), 1.4, pen.soft());
            pen.frame((4.0, 5.6), (20.0, 18.4), 1.4);
        }
        Undo | Redo => {
            let side = |p: &[P]| if icon == Undo { p.to_vec() } else { mirror(p) };
            pen.line(&side(&[(8.4, 4.8), (4.0, 9.2), (8.4, 13.6)]));
            pen.line(&side(&[&[(4.4, 9.2)][..], &arc(14.8, 14.2, 5.0, -90.0, 90.0), &[(9.6, 19.2)]].concat()));
        }
        RoundedRect => {
            pen.block((4.0, 5.6), (20.0, 18.4), 5.4, pen.soft());
            pen.frame((4.0, 5.6), (20.0, 18.4), 5.4);
        }
        Search => {
            pen.circle(10.4, 10.4, 6.2);
            pen.line(&[(15.0, 15.0), (20.2, 20.2)]);
        }
        SelectAll => {
            pen.frame((4.0, 4.0), (20.0, 20.0), 3.2);
            pen.line(&[(8.0, 12.4), (11.0, 15.4), (16.2, 9.2)]);
        }
        Shape => {
            pen.disc(15.0, 9.0, 5.6);
            pen.circle(15.0, 9.0, 5.6);
            pen.block((3.6, 10.4), (13.6, 20.4), 1.8, pen.soft());
            pen.frame((3.6, 10.4), (13.6, 20.4), 1.8);
        }
        Size => {
            pen.frame((3.6, 3.6), (20.4, 20.4), 3.2);
            pen.line(&[(8.6, 15.4), (15.4, 8.6)]);
            pen.line(&[(11.4, 8.2), (15.8, 8.2), (15.8, 12.6)]);
            pen.line(&[(8.2, 11.4), (8.2, 15.8), (12.6, 15.8)]);
        }
        Solid => {
            let mut drop = cubic([(12.0, 3.0), (14.6, 7.2), (18.4, 10.6), (18.4, 14.4)]);
            drop.extend(arc(12.0, 14.4, 6.4, 0.0, 180.0));
            drop.extend(cubic([(5.6, 14.4), (5.6, 10.6), (9.4, 7.2), (12.0, 3.0)]));
            pen.fill(&arc(12.0, 14.4, 5.8, 0.0, 180.0), color);
            pen.closed(&drop);
        }
        Speaker => {
            let body = [(3.6, 9.4), (7.4, 9.4), (12.0, 5.2), (12.0, 18.8), (7.4, 14.6), (3.6, 14.6)];
            pen.block((3.6, 9.4), (7.6, 14.6), 0.0, pen.soft());
            pen.fill(&[(7.4, 9.4), (12.0, 5.2), (12.0, 18.8), (7.4, 14.6)], pen.soft());
            pen.closed(&body);
            pen.arc(12.0, 12.0, 4.0, -42.0, 42.0);
            pen.arc(12.0, 12.0, 8.0, -46.0, 46.0);
        }
        Split => {
            pen.line(&[(12.0, 3.0), (12.0, 21.0)]);
            let half = [(8.4, 7.2), (4.2, 7.2), (3.4, 8.0), (3.4, 16.0), (4.2, 16.8), (8.4, 16.8)];
            pen.block((3.4, 7.2), (8.6, 16.8), 1.0, pen.soft());
            pen.line(&half);
            pen.line(&mirror(&half));
        }
        Star => {
            let (tips, dents) = (ring(12.0, 12.6, 9.0, 10), ring(12.0, 12.6, 4.2, 10));
            let pts: Vec<P> = tips.into_iter().zip(dents).enumerate().map(|(i, (tip, dent))| if i % 2 == 0 { tip } else { dent }).collect();
            pen.fill(&pts.iter().copied().skip(1).step_by(2).collect::<Vec<_>>(), pen.soft());
            pen.closed(&pts);
        }
        StepBack | StepFwd => {
            let side = |p: &[P]| if icon == StepBack { p.to_vec() } else { mirror(p) };
            pen.line(&side(&[(6.4, 6.4), (6.4, 17.6)]));
            let tri = side(&[(17.6, 6.6), (17.6, 17.4), (10.0, 12.0)]);
            pen.fill(&tri, color);
            pen.closed(&tri);
        }
        Stopwatch => {
            pen.circle(12.0, 13.6, 7.2);
            pen.line(&[(12.0, 9.8), (12.0, 13.6), (14.6, 15.2)]);
            pen.line(&[(9.6, 3.0), (14.4, 3.0)]);
        }
        Style => {
            pen.block((8.4, 8.4), (20.6, 20.6), 3.0, pen.color.gamma_multiply(0.5));
            pen.block((3.6, 3.6), (15.8, 15.8), 3.0, pen.soft());
            pen.frame((3.6, 3.6), (15.8, 15.8), 3.0);
        }
        Trash => {
            pen.line(&[(4.2, 6.4), (19.8, 6.4)]);
            pen.line(&[(9.0, 6.0), (9.4, 3.6), (14.6, 3.6), (15.0, 6.0)]);
            pen.line(&[(6.2, 6.6), (7.2, 20.2), (16.8, 20.2), (17.8, 6.6)]);
            pen.line(&[(10.2, 10.4), (10.4, 16.4)]);
            pen.line(&[(13.8, 10.4), (13.6, 16.4)]);
        }
        Type => {
            pen.line(&[(4.8, 7.6), (4.8, 4.8), (19.2, 4.8), (19.2, 7.6)]);
            pen.line(&[(12.0, 4.8), (12.0, 19.2)]);
            pen.line(&[(9.0, 19.2), (15.0, 19.2)]);
        }
    }
}

use super::*;
use button::{BODY, Size};
use rune::{Cycle, LineCap, LoopSpec, Shape, Spring, col, el, row, text};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

fn rail(t: &Theme) -> Color {
    if t.dark { Color::WHITE.alpha(0.14) } else { Color::BLACK.alpha(0.1) }
}
fn unit(v: f32) -> f32 {
    if v.is_nan() { 0. } else { v.clamp(0., 1.) }
}
fn report(e: El, label: &str, v: f32) -> El {
    let words = format!("{}%", (v * 100.).round());
    e.role("progressbar").label(label.to_string()).range_value(v as f64, 0., 1.).a11y_value(words)
}
/// A bar as wide as its parent. `None` is for work of unknown length: a part of it keeps
/// sliding through.
pub fn bar(label: &str, value: Option<f32>, t: &Theme) -> El {
    let track = row().w_full().h(6.).radius(3.).fill(rail(t)).clip_rounded(3.);
    let fill = el().key("fill").h_full().radius(3.).fill(t.accent);
    match value.map(unit) {
        Some(v) => report(track, label, v).child(fill.w_frac(v).motion(Spring::new(0.3, 0.))),
        None => {
            let slide = LoopSpec::slide(1.5, [-1., 0.], [2.5, 0.]).essential(true);
            track.role("progressbar").label(label.to_string()).child(fill.w_frac(0.4).looping(slide))
        }
    }
}
/// The spinner: 8 spokes that light up one after the other. 32 wide, Small is 16.
pub fn spinner(size: Size, t: &Theme) -> El {
    let d = match size {
        Size::Mini => 10.,
        Size::Small => 16.,
        Size::Regular => 32.,
        Size::Large => 64.,
    };
    let (w, len) = (d * 0.125, d * 0.29);
    let ink = t.primary.alpha(if t.dark { 0.75 } else { 0.6 });
    let spoke = |i: usize| {
        let turn = Cycle {
            period: 0.8,
            phase: i as f32 / 8.,
            stops: &[(0., 0.25), (0.08, 1.), (1., 0.25)],
            still: 1.,
            fps: Cycle::DISPLAY_RATE,
        };
        el().size(w, len)
            .absolute((d - w) / 2., 0.)
            .radius(w / 2.)
            .fill(ink)
            .origin(0.5, d / 2. / len)
            .rotate(i as f32 / 8. * TAU)
            .looping(LoopSpec::cycle(turn).essential(true))
    };
    let e = el().size(d, d).pixel_snap(false).role("progressbar").label("Loading");
    e.children((0..8).map(spoke))
}
/// Points along a circle, clockwise. Angles start at the right.
fn arc(d: f32, r: f32, from: f32, sweep: f32) -> Vec<[f32; 2]> {
    let n = (sweep / TAU * 72.).ceil().max(1.) as usize;
    let at = |i: usize| (from + sweep * i as f32 / n as f32).sin_cos();
    (0..=n).map(at).map(|(y, x)| [d / 2. + r * x, d / 2. + r * y]).collect()
}
/// A ring that fills up clockwise. 32 wide, Small is 16.
pub fn ring(label: &str, value: f32, size: Size, t: &Theme) -> El {
    let (d, w) = match size {
        Size::Mini => (10., 2.),
        Size::Small => (16., 3.),
        Size::Regular => (32., 5.),
        Size::Large => (64., 9.),
    };
    let (v, r) = (unit(value), (d - w) / 2.);
    let mut shape = Shape::new().stroke_with(arc(d, r, 0., TAU), true, w, LineCap::Round, rail(t));
    if v > 0. {
        shape = shape.stroke_with(arc(d, r, -FRAC_PI_2, v * TAU), v == 1., w, LineCap::Round, t.accent);
    }
    report(el().size(d, d).shape(shape), label, v)
}

pub struct Gauge {
    label: String,
    value: f32,
    text: Option<String>,
    ends: Option<(String, String)>,
    tint: Option<Color>,
    circular: bool,
}
/// How full something is, from 0 to 1.
pub fn gauge(label: impl Into<String>, value: f32) -> Gauge {
    let value = unit(value);
    Gauge { label: label.into(), value, text: None, ends: None, tint: None, circular: false }
}
impl Gauge {
    /// The value in words, such as 62%.
    pub fn text(mut self, words: impl Into<String>) -> Self {
        self.text = Some(words.into());
        self
    }
    /// What the two ends stand for.
    pub fn ends(mut self, low: impl Into<String>, high: impl Into<String>) -> Self {
        self.ends = Some((low.into(), high.into()));
        self
    }
    pub fn tint(mut self, c: Color) -> Self {
        self.tint = Some(c);
        self
    }
    /// An open ring with a dot at the value, instead of a bar.
    pub fn circular(mut self, on: bool) -> Self {
        self.circular = on;
        self
    }
    pub fn build(self, t: &Theme) -> El {
        let tint = self.tint.unwrap_or(t.accent);
        let small = |s: String| text(s).font(font(10., 13., 400.)).color(t.secondary).a11y_hidden();
        let v = self.value;
        if self.circular {
            let (d, w) = (52., 5.);
            let (r, from, sweep) = ((d - w) / 2., PI * 0.75, PI * 1.5);
            let (y, x) = (from + sweep * v).sin_cos();
            let at = |size: f32, c: Color| {
                let (x, y) = (d / 2. + r * x - size / 2., d / 2. + r * y - size / 2.);
                el().size(size, size).absolute(x, y).radius(size / 2.).fill(c)
            };
            let shape = Shape::new().stroke_with(arc(d, r, from, sweep), false, w, LineCap::Round, tint);
            let mut e = row().size(d, d).center().pixel_snap(false).shape(shape);
            // A gap in the color of the window around the dot.
            e = e.child(at(w + 4., t.window)).child(at(w, tint));
            if let Some(words) = self.text {
                e = e.child(text(words).font(font(15., 18., 500.)).color(t.primary).a11y_hidden());
            }
            let name = row().w_full().absolute(0., d - 11.).justify_center().child(small(self.label.clone()));
            return report(e.child(name), &self.label, v);
        }
        let fill = el().key("fill").h_full().w_frac(v).radius(3.).fill(tint).motion(Spring::new(0.3, 0.));
        let track = row().grow(1.).h(6.).radius(3.).fill(rail(t)).clip_rounded(3.).child(fill);
        let line = row().w_full().gap(6.).center_y();
        let line = match self.ends {
            Some((low, high)) => line.child(small(low)).child(track).child(small(high)),
            None => line.child(track),
        };
        let name = text(self.label.clone()).font(BODY).color(t.primary).a11y_hidden();
        let mut e = col().w_full().gap(4.).child(name).child(line);
        if let Some(words) = self.text {
            e = e.child(row().w_full().justify_center().child(small(words)));
        }
        report(e, &self.label, v)
    }
}

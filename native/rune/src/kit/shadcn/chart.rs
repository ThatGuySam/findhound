use super::*;
use rune::{
    Cx, Edge, Key, KeyEvent, LineCap, LineJoin, Path, PointerEvent, Reveal, Shape, ShapeGradient, StrokeStyle, Tx, canvas, col, el, row, text,
};
use std::f32::consts::{PI, TAU};

/// What the pointer is over. Keep one per chart.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct State {
    at: Option<usize>,
    pos: [f32; 2],
    run: u32,
}
impl State {
    /// The point, bar or slice under the pointer, from 0.
    pub fn hovered(&self) -> Option<usize> {
        self.at
    }
    /// Plays the entrance again.
    pub fn replay(&mut self) {
        self.run += 1;
    }
    fn set(&mut self, at: Option<usize>, pos: [f32; 2]) -> bool {
        let same = self.at == at && (self.pos[0] - pos[0]).abs() < 1. && (self.pos[1] - pos[1]).abs() < 1.;
        if !same {
            (self.at, self.pos) = (at, pos);
        }
        !same
    }
}
/// One set of values with a name and a color, usually `t.chart[0]`.
#[derive(Clone, Debug)]
pub struct Series {
    label: String,
    color: Color,
    icon: Option<&'static Icon>,
    values: Vec<f32>,
}
pub fn series(label: impl Into<String>, color: Color, values: impl IntoIterator<Item = f32>) -> Series {
    Series { label: label.into(), color, icon: None, values: values.into_iter().collect() }
}
impl Series {
    /// Stands in for the color square in the legend and the tooltip.
    pub fn icon(mut self, i: &'static Icon) -> Self {
        self.icon = Some(i);
        self
    }
    fn at(&self, i: usize) -> f32 {
        self.values.get(i).copied().filter(|v| v.is_finite()).unwrap_or(0.)
    }
}
/// One slice of a pie or ring of a radial chart.
#[derive(Clone, Debug)]
pub struct Slice {
    label: String,
    color: Color,
    value: f32,
}
pub fn slice(label: impl Into<String>, color: Color, value: f32) -> Slice {
    Slice { label: label.into(), color, value: if value.is_finite() { value.max(0.) } else { 0. } }
}

/// The mark beside each name in a tooltip.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Indicator {
    #[default]
    Dot,
    Line,
    Dashed,
    None,
}
pub struct Entry {
    pub label: String,
    pub value: String,
    pub color: Color,
    pub icon: Option<&'static Icon>,
}
/// The tooltip's card. Charts draw it themselves; use it alone for your own drawings.
pub fn tooltip(title: Option<String>, entries: Vec<Entry>, mark: Indicator, t: &Theme) -> El {
    let style = font(12., 12., weight::REGULAR);
    // One line with a wide mark holds the title too.
    let nest = entries.len() == 1 && !matches!(mark, Indicator::Dot | Indicator::None);
    let head = |s: &String| text(s.clone()).font(font(12., if nest { 12. } else { 16. }, weight::MEDIUM)).color(t.foreground);
    let rows = entries.into_iter().map(|e| {
        let mut line = row().w_full().gap(8.);
        line = if mark == Indicator::Dot { line.center_y() } else { line.items_stretch() };
        line = match (e.icon, mark) {
            (Some(i), _) => line.child(row().center_y().child(glyph(i, 10., t.muted_foreground))),
            (_, Indicator::None) => line,
            (_, Indicator::Dot) => line.child(el().w(10.).h(10.).radius(2.).fill(e.color)),
            (_, Indicator::Line) => line.child(el().w(4.).radius(2.).fill(e.color)),
            (_, Indicator::Dashed) => line.child(
                row().w(3.).my(if nest { 2. } else { 0. }).shape_with(move |[_, h], _| {
                    let mut s = Shape::new();
                    let mut y = 0.;
                    while y < h {
                        s = s.line([1.5, y], [1.5, (y + 4.).min(h)], 3., LineCap::Butt, e.color);
                        y += 7.;
                    }
                    s
                }),
            ),
        };
        let mut names = col().gap(6.);
        if let (true, Some(s)) = (nest, &title) {
            names = names.child(head(s));
        }
        names = names.child(text(e.label).font(style).color(t.muted_foreground));
        let value = text(e.value).font(TextStyle::new(12., weight::MEDIUM).lh(12.).mono().features("'tnum' 1"));
        let side = row().grow(1.).justify_between().gap(8.).child(names).child(value.color(t.foreground));
        line.child(if nest { side.items_end() } else { side.center_y() })
    });
    let mut e = col().min_w(128.).gap(6.).px(10.).py(6.).radius(radius::LG).fill(t.background)
        .border(1., t.border.alpha(t.border.a * 0.5))
        .box_shadow(shade(20., 25., -5., 0.1)).box_shadow(shade(8., 10., -6., 0.1));
    if let (false, Some(s)) = (nest, &title) {
        e = e.child(head(s));
    }
    e.child(col().w_full().gap(6.).children(rows))
}
/// Names with their colors, centered.
pub fn legend(items: impl IntoIterator<Item = (String, Color, Option<&'static Icon>)>, t: &Theme) -> El {
    let t = *t;
    row().w_full().justify_center().center_y().flex_wrap().gap(16.).children(items.into_iter().map(move |(s, c, i)| {
        let mark = match i {
            Some(i) => glyph(i, 12., t.muted_foreground),
            None => el().w(8.).h(8.).radius(2.).fill(c),
        };
        row().center_y().gap(6.).child(mark).child(text(s).font(text_xs(weight::REGULAR)).color(t.foreground))
    }))
}
/// `1234.5` as "1,234.5".
pub fn number(v: f32) -> String {
    let whole = format!("{}", v.abs().trunc() as i64);
    let mut out = String::new();
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    let part = (v.abs().fract() * 100.).round() as i32;
    if part > 0 {
        out.push_str(format!(".{part:02}").trim_end_matches('0'));
    }
    if v < 0. { format!("-{out}") } else { out }
}

/// A wipe from one side, or the traced outline of a pie. Nothing plays when it leaves.
fn enter(how: Transition, secs: f32, e: El) -> El {
    e.transition(Transition::asymmetric(how, Transition::none()))
        .transition_motion(Curve::tween(secs, Easing::EASE), Curve::tween(0.01, Easing::LINEAR))
}
fn wipe(from: Edge) -> Transition {
    let mut w = Transition::reveal(from);
    w.insertion.reveal = Some(Reveal { edge: from, feather: 0. });
    w
}
/// A label, which waits until the shape it names has arrived.
fn late(key: String, secs: f32, e: El) -> El {
    enter(Transition::opacity(), 0.15, e.key(key).a11y_hidden()).enter_delay(secs)
}
fn say(s: impl Into<String>, c: Color) -> El {
    text(s.into()).font(text_xs(weight::REGULAR)).color(c)
}
/// A tooltip beside a point, kept inside the chart. It glides between points.
fn floating<S: 'static>(key: &str, tip: El, [x, y]: [f32; 2], [w, h]: [f32; 2], cx: &Cx<S>) -> El {
    let key = format!("{key}-tip");
    let [tw, th] = cx.layout_size(&key).unwrap_or([140., 70.]);
    let x = if x + 10. + tw > w { (x - 10. - tw).max(0.) } else { x + 10. };
    let y = if y + 10. + th > h { (y - 10. - th).max(0.) } else { y + 10. };
    tip.key(key).absolute(0., 0.).offset(x, y).offset_motion(pop_curve(0.4)).inert().a11y_hidden()
        .transition(Transition::opacity()).transition_motion(EASE, EASE)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Bar,
    Line,
    Area,
}
/// How a line gets from point to point.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Curves {
    /// Smooth.
    #[default]
    Natural,
    Linear,
    Step,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stack {
    #[default]
    None,
    Sum,
    /// Every column fills the height.
    Share,
}
pub struct Chart {
    key: String,
    kind: Kind,
    names: Vec<String>,
    series: Vec<Series>,
    size: (Option<f32>, Option<f32>),
    curves: Curves,
    stack: Stack,
    horizontal: bool,
    gradient: bool,
    dots: bool,
    labels: bool,
    grid: bool,
    x_axis: bool,
    y_axis: bool,
    legend: bool,
    cursor: bool,
    tip: bool,
    title: bool,
    mark: Indicator,
    colors: Vec<Color>,
    unit: Option<fn(f32) -> String>,
}
/// A bar, line or area chart. `names` are the points along the axis.
pub fn chart<N: Into<String>>(
    key: impl Into<String>, kind: Kind, names: impl IntoIterator<Item = N>, series: impl IntoIterator<Item = Series>,
) -> Chart {
    Chart {
        key: key.into(),
        kind,
        names: names.into_iter().map(Into::into).collect(),
        series: series.into_iter().collect(),
        size: (None, None),
        curves: Curves::Natural,
        stack: Stack::None,
        horizontal: false,
        gradient: false,
        dots: false,
        labels: false,
        grid: true,
        x_axis: true,
        y_axis: false,
        legend: false,
        cursor: false,
        tip: true,
        title: true,
        mark: Indicator::Dot,
        colors: vec![],
        unit: None,
    }
}
/// Steps that look round, as Recharts picks them.
fn ticks(lo: f32, hi: f32, count: usize) -> Vec<f32> {
    let span = (hi - lo.min(0.)).max(1e-6);
    let rough = span / (count.max(2) - 1) as f32;
    let digits = rough.log10().floor() as i32 + 1;
    let unit = 10f32.powi(digits);
    let part = if digits == 1 { 0.1 } else { 0.05 };
    let step = (rough / unit / part - 1e-4).ceil() * part * unit;
    let first = (lo.min(0.) / step).floor();
    let last = (hi / step - 1e-4).ceil().max(first + 1.);
    let last = if first < 0. { last } else { last.max((count - 1) as f32) };
    (0..=(last - first) as usize).map(|i| (first + i as f32) * step).collect()
}
/// The path through `points`, on from `path` when it already has a point.
fn trace(mut path: Path, points: &[[f32; 2]], how: Curves, start: bool) -> Path {
    let Some(&first) = points.first() else { return path };
    path = if start { path.move_to(first) } else { path.line_to(first) };
    let n = points.len() - 1;
    match how {
        Curves::Natural if n > 1 => {
            let [ax, bx] = controls(points, 0);
            let [ay, by] = controls(points, 1);
            for i in 0..n {
                path = path.cubic_to([ax[i], ay[i]], [bx[i], by[i]], points[i + 1]);
            }
            path
        }
        Curves::Step => {
            for w in points.windows(2) {
                let mid = (w[0][0] + w[1][0]) / 2.;
                path = path.line_to([mid, w[0][1]]).line_to([mid, w[1][1]]).line_to(w[1]);
            }
            path
        }
        _ => points[1..].iter().fold(path, |p, &q| p.line_to(q)),
    }
}
/// The control points of a natural cubic spline along one axis, as d3's `curveNatural`.
fn controls(points: &[[f32; 2]], axis: usize) -> [Vec<f32>; 2] {
    let x: Vec<f32> = points.iter().map(|p| p[axis]).collect();
    let n = x.len() - 1;
    let (mut a, mut b, mut r) = (vec![0.; n], vec![0.; n], vec![0.; n]);
    (b[0], r[0]) = (2., x[0] + 2. * x[1]);
    for i in 1..n - 1 {
        (a[i], b[i], r[i]) = (1., 4., 4. * x[i] + 2. * x[i + 1]);
    }
    (a[n - 1], b[n - 1], r[n - 1]) = (2., 7., 8. * x[n - 1] + x[n]);
    for i in 1..n {
        let m = a[i] / b[i - 1];
        b[i] -= m;
        r[i] -= m * r[i - 1];
    }
    a[n - 1] = r[n - 1] / b[n - 1];
    for i in (0..n - 1).rev() {
        a[i] = (r[i] - a[i + 1]) / b[i];
    }
    b[n - 1] = (x[n] + a[n - 1]) / 2.;
    for i in 0..n - 1 {
        b[i] = 2. * x[i + 1] - a[i + 1];
    }
    [a, b]
}
impl Chart {
    /// Without a size, the chart fills the width at 16 to 9.
    pub fn size(mut self, w: f32, h: f32) -> Self {
        self.size = (Some(w), Some(h));
        self
    }
    /// Fills the width at this height.
    pub fn height(mut self, h: f32) -> Self {
        self.size = (None, Some(h));
        self
    }
    pub fn curves(mut self, c: Curves) -> Self {
        self.curves = c;
        self
    }
    pub fn stack(mut self, s: Stack) -> Self {
        self.stack = s;
        self
    }
    /// Bars that grow to the right.
    pub fn horizontal(mut self, on: bool) -> Self {
        self.horizontal = on;
        self
    }
    /// Areas that fade towards the axis.
    pub fn gradient(mut self, on: bool) -> Self {
        self.gradient = on;
        self
    }
    pub fn dots(mut self, on: bool) -> Self {
        self.dots = on;
        self
    }
    /// Writes each value above its bar or point.
    pub fn labels(mut self, on: bool) -> Self {
        self.labels = on;
        self
    }
    pub fn grid(mut self, on: bool) -> Self {
        self.grid = on;
        self
    }
    pub fn x_axis(mut self, on: bool) -> Self {
        self.x_axis = on;
        self
    }
    pub fn y_axis(mut self, on: bool) -> Self {
        self.y_axis = on;
        self
    }
    pub fn legend(mut self, on: bool) -> Self {
        self.legend = on;
        self
    }
    /// Marks the hovered place with a line, or a grey band behind bars.
    pub fn cursor(mut self, on: bool) -> Self {
        self.cursor = on;
        self
    }
    pub fn tooltip(mut self, on: bool) -> Self {
        self.tip = on;
        self
    }
    pub fn indicator(mut self, m: Indicator) -> Self {
        self.mark = m;
        self
    }
    /// Leaves the point's name out of the tooltip.
    pub fn hide_title(mut self, on: bool) -> Self {
        self.title = !on;
        self
    }
    /// One color per bar, for a single series.
    pub fn colors(mut self, c: impl IntoIterator<Item = Color>) -> Self {
        self.colors = c.into_iter().collect();
        self
    }
    /// How values read in the tooltip, the labels and the axis.
    pub fn format(mut self, f: fn(f32) -> String) -> Self {
        self.unit = Some(f);
        self
    }
    /// Where each series starts and ends at point `i`.
    fn spans(&self, i: usize) -> Vec<(f32, f32)> {
        if self.stack == Stack::None {
            return self.series.iter().map(|s| (0., s.at(i))).collect();
        }
        let all: f32 = self.series.iter().map(|s| s.at(i)).sum();
        let k = if self.stack == Stack::Share && all > 0. { 1. / all } else { 1. };
        let mut sum = 0.;
        self.series.iter().map(|s| {
            let from = sum;
            sum += s.at(i) * k;
            (from, sum)
        }).collect()
    }
    /// `of` finds the [`State`] in the app.
    pub fn build<S: 'static>(
        self, state: &State, of: impl Fn(&mut S) -> &mut State + Clone + 'static, cx: &Cx<S>, t: &Theme,
    ) -> El {
        let t = *t;
        let n = self.names.len();
        let w = self.size.0.or_else(|| cx.layout_size(&self.key).map(|s| s[0])).unwrap_or(320.).max(40.);
        let h = self.size.1.unwrap_or((w * 9. / 16.).round());
        let bars = self.kind == Kind::Bar;
        let flat = self.horizontal && bars;
        let show = |v: f32| self.unit.map_or_else(|| number(v), |f| f(v));
        // The plot's edges. Lines keep 12 at the sides so that the end names fit.
        let edge = if bars { 5. } else { 12. };
        let legend_h = if self.legend { 28. } else { 0. };
        let left = if flat || self.y_axis { 40. } else { edge };
        let top = if self.labels && !flat { 24. } else { 5. };
        let under = if self.x_axis && !flat { 30. } else { 0. };
        let right = if flat && self.labels { 40. } else { edge };
        let (pw, ph) = ((w - left - right).max(1.), (h - top - under - 5. - legend_h).max(1.));
        let spans: Vec<_> = (0..n).map(|i| self.spans(i)).collect();
        let ends = || spans.iter().flatten().flat_map(|s| [s.0, s.1]);
        let (lo, hi) = (ends().fold(0., f32::min), ends().fold(0., f32::max));
        let marks = if self.stack == Stack::Share { vec![0., 0.25, 0.5, 0.75, 1.] } else {
            ticks(lo, hi, if self.y_axis { 3 } else { 5 })
        };
        let (bottom, full) = (marks[0], marks[marks.len() - 1]);
        let part = move |v: f32| (v - bottom) / (full - bottom).max(1e-6);
        let at_y = move |v: f32| top + ph * (1. - part(v));
        let band = if flat { ph } else { pw } / n.max(1) as f32;
        // The middle of point `i` along the axis.
        let mid = move |i: usize| {
            if bars {
                (if flat { top } else { left }) + band * (i as f32 + 0.5)
            } else if n > 1 {
                left + pw * i as f32 / (n - 1) as f32
            } else {
                left + pw / 2.
            }
        };
        let hot = state.at.filter(|&i| i < n);
        let run = format!("{}-{}", self.key, state.run);
        let mut art = col().w(w).h(h);

        if self.grid && !flat {
            let line = t.border.alpha(t.border.a * 0.5);
            let s = marks.iter().fold(Shape::new(), |s, &v| {
                s.line([left, at_y(v)], [left + pw, at_y(v)], 1., LineCap::Butt, line)
            });
            art = art.child(canvas(s).absolute(0., 0.).w(w).h(h).a11y_hidden());
        }
        if let (true, Some(i)) = (self.cursor, hot) {
            let e = match (bars, flat) {
                (false, _) => el().absolute(mid(i) - 0.5, top).w(1.).h(ph).fill(t.border),
                (_, true) => el().absolute(left, mid(i) - band / 2.).w(pw).h(band).fill(t.muted),
                _ => el().absolute(mid(i) - band / 2., top).w(band).h(ph).fill(t.muted),
            };
            art = art.child(e.a11y_hidden());
        }
        if bars {
            let k = if self.stack == Stack::None { self.series.len().max(1) } else { 1 };
            let mut thick = (band * 0.8 - 4. * (k as f32 - 1.)) / k as f32;
            if thick > 1. {
                thick = thick.floor();
            }
            let group = thick * k as f32 + 4. * (k as f32 - 1.);
            for (i, row_spans) in spans.iter().enumerate() {
                for (j, &(a, b)) in row_spans.iter().enumerate() {
                    let slot = if self.stack == Stack::None { j } else { 0 };
                    let side = mid(i) - group / 2. + slot as f32 * (thick + 4.);
                    let below = b < a;
                    let (r, last) = (if k > 1 { 4. } else { 8. }, self.series.len() - 1);
                    let c = self.colors.get(i).copied().unwrap_or(self.series[j].color);
                    let bar = el().fill(c).key(format!("{run}-bar-{i}-{j}"));
                    let (bar, from) = if flat {
                        let (x0, x1) = (part(a.min(b)) * pw, part(a.max(b)) * pw);
                        (bar.absolute(left + x0, side).w(x1 - x0).h(thick).radius(5.), Edge::Leading)
                    } else {
                        let (y0, y1) = (at_y(a.max(b)), at_y(a.min(b)));
                        let e = bar.absolute(side, y0).w(thick).h(y1 - y0);
                        let e = match (self.stack, j) {
                            (Stack::None, _) => e.radius(if lo < 0. { 0. } else { r }),
                            (_, _) if last == 0 => e.radius(4.),
                            (_, 0) => e.corners([0., 0., 4., 4.]),
                            (_, j) if j == last => e.corners([4., 4., 0., 0.]),
                            _ => e,
                        };
                        (e, if below { Edge::Top } else { Edge::Bottom })
                    };
                    art = art.child(enter(wipe(from), 0.4, bar.a11y_hidden()));
                    if self.labels && (self.stack == Stack::None || j == last) {
                        let s = say(show(self.series[j].at(i)), t.foreground);
                        let s = if flat {
                            s.absolute(left + part(b) * pw + 8., side + thick / 2. - 8.)
                        } else {
                            let y = if below { at_y(b) + 6. } else { at_y(b) - 24. };
                            row().justify_center().absolute(mid(i) - 30., y).w(60.).child(s)
                        };
                        art = art.child(late(format!("{run}-label-{i}-{j}"), 0.4, s));
                    }
                }
            }
        } else {
            let mut shape = Shape::new();
            let mut dots = Shape::new();
            for (j, s) in self.series.iter().enumerate() {
                let c = s.color;
                let up: Vec<_> = (0..n).map(|i| [mid(i), at_y(spans[i][j].1)]).collect();
                let line = trace(Path::new(), &up, self.curves, true);
                if self.kind == Kind::Area && n > 1 {
                    let mut low: Vec<_> = (0..n).map(|i| [mid(i), at_y(spans[i][j].0)]).collect();
                    low.reverse();
                    let base = low.iter().all(|p| p[1] == low[0][1]);
                    let how = if base { Curves::Linear } else { self.curves };
                    let shape_of = trace(line.clone(), &low, how, false).close();
                    shape = if self.gradient {
                        let (y0, y1) = up.iter().chain(&low).fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p[1]), b.max(p[1])));
                        let stops = [(0.05, c.alpha(c.a * 0.32)), (0.95, c.alpha(c.a * 0.04))];
                        shape.fill_path_gradient(&shape_of, ShapeGradient::linear([0., y0], [0., y1], stops))
                    } else {
                        shape.fill_path(&shape_of, c.alpha(c.a * 0.4))
                    };
                }
                let wide = if self.kind == Kind::Area { 1. } else { 2. };
                shape = stroked(shape, &line, wide, LineCap::Butt, LineJoin::Round, c);
                if self.dots {
                    for &p in &up {
                        dots = dots.line(p, p, 8., LineCap::Round, c);
                    }
                }
            }
            let ink = canvas(shape).key(format!("{run}-ink")).absolute(0., 0.).w(w).h(h).a11y_hidden();
            art = art.child(enter(wipe(Edge::Leading), 1.5, ink));
            if self.dots {
                let e = canvas(dots).key(format!("{run}-dots")).absolute(0., 0.).w(w).h(h).a11y_hidden();
                art = art.child(enter(wipe(Edge::Leading), 1.5, e));
            }
            for (j, s) in self.series.iter().enumerate() {
                if let Some(i) = hot {
                    let r = if self.dots { 6. } else { 4. };
                    let y = at_y(spans[i][j].1);
                    let dot = el().absolute(mid(i) - r, y - r).w(r * 2.).h(r * 2.).radius(radius::FULL).fill(s.color);
                    art = art.child(dot.a11y_hidden());
                }
                if self.labels {
                    for (i, row_spans) in spans.iter().enumerate() {
                        let s = say(show(s.at(i)), t.foreground);
                        let at = row().justify_center().absolute(mid(i) - 30., at_y(row_spans[j].1) - 26.).w(60.);
                        art = art.child(late(format!("{run}-label-{i}-{j}"), 1.5, at.child(s)));
                    }
                }
            }
        }
        let quiet = t.muted_foreground;
        if flat {
            for (i, s) in self.names.iter().enumerate() {
                let s: String = s.chars().take(3).collect();
                art = art.child(row().justify_end().absolute(0., mid(i) - 8.).w(left - 10.).child(say(s, quiet)));
            }
        } else if self.x_axis {
            // Skips names that would touch.
            let wide = self.names.iter().map(|s| s.chars().count()).max().unwrap_or(1) as f32 * 6.5 + 8.;
            let gap = if bars { band } else { pw / (n.max(2) - 1) as f32 };
            let every = (wide / gap).ceil().max(1.) as usize;
            let y = h - legend_h - 5. - under + if bars { 10. } else { 8. };
            for (i, s) in self.names.iter().enumerate().step_by(every) {
                art = art.child(row().justify_center().absolute(mid(i) - 40., y).w(80.).child(say(s.clone(), quiet)));
            }
        }
        if self.y_axis && !flat {
            for &v in &marks {
                let s = if self.stack == Stack::Share { format!("{}%", (v * 100.).round()) } else { show(v) };
                art = art.child(row().justify_end().absolute(0., at_y(v) - 8.).w(left - 8.).child(say(s, quiet)));
            }
        }
        if self.legend {
            let all = self.series.iter().map(|s| (s.label.clone(), s.color, s.icon));
            art = art.child(legend(all, &t).pin(Some(0.), None, Some(0.), Some(0.)));
        }
        if let (true, Some(i)) = (self.tip, hot) {
            let all = self.series.iter().map(|s| {
                let color = if self.series.len() == 1 { self.colors.get(i).copied().unwrap_or(s.color) } else { s.color };
                Entry { label: s.label.clone(), value: show(s.at(i)), color, icon: s.icon }
            });
            let tip = tooltip(self.title.then(|| self.names[i].clone()), all.collect(), self.mark, &t);
            let at = if flat { [state.pos[0], mid(i)] } else { [mid(i), state.pos[1]] };
            art = art.child(floating(&self.key, tip, at, [w, h], cx));
        }
        let near = move |x: f32, y: f32| {
            let (v, from) = if flat { (y, top) } else { (x, left) };
            let i = if bars { ((v - from) / band).floor() } else { ((v - from) / (pw / (n.max(2) - 1) as f32)).round() };
            let inside = n > 0 && x >= left - 12. && x <= left + pw + 12. && y >= top - 5. && y <= top + ph + under;
            inside.then(|| i.clamp(0., n as f32 - 1.) as usize)
        };
        let said = hot.map(|i| {
            let all: Vec<_> = self.series.iter().map(|s| format!("{} {}", s.label, show(s.at(i)))).collect();
            format!("{}: {}", self.names[i], all.join(", "))
        });
        let names = self.series.iter().map(|s| s.label.as_str()).collect::<Vec<_>>().join(" and ");
        let middle = [w / 2., h / 3.];
        let e = watch(art, n, middle, near, of, &t).label(format!("Chart of {names}"));
        let e = if let Some(s) = said { e.a11y_value(s) } else { e };
        outer(self.key, e, self.size.0)
    }
}
/// Fills the width unless the chart has a fixed one.
fn outer(key: String, e: El, fixed: Option<f32>) -> El {
    let e = e.key(format!("{key}-plot"));
    let o = col().key(key).min_w(0.).child(e);
    if let Some(w) = fixed { o.w(w) } else { o.w_full() }
}
/// Follows the pointer, and the arrow keys once the chart has focus.
fn watch<S: 'static>(
    e: El, n: usize, middle: [f32; 2], near: impl Fn(f32, f32) -> Option<usize> + 'static,
    of: impl Fn(&mut S) -> &mut State + Clone + 'static, t: &Theme,
) -> El {
    let (out, keys, blur) = (of.clone(), of.clone(), of.clone());
    focus_ring(e.radius(radius::MD), t)
        .on_pointer_move_local(move |s: &mut S, p: PointerEvent, tx| {
            let at = near(p.x, p.y);
            if !of(s).set(at, [p.x, p.y]) {
                tx.live_only();
            }
        })
        .on_hover_change(move |s: &mut S, on, _| if !on { out(s).at = None })
        .role("img")
        .keyboard_focus_only()
        .focusable(true)
        .on_focus_change(move |s: &mut S, on, _| if !on { blur(s).at = None })
        .on_key(move |s: &mut S, k: &KeyEvent, _: &mut Tx| {
            let st = keys(s);
            let last = n.saturating_sub(1);
            st.at = match (&k.key, st.at) {
                (Key::Right, at) => Some(at.map_or(0, |i| (i + 1).min(last))),
                (Key::Left, at) => Some(at.map_or(last, |i| i.saturating_sub(1))),
                (Key::Escape, Some(_)) => None,
                _ => return false,
            };
            st.pos = middle;
            n > 0
        })
}

/// A point on a circle, with angles that grow counterclockwise from the right.
fn polar([cx, cy]: [f32; 2], r: f32, angle: f32) -> [f32; 2] {
    [cx + r * angle.cos(), cy - r * angle.sin()]
}
/// A line with filled corners.
fn stroked(s: Shape, path: &Path, w: f32, cap: LineCap, join: LineJoin, ink: Color) -> Shape {
    s.stroke_path_styled(path, w, &StrokeStyle::default().with_cap(cap).with_join(join), ink)
}
/// A thick arc, which a trace can draw from its start to its end.
fn ring(s: Shape, c: [f32; 2], inner: f32, outer: f32, from: f32, to: f32, cap: LineCap, ink: Color) -> Shape {
    if (to - from).abs() < 1e-4 {
        return s;
    }
    let n = ((to - from).abs() / TAU * 120.).ceil().max(2.) as usize;
    let r = (inner + outer) / 2.;
    let mut all: Vec<_> = (0..=n).map(|i| polar(c, r, from + (to - from) * i as f32 / n as f32)).collect();
    // A short straight step along the tangent makes each cut end point at the center.
    let step = 0.5f32.min(r * (to - from).abs() / n as f32 / 3.) * (to - from).signum();
    let along = |a: f32, d: f32| {
        let [x, y] = polar(c, r, a);
        [x - a.sin() * d, y - a.cos() * d]
    };
    all.insert(1, along(from, step));
    all.insert(all.len() - 1, along(to, -step));
    let path = all[1..].iter().fold(Path::new().move_to(all[0]), |p, &q| p.line_to(q));
    stroked(s, &path, outer - inner, cap, LineJoin::Miter, ink)
}
fn angle_of([cx, cy]: [f32; 2], x: f32, y: f32) -> (f32, f32) {
    let (dx, dy) = (x - cx, cy - y);
    (dx.hypot(dy), dy.atan2(dx).rem_euclid(TAU))
}
/// Big and small text in the middle of a ring.
fn middle(big: &str, small: &str, size: f32, t: &Theme) -> El {
    col().items_center().gap(2.)
        .child(text(big).font(TextStyle::new(size, 700.).lh(size * 1.1)).color(t.foreground))
        .child(say(small, t.muted_foreground))
}

pub struct Pie {
    key: String,
    slices: Vec<Slice>,
    size: f32,
    inner: f32,
    gaps: bool,
    labels: bool,
    legend: bool,
    active: bool,
    picked: Option<usize>,
    center: Option<(String, String)>,
    mark: Indicator,
}
/// A pie, or a donut with [`Pie::donut`].
pub fn pie(key: impl Into<String>, slices: impl IntoIterator<Item = Slice>) -> Pie {
    Pie {
        key: key.into(),
        slices: slices.into_iter().collect(),
        size: 250.,
        inner: 0.,
        gaps: false,
        labels: false,
        legend: false,
        active: false,
        picked: None,
        center: None,
        mark: Indicator::Dot,
    }
}
impl Pie {
    pub fn size(mut self, s: f32) -> Self {
        self.size = s;
        self
    }
    /// A hole with this radius, 60 in most charts.
    pub fn donut(mut self, r: f32) -> Self {
        self.inner = r;
        self
    }
    /// Lines in the background color between the slices.
    pub fn gaps(mut self, on: bool) -> Self {
        self.gaps = on;
        self
    }
    /// Writes each value outside its slice.
    pub fn labels(mut self, on: bool) -> Self {
        self.labels = on;
        self
    }
    pub fn legend(mut self, on: bool) -> Self {
        self.legend = on;
        self
    }
    /// The slice under the pointer grows.
    pub fn grow_hovered(mut self, on: bool) -> Self {
        self.active = on;
        self
    }
    /// A slice that stays grown.
    pub fn picked(mut self, i: usize) -> Self {
        self.picked = Some(i);
        self
    }
    /// Text in the hole, such as the total.
    pub fn center(mut self, big: impl Into<String>, small: impl Into<String>) -> Self {
        self.center = Some((big.into(), small.into()));
        self
    }
    pub fn indicator(mut self, m: Indicator) -> Self {
        self.mark = m;
        self
    }
    pub fn build<S: 'static>(
        self, state: &State, of: impl Fn(&mut S) -> &mut State + Clone + 'static, cx: &Cx<S>, t: &Theme,
    ) -> El {
        let size = self.size;
        let rows = self.slices.len().div_ceil(4) as f32;
        let high = size + if self.legend { rows * 24. - 8. } else { 0. };
        let c = [size / 2., size / 2.];
        // Recharts uses 80% of the room inside a margin of 5.
        let outer_r = (size - 10.) / 2. * 0.8;
        let inner = self.inner.min(outer_r - 2.);
        let all: f32 = self.slices.iter().map(|s| s.value).sum::<f32>().max(1e-6);
        let mut from = 0.;
        let arcs: Vec<(f32, f32)> = self.slices.iter().map(|s| {
            let a = from;
            from += s.value / all * TAU;
            (a, from)
        }).collect();
        let hot = state.at.filter(|&i| i < arcs.len());
        let grown = if self.active && hot.is_some() { hot } else { self.picked };
        let mut s = Shape::new();
        for (x, &(a, b)) in self.slices.iter().zip(&arcs) {
            s = ring(s, c, inner, outer_r, a, b, LineCap::Butt, x.color);
        }
        let run = format!("{}-{}", self.key, state.run);
        let pie = canvas(s).key(format!("{run}-pie")).absolute(0., 0.).w(size).h(size).a11y_hidden();
        let mut art = col().w(size).h(high).child(enter(Transition::draw(), 1.5, pie));
        let mut over = Shape::new();
        if let Some(i) = grown.filter(|&i| i < arcs.len()) {
            over = ring(over, c, inner, outer_r + 10., arcs[i].0, arcs[i].1, LineCap::Butt, self.slices[i].color);
        }
        if self.gaps && arcs.len() > 1 {
            for &(a, _) in &arcs {
                let (p, q) = (polar(c, (inner - 2.).max(0.), a), polar(c, outer_r + 12., a));
                over = over.line(p, q, 5., LineCap::Butt, t.background);
            }
        }
        if !over.is_empty() {
            art = art.child(canvas(over).absolute(0., 0.).w(size).h(size).a11y_hidden());
        }
        if self.labels {
            let mut lines = Shape::new();
            for (x, &(a, b)) in self.slices.iter().zip(&arcs) {
                let m = (a + b) / 2.;
                let (p, q) = (polar(c, outer_r, m), polar(c, outer_r + 14., m));
                lines = lines.line(p, q, 1., LineCap::Butt, x.color);
                let (left, e) = (q[0] < c[0], say(number(x.value), t.foreground));
                let lane = row().w(44.).absolute(if left { q[0] - 46. } else { q[0] + 2. }, q[1] - 8.);
                let lane = if left { lane.justify_end() } else { lane };
                art = art.child(late(format!("{run}-label-{}", x.label), 1.5, lane.child(e)));
            }
            art = art.child(late(format!("{run}-lines"), 1.5, canvas(lines).absolute(0., 0.).w(size).h(size)));
        }
        if let Some((big, small)) = &self.center {
            art = art.child(col().absolute(0., 0.).w(size).h(size).center().child(middle(big, small, 30., t)).inert());
        }
        if self.legend {
            // Four to a row, each in a quarter of the width.
            let lines = self.slices.chunks(4).map(|part| {
                row().w_full().justify_center().children(part.iter().map(|s| {
                    row().w_frac(0.25).child(legend([(s.label.clone(), s.color, None)], t))
                }))
            });
            art = art.child(col().gap(8.).children(lines).pin(Some(0.), None, Some(0.), Some(0.)));
        }
        if let Some(i) = hot {
            let s = &self.slices[i];
            let e = Entry { label: s.label.clone(), value: number(s.value), color: s.color, icon: None };
            let p = polar(c, (inner + outer_r) / 2., (arcs[i].0 + arcs[i].1) / 2.);
            art = art.child(floating(&self.key, tooltip(None, vec![e], self.mark, t), p, [size, size], cx));
        }
        let n = arcs.len();
        let near = move |x: f32, y: f32| {
            let (r, a) = angle_of(c, x, y);
            (r >= inner && r <= outer_r + 10.).then(|| arcs.iter().position(|&(f, to)| a >= f && a < to)).flatten()
        };
        let names = self.slices.iter().map(|s| format!("{} {}", s.label, number(s.value))).collect::<Vec<_>>();
        let e = watch(art, n, c, near, of, t).label(format!("Pie chart: {}", names.join(", ")));
        outer(self.key, e, Some(size))
    }
}

/// The lines behind a radar chart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Web {
    #[default]
    Polygon,
    Circle,
    None,
}
pub struct Radar {
    key: String,
    names: Vec<String>,
    series: Vec<Series>,
    size: f32,
    web: Web,
    spokes: bool,
    filled_web: bool,
    dots: bool,
    lines: bool,
    legend: bool,
    mark: Indicator,
}
/// Values around a center, one spoke per name.
pub fn radar<N: Into<String>>(
    key: impl Into<String>, names: impl IntoIterator<Item = N>, series: impl IntoIterator<Item = Series>,
) -> Radar {
    Radar {
        key: key.into(),
        names: names.into_iter().map(Into::into).collect(),
        series: series.into_iter().collect(),
        size: 250.,
        web: Web::Polygon,
        spokes: true,
        filled_web: false,
        dots: false,
        lines: false,
        legend: false,
        mark: Indicator::Line,
    }
}
impl Radar {
    pub fn size(mut self, s: f32) -> Self {
        self.size = s;
        self
    }
    pub fn web(mut self, w: Web) -> Self {
        self.web = w;
        self
    }
    pub fn spokes(mut self, on: bool) -> Self {
        self.spokes = on;
        self
    }
    /// Tints the web with the first series' color.
    pub fn filled_web(mut self, on: bool) -> Self {
        self.filled_web = on;
        self
    }
    pub fn dots(mut self, on: bool) -> Self {
        self.dots = on;
        self
    }
    /// Outlines without a fill.
    pub fn lines_only(mut self, on: bool) -> Self {
        self.lines = on;
        self
    }
    pub fn legend(mut self, on: bool) -> Self {
        self.legend = on;
        self
    }
    pub fn indicator(mut self, m: Indicator) -> Self {
        self.mark = m;
        self
    }
    pub fn build<S: 'static>(
        self, state: &State, of: impl Fn(&mut S) -> &mut State + Clone + 'static, cx: &Cx<S>, t: &Theme,
    ) -> El {
        let (size, n) = (self.size, self.names.len());
        let high = size + if self.legend { 28. } else { 0. };
        let c = [size / 2., size / 2.];
        let out = (size - 10.) / 2. * 0.8;
        let hi = self.series.iter().flat_map(|s| s.values.iter().copied()).fold(0., f32::max);
        let marks = ticks(0., hi, 5);
        let full = marks[marks.len() - 1];
        // The first name is at the top and the rest follow clockwise.
        let at = move |i: usize| PI / 2. - TAU * i as f32 / n.max(1) as f32;
        let web = |r: f32| -> Path {
            match self.web {
                Web::Circle => Path::arc(c, r, 0., TAU).close(),
                _ => (0..n).fold(Path::new(), |p, i| {
                    let q = polar(c, r, at(i));
                    if i == 0 { p.move_to(q) } else { p.line_to(q) }
                }).close(),
            }
        };
        let mut grid = Shape::new();
        if self.filled_web && let Some(s) = self.series.first() {
            grid = grid.fill_path(&web(out), s.color.alpha(0.2));
        }
        if self.web != Web::None {
            for &v in &marks[1..] {
                grid = grid.stroke_path(&web(out * v / full), 1., LineCap::Butt, t.border);
            }
            if self.spokes {
                for i in 0..n {
                    grid = grid.line(c, polar(c, out, at(i)), 1., LineCap::Butt, t.border);
                }
            }
        }
        let hot = state.at.filter(|&i| i < n);
        let mut shape = Shape::new();
        for s in &self.series {
            let all: Vec<_> = (0..n).map(|i| polar(c, out * (s.at(i) / full).clamp(0., 1.), at(i))).collect();
            let path = trace(Path::new(), &all, Curves::Linear, true).close();
            if !self.lines {
                shape = shape.fill_path(&path, s.color.alpha(0.6));
            }
            if self.lines {
                shape = shape.stroke_path(&path, 2., LineCap::Round, s.color);
            }
            if self.dots {
                shape = all.iter().fold(shape, |x, &p| x.line(p, p, 8., LineCap::Round, s.color));
            }
            if let Some(i) = hot {
                shape = shape.line(all[i], all[i], 8., LineCap::Round, s.color);
            }
        }
        let run = format!("{}-{}", self.key, state.run);
        let whole = |s: Shape| canvas(s).absolute(0., 0.).w(size).h(size).a11y_hidden();
        let from = Transition::scale(0.5).allow_small_scale();
        let mut art = col().w(size).h(high).child(whole(grid))
            .child(enter(from, 1.5, whole(shape).key(format!("{run}-web"))));
        for (i, s) in self.names.iter().enumerate() {
            let p = polar(c, out + 12., at(i));
            let lane = row().w(80.);
            let lane = match at(i).cos() {
                x if x > 0.01 => lane.absolute(p[0], p[1] - 8.),
                x if x < -0.01 => lane.justify_end().absolute(p[0] - 80., p[1] - 8.),
                _ => lane.justify_center().absolute(p[0] - 40., p[1] - 8.),
            };
            art = art.child(lane.child(say(s.clone(), t.muted_foreground)));
        }
        if self.legend {
            let all = self.series.iter().map(|s| (s.label.clone(), s.color, s.icon));
            art = art.child(legend(all, t).pin(Some(0.), None, Some(0.), Some(0.)));
        }
        if let Some(i) = hot {
            let all = self.series.iter().map(|s| {
                Entry { label: s.label.clone(), value: number(s.at(i)), color: s.color, icon: s.icon }
            });
            let tip = tooltip(Some(self.names[i].clone()), all.collect(), self.mark, t);
            art = art.child(floating(&self.key, tip, polar(c, out, at(i)), [size, size], cx));
        }
        let near = move |x: f32, y: f32| {
            let (r, a) = angle_of(c, x, y);
            let i = ((PI / 2. - a).rem_euclid(TAU) / TAU * n as f32).round() as usize;
            (n > 0 && r <= out + 8.).then(|| i % n)
        };
        let names = self.series.iter().map(|s| s.label.as_str()).collect::<Vec<_>>().join(" and ");
        let e = watch(art, n, c, near, of, t).label(format!("Radar chart of {names}"));
        outer(self.key, e, Some(size))
    }
}

pub struct Radial {
    key: String,
    slices: Vec<Slice>,
    size: f32,
    radii: (f32, f32),
    arc: (f32, f32),
    track: bool,
    web: bool,
    stacked: bool,
    round: bool,
    center: Option<(String, String)>,
}
/// Bars bent into rings. The longest ring goes the whole way round.
pub fn radial(key: impl Into<String>, slices: impl IntoIterator<Item = Slice>) -> Radial {
    Radial {
        key: key.into(),
        slices: slices.into_iter().collect(),
        size: 250.,
        radii: (30., 110.),
        arc: (0., 360.),
        track: true,
        web: false,
        stacked: false,
        round: false,
        center: None,
    }
}
impl Radial {
    pub fn size(mut self, s: f32) -> Self {
        self.size = s;
        self
    }
    pub fn radii(mut self, inner: f32, outer: f32) -> Self {
        self.radii = (inner, outer);
        self
    }
    /// Start and end in degrees, counterclockwise from the right.
    pub fn arc(mut self, from: f32, to: f32) -> Self {
        self.arc = (from, to);
        self
    }
    /// Grey rings behind the values.
    pub fn track(mut self, on: bool) -> Self {
        self.track = on;
        self
    }
    /// Thin circles behind the values, in place of the grey rings.
    pub fn web(mut self, on: bool) -> Self {
        self.web = on;
        self
    }
    /// All values in one ring.
    pub fn stacked(mut self, on: bool) -> Self {
        self.stacked = on;
        self
    }
    pub fn rounded(mut self, on: bool) -> Self {
        self.round = on;
        self
    }
    pub fn center(mut self, big: impl Into<String>, small: impl Into<String>) -> Self {
        self.center = Some((big.into(), small.into()));
        self
    }
    pub fn build<S: 'static>(
        self, state: &State, of: impl Fn(&mut S) -> &mut State + Clone + 'static, cx: &Cx<S>, t: &Theme,
    ) -> El {
        let size = self.size;
        let c = [size / 2., size / 2.];
        let (from, to) = (self.arc.0.to_radians(), self.arc.1.to_radians());
        let count = if self.stacked { 1 } else { self.slices.len().max(1) };
        let band = (self.radii.1 - self.radii.0) / count as f32;
        let thick = band * 0.8;
        let sum: f32 = self.slices.iter().map(|s| s.value).sum();
        let most = if self.stacked { sum } else { self.slices.iter().map(|s| s.value).fold(0., f32::max) }.max(1e-6);
        let mut run_to = from;
        // Inner and outer edge, start and end.
        let bars: Vec<[f32; 4]> = self.slices.iter().enumerate().map(|(i, s)| {
            let k = if self.stacked { 0 } else { i };
            let a = self.radii.0 + band * k as f32 + band * 0.1;
            let begin = if self.stacked { run_to } else { from };
            let end = begin + (to - from) * s.value / most;
            run_to = end;
            [a, a + thick, begin, end]
        }).collect();
        let whole = |s: Shape| canvas(s).absolute(0., 0.).w(size).h(size).a11y_hidden();
        let mut back = Shape::new();
        if self.web {
            for i in 0..=count {
                let r = self.radii.0 + band * i as f32;
                back = back.stroke_path(&Path::arc(c, r, 0., TAU).close(), 1., LineCap::Butt, t.border);
            }
            for i in 0..8 {
                let a = TAU * i as f32 / 8.;
                back = back.line(c, polar(c, self.radii.1, a), 1., LineCap::Butt, t.border);
            }
        } else if self.track && self.round && !self.stacked {
            back = ring(back, c, self.radii.0, self.radii.1, 0., TAU, LineCap::Butt, t.muted);
        } else if self.track && !self.stacked {
            for b in &bars {
                back = ring(back, c, b[0], b[1], from, to, LineCap::Butt, t.muted);
            }
        }
        let mut art = col().w(size).h(size).child(whole(back));
        let run = format!("{}-{}", self.key, state.run);
        for (i, (s, b)) in self.slices.iter().zip(&bars).enumerate() {
            let (cap, trim) = if self.round {
                // Round ends stay inside the value's own length.
                (LineCap::Round, (thick / 2. / b[1]).copysign(b[3] - b[2]))
            } else {
                (LineCap::Butt, 0.)
            };
            let shape = ring(Shape::new(), c, b[0], b[1], b[2] + trim, b[3] - trim, cap, s.color);
            art = art.child(enter(Transition::draw(), 1.5, whole(shape).key(format!("{run}-ring-{i}"))));
        }
        if let Some((big, small)) = &self.center {
            let (size_big, drop) = if self.stacked { (24., -14.) } else { (36., 0.) };
            let e = col().absolute(0., drop).w(size).h(size).center().child(middle(big, small, size_big, t));
            art = art.child(e.inert());
        }
        let hot = state.at.filter(|&i| i < bars.len());
        if let Some(i) = hot {
            let s = &self.slices[i];
            let e = Entry { label: s.label.clone(), value: number(s.value), color: s.color, icon: None };
            let b = bars[i];
            let p = polar(c, (b[0] + b[1]) / 2., (b[2] + b[3]) / 2.);
            art = art.child(floating(&self.key, tooltip(None, vec![e], Indicator::Dot, t), p, [size, size], cx));
        }
        let n = bars.len();
        let near = move |x: f32, y: f32| {
            let (r, a) = angle_of(c, x, y);
            bars.iter().position(|b| {
                let (lo, hi) = (b[2].min(b[3]), b[2].max(b[3]));
                r >= b[0] - 2. && r <= b[1] + 2. && (-1..=2).any(|k| (lo..=hi).contains(&(a + TAU * k as f32)))
            })
        };
        let names = self.slices.iter().map(|s| format!("{} {}", s.label, number(s.value))).collect::<Vec<_>>();
        let e = watch(art, n, c, near, of, t).label(format!("Radial chart: {}", names.join(", ")));
        outer(self.key, e, Some(size))
    }
}

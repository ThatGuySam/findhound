//! Where everything in a chart goes, and painting it. Places count from the chart's corner.
use super::*;
use gpui::{
    Background, Bounds, ContentMask, Corners, FontWeight, PathBuilder, TextAlign, TextRun, fill,
    linear_color_stop, linear_gradient,
};
use std::f32::consts::{PI, TAU};

type Spot = (f32, f32);

/// The result of measuring, which also finds the value under the pointer.
pub struct Plan {
    pub size: Size<Pixels>,
    /// Left, top, width and height of the part without axes.
    plot: (f32, f32, f32, f32),
    low: f32,
    high: f32,
    ticks: Vec<f32>,
    center: Spot,
    radius: f32,
    /// Where a pie or radial chart starts and ends, as angles on screen.
    arc: (f32, f32),
}

/// Round numbers from below the lowest to above the highest value.
fn ticks(low: f32, high: f32) -> Vec<f32> {
    let (low, high) = (low.min(0.), high.max(0.));
    let range = if high > low { high - low } else { 1. };
    let rough = range / 4.;
    let power = 10f32.powf(rough.log10().floor());
    let steps = [1., 2., 2.5, 5., 10.].map(|n| n * power);
    let step = steps.into_iter().find(|s| *s >= rough * 0.999);
    let step = step.unwrap_or(rough);
    let from = (low / step + 0.001).floor() as i32;
    let to = ((low + range) / step - 0.001).ceil() as i32;
    (from..=to).map(|n| n as f32 * step).collect()
}

/// Where a part of a bar, area or ring starts and ends, on top of the series below it.
fn span(spec: &Spec, shown: &[Vec<f32>], s: usize, i: usize) -> (f32, f32) {
    let value = shown[s][i];
    if !spec.stacked {
        return (0., value);
    }
    let same = |v: &f32| (*v < 0.) == (value < 0.);
    let below: f32 = shown[..s].iter().map(|v| v[i]).filter(same).sum();
    if spec.expand {
        let all: f32 = shown.iter().map(|v| v[i].abs()).sum();
        let all = if all > 0. { all } else { 1. };
        return (below / all, (below + value) / all);
    }
    (below, below + value)
}

/// The lowest and highest value of the scale, and its lines.
pub fn range(spec: &Spec, values: &[Vec<f32>]) -> (f32, f32, Vec<f32>) {
    let count = spec.labels.len();
    let mut low = 0f32;
    let mut high = 0f32;
    for s in 0..values.len() {
        for i in 0..count {
            let (a, b) = span(spec, values, s, i);
            low = low.min(a).min(b);
            high = high.max(a).max(b);
        }
    }
    let full = spec.max.unwrap_or(high);
    let mut marks = if spec.expand {
        vec![0., 0.25, 0.5, 0.75, 1.]
    } else if spec.kind == ChartKind::Radar {
        // The highest value is on the edge.
        [0., 0.25, 0.5, 0.75, 1.].map(|n| n * full).to_vec()
    } else {
        ticks(low, full)
    };
    if let Some(max) = spec.max {
        marks.retain(|m| *m <= max);
    }
    if spec.kind != ChartKind::Radial {
        low = marks.first().copied().unwrap_or(0.);
        high = spec.max.or(marks.last().copied()).unwrap_or(1.);
    } else {
        high = full;
    }
    if high <= low {
        high = low + 1.;
    }
    (low, high, marks)
}

impl Plan {
    pub fn new(
        spec: &Spec,
        range: (f32, f32, Vec<f32>),
        room: Size<Pixels>,
        t: &Theme,
        window: &mut Window,
    ) -> Self {
        let (w, h) = (f32::from(room.width), f32::from(room.height));
        let (low, high, mut marks) = range;
        // On the way to a new scale, some of its lines are still outside.
        let near = (high - low) * 0.001;
        marks.retain(|m| *m >= low - near && *m <= high + near);

        let mut widest = |texts: Vec<String>| {
            let widths = texts.into_iter().map(|text| {
                let line = shape(
                    text.into(),
                    t.text.xs.size,
                    FontWeight::NORMAL,
                    black(),
                    t,
                    window,
                );
                f32::from(line.width())
            });
            widths.fold(0f32, f32::max)
        };
        // shadcn starts on the right and goes against the clock, macOS at the top and with it.
        let arc = spec.arc.unwrap_or(t.pick((90., -270.), (0., 360.)));
        let arc = (-arc.0.to_radians(), -arc.1.to_radians());
        let line = f32::from(t.text.xs.line);
        let names = || {
            spec.labels
                .iter()
                .map(|l| l.to_string())
                .collect::<Vec<_>>()
        };
        let scale = || {
            marks
                .iter()
                .map(|m| scale_text(spec, *m))
                .collect::<Vec<_>>()
        };
        let (mut left, mut right, mut top, mut bottom) = (0., 0., 1., 1.);
        if spec.kind.polar() {
            // Room for the names or values around it.
            let text = match spec.kind {
                ChartKind::Radar if spec.names => widest(names()),
                ChartKind::Pie if spec.values => 24.,
                _ => 0.,
            };
            let lift = if spec.lift { 8. } else { 0. };
            let sides = (w / 2. - text - 10.).min(h / 2. - line - 8.);
            let (center, radius) = if spec.half() {
                let radius = (w / 2. - text.max(4.)).min(h - 12. - text);
                ((w / 2., h - 8.), radius - lift)
            } else {
                let radius = if text > 0. { sides } else { w.min(h) / 2. - 4. };
                ((w / 2., h / 2.), radius - lift)
            };
            return Self {
                size: room,
                plot: (0., 0., w, h),
                low,
                high,
                ticks: marks,
                center,
                radius: radius.max(1.),
                arc,
            };
        }
        if spec.horizontal {
            if spec.names {
                left = widest(names()) + 10.;
            }
            if spec.scale {
                bottom = line + 8.;
            }
            if spec.values {
                right = widest(scale()) + 8.;
            }
        } else {
            if spec.names {
                bottom = line + 8.;
            }
            if spec.scale {
                // Swift Charts has its numbers on the right.
                let wide = widest(scale()) + 8.;
                if t.swift() {
                    right = wide
                } else {
                    left = wide
                }
                top = line / 2.;
            }
            if spec.values {
                top = line + 8.;
                if low < 0. {
                    bottom += line;
                }
            }
            if spec.kind != ChartKind::Bar {
                // So that the names at both ends fit under the first and last value.
                left += 12.;
                right += 12.;
                top = top.max(6.);
            }
        }
        Self {
            size: room,
            plot: (
                left,
                top,
                (w - left - right).max(1.),
                (h - top - bottom).max(1.),
            ),
            low,
            high,
            ticks: marks,
            center: (0., 0.),
            radius: 0.,
            arc,
        }
    }

    /// Along the axis of values: from the bottom up, or from the left.
    fn along(&self, spec: &Spec, value: f32) -> f32 {
        let share = (value - self.low) / (self.high - self.low);
        let (x, y, w, h) = self.plot;
        if spec.horizontal {
            x + share * w
        } else {
            y + (1. - share) * h
        }
    }
    /// The start and length of the part that belongs to one label.
    fn band(&self, spec: &Spec, i: usize) -> (f32, f32) {
        let (x, y, w, h) = self.plot;
        let (from, room) = if spec.horizontal { (y, h) } else { (x, w) };
        let one = room / spec.labels.len().max(1) as f32;
        (from + one * i as f32, one)
    }
    /// The middle of a label.
    fn middle(&self, spec: &Spec, i: usize) -> f32 {
        if spec.kind == ChartKind::Bar {
            let (from, one) = self.band(spec, i);
            return from + one / 2.;
        }
        let (x, _, w, _) = self.plot;
        match spec.labels.len() {
            0 | 1 => x + w / 2.,
            n => x + w * i as f32 / (n - 1) as f32,
        }
    }
    /// The corner of a radar for a label. It starts at the top and goes with the clock.
    fn corner(&self, spec: &Spec, i: usize, share: f32) -> Spot {
        let angle = TAU * i as f32 / spec.labels.len().max(1) as f32 - PI / 2.;
        around(self.center, self.radius * share, angle)
    }
    /// The slices of a pie as angles on screen, smaller one first.
    fn slices(&self, values: &[f32], grow: f32) -> Vec<(f32, f32)> {
        let (from, to) = self.arc;
        let all: f32 = values.iter().map(|v| v.max(0.)).sum();
        let all = if all > 0. { all } else { 1. };
        let mut done = 0.;
        let part = |v: &f32| {
            let start = from + (to - from) * done / all * grow;
            done += v.max(0.);
            let end = from + (to - from) * done / all * grow;
            (start.min(end), start.max(end))
        };
        values.iter().map(part).collect()
    }
    fn hole(&self, spec: &Spec) -> f32 {
        let default = match spec.kind {
            ChartKind::Radial if spec.labels.len() == 1 => 0.74,
            ChartKind::Radial => 0.27,
            _ => 0.,
        };
        self.radius * spec.inner.unwrap_or(default)
    }
    /// Inner and outer radius of one ring, the first one innermost.
    fn ring(&self, spec: &Spec, i: usize) -> (f32, f32) {
        let hole = self.hole(spec);
        let count = spec.labels.len().max(1) as f32;
        let one = (self.radius - hole) / count;
        let inset = if count > 1. { one * 0.1 } else { 0. };
        let from = hole + one * i as f32;
        (from + inset, from + one - inset)
    }

    pub fn hit(&self, spec: &Spec, at: Point<Pixels>) -> Option<usize> {
        let (px, py) = (f32::from(at.x), f32::from(at.y));
        let count = spec.labels.len();
        if count == 0 || spec.series.is_empty() {
            return None;
        }
        let (dx, dy) = (px - self.center.0, py - self.center.1);
        let (far, angle) = (dx.hypot(dy), dy.atan2(dx));
        match spec.kind {
            ChartKind::Pie => {
                let inside = far <= self.radius && far >= self.hole(spec);
                let values: Vec<f32> = (0..count).map(|i| spec.value(0, i)).collect();
                // Full turns until the angle is within the slice.
                let within = |&(from, to): &(f32, f32)| {
                    (-2..=2).any(|n| {
                        let angle = angle + TAU * n as f32;
                        angle >= from && angle < to
                    })
                };
                let slices = self.slices(&values, 1.);
                inside.then(|| slices.iter().position(within)).flatten()
            }
            ChartKind::Radial => (0..count).find(|i| {
                let (from, to) = self.ring(spec, *i);
                far >= from && far <= to
            }),
            ChartKind::Radar => (far <= self.radius * 1.15).then(|| {
                let turn = (angle + PI / 2.).rem_euclid(TAU) / TAU;
                (turn * count as f32).round() as usize % count
            }),
            _ => {
                let (x, y, w, h) = self.plot;
                let slack = if spec.kind == ChartKind::Bar { 0. } else { 12. };
                if px < x - slack || px > x + w + slack || py < y - 8. || py > y + h + 8. {
                    return None;
                }
                if spec.kind == ChartKind::Bar {
                    let share = if spec.horizontal {
                        (py - y) / h
                    } else {
                        (px - x) / w
                    };
                    let i = (share * count as f32).floor().max(0.) as usize;
                    return Some(i.min(count - 1));
                }
                let near = (px - x) / w * (count - 1) as f32;
                Some((near.round().max(0.) as usize).min(count - 1))
            }
        }
    }

    /// Where the tooltip stands: on the label along its axis, and at the pointer otherwise.
    pub fn place(&self, spec: &Spec, i: usize, pointer: Point<Pixels>) -> Point<Pixels> {
        match spec.kind {
            ChartKind::Pie | ChartKind::Radar | ChartKind::Radial => pointer,
            _ if spec.horizontal => point(pointer.x, px(self.middle(spec, i))),
            _ => point(px(self.middle(spec, i)), pointer.y),
        }
    }
    /// A spot for the tooltip when there is no pointer.
    pub fn anchor(&self, spec: &Spec, i: usize) -> Point<Pixels> {
        let values: Vec<f32> = (0..spec.labels.len()).map(|i| spec.value(0, i)).collect();
        let (x, y) = match spec.kind {
            ChartKind::Pie => {
                let (from, to) = self.slices(&values, 1.)[i];
                let middle = (self.radius + self.hole(spec)) / 2.;
                around(self.center, middle, (from + to) / 2.)
            }
            ChartKind::Radar => {
                let share = (values[i] - self.low) / (self.high - self.low);
                self.corner(spec, i, share)
            }
            ChartKind::Radial => {
                let (from, to) = self.ring(spec, i);
                around(self.center, (from + to) / 2., self.arc.0)
            }
            _ => {
                let (x, y, w, h) = self.plot;
                (x + w / 2., y + h / 3.)
            }
        };
        point(px(x), px(y))
    }
}

/// A spot at a distance from another one. Angles go with the clock from the right.
fn around(center: Spot, far: f32, angle: f32) -> Spot {
    (center.0 + far * angle.cos(), center.1 + far * angle.sin())
}
fn black() -> Hsla {
    gpui::black()
}
fn scale_text(spec: &Spec, value: f32) -> String {
    if spec.expand {
        return format!("{}%", (value * 100.).round());
    }
    (spec.format)(value)
}
fn shape(
    text: SharedString,
    size: Pixels,
    weight: FontWeight,
    color: Hsla,
    t: &Theme,
    window: &mut Window,
) -> gpui::ShapedLine {
    let run = TextRun {
        len: text.len(),
        font: gpui::Font {
            weight,
            ..gpui::font(t.font.clone())
        },
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    window.text_system().shape_line(text, size, &[run], None)
}

/// A mark of short lines for the tooltip, as high as the row.
pub fn dashes(color: Hsla) -> gpui::Div {
    let line = canvas(
        |_, _, _| (),
        move |b, _, window, _| {
            let x = b.center().x;
            let mut path = PathBuilder::stroke(px(3.)).dash_array(&[px(4.), px(2.)]);
            path.move_to(point(x, b.top()));
            path.line_to(point(x, b.bottom()));
            if let Ok(path) = path.build() {
                window.paint_path(path, color)
            }
        },
    );
    div().w(px(3.)).flex_none().child(line.size_full())
}

pub struct Scene<'a> {
    pub spec: &'a Spec,
    pub plan: &'a Plan,
    pub t: &'a Theme,
    pub shown: &'a [Vec<f32>],
    pub lifts: &'a [f32],
    pub active: Option<usize>,
    /// From 0 to 1 while the chart appears.
    pub grow: f32,
    pub origin: Point<Pixels>,
}

#[derive(Clone, Copy, PartialEq)]
enum Hold {
    Start,
    Middle,
    End,
}

impl Scene<'_> {
    fn at(&self, spot: Spot) -> Point<Pixels> {
        self.origin + point(px(spot.0), px(spot.1))
    }
    fn rect(&self, x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
        Bounds::new(self.at((x, y)), size(px(w), px(h)))
    }
    /// One line of text, centered on the height of the spot.
    #[allow(clippy::too_many_arguments)]
    fn text(
        &self,
        text: impl Into<SharedString>,
        spot: Spot,
        hold: Hold,
        size: f32,
        weight: FontWeight,
        color: Hsla,
        window: &mut Window,
        cx: &mut App,
    ) {
        let line = shape(text.into(), px(size), weight, color, self.t, window);
        let width = f32::from(line.width());
        let x = match hold {
            Hold::Start => spot.0,
            Hold::Middle => spot.0 - width / 2.,
            Hold::End => spot.0 - width,
        };
        let high = size * 1.3;
        let from = self.at((x, spot.1 - high / 2.));
        let _ = line.paint(from, px(high), TextAlign::Left, None, window, cx);
    }
    fn small(
        &self,
        text: String,
        spot: Spot,
        hold: Hold,
        color: Hsla,
        w: &mut Window,
        cx: &mut App,
    ) {
        let size = f32::from(self.t.text.xs.size);
        self.text(text, spot, hold, size, FontWeight::NORMAL, color, w, cx)
    }
    fn line(&self, from: Spot, to: Spot, color: Hsla, window: &mut Window) {
        let mut path = PathBuilder::stroke(px(1.));
        path.move_to(self.at(from));
        path.line_to(self.at(to));
        draw(path, color, window)
    }
    fn dot(&self, spot: Spot, radius: f32, color: Hsla, window: &mut Window) {
        let box_ = self.rect(spot.0 - radius, spot.1 - radius, radius * 2., radius * 2.);
        window.paint_quad(fill(box_, color).corner_radii(px(radius)));
    }
    fn grid_color(&self) -> Hsla {
        let border = self.t.color.border;
        if self.spec.kind.polar() {
            border
        } else {
            border.opacity(self.t.pick(1., 0.5))
        }
    }
}

fn draw(path: PathBuilder, color: impl Into<Background>, window: &mut Window) {
    if let Ok(path) = path.build() {
        window.paint_path(path, color)
    }
}

pub fn paint(scene: &Scene, window: &mut Window, cx: &mut App) {
    if scene.spec.labels.is_empty() || scene.spec.series.is_empty() {
        return;
    }
    match scene.spec.kind {
        ChartKind::Pie => pie(scene, window, cx),
        ChartKind::Radar => radar(scene, window, cx),
        ChartKind::Radial => radial(scene, window, cx),
        kind => {
            axes(scene, window, cx);
            cursor(scene, window);
            if kind == ChartKind::Bar {
                bars(scene, window, cx)
            } else {
                lines(scene, window, cx)
            }
        }
    }
}

fn axes(scene: &Scene, window: &mut Window, cx: &mut App) {
    let (spec, plan, t) = (scene.spec, scene.plan, scene.t);
    let (x, y, w, h) = plan.plot;
    let quiet = t.color.muted_foreground;
    let line = f32::from(t.text.xs.line);
    for mark in &plan.ticks {
        let at = plan.along(spec, *mark);
        // On whole pixels, so that all lines look the same.
        let edge = at.round();
        if spec.grid {
            let line = if spec.horizontal {
                scene.rect(edge.min(x + w - 1.), y, 1., h)
            } else {
                scene.rect(x, edge.min(y + h - 1.), w, 1.)
            };
            window.paint_quad(fill(line, scene.grid_color()));
        }
        if spec.scale {
            let text = scale_text(spec, *mark);
            let (spot, hold) = match (spec.horizontal, t.swift()) {
                (true, _) => ((at, y + h + 8. + line / 2.), Hold::Middle),
                (false, true) => ((scene.plan.size.width.into(), at), Hold::End),
                (false, false) => (((x - 8.).max(0.), at), Hold::End),
            };
            let spot = match spec.kind {
                // Lines have some room at the sides, which the numbers don't need.
                ChartKind::Bar => spot,
                _ if t.swift() => spot,
                _ => (x - 20., at),
            };
            scene.small(text, spot, hold, quiet, window, cx);
        }
    }
    if !spec.names {
        return;
    }
    // Leave out names that would touch the one before.
    let mut free = f32::MIN;
    let size = t.text.xs.size;
    for (i, name) in spec.labels.iter().enumerate() {
        let middle = plan.middle(spec, i);
        if spec.horizontal {
            scene.small(
                name.to_string(),
                (x - 10., middle),
                Hold::End,
                quiet,
                window,
                cx,
            );
            continue;
        }
        let wide = shape(name.clone(), size, FontWeight::NORMAL, quiet, t, window).width();
        let half = f32::from(wide) / 2.;
        if middle - half < free {
            continue;
        }
        free = middle + half + 6.;
        let bottom = f32::from(plan.size.height) - line / 2.;
        scene.small(
            name.to_string(),
            (middle, bottom),
            Hold::Middle,
            quiet,
            window,
            cx,
        );
    }
}

/// The line or band behind the value under the pointer.
fn cursor(scene: &Scene, window: &mut Window) {
    let (spec, plan, c) = (scene.spec, scene.plan, &scene.t.color);
    let Some(i) = scene.active.filter(|_| spec.cursor) else {
        return;
    };
    let (x, y, w, h) = plan.plot;
    if spec.kind != ChartKind::Bar {
        let line = scene.rect((plan.middle(spec, i) - 0.5).round(), y, 1., h);
        window.paint_quad(fill(line, scene.t.pick(c.input, c.border)));
        return;
    }
    let (from, one) = plan.band(spec, i);
    let band = if spec.horizontal {
        scene.rect(x, from, w, one)
    } else {
        scene.rect(from, y, one, h)
    };
    let radius = scene.t.pick(px(5.), px(0.));
    let color = scene.t.pick(c.hover, c.muted);
    window.paint_quad(fill(band, color).corner_radii(radius));
}

fn bars(scene: &Scene, window: &mut Window, cx: &mut App) {
    let (spec, plan, t) = (scene.spec, scene.plan, scene.t);
    let count = spec.series.len();
    let side = if spec.stacked { 1 } else { count } as f32;
    let round = t.pick(px(3.), px(4.));
    for i in 0..spec.labels.len() {
        let (from, one) = plan.band(spec, i);
        let room = one * 0.8;
        // 4 between bars of one label, less when they are very thin.
        let gap = 4f32.min(room / side * 0.25);
        let thick = (room - gap * (side - 1.)) / side;
        for s in 0..count {
            let (low, high) = span(spec, scene.shown, s, i);
            if low == high {
                continue;
            }
            let place = if spec.stacked { 0. } else { s as f32 };
            let across = from + one * 0.1 + place * (thick + gap);
            let start = plan.along(spec, low * scene.grow);
            let end = plan.along(spec, high * scene.grow);
            let (near, far) = (start.min(end), start.max(end));
            let bar = if spec.horizontal {
                scene.rect(near, across, far - near, thick)
            } else {
                scene.rect(across, near, thick, far - near)
            };
            // Only the ends of a stack are round. Those are the outermost bars of their
            // sign that aren't empty.
            let more = |mut all: std::ops::Range<usize>| {
                all.any(|o| {
                    let v = scene.shown[o][i];
                    v != 0. && (v < 0.) == (high < low)
                })
            };
            let first = !spec.stacked || !more(0..s);
            let last = !spec.stacked || !more(s + 1..count);
            // The end away from zero, and the one towards it.
            let (away, inner) = (corner(last, round), corner(first, round));
            let (small, big) = if high < low {
                (away, inner)
            } else {
                (inner, away)
            };
            let corners = if spec.horizontal {
                Corners {
                    top_left: small,
                    bottom_left: small,
                    top_right: big,
                    bottom_right: big,
                }
            } else {
                Corners {
                    bottom_left: small,
                    bottom_right: small,
                    top_left: big,
                    top_right: big,
                }
            };
            let most = bar.size.width.min(bar.size.height) / 2.;
            let corners = corners.map(|r| (*r).min(most));
            window.paint_quad(fill(bar, spec.color(t, s, i)).corner_radii(corners));
            if spec.values && last {
                let value = if spec.stacked { high } else { spec.value(s, i) };
                let text = scale_text(spec, value);
                let color = t.color.foreground.opacity(scene.grow);
                let middle = across + thick / 2.;
                let below = high < low;
                let (spot, hold) = match (spec.horizontal, below) {
                    (true, false) => ((end + 8., middle), Hold::Start),
                    (true, true) => ((end - 8., middle), Hold::End),
                    (false, false) => ((middle, end - 11.), Hold::Middle),
                    (false, true) => ((middle, end + 11.), Hold::Middle),
                };
                scene.small(text, spot, hold, color, window, cx);
            }
        }
    }
}
fn corner(round: bool, radius: Pixels) -> Pixels {
    if round { radius } else { px(0.) }
}

fn lines(scene: &Scene, window: &mut Window, cx: &mut App) {
    let (spec, plan, t) = (scene.spec, scene.plan, scene.t);
    let count = spec.labels.len();
    let (x, y, w, h) = plan.plot;
    let edges = |s: usize| -> (Vec<Spot>, Vec<Spot>) {
        let all = (0..count).map(|i| {
            let (low, high) = span(spec, scene.shown, s, i);
            let x = plan.middle(spec, i);
            ((x, plan.along(spec, low)), (x, plan.along(spec, high)))
        });
        all.unzip()
    };
    // It is uncovered from left to right.
    let seen = scene.rect(x - 12., y - 12., (w + 24.) * scene.grow, h + 24.);
    window.with_content_mask(Some(ContentMask { bounds: seen }), |window| {
        for s in 0..spec.series.len() {
            let color = spec.color(t, s, 0);
            let (low, high) = edges(s);
            if spec.kind == ChartKind::Area && count > 1 {
                let mut path = PathBuilder::fill();
                path.move_to(scene.at(high[0]));
                follow(&mut path, &high, spec.curve, scene);
                let back: Vec<Spot> = low.into_iter().rev().collect();
                path.line_to(scene.at(back[0]));
                follow(&mut path, &back, spec.curve, scene);
                path.close();
                if spec.gradient {
                    let (top, bottom) = (color.opacity(0.32), color.opacity(0.04));
                    let fade = linear_gradient(
                        180.,
                        linear_color_stop(top, 0.05),
                        linear_color_stop(bottom, 0.95),
                    );
                    draw(path, fade, window);
                } else {
                    draw(path, color.opacity(t.pick(0.25, 0.4)), window);
                }
            }
            let width = match (spec.kind, t.swift()) {
                (ChartKind::Area, false) => 1.,
                _ => 2.,
            };
            if count > 1 {
                let mut path = PathBuilder::stroke(px(width));
                path.move_to(scene.at(high[0]));
                follow(&mut path, &high, spec.curve, scene);
                draw(path, color, window);
            }
            for (i, spot) in high.iter().enumerate() {
                if spec.dots || count == 1 {
                    scene.dot(*spot, 3.5, color, window);
                }
                if spec.values {
                    let text = scale_text(spec, spec.value(s, i));
                    let above = (spot.0, spot.1 - 14.);
                    scene.small(text, above, Hold::Middle, t.color.foreground, window, cx);
                }
            }
        }
    });
    // Above all lines, and not before they have arrived there.
    if let Some(i) = scene.active.filter(|_| scene.grow > 0.99) {
        for s in 0..spec.series.len() {
            let (_, high) = span(spec, scene.shown, s, i);
            let spot = (plan.middle(spec, i), plan.along(spec, high));
            let radius = if spec.dots { 6. } else { 4. };
            if t.swift() {
                scene.dot(spot, radius + 2., t.color.background, window);
            }
            scene.dot(spot, radius, spec.color(t, s, i), window);
        }
    }
}

/// Continue a path from the first spot through all the others.
fn follow(path: &mut PathBuilder, spots: &[Spot], curve: Curve, scene: &Scene) {
    for [a, b, to] in bends(spots, curve) {
        path.cubic_bezier_to(scene.at(to), scene.at(a), scene.at(b));
    }
}

/// Two controls and an end for each part of a curve. The same spots in reverse give the
/// same curve, which an area needs for its lower edge.
fn bends(spots: &[Spot], curve: Curve) -> Vec<[Spot; 3]> {
    let pairs = || spots.iter().zip(spots.iter().skip(1));
    let straight = |a: Spot, b: Spot| [a, b, b];
    match curve {
        _ if spots.len() < 2 => vec![],
        Curve::Linear => pairs().map(|(a, b)| straight(*a, *b)).collect(),
        Curve::Step => {
            let step = |(a, b): (&Spot, &Spot)| {
                let middle = (a.0 + b.0) / 2.;
                let (c, d) = ((middle, a.1), (middle, b.1));
                [straight(*a, c), straight(c, d), straight(d, *b)]
            };
            pairs().flat_map(step).collect()
        }
        Curve::Natural | Curve::Monotone => {
            let slopes = if curve == Curve::Natural {
                natural(spots)
            } else {
                monotone(spots)
            };
            let part = |(i, (a, b)): (usize, (&Spot, &Spot))| {
                let third = (b.0 - a.0) / 3.;
                let from = (a.0 + third, a.1 + slopes[i] * third);
                let to = (b.0 - third, b.1 - slopes[i + 1] * third);
                [from, to, *b]
            };
            pairs().enumerate().map(part).collect()
        }
    }
}

/// Slopes of the natural cubic spline, whose bend is zero at both ends. It solves
/// `s[i-1] / h0 + 2 s[i] (1 / h0 + 1 / h1) + s[i+1] / h1 = 3 (d0 / h0 + d1 / h1)`,
/// where h are the widths and d the slopes of the straight parts.
fn natural(spots: &[Spot]) -> Vec<f32> {
    let n = spots.len();
    let width = |i: usize| spots[i + 1].0 - spots[i].0;
    let slope = |i: usize| (spots[i + 1].1 - spots[i].1) / width(i);
    let (mut above, mut value) = (vec![0.; n], vec![0.; n]);
    for i in 0..n {
        let (mut left, mut right, mut goal) = (0., 0., 0.);
        if i > 0 {
            left = 1. / width(i - 1);
            goal += 3. * slope(i - 1) * left;
        }
        if i + 1 < n {
            right = 1. / width(i);
            goal += 3. * slope(i) * right;
        }
        let (up, before) = if i > 0 {
            (above[i - 1], value[i - 1])
        } else {
            (0., 0.)
        };
        let pivot = 2. * (left + right) - left * up;
        above[i] = right / pivot;
        value[i] = (goal - left * before) / pivot;
    }
    for i in (0..n - 1).rev() {
        value[i] -= above[i] * value[i + 1];
    }
    value
}

/// Slopes that never let the curve pass a value (Steffen's method).
fn monotone(spots: &[Spot]) -> Vec<f32> {
    let n = spots.len();
    let width = |i: usize| spots[i + 1].0 - spots[i].0;
    let slope = |i: usize| (spots[i + 1].1 - spots[i].1) / width(i);
    let mut all = vec![0.; n];
    for i in 1..n - 1 {
        let (h0, h1, s0, s1) = (width(i - 1), width(i), slope(i - 1), slope(i));
        let mean = (s0 * h1 + s1 * h0) / (h0 + h1);
        if s0 * s1 > 0. {
            all[i] = s0.signum() * 2. * s0.abs().min(s1.abs()).min(0.5 * mean.abs());
        }
    }
    all[0] = if n > 2 {
        (3. * slope(0) - all[1]) / 2.
    } else {
        slope(0)
    };
    all[n - 1] = if n > 2 {
        (3. * slope(n - 2) - all[n - 2]) / 2.
    } else {
        slope(0)
    };
    all
}

/// An arc in steps of at most a quarter turn. The path must be at its start.
fn bow(path: &mut PathBuilder, scene: &Scene, center: Spot, radius: f32, from: f32, to: f32) {
    let steps = ((to - from).abs() / (PI / 2.)).ceil().max(1.);
    for n in 1..=steps as usize {
        let angle = from + (to - from) * n as f32 / steps;
        let end = scene.at(around(center, radius, angle));
        path.arc_to(point(px(radius), px(radius)), px(0.), false, to > from, end);
    }
}

/// A slice of a pie, or of a ring. The gap is the same width from the inside out.
fn slice(scene: &Scene, inner: f32, outer: f32, from: f32, to: f32, gap: f32) -> PathBuilder {
    let center = scene.plan.center;
    let half = gap / 2.;
    let inset = |radius: f32| (half / radius.max(0.01)).min((to - from) / 2.);
    let (a, b) = (from + inset(outer), to - inset(outer));
    let mut path = PathBuilder::fill();
    path.move_to(scene.at(around(center, outer, a)));
    bow(&mut path, scene, center, outer, a, b);
    if inner > half {
        let (a, b) = (from + inset(inner), to - inset(inner));
        path.line_to(scene.at(around(center, inner, b)));
        bow(&mut path, scene, center, inner, b, a);
    } else {
        // The tip moves out so that the sides keep their distance.
        let wide = (to - from) / 2.;
        let out = if gap > 0. && wide < PI / 2. {
            (half / wide.sin().max(0.05)).min(outer / 2.)
        } else {
            0.
        };
        path.line_to(scene.at(around(center, out, (from + to) / 2.)));
    }
    path.close();
    path
}

fn pie(scene: &Scene, window: &mut Window, cx: &mut App) {
    let (spec, plan, t) = (scene.spec, scene.plan, scene.t);
    // Several series are rings around each other.
    let rings = spec.series.len() as f32;
    let hole = plan.hole(spec);
    let one = (plan.radius - hole) / rings;
    let gap = spec.gap.unwrap_or(t.pick(1.5, 0.));
    for (s, values) in scene.shown.iter().enumerate() {
        let inner = hole + one * s as f32 + if s > 0 { 4. } else { 0. };
        let slices = plan.slices(values, scene.grow);
        for (i, (from, to)) in slices.into_iter().enumerate() {
            if to - from < 0.001 {
                continue;
            }
            let lift = scene.lifts.get(i).copied().unwrap_or(0.) * 8.;
            let outer = hole + one * (s + 1) as f32 + lift;
            let color = match spec.series.len() {
                1 => spec.color(t, 0, i),
                _ => spec.colors.get(i).copied().unwrap_or(t.color.chart[i % 5]),
            };
            draw(slice(scene, inner, outer, from, to, gap), color, window);
            if spec.values && s + 1 == spec.series.len() {
                let angle = (from + to) / 2.;
                let spot = around(plan.center, outer + 14., angle);
                let hold = match angle.cos() {
                    c if c > 0.2 => Hold::Start,
                    c if c < -0.2 => Hold::End,
                    _ => Hold::Middle,
                };
                let spot = match hold {
                    Hold::Start => (spot.0 - 6., spot.1),
                    Hold::End => (spot.0 + 6., spot.1),
                    Hold::Middle => spot,
                };
                let color = t.color.foreground.opacity(scene.grow);
                let text = scale_text(spec, spec.value(s, i));
                scene.small(text, spot, hold, color, window, cx);
            }
        }
    }
    middle(scene, plan.center, window, cx);
}

/// The number and the word in the hole.
fn middle(scene: &Scene, center: Spot, window: &mut Window, cx: &mut App) {
    let Some((number, word)) = &scene.spec.center else {
        return;
    };
    let t = scene.t;
    // Half a ring has its text on the line between its ends.
    let half = scene.spec.half();
    let (x, y) = if half {
        (center.0, center.1 - 22.)
    } else {
        (center.0, center.1 - 7.)
    };
    let size = if half { 24. } else { 30. };
    let bold = FontWeight::BOLD;
    scene.text(
        number.clone(),
        (x, y),
        Hold::Middle,
        size,
        bold,
        t.color.foreground,
        window,
        cx,
    );
    let below = (x, y + size * 0.5 + 9.);
    scene.small(
        word.to_string(),
        below,
        Hold::Middle,
        t.color.muted_foreground,
        window,
        cx,
    );
}

fn radar(scene: &Scene, window: &mut Window, cx: &mut App) {
    let (spec, plan, t) = (scene.spec, scene.plan, scene.t);
    let count = spec.labels.len();
    if count < 3 {
        return;
    }
    let grid = scene.grid_color();
    let share = |v: f32| ((v - plan.low) / (plan.high - plan.low)).clamp(0., 1.);
    let polygon = |mut path: PathBuilder, shares: &dyn Fn(usize) -> f32| {
        for i in 0..count {
            let spot = scene.at(plan.corner(spec, i, shares(i)));
            if i == 0 {
                path.move_to(spot)
            } else {
                path.line_to(spot)
            }
        }
        path.close();
        path
    };
    if spec.grid {
        for mark in plan.ticks.iter().map(|m| share(*m)).filter(|m| *m > 0.) {
            let mut path = PathBuilder::stroke(px(1.));
            if spec.grid_round {
                let radius = plan.radius * mark;
                path.move_to(scene.at(around(plan.center, radius, 0.)));
                bow(&mut path, scene, plan.center, radius, 0., TAU);
                path.close();
            } else {
                path = polygon(path, &|_| mark);
            }
            draw(path, grid, window);
        }
        for i in 0..count {
            scene.line(plan.center, plan.corner(spec, i, 1.), grid, window);
        }
    }
    if spec.cursor
        && let Some(i) = scene.active
    {
        let line = t.pick(t.color.input, t.color.ring.opacity(0.6));
        scene.line(plan.center, plan.corner(spec, i, 1.), line, window);
    }
    for (s, values) in scene.shown.iter().enumerate() {
        let color = spec.color(t, s, 0);
        let place = |i: usize| share(values[i]) * scene.grow;
        let inside = color.opacity(t.pick(0.3, 0.6));
        draw(polygon(PathBuilder::fill(), &place), inside, window);
        if t.swift() {
            draw(polygon(PathBuilder::stroke(px(2.)), &place), color, window);
        }
        for i in 0..count {
            let active = scene.active == Some(i) && scene.grow > 0.99;
            if spec.dots || active {
                let radius = if active && spec.dots { 5. } else { 4. };
                scene.dot(plan.corner(spec, i, place(i)), radius, color, window);
            }
        }
    }
    if !spec.names {
        return;
    }
    for (i, name) in spec.labels.iter().enumerate() {
        let corner = plan.corner(spec, i, 1. + 8. / plan.radius);
        let (dx, dy) = (corner.0 - plan.center.0, corner.1 - plan.center.1);
        let hold = match dx / plan.radius {
            d if d > 0.1 => Hold::Start,
            d if d < -0.1 => Hold::End,
            _ => Hold::Middle,
        };
        // Names above and below stand on the outside of their corner.
        let spot = (corner.0, corner.1 + dy / plan.radius * 6.);
        let quiet = t.color.muted_foreground;
        scene.small(name.to_string(), spot, hold, quiet, window, cx);
    }
}

/// A part of a ring. Round ends stay within its angles.
fn band(
    scene: &Scene,
    (inner, outer): (f32, f32),
    (from, to): (f32, f32),
    (round_from, round_to): (bool, bool),
) -> PathBuilder {
    let center = scene.plan.center;
    let (half, middle) = ((outer - inner) / 2., (inner + outer) / 2.);
    let cap = half / middle.max(0.01);
    let sign = if to < from { -1. } else { 1. };
    let (mut a, mut b) = (from, to);
    if round_from {
        a += cap * sign;
    }
    if round_to {
        b -= cap * sign;
    }
    if (b - a) * sign < 0. {
        // Too short for its ends, so it is a dot.
        (a, b) = ((from + to) / 2., (from + to) / 2. + 0.0001 * sign);
    }
    let mut path = PathBuilder::fill();
    let round = point(px(half), px(half));
    path.move_to(scene.at(around(center, outer, a)));
    bow(&mut path, scene, center, outer, a, b);
    let to_inner = scene.at(around(center, inner, b));
    if round_to {
        path.arc_to(round, px(0.), false, sign > 0., to_inner);
    } else {
        path.line_to(to_inner);
    }
    bow(&mut path, scene, center, inner, b, a);
    if round_from {
        let to_outer = scene.at(around(center, outer, a));
        path.arc_to(round, px(0.), false, sign > 0., to_outer);
    }
    path.close();
    path
}

fn radial(scene: &Scene, window: &mut Window, cx: &mut App) {
    let (spec, plan, t) = (scene.spec, scene.plan, scene.t);
    let (start, end) = plan.arc;
    let whole = (end - start).abs() > TAU - 0.01;
    let angle = |value: f32| start + (end - start) * (value / plan.high).clamp(0., 1.);
    let count = spec.labels.len();
    // One ring has round ends in both looks, as in shadcn's examples.
    let round = t.swift() || count == 1;
    for i in 0..count {
        let ring = plan.ring(spec, i);
        if spec.grid {
            let mut path = PathBuilder::stroke(px(1.));
            let radius = (ring.0 + ring.1) / 2.;
            path.move_to(scene.at(around(plan.center, radius, start)));
            bow(&mut path, scene, plan.center, radius, start, end);
            draw(path, scene.grid_color(), window);
        } else {
            let ends = (round && !whole, round && !whole);
            draw(band(scene, ring, plan.arc, ends), t.color.muted, window);
        }
        let all = if spec.stacked { spec.series.len() } else { 1 };
        for s in 0..all {
            let (low, high) = span(spec, scene.shown, s, i);
            let (from, to) = (angle(low * scene.grow), angle(high * scene.grow));
            if (to - from).abs() < 0.001 {
                continue;
            }
            let lift = scene.lifts.get(i).copied().unwrap_or(0.) * 2.;
            let ring = (ring.0 - lift, ring.1 + lift);
            // A value that closes the ring has no ends.
            let closed = whole && (to - from).abs() > TAU - 0.01;
            let ends = (round && s == 0 && !closed, round && s + 1 == all && !closed);
            let path = band(scene, ring, (from, to), ends);
            draw(path, spec.color(t, s, i), window);
        }
    }
    middle(scene, plan.center, window, cx);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticks_are_round_and_cover_the_values() {
        assert_eq!(ticks(0., 305.), [0., 100., 200., 300., 400.]);
        assert_eq!(ticks(0., 1.), [0., 0.25, 0.5, 0.75, 1.]);
        assert_eq!(ticks(0., 0.), [0., 0.25, 0.5, 0.75, 1.]);
        assert_eq!(ticks(-200., 210.), [-200., 0., 200., 400.]);
    }

    #[test]
    fn curves_go_through_every_value() {
        let spots = [(0., 10.), (10., 30.), (20., 30.), (30., 5.)];
        for curve in [Curve::Natural, Curve::Monotone, Curve::Linear, Curve::Step] {
            let ends: Vec<Spot> = bends(&spots, curve).iter().map(|b| b[2]).collect();
            assert!(spots[1..].iter().all(|s| ends.contains(s)), "{curve:?}");
        }
        // Flat between equal values, and no step back.
        let flat = bends(&spots, Curve::Monotone)[1];
        assert!(flat.iter().all(|c| c.1 == 30.));
    }

    #[test]
    fn a_curve_is_the_same_in_reverse() {
        let spots = [(0., 10.), (10., 30.), (20., 12.), (30., 25.)];
        let back: Vec<Spot> = spots.iter().rev().copied().collect();
        for curve in [Curve::Natural, Curve::Monotone] {
            let there = bends(&spots, curve)[0];
            let again = bends(&back, curve)[2];
            assert!((there[0].1 - again[1].1).abs() < 0.001, "{curve:?}");
            assert!((there[1].1 - again[0].1).abs() < 0.001, "{curve:?}");
        }
    }
}

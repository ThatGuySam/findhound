//! Area, bar, line, pie, radar and radial charts like shadcn's, with a tooltip and a legend.
//! This file holds what a chart is made of. `chart/draw.rs` measures and paints it.
mod draw;

use super::*;
use draw::{Plan, paint};
use gpui::{
    Animation, AnimationExt, AnyElement, App, ElementId, Hsla, IntoElement, KeyDownEvent,
    MouseMoveEvent, Pixels, Point, RenderOnce, SharedString, Size, StyleRefinement, Styled, Window,
    canvas, div, point, prelude::*, px, size,
};
use gpui_base::{Easing, StyledExt};
use std::{rc::Rc, time::Duration};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ChartKind {
    Area,
    Bar,
    Line,
    Pie,
    Radar,
    Radial,
}
impl ChartKind {
    fn polar(self) -> bool {
        matches!(self, ChartKind::Pie | ChartKind::Radar | ChartKind::Radial)
    }
    /// Each value has a color of its own, and a tooltip shows only one of them.
    fn sliced(self) -> bool {
        matches!(self, ChartKind::Pie | ChartKind::Radial)
    }
}

/// How a line gets from one value to the next.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Curve {
    /// Round, like most of shadcn's charts. It can swing a little past a value.
    #[default]
    Natural,
    /// Round, and never past a value.
    Monotone,
    Linear,
    Step,
}

/// The mark in front of a name in the tooltip.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Indicator {
    #[default]
    Dot,
    Line,
    Dashed,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LegendPlace {
    Top,
    Bottom,
}

/// Values with a name and a color, one for each label.
#[derive(Clone)]
pub struct Series {
    name: SharedString,
    values: Vec<f32>,
    color: Option<Hsla>,
    icon: Option<Icon>,
}
pub fn series(name: impl Into<SharedString>, values: impl IntoIterator<Item = f32>) -> Series {
    Series {
        name: name.into(),
        values: values.into_iter().collect(),
        color: None,
        icon: None,
    }
}
impl Series {
    /// One of the theme's chart colors unless set.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }
    /// In place of the mark in the legend and the tooltip.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }
}

type Format = Rc<dyn Fn(f32) -> String>;

/// Everything that decides what is drawn, apart from the values on their way.
#[derive(Clone)]
struct Spec {
    kind: ChartKind,
    labels: Vec<SharedString>,
    series: Vec<Series>,
    colors: Vec<Hsla>,
    curve: Curve,
    stacked: bool,
    expand: bool,
    horizontal: bool,
    gradient: bool,
    dots: bool,
    values: bool,
    grid: bool,
    grid_round: bool,
    names: bool,
    scale: bool,
    cursor: bool,
    max: Option<f32>,
    inner: Option<f32>,
    gap: Option<f32>,
    arc: Option<(f32, f32)>,
    lift: bool,
    center: Option<(SharedString, SharedString)>,
    format: Format,
}
impl Spec {
    /// Only the upper half of a circle, which then gets all the room.
    fn half(&self) -> bool {
        self.arc == Some((180., 0.))
    }

    /// Values in the shape of the chart, where a missing one is 0.
    fn value(&self, s: usize, i: usize) -> f32 {
        self.series[s].values.get(i).copied().unwrap_or(0.)
    }
    fn color(&self, t: &Theme, s: usize, i: usize) -> Hsla {
        // A radial chart with one label has one arc for each series.
        let by_label = self.kind.sliced() && self.series.len() == 1;
        let n = if by_label { i } else { s };
        let own = if by_label {
            self.colors.get(i).copied()
        } else {
            self.series[s].color
        };
        own.unwrap_or(t.color.chart[n % t.color.chart.len()])
    }
}

#[derive(IntoElement)]
pub struct Chart {
    id: ElementId,
    spec: Spec,
    name: Option<SharedString>,
    tooltip: bool,
    indicator: Indicator,
    tooltip_label: bool,
    legend: Option<LegendPlace>,
    style: StyleRefinement,
}

/// As wide as its parent and 16:9. Round charts are square.
pub fn chart<L: Into<SharedString>>(
    id: impl Into<ElementId>,
    kind: ChartKind,
    labels: impl IntoIterator<Item = L>,
) -> Chart {
    Chart {
        id: id.into(),
        spec: Spec {
            kind,
            labels: labels.into_iter().map(Into::into).collect(),
            series: vec![],
            colors: vec![],
            curve: Default::default(),
            stacked: false,
            expand: false,
            horizontal: false,
            gradient: false,
            dots: false,
            values: false,
            grid: kind != ChartKind::Radial,
            grid_round: false,
            names: true,
            scale: false,
            cursor: true,
            max: None,
            inner: None,
            gap: None,
            arc: None,
            lift: false,
            center: None,
            format: Rc::new(thousands),
        },
        name: None,
        tooltip: true,
        indicator: Default::default(),
        tooltip_label: !kind.sliced(),
        legend: None,
        style: Default::default(),
    }
}

impl Chart {
    pub fn series(mut self, series: Series) -> Self {
        self.spec.series.push(series);
        self
    }
    /// What screen readers call it.
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }
    /// For the slices of a pie or the rings of a radial chart.
    pub fn colors(mut self, colors: impl IntoIterator<Item = Hsla>) -> Self {
        self.spec.colors = colors.into_iter().collect();
        self
    }
    pub fn curve(mut self, curve: Curve) -> Self {
        self.spec.curve = curve;
        self
    }
    /// Series on top of each other.
    pub fn stacked(mut self) -> Self {
        self.spec.stacked = true;
        self
    }
    /// Stacked, and as shares of the whole.
    pub fn expand(mut self) -> Self {
        (self.spec.stacked, self.spec.expand) = (true, true);
        self
    }
    /// Bars from left to right.
    pub fn horizontal(mut self) -> Self {
        self.spec.horizontal = true;
        self
    }
    /// The area fades out towards the bottom.
    pub fn gradient(mut self) -> Self {
        self.spec.gradient = true;
        self
    }
    /// A dot on each value of a line or radar.
    pub fn dots(mut self) -> Self {
        self.spec.dots = true;
        self
    }
    /// Write each value beside its bar, point or slice.
    pub fn values(mut self) -> Self {
        self.spec.values = true;
        self
    }
    /// Lines behind the chart. On, except for radial charts.
    pub fn grid(mut self, grid: bool) -> Self {
        self.spec.grid = grid;
        self
    }
    /// Circles behind a radar in place of polygons.
    pub fn round_grid(mut self) -> Self {
        self.spec.grid_round = true;
        self
    }
    /// Labels along the axis, around a radar or in the rings of a radial chart.
    pub fn names(mut self, names: bool) -> Self {
        self.spec.names = names;
        self
    }
    /// Numbers along the other axis.
    pub fn scale(mut self) -> Self {
        self.spec.scale = true;
        self
    }
    /// The line or band behind the value under the pointer.
    pub fn cursor(mut self, cursor: bool) -> Self {
        self.spec.cursor = cursor;
        self
    }
    /// The value at the end of the axis or of a full ring.
    pub fn max(mut self, max: f32) -> Self {
        self.spec.max = Some(max);
        self
    }
    /// The hole of a pie or radial chart, as a share of its radius.
    pub fn inner(mut self, share: f32) -> Self {
        self.spec.inner = Some(share.clamp(0., 0.95));
        self
    }
    /// Between the slices of a pie.
    pub fn gap(mut self, gap: f32) -> Self {
        self.spec.gap = Some(gap);
        self
    }
    /// Where a pie or radial chart starts and ends, in degrees from the right and
    /// against the clock. `arc(180., 0.)` is the upper half.
    pub fn arc(mut self, from: f32, to: f32) -> Self {
        self.spec.arc = Some((from, to));
        self
    }
    /// The slice under the pointer grows.
    pub fn lift(mut self) -> Self {
        self.spec.lift = true;
        self
    }
    /// A number with a word below it, in the hole.
    pub fn center(
        mut self,
        number: impl Into<SharedString>,
        word: impl Into<SharedString>,
    ) -> Self {
        self.spec.center = Some((number.into(), word.into()));
        self
    }
    /// How values are written. With a comma between thousands unless set.
    pub fn format(mut self, format: impl Fn(f32) -> String + 'static) -> Self {
        self.spec.format = Rc::new(format);
        self
    }
    pub fn without_tooltip(mut self) -> Self {
        self.tooltip = false;
        self
    }
    pub fn indicator(mut self, indicator: Indicator) -> Self {
        self.indicator = indicator;
        self
    }
    /// Whether the tooltip has the label on top. Off for pies and radial charts.
    pub fn tooltip_label(mut self, label: bool) -> Self {
        self.tooltip_label = label;
        self
    }
    pub fn legend(mut self, place: LegendPlace) -> Self {
        self.legend = Some(place);
        self
    }
}
impl Styled for Chart {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// 1234.5 as 1,234.5, with at most two decimals.
fn thousands(value: f32) -> String {
    let text = format!("{:.2}", value.abs());
    let (whole, rest) = text.split_once('.').unwrap_or((&text, ""));
    let mut out = String::new();
    for (i, digit) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            out.push(',')
        }
        out.push(digit);
    }
    let rest = rest.trim_end_matches('0');
    if !rest.is_empty() {
        out = format!("{out}.{rest}");
    }
    if value < 0. && out != "0" {
        out.insert(0, '-')
    }
    out
}

/// Which value the pointer or the arrow keys picked.
#[derive(Default)]
struct Hover {
    plan: Option<Rc<Plan>>,
    origin: Point<Pixels>,
    /// None when nothing is picked. `last` keeps it while the tooltip fades out.
    active: Option<usize>,
    last: usize,
    pointer: Point<Pixels>,
    keys: bool,
    tip: Size<Pixels>,
}

impl RenderOnce for Chart {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme().clone();
        let id = self.id.clone();
        let spec = Rc::new(self.spec);
        let count = spec.labels.len();
        let focus = own_focus(id.clone(), window, cx);
        let hover = window.use_keyed_state((id.clone(), "hover"), cx, |_, _| Hover::default());
        let focused = focus.is_focused(window) && window.last_input_was_keyboard();

        // New values move from the old ones. Long lists change at once.
        let few = count * spec.series.len() <= 120;
        let move_on = over(400, ease());
        let shown: Vec<Vec<f32>> = (0..spec.series.len())
            .map(|s| {
                let values = (0..count).map(|i| {
                    let value = spec.value(s, i);
                    if !few {
                        return value;
                    }
                    let key = ElementId::from((id.clone(), format!("{s}-{i}")));
                    toward(key, "value", value, move_on.clone(), window, cx)
                });
                values.collect()
            })
            .collect();

        // The scale follows the new values, not those on the way there.
        let goal: Vec<Vec<f32>> = (0..spec.series.len())
            .map(|s| (0..count).map(|i| spec.value(s, i)).collect())
            .collect();
        let (low, high, marks) = draw::range(&spec, &goal);
        let scale = |name| ElementId::from((id.clone(), name));
        let low = toward(scale("low"), "scale", low, move_on.clone(), window, cx);
        let high = toward(scale("high"), "scale", high, move_on, window, cx);

        let (active, last, pointer, tip, plan) = {
            let h = hover.read(cx);
            let active = h.active.filter(|i| *i < count && (!h.keys || focused));
            (active, h.last, h.pointer, h.tip, h.plan.clone())
        };
        let lifts: Vec<f32> = (0..if spec.lift { count } else { 0 })
            .map(|i| {
                let up = f32::from((active == Some(i)) as u8);
                let key = ElementId::from((id.clone(), format!("lift-{i}")));
                toward(key, "lift", up, t.quick(), window, cx)
            })
            .collect();

        // Lines, areas and slices are drawn along their way. Bars grow.
        let (time, bend) = match spec.kind {
            ChartKind::Bar => (500, Easing::cubic_bezier(0.25, 0.1, 0.25, 1.)),
            _ => (900, Easing::cubic_bezier(0.42, 0., 0.3, 1.)),
        };
        let bend = bend.unwrap();
        let appear =
            Animation::new(Duration::from_millis(time)).with_easing(move |at| bend.sample(at));
        let picture = {
            let (spec, t, hover) = (spec.clone(), t.clone(), hover.clone());
            div()
                .absolute()
                .inset_0()
                .with_animation("appear", appear, move |el, grow| {
                    let (spec, t, hover) = (spec.clone(), t.clone(), hover.clone());
                    let (shown, lifts) = (shown.clone(), lifts.clone());
                    let range = (low, high, marks.clone());
                    let picture = canvas(
                        move |bounds, window, cx| {
                            let plan = Plan::new(&spec, range, bounds.size, &t, window);
                            let plan = Rc::new(plan);
                            hover.update(cx, |h, _| {
                                (h.plan, h.origin) = (Some(plan.clone()), bounds.origin)
                            });
                            (plan, spec, t, shown, lifts)
                        },
                        move |bounds, (plan, spec, t, shown, lifts), window, cx| {
                            let scene = draw::Scene {
                                spec: &spec,
                                plan: &plan,
                                t: &t,
                                shown: &shown,
                                lifts: &lifts,
                                active,
                                grow,
                                origin: bounds.origin,
                            };
                            paint(&scene, window, cx)
                        },
                    );
                    el.child(picture.size_full())
                })
        };

        let fade = presence(
            (id.clone(), "tip"),
            self.tooltip && active.is_some(),
            over(150, ease()),
            window,
            cx,
        );
        let tooltip = plan
            .filter(|_| fade.should_render() && last < count)
            .map(|plan| {
                let at = plan.place(&spec, last, pointer);
                let room = plan.size;
                // Beside the pointer, on the other side when there is no room.
                let beside = |at: Pixels, tip: Pixels, room: Pixels| {
                    let after = at + px(10.);
                    let before = at - px(10.) - tip;
                    if after + tip <= room || before < px(0.) {
                        after.min((room - tip).max(px(0.)))
                    } else {
                        before
                    }
                };
                let x = beside(at.x, tip.width, room.width);
                let y = beside(at.y, tip.height, room.height);
                // It glides, except when it just appeared.
                let fresh = fade.progress < 0.1;
                let glide = over(if fresh { 0 } else { 200 }, ease_out());
                let x = toward(id.clone(), "x", f32::from(x), glide.clone(), window, cx);
                let y = toward(id.clone(), "y", f32::from(y), glide, window, cx);
                let hover = hover.clone();
                let measure = canvas(
                    move |bounds, window, cx| {
                        hover.update(cx, |h, _| {
                            if h.tip != bounds.size {
                                h.tip = bounds.size;
                                window.refresh()
                            }
                        })
                    },
                    |_, _, _, _| (),
                );
                let label = self.tooltip_label.then(|| spec.labels[last].clone());
                div()
                    .absolute()
                    .left(px(x))
                    .top(px(y))
                    .opacity(fade.progress)
                    .child(tooltip(&spec, last, label, self.indicator, &t))
                    .child(measure.absolute().inset_0())
            });

        let said = active.map(|i| {
            let parts =
                spec.series.iter().enumerate().map(|(s, series)| {
                    format!("{} {}", series.name, (spec.format)(spec.value(s, i)))
                });
            let parts: Vec<_> = parts.collect();
            format!("{}: {}", spec.labels[i], parts.join(", "))
        });
        let leave = hover.clone();
        let body = div()
            .id("body")
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .role(gpui::Role::GraphicsDocument)
            .aria_label(self.name.unwrap_or("Chart".into()))
            .when_some(said, |el, said| el.aria_value(said))
            .when(self.tooltip, |el| {
                el.track_focus(&focus)
                    .on_mouse_move(follow(&hover, &spec))
                    .on_key_down(step(&hover, &spec))
                    .on_hover(move |over, _, cx| {
                        if !over {
                            leave.update(cx, |h, cx| {
                                h.active = None;
                                cx.notify()
                            })
                        }
                    })
            })
            .when(focused, |el| {
                let (color, width) = ring(&t, false, 1.);
                el.child(plate(t.radius.md).ring(color, width))
            })
            .child(picture)
            .children(tooltip);

        let legend = |place| {
            (self.legend == Some(place)).then(|| {
                let el = legend(&spec, &t);
                match place {
                    LegendPlace::Top => el.pb(px(12.)),
                    LegendPlace::Bottom => el.pt(px(12.)),
                }
            })
        };
        div()
            .id(self.id)
            .flex()
            .flex_col()
            .w_full()
            .aspect_ratio(if spec.kind.polar() && !spec.half() {
                1.
            } else {
                16. / 9.
            })
            .text_size(t.text.xs.size)
            .line_height(t.text.xs.line)
            .refine_style(&self.style)
            .children(legend(LegendPlace::Top))
            .child(body)
            .children(legend(LegendPlace::Bottom))
    }
}

fn follow(
    hover: &gpui::Entity<Hover>,
    spec: &Rc<Spec>,
) -> impl Fn(&MouseMoveEvent, &mut Window, &mut App) + 'static {
    let (hover, spec) = (hover.clone(), spec.clone());
    move |event, _, cx| {
        hover.update(cx, |h, cx| {
            let Some(plan) = h.plan.clone() else { return };
            let at = event.position - h.origin;
            let active = plan.hit(&spec, at);
            let moved = h.pointer != at && (active.is_some() || h.active.is_some());
            if moved || h.active != active {
                cx.notify()
            }
            (h.pointer, h.active, h.keys) = (at, active, false);
            h.last = active.unwrap_or(h.last);
        })
    }
}

/// The arrow keys go from value to value.
fn step(
    hover: &gpui::Entity<Hover>,
    spec: &Rc<Spec>,
) -> impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static {
    let (hover, spec) = (hover.clone(), spec.clone());
    move |event, _, cx| {
        let end = spec.labels.len().saturating_sub(1);
        let now = hover.read(cx).active;
        let to = match event.keystroke.key.as_str() {
            _ if event.keystroke.modifiers.modified() => return,
            "right" | "down" => Some(now.map_or(0, |i| (i + 1).min(end))),
            "left" | "up" => Some(now.map_or(end, |i| i.saturating_sub(1))),
            "home" => Some(0),
            "end" => Some(end),
            // Without a tooltip, Escape is for whatever holds the chart.
            "escape" if now.is_some() => None,
            _ => return,
        };
        cx.stop_propagation();
        hover.update(cx, |h, cx| {
            (h.active, h.keys) = (to, true);
            h.last = to.unwrap_or(h.last);
            if let (Some(i), Some(plan)) = (to, h.plan.clone()) {
                h.pointer = plan.anchor(&spec, i)
            }
            cx.notify()
        })
    }
}

fn tooltip(
    spec: &Spec,
    i: usize,
    label: Option<SharedString>,
    indicator: Indicator,
    t: &Theme,
) -> gpui::Div {
    let c = &t.color;
    // A single value takes its label beside the mark, which is then as high as both.
    let nest = spec.series.len() == 1
        && matches!(indicator, Indicator::Line | Indicator::Dashed)
        && label.is_some();
    let above = label.clone().filter(|_| !nest);
    let title = |label: SharedString| div().font_weight(MEDIUM).child(label);
    let tight = t.text.xs.size;
    let rows = spec.series.iter().enumerate().map(|(s, series)| {
        let color = spec.color(t, s, i);
        let name = if spec.kind.sliced() && spec.series.len() == 1 {
            spec.labels[i].clone()
        } else {
            series.name.clone()
        };
        let mark: Option<AnyElement> = match (series.icon, indicator) {
            (Some(icon), _) => Some(icon.draw(px(10.), c.muted_foreground).into_any_element()),
            (None, Indicator::None) => None,
            (None, Indicator::Dot) => Some(
                div()
                    .size(px(t.pick(8., 10.)))
                    .flex_none()
                    .rounded(t.pick(px(4.), t.radius.xs))
                    .bg(color)
                    .into_any_element(),
            ),
            (None, Indicator::Line) => Some(
                div()
                    .w(px(4.))
                    .flex_none()
                    .rounded(t.radius.xs)
                    .bg(color)
                    .into_any_element(),
            ),
            (None, Indicator::Dashed) => Some(draw::dashes(color).into_any_element()),
        };
        let centered = indicator == Indicator::Dot || series.icon.is_some();
        let words = div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .children(label.clone().filter(|_| nest).map(title))
            .child(div().text_color(c.muted_foreground).child(name));
        div()
            .flex()
            .gap(px(8.))
            .when(centered, |el| el.items_center())
            .children(mark)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .justify_between()
                    .gap(px(12.))
                    .map(|el| {
                        if nest {
                            el.items_end()
                        } else {
                            el.items_center()
                        }
                    })
                    .child(words)
                    .child(
                        div()
                            .font_family(t.pick(t.font.clone(), t.mono.clone()))
                            .font_weight(MEDIUM)
                            .child((spec.format)(spec.value(s, i))),
                    ),
            )
    });
    div()
        .relative()
        .flex()
        .flex_col()
        .gap(px(6.))
        .min_w(px(128.))
        .px(px(11.))
        .py(px(7.))
        .text_size(t.text.xs.size)
        .line_height(tight)
        .text_color(c.foreground)
        .whitespace_nowrap()
        .child(
            plate(t.pick(t.radius.md, t.radius.lg))
                .bg(t.pick(c.popover, c.background))
                .border(c.border.opacity(t.pick(1., 0.5)))
                .shadow(t.pick(Shadow::Md, Shadow::Xl)),
        )
        .children(above.map(|label| title(label).line_height(t.text.xs.line)))
        .children(rows)
}

fn legend(spec: &Spec, t: &Theme) -> gpui::Div {
    let c = &t.color;
    let slices = spec.kind.sliced() && spec.series.len() == 1;
    let names: Vec<(SharedString, Option<Icon>, Hsla)> = if slices {
        let labels = spec.labels.iter().enumerate();
        labels
            .map(|(i, name)| (name.clone(), None, spec.color(t, 0, i)))
            .collect()
    } else {
        let all = spec.series.iter().enumerate();
        all.map(|(s, one)| (one.name.clone(), one.icon, spec.color(t, s, 0)))
            .collect()
    };
    let items = names.into_iter().map(|(name, icon, color)| {
        let mark = match icon {
            Some(icon) => icon.draw(px(12.), c.muted_foreground).into_any_element(),
            None => div()
                .size(px(8.))
                .flex_none()
                .rounded(t.pick(px(4.), t.radius.xs))
                .bg(color)
                .into_any_element(),
        };
        div()
            .flex()
            .items_center()
            .gap(px(t.pick(5., 6.)))
            .child(mark)
            .child(name)
    });
    let el = div()
        .flex()
        .flex_none()
        .flex_wrap()
        .items_center()
        .gap(px(t.pick(12., 16.)));
    // Swift Charts puts its legend at the start, in quiet text.
    let el = if t.swift() && !spec.kind.polar() {
        el.text_color(c.muted_foreground)
    } else {
        el.justify_center()
    };
    el.children(items)
}

#[cfg(test)]
mod tests {
    use super::thousands;

    #[test]
    fn writes_numbers() {
        assert_eq!(thousands(0.), "0");
        assert_eq!(thousands(186.), "186");
        assert_eq!(thousands(1234.5), "1,234.5");
        assert_eq!(thousands(-1234567.), "-1,234,567");
        assert_eq!(thousands(-0.001), "0");
    }
}

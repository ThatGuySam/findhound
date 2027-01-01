//! Scrolls its children under a thin bar. In the Swift look it is the macOS overlay bar,
//! which shows while scrolling and gets wider under the pointer.
use super::dialog::part_id;
use super::*;
use gpui::{
    AnyElement, App, BorderStyle, Bounds, Context, DispatchPhase, ElementId, Entity, Hsla,
    IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels,
    Point, RenderOnce, ScrollHandle, StyleRefinement, Styled, Task, Window, canvas, div,
    linear_color_stop, linear_gradient, point, prelude::*, px, quad, size,
};
use std::time::Duration;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum ScrollAxis {
    #[default]
    Vertical,
    Horizontal,
    Both,
}

/// When the bars show.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ScrollBars {
    /// While the pointer is over the area. shadcn's default.
    Hover,
    /// While it scrolls, and under the pointer once shown. The default on a Mac.
    Scroll,
    /// Whenever there is more to see.
    Auto,
    Never,
}

#[derive(IntoElement)]
pub struct ScrollArea {
    id: ElementId,
    axis: ScrollAxis,
    bars: Option<ScrollBars>,
    handle: Option<ScrollHandle>,
    bordered: bool,
    fade: Option<Hsla>,
    focusable: bool,
    style: StyleRefinement,
    children: Vec<AnyElement>,
}

/// Give it a size with `h`, `w` or `size_full`.
pub fn scroll_area(id: impl Into<ElementId>) -> ScrollArea {
    ScrollArea {
        id: id.into(),
        axis: Default::default(),
        bars: None,
        handle: None,
        bordered: false,
        fade: None,
        focusable: true,
        style: Default::default(),
        children: vec![],
    }
}
impl ScrollArea {
    pub fn axis(mut self, axis: ScrollAxis) -> Self {
        self.axis = axis;
        self
    }
    pub fn bars(mut self, bars: ScrollBars) -> Self {
        self.bars = Some(bars);
        self
    }
    /// To read or set the position from outside.
    pub fn track_scroll(mut self, handle: &ScrollHandle) -> Self {
        self.handle = Some(handle.clone());
        self
    }
    pub fn bordered(mut self, bordered: bool) -> Self {
        self.bordered = bordered;
        self
    }
    /// Fade the content into this color at the ends where there is more of it.
    pub fn fade(mut self, background: Hsla) -> Self {
        self.fade = Some(background);
        self
    }
    /// Whether Tab stops at the area itself. Turn it off when everything in it can be reached.
    pub fn focusable(mut self, focusable: bool) -> Self {
        self.focusable = focusable;
        self
    }
}
impl Styled for ScrollArea {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
impl ParentElement for ScrollArea {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements)
    }
}

#[derive(Default)]
struct Bars {
    over: bool,
    over_bar: [bool; 2],
    /// Which bar is held, and how far into its thumb.
    held: Option<(usize, f32)>,
    last: Point<Pixels>,
    recent: bool,
    hide: Option<Task<()>>,
}
impl Bars {
    fn stay(&mut self, millis: u64, cx: &mut Context<Self>) {
        self.recent = true;
        self.hide = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(millis))
                .await;
            let _ = this.update(cx, |this, cx| {
                this.recent = false;
                cx.notify()
            });
        }));
    }
}

/// Length and start of the thumb on a track, for content of `view + more` scrolled by `at`.
fn thumb(track: f32, view: f32, more: f32, at: f32) -> (f32, f32) {
    let length = (track * view / (view + more).max(1.)).max(18.).min(track);
    let share = if more > 0. {
        (at / more).clamp(0., 1.)
    } else {
        0.
    };
    (length, (track - length) * share)
}

/// The other way: how far to scroll for a thumb that starts at `start`.
fn scrolled(track: f32, view: f32, more: f32, start: f32) -> f32 {
    let (length, _) = thumb(track, view, more, 0.);
    (start / (track - length).max(1.)).clamp(0., 1.) * more
}

/// What a bar needs to know about the area, as plain numbers along its direction.
#[derive(Clone, Copy)]
struct Along {
    track: f32,
    view: f32,
    more: f32,
    at: f32,
    from: f32,
}
fn along(handle: &ScrollHandle, bar: usize, room: f32) -> Along {
    let (bounds, more, at) = (handle.bounds(), handle.max_offset(), handle.offset());
    let pick = |p: Point<Pixels>| f32::from(if bar == 0 { p.y } else { p.x });
    let view = pick(point(bounds.size.width, bounds.size.height));
    Along {
        track: view - room,
        view,
        more: pick(more).abs(),
        at: -pick(at),
        from: pick(bounds.origin),
    }
}
fn go_to(handle: &ScrollHandle, bar: usize, to: f32) {
    let old = handle.offset();
    handle.set_offset(if bar == 0 {
        point(old.x, px(-to))
    } else {
        point(px(-to), old.y)
    })
}

impl RenderOnce for ScrollArea {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme().clone();
        let mac = t.swift();
        let own =
            window.use_keyed_state(part_id(&self.id, "scroll"), cx, |_, _| ScrollHandle::new());
        let handle = self.handle.unwrap_or_else(|| own.read(cx).clone());
        let bars = window.use_keyed_state(part_id(&self.id, "bars"), cx, |_, _| Bars::default());
        let when = self
            .bars
            .unwrap_or(t.pick(ScrollBars::Scroll, ScrollBars::Hover));
        let now = handle.offset();
        if bars.read(cx).last != now {
            bars.update(cx, |bars, cx| {
                bars.last = now;
                bars.stay(1000, cx)
            })
        }
        let axes: &[usize] = match self.axis {
            ScrollAxis::Vertical => &[0],
            ScrollAxis::Horizontal => &[1],
            ScrollAxis::Both => &[0, 1],
        };
        let (shown, over_bar, held) = {
            let b = bars.read(cx);
            let shown = match when {
                ScrollBars::Hover => b.over || b.held.is_some(),
                ScrollBars::Scroll => b.recent || b.held.is_some() || b.over_bar.contains(&true),
                ScrollBars::Auto => true,
                ScrollBars::Never => false,
            };
            (shown, b.over_bar, b.held)
        };
        // macOS fades its bars. In shadcn they come and go at once.
        let fading = over(t.pick(if shown { 80 } else { 250 }, 0), ease());
        let amount = f32::from(shown as u8);
        let amount = toward(self.id.clone(), "shown", amount, fading, window, cx);
        // Where both bars meet, each leaves the corner free.
        let corner = if axes.len() == 2 { 10. } else { 0. };
        let drawn: Vec<AnyElement> = axes
            .iter()
            .filter(|_| amount > 0.)
            .map(|&bar| {
                let key = part_id(&self.id, if bar == 0 { "bar-y" } else { "bar-x" });
                let wide = mac && (over_bar[bar] || held.is_some_and(|h| h.0 == bar));
                let grow = f32::from(wide as u8);
                let grow = toward(key.clone(), "wide", grow, t.quick(), window, cx);
                let room = t.pick(15., 10.);
                let skin = BarSkin {
                    // 10 wide with a clear border and 1 of padding leave 7 for the thumb.
                    thick: t.pick(6. + 4. * grow, 7.),
                    inset: t.pick(2., 1.),
                    thumb: t
                        .pick(t.color.muted_foreground, t.color.border)
                        .opacity(amount),
                    track: t.color.muted.opacity(grow * amount * 0.7),
                };
                let (press, hover) = (bars.clone(), bars.clone());
                let (at, painted) = (handle.clone(), handle.clone());
                let moving = bars.clone();
                let paint = canvas(
                    |_, _, _| (),
                    move |bounds, _, window, _| {
                        paint_bar(bar, bounds, &painted, corner, skin, window);
                        if held.is_some_and(|h| h.0 == bar) {
                            follow(bar, painted, corner, moving, window)
                        }
                    },
                )
                .absolute()
                .inset_0();
                div()
                    .id(key)
                    .absolute()
                    .map(|el| {
                        if bar == 0 {
                            el.top_0().bottom(px(corner)).right_0().w(px(room))
                        } else {
                            el.left_0().right(px(corner)).bottom_0().h(px(room))
                        }
                    })
                    .on_hover(move |over, _, cx| {
                        hover.update(cx, |b, cx| {
                            b.over_bar[bar] = *over;
                            if !*over {
                                b.stay(600, cx)
                            }
                            cx.notify()
                        })
                    })
                    .on_mouse_down(MouseButton::Left, move |event: &MouseDownEvent, _, cx| {
                        let a = along(&at, bar, corner);
                        if a.more <= 0. {
                            return;
                        }
                        cx.stop_propagation();
                        let pointer = f32::from(if bar == 0 {
                            event.position.y
                        } else {
                            event.position.x
                        }) - a.from;
                        let (length, start) = thumb(a.track, a.view, a.more, a.at);
                        let inside = pointer - start;
                        let grip = if (0. ..=length).contains(&inside) {
                            inside
                        } else {
                            // A press beside the thumb brings it there.
                            let start = pointer - length / 2.;
                            go_to(&at, bar, scrolled(a.track, a.view, a.more, start));
                            length / 2.
                        };
                        press.update(cx, |b, cx| {
                            b.held = Some((bar, grip));
                            cx.notify()
                        })
                    })
                    .child(paint)
                    .into_any_element()
            })
            .collect();

        let focus = own_focus(self.id.clone(), window, cx);
        let ringed = focus.is_focused(window) && window.last_input_was_keyboard();
        let lit = f32::from(ringed as u8);
        let lit = toward(self.id.clone(), "ring", lit, t.quick(), window, cx);
        let (ring_color, ring_width) = ring(&t, false, lit);
        let keyed = handle.clone();
        let down = self.axis != ScrollAxis::Horizontal;
        let viewport = div()
            .id("viewport")
            .flex_1()
            .min_h_0()
            .w_full()
            .track_scroll(&handle)
            .when(self.focusable, |el| el.track_focus(&focus))
            .map(|el| match self.axis {
                ScrollAxis::Vertical => el.overflow_y_scroll(),
                ScrollAxis::Horizontal => el.overflow_x_scroll(),
                ScrollAxis::Both => el.overflow_scroll(),
            })
            .on_key_down(move |event, window, cx| {
                let bar = match event.keystroke.key.as_str() {
                    "up" | "down" => 0,
                    "left" | "right" => 1,
                    _ => usize::from(!down),
                };
                let a = along(&keyed, bar, 0.);
                let page = a.view * 0.875;
                let to = match event.keystroke.key.as_str() {
                    "up" | "left" => a.at - 40.,
                    "down" | "right" => a.at + 40.,
                    "pageup" => a.at - page,
                    "pagedown" | "space" => a.at + page,
                    "home" => 0.,
                    "end" => a.more,
                    _ => return,
                };
                if event.keystroke.modifiers.modified() || a.more <= 0. {
                    return;
                }
                cx.stop_propagation();
                go_to(&keyed, bar, to.clamp(0., a.more));
                window.refresh()
            })
            .children(self.children);
        let fade = self.fade.map(|color| {
            let handle = handle.clone();
            canvas(
                |_, _, _| (),
                move |bounds, _, window, _| {
                    paint_fade(usize::from(!down), bounds, &handle, color, window)
                },
            )
            .absolute()
            .inset_0()
        });
        let inside = bars.clone();
        let mut outer = div();
        *outer.style() = self.style;
        outer
            .id(self.id)
            .relative()
            .flex()
            .flex_col()
            .on_hover(move |over, _, cx| {
                inside.update(cx, |b, cx| {
                    b.over = *over;
                    cx.notify()
                })
            })
            .when(self.bordered || lit > 0., |el| {
                let mut shape = plate(t.radius.md);
                if self.bordered {
                    shape = shape.border(t.color.border)
                }
                if lit > 0. {
                    shape = shape.ring(ring_color, ring_width)
                }
                el.child(shape)
            })
            .when(self.bordered, |el| el.p(px(1.)))
            .child(viewport)
            .children(fade)
            .children(drawn)
    }
}

#[derive(Clone, Copy)]
struct BarSkin {
    thick: f32,
    inset: f32,
    thumb: Hsla,
    track: Hsla,
}

/// Drawn from the sizes of this very frame, so it is never a step behind.
fn paint_bar(
    bar: usize,
    bounds: Bounds<Pixels>,
    handle: &ScrollHandle,
    corner: f32,
    skin: BarSkin,
    window: &mut Window,
) {
    let a = along(handle, bar, corner);
    if a.more <= 0.5 {
        return;
    }
    let (length, start) = thumb(a.track, a.view, a.more, a.at);
    let (inset, thick) = (skin.inset, skin.thick);
    let (right, bottom) = (bounds.right(), bounds.bottom());
    if skin.track.a > 0. {
        let band = px(thick + inset * 2.);
        let track = if bar == 0 {
            Bounds::new(
                point(right - band, bounds.top()),
                size(band, bounds.size.height),
            )
        } else {
            Bounds::new(
                point(bounds.left(), bottom - band),
                size(bounds.size.width, band),
            )
        };
        window.paint_quad(gpui::fill(track, skin.track));
    }
    let (long, start) = (px((length - inset * 2.).max(thick)), px(start + inset));
    let (thick, inset) = (px(thick), px(inset));
    let shape = if bar == 0 {
        Bounds::new(
            point(right - inset - thick, bounds.top() + start),
            size(thick, long),
        )
    } else {
        Bounds::new(
            point(bounds.left() + start, bottom - inset - thick),
            size(long, thick),
        )
    };
    window.paint_quad(quad(
        shape,
        thick / 2.,
        skin.thumb,
        px(0.),
        clear(),
        BorderStyle::Solid,
    ));
}

/// The thumb goes with the pointer until the button comes up.
fn follow(bar: usize, handle: ScrollHandle, corner: f32, bars: Entity<Bars>, window: &mut Window) {
    let held = bars.clone();
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
        let (Some((_, grip)), DispatchPhase::Capture) = (held.read(cx).held, phase) else {
            return;
        };
        let a = along(&handle, bar, corner);
        let pointer = if bar == 0 {
            event.position.y
        } else {
            event.position.x
        };
        let start = f32::from(pointer) - a.from - grip;
        go_to(&handle, bar, scrolled(a.track, a.view, a.more, start));
        window.refresh();
    });
    window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
        if phase == DispatchPhase::Capture {
            bars.update(cx, |b, cx| {
                b.held = None;
                b.stay(600, cx);
                cx.notify()
            })
        }
    });
}

/// GPUI has no masks, so this paints the background over both ends. They appear within the
/// first 96 points, as in shadcn's `scroll-fade`.
fn paint_fade(
    bar: usize,
    bounds: Bounds<Pixels>,
    handle: &ScrollHandle,
    color: Hsla,
    window: &mut Window,
) {
    let a = along(handle, bar, 0.);
    let most = (a.view * 0.12).min(40.);
    for (left, first) in [(a.at, true), (a.more - a.at, false)] {
        let long = px(most * ease_in_out().sample((left / 96.).clamp(0., 1.)));
        if long <= px(0.) {
            continue;
        }
        let (w, h) = (bounds.size.width, bounds.size.height);
        let (area, angle) = match (bar, first) {
            (0, true) => (Bounds::new(bounds.origin, size(w, long)), 180.),
            (0, false) => {
                let at = point(bounds.left(), bounds.bottom() - long);
                (Bounds::new(at, size(w, long)), 0.)
            }
            (_, true) => (Bounds::new(bounds.origin, size(long, h)), 90.),
            (_, false) => {
                let at = point(bounds.right() - long, bounds.top());
                (Bounds::new(at, size(long, h)), 270.)
            }
        };
        window.paint_quad(gpui::fill(
            area,
            linear_gradient(
                angle,
                linear_color_stop(color, 0.),
                linear_color_stop(color.opacity(0.), 1.),
            ),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thumb_and_back() {
        let (length, start) = thumb(200., 200., 600., 300.);
        assert_eq!((length, start), (50., 75.));
        assert_eq!(scrolled(200., 200., 600., start), 300.);
        // Long content still leaves something to grab.
        assert_eq!(thumb(200., 200., 100_000., 0.).0, 18.);
        assert_eq!(scrolled(200., 200., 600., 999.), 600.);
    }
}

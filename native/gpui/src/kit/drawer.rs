//! A panel that can also be pulled back out of the window. It moves like Vaul, which
//! shadcn's Drawer is made of.
use super::dialog::{Modal, Overlay, hold, overlay_api, part_id, with_trigger};
use super::sheet::{edge_panel, foot, glide, heading};
use super::*;
use gpui::{
    AnyElement, App, DispatchPhase, ElementId, Entity, IntoElement, MouseButton, MouseMoveEvent,
    MouseUpEvent, ParentElement, Pixels, Point, RenderOnce, Role, ScrollHandle, SharedString,
    Styled, Window, canvas, div, prelude::*, px,
};
use std::time::Instant;

#[derive(Default)]
struct Pull {
    from: Option<(Point<Pixels>, Instant)>,
    /// It moved enough to be more than a click.
    moved: bool,
    /// Towards the edge it came from, in points.
    by: f32,
}

/// Pulling further into the window gets harder and harder.
fn damped(by: f32) -> f32 {
    if by >= 0. {
        by
    } else {
        (-8. * ((-by + 1.).ln() - 2.)).min(0.)
    }
}

/// Let go after a quarter of its length or with a quick flick, and it leaves.
fn leaves(by: f32, length: f32, millis: f32) -> bool {
    by > 0. && (by / millis.max(1.) > 0.4 || by >= length * 0.25)
}

#[derive(IntoElement)]
pub struct Drawer {
    overlay: Overlay,
    edge: Edge,
    width: Pixels,
    limit: Option<Pixels>,
    handle: Option<bool>,
    handle_only: bool,
    inner_width: Option<Pixels>,
}

pub fn drawer(id: impl Into<ElementId>) -> Drawer {
    Drawer {
        overlay: Overlay::new(id.into()),
        edge: Edge::Bottom,
        width: px(384.),
        limit: None,
        handle: None,
        handle_only: false,
        inner_width: None,
    }
}
overlay_api!(Drawer);
impl Drawer {
    pub fn side(mut self, edge: Edge) -> Self {
        self.edge = edge;
        self
    }
    /// At the left and right: at most this wide, and never over three quarters of the window.
    pub fn width(mut self, width: impl Into<Pixels>) -> Self {
        self.width = width.into();
        self
    }
    /// At the top and bottom: at most this high, instead of 80% of the window.
    pub fn max_height(mut self, height: impl Into<Pixels>) -> Self {
        self.limit = Some(height.into());
        self
    }
    /// Keep everything inside in a centered column of this width.
    pub fn column(mut self, width: impl Into<Pixels>) -> Self {
        self.inner_width = Some(width.into());
        self
    }
    /// The grip at its end. Only a drawer at the bottom has one by default.
    pub fn handle(mut self, shown: bool) -> Self {
        self.handle = Some(shown);
        self
    }
    /// Only the grip pulls it. Use this when the content has things to drag.
    pub fn handle_only(mut self, only: bool) -> Self {
        self.handle_only = only;
        self
    }
}

/// Follows the pointer through the whole window until the button comes up.
fn follow(
    pull: Entity<Pull>,
    edge: Edge,
    length: f32,
    door: Door,
    dismissible: bool,
) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |_, _, window, cx| {
            if pull.read(cx).from.is_none() {
                return;
            }
            let held = pull.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                if phase != DispatchPhase::Capture {
                    return;
                }
                held.update(cx, |pull, cx| {
                    let Some((from, _)) = pull.from else { return };
                    let moved = event.position - from;
                    let by = f32::from(match edge {
                        Edge::Top => -moved.y,
                        Edge::Bottom => moved.y,
                        Edge::Left => -moved.x,
                        Edge::Right => moved.x,
                    });
                    if pull.moved || by.abs() > 3. {
                        pull.moved = true;
                        pull.by = damped(by);
                        cx.notify()
                    }
                })
            });
            window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture || event.button != MouseButton::Left {
                    return;
                }
                let now = cx.background_executor().now();
                let (moved, leave) = pull.update(cx, |pull, cx| {
                    let Some((_, since)) = pull.from.take() else {
                        return (false, false);
                    };
                    let moved = std::mem::take(&mut pull.moved);
                    let millis = now.saturating_duration_since(since).as_secs_f32() * 1000.;
                    let leave = dismissible && moved && leaves(pull.by, length, millis);
                    if !leave {
                        pull.by = 0.
                    }
                    cx.notify();
                    (moved, leave)
                });
                if moved {
                    // Otherwise the button that was grabbed gets a click.
                    cx.stop_propagation();
                }
                if leave {
                    door.set(false, window, cx)
                }
            });
        },
    )
    .absolute()
    .size_0()
}

impl RenderOnce for Drawer {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let o = self.overlay;
        let door = {
            let changed = o.changed.clone();
            super::dialog::door(&o.id, o.open, o.start, changed, window, cx)
        };
        let open = door.is_open(cx);
        let t = cx.theme().clone();
        let trigger = o.trigger.map(|build| build(door.clone()));
        let hold = hold(&o.id, open, true, window, cx);
        let shown = presence(part_id(&o.id, "shown"), open, glide(500), window, cx);
        let pull = window.use_keyed_state(part_id(&o.id, "pull"), cx, |_, _| Pull::default());
        if !shown.should_render() {
            if pull.read(cx).by != 0. {
                pull.update(cx, |pull, _| *pull = Pull::default())
            }
            return with_trigger(trigger, None);
        }
        let (by, pulling) = {
            let pull = pull.read(cx);
            (pull.by, pull.moved)
        };
        // At the pointer while pulled, then on its way back.
        let timing = glide(if pulling || by != 0. { 0 } else { 500 });
        let by = toward(part_id(&o.id, "by"), "pull", by, timing, window, cx);
        let out = 1. - shown.progress;
        let view = window.viewport_size();
        let edge = self.edge;
        let radius = t.pick(t.radius.xl, t.radius.lg);
        let surface = plate(radius)
            .bg(t.color.background)
            .border(t.color.border)
            .shadow(t.pick(Shadow::Lg, Shadow::None));
        // At the left and right shadcn's has straight corners.
        let radius = if edge.upright() && !t.swift() {
            px(0.)
        } else {
            radius
        };
        let (panel, length) = edge_panel(
            &o.id,
            edge,
            surface,
            radius,
            // It leaves from where it was let go.
            |n| px(by) + (n - px(by)) * out,
            window,
            cx,
        );
        let length = f32::from(length).max(1.);
        let shade = shown.progress * (1. - (by / length).clamp(0., 1.));
        let scroll =
            window.use_keyed_state(part_id(&o.id, "scroll"), cx, |_, _| ScrollHandle::new());
        let scroll = scroll.read(cx).clone();
        let centered = !edge.upright() && view.width < px(768.);
        let heading = heading(
            o.title.clone(),
            o.description.clone(),
            if view.width < px(768.) { 2. } else { 6. },
            centered,
            cx,
        );
        let content = o.content.map(|build| {
            div()
                .id("content")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .track_scroll(&scroll)
                .px(px(16.))
                .child(build(door.clone(), window, cx))
        });
        let footer = o.footer.map(|build| {
            let buttons = build(door.clone(), window, cx);
            foot(&t, buttons)
        });
        let grab = {
            let (pull, scroll) = (pull.clone(), scroll.clone());
            move |at: Point<Pixels>, by_handle: bool, cx: &mut App| {
                // A list that is scrolled down goes up first.
                if !by_handle && edge == Edge::Bottom && scroll.offset().y < px(0.) {
                    return;
                }
                let now = cx.background_executor().now();
                pull.update(cx, |pull, cx| {
                    pull.from = Some((at, now));
                    cx.notify()
                })
            }
        };
        let handle = self.handle.unwrap_or(edge == Edge::Bottom).then(|| {
            let (long, thick) = t.pick((36., 5.), (100., 8.));
            let color = t.pick(t.color.pressed, t.color.muted);
            let grip = div()
                .rounded_full()
                .bg(color)
                .w(px(if edge.upright() { thick } else { long }))
                .h(px(if edge.upright() { long } else { thick }));
            let grab = grab.clone();
            let room = t.pick(8., 16.);
            div()
                .id("handle")
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .map(|el| match edge {
                    Edge::Bottom => el.pt(px(room)),
                    Edge::Top => el.pb(px(room)),
                    Edge::Left => el.absolute().top_0().bottom_0().right(px(room / 2.)),
                    Edge::Right => el.absolute().top_0().bottom_0().left(px(room / 2.)),
                })
                .when(open, |el| {
                    el.on_mouse_down(MouseButton::Left, move |event, _, cx| {
                        grab(event.position, true, cx)
                    })
                })
                .child(grip)
        });
        let (first, last) = if edge == Edge::Top {
            (None, handle)
        } else {
            (handle, None)
        };
        let column = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .when_some(self.inner_width, |el, width| el.max_w(width).mx_auto())
            .children(heading)
            .children(content)
            .children(footer);
        let panel = panel
            .id("panel")
            .map(|el| {
                if edge.upright() {
                    el.w(self.width.min(view.width * 0.75))
                } else {
                    el.max_h(self.limit.unwrap_or(view.height * 0.8))
                }
            })
            .text_size(t.text.sm.size)
            .line_height(t.text.sm.line)
            .text_color(t.color.foreground)
            .when(open, |el| {
                el.occlude().when(!self.handle_only, |el| {
                    el.on_mouse_down(MouseButton::Left, move |event, _, cx| {
                        grab(event.position, false, cx)
                    })
                })
            })
            .children(first)
            .child(column)
            .children(last)
            .child(follow(pull, edge, length, door.clone(), o.dismissible));
        let modal = Modal {
            id: o.id,
            role: Role::Dialog,
            label: o.title,
            description: o.description,
            door,
            hold,
            escape: o.dismissible,
            outside: o.dismissible,
            enter: None,
            shade,
        };
        with_trigger(trigger, Some(modal.show(panel, cx)))
    }
}

#[cfg(test)]
mod tests {
    use super::{damped, leaves};

    #[test]
    fn pulling_back_and_letting_go() {
        assert_eq!(damped(40.), 40.);
        assert!(damped(-100.) < 0. && damped(-100.) > -30.);
        assert!(leaves(100., 300., 900.));
        assert!(leaves(30., 300., 50.));
        assert!(!leaves(30., 300., 900.));
        assert!(!leaves(-50., 300., 10.));
    }
}

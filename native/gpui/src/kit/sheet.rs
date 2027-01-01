//! A panel that slides in from an edge of the window.
use super::dialog::{Modal, Overlay, corner_close, hold, overlay_api, part_id, with_trigger};
use super::*;
use gpui::{
    AnyElement, App, Corners, Div, ElementId, IntoElement, ParentElement, Pixels, RenderOnce, Role,
    SharedString, Styled, Window, canvas, div, prelude::*, px,
};
use gpui_base::{Easing, Transition};

/// The edge of the window something comes from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Edge {
    Top,
    #[default]
    Right,
    Bottom,
    Left,
}
impl Edge {
    /// It spans the height of the window, so it has a width of its own.
    pub fn upright(self) -> bool {
        matches!(self, Edge::Left | Edge::Right)
    }
}

/// Starts fast and settles slowly, like the panels of iOS.
pub(super) fn glide(millis: u64) -> Transition {
    over(millis, Easing::cubic_bezier(0.32, 0.72, 0., 1.).unwrap())
}

/// How far the panel's surface goes on outside the window, so that pulling it further in
/// shows no gap.
const BEYOND: Pixels = px(120.);

/// A panel at an edge, moved out by what `out` says about its own length. Also returns that
/// length, which is known from the second frame on.
pub(super) fn edge_panel(
    id: &ElementId,
    edge: Edge,
    surface: Plate,
    radius: Pixels,
    out: impl FnOnce(Pixels) -> Pixels,
    window: &mut Window,
    cx: &mut App,
) -> (Div, Pixels) {
    let length = window.use_keyed_state(part_id(id, "length"), cx, |_, _| px(0.));
    let view = window.viewport_size();
    let known = *length.read(cx);
    let away = if known == px(0.) {
        if edge.upright() {
            view.width
        } else {
            view.height
        }
    } else {
        out(known)
    };
    let (none, r) = (px(0.), radius);
    let corners = |top_left, top_right, bottom_right, bottom_left| Corners {
        top_left,
        top_right,
        bottom_right,
        bottom_left,
    };
    let back = div().absolute().inset_0();
    let (back, corners) = match edge {
        Edge::Top => (back.top(-BEYOND), corners(none, none, r, r)),
        Edge::Right => (back.right(-BEYOND), corners(r, none, none, r)),
        Edge::Bottom => (back.bottom(-BEYOND), corners(r, r, none, none)),
        Edge::Left => (back.left(-BEYOND), corners(none, r, r, none)),
    };
    // The line goes around and stays out of sight at the edge and, when a side panel has no
    // round corners, above and below.
    let back = if edge.upright() && radius == none {
        back.top(px(-1.)).bottom(px(-1.))
    } else if radius == none {
        back.left(px(-1.)).right(px(-1.))
    } else {
        back
    };
    let measure = canvas(
        move |bounds, _, cx| {
            let now = if edge.upright() {
                bounds.size.width
            } else {
                bounds.size.height
            };
            if *length.read(cx) != now {
                length.update(cx, |length, cx| {
                    *length = now;
                    cx.notify()
                })
            }
        },
        |_, _, _, _| (),
    )
    .absolute()
    .inset_0();
    let panel = div()
        .absolute()
        .flex()
        .flex_col()
        .map(|el| match edge {
            Edge::Top => el.left_0().right_0().top(-away),
            Edge::Right => el.top_0().bottom_0().right(-away),
            Edge::Bottom => el.left_0().right_0().bottom(-away),
            Edge::Left => el.top_0().bottom_0().left(-away),
        })
        .child(back.child(surface.corners(corners)))
        .child(measure);
    (panel, known)
}

/// Title, description, content and buttons, the same in a Sheet and a Drawer.
pub(super) fn heading(
    title: Option<SharedString>,
    description: Option<SharedString>,
    gap: f32,
    centered: bool,
    cx: &App,
) -> Option<Div> {
    let t = cx.theme();
    (title.is_some() || description.is_some()).then(|| {
        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(t.pick(4., gap)))
            .p(px(16.))
            .when(centered, |el| el.text_center())
            .children(title.map(|title| {
                let base = t.text.base;
                div()
                    .text_size(t.pick(px(15.), base.size))
                    .line_height(t.pick(px(20.), base.line))
                    .font_weight(SEMIBOLD)
                    .child(title)
            }))
            .children(description.map(|text| {
                div()
                    .text_size(t.text.sm.size)
                    .line_height(t.text.sm.line)
                    .text_color(t.color.muted_foreground)
                    .child(text)
            }))
    })
}

/// The first button is the main one: on top in shadcn, at the right on a Mac.
pub(super) fn foot(t: &Theme, buttons: Vec<AnyElement>) -> Div {
    div()
        .mt_auto()
        .flex()
        .flex_none()
        .map(|el| {
            if t.swift() {
                el.flex_row_reverse()
            } else {
                el.flex_col()
            }
        })
        .gap(px(8.))
        .p(px(16.))
        .children(buttons)
}

#[derive(IntoElement)]
pub struct Sheet {
    overlay: Overlay,
    edge: Edge,
    width: Pixels,
    limit: Option<Pixels>,
    background: Option<gpui::Hsla>,
    bare: bool,
}

pub fn sheet(id: impl Into<ElementId>) -> Sheet {
    Sheet {
        overlay: Overlay::new(id.into()),
        edge: Edge::Right,
        width: px(384.),
        limit: None,
        background: None,
        bare: false,
    }
}
overlay_api!(Sheet);
impl Sheet {
    pub fn side(mut self, edge: Edge) -> Self {
        self.edge = edge;
        self
    }
    /// At the left and right: at most this wide, and never over three quarters of the window.
    pub fn width(mut self, width: impl Into<Pixels>) -> Self {
        self.width = width.into();
        self
    }
    /// At the top and bottom: at most this high. The content scrolls.
    pub fn max_height(mut self, height: impl Into<Pixels>) -> Self {
        self.limit = Some(height.into());
        self
    }
    pub fn close_button(mut self, shown: bool) -> Self {
        self.overlay.close_button = shown;
        self
    }
    pub fn background(mut self, color: gpui::Hsla) -> Self {
        self.background = Some(color);
        self
    }
    /// Only the content, without heading, padding and scrolling. The title is still what
    /// screen readers say.
    pub fn bare(mut self) -> Self {
        self.bare = true;
        self.overlay.close_button = false;
        self
    }
}

impl RenderOnce for Sheet {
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
        let timing = match (t.swift(), open) {
            (true, _) => glide(350),
            (_, true) => over(500, ease_in_out()),
            _ => over(300, ease_in_out()),
        };
        let shown = presence(part_id(&o.id, "shown"), open, timing, window, cx);
        let shade = presence(part_id(&o.id, "shade"), open, t.pop(), window, cx);
        if !shown.should_render() {
            return with_trigger(trigger, None);
        }
        let out = 1. - shown.progress;
        let view = window.viewport_size();
        let surface = plate(px(0.))
            .bg(self.background.unwrap_or(t.color.background))
            .border(t.color.border)
            .shadow(Shadow::Lg);
        let none = px(0.);
        let (panel, _) = edge_panel(
            &o.id,
            self.edge,
            surface,
            none,
            |n| n * out,
            window,
            cx,
        );
        let heading = (!self.bare)
            .then(|| heading(o.title.clone(), o.description.clone(), 6., false, cx))
            .flatten();
        let bare = self.bare;
        let content = o.content.map(|build| {
            let content = build(door.clone(), window, cx);
            if bare {
                return div().size_full().child(content).into_any_element();
            }
            div()
                .id("content")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .px(px(16.))
                .child(content)
                .into_any_element()
        });
        let footer = o.footer.map(|build| {
            let buttons = build(door.clone(), window, cx);
            foot(&t, buttons)
        });
        let close = o.close_button.then(|| corner_close(&door, window, cx));
        let panel = panel
            .id("panel")
            .map(|el| {
                if self.edge.upright() {
                    el.w(self.width.min(view.width * 0.75))
                } else {
                    el.max_h(self.limit.unwrap_or(view.height))
                }
            })
            .gap(px(if bare { 0. } else { 16. }))
            .text_size(t.text.sm.size)
            .line_height(t.text.sm.line)
            .text_color(t.color.foreground)
            .when(open, |el| el.occlude())
            .children(heading)
            .children(content)
            .children(footer)
            .children(close);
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
            shade: shade.progress,
        };
        with_trigger(trigger, Some(modal.show(panel, cx)))
    }
}

//! shadcn's Dialog, and the panel macOS shows over a window. Sheet, Drawer and Alert dialog
//! use the same parts from here.
use super::*;
use gpui::{
    AnyElement, App, ClickEvent, CursorStyle, ElementId, Entity, FocusHandle, IntoElement,
    MouseButton, ParentElement, Pixels, RenderOnce, Role, SharedString, Styled, WeakFocusHandle,
    Window, div, prelude::*, px,
};
use std::rc::Rc;

pub(super) type Changed = Rc<dyn Fn(bool, &mut Window, &mut App)>;
type Run = Rc<dyn Fn(&mut Window, &mut App)>;

/// Opens and closes one thing, such as a dialog. Content and triggers get a copy.
#[derive(Clone)]
pub struct Door {
    own: Entity<bool>,
    fixed: Option<bool>,
    changed: Option<Changed>,
}

/// `fixed` is the caller's own value, if it keeps one. Otherwise the door remembers, and
/// begins with `start`.
pub(super) fn door(
    id: &ElementId,
    fixed: Option<bool>,
    start: bool,
    changed: Option<Changed>,
    window: &mut Window,
    cx: &mut App,
) -> Door {
    Door {
        own: window.use_keyed_state(part_id(id, "door"), cx, |_, _| start),
        fixed,
        changed,
    }
}

impl Door {
    pub fn is_open(&self, cx: &App) -> bool {
        self.fixed.unwrap_or(*self.own.read(cx))
    }
    pub fn set(&self, open: bool, window: &mut Window, cx: &mut App) {
        if self.is_open(cx) == open {
            return;
        }
        if self.fixed.is_none() {
            self.own.update(cx, |own, cx| {
                *own = open;
                cx.notify()
            });
        }
        if let Some(changed) = &self.changed {
            changed(open, window, cx)
        }
    }
    pub fn toggle(&self, window: &mut Window, cx: &mut App) {
        self.set(!self.is_open(cx), window, cx)
    }
    /// For `on_click` of a button that opens it.
    pub fn opens(&self) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        let door = self.clone();
        move |_, window, cx| door.set(true, window, cx)
    }
    /// For `on_click` of a button that closes it.
    pub fn closes(&self) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        let door = self.clone();
        move |_, window, cx| door.set(false, window, cx)
    }
}

/// The id of a piece of an element.
pub(super) fn part_id(id: &ElementId, name: &'static str) -> ElementId {
    ElementId::NamedChild(std::sync::Arc::new(id.clone()), name.into())
}

type Trigger = Box<dyn FnOnce(Door) -> AnyElement>;
type Content = Box<dyn FnOnce(Door, &mut Window, &mut App) -> AnyElement>;
type Footer = Box<dyn FnOnce(Door, &mut Window, &mut App) -> Vec<AnyElement>>;

/// What Dialog, Sheet and Drawer have in common.
pub(super) struct Overlay {
    pub id: ElementId,
    pub trigger: Option<Trigger>,
    pub open: Option<bool>,
    pub start: bool,
    pub changed: Option<Changed>,
    pub title: Option<SharedString>,
    pub description: Option<SharedString>,
    pub content: Option<Content>,
    pub footer: Option<Footer>,
    pub close_button: bool,
    pub dismissible: bool,
}
impl Overlay {
    pub fn new(id: ElementId) -> Self {
        Self {
            id,
            trigger: None,
            open: None,
            start: false,
            changed: None,
            title: None,
            description: None,
            content: None,
            footer: None,
            close_button: true,
            dismissible: true,
        }
    }
    pub fn door(&self, window: &mut Window, cx: &mut App) -> Door {
        let changed = self.changed.clone();
        door(&self.id, self.open, self.start, changed, window, cx)
    }
}

/// The builder methods for a component with an `overlay: Overlay`.
macro_rules! overlay_api {
    ($name:ident) => {
        impl $name {
            /// The button that opens it: `.trigger(|door| button("x").on_click(door.opens()))`.
            pub fn trigger<E: IntoElement>(
                mut self,
                build: impl FnOnce(Door) -> E + 'static,
            ) -> Self {
                self.overlay.trigger = Some(Box::new(|door| build(door).into_any_element()));
                self
            }
            /// Keep the state yourself. Without this it opens from its trigger.
            pub fn open(mut self, open: bool) -> Self {
                self.overlay.open = Some(open);
                self
            }
            pub fn default_open(mut self, open: bool) -> Self {
                self.overlay.start = open;
                self
            }
            pub fn on_open_change(
                mut self,
                run: impl Fn(bool, &mut Window, &mut App) + 'static,
            ) -> Self {
                self.overlay.changed = Some(std::rc::Rc::new(run));
                self
            }
            pub fn title(mut self, title: impl Into<SharedString>) -> Self {
                self.overlay.title = Some(title.into());
                self
            }
            pub fn description(mut self, text: impl Into<SharedString>) -> Self {
                self.overlay.description = Some(text.into());
                self
            }
            /// Built only while it shows.
            pub fn content<E: IntoElement>(
                mut self,
                build: impl FnOnce(Door, &mut Window, &mut App) -> E + 'static,
            ) -> Self {
                self.overlay.content = Some(Box::new(|door, window, cx| {
                    build(door, window, cx).into_any_element()
                }));
                self
            }
            pub fn footer(
                mut self,
                build: impl FnOnce(Door, &mut Window, &mut App) -> Vec<AnyElement> + 'static,
            ) -> Self {
                self.overlay.footer = Some(Box::new(build));
                self
            }
            /// Whether Escape and a press outside close it.
            pub fn dismissible(mut self, dismissible: bool) -> Self {
                self.overlay.dismissible = dismissible;
                self
            }
        }
    };
}
pub(super) use overlay_api;

struct Held {
    /// Around everything, so that Tab stays inside.
    host: FocusHandle,
    inner: FocusHandle,
    before: Option<WeakFocusHandle>,
    open: bool,
}

/// Moves the focus in when something opens and back when it closes.
pub(super) struct Hold {
    host: FocusHandle,
    pub inner: FocusHandle,
}
pub(super) fn hold(
    id: &ElementId,
    open: bool,
    to_first: bool,
    window: &mut Window,
    cx: &mut App,
) -> Hold {
    let held = window.use_keyed_state(part_id(id, "hold"), cx, |_, cx| Held {
        host: cx.focus_handle(),
        inner: cx.focus_handle(),
        before: None,
        open: false,
    });
    let (host, inner, was) = {
        let h = held.read(cx);
        (h.host.clone(), h.inner.clone(), h.open)
    };
    if open && !was {
        let before = window.focused(cx).map(|f| f.downgrade());
        held.update(cx, |h, _| {
            h.open = true;
            h.before = before;
        });
        let inner = inner.clone();
        // Its first control exists once this frame is drawn.
        window.on_next_frame(move |window, cx| {
            inner.focus(window, cx);
            if to_first {
                window.focus_next(cx);
                if !inner.contains_focused(window, cx) {
                    inner.focus(window, cx)
                }
            }
        });
        window.request_animation_frame();
    } else if !open && was {
        let before = held.update(cx, |h, _| {
            h.open = false;
            h.before.take()
        });
        let host = host.clone();
        window.defer(cx, move |window, cx| {
            // Leave it alone if the focus went elsewhere by itself.
            if host.contains_focused(window, cx)
                && let Some(before) = before.and_then(|b| b.upgrade())
            {
                before.focus(window, cx)
            }
        });
    }
    Hold { host, inner }
}

/// The layer over the window: a shade that closes it, and the panel.
pub(super) struct Modal {
    pub id: ElementId,
    pub role: Role,
    pub label: Option<SharedString>,
    pub description: Option<SharedString>,
    pub door: Door,
    pub hold: Hold,
    pub escape: bool,
    pub outside: bool,
    /// Runs on Return when no control inside used the key.
    pub enter: Option<Run>,
    /// How much of the shade shows, 0 to 1.
    pub shade: f32,
}

impl Modal {
    pub fn show(self, panel: impl IntoElement, cx: &mut App) -> AnyElement {
        let open = self.door.is_open(cx);
        let color = cx.theme().color.overlay;
        let (door, escape) = (self.door.clone(), self.escape);
        let enter = self.enter;
        // One inside another goes on top of it.
        let depth = gpui_base::layer_priority(0) / 1000;
        let shade = div()
            .id("shade")
            .absolute()
            .inset_0()
            .bg(color.opacity(self.shade))
            // The window works again as soon as it starts to leave.
            .when(open, |el| {
                el.occlude().when(self.outside, |el| {
                    let door = self.door.clone();
                    el.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        window.prevent_default();
                        cx.stop_propagation();
                        door.set(false, window, cx)
                    })
                })
            });
        let inner = div()
            .id(self.id)
            .absolute()
            .inset_0()
            .track_focus(&self.hold.inner)
            .on_key_down(move |event, window, cx| {
                if event.keystroke.modifiers.modified() {
                    return;
                }
                match event.keystroke.key.as_str() {
                    "escape" if escape => {
                        cx.stop_propagation();
                        door.set(false, window, cx)
                    }
                    "enter" => {
                        if let Some(enter) = &enter
                            && !event.is_held
                        {
                            cx.stop_propagation();
                            enter(window, cx)
                        }
                    }
                    _ => {}
                }
            })
            .child(shade)
            .child(panel);
        // Its own key bindings would take Return away from buttons, so keys are handled above.
        let mut host = gpui_base::Dialog::new(cx)
            .close_on_escape(false)
            .focus_handle(self.hold.host)
            .layer(depth, true)
            .popup(inner);
        if let Some(label) = self.label {
            host = host.accessibility_label(label);
        }
        if let Some(text) = self.description {
            host = host.accessibility_description(text);
        }
        if self.role == Role::AlertDialog {
            host = host.accessibility_id("alert");
        }
        host.into_any_element()
    }
}

/// A trigger with its overlay. Without a trigger it takes no room.
pub(super) fn with_trigger(
    trigger: Option<AnyElement>,
    overlay: Option<AnyElement>,
) -> impl IntoElement {
    div()
        .map(|el| {
            if trigger.is_some() {
                el.flex().flex_none()
            } else {
                el.absolute()
            }
        })
        .children(trigger)
        .children(overlay)
}

/// The cross in the corner of a dialog or a sheet.
pub(super) fn corner_close(
    of: &ElementId,
    door: &Door,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let id = part_id(of, "close");
    let focus = own_focus(id.clone(), window, cx);
    let (state, now) = feel(id.clone(), Some(&focus), window, cx);
    let t = cx.theme().clone();
    let quick = t.quick();
    let lit = toward(
        id.clone(),
        "ring",
        f32::from(now.ring as u8),
        quick.clone(),
        window,
        cx,
    );
    let shown = toward(
        id.clone(),
        "opacity",
        if now.over { 1. } else { 0.7 },
        quick,
        window,
        cx,
    );
    let base = div()
        .id(id)
        .absolute()
        .flex()
        .items_center()
        .justify_center()
        .track_focus(&focus)
        .feel(&state)
        .role(Role::Button)
        .aria_label("Close")
        .on_click(door.closes());
    if t.swift() {
        let fill = if now.down {
            t.color.pressed
        } else {
            t.color.control
        };
        let (color, width) = ring(&t, false, lit);
        return base
            .size(px(20.))
            .top(px(12.))
            .right(px(12.))
            .child(plate(px(10.)).bg(fill).ring(color, width))
            .child(Icon::X.draw(px(11.), t.color.muted_foreground));
    }
    base.size(px(16.))
        .top(px(16.))
        .right(px(16.))
        .opacity(shown)
        .child(
            // 2 wide, 2 away from the icon.
            div()
                .absolute()
                .inset(px(-2.))
                .child(plate(px(4.)).ring(t.color.ring.opacity(lit), px(2.))),
        )
        .child(Icon::X.draw(px(16.), t.color.foreground))
}

#[derive(IntoElement)]
pub struct Dialog {
    overlay: Overlay,
    width: Pixels,
    padded: bool,
    footer_close: bool,
}

pub fn dialog(id: impl Into<ElementId>) -> Dialog {
    Dialog {
        overlay: Overlay::new(id.into()),
        width: px(512.),
        padded: true,
        footer_close: false,
    }
}
overlay_api!(Dialog);
impl Dialog {
    /// At most this wide. It always keeps 16 to the edges of the window.
    pub fn width(mut self, width: impl Into<Pixels>) -> Self {
        self.width = width.into();
        self
    }
    /// The cross in the corner.
    pub fn close_button(mut self, shown: bool) -> Self {
        self.overlay.close_button = shown;
        self
    }
    /// A Close button at the end of the footer.
    pub fn footer_close(mut self, shown: bool) -> Self {
        self.footer_close = shown;
        self
    }
    /// Without padding the content reaches the edges, as in a command dialog.
    pub fn padded(mut self, padded: bool) -> Self {
        self.padded = padded;
        self
    }
}

impl RenderOnce for Dialog {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let o = self.overlay;
        let door = {
            let changed = o.changed.clone();
            door(&o.id, o.open, o.start, changed, window, cx)
        };
        let open = door.is_open(cx);
        let trigger = o.trigger.map(|build| build(door.clone()));
        let hold = hold(&o.id, open, true, window, cx);
        let timing = cx.theme().dialog();
        let shown = presence(part_id(&o.id, "shown"), open, timing, window, cx);
        if !shown.should_render() {
            return with_trigger(trigger, None);
        }
        let at = shown.progress;
        let modal = Modal {
            id: o.id.clone(),
            role: Role::Dialog,
            label: o.title.clone(),
            description: o.description.clone(),
            door: door.clone(),
            hold,
            escape: o.dismissible,
            outside: o.dismissible,
            enter: None,
            shade: at,
        };
        let t = cx.theme().clone();
        let view = window.viewport_size();
        // shadcn centers the heading and stacks the buttons in windows below 640.
        let narrow = view.width < px(640.) && !t.swift();
        let header = (o.title.is_some() || o.description.is_some()).then(|| {
            div()
                .flex()
                .flex_col()
                .gap(t.pick(px(6.), px(8.)))
                .when(narrow, |el| el.text_center())
                .children(o.title.map(|title| {
                    div()
                        .text_size(t.pick(px(15.), t.text.lg.size))
                        .line_height(t.pick(px(18.), t.text.lg.size))
                        .font_weight(SEMIBOLD)
                        .child(title)
                }))
                .children(o.description.map(|text| {
                    div()
                        .text_size(t.text.sm.size)
                        .line_height(t.text.sm.line)
                        .text_color(t.color.muted_foreground)
                        .child(text)
                }))
        });
        let content = o.content.map(|build| build(door.clone(), window, cx));
        let mut buttons = o
            .footer
            .map(|build| build(door.clone(), window, cx))
            .unwrap_or_default();
        if self.footer_close {
            buttons.push(
                button("footer-close")
                    .label("Close")
                    .variant(ButtonVariant::Outline)
                    .on_click(door.closes())
                    .into_any_element(),
            );
        }
        let close = o
            .close_button
            .then(|| corner_close(&o.id, &door, window, cx));
        let panel = div()
            .id("panel")
            .relative()
            .w(self.width.min(view.width - px(32.)))
            .flex()
            .flex_col()
            .gap(px(16.))
            .when(self.padded, |el| el.p(t.pick(px(20.), px(25.))))
            .text_size(t.text.sm.size)
            .line_height(t.text.sm.line)
            .text_color(t.color.foreground)
            .opacity(at)
            .cursor(CursorStyle::Arrow)
            .when(open, |el| el.occlude())
            .child(
                plate(t.radius.lg)
                    .bg(t.color.background)
                    .border(t.color.border)
                    .shadow(Shadow::Lg)
                    .scale(0.95 + 0.05 * at),
            )
            .children(header)
            .children(content)
            .when(!buttons.is_empty(), |el| {
                el.child(
                    div()
                        .flex()
                        .gap(px(8.))
                        .map(|el| {
                            if narrow {
                                el.flex_col_reverse()
                            } else {
                                el.justify_end()
                            }
                        })
                        .children(buttons),
                )
            })
            .children(close);
        let place = div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(panel);
        with_trigger(trigger, Some(modal.show(place, cx)))
    }
}

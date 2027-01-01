//! Toasts like Sonner's, which shadcn uses. In the Swift look they have the corners and
//! colors of a macOS notification.
//!
//! Put one `toaster("toaster")` last in the window's root. Then from anywhere:
//! `toast("Saved").kind(ToastKind::Success).show(window, cx)`.
use super::dialog::part_id;
use super::*;
use gpui::{
    AnyElement, AnyWindowHandle, App, AppContext, Context, DispatchPhase, ElementId, Entity,
    FocusHandle, Global, IntoElement, MouseButton, MouseMoveEvent, MouseUpEvent, ParentElement,
    Pixels, Point, RenderOnce, Role, SharedString, Styled, Task, TimedTransformation,
    Transformation, Window, anchored, canvas, deferred, div, point, prelude::*, px,
};
use std::{
    collections::HashMap,
    future::Future,
    rc::Rc,
    time::{Duration, Instant},
};

const WIDTH: f32 = 356.;
const GAP: f32 = 14.;
/// How long one stays, moves, and takes to leave.
const LIFE: Duration = Duration::from_millis(4000);
const MOVE: u64 = 400;
const LEAVE: u64 = 200;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToastKind {
    #[default]
    Default,
    Success,
    Info,
    Warning,
    Error,
    /// Has a spinner, and stays until it is replaced or dismissed.
    Loading,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ToastPosition {
    TopLeft,
    TopCenter,
    TopRight,
    BottomLeft,
    BottomCenter,
    #[default]
    BottomRight,
}
impl ToastPosition {
    pub const ALL: [Self; 6] = [
        Self::TopLeft,
        Self::TopCenter,
        Self::TopRight,
        Self::BottomLeft,
        Self::BottomCenter,
        Self::BottomRight,
    ];
    fn top(self) -> bool {
        matches!(self, Self::TopLeft | Self::TopCenter | Self::TopRight)
    }
    /// -1 at the left, 1 at the right.
    fn side(self) -> f32 {
        match self {
            Self::TopLeft | Self::BottomLeft => -1.,
            Self::TopCenter | Self::BottomCenter => 0.,
            _ => 1.,
        }
    }
    /// How far a swipe goes: freely to the nearest edges, hardly the other way.
    fn swipe(self, along: Axis, by: f32) -> f32 {
        let out = match along {
            Axis::Across => self.side(),
            Axis::Down if self.top() => -1.,
            Axis::Down => 1.,
        };
        if out * by > 0. {
            by
        } else {
            by / (1.5 + by.abs() / 20.)
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Axis {
    Across,
    Down,
}

/// Names a toast, to replace or dismiss it later.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ToastId(u64);

type Act = Rc<dyn Fn(&mut Window, &mut App)>;
type Draw = Rc<dyn Fn(ToastId, &mut Window, &mut App) -> AnyElement>;

#[derive(Clone)]
pub struct Toast {
    id: Option<ToastId>,
    kind: ToastKind,
    title: SharedString,
    description: Option<SharedString>,
    icon: Option<Icon>,
    action: Option<(SharedString, Act)>,
    cancel: Option<(SharedString, Act)>,
    custom: Option<Draw>,
    /// None uses the usual time.
    life: Option<Duration>,
    position: Option<ToastPosition>,
    dismissible: bool,
    close_button: bool,
    gone: Option<Rc<dyn Fn(&mut App)>>,
}

pub fn toast(title: impl Into<SharedString>) -> Toast {
    Toast {
        id: None,
        kind: ToastKind::Default,
        title: title.into(),
        description: None,
        icon: None,
        action: None,
        cancel: None,
        custom: None,
        life: None,
        position: None,
        dismissible: true,
        close_button: false,
        gone: None,
    }
}

impl Toast {
    /// Replace the toast with this id, if it is still there.
    pub fn id(mut self, id: ToastId) -> Self {
        self.id = Some(id);
        self
    }
    pub fn kind(mut self, kind: ToastKind) -> Self {
        self.kind = kind;
        self
    }
    pub fn description(mut self, text: impl Into<SharedString>) -> Self {
        self.description = Some(text.into());
        self
    }
    /// Instead of the icon of its kind.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }
    pub fn action(
        mut self,
        label: impl Into<SharedString>,
        run: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.action = Some((label.into(), Rc::new(run)));
        self
    }
    pub fn cancel(
        mut self,
        label: impl Into<SharedString>,
        run: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.cancel = Some((label.into(), Rc::new(run)));
        self
    }
    /// Draw all of it yourself. The title is still what screen readers say.
    pub fn custom<E: IntoElement>(
        mut self,
        draw: impl Fn(ToastId, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.custom = Some(Rc::new(move |id, window, cx| {
            draw(id, window, cx).into_any_element()
        }));
        self
    }
    /// How long it stays. `Duration::MAX` keeps it.
    pub fn duration(mut self, life: Duration) -> Self {
        self.life = Some(life);
        self
    }
    pub fn position(mut self, position: ToastPosition) -> Self {
        self.position = Some(position);
        self
    }
    /// Whether a swipe removes it.
    pub fn dismissible(mut self, dismissible: bool) -> Self {
        self.dismissible = dismissible;
        self
    }
    pub fn close_button(mut self, shown: bool) -> Self {
        self.close_button = shown;
        self
    }
    /// Runs once when it goes away, for whatever reason.
    pub fn on_dismiss(mut self, run: impl Fn(&mut App) + 'static) -> Self {
        self.gone = Some(Rc::new(run));
        self
    }
    pub fn show(self, window: &Window, cx: &mut App) -> ToastId {
        toasts(window, cx).update(cx, |toasts, cx| toasts.add(self, cx))
    }
    /// Show this while `work` runs, then what `done` makes of its result.
    pub fn promise<T: 'static>(
        self,
        work: impl Future<Output = T> + 'static,
        done: impl FnOnce(T) -> Toast + 'static,
        window: &Window,
        cx: &mut App,
    ) -> ToastId {
        let id = self.kind(ToastKind::Loading).show(window, cx);
        let toasts = toasts(window, cx);
        cx.spawn(async move |cx| {
            let result = work.await;
            toasts.update(cx, |toasts, cx| {
                toasts.add(done(result).id(id), cx);
            })
        })
        .detach();
        id
    }
}

/// Dismiss one toast, or all of them.
pub fn dismiss_toast(id: Option<ToastId>, window: &Window, cx: &mut App) {
    toasts(window, cx).update(cx, |toasts, cx| {
        for one in toasts.list.iter().map(|e| e.id).collect::<Vec<_>>() {
            if id.is_none_or(|id| id == one) {
                toasts.leave(one, (0., 0.), cx)
            }
        }
    })
}

#[derive(Default)]
struct PerWindow(HashMap<AnyWindowHandle, Entity<Toasts>>);
impl Global for PerWindow {}

fn toasts(window: &Window, cx: &mut App) -> Entity<Toasts> {
    let key = window.window_handle();
    if let Some(toasts) = cx.default_global::<PerWindow>().0.get(&key) {
        return toasts.clone();
    }
    let toasts = cx.new(|cx| Toasts {
        list: vec![],
        next: 0,
        open: None,
        pull: None,
        focus: std::array::from_fn(|_| cx.focus_handle()),
        paused: false,
        _wake: Task::ready(()),
    });
    let all = &mut cx.default_global::<PerWindow>().0;
    all.insert(key, toasts.clone());
    toasts
}

struct Entry {
    id: ToastId,
    toast: Toast,
    height: f32,
    /// What is left of its time, and since when that runs.
    left: Duration,
    since: Option<Instant>,
    /// When it began to leave, and the way a swipe sent it.
    leaving: Option<(Instant, (f32, f32))>,
}

struct Pull {
    id: ToastId,
    from: Point<Pixels>,
    since: Instant,
    axis: Option<Axis>,
    by: f32,
}

/// All toasts of a window, newest first.
struct Toasts {
    list: Vec<Entry>,
    next: u64,
    /// The stack under the pointer.
    open: Option<ToastPosition>,
    pull: Option<Pull>,
    /// One for each position, for keys while the focus is in a stack.
    focus: [FocusHandle; 6],
    paused: bool,
    _wake: Task<()>,
}

impl Toasts {
    fn add(&mut self, toast: Toast, cx: &mut Context<Self>) -> ToastId {
        let now = cx.background_executor().now();
        let left = match toast.life {
            Some(life) => life,
            None if toast.kind == ToastKind::Loading => Duration::MAX,
            None => LIFE,
        };
        let since = (!self.paused).then_some(now);
        let old = toast.id.and_then(|id| {
            self.list
                .iter_mut()
                .find(|e| e.id == id && e.leaving.is_none())
        });
        let id = if let Some(old) = old {
            (old.toast, old.left, old.since) = (toast, left, since);
            old.id
        } else {
            self.next += 1;
            let id = ToastId(self.next);
            let entry = Entry {
                id,
                toast,
                height: 0.,
                left,
                since,
                leaving: None,
            };
            self.list.insert(0, entry);
            id
        };
        self.wait(cx);
        id
    }

    fn leave(&mut self, id: ToastId, way: (f32, f32), cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        if let Some(entry) = self.list.iter_mut().find(|e| e.id == id)
            && entry.leaving.is_none()
        {
            entry.leaving = Some((now, way));
            if let Some(gone) = entry.toast.gone.clone() {
                cx.defer(move |cx| gone(cx))
            }
        }
        self.wait(cx)
    }

    /// The time stands still while someone looks at them.
    fn pause(&mut self, paused: bool, cx: &mut Context<Self>) {
        if self.paused == paused {
            return;
        }
        self.paused = paused;
        let now = cx.background_executor().now();
        for entry in &mut self.list {
            if let Some(since) = entry.since.take() {
                entry.left = entry
                    .left
                    .saturating_sub(now.saturating_duration_since(since));
            }
            if !paused {
                entry.since = Some(now)
            }
        }
        self.wait(cx)
    }

    /// Sleeps until the next one is due.
    fn wait(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let now = cx.background_executor().now();
        let due = |entry: &Entry| match (entry.leaving, entry.since) {
            (Some((at, _)), _) => Some(Duration::from_millis(LEAVE).saturating_sub(now - at)),
            (_, Some(at)) if entry.left < Duration::MAX => {
                Some(entry.left.saturating_sub(now - at))
            }
            _ => None,
        };
        self._wake = match self.list.iter().filter_map(due).min() {
            None => Task::ready(()),
            Some(time) => cx.spawn(async move |this, cx| {
                cx.background_executor().timer(time).await;
                let _ = this.update(cx, |this, cx| this.sweep(cx));
            }),
        };
    }

    fn sweep(&mut self, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        self.list.retain(|e| {
            e.leaving
                .is_none_or(|(at, _)| now - at < Duration::from_millis(LEAVE))
        });
        let over: Vec<_> = self
            .list
            .iter()
            .filter(|e| e.leaving.is_none() && e.since.is_some_and(|at| now - at >= e.left))
            .map(|e| e.id)
            .collect();
        for id in over {
            self.leave(id, (0., 0.), cx)
        }
        if self.list.is_empty() {
            self.open = None;
            self.pause(false, cx)
        }
        self.wait(cx)
    }
}

#[derive(IntoElement)]
pub struct Toaster {
    id: ElementId,
    position: ToastPosition,
    expand: bool,
    close_button: bool,
    visible: usize,
    offset: Pixels,
}

/// Where the toasts of this window appear. It goes last in the root.
pub fn toaster(id: impl Into<ElementId>) -> Toaster {
    Toaster {
        id: id.into(),
        position: ToastPosition::default(),
        expand: false,
        close_button: false,
        visible: 3,
        offset: px(24.),
    }
}
impl Toaster {
    pub fn position(mut self, position: ToastPosition) -> Self {
        self.position = position;
        self
    }
    /// Show them below each other all the time, not only under the pointer.
    pub fn expand(mut self, expand: bool) -> Self {
        self.expand = expand;
        self
    }
    pub fn close_button(mut self, shown: bool) -> Self {
        self.close_button = shown;
        self
    }
    pub fn visible_toasts(mut self, count: usize) -> Self {
        self.visible = count.max(1);
        self
    }
    /// Room to the edges of the window.
    pub fn offset(mut self, offset: impl Into<Pixels>) -> Self {
        self.offset = offset.into();
        self
    }
}

impl RenderOnce for Toaster {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let toasts = toasts(window, cx);
        // Redraws whoever holds the toaster when a toast comes or goes.
        let watch = toasts.clone();
        window.use_keyed_state(part_id(&self.id, "watch"), cx, |_, cx| {
            cx.observe(&watch, |_, _, cx| cx.notify()).detach()
        });
        let focus = toasts.read(cx).focus.clone();
        let keys = window.last_input_was_keyboard();
        let focused = focus.map(|f| keys && f.contains_focused(window, cx));
        let paused = {
            let t = toasts.read(cx);
            t.open.is_some() || t.pull.is_some() || focused.contains(&true)
        };
        if paused != toasts.read(cx).paused {
            toasts.update(cx, |t, cx| t.pause(paused, cx))
        }
        if toasts.read(cx).list.is_empty() {
            return div().absolute().into_any_element();
        }
        let view = window.viewport_size();
        let edge = if view.width < px(600.) {
            px(16.)
        } else {
            self.offset
        };
        let stacks = ToastPosition::ALL.map(|at| {
            let ids: Vec<usize> = {
                let list = &toasts.read(cx).list;
                (0..list.len())
                    .filter(|i| list[*i].toast.position.unwrap_or(self.position) == at)
                    .collect()
            };
            (!ids.is_empty())
                .then(|| self.stack(at, ids, &toasts, edge, focused[at as usize], window, cx))
        });
        // No id and no listeners, so the window below still gets every click.
        deferred(
            anchored().position(point(px(0.), px(0.))).child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .w(view.width)
                    .h(view.height)
                    .children(stacks.into_iter().flatten()),
            ),
        )
        .with_priority(gpui_base::TOP_PRIORITY)
        .into_any_element()
    }
}

/// Where one toast is in its stack.
struct Spot {
    front: bool,
    shown: bool,
    open: bool,
    /// Distance from the edge of the stack, height and scale.
    y: f32,
    height: f32,
    scale: f32,
}

impl Toaster {
    #[allow(clippy::too_many_arguments)]
    fn stack(
        &self,
        at: ToastPosition,
        which: Vec<usize>,
        toasts: &Entity<Toasts>,
        edge: Pixels,
        focused: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let view = window.viewport_size();
        let width = px(WIDTH).min(view.width - edge * 2.);
        let (open, heights, leaving) = {
            let t = toasts.read(cx);
            let pulled = t
                .pull
                .as_ref()
                .is_some_and(|p| which.iter().any(|i| t.list[*i].id == p.id));
            (
                self.expand || t.open == Some(at) || focused || pulled,
                which.iter().map(|i| t.list[*i].height).collect::<Vec<_>>(),
                which
                    .iter()
                    .map(|i| t.list[*i].leaving.is_some())
                    .collect::<Vec<_>>(),
            )
        };
        let live = || (0..which.len()).filter(|i| !leaving[*i]);
        let first = live().next().map_or(heights[0], |i| heights[i]);
        let count = live().count();
        let spot = |n: usize| {
            // One that leaves keeps its place, and the others close the gap.
            let before: Vec<usize> = live().filter(|i| *i < n).collect();
            let rank = before.len();
            let gaps = rank as f32 * GAP;
            let above: f32 = before.iter().map(|i| heights[*i]).sum();
            Spot {
                front: rank == 0,
                shown: rank < self.visible,
                open,
                y: if open { above + gaps } else { gaps },
                height: if open || rank == 0 { heights[n] } else { first },
                scale: if open { 1. } else { 1. - rank as f32 * 0.05 },
            }
        };
        let reach = if open {
            let shown: f32 = live().take(self.visible).map(|i| heights[i]).sum();
            // Never smaller than when closed, or it would open and close without end.
            shown.max(first) + GAP * count.min(self.visible).saturating_sub(1) as f32
        } else {
            first + GAP * count.min(self.visible).saturating_sub(1) as f32
        };
        // The newest is on top, so it is drawn last.
        let items: Vec<AnyElement> = (0..which.len())
            .rev()
            .map(|n| self.item(at, which[n], spot(n), toasts, width, window, cx))
            .collect();
        let (hovered, escape) = (toasts.clone(), toasts.clone());
        let focus = toasts.read(cx).focus[at as usize].clone();
        let middle = (view.width - width) / 2.;
        div()
            .id(("stack", at as usize))
            .absolute()
            .w(width)
            .h(px(reach))
            .map(|el| {
                if at.top() {
                    el.top(edge)
                } else {
                    el.bottom(edge)
                }
            })
            .map(|el| match at.side() {
                0. => el.left(middle),
                s if s < 0. => el.left(edge),
                _ => el.right(edge),
            })
            .when(count > 0, |el| el.occlude())
            .track_focus(&focus)
            .role(Role::Region)
            .aria_label("Notifications")
            .on_key_down(move |event, window, cx| {
                if event.keystroke.key == "escape" {
                    cx.stop_propagation();
                    window.blur(cx);
                    escape.update(cx, |t, cx| {
                        t.open = None;
                        cx.notify()
                    })
                }
            })
            .on_hover(move |over, _, cx| {
                let over = *over;
                hovered.update(cx, |t, cx| {
                    if over {
                        t.open = Some(at)
                    } else if t.open == Some(at) {
                        t.open = None
                    }
                    cx.notify()
                })
            })
            .children(items)
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn item(
        &self,
        at: ToastPosition,
        index: usize,
        spot: Spot,
        toasts: &Entity<Toasts>,
        width: Pixels,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let t = cx.theme().clone();
        let (id, toast, height, leaving, pull) = {
            let all = toasts.read(cx);
            let e = &all.list[index];
            let pull = all.pull.as_ref().filter(|p| p.id == e.id).map(|p| {
                let along = p.axis.unwrap_or(Axis::Across);
                (along, p.by)
            });
            (e.id, e.toast.clone(), e.height, e.leaving, pull)
        };
        let key = ElementId::from(("toast", id.0 as usize));
        let moving = || over(MOVE, ease());
        let mut go =
            |channel, to: f32, timing| toward(key.clone(), channel, to, timing, window, cx);
        let known = height > 0.;
        // Before it is measured there is nothing to move from.
        let settle = || if known { moving() } else { over(0, ease()) };
        let y = go("y", spot.y, settle());
        let h = go("height", spot.height, settle());
        let scale = go("scale", spot.scale, moving());
        let text = go("text", f32::from((spot.front || spot.open) as u8), moving());
        let seen = go("seen", f32::from(spot.shown as u8), moving());
        let (mut dx, mut dy) = match pull {
            Some((Axis::Across, by)) => (by, 0.),
            Some((Axis::Down, by)) => (0., by),
            None => (0., 0.),
        };
        if let Some((_, way)) = leaving {
            (dx, dy) = way
        }
        let back = || {
            over(
                if pull.is_some() || leaving.is_some() {
                    0
                } else {
                    MOVE
                },
                ease(),
            )
        };
        let dx = go("dx", dx, back());
        let dy = go("dy", dy, back());
        let timing = over(if leaving.is_some() { LEAVE } else { MOVE }, ease());
        let here = presence(
            part_id(&key, "here"),
            leaving.is_none() && known,
            timing,
            window,
            cx,
        )
        .progress;
        let gone = 1. - here;
        // Positive is towards the edge it came from.
        let mut sink = gone * height;
        let mut shift = dx;
        let down = if at.top() { -dy } else { dy };
        if let Some((_, way)) = leaving {
            if way != (0., 0.) {
                sink = gone * height * f32::from((way.1 != 0.) as u8);
                shift += gone * f32::from(width) * way.0.signum() * f32::from((way.0 != 0.) as u8);
            } else if !spot.front && !spot.open {
                sink = gone * height * 0.4;
            }
        }
        let place = y - sink - down + h * (1. - scale) / 2.;
        let inset = f32::from(width) * (1. - scale) / 2.;
        let swipes = toast.dismissible && toast.kind != ToastKind::Loading;

        let body = if let Some(draw) = toast.custom.clone() {
            draw(id, window, cx)
        } else {
            self.body(id, &toast, toasts, window, cx)
        };
        let sized = toasts.clone();
        let measure = canvas(
            move |bounds, window, cx| {
                let now = f32::from(bounds.size.height);
                sized.update(cx, |t, _| {
                    if let Some(e) = t.list.iter_mut().find(|e| e.id == id)
                        // Rounding to pixels differs with the position.
                        && (e.height - now).abs() > 0.6
                        && e.leaving.is_none()
                    {
                        e.height = now;
                        // A notification would get lost while drawing.
                        window.request_animation_frame()
                    }
                })
            },
            |_, _, _, _| (),
        )
        .absolute()
        .inset_0();
        let close = (toast.close_button || self.close_button)
            .then(|| close_button(id, toasts, window, cx))
            .filter(|_| spot.front || spot.open);
        let grab = toasts.clone();
        let custom = toast.custom.is_some();
        div()
            .id(key)
            .absolute()
            .left(px(inset + shift))
            .w(width * scale)
            .h(px(h * scale))
            .map(|el| {
                if at.top() {
                    el.top(px(place))
                } else {
                    el.bottom(px(place))
                }
            })
            .opacity(here * seen)
            .role(if toast.kind == ToastKind::Error {
                Role::Alert
            } else {
                Role::Status
            })
            .aria_label(match &toast.description {
                Some(more) => format!("{}. {more}", toast.title).into(),
                None => toast.title.clone(),
            })
            .when(leaving.is_none() && swipes, |el| {
                el.on_mouse_down(MouseButton::Left, move |event, _, cx| {
                    let now = cx.background_executor().now();
                    grab.update(cx, |t, cx| {
                        t.pull = Some(Pull {
                            id,
                            from: event.position,
                            since: now,
                            axis: None,
                            by: 0.,
                        });
                        cx.notify()
                    })
                })
            })
            .when(!custom, |el| {
                el.child(
                    plate(t.pick(t.radius.xl, t.radius.lg))
                        .bg(t.color.popover)
                        .border(t.color.border)
                        .shadow(Shadow::Toast),
                )
            })
            .child(
                // Keeps its own height, which the box above follows.
                div()
                    .absolute()
                    .left_0()
                    .top_0()
                    .w(width)
                    .opacity(text)
                    .child(measure)
                    .child(body),
            )
            .children(close)
            .children(pull.map(|_| follow(toasts.clone(), at)))
            .into_any_element()
    }

    fn body(
        &self,
        id: ToastId,
        toast: &Toast,
        toasts: &Entity<Toasts>,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let t = cx.theme().clone();
        let c = &t.color;
        let usual = match toast.kind {
            ToastKind::Default => None,
            ToastKind::Success => Some((Icon::CircleCheck, c.green)),
            ToastKind::Info => Some((Icon::Info, c.primary)),
            ToastKind::Warning => Some((Icon::TriangleAlert, c.orange)),
            ToastKind::Error => Some((Icon::OctagonX, c.destructive)),
            ToastKind::Loading => Some((Icon::LoaderCircle, c.muted_foreground)),
        };
        let icon = toast
            .icon
            .map(|i| (i, usual.map_or(c.foreground, |u| u.1)))
            .or(usual);
        let icon = icon.map(|(icon, color)| {
            let color = t.pick(color, c.popover_foreground);
            let mut svg = icon.draw(px(16.), color);
            if toast.kind == ToastKind::Loading && !still(cx) {
                let turn = Duration::from_secs(1);
                svg = svg.with_timed_transformation(TimedTransformation::rotation(
                    turn,
                    Transformation::default(),
                ));
            }
            div().flex_none().ml(px(-3.)).mr(px(4.)).child(svg)
        });
        let words = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap(px(2.))
            .child(
                div()
                    .font_weight(t.pick(SEMIBOLD, MEDIUM))
                    .line_height(px(19.5))
                    .child(toast.title.clone()),
            )
            .children(toast.description.clone().map(|text| {
                div()
                    .line_height(px(18.2))
                    .text_color(t.pick(
                        c.muted_foreground,
                        c.popover_foreground.opacity(t.mode(0.8, 0.92)),
                    ))
                    .child(text)
            }));
        let buttons = [
            toast.cancel.clone().map(|b| (b, false)),
            toast.action.clone().map(|b| (b, true)),
        ];
        let buttons = buttons.into_iter().flatten().map(|((label, run), main)| {
            let toasts = toasts.clone();
            small_button(
                ElementId::from((
                    if main { "toast-action" } else { "toast-cancel" },
                    id.0 as usize,
                )),
                label,
                main,
                move |window, cx| {
                    run(window, cx);
                    toasts.update(cx, |t, cx| t.leave(id, (0., 0.), cx))
                },
                window,
                cx,
            )
        });
        div()
            .flex()
            .items_center()
            .gap(px(6.))
            // The line around it is inside, as in CSS.
            .p(t.pick(px(14.), px(17.)))
            .text_size(px(13.))
            .text_color(c.popover_foreground)
            .children(icon)
            .child(words)
            .children(buttons)
            .into_any_element()
    }
}

/// Sonner's own button: 24 high, 12 medium.
fn small_button(
    id: ElementId,
    label: SharedString,
    main: bool,
    run: impl Fn(&mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    if cx.theme().swift() {
        return button(id)
            .label(label)
            .size(ButtonSize::Sm)
            .variant(if main {
                ButtonVariant::Default
            } else {
                ButtonVariant::Secondary
            })
            .on_click(move |_, window, cx| run(window, cx))
            .into_any_element();
    }
    let focus = own_focus(id.clone(), window, cx);
    let (state, now) = feel(id.clone(), Some(&focus), window, cx);
    let t = cx.theme().clone();
    let c = &t.color;
    let amount = toward(
        id.clone(),
        "ring",
        f32::from(now.ring as u8),
        t.quick(),
        window,
        cx,
    );
    let (color, text) = if main {
        (c.popover_foreground, c.popover)
    } else {
        (
            t.mode(gpui::black().opacity(0.08), gpui::white().opacity(0.3)),
            c.popover_foreground,
        )
    };
    div()
        .id(id)
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .h(px(24.))
        .px(px(8.))
        .text_size(px(12.))
        .line_height(px(16.))
        .font_weight(MEDIUM)
        .text_color(text)
        .role(Role::Button)
        .aria_label(label.clone())
        .track_focus(&focus)
        .feel(&state)
        .child(
            plate(px(4.))
                .bg(color)
                .ring(gpui::black().opacity(0.4 * amount), px(2.)),
        )
        .child(div().relative().child(label))
        .on_click(move |_, window, cx| run(window, cx))
        .into_any_element()
}

/// The round cross that overlaps the corner.
fn close_button(
    id: ToastId,
    toasts: &Entity<Toasts>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let key = ElementId::from(("toast-close", id.0 as usize));
    let focus = own_focus(key.clone(), window, cx);
    let (state, now) = feel(key.clone(), Some(&focus), window, cx);
    let t = cx.theme().clone();
    let c = &t.color;
    let back = if now.over {
        mix(c.foreground.alpha(1.), c.popover, t.mode(0.05, 0.12))
    } else {
        c.popover
    };
    let back = toward(key.clone(), "bg", back, t.quick(), window, cx);
    let (ring_color, wide) = ring(&t, false, f32::from(now.ring as u8));
    let toasts = toasts.clone();
    div()
        .id(key)
        .absolute()
        .left(px(-7.))
        .top(px(-7.))
        .size(px(20.))
        .flex()
        .items_center()
        .justify_center()
        .role(Role::Button)
        .aria_label("Close toast")
        .track_focus(&focus)
        .feel(&state)
        .child(
            plate(px(10.))
                .bg(back)
                .border(t.pick(c.input, c.border))
                .ring(ring_color, wide),
        )
        .child(Icon::X.draw(px(12.), c.popover_foreground))
        .on_click(move |_, _, cx| toasts.update(cx, |t, cx| t.leave(id, (0., 0.), cx)))
        .into_any_element()
}

/// Lets go after 45 points, or earlier with a flick.
fn flung(by: f32, millis: f32) -> bool {
    by.abs() >= 45. || by.abs() / millis.max(1.) > 0.11
}

fn follow(toasts: Entity<Toasts>, at: ToastPosition) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |_, _, window, _| {
            let held = toasts.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                if phase != DispatchPhase::Capture {
                    return;
                }
                held.update(cx, |t, cx| {
                    let Some(pull) = &mut t.pull else { return };
                    let moved = event.position - pull.from;
                    let (x, y) = (f32::from(moved.x), f32::from(moved.y));
                    if pull.axis.is_none() && x.abs().max(y.abs()) > 2. {
                        pull.axis = Some(if x.abs() > y.abs() {
                            Axis::Across
                        } else {
                            Axis::Down
                        })
                    }
                    if let Some(axis) = pull.axis {
                        pull.by = at.swipe(axis, if axis == Axis::Across { x } else { y });
                        cx.notify()
                    }
                })
            });
            window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                if phase != DispatchPhase::Capture || event.button != MouseButton::Left {
                    return;
                }
                let now = cx.background_executor().now();
                let moved = toasts.update(cx, |t, cx| {
                    let Some(pull) = t.pull.take() else {
                        return false;
                    };
                    cx.notify();
                    let Some(axis) = pull.axis else { return false };
                    let time = now.saturating_duration_since(pull.since).as_secs_f32() * 1000.;
                    // Only towards an edge, where a swipe moves freely.
                    let free = at.swipe(axis, pull.by) == pull.by;
                    if free && flung(pull.by, time) {
                        let way = if axis == Axis::Across {
                            (pull.by, 0.)
                        } else {
                            (0., pull.by)
                        };
                        t.leave(pull.id, way, cx)
                    }
                    true
                });
                if moved {
                    // Otherwise a button under the pointer gets a click.
                    cx.stop_propagation()
                }
            });
        },
    )
    .absolute()
    .size_0()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swipes_go_to_the_near_edges_only() {
        let at = ToastPosition::BottomRight;
        assert_eq!(at.swipe(Axis::Across, 60.), 60.);
        assert_eq!(at.swipe(Axis::Down, 60.), 60.);
        assert!(at.swipe(Axis::Across, -60.) > -20.);
        let at = ToastPosition::TopCenter;
        assert_eq!(at.swipe(Axis::Down, -60.), -60.);
        assert!(at.swipe(Axis::Across, 60.) < 20.);
        assert!(flung(50., 2000.) && flung(20., 100.) && !flung(20., 400.));
    }
}

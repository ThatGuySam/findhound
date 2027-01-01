//! shadcn's Popover, and the floating surface that every popup in the kit stands on: it
//! finds room next to its trigger, moves in and out, closes on Escape or a click elsewhere,
//! and gives the keyboard back to what had it before.
use super::*;
use gpui::{
    AnyElement, App, AvailableSpace, Bounds, ClickEvent, Corners, Element, ElementId, Entity,
    FocusHandle, Global, GlobalElementId, Hsla, InspectorElementId, IntoElement, KeyDownEvent,
    LayoutId, MouseButton, MouseDownEvent, ParentElement, PathBuilder, Pixels, Point, Position,
    RenderOnce, Role, SharedString, Size, Style, Styled, WeakFocusHandle, Window, canvas, deferred,
    div, point, prelude::*, px, size,
};
pub use gpui_base::Align as PopupAlign;
use gpui_base::{FocusTrapElement, POPUP_PRIORITY, PresencePhase, Transition, layer_priority};
use std::rc::Rc;

/// The side of the trigger a popup opens on. It takes the other one if there is no room.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PopupSide {
    Top,
    Right,
    #[default]
    Bottom,
    Left,
}
impl PopupSide {
    fn flip(self) -> Self {
        match self {
            Self::Top => Self::Bottom,
            Self::Right => Self::Left,
            Self::Bottom => Self::Top,
            Self::Left => Self::Right,
        }
    }
    fn upright(self) -> bool {
        matches!(self, Self::Top | Self::Bottom)
    }
    /// Away from the trigger.
    fn out(self) -> Point<f32> {
        match self {
            Self::Top => point(0., -1.),
            Self::Right => point(1., 0.),
            Self::Bottom => point(0., 1.),
            Self::Left => point(-1., 0.),
        }
    }
}

/// Popups keep this far from the edges of the window.
const MARGIN: Pixels = px(8.);

/// Where a popup goes relative to its trigger.
#[derive(Clone, Copy)]
struct Spot {
    side: PopupSide,
    align: PopupAlign,
    gap: Pixels,
    shift: Pixels,
}
impl Spot {
    /// How far a popup can reach on a side.
    fn room(&self, side: PopupSide, trigger: Bounds<Pixels>, window: Size<Pixels>) -> Pixels {
        let free = match side {
            PopupSide::Top => trigger.top(),
            PopupSide::Right => window.width - trigger.right(),
            PopupSide::Bottom => window.height - trigger.bottom(),
            PopupSide::Left => trigger.left(),
        };
        (free - self.gap - MARGIN).max(px(0.))
    }
    /// The largest popup there is room for, on whichever side is better.
    fn most(&self, trigger: Bounds<Pixels>, window: Size<Pixels>) -> Size<Pixels> {
        let best =
            self.room(self.side, trigger, window)
                .max(self.room(self.side.flip(), trigger, window));
        let all = size(window.width - MARGIN * 2., window.height - MARGIN * 2.);
        if self.side.upright() {
            size(all.width, best)
        } else {
            size(best, all.height)
        }
    }
    fn place(
        &self,
        trigger: Bounds<Pixels>,
        popup: Size<Pixels>,
        window: Size<Pixels>,
    ) -> (PopupSide, Point<Pixels>) {
        let need = if self.side.upright() {
            popup.height
        } else {
            popup.width
        };
        let (here, there) = (
            self.room(self.side, trigger, window),
            self.room(self.side.flip(), trigger, window),
        );
        let side = if need <= here || here >= there {
            self.side
        } else {
            self.side.flip()
        };
        let along = |start: Pixels, length: Pixels, own: Pixels| match self.align {
            PopupAlign::Start => start + self.shift,
            PopupAlign::Center => start + (length - own) / 2. + self.shift,
            PopupAlign::End => start + length - own - self.shift,
        };
        let x = along(trigger.left(), trigger.size.width, popup.width);
        let y = along(trigger.top(), trigger.size.height, popup.height);
        let at = match side {
            PopupSide::Top => point(x, trigger.top() - self.gap - popup.height),
            PopupSide::Right => point(trigger.right() + self.gap, y),
            PopupSide::Bottom => point(x, trigger.bottom() + self.gap),
            PopupSide::Left => point(trigger.left() - self.gap - popup.width, y),
        };
        let fit = |at: Pixels, own: Pixels, window: Pixels| {
            at.min(window - MARGIN - own)
                .max(MARGIN.min(window - own))
                .max(px(0.))
        };
        let at = point(
            fit(at.x, popup.width, window.width),
            fit(at.y, popup.height, window.height),
        );
        (side, at)
    }
}

/// Why a popup should close.
#[derive(Clone, Copy, Debug)]
pub enum Dismiss {
    Escape,
    /// A press elsewhere in the window.
    Outside(Point<Pixels>, MouseButton),
}

/// The pointer on a popup's trigger side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PopupArrow {
    /// A square turned 45°, as on shadcn's tooltips.
    Diamond,
    /// The wide one with soft shoulders of a macOS popover.
    Beak,
}

/// What a popup knows about its place when it draws its content.
#[derive(Clone, Copy, Debug)]
pub struct PopupRoom {
    pub trigger: Bounds<Pixels>,
    /// The largest it can get. Longer content has to scroll.
    pub most: Size<Pixels>,
    /// How much of the top is cut off when it covers its trigger near the window's edge.
    pub skip: Pixels,
}

/// For a list that opens over its trigger, so that the chosen item covers it.
#[derive(Clone, Copy, Debug)]
pub struct Cover {
    /// From the top of the popup to the middle of that item.
    pub middle: Pixels,
    /// How high the popup is with all of its content.
    pub height: Pixels,
}

/// The focus of a popup, and what had it before.
pub struct PopupFocus {
    pub focus: FocusHandle,
    before: Option<FocusHandle>,
    open: bool,
}
impl PopupFocus {
    pub fn new(cx: &mut App) -> Self {
        Self {
            focus: cx.focus_handle(),
            before: None,
            open: false,
        }
    }
    fn take(this: &Entity<Self>, inside: bool, window: &mut Window, cx: &mut App) {
        let before = window.focused(cx);
        let focus = this.update(cx, |this, _| {
            if before.as_ref() != Some(&this.focus) {
                this.before = before;
            }
            this.focus.clone()
        });
        if focus.contains_focused(window, cx) {
            return;
        }
        window.focus(&focus, cx);
        if inside {
            window.focus_next(cx);
            if !focus.contains_focused(window, cx) {
                window.focus(&focus, cx);
            }
        }
    }
    /// Call it in every frame. It moves the focus in when the popup opens, and back when it
    /// closes.
    pub(super) fn follow(
        this: &Entity<Self>,
        open: bool,
        keyboard: bool,
        inside: bool,
        window: &mut Window,
        cx: &mut App,
    ) {
        if this.read(cx).open == open {
            return;
        }
        let focus = this.update(cx, |this, _| {
            this.open = open;
            this.focus.clone()
        });
        let list = &mut cx.default_global::<OpenPopups>().0;
        list.retain(|f| f.upgrade().is_some_and(|f| f != focus));
        if open {
            list.push(focus.downgrade());
        }
        if !keyboard {
            return;
        }
        if open {
            let this = this.clone();
            window.defer(cx, move |window, cx| Self::take(&this, inside, window, cx));
        } else if focus.contains_focused(window, cx) {
            // Without motion the popup is gone after this frame, so look now.
            let before = this.update(cx, |this, _| this.before.take());
            window.defer(cx, move |window, cx| match before {
                Some(before) => window.focus(&before, cx),
                None => window.blur(cx),
            });
        }
    }
    /// Gives the keyboard back before the popup is gone, so that what a menu item does can
    /// move it somewhere else.
    pub fn release(this: &Entity<Self>, window: &mut Window, cx: &mut App) {
        let (focus, before) = this.update(cx, |this, _| {
            this.open = false;
            (this.focus.clone(), this.before.take())
        });
        if focus.contains_focused(window, cx) {
            match before {
                Some(before) => window.focus(&before, cx),
                None => window.blur(cx),
            }
        }
    }
}

/// Popups that are open now, so that one of them can tell whether another sits inside it.
#[derive(Default)]
struct OpenPopups(Vec<WeakFocusHandle>);
impl Global for OpenPopups {}

/// Whether a popup is open that belongs to something inside `focus`. A click or Escape is
/// for that one first.
pub fn popup_inside(focus: &FocusHandle, window: &Window, cx: &App) -> bool {
    let Some(open) = cx.try_global::<OpenPopups>() else {
        return false;
    };
    let mut open = open.0.iter().filter_map(|f| f.upgrade());
    open.any(|other| other != *focus && focus.contains(&other, window))
}

type Build = Box<dyn FnOnce(PopupRoom, &mut Window, &mut App) -> AnyElement>;
type OnDismiss = Rc<dyn Fn(Dismiss, &mut Window, &mut App)>;
type OnKey = Box<dyn Fn(&KeyDownEvent, &mut Window, &mut App) -> bool>;

/// A surface above everything else. Put it into a `relative()` parent, which becomes its
/// trigger, and draw it in every frame, also while it is closed.
#[derive(IntoElement)]
pub struct Floating {
    id: ElementId,
    open: bool,
    at: Option<Bounds<Pixels>>,
    spot: Spot,
    modal: bool,
    focus: Option<Entity<PopupFocus>>,
    keyboard: bool,
    through: bool,
    inside: bool,
    radius: Option<Pixels>,
    shadow: Shadow,
    grow: f32,
    cover: Option<Cover>,
    shield: Option<Rc<dyn Fn(Point<Pixels>, &mut Window, &mut App)>>,
    background: Option<Hsla>,
    border: Option<Hsla>,
    text: Option<Hsla>,
    arrow: Option<PopupArrow>,
    arrow_at: Option<Point<Pixels>>,
    slide: Option<Pixels>,
    timing: Option<Transition>,
    role: Role,
    name: Option<SharedString>,
    dismiss: Option<OnDismiss>,
    key: Option<OnKey>,
    hover: Option<Box<dyn Fn(&bool, &mut Window, &mut App)>>,
    placed: Option<Rc<dyn Fn(Bounds<Pixels>, &mut App)>>,
    build: Option<Build>,
}

pub fn floating(id: impl Into<ElementId>) -> Floating {
    Floating {
        id: id.into(),
        open: false,
        at: None,
        spot: Spot {
            side: PopupSide::Bottom,
            align: PopupAlign::Center,
            gap: px(4.),
            shift: px(0.),
        },
        modal: false,
        focus: None,
        keyboard: true,
        through: false,
        inside: false,
        radius: None,
        shadow: Shadow::Md,
        grow: 0.95,
        cover: None,
        shield: None,
        background: None,
        border: None,
        text: None,
        arrow: None,
        arrow_at: None,
        slide: None,
        timing: None,
        role: Role::Group,
        name: None,
        dismiss: None,
        key: None,
        hover: None,
        placed: None,
        build: None,
    }
}

impl Floating {
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }
    /// A place in the window to open at instead of the trigger, such as the pointer.
    pub fn at(mut self, at: Option<Bounds<Pixels>>) -> Self {
        self.at = at;
        self
    }
    pub fn side(mut self, side: PopupSide) -> Self {
        self.spot.side = side;
        self
    }
    pub fn align(mut self, align: PopupAlign) -> Self {
        self.spot.align = align;
        self
    }
    /// The space between trigger and popup.
    pub fn gap(mut self, gap: Pixels) -> Self {
        self.spot.gap = gap;
        self
    }
    /// Moves it along the trigger's edge, inwards from the side it aligns with.
    pub fn shift(mut self, shift: Pixels) -> Self {
        self.spot.shift = shift;
        self
    }
    /// Keeps the pointer away from the rest of the window. A click there only closes it.
    pub fn modal(mut self, modal: bool) -> Self {
        self.modal = modal;
        self
    }
    /// The popup's focus, for an owner that also moves it.
    pub fn track_focus(mut self, focus: &Entity<PopupFocus>) -> Self {
        self.focus = Some(focus.clone());
        self
    }
    /// Lets the pointer through to what it covers, as tooltips do.
    pub fn through(mut self) -> Self {
        self.through = true;
        self
    }
    /// Leaves the keyboard where it is.
    pub fn without_focus(mut self) -> Self {
        self.keyboard = false;
        self
    }
    /// Gives the keyboard to the first control inside when it opens.
    pub fn focus_inside(mut self) -> Self {
        self.inside = true;
        self
    }
    pub fn radius(mut self, radius: Pixels) -> Self {
        self.radius = Some(radius);
        self
    }
    pub fn shadow(mut self, shadow: Shadow) -> Self {
        self.shadow = shadow;
        self
    }
    /// The size it grows from, as a share of its full one.
    pub fn grow(mut self, from: f32) -> Self {
        self.grow = from;
        self
    }
    /// Opens over the trigger instead of beside it, if there is room for a few items.
    pub fn cover(mut self, cover: Option<Cover>) -> Self {
        self.cover = cover;
        self
    }
    /// Where the pointer moves outside of a modal popup.
    pub fn on_move_outside(
        mut self,
        run: impl Fn(Point<Pixels>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.shield = Some(Rc::new(run));
        self
    }
    /// Background, border and text, instead of a popover's.
    pub fn colors(mut self, background: Hsla, border: Hsla, text: Hsla) -> Self {
        self.background = Some(background);
        self.border = Some(border);
        self.text = Some(text);
        self
    }
    pub fn arrow(mut self, arrow: Option<PopupArrow>) -> Self {
        self.arrow = arrow;
        self
    }
    /// What the arrow points at, if it is only a part of the trigger.
    pub fn arrow_at(mut self, at: Option<Point<Pixels>>) -> Self {
        self.arrow_at = at;
        self
    }
    /// How far it comes from the trigger while it appears.
    pub fn slide(mut self, slide: Pixels) -> Self {
        self.slide = Some(slide);
        self
    }
    pub fn timing(mut self, timing: Transition) -> Self {
        self.timing = Some(timing);
        self
    }
    pub fn role(mut self, role: Role) -> Self {
        self.role = role;
        self
    }
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }
    pub fn on_dismiss(mut self, run: impl Fn(Dismiss, &mut Window, &mut App) + 'static) -> Self {
        self.dismiss = Some(Rc::new(run));
        self
    }
    /// Sees every key first. True means that it used it.
    pub fn on_key(
        mut self,
        run: impl Fn(&KeyDownEvent, &mut Window, &mut App) -> bool + 'static,
    ) -> Self {
        self.key = Some(Box::new(run));
        self
    }
    pub fn on_hover(mut self, run: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.hover = Some(Box::new(run));
        self
    }
    /// Tells where it ended up, in every frame.
    pub fn on_place(mut self, run: impl Fn(Bounds<Pixels>, &mut App) + 'static) -> Self {
        self.placed = Some(Rc::new(run));
        self
    }
    /// Draws the content. Only called while the popup can be seen.
    pub fn content<E: IntoElement>(
        mut self,
        build: impl FnOnce(PopupRoom, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.build = Some(Box::new(move |room, window, cx| {
            build(room, window, cx).into_any_element()
        }));
        self
    }
}

impl RenderOnce for Floating {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let key = |name: &'static str| {
            ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), name.into())
        };
        let hold = self.focus.take().unwrap_or_else(|| {
            window.use_keyed_state(key("focus"), cx, |_, cx| PopupFocus::new(cx))
        });
        let focus = hold.read(cx).focus.clone();
        PopupFocus::follow(&hold, self.open, self.keyboard, self.inside, window, cx);
        let t = cx.theme().clone();
        let timing = self.timing.take().unwrap_or_else(|| t.pop());
        let shown = presence(key("shown"), self.open, timing, window, cx);
        if !shown.should_render() {
            return div().absolute().into_any_element();
        }
        let p = shown.progress;
        let slide = match shown.phase {
            PresencePhase::Entering => self.slide.unwrap_or(t.pick(px(4.), px(8.))) * (1. - p),
            _ => px(0.),
        };
        let c = &t.color;
        let skin = Skin {
            radius: self.radius.unwrap_or(t.pick(t.radius.lg, t.radius.md)),
            shadow: self.shadow,
            background: self.background.unwrap_or(c.popover),
            border: self.border.unwrap_or(c.border),
            grow: self.grow,
            arrow: self.arrow,
        };
        let text = self.text.unwrap_or(c.popover_foreground);
        let (role, name) = (self.role, self.name);
        let (on_key, hover, dismiss) = (self.key, self.hover, self.dismiss.clone());
        let (keyboard, open, through) = (self.keyboard, self.open, self.through);
        let build = self.build;
        let own = focus.clone();
        let surface = move |room: PopupRoom, window: &mut Window, cx: &mut App| {
            let t = cx.theme().clone();
            let content = build.map(|build| build(room, window, cx));
            let el = div()
                .relative()
                .flex()
                .flex_col()
                .max_w(room.most.width)
                .max_h(room.most.height)
                .opacity(p)
                .text_color(text)
                .font_family(t.font.clone())
                .text_size(t.text.sm.size)
                .line_height(t.text.sm.line)
                .id("surface")
                .role(role)
                .when_some(name, |el, name| el.aria_label(name))
                .when(open && !through, |el| el.occlude())
                .when_some(hover.filter(|_| open), |el, hover| el.on_hover(hover))
                .when(open, |el| {
                    el.on_key_down(move |event, window, cx| {
                        if on_key.as_ref().is_some_and(|run| run(event, window, cx)) {
                            cx.stop_propagation();
                        } else if let (Some(run), "escape") = (&dismiss, &*event.keystroke.key) {
                            cx.stop_propagation();
                            run(Dismiss::Escape, window, cx)
                        }
                    })
                })
                .children(content);
            if keyboard {
                el.focus_trap("surface", &own).into_any_element()
            } else {
                el.into_any_element()
            }
        };
        let float = Float {
            id: self.id,
            at: self.at,
            spot: self.spot,
            modal: self.modal && self.open,
            focus,
            dismiss: self.dismiss.filter(|_| self.open),
            placed: self.placed,
            cover: self.cover,
            shield: self.shield,
            arrow_at: self.arrow_at,
            skin,
            p,
            slide,
            build: Some(Box::new(surface)),
            trigger: Bounds::default(),
            bounds: Bounds::default(),
            layers: vec![],
        };
        deferred(float)
            .with_priority(layer_priority(POPUP_PRIORITY))
            .into_any_element()
    }
}

#[derive(Clone, Copy)]
struct Skin {
    radius: Pixels,
    shadow: Shadow,
    background: Hsla,
    border: Hsla,
    grow: f32,
    arrow: Option<PopupArrow>,
}

/// Measures the content first and then puts it where there is room.
struct Float {
    id: ElementId,
    at: Option<Bounds<Pixels>>,
    spot: Spot,
    modal: bool,
    focus: FocusHandle,
    dismiss: Option<OnDismiss>,
    placed: Option<Rc<dyn Fn(Bounds<Pixels>, &mut App)>>,
    cover: Option<Cover>,
    shield: Option<Rc<dyn Fn(Point<Pixels>, &mut Window, &mut App)>>,
    arrow_at: Option<Point<Pixels>>,
    skin: Skin,
    p: f32,
    slide: Pixels,
    build: Option<Build>,
    trigger: Bounds<Pixels>,
    bounds: Bounds<Pixels>,
    layers: Vec<AnyElement>,
}

impl Element for Float {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let style = Style {
            position: Position::Absolute,
            inset: gpui::Edges::all(px(0.).into()),
            ..Default::default()
        };
        (window.request_layout(style, [], cx), ())
    }
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.trigger = self.at.unwrap_or(bounds);
        let view = window.viewport_size();
        if self.modal {
            let dismiss = self.dismiss.clone();
            let moved = self.shield.clone();
            let shield = div()
                .id("shield")
                .size_full()
                .occlude()
                .on_any_mouse_down(move |event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    if let Some(run) = &dismiss {
                        run(Dismiss::Outside(event.position, event.button), window, cx)
                    }
                })
                .when_some(moved, |el, run| {
                    el.on_mouse_move(move |event, window, cx| run(event.position, window, cx))
                });
            let mut shield = shield.into_any_element();
            shield.prepaint_as_root(Point::default(), view.into(), window, cx);
            self.layers.push(shield);
        }
        // The top and the height of a popup that covers its trigger, and what it skips.
        let cover = self.cover.and_then(|cover| {
            let top = self.trigger.center().y - cover.middle;
            let bottom = (top + cover.height).min(view.height - MARGIN);
            let skip = (MARGIN - top).max(px(0.));
            let height = bottom - top - skip;
            let enough = cover.height.min(px(100.));
            (height >= enough).then_some((top + skip, height, skip))
        });
        let mut most = self.spot.most(self.trigger, view);
        if let Some((_, height, _)) = cover {
            most.height = height;
        }
        let room = PopupRoom {
            trigger: self.trigger,
            most,
            skip: cover.map_or(px(0.), |(_, _, skip)| skip),
        };
        let Some(build) = self.build.take() else {
            return;
        };
        let mut content = build(room, window, cx);
        let natural = size(AvailableSpace::MaxContent, AvailableSpace::MaxContent);
        let own = content.layout_as_root(natural, window, cx);
        let (side, mut origin) = self.spot.place(self.trigger, own, view);
        if let Some((top, ..)) = cover {
            origin.y = top;
            self.slide = px(0.);
        }
        let out = side.out();
        let slid = origin - point(self.slide * out.x, self.slide * out.y);
        self.bounds = Bounds::new(origin, own);
        if let Some(placed) = &self.placed {
            placed(self.bounds, cx);
        }
        let mut back = self.back(side, origin, own).into_any_element();
        back.prepaint_as_root(slid, own.into(), window, cx);
        content.prepaint_at(slid, window, cx);
        self.layers.extend([back, content]);
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        for layer in &mut self.layers {
            layer.paint(window, cx);
        }
        let Some(dismiss) = self.dismiss.clone().filter(|_| !self.modal) else {
            return;
        };
        // The trigger closes the popup itself when it is pressed again.
        let (own, focus) = (self.bounds, self.focus.clone());
        let trigger = self.at.is_none().then_some(self.trigger);
        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
            let at = event.position;
            if phase.capture()
                && !own.contains(&at)
                && !trigger.is_some_and(|t| t.contains(&at))
                && !popup_inside(&focus, window, cx)
            {
                dismiss(Dismiss::Outside(at, event.button), window, cx)
            }
        });
    }
}

impl Float {
    /// The plate and its arrow. They scale from the trigger's side, so the arrow stays put.
    fn back(&self, side: PopupSide, origin: Point<Pixels>, own: Size<Pixels>) -> gpui::Div {
        let middle = self.arrow_at.unwrap_or(self.trigger.center()) - origin;
        let share = |at: Pixels, of: Pixels| (at / of.max(px(1.))).clamp(0., 1.);
        let from = match side {
            _ if self.cover.is_some() => {
                point(share(middle.x, own.width), share(middle.y, own.height))
            }
            PopupSide::Top => point(share(middle.x, own.width), 1.),
            PopupSide::Right => point(0., share(middle.y, own.height)),
            PopupSide::Bottom => point(share(middle.x, own.width), 0.),
            PopupSide::Left => point(1., share(middle.y, own.height)),
        };
        let skin = self.skin;
        let shape = plate(Corners::all(skin.radius))
            .bg(skin.background)
            .border(skin.border)
            .shadow(skin.shadow)
            .scale(skin.grow + (1. - skin.grow) * self.p)
            .scale_from(from);
        let arrow = skin.arrow.map(|arrow| {
            canvas(
                |_, _, _| (),
                move |bounds, _, window, _| {
                    let half = px(match arrow {
                        PopupArrow::Diamond => 7.,
                        PopupArrow::Beak => 14.,
                    });
                    let keep = |at: Pixels, of: Pixels| {
                        let edge = (skin.radius * 0.6 + half).min(of / 2.);
                        at.max(edge).min(of - edge)
                    };
                    let tip = bounds.origin
                        + match side {
                            PopupSide::Top => point(keep(middle.x, own.width), own.height),
                            PopupSide::Right => point(px(0.), keep(middle.y, own.height)),
                            PopupSide::Bottom => point(keep(middle.x, own.width), px(0.)),
                            PopupSide::Left => point(own.width, keep(middle.y, own.height)),
                        };
                    arrow.paint(tip, side, skin, window)
                },
            )
            .absolute()
            .inset_0()
        });
        div()
            .relative()
            .size_full()
            // Solid sooner than its text, so what lies behind doesn't mix with it.
            .opacity((self.p * 1.6).min(1.))
            .child(shape)
            .children(arrow)
    }
}

impl PopupArrow {
    /// `at` is the point on the popup's edge that it grows from.
    fn paint(self, at: Point<Pixels>, side: PopupSide, skin: Skin, window: &mut Window) {
        // Towards the trigger, and along the edge.
        let up = side.out().map(|v| -v);
        let on = point(-up.y, up.x);
        let to = |along: f32, away: f32| {
            at + point(
                px(on.x * along + up.x * away),
                px(on.y * along + up.y * away),
            )
        };
        match self {
            Self::Diamond => {
                // 10 wide with corners of 2, and its center 2 inside the edge.
                let (half, cut) = (7.07, 1.41);
                let corners = [(0., half), (half, 0.), (0., -half), (-half, 0.)];
                let mut path = PathBuilder::fill();
                for i in 0..4 {
                    let (a, b, c) = (corners[(i + 3) % 4], corners[i], corners[(i + 1) % 4]);
                    let near = |o: (f32, f32)| {
                        let part = cut / half;
                        to(b.0 + (o.0 - b.0) * part, b.1 + (o.1 - b.1) * part - 2.)
                    };
                    if i == 0 {
                        path.move_to(near(a));
                    } else {
                        path.line_to(near(a));
                    }
                    path.curve_to(near(c), to(b.0, b.1 - 2.));
                }
                path.close();
                if let Ok(path) = path.build() {
                    window.paint_path(path, skin.background);
                }
            }
            Self::Beak => {
                let flank = |mut path: PathBuilder, base: f32| {
                    path.move_to(to(-13., base));
                    path.cubic_bezier_to(to(-5.5, base + 4.), to(-9.5, base), to(-7.5, base + 1.8));
                    path.line_to(to(-2.4, base + 7.2));
                    path.cubic_bezier_to(
                        to(2.4, base + 7.2),
                        to(-0.9, base + 8.8),
                        to(0.9, base + 8.8),
                    );
                    path.line_to(to(5.5, base + 4.));
                    path.cubic_bezier_to(to(13., base), to(7.5, base + 1.8), to(9.5, base));
                    path
                };
                // It covers the plate's own border, which is 1 wide inside the edge.
                let mut fill = flank(PathBuilder::fill(), 0.);
                fill.line_to(to(13., -1.));
                fill.line_to(to(-13., -1.));
                fill.close();
                if let Ok(path) = fill.build() {
                    window.paint_path(path, skin.background);
                }
                if let Ok(path) = flank(PathBuilder::stroke(px(1.)), -0.5).build() {
                    window.paint_path(path, skin.border);
                }
            }
        }
    }
}

/// What opens a popup, as a component such as [`Button`] sees it.
#[derive(Clone)]
pub struct Trigger {
    pub open: bool,
    press: Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>,
}
impl Trigger {
    pub fn new(open: bool, press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        Self {
            open,
            press: Rc::new(press),
        }
    }
    /// Call it from `on_click`.
    pub fn press(&self, event: &ClickEvent, window: &mut Window, cx: &mut App) {
        (self.press)(event, window, cx)
    }
}

/// A button, or a closure that draws something else and presses the [`Trigger`].
pub trait Opener {
    fn opener(self, trigger: Trigger) -> AnyElement;
    /// A disabled one opens nothing.
    fn shut(&self) -> bool {
        false
    }
}
impl Opener for Button {
    fn opener(self, trigger: Trigger) -> AnyElement {
        self.open(trigger.open)
            .on_click(move |event, window, cx| trigger.press(event, window, cx))
            .into_any_element()
    }
    fn shut(&self) -> bool {
        self.is_disabled()
    }
}
impl<E: IntoElement, F: FnOnce(Trigger) -> E> Opener for F {
    fn opener(self, trigger: Trigger) -> AnyElement {
        self(trigger).into_any_element()
    }
}

/// Opens or closes a popup from inside its content.
#[derive(Clone)]
pub struct Opening {
    pub open: bool,
    set: Rc<dyn Fn(bool, &mut Window, &mut App)>,
}
impl Opening {
    pub fn new(open: bool, set: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        Self {
            open,
            set: Rc::new(set),
        }
    }
    pub fn close(&self, window: &mut Window, cx: &mut App) {
        (self.set)(false, window, cx)
    }
    pub fn set(&self, open: bool, window: &mut Window, cx: &mut App) {
        (self.set)(open, window, cx)
    }
}

pub(super) type OnOpen = Rc<dyn Fn(bool, &mut Window, &mut App)>;

/// The open state of a popup: its own, or the owner's if there is one.
pub(super) fn opening(
    id: &ElementId,
    wanted: Option<bool>,
    change: Option<OnOpen>,
    window: &mut Window,
    cx: &mut App,
) -> Opening {
    let key = ElementId::NamedChild(std::sync::Arc::new(id.clone()), "open".into());
    let own = window.use_keyed_state(key, cx, |_, _| false);
    let open = wanted.unwrap_or(*own.read(cx));
    Opening {
        open,
        set: Rc::new(move |to, window, cx| {
            own.update(cx, |own, cx| {
                if *own != to {
                    *own = to;
                    cx.notify()
                }
            });
            if let Some(run) = &change {
                run(to, window, cx)
            }
        }),
    }
}

/// A panel next to its trigger, 288 wide unless told otherwise.
#[derive(IntoElement)]
pub struct Popover {
    id: ElementId,
    trigger: Option<Box<dyn FnOnce(Trigger) -> AnyElement>>,
    open: Option<bool>,
    change: Option<OnOpen>,
    at: Option<Bounds<Pixels>>,
    side: PopupSide,
    align: PopupAlign,
    gap: Option<Pixels>,
    shift: Pixels,
    width: Option<Pixels>,
    padding: Option<Pixels>,
    arrow: Option<bool>,
    modal: bool,
    name: Option<SharedString>,
    content: Option<Box<dyn FnOnce(Opening, &mut Window, &mut App) -> AnyElement>>,
}

pub fn popover(id: impl Into<ElementId>) -> Popover {
    Popover {
        id: id.into(),
        trigger: None,
        open: None,
        change: None,
        at: None,
        side: PopupSide::Bottom,
        align: PopupAlign::Center,
        gap: None,
        shift: px(0.),
        width: Some(px(288.)),
        padding: None,
        arrow: None,
        modal: false,
        name: None,
        content: None,
    }
}

impl Popover {
    /// A [`Button`], or a closure that gets a [`Trigger`] and draws anything.
    pub fn trigger(mut self, trigger: impl Opener + 'static) -> Self {
        self.trigger = Some(Box::new(|t| trigger.opener(t)));
        self
    }
    /// For an owner that decides itself. Without it the popover keeps its own state.
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }
    pub fn on_open_change(mut self, run: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.change = Some(Rc::new(run));
        self
    }
    /// A place in the window to open at instead of the trigger.
    pub fn at(mut self, at: Bounds<Pixels>) -> Self {
        self.at = Some(at);
        self
    }
    pub fn side(mut self, side: PopupSide) -> Self {
        self.side = side;
        self
    }
    pub fn align(mut self, align: PopupAlign) -> Self {
        self.align = align;
        self
    }
    pub fn gap(mut self, gap: Pixels) -> Self {
        self.gap = Some(gap);
        self
    }
    pub fn shift(mut self, shift: Pixels) -> Self {
        self.shift = shift;
        self
    }
    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }
    /// As wide as its content, such as a calendar.
    pub fn fit(mut self) -> Self {
        self.width = None;
        self
    }
    pub fn padding(mut self, padding: Pixels) -> Self {
        self.padding = Some(padding);
        self
    }
    /// Popovers on macOS point at their trigger and shadcn's don't.
    pub fn arrow(mut self, arrow: bool) -> Self {
        self.arrow = Some(arrow);
        self
    }
    /// Blocks the rest of the window while it is open.
    pub fn modal(mut self, modal: bool) -> Self {
        self.modal = modal;
        self
    }
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }
    pub fn content<E: IntoElement>(
        mut self,
        draw: impl FnOnce(Opening, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.content = Some(Box::new(move |opening, window, cx| {
            draw(opening, window, cx).into_any_element()
        }));
        self
    }
}

impl RenderOnce for Popover {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let opening = opening(&self.id, self.open, self.change, window, cx);
        let t = cx.theme().clone();
        let arrow = self.arrow.unwrap_or(t.swift());
        let gap = self.gap.unwrap_or(px(if arrow { 10. } else { 4. }));
        let (width, padding) = (self.width, self.padding.unwrap_or(px(16.)));
        let (press, close) = (opening.clone(), opening.clone());
        let trigger = Trigger::new(opening.open, move |_, window, cx| {
            press.set(!press.open, window, cx)
        });
        let content = self.content;
        let inner = opening.clone();
        let panel = floating("panel")
            .open(opening.open)
            .at(self.at)
            .side(self.side)
            .align(self.align)
            .gap(gap)
            .shift(self.shift)
            .modal(self.modal)
            .arrow(arrow.then_some(PopupArrow::Beak))
            .focus_inside()
            .role(Role::Dialog)
            .on_dismiss(move |_, window, cx| close.close(window, cx))
            .content(move |_, window, cx| {
                div()
                    .id("content")
                    .overflow_y_scroll()
                    .p(padding)
                    .when_some(width, |el, width| el.w(width))
                    .children(content.map(|draw| draw(inner, window, cx)))
            });
        let panel = match self.name {
            Some(name) => panel.name(name),
            None => panel,
        };
        div()
            .id(self.id)
            .relative()
            .flex_none()
            .children(self.trigger.map(|draw| draw(trigger)))
            .child(panel)
    }
}

/// The title and description on top of a popover.
#[derive(IntoElement, Default)]
pub struct PopoverHeader {
    title: Option<SharedString>,
    description: Option<SharedString>,
}
pub fn popover_header() -> PopoverHeader {
    Default::default()
}
impl PopoverHeader {
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }
    pub fn description(mut self, text: impl Into<SharedString>) -> Self {
        self.description = Some(text.into());
        self
    }
}
impl RenderOnce for PopoverHeader {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let weight = t.pick(SEMIBOLD, MEDIUM);
        div()
            .flex()
            .flex_col()
            .gap(t.pick(px(2.), px(4.)))
            .children(self.title.map(|text| div().font_weight(weight).child(text)))
            .children(
                self.description
                    .map(|text| div().text_color(t.color.muted_foreground).child(text)),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spot(side: PopupSide, align: PopupAlign) -> Spot {
        Spot {
            side,
            align,
            gap: px(4.),
            shift: px(0.),
        }
    }
    fn trigger(x: f32, y: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(100.), px(30.)))
    }
    const WINDOW: Size<Pixels> = Size {
        width: px(600.),
        height: px(400.),
    };

    #[test]
    fn flips_when_there_is_no_room() {
        let popup = size(px(200.), px(150.));
        let below = spot(PopupSide::Bottom, PopupAlign::Start);
        let (side, at) = below.place(trigger(50., 50.), popup, WINDOW);
        assert_eq!((side, at), (PopupSide::Bottom, point(px(50.), px(84.))));
        let (side, at) = below.place(trigger(50., 350.), popup, WINDOW);
        assert_eq!((side, at), (PopupSide::Top, point(px(50.), px(196.))));
    }
    #[test]
    fn stays_inside_the_window() {
        let popup = size(px(200.), px(150.));
        let end = spot(PopupSide::Bottom, PopupAlign::Center);
        let (_, at) = end.place(trigger(520., 50.), popup, WINDOW);
        assert_eq!(at.x, px(392.));
        let (_, at) = end.place(trigger(0., 50.), popup, WINDOW);
        assert_eq!(at.x, px(8.));
    }
}

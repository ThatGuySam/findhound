//! Slides that move sideways or up and down, by buttons, arrow keys, dragging, scrolling
//! or on their own.
use super::*;
use gpui::{
    AnyElement, App, Context, Corners, DispatchPhase, Edges, ElementId, Entity, FocusHandle,
    Hitbox, HitboxBehavior, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, RenderOnce, ScrollEvent, StyleRefinement, Styled, Task, Window, canvas,
    div, prelude::*, px, relative,
};
use gpui_base::{Easing, StyledExt};
use std::{
    rc::Rc,
    time::{Duration, Instant},
};

/// Where a carousel is, and how to move it from outside. Create one with `cx.new` and
/// give it to [`Carousel::state`], or let the carousel keep its own.
pub struct CarouselState {
    /// The slide at the start. It runs past the ends of an endless carousel.
    at: isize,
    count: usize,
    per_view: f32,
    endless: bool,
    drag: Option<Drag>,
    /// What is on screen, which can still be on its way.
    shown: f32,
    /// The room for one slide with its gap, in pixels, and along which axis it moves.
    step: f32,
    vertical: bool,
    settle: Option<Task<()>>,
    play: Option<Task<()>>,
    /// Someone took over, so it no longer moves on its own.
    touched: bool,
    over: bool,
}

struct Drag {
    from: f32,
    start: Pixels,
    /// In slides.
    place: f32,
    /// Slides per second.
    speed: f32,
    last: Instant,
    moved: bool,
}

impl CarouselState {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self {
            at: 0,
            count: 0,
            per_view: 1.,
            endless: false,
            drag: None,
            shown: 0.,
            step: 1.,
            vertical: false,
            settle: None,
            play: None,
            touched: false,
            over: false,
        }
    }
    /// How many places it can stop at.
    pub fn stops(&self) -> usize {
        if self.endless {
            self.count
        } else {
            (self.last().ceil() as usize + 1).min(self.count.max(1))
        }
    }
    /// The current stop, from 0.
    pub fn index(&self) -> usize {
        self.at.rem_euclid(self.stops().max(1) as isize) as usize
    }
    pub fn can_go_back(&self) -> bool {
        self.endless || self.at > 0
    }
    pub fn can_go_on(&self) -> bool {
        self.endless || self.at + 1 < self.stops() as isize
    }
    pub fn previous(&mut self, cx: &mut Context<Self>) {
        self.move_to(self.at - 1, cx)
    }
    pub fn next(&mut self, cx: &mut Context<Self>) {
        self.move_to(self.at + 1, cx)
    }
    pub fn go(&mut self, index: usize, cx: &mut Context<Self>) {
        let here = self.index() as isize;
        self.move_to(self.at + index as isize - here, cx)
    }

    /// The furthest place, which fills the view with the last slides.
    fn last(&self) -> f32 {
        (self.count as f32 - self.per_view).max(0.)
    }
    fn move_to(&mut self, to: isize, cx: &mut Context<Self>) {
        let most = self.stops() as isize - 1;
        self.at = if self.endless { to } else { to.clamp(0, most) };
        cx.notify()
    }
    fn place(&self) -> f32 {
        match &self.drag {
            Some(drag) => drag.place,
            None if self.endless => self.at as f32,
            None => (self.at as f32).min(self.last()),
        }
    }
    /// Past the ends it follows the pointer only half the way.
    fn soft(&self, place: f32) -> f32 {
        let last = self.last();
        if self.endless {
            place
        } else if place < 0. {
            place / 2.
        } else if place > last {
            last + (place - last) / 2.
        } else {
            place
        }
    }
    fn grab(&mut self, start: Pixels) {
        let from = self.shown;
        self.touched = true;
        self.drag = Some(Drag {
            from,
            start,
            place: from,
            speed: 0.,
            last: Instant::now(),
            moved: false,
        });
    }
    fn pull(&mut self, to: f32, cx: &mut Context<Self>) {
        let place = self.soft(to);
        let Some(drag) = &mut self.drag else { return };
        let time = drag.last.elapsed().as_secs_f32().max(0.004);
        let speed = (place - drag.place) / time;
        drag.speed = drag.speed * 0.6 + speed * 0.4;
        drag.place = place;
        drag.last = Instant::now();
        cx.notify()
    }
    fn release(&mut self, cx: &mut Context<Self>) {
        let Some(drag) = self.drag.take() else { return };
        if !drag.moved {
            return cx.notify();
        }
        // A flick goes one further than where the pointer let go. A pointer that rested
        // before it let go has no speed left.
        let rested = drag.last.elapsed() > Duration::from_millis(80);
        let speed = if rested { 0. } else { drag.speed };
        let to = landing(drag.from, drag.place, speed, self.per_view);
        self.move_to(to, cx)
    }
    /// A trackpad moves it directly. It settles when the events stop.
    fn scroll(&mut self, by: f32, cx: &mut Context<Self>) {
        if self.drag.is_none() {
            self.grab(px(0.));
        }
        if let Some(drag) = &mut self.drag {
            drag.moved = true;
        }
        let place = self.drag.as_ref().map_or(0., |d| d.place);
        self.pull(place + by / self.step.max(1.), cx);
        self.settle = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(90))
                .await;
            let _ = this.update(cx, |this, cx| this.release(cx));
        }));
    }
    fn play(&mut self, every: Duration, cx: &mut Context<Self>) {
        if self.play.is_some() {
            return;
        }
        self.play = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(every).await;
                let on = this.update(cx, |this, cx| {
                    if this.touched {
                        return false;
                    }
                    if !this.over {
                        let to = if this.can_go_on() { this.at + 1 } else { 0 };
                        this.move_to(to, cx);
                    }
                    true
                });
                if !on.unwrap_or(false) {
                    return;
                }
            }
        }));
    }
}

/// The slide to stop at after a drag.
fn landing(from: f32, place: f32, speed: f32, per_view: f32) -> isize {
    let to = (place + speed * 0.15).round();
    let most = per_view.max(1.).ceil();
    let near = to.clamp((from - most).floor(), (from + most).ceil());
    // A short but quick flick still moves on by one.
    if near == from.round() && speed.abs() > 1. {
        return (from.round() + speed.signum()) as isize;
    }
    near as isize
}

type Change = Rc<dyn Fn(usize, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Carousel {
    id: ElementId,
    slides: Vec<AnyElement>,
    vertical: bool,
    per_view: f32,
    gap: Option<Pixels>,
    endless: bool,
    buttons: bool,
    dots: bool,
    every: Option<Duration>,
    state: Option<Entity<CarouselState>>,
    change: Option<Change>,
    style: StyleRefinement,
}

/// The buttons stand 48 outside of it, so leave a margin there.
pub fn carousel(id: impl Into<ElementId>) -> Carousel {
    Carousel {
        id: id.into(),
        slides: vec![],
        vertical: false,
        per_view: 1.,
        gap: None,
        endless: false,
        buttons: true,
        dots: false,
        every: None,
        state: None,
        change: None,
        style: Default::default(),
    }
}

impl Carousel {
    pub fn slide(mut self, slide: impl IntoElement) -> Self {
        self.slides.push(slide.into_any_element());
        self
    }
    /// Up and down. It needs a height then, with `h()`.
    pub fn vertical(mut self) -> Self {
        self.vertical = true;
        self
    }
    /// How many slides fit, such as 3 or 1.5.
    pub fn per_view(mut self, count: f32) -> Self {
        self.per_view = count.max(1.);
        self
    }
    /// Between slides. 16 unless set.
    pub fn spacing(mut self, gap: Pixels) -> Self {
        self.gap = Some(gap);
        self
    }
    /// After the last slide comes the first. It needs one slide more than fit.
    pub fn endless(mut self) -> Self {
        self.endless = true;
        self
    }
    pub fn without_buttons(mut self) -> Self {
        self.buttons = false;
        self
    }
    /// A dot for each stop, below or beside the slides.
    pub fn dots(mut self) -> Self {
        self.dots = true;
        self
    }
    /// Moves on by itself until someone uses it, and waits while the pointer is over it.
    pub fn autoplay(mut self, every: Duration) -> Self {
        self.every = Some(every);
        self
    }
    pub fn state(mut self, state: &Entity<CarouselState>) -> Self {
        self.state = Some(state.clone());
        self
    }
    pub fn on_change(mut self, run: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.change = Some(Rc::new(run));
        self
    }
}
impl Styled for Carousel {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Carousel {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme().clone();
        let state = match self.state {
            Some(state) => state,
            None => window.use_keyed_state((self.id.clone(), "state"), cx, |_, cx| {
                CarouselState::new(cx)
            }),
        };
        let focus = own_focus(self.id.clone(), window, cx);
        let ring_on = focus.is_focused(window) && window.last_input_was_keyboard();
        let (count, per_view, vertical) = (self.slides.len(), self.per_view, self.vertical);
        let quiet = still(cx);
        state.update(cx, |s, cx| {
            s.count = count;
            s.per_view = per_view;
            s.vertical = vertical;
            s.endless = self.endless && count as f32 >= per_view + 1.;
            if !s.endless {
                s.at = s.at.clamp(0, s.stops() as isize - 1);
            }
            if let (Some(every), false) = (self.every, quiet) {
                s.play(every, cx)
            }
        });
        if let Some(change) = self.change {
            let now = state.read(cx).index();
            let told = window.use_keyed_state((self.id.clone(), "told"), cx, |_, _| now);
            if *told.read(cx) != now {
                told.update(cx, |told, _| *told = now);
                window.defer(cx, move |window, cx| change(now, window, cx));
            }
        }
        let s = state.read(cx);
        let (back, on, endless) = (s.can_go_back(), s.can_go_on(), s.endless);
        let (index, stops) = (s.index(), s.stops());
        let (place, held) = (s.place(), s.drag.is_some());
        let dragged = s.drag.as_ref().is_some_and(|d| d.moved);
        // Starts quickly and comes to rest slowly, like a thing that was pushed.
        let glide = if held {
            over(0, ease())
        } else {
            over(
                t.pick(380, 450),
                Easing::cubic_bezier(0.22, 1., 0.36, 1.).unwrap(),
            )
        };
        let place = toward(self.id.clone(), "place", place, glide, window, cx);
        state.update(cx, |s, _| s.shown = place);

        let gap = self.gap.unwrap_or(px(16.));
        let share = 1. / per_view;
        let slides = self.slides.into_iter().enumerate().map(|(i, slide)| {
            // An endless one shows each slide at the turn nearest to the view.
            let turn = if endless {
                let middle = place + (per_view - 1.) / 2.;
                ((middle - i as f32) / count as f32).round() * count as f32
            } else {
                0.
            };
            let shift = relative((turn - place) * share);
            div()
                .id(("slide", i))
                .role(gpui::Role::Group)
                .aria_label(format!("{} of {count}", i + 1))
                .relative()
                .flex_none()
                .flex_basis(relative(share))
                .map(|el| match vertical {
                    true => el.pt(gap).w_full().top(shift),
                    false => el.pl(gap).min_w_0().left(shift),
                })
                .child(slide)
        });
        let track = div()
            .flex()
            .map(|el| match vertical {
                true => el.flex_col().mt(-gap).flex_1().min_h_0(),
                false => el.ml(-gap),
            })
            .children(slides);
        let view = div()
            .id("view")
            .relative()
            .overflow_hidden()
            .when(vertical, |el| el.size_full().flex().flex_col())
            .track_focus(&focus)
            .child(pointer(&state, per_view, gap, vertical))
            .child(track)
            // While it is dragged the slides don't get the click that ends it.
            .when(dragged, |el| el.child(div().absolute().inset_0().occlude()))
            .on_scroll(wheel(&state, vertical));

        let arrow = |forward: bool| {
            let (icon, name) = match (vertical, forward) {
                (false, false) => (Icon::ArrowLeft, "Previous slide"),
                (false, true) => (Icon::ArrowRight, "Next slide"),
                (true, false) => (Icon::ArrowUp, "Previous slide"),
                (true, true) => (Icon::ArrowDown, "Next slide"),
            };
            let (state, focus) = (state.clone(), focus.clone());
            let round = button(if forward { "next" } else { "previous" })
                .icon(icon)
                .name(name)
                .variant(ButtonVariant::Outline)
                .size(t.pick(ButtonSize::Icon, ButtonSize::IconSm))
                .joined(Corners::all(px(999.)), Edges::all(px(1.)))
                .disabled(if forward { !on } else { !back })
                .on_click(move |_, window, cx| press(&state, forward, &focus, window, cx));
            let side = px(t.pick(28., 32.));
            let out = px(-48.);
            let line = div().absolute().flex().items_center().justify_center();
            match (vertical, forward) {
                (false, false) => line.top_0().bottom_0().left(out).w(side),
                (false, true) => line.top_0().bottom_0().right(out).w(side),
                (true, false) => line.left_0().right_0().top(out).h(side),
                (true, true) => line.left_0().right_0().bottom(out).h(side),
            }
            .child(round)
        };
        let dots = self.dots.then(|| {
            let dots = (0..stops).map(|i| {
                let state = state.clone();
                let color = t
                    .color
                    .foreground
                    .opacity(if i == index { 0.8 } else { 0.2 });
                let color = toward(("dot", i), "bg", color, t.quick(), window, cx);
                div()
                    .id(("dot", i))
                    .role(gpui::Role::Button)
                    .aria_label(format!("Slide {}", i + 1))
                    .aria_selected(i == index)
                    .p(px(4.))
                    .child(div().size(px(7.)).rounded_full().bg(color))
                    .on_click(move |_, _, cx| {
                        state.update(cx, |s, cx| {
                            s.touched = true;
                            s.go(i, cx)
                        })
                    })
            });
            let line = div().absolute().flex().items_center().justify_center();
            match vertical {
                false => line.left_0().right_0().top_full().pt(px(10.)),
                true => line.top_0().bottom_0().left_full().pl(px(10.)).flex_col(),
            }
            .children(dots.collect::<Vec<_>>())
        });
        let hover = state.clone();
        div()
            .id(self.id)
            .role(gpui::Role::Region)
            .aria_label("Carousel")
            .relative()
            .refine_style(&self.style)
            .on_hover(move |over, _, cx| hover.update(cx, |s, _| s.over = *over))
            .on_key_down(keys(&state, vertical))
            .when(ring_on, |el| {
                let (color, width) = ring(&t, false, 1.);
                el.child(plate(t.radius.lg).ring(color, width))
            })
            .child(view)
            .when(self.buttons, |el| el.child(arrow(false)).child(arrow(true)))
            .children(dots)
    }
}

fn press(
    state: &Entity<CarouselState>,
    forward: bool,
    focus: &FocusHandle,
    window: &mut Window,
    cx: &mut App,
) {
    let more = state.update(cx, |s, cx| {
        s.touched = true;
        if forward {
            s.next(cx)
        } else {
            s.previous(cx)
        }
        if forward {
            s.can_go_on()
        } else {
            s.can_go_back()
        }
    });
    // A button that turns itself off would lose the focus and the arrow keys with it.
    if !more {
        focus.focus(window, cx)
    }
}

fn keys(
    state: &Entity<CarouselState>,
    vertical: bool,
) -> impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static {
    let state = state.clone();
    move |event, _, cx| {
        let forward = match event.keystroke.key.as_str() {
            _ if event.keystroke.modifiers.modified() => return,
            "right" => true,
            "left" => false,
            "down" if vertical => true,
            "up" if vertical => false,
            _ => return,
        };
        cx.stop_propagation();
        state.update(cx, |s, cx| {
            s.touched = true;
            if forward { s.next(cx) } else { s.previous(cx) }
        })
    }
}

fn wheel(
    state: &Entity<CarouselState>,
    vertical: bool,
) -> impl Fn(&ScrollEvent, &mut Window, &mut App) + 'static {
    let state = state.clone();
    move |event, _, cx| {
        let delta = event.delta.pixel_delta(px(20.));
        let (along, across) = if vertical {
            (delta.y, delta.x)
        } else {
            (delta.x, delta.y)
        };
        // Scrolling the page past it must not move it.
        if along.abs() <= across.abs() {
            return;
        }
        let waits = state.update(cx, |s, cx| {
            let forward = along < px(0.);
            let more = if forward {
                s.can_go_on()
            } else {
                s.can_go_back()
            };
            // At the end a vertical one hands the scrolling over to the page.
            let takes = s.drag.is_some() || more || !vertical;
            if takes {
                s.scroll(-f32::from(along), cx)
            }
            takes
        });
        if waits {
            cx.stop_propagation()
        }
    }
}

/// Measures the view and follows a drag, also when the pointer leaves it.
fn pointer(
    state: &Entity<CarouselState>,
    per_view: f32,
    gap: Pixels,
    vertical: bool,
) -> impl IntoElement {
    let (measure, state) = (state.clone(), state.clone());
    canvas(
        move |bounds, window, cx| {
            let room = if vertical {
                bounds.size.height
            } else {
                bounds.size.width
            };
            measure.update(cx, |s, _| s.step = f32::from(room + gap) / per_view);
            window.insert_hitbox(bounds, HitboxBehavior::Normal)
        },
        move |_, hitbox: Hitbox, window, _| {
            let along = move |p: gpui::Point<Pixels>| if vertical { p.y } else { p.x };
            let down = state.clone();
            window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                let ours = phase == DispatchPhase::Bubble
                    && event.button == MouseButton::Left
                    && hitbox.is_hovered(window);
                if ours {
                    down.update(cx, |s, _| s.grab(along(event.position)))
                }
            });
            let drag = state.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                if phase != DispatchPhase::Capture
                    || event.pressed_button != Some(MouseButton::Left)
                    || drag.read(cx).drag.is_none()
                {
                    return;
                }
                drag.update(cx, |s, cx| {
                    let step = s.step;
                    let Some(drag) = &mut s.drag else { return };
                    let by = f32::from(drag.start - along(event.position));
                    // A hand that shakes while it clicks doesn't drag.
                    drag.moved |= by.abs() > 4.;
                    if drag.moved {
                        let to = drag.from + by / step;
                        s.pull(to, cx)
                    }
                })
            });
            let up = state.clone();
            window.on_mouse_event(move |_: &MouseUpEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture && up.read(cx).drag.is_some() {
                    let up = up.clone();
                    // After the slides have seen it.
                    window.defer(cx, move |_, cx| up.update(cx, |s, cx| s.release(cx)))
                }
            });
        },
    )
    .absolute()
    .inset_0()
}

#[cfg(test)]
mod tests {
    use super::landing;

    #[test]
    fn a_drag_lands_on_a_slide() {
        assert_eq!(landing(1., 1.3, 0., 1.), 1);
        assert_eq!(landing(1., 1.6, 0., 1.), 2);
        // Quick and short, both ways.
        assert_eq!(landing(1., 1.1, 2., 1.), 2);
        assert_eq!(landing(1., 0.9, -2., 1.), 0);
        // However hard it is thrown, it moves by what fits in the view.
        assert_eq!(landing(1., 1.8, 40., 1.), 2);
        assert_eq!(landing(0., 1., 40., 3.), 3);
    }
}

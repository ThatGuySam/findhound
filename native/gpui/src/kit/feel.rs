//! How components react: pointer, press, keyboard focus and the timing of each change.
use super::theme::{Kit, Theme, mix};
use gpui::{
    App, ElementId, Entity, FocusHandle, Hsla, InteractiveElement, MouseButton, Pixels,
    StatefulInteractiveElement, Window, px,
};
use gpui_base::{Easing, Interpolate, Presence, PresenceSample, Transition, TransitionId};
use std::time::Duration;

const fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}
fn bezier(a: f32, b: f32, c: f32, d: f32) -> Easing {
    Easing::cubic_bezier(a, b, c, d).unwrap()
}

/// CSS `ease`.
pub fn ease() -> Easing {
    bezier(0.25, 0.1, 0.25, 1.)
}
/// Tailwind's `ease-in-out`, which is also its default.
pub fn ease_in_out() -> Easing {
    bezier(0.4, 0., 0.2, 1.)
}
/// CSS `ease-out`.
pub fn ease_out() -> Easing {
    bezier(0., 0., 0.58, 1.)
}
pub fn over(millis: u64, easing: Easing) -> Transition {
    Transition::new(ms(millis)).easing(easing)
}

impl Theme {
    /// Color, border and shadow changes, and moving parts of a control.
    pub fn quick(&self) -> Transition {
        match self.kit {
            Kit::Swift => over(160, bezier(0.23, 1., 0.32, 1.)),
            Kit::Shadcn => over(150, ease_in_out()),
        }
    }
    /// Menus, popovers, selects and tooltips, both ways.
    pub fn pop(&self) -> Transition {
        over(self.pick(120, 150), ease())
    }
    pub fn dialog(&self) -> Transition {
        over(200, ease())
    }
}

/// What the pointer and keyboard do to an element right now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Feel {
    pub over: bool,
    pub down: bool,
    /// It has the focus, and the keyboard put it there.
    pub ring: bool,
}

pub type FeelState = Entity<Feel>;

/// The state for one element, kept between frames. Hand the entity to
/// [`Feeling::feel`] on that element.
pub fn feel(
    id: impl Into<ElementId>,
    focus: Option<&FocusHandle>,
    window: &mut Window,
    cx: &mut App,
) -> (FeelState, Feel) {
    let key = ElementId::NamedChild(std::sync::Arc::new(id.into()), "feel".into());
    let state = window.use_keyed_state(key, cx, |_, _| Feel::default());
    let mut now = *state.read(cx);
    now.ring = focus.is_some_and(|f| f.is_focused(window)) && window.last_input_was_keyboard();
    // Rows that move under a resting pointer do not light up.
    now.over &= !window.last_input_was_keyboard();
    now.down &= now.over;
    (state, now)
}

/// A focus handle of its own for one element, reachable with Tab.
pub fn own_focus(id: impl Into<ElementId>, window: &mut Window, cx: &mut App) -> FocusHandle {
    let key = ElementId::NamedChild(std::sync::Arc::new(id.into()), "focus".into());
    let focus = window.use_keyed_state(key, cx, |_, cx| cx.focus_handle());
    focus.read(cx).clone().tab_stop(true)
}

pub trait Feeling: StatefulInteractiveElement + Sized {
    fn feel(self, state: &FeelState) -> Self {
        let set = |state: &FeelState, change: fn(&mut Feel, bool), to: bool| {
            let state = state.clone();
            move |cx: &mut App| {
                state.update(cx, |feel, cx| {
                    let old = *feel;
                    change(feel, to);
                    if *feel != old {
                        cx.notify()
                    }
                })
            }
        };
        let (on, off) = (
            set(state, |f, v| f.over = v, true),
            set(state, |f, v| f.over = v, false),
        );
        let (down, up, out) = (
            set(state, |f, v| f.down = v, true),
            set(state, |f, v| f.down = v, false),
            set(state, |f, v| f.down = v, false),
        );
        self.on_hover(move |over, _, cx| if *over { on(cx) } else { off(cx) })
            .on_mouse_down(MouseButton::Left, move |_, _, cx| down(cx))
            .on_mouse_up(MouseButton::Left, move |_, _, cx| up(cx))
            .on_mouse_up_out(MouseButton::Left, move |_, _, cx| out(cx))
    }
}
impl<E: StatefulInteractiveElement> Feeling for E {}

/// What [`toward`] can move: numbers, lengths and colors.
pub trait Moving: Clone {
    type Step: Interpolate + PartialEq + 'static;
    fn step(self) -> Self::Step;
    fn done(step: Self::Step) -> Self;
}
macro_rules! moving {
    ($($kind:ty),*) => {$(
        impl Moving for $kind {
            type Step = Self;
            fn step(self) -> Self {
                self
            }
            fn done(step: Self) -> Self {
                step
            }
        }
    )*};
}
moving!(f32, Pixels);

/// GPUI mixes colors by hue, so gray would turn blue by way of green. This one mixes red,
/// green and blue, as CSS does.
#[derive(Clone, PartialEq)]
pub struct Paint(Hsla);
impl Interpolate for Paint {
    fn interpolate(&self, to: &Self, progress: f32) -> Self {
        // Easings that overshoot would leave the range of a color.
        Paint(mix(to.0, self.0, progress.clamp(0., 1.)))
    }
}
impl Moving for Hsla {
    type Step = Paint;
    fn step(self) -> Paint {
        Paint(self)
    }
    fn done(step: Paint) -> Self {
        step.0
    }
}

/// A value that moves to its new target over time. `channel` names it within the element.
pub fn toward<T: Moving>(
    id: impl Into<ElementId>,
    channel: &'static str,
    target: T,
    timing: Transition,
    window: &mut Window,
    cx: &mut App,
) -> T {
    let key = (id.into(), channel);
    T::done(gpui_base::transition(
        key,
        target.step(),
        timing,
        window,
        cx,
    ))
}

/// 0 to 1 while something appears and back while it leaves. Draw it while
/// `should_render()` is true.
pub fn presence(
    id: impl Into<TransitionId>,
    shown: bool,
    timing: Transition,
    window: &mut Window,
    cx: &mut App,
) -> PresenceSample {
    Presence::new(id, shown)
        .transition(timing)
        .sample(window, cx)
}

/// The focus ring's color and width, faded in by `amount`.
pub fn ring(theme: &Theme, invalid: bool, amount: f32) -> (Hsla, Pixels) {
    let color = if invalid {
        theme.color.destructive.opacity(theme.mode(0.2, 0.4))
    } else {
        theme.color.ring.opacity(0.5)
    };
    (color.opacity(amount), px(3.))
}

/// Whether components should stay still.
pub fn still(cx: &App) -> bool {
    cx.reduce_motion()
}

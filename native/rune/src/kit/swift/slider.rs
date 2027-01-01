use super::*;
use button::focus_ring;
use rune::{GridTrack, Tx, col, el, row};
use rune_headless as head;
use std::ops::RangeInclusive;

const KNOB: f32 = 20.;
const TICK_KNOB: f32 = 8.;

pub struct Slider {
    inner: head::slider::Slider,
    range: RangeInclusive<f32>,
    step: f32,
    ticks: bool,
    width: f32,
    disabled: bool,
}
/// A slider from 0 to 1. `key` must be unique in the window.
pub fn slider(key: impl Into<String>, label: impl Into<String>, value: f32) -> Slider {
    let inner = head::slider::Slider::new(key, value).label(label);
    Slider { inner, range: 0. ..=1., step: 0., ticks: false, width: 200., disabled: false }
}
impl Slider {
    pub fn range(mut self, range: RangeInclusive<f32>) -> Self {
        self.range = range.clone();
        self.inner = self.inner.range(range);
        self
    }
    /// Only stops at multiples of this.
    pub fn step(mut self, step: f32) -> Self {
        self.step = step;
        self.inner = self.inner.step(step);
        self
    }
    /// A small line below every step. The knob gets narrow, as macOS draws it.
    pub fn ticks(mut self, on: bool) -> Self {
        self.ticks = on;
        self
    }
    pub fn width(mut self, w: f32) -> Self {
        self.width = w;
        self
    }
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }
    /// `done` is false while the knob is being dragged.
    pub fn on_change<S: 'static>(mut self, f: impl Fn(&mut S, f32, bool, &mut Tx) + 'static) -> Self {
        self.inner = self.inner.on_change_tx(f);
        self
    }
    pub fn build(self, t: &Theme) -> El {
        let span = self.range.end() - self.range.start();
        let steps = if self.ticks && self.step > 0. { (span / self.step).round() as usize } else { 0 };
        let ticked = steps > 0;
        let knob = if ticked { TICK_KNOB } else { KNOB };
        let inner = self.inner.knob_size(knob).disabled(self.disabled);
        let spec = inner.spec();
        let at = spec.frac(spec.value);
        let rail = if t.dark { Color::WHITE.alpha(0.14) } else { Color::BLACK.alpha(0.1) };
        let mid = (KNOB - 4.) / 2.;
        let line = |key: &str, to: usize, c: Color| {
            el().key(key).grid_place(0, to, 0, 1).h(4.).mt(mid).radius(2.).fill(c)
        };
        let thumb = el()
            .key("knob")
            .grid_place(1, 1, 0, 1)
            .size(knob, KNOB)
            .radius(knob / 2.)
            .fill(rgb(if t.dark { 0xd6d6d6 } else { 0xffffff }))
            .box_shadow(shade(0., 0., 0.5, 0.1))
            .box_shadow(shade(1., 2.5, 0., 0.25))
            .press_brightness(0.94)
            .group_press();
        // Shares that add up to 2, so rounding never leaves the grid short.
        let grid = el()
            .key("rail")
            .w_full()
            .h(KNOB)
            .grid_columns(&[
                GridTrack::new(0., at * 2.),
                GridTrack::fixed(knob),
                GridTrack::new(0., (1. - at) * 2.),
            ])
            .child(line("track", 3, rail).box_shadow(Shadow { inset: true, ..shade(0.5, 1., 0., 0.06) }))
            .child(line("fill", 2, t.accent).mr(knob / 2.))
            .child(focus_ring(thumb, t));
        let mut e = col().w(self.width).press_group().no_focus_ring().child(grid);
        if ticked {
            let tick = || el().size(1., 5.).radius(0.5).fill(t.tertiary);
            let marks = (0..=steps).map(|_| tick());
            e = e.child(row().w_full().px((knob - 1.) / 2.).justify_between().children(marks).mt(1.));
        }
        if self.disabled {
            e = e.layer_opacity(0.4);
        }
        inner.content(e).build().keyboard_focus_only()
    }
}

use super::*;
use rune::{Anim, IntoPressHandler, Spring, el};
use rune_headless as head;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Size {
    Sm,
    #[default]
    Default,
}
pub struct Switch {
    key: String,
    on: bool,
    size: Size,
    disabled: bool,
    label: Option<String>,
    acts: head::Acts,
}
/// A switch. Flip `on` in the handler. In a [`field`](super::field::field) it needs no label.
pub fn switch(key: impl Into<String>, on: bool) -> Switch {
    Switch {
        key: key.into(),
        on,
        size: Size::Default,
        disabled: false,
        label: None,
        acts: head::Acts::new(),
    }
}
impl Switch {
    pub fn size(mut self, s: Size) -> Self {
        self.size = s;
        self
    }
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }
    /// What screen readers say.
    pub fn label(mut self, s: impl Into<String>) -> Self {
        self.label = Some(s.into());
        self
    }
    /// A closure over the state, or a `TxHandler` shared with the field's label.
    pub fn on_toggle<M>(mut self, f: impl IntoPressHandler<M>) -> Self {
        self.acts.press_handler(f.into_tx_handler());
        self
    }
    pub fn build(self, t: &Theme) -> El {
        let (w, h, knob) = match self.size {
            Size::Default => (32., 18.4, 16.),
            Size::Sm => (24., 14., 12.),
        };
        let thumb = match (t.dark, self.on) {
            (false, _) => t.background,
            (true, true) => t.primary_foreground,
            (true, false) => t.foreground,
        };
        let layer = || el().radius(radius::FULL).a11y_hidden();
        // The on color fades in over the off color, so both share one 150 ms curve.
        let fill = layer().key("on").pin(Some(0.), Some(0.), Some(0.), Some(0.)).fill(t.primary);
        let fill = fill.opacity(if self.on { 1. } else { 0. }).opacity_motion(EASE);
        let x = 1. + if self.on { knob - 2. } else { 0. };
        let thumb = layer().key("thumb").absolute(x, (h - knob) / 2.).size(knob, knob).fill(thumb);
        let thumb = thumb.motion(Spring::NONE).frame_motion(Anim::from(EASE));
        let off = if t.dark { t.input.alpha(0.12) } else { t.input };
        let e = el().size(w, h).radius(radius::FULL).fill(off).border(1., t.ring.alpha(0.));
        let mut e = focus_ring(shadow_xs(e), t).child(fill).child(thumb);
        if self.disabled {
            e = e.opacity(0.5);
        }
        let s = head::Switch::new(self.on, e).disabled(self.disabled).with_acts(self.acts);
        let s = if let Some(l) = self.label { s.label(l) } else { s };
        s.build().hit_slop(4.).key(self.key)
    }
}

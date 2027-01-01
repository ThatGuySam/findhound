use super::*;
use rune::{IntoPressHandler, Spring, row};
use rune_headless as head;

pub struct Checkbox {
    key: String,
    checked: bool,
    mixed: bool,
    disabled: bool,
    invalid: bool,
    label: Option<String>,
    acts: head::Acts,
}
/// A checkbox. Flip `checked` in the handler. In a [`field`](super::field::field) it needs no
/// label of its own.
pub fn checkbox(key: impl Into<String>, checked: bool) -> Checkbox {
    Checkbox {
        key: key.into(),
        checked,
        mixed: false,
        disabled: false,
        invalid: false,
        label: None,
        acts: head::Acts::new(),
    }
}
impl Checkbox {
    /// Some of what it stands for is checked. Draws a dash, whatever `checked` is.
    pub fn indeterminate(mut self, on: bool) -> Self {
        self.mixed = on;
        self
    }
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }
    pub fn invalid(mut self, on: bool) -> Self {
        self.invalid = on;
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
        let on = self.checked || self.mixed;
        let fill = if on { t.primary } else { super::input::well(t) };
        let e = row().size(16., 16.).center().radius(4.).fill(fill).motion(Spring::NONE);
        let mut e = focus_ring(shadow_xs(e), t);
        if self.invalid {
            e = invalid_ring(e, t);
        }
        if on || !self.invalid {
            e = e.border(1., if on { t.primary } else { t.input });
        }
        if on {
            let mark = if self.mixed { &lucide::MINUS } else { &lucide::CHECK };
            // The mark shows and goes at once.
            let mark = glyph(mark, 14., t.primary_foreground).transition(Transition::none());
            e = e.child(mark);
        }
        if self.disabled {
            e = e.opacity(0.5);
        }
        let c = head::Checkbox::new(self.checked, e).indeterminate(self.mixed);
        let c = c.disabled(self.disabled).with_acts(self.acts);
        let c = if let Some(l) = self.label { c.label(l) } else { c };
        c.build().hit_slop(4.).key(self.key)
    }
}

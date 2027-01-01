use super::*;
use rune::{Tx, col};
use rune_headless as head;

/// A trigger of your own that shows and hides content below it. It adds no look.
pub struct Collapsible {
    key: String,
    open: bool,
    label: Option<String>,
    disabled: bool,
    gap: f32,
    trigger: El,
    always: Option<El>,
    content: El,
    acts: head::Acts,
}
/// Pressing `trigger` toggles. A [`button`](super::button) without its own handler works well:
/// its look stays and its press comes here.
pub fn collapsible(key: impl Into<String>, open: bool, trigger: El, content: El) -> Collapsible {
    Collapsible {
        key: key.into(),
        open,
        label: None,
        disabled: false,
        gap: 0.,
        trigger,
        always: None,
        content,
        acts: head::Acts::new(),
    }
}
impl Collapsible {
    /// What screen readers say for the trigger. Needed when it has no text.
    pub fn label(mut self, s: impl Into<String>) -> Self {
        self.label = Some(s.into());
        self
    }
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }
    /// Between the parts.
    pub fn gap(mut self, points: f32) -> Self {
        self.gap = points;
        self
    }
    /// Shown between trigger and content, open or not.
    pub fn always(mut self, e: El) -> Self {
        self.always = Some(e);
        self
    }
    pub fn on_toggle<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.acts.press_tx(f);
        self
    }
    /// The trigger and the content, to lay out yourself.
    pub fn build_parts(self) -> (El, El) {
        let key = format!("{}-trigger", self.key);
        let mut trigger = self.trigger.key(&key).role("button").expanded(self.open);
        trigger = trigger.controls(format!("{}-content", self.key)).disabled(self.disabled);
        trigger = trigger.focusable(!self.disabled).press_on_return();
        if let Some(l) = self.label {
            trigger = trigger.label(l);
        }
        if self.disabled {
            trigger = trigger.opacity(0.5);
        }
        let body = accordion::slide(self.content, self.open);
        let body = body.key(format!("{}-content", self.key)).role("region").labelled_by(key);
        (self.acts.apply(trigger, !self.disabled), body)
    }
    pub fn build(mut self) -> El {
        let (key, gap, always) = (self.key.clone(), self.gap, self.always.take());
        self.content = col().w_full().pt(gap).child(self.content);
        let (trigger, body) = self.build_parts();
        let mut top = col().w_full().gap(gap).child(trigger);
        if let Some(a) = always {
            top = top.child(a);
        }
        col().w_full().key(key).child(top).child(body)
    }
}

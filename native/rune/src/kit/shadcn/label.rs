use super::*;
use rune::{Tx, row, text};
use rune_headless as head;

pub struct Label {
    label: String,
    parts: Vec<El>,
    target: Option<String>,
    disabled: bool,
    invalid: bool,
    acts: head::Acts,
}
/// The name of a control.
pub fn label(label: impl Into<String>) -> Label {
    Label {
        label: label.into(),
        parts: vec![],
        target: None,
        disabled: false,
        invalid: false,
        acts: head::Acts::new(),
    }
}
impl Label {
    /// The key of its control. A click on the label moves focus there.
    pub fn target(mut self, key: impl Into<String>) -> Self {
        self.target = Some(key.into());
        self
    }
    /// What a click does besides, such as turning a checkbox on.
    pub fn on_press<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.acts.press_tx(f);
        self
    }
    /// After the text, 8 apart.
    pub fn child(mut self, e: El) -> Self {
        self.parts.push(e);
        self
    }
    /// Fades with the control it names.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }
    /// In the destructive color, as a form shows a label whose field is wrong.
    pub fn invalid(mut self, on: bool) -> Self {
        self.invalid = on;
        self
    }
    pub fn build(mut self, t: &Theme) -> El {
        let ink = if self.invalid { t.destructive } else { t.foreground };
        let words = text(self.label).font(font(14., 14., weight::MEDIUM)).color(ink);
        let e = row().center_y().gap(8.).role("label").child(words).children(self.parts);
        if self.disabled {
            return e.layer_opacity(0.5);
        }
        if let Some(key) = self.target {
            self.acts.press_tx_any(move |tx| tx.focus(key.clone(), false));
        }
        if self.acts.is_empty() { e } else { self.acts.apply(e, true).focusable(false) }
    }
}

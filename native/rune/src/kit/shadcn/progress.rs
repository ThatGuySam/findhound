use super::*;
use rune::{LoopSpec, col, el, row, spacer, text};

pub struct Progress {
    value: Option<f32>,
    name: String,
    title: Option<String>,
    show_value: bool,
}
/// A bar filled to `value`, from 0 to 1. As wide as its parent.
pub fn progress(value: f32) -> Progress {
    let value = if value.is_finite() { value.clamp(0., 1.) } else { 0. };
    Progress { value: Some(value), name: "Progress".into(), title: None, show_value: false }
}
/// For work without a known end: a piece of the bar keeps crossing it.
pub fn progress_indeterminate() -> Progress {
    Progress { value: None, ..progress(0.) }
}
impl Progress {
    /// What screen readers say.
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }
    /// Text above the bar. It is also the name.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }
    /// The percentage above the bar, on the right.
    pub fn show_value(mut self) -> Self {
        self.show_value = true;
        self
    }
    pub fn build(self, t: &Theme) -> El {
        let bar = el().h_full().fill(t.primary);
        let bar = match self.value {
            Some(v) => bar.w_frac(v).frame_motion(EASE),
            None => bar.w_frac(0.4).radius(4.).looping(
                LoopSpec::slide(1.5, [-1., 0.], [2.5, 0.]).essential(true),
            ),
        };
        let track = row().w_full().h(8.).radius(4.).fill(t.primary.alpha(0.2)).clip_rounded(4.);
        let mut track = track.child(bar).role("progressbar");
        if let Some(v) = self.value {
            track = track.range_value(f64::from(v * 100.).round(), 0., 100.);
        }
        let track = track.label(self.title.clone().unwrap_or(self.name));
        if self.title.is_none() && !self.show_value {
            return track;
        }
        let mut head = row().w_full().center_y();
        if let Some(title) = self.title {
            head = head.child(text(title).font(text_sm(weight::MEDIUM)).color(t.foreground));
        }
        head = head.child(spacer());
        if let (true, Some(v)) = (self.show_value, self.value) {
            let style = text_sm(weight::REGULAR).features("'tnum' 1");
            let shown = format!("{:.0}%", v * 100.);
            head = head.child(text(shown).font(style).color(t.muted_foreground));
        }
        col().w_full().gap(12.).child(head.a11y_hidden()).child(track)
    }
}

use super::*;
use rune::{col, row, text};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Variant {
    #[default]
    Default,
    Destructive,
}
pub struct Alert {
    title: String,
    variant: Variant,
    icon: Option<&'static Icon>,
    description: Option<String>,
    body: Vec<El>,
    action: Option<El>,
    colors: Option<[Color; 3]>,
}
/// A message in the page. An empty title leaves its line out.
pub fn alert(title: impl Into<String>) -> Alert {
    Alert {
        title: title.into(),
        variant: Variant::Default,
        icon: None,
        description: None,
        body: vec![],
        action: None,
        colors: None,
    }
}
impl Alert {
    pub fn variant(mut self, v: Variant) -> Self {
        self.variant = v;
        self
    }
    pub fn icon(mut self, i: &'static Icon) -> Self {
        self.icon = Some(i);
        self
    }
    pub fn description(mut self, s: impl Into<String>) -> Self {
        self.description = Some(s.into());
        self
    }
    /// Anything below the description, 4 apart.
    pub fn child(mut self, e: El) -> Self {
        self.body.push(e);
        self
    }
    /// A small control in the top right corner.
    pub fn action(mut self, e: El) -> Self {
        self.action = Some(e);
        self
    }
    /// Background, border and text for another kind of message, such as a warning.
    pub fn colors(mut self, fill: Color, border: Color, ink: Color) -> Self {
        self.colors = Some([fill, border, ink]);
        self
    }
    pub fn build(self, t: &Theme) -> El {
        let (ink, quiet) = match self.variant {
            Variant::Default => (t.card_foreground, t.muted_foreground),
            Variant::Destructive => (t.destructive, t.destructive.alpha(0.9)),
        };
        let [fill, border, ink] = self.colors.unwrap_or([t.card, t.border, ink]);
        let quiet = if self.colors.is_some() { ink.alpha(ink.a * 0.8) } else { quiet };
        let mut words = col().grow(1.).min_w(0.).gap(2.);
        if !self.title.is_empty() {
            let style = text_sm(weight::MEDIUM).tracking(-0.35);
            words = words.child(text(self.title).font(style).color(ink).truncate());
        }
        if self.description.is_some() || !self.body.is_empty() {
            let mut more = col().w_full().items_start().gap(4.);
            if let Some(s) = self.description {
                more = more.child(text(s).font(text_sm(weight::REGULAR)).color(quiet).wrap());
            }
            words = words.child(more.children(self.body));
        }
        let mut e = row().w_full().items_start().gap(12.).px(16.).py(12.).radius(radius::LG);
        e = e.fill(fill).border(1., border).border_layout().role("alert");
        if let Some(i) = self.icon {
            e = e.child(glyph(i, 16., ink).mt(2.));
        }
        e = e.child(words);
        match self.action {
            Some(a) => e.pr(72.).child(a.pin(None, Some(10.), Some(12.), None)),
            None => e,
        }
    }
}

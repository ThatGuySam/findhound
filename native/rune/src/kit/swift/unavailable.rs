use super::*;
use rune::{col, text};

pub struct Unavailable {
    title: String,
    symbol: Option<&'static Icon>,
    text: Option<String>,
    action: Option<El>,
}
/// What a place shows when it is empty or failed to load.
pub fn unavailable(title: impl Into<String>) -> Unavailable {
    Unavailable { title: title.into(), symbol: None, text: None, action: None }
}
impl Unavailable {
    pub fn symbol(mut self, i: &'static Icon) -> Self {
        self.symbol = Some(i);
        self
    }
    /// One or two sentences below the title.
    pub fn text(mut self, s: impl Into<String>) -> Self {
        self.text = Some(s.into());
        self
    }
    /// A button, if there is something to do.
    pub fn action(mut self, e: El) -> Self {
        self.action = Some(e);
        self
    }
    /// Takes all the room there is, with its content in the middle.
    pub fn build(self, t: &Theme) -> El {
        let mut e = col().w_full().grow(1.).px(24.).py(20.).center();
        if let Some(i) = self.symbol {
            e = e.child(glyph(i, 42., t.secondary).icon_stroke_scale(0.8).mb(12.));
        }
        let middle = |s: String, font, color| text(s).font(font).color(color).wrap().align(rune::Align::Center);
        e = e.child(middle(self.title, font(17., 22., 700.), t.primary).role("heading"));
        if let Some(s) = self.text {
            e = e.child(middle(s, font(12., 16., 400.), t.secondary).max_w(340.).mt(4.));
        }
        if let Some(a) = self.action {
            e = e.child(row().mt(16.).child(a));
        }
        e
    }
}

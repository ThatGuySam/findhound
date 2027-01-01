use super::*;
use rune::{col, el, row, text};

/// A titled surface. Header, content and footer come in that order, whichever are set.
pub struct Card {
    title: Option<String>,
    title_font: TextStyle,
    description: Option<String>,
    action: Option<El>,
    header_line: bool,
    body: Vec<El>,
    footer: Option<El>,
    footer_line: bool,
    space: f32,
}
pub fn card() -> Card {
    Card {
        title: None,
        title_font: font(16., 16., weight::SEMIBOLD),
        description: None,
        action: None,
        header_line: false,
        body: vec![],
        footer: None,
        footer_line: false,
        space: 24.,
    }
}
impl Card {
    pub fn title(mut self, s: impl Into<String>) -> Self {
        self.title = Some(s.into());
        self
    }
    /// 16 semibold unless set.
    pub fn title_font(mut self, style: TextStyle) -> Self {
        self.title_font = style;
        self
    }
    pub fn description(mut self, s: impl Into<String>) -> Self {
        self.description = Some(s.into());
        self
    }
    /// A control in the top right corner.
    pub fn action(mut self, e: El) -> Self {
        self.action = Some(e);
        self
    }
    /// Draws a line under the header.
    pub fn header_line(mut self) -> Self {
        self.header_line = true;
        self
    }
    /// A block of content, inset from the sides. Each call adds another, one `spacing` apart.
    pub fn content(mut self, e: El) -> Self {
        self.body.push(col().w_full().px(self.space).child(e));
        self
    }
    /// Content that reaches both edges, such as a list with lines between its rows.
    pub fn flush(mut self, e: El) -> Self {
        self.body.push(e.w_full());
        self
    }
    /// Lays out `e` at the bottom, as wide as the content.
    pub fn footer(mut self, e: El) -> Self {
        self.footer = Some(e);
        self
    }
    /// Draws a line above the footer.
    pub fn footer_line(mut self) -> Self {
        self.footer_line = true;
        self
    }
    /// Room inside and between the parts: 24 unless set. Call it before `content`.
    pub fn spacing(mut self, points: f32) -> Self {
        self.space = points;
        self
    }
    pub fn build(self, t: &Theme) -> El {
        let s = self.space;
        let mut e = col().w_full().gap(s).py(s).radius(radius::XL).fill(t.card);
        e = shadow_sm(e.border(1., t.border).border_layout());
        if self.title.is_some() || self.description.is_some() || self.action.is_some() {
            let mut words = col().gap(8.).grow(1.).min_w(0.);
            if let Some(s) = self.title {
                words = words.child(text(s).font(self.title_font).color(t.card_foreground).wrap());
            }
            if let Some(s) = self.description {
                let style = text_sm(weight::REGULAR);
                words = words.child(text(s).font(style).color(t.muted_foreground).wrap());
            }
            let mut header = row().w_full().items_start().gap(8.).px(s).child(words);
            if let Some(a) = self.action {
                header = header.child(a);
            }
            if self.header_line {
                header = header.pb(s).border_sides([0., 0., 1., 0.], t.border).border_layout();
            }
            e = e.child(header);
        }
        e = e.children(self.body);
        if let Some(f) = self.footer {
            let mut foot = row().w_full().center_y().px(s).child(f.grow(1.).min_w(0.));
            if self.footer_line {
                foot = foot.pt(s).border_sides([1., 0., 0., 0.], t.border).border_layout();
            }
            e = e.child(foot);
        }
        e
    }
}
/// A line across a card, for between its rows.
pub fn divider(t: &Theme) -> El {
    el().w_full().h(1.).fill(t.border).a11y_hidden()
}

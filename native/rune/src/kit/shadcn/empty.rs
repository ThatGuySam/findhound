use super::*;
use rune::{Align, TextWrap, col, row, text};

pub struct Empty {
    title: String,
    description: Option<String>,
    media: Option<El>,
    icon: Option<&'static Icon>,
    actions: Vec<El>,
    content: Vec<El>,
    footer: Option<El>,
    outline: bool,
    fill: Option<Color>,
    pad: f32,
}
/// What a place shows when it has nothing in it.
pub fn empty(title: impl Into<String>) -> Empty {
    Empty {
        title: title.into(),
        description: None,
        media: None,
        icon: None,
        actions: vec![],
        content: vec![],
        footer: None,
        outline: false,
        fill: None,
        pad: 48.,
    }
}
impl Empty {
    /// On a 40 wide tile above the title.
    pub fn icon(mut self, i: &'static Icon) -> Self {
        self.icon = Some(i);
        self
    }
    /// Anything else above the title, such as an avatar.
    pub fn media(mut self, e: El) -> Self {
        self.media = Some(e);
        self
    }
    pub fn description(mut self, s: impl Into<String>) -> Self {
        self.description = Some(s.into());
        self
    }
    /// A button. Several stand side by side.
    pub fn action(mut self, e: El) -> Self {
        self.actions.push(e);
        self
    }
    /// Anything below the buttons, 16 apart.
    pub fn child(mut self, e: El) -> Self {
        self.content.push(e);
        self
    }
    /// Last, 24 below the rest, such as a link to learn more.
    pub fn footer(mut self, e: El) -> Self {
        self.footer = Some(e);
        self
    }
    /// A dashed border around it.
    pub fn outline(mut self) -> Self {
        self.outline = true;
        self
    }
    pub fn fill(mut self, c: Color) -> Self {
        self.fill = Some(c);
        self
    }
    /// Space inside, 48 unless set. shadcn uses 24 in windows under 768 wide.
    pub fn padding(mut self, p: f32) -> Self {
        self.pad = p;
        self
    }
    pub fn build(self, t: &Theme) -> El {
        let centered = |e: El| e.wrap().max_w_full().align(Align::Center).text_wrap(TextWrap::Balance);
        let tile = |i| row().center().size(40., 40.).radius(radius::LG).fill(t.muted).child(glyph(i, 24., t.foreground));
        let media = self.media.or_else(|| self.icon.map(tile));
        let title = text(self.title).font(text_lg(weight::MEDIUM).tracking(-0.45)).color(t.foreground);
        let mut head = col().items_center().gap(8.).max_w(384.);
        head = head.children(media.map(|m| m.mb(8.))).child(centered(title).role("heading"));
        if let Some(s) = self.description {
            let style = font(14., 22.75, weight::REGULAR);
            head = head.child(centered(text(s).font(style).color(t.muted_foreground)));
        }
        let mut e = col().w_full().grow(1.).min_w(0.).center().gap(24.).padding(self.pad).radius(radius::LG);
        if self.outline {
            e = e.border(1., t.border).border_dash(3., 3.).border_layout();
        }
        if let Some(c) = self.fill {
            e = e.fill(c);
        }
        e = e.child(head);
        if !self.actions.is_empty() || !self.content.is_empty() {
            let mut more = col().w_full().max_w(384.).items_center().gap(16.);
            if !self.actions.is_empty() {
                more = more.child(row().justify_center().gap(8.).children(self.actions));
            }
            e = e.child(more.children(self.content));
        }
        e.children(self.footer)
    }
}

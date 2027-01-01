use super::*;
pub use super::bubble::Align;
use rune::{col, row, text};

pub struct Message {
    body: Vec<El>,
    align: Align,
    avatar: Option<El>,
    header: Option<String>,
    footer: Option<El>,
    ghost: bool,
}
/// One message: bubbles, attachments and markers under each other, with an avatar beside them.
pub fn message(body: impl IntoIterator<Item = El>) -> Message {
    let body = body.into_iter().collect();
    Message { body, align: Align::Start, avatar: None, header: None, footer: None, ghost: false }
}
/// Messages from one person, 8 apart.
pub fn message_group(messages: impl IntoIterator<Item = El>) -> El {
    col().w_full().min_w(0.).gap(8.).children(messages)
}
/// Small quiet text for a footer.
pub fn note(label: impl Into<String>, t: &Theme) -> El {
    text(label.into()).font(text_xs(weight::MEDIUM)).color(t.muted_foreground)
}
impl Message {
    pub fn align(mut self, a: Align) -> Self {
        self.align = a;
        self
    }
    /// Sits at the bottom of the message. Without one, the message uses the whole row.
    pub fn avatar(mut self, e: El) -> Self {
        self.avatar = Some(e);
        self
    }
    /// The sender's name.
    pub fn header(mut self, name: impl Into<String>) -> Self {
        self.header = Some(name.into());
        self
    }
    /// A time, a status, or a few small buttons.
    pub fn footer(mut self, e: El) -> Self {
        self.footer = Some(e);
        self
    }
    /// The bubbles have no padding, so the header and footer have none either.
    pub fn ghost(mut self, on: bool) -> Self {
        self.ghost = on;
        self
    }
    pub fn build(self, t: &Theme) -> El {
        let end = self.align == Align::End;
        let side = if self.ghost { 0. } else { 12. };
        let mut parts = vec![];
        if let Some(name) = self.header {
            parts.push(row().max_w_full().px(side).child(note(name, t).truncate()));
        }
        parts.extend(self.body);
        let has_footer = self.footer.is_some();
        if let Some(e) = self.footer {
            parts.push(row().max_w_full().px(side).center_y().child(e));
        }
        let all = col().grow(1.).min_w(0.).gap(10.).children(parts);
        let all = if end { all.items_end() } else { all.items_start() };
        let avatar = self.avatar.map(|e| {
            // Level with the last bubble, not with the footer.
            row().min_w(32.).center().radius(radius::FULL).fill(t.muted).clip_rounded(radius::FULL)
                .child(e).self_end().mb(if has_footer { 32. } else { 0. })
        });
        let line = row().w_full().min_w(0.).gap(8.);
        match (avatar, end) {
            (Some(a), true) => line.child(all).child(a),
            (Some(a), false) => line.child(a).child(all),
            (None, _) => line.child(all),
        }
    }
}

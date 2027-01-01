use super::*;
use rune::{TextWrap, Tx, col, el, row, text};
use rune_headless as head;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Variant {
    #[default]
    Default,
    Outline,
    Muted,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Size {
    #[default]
    Default,
    Sm,
    Xs,
}
enum Media {
    Plain(El),
    Icon(&'static Icon),
    Image(El),
}
/// A row with media, text and actions. It is a button when it has `on_press`.
pub struct Item {
    key: String,
    title: String,
    title_extra: Vec<El>,
    description: Option<String>,
    variant: Variant,
    size: Size,
    media: Option<Media>,
    actions: Vec<El>,
    header: Option<El>,
    footer: Option<El>,
    disabled: bool,
    acts: head::Acts,
}
/// `key` must be unique in its parent.
pub fn item(key: impl Into<String>, title: impl Into<String>) -> Item {
    Item {
        key: key.into(),
        title: title.into(),
        title_extra: vec![],
        description: None,
        variant: Variant::Default,
        size: Size::Default,
        media: None,
        actions: vec![],
        header: None,
        footer: None,
        disabled: false,
        acts: head::Acts::new(),
    }
}
impl Item {
    pub fn variant(mut self, v: Variant) -> Self {
        self.variant = v;
        self
    }
    pub fn size(mut self, s: Size) -> Self {
        self.size = s;
        self
    }
    /// Beside the title, such as a badge.
    pub fn title_extra(mut self, e: El) -> Self {
        self.title_extra.push(e);
        self
    }
    /// At most two lines.
    pub fn description(mut self, s: impl Into<String>) -> Self {
        self.description = Some(s.into());
        self
    }
    /// An icon on a 32 wide tile.
    pub fn icon(mut self, i: &'static Icon) -> Self {
        self.media = Some(Media::Icon(i));
        self
    }
    /// A picture, cut to a square with round corners.
    pub fn image(mut self, e: El) -> Self {
        self.media = Some(Media::Image(e));
        self
    }
    /// Anything else in front, such as an avatar or a bare icon.
    pub fn media(mut self, e: El) -> Self {
        self.media = Some(Media::Plain(e));
        self
    }
    pub fn action(mut self, e: El) -> Self {
        self.actions.push(e);
        self
    }
    /// A full line above the rest.
    pub fn header(mut self, e: El) -> Self {
        self.header = Some(e);
        self
    }
    /// A full line below the rest.
    pub fn footer(mut self, e: El) -> Self {
        self.footer = Some(e);
        self
    }
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }
    pub fn on_press<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.acts.press_tx(f);
        self
    }
    pub fn build(self, t: &Theme) -> El {
        let xs = self.size == Size::Xs;
        let (gap, px, py) = match self.size {
            Size::Default => (16., 16., 16.),
            Size::Sm => (10., 16., 12.),
            Size::Xs => (8., 10., 8.),
        };
        let mut line = row().w_full().center_y().gap(gap);
        if let Some(m) = self.media {
            let m = match m {
                Media::Plain(e) => e,
                Media::Icon(i) => el()
                    .center()
                    .size(32., 32.)
                    .radius(radius::SM)
                    .fill(t.muted)
                    .border(1., t.border)
                    .child(glyph(i, 16., t.foreground)),
                Media::Image(e) => {
                    let s = if xs { 24. } else { 40. };
                    el().size(s, s).radius(radius::SM).clip_rounded(radius::SM).child(e.w_full().h_full())
                }
            };
            // With two lines of text, media lines up with the title.
            line = line.child(if self.description.is_some() {
                row().self_start().pt(2.).child(m)
            } else {
                row().child(m)
            });
        }
        let title = font(14., 19.25, weight::MEDIUM);
        let mut words = col().grow(1.).min_w(0.).gap(if xs { 0. } else { 4. });
        words = words.child(
            row()
                .gap(8.)
                .center_y()
                .child(text(self.title.clone()).font(title).color(t.foreground).truncate().shrink())
                .children(self.title_extra),
        );
        if let Some(s) = self.description {
            let style = if xs { font(12., 18., 400.) } else { font(14., 21., 400.) };
            let s = text(s).font(style).color(t.muted_foreground);
            words = words.child(s.wrap().max_lines(2).text_wrap(TextWrap::Balance));
        }
        line = line.child(words);
        if !self.actions.is_empty() {
            line = line.child(row().center_y().gap(8.).children(self.actions));
        }
        let (fill, edge) = match self.variant {
            Variant::Default => (t.accent.alpha(0.), t.border.alpha(0.)),
            Variant::Outline => (t.accent.alpha(0.), t.border),
            Variant::Muted => (t.muted.alpha(0.5), t.border.alpha(0.)),
        };
        let mut e = col().w_full().gap(gap).px(px).py(py).radius(radius::MD).fill(fill);
        e = e.border(1., edge).border_layout();
        for part in [self.header, Some(line), self.footer].into_iter().flatten() {
            e = e.child(part.w_full());
        }
        if self.disabled {
            e = e.opacity(0.5);
        }
        if self.acts.is_empty() {
            return e.role("listitem").key(self.key);
        }
        let quick = bezier(0.1, 0.4, 0., 0.2, 1.);
        let e = focus_ring(e.hover_fill(t.accent.alpha(0.5)).hover_motion(quick, quick), t);
        head::Button::new(e)
            .label(self.title)
            .disabled(self.disabled)
            .with_acts(self.acts)
            .build()
            .key(self.key)
    }
}
/// Items in a list, touching. Put a [`separator`] between them if they have no border.
pub fn group(items: impl IntoIterator<Item = El>) -> El {
    col().w_full().role("list").children(items)
}
pub fn separator(t: &Theme) -> El {
    el().w_full().h(1.).fill(t.border).a11y_hidden()
}

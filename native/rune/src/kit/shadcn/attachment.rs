use super::marker::{shimmer, spin};
use super::*;
use rune::{ScrollFade, ScrollSnapAlign, ScrollSnapType, Tx, col, el, row, text};
use rune_headless as head;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Size {
    Xs,
    Sm,
    #[default]
    Default,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    /// Empty and waiting, with a dashed border.
    Idle,
    Uploading,
    Processing,
    Error,
    #[default]
    Done,
}
pub struct Attachment {
    key: String,
    title: String,
    detail: Option<String>,
    icon: Option<&'static Icon>,
    image: Option<El>,
    size: Size,
    state: State,
    vertical: bool,
    actions: Vec<El>,
    acts: Option<head::Acts>,
}
/// A file card. An empty title shows only the icon or image.
pub fn attachment(key: impl Into<String>, title: impl Into<String>) -> Attachment {
    Attachment {
        key: key.into(),
        title: title.into(),
        detail: None,
        icon: None,
        image: None,
        size: Size::Default,
        state: State::Done,
        vertical: false,
        actions: vec![],
        acts: None,
    }
}
/// Cards in a row that scrolls sideways, stops at each card and fades at its ends.
pub fn attachment_group(key: impl Into<String>, cards: impl IntoIterator<Item = El>) -> El {
    let cards = cards.into_iter().map(|e| e.scroll_snap_align(ScrollSnapAlign::Start));
    row().key(key.into()).w_full().min_w(0.).gap(12.).px(4.).py(4.).items_start().children(cards)
        .scroll_x()
        .scroll_padding(4.)
        .scroll_snap_type(ScrollSnapType::x_mandatory())
        .scroll_fade(ScrollFade::feather(40.))
}
impl Attachment {
    /// The file type and size, the progress, or what went wrong.
    pub fn description(mut self, s: impl Into<String>) -> Self {
        self.detail = Some(s.into());
        self
    }
    pub fn icon(mut self, i: &'static Icon) -> Self {
        self.icon = Some(i);
        self
    }
    /// A square preview in place of the icon.
    pub fn image(mut self, e: El) -> Self {
        self.image = Some(e);
        self
    }
    pub fn size(mut self, s: Size) -> Self {
        self.size = s;
        self
    }
    pub fn state(mut self, s: State) -> Self {
        self.state = s;
        self
    }
    /// The preview on top, the text below.
    pub fn vertical(mut self, on: bool) -> Self {
        self.vertical = on;
        self
    }
    /// Small buttons at the end: [`action`].
    pub fn actions(mut self, all: impl IntoIterator<Item = El>) -> Self {
        self.actions = all.into_iter().collect();
        self
    }
    /// Makes the whole card a button.
    pub fn on_press<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        let mut acts = head::Acts::new();
        acts.press_tx(f);
        self.acts = Some(acts);
        self
    }
    pub fn build(self, t: &Theme) -> El {
        // Gap, text, padding beside text, padding of the media, media size, icon.
        let (gap, style, px, py, pad, side, mark) = match self.size {
            Size::Default => (8., font(14., 17.5, weight::MEDIUM), 10., 8., 8., 40., 16.),
            Size::Sm => (10., font(12., 15., weight::MEDIUM), 8., 6., 6., 32., 16.),
            Size::Xs => (6., font(12., 15., weight::MEDIUM), 6., 4., 4., 28., 14.),
        };
        let bad = self.state == State::Error;
        let busy = matches!(self.state, State::Uploading | State::Processing);
        let has_text = !self.title.is_empty();
        let corner = if self.size == Size::Xs { radius::LG } else { radius::XL };
        let (ink, paper) =
            if bad { (t.destructive, t.destructive.alpha(0.1)) } else { (t.foreground, t.muted) };
        let media = (self.image.is_some() || self.icon.is_some()).then(|| {
            let round = if self.size == Size::Xs { radius::MD } else { radius::LG };
            let m = row().center().radius(round).fill(paper);
            let m = if self.vertical { m.w_full().aspect_ratio(1.) } else { m.w(side).h(side) };
            match (self.image, self.icon) {
                (Some(e), _) => {
                    let dim = !matches!(self.state, State::Done | State::Idle);
                    m.clip_rounded(round).child(e.opacity(if dim { 0.6 } else { 1. }))
                }
                (_, Some(_)) if self.state == State::Uploading => {
                    m.child(spin(if self.vertical { 24. } else { mark }, ink))
                }
                (_, Some(i)) => m.child(glyph(i, if self.vertical { 24. } else { mark }, ink)),
                _ => m,
            }
        });
        let words = has_text.then(|| {
            let title = if busy {
                row().max_w_full().child(shimmer(self.title.clone(), style, t.card_foreground, t))
            } else {
                text(self.title.clone()).font(style).color(t.card_foreground).truncate()
            };
            let quiet = if bad { t.destructive.alpha(0.8) } else { t.muted_foreground };
            let detail = self.detail.clone().map(|d| {
                let d = text(d).font(font(12., 16., weight::REGULAR).features("'tnum' 1"));
                d.color(quiet).truncate().max_w_full()
            });
            let c = col().min_w(0.).gap(2.).items_start().child(title.max_w_full()).children(detail);
            if self.vertical { c.w_full().px(4.) } else { c.grow(1.).shrink() }
        });
        let has_media = media.is_some();
        let e = if self.vertical { col().items_start() } else { row().center_y() };
        let mut e = e.gap(gap).max_w_full().min_w(0.).radius(corner).fill(t.card);
        // Media sits closer to the edge than text does.
        let (top, left) = if has_media { (pad, pad) } else { (py, px) };
        let (bottom, right) = if has_text { (py, px) } else { (pad, pad) };
        e = e.pt(top).pl(left).pb(bottom).pr(right);
        e = match (self.vertical, has_text) {
            (true, true) => e.w(120.),
            (true, false) => e.w(96.),
            (false, true) => e.min_w(160.),
            (false, false) => e,
        };
        let line = if bad { t.destructive.alpha(0.3) } else { t.border };
        e = e.border(1., line).focus_visible_within_ring(1., 0., t.ring.alpha(0.5));
        if self.state == State::Idle {
            e = e.border_dash(3., 3.);
        }
        e = e.children(media).children(words);
        if let Some(acts) = self.acts {
            e = eased(e.hover_fill(t.card.mix(t.muted, 0.5)));
            let hit = el().pin(Some(0.), Some(0.), Some(0.), Some(0.)).radius(corner);
            let name = if has_text { self.title.clone() } else { "Attachment".into() };
            e = e.child(head::Button::new(hit).label(name).with_acts(acts).build().no_focus_ring().key(format!("{}-open", self.key)));
        }
        if !self.actions.is_empty() {
            let all = row().center_y().children(self.actions);
            e = e.child(if self.vertical { all.gap(4.).pin(None, Some(12.), Some(12.), None) } else { all });
        }
        e.key(self.key).busy(busy)
    }
}
/// A small button for [`Attachment::actions`].
pub fn action<S: 'static>(
    key: impl Into<String>, icon: &'static Icon, name: impl Into<String>, f: impl Fn(&mut S, &mut Tx) + 'static,
    t: &Theme,
) -> El {
    use super::button::{Size, Variant, icon_button};
    icon_button(key, icon, name).variant(Variant::Ghost).size(Size::IconXs).on_press(f).build(t)
}

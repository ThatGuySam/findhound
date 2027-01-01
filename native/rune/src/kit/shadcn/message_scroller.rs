use super::button::{Size, Variant, icon_button};
use super::*;
use rune::{ScrollFade, ScrollPos, ScrollSpec, col, row};

/// What the list can still scroll to. Keep one per list.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct State {
    above: bool,
    below: bool,
}
impl State {
    /// More messages are above.
    pub fn above(&self) -> bool {
        self.above
    }
    /// More messages are below.
    pub fn below(&self) -> bool {
        self.below
    }
    fn moved(&mut self, p: ScrollPos) {
        self.above = p.offset[1] > 8.;
        self.below = p.max[1] - p.offset[1] > 8.;
    }
}
pub struct MessageScroller {
    key: String,
    state: State,
    rows: Vec<El>,
    gap: f32,
    pad: f32,
    start: bool,
}
/// A list of messages that stays at the bottom while new ones arrive, unless someone scrolled
/// up. A round button returns to the bottom. Give each row a stable key.
pub fn message_scroller(key: impl Into<String>, state: &State, rows: impl IntoIterator<Item = El>) -> MessageScroller {
    let rows = rows.into_iter().collect();
    MessageScroller { key: key.into(), state: *state, rows, gap: 32., pad: 0., start: false }
}
impl MessageScroller {
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }
    /// Room above the first message and below the last.
    pub fn pad(mut self, pad: f32) -> Self {
        self.pad = pad;
        self
    }
    /// Also shows a button that goes to the first message.
    pub fn start_button(mut self, on: bool) -> Self {
        self.start = on;
        self
    }
    /// `of` finds the [`State`] in the app.
    pub fn build<S: 'static>(self, of: impl Fn(&mut S) -> &mut State + 'static, t: &Theme) -> El {
        let list = format!("{}-viewport", self.key);
        let content = col().w_full().gap(self.gap).py(self.pad).children(self.rows);
        let view = col().key(list.clone()).w_full().grow(1.).min_h(0.).child(content)
            .scroll(ScrollSpec { stick_bottom: true })
            .scroll_fade(ScrollFade::strength(40.).full_at(96.).end_only().linear())
            .role("log").label("Messages")
            .on_scroll_offset_state(move |s: &mut S, p, _| of(s).moved(p));
        let jump = |up: bool, on: bool| {
            let to = list.clone();
            let (id, icon, name) = if up {
                ("start", &lucide::ARROW_UP, "Scroll to start")
            } else {
                ("end", &lucide::ARROW_DOWN, "Scroll to end")
            };
            let b = icon_button(format!("{}-{id}", self.key), icon, name)
                .variant(Variant::Secondary).size(Size::IconSm).disabled(!on)
                .on_press(move |_: &mut S, tx| if up { tx.scroll_to_y(&to, 0.) } else { tx.scroll_to_bottom(&to) });
            let b = eased(b.build(t).fill(t.background).hover_fill(t.muted).border(1., t.border));
            let away = if up { -32. } else { 32. };
            let curve = if on { bezier(0.2, 0.23, 1., 0.32, 1.) } else { bezier(0.4, 0.7, 0., 0.84, 0.) };
            let b = b.opacity(if on { 1. } else { 0. }).opacity_motion(curve)
                .scale(if on { 1. } else { 0.95 }).scale_motion(curve)
                .offset(0., if on { 0. } else { away }).offset_motion(curve);
            let (top, bottom) = if up { (Some(16.), None) } else { (None, Some(16.)) };
            let lane = row().justify_center().pin(Some(0.), top, Some(0.), bottom).child(b);
            if on { lane } else { lane.inert().a11y_hidden() }
        };
        let mut e = col().key(self.key.clone()).w_full().h_full().min_h(0.).clip_x().clip_y().child(view);
        if self.start {
            e = e.child(jump(true, self.state.above));
        }
        e.child(jump(false, self.state.below))
    }
}

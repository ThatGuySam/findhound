use super::button::{Size, Variant, icon_button};
use super::*;
use rune::{
    Direction, Key, KeyEvent, Mods, ScrollPos, ScrollSnapAlign, ScrollSnapStop, ScrollSnapType, ScrollSpec, Tx, col, row,
};

/// Where a carousel is. Keep one per carousel.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct State {
    at: usize,
    back: bool,
    forth: bool,
    /// How far apart the slides are.
    step: f32,
}
impl State {
    /// The first slide in view, from 0.
    pub fn selected(&self) -> usize {
        self.at
    }
    pub fn can_go_back(&self) -> bool {
        self.back
    }
    pub fn can_go_forward(&self) -> bool {
        self.forth
    }
}
pub struct Carousel {
    key: String,
    state: State,
    slides: Vec<El>,
    part: f32,
    gap: f32,
    height: Option<f32>,
    rtl: bool,
}
/// Slides that move sideways with drag, a trackpad, the arrow keys or the two round buttons,
/// which sit 48 outside. Leave room for them.
pub fn carousel(key: impl Into<String>, state: &State, slides: impl IntoIterator<Item = El>) -> Carousel {
    let slides = slides.into_iter().collect();
    Carousel { key: key.into(), state: *state, slides, part: 1., gap: 16., height: None, rtl: false }
}
impl Carousel {
    /// How much of the width one slide takes. `1. / 3.` shows three.
    pub fn basis(mut self, part: f32) -> Self {
        self.part = part;
        self
    }
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }
    /// Moves up and down, in a view this high.
    pub fn vertical(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }
    /// Right to left. The arrow keys and the buttons swap too.
    pub fn rtl(mut self, on: bool) -> Self {
        self.rtl = on;
        self
    }
    /// `of` finds the [`State`] in the app.
    pub fn build<S: 'static>(self, of: impl Fn(&mut S) -> &mut State + 'static, t: &Theme) -> El {
        let track = format!("{}-track", self.key);
        let (count, part, gap) = (self.slides.len(), self.part, self.gap);
        let down = self.height.is_some();
        let slides = self.slides.into_iter().enumerate().map(|(i, e)| {
            let s = col().key(format!("{}-slide-{i}", self.key)).child(e)
                .scroll_snap_align(ScrollSnapAlign::Start).scroll_snap_stop(ScrollSnapStop::Normal)
                .role("group").role_description("slide").position_in_set(i + 1, count);
            match self.height {
                Some(h) => s.w_full().h((h + gap) * part).pt(gap),
                None => s.w_frac(part).pl(gap),
            }
        });
        // The first slide's gap hides past the start edge.
        let list = if down {
            let h = self.height.unwrap_or_default();
            col().w_full().h(h + gap).mt(-gap).children(slides)
                .scroll(ScrollSpec { stick_bottom: false }).scroll_snap_type(ScrollSnapType::y_mandatory())
        } else {
            row().ml(-gap).grow(1.).min_w(0.).children(slides)
                .scroll_x().scroll_snap_type(ScrollSnapType::x_mandatory())
        };
        let list = list.key(track).scroll_mouse_drag(true).on_scroll_offset_state(
            move |s: &mut S, p: ScrollPos, _| {
                let i = down as usize;
                let step = (p.viewport[i] * part).max(1.);
                let at = p.target.map_or(p.offset[i], |to| to[i]);
                *of(s) = State {
                    at: (at / step).round().max(0.) as usize,
                    back: at > 1.,
                    forth: at < p.max[i] - 1.,
                    step,
                };
            },
        );
        let view = if down { col().w_full() } else { row().w_full() }.min_w(0.).clip_x().clip_y().child(list);
        let (st, rtl) = (self.state, self.rtl);
        let base = self.key.clone();
        let go = move |by: isize, tx: &mut Tx| {
            let to = st.at.saturating_add_signed(by).min(count.saturating_sub(1));
            let at = to as f32 * st.step;
            tx.scroll_to(format!("{base}-track"), if down { 0. } else { at }, if down { at } else { 0. });
        };
        let go = std::rc::Rc::new(go);
        let arrow = |next: bool| {
            let go = go.clone();
            let (id, icon, name) = if next {
                ("next", &lucide::ARROW_RIGHT, "Next slide")
            } else {
                ("prev", &lucide::ARROW_LEFT, "Previous slide")
            };
            let b = icon_button(format!("{}-{id}", self.key), icon, name)
                .variant(Variant::Outline).size(Size::IconSm)
                .disabled(if next { !st.forth } else { !st.back })
                .on_press(move |_: &mut S, tx| go(if next { 1 } else { -1 }, tx))
                .build(t).radius(radius::FULL);
            let b = if down { b.rotate(std::f32::consts::FRAC_PI_2) } else { b.mirror_in_rtl() };
            let lane = row().center().child(b);
            match (down, next) {
                (false, false) => lane.pin(Some(-48.), Some(0.), None, Some(0.)),
                (false, true) => lane.pin(None, Some(0.), Some(-48.), Some(0.)),
                (true, false) => lane.pin(Some(0.), Some(-48.), Some(0.), None),
                (true, true) => lane.pin(Some(0.), None, Some(0.), Some(-48.)),
            }
        };
        let (prev, next) = (arrow(false), arrow(true));
        let e = col().key(self.key).w_full().role("region").role_description("carousel")
            .child(view).child(prev).child(next)
            .on_key(move |_: &mut S, ev: &KeyEvent, tx| {
                if ev.mods != Mods::default() {
                    return false;
                }
                let by = match ev.key {
                    Key::Left => -1,
                    Key::Right => 1,
                    _ => return false,
                };
                go(if rtl { -by } else { by }, tx);
                true
            });
        if rtl { e.dir(Direction::Rtl) } else { e }
    }
}

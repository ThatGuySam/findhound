//! shadcn's MessageScroller: a chat that keeps its reader's place.
//!
//! It follows new text while it is at the end, and stops as soon as the reader scrolls
//! away. A new turn moves near the top, so that the answer grows into free room below it.
//! Older messages can come in above without moving anything. Only rows near the visible
//! part are drawn, so long chats stay quick.
use super::*;
use gpui::{
    AnyElement, App, Context, ElementId, Entity, FollowMode, Hsla, IntoElement, KeyDownEvent,
    ListAlignment, ListOffset, ListState, Pixels, RenderOnce, Styled, Task, Window, canvas, div,
    linear_color_stop, linear_gradient, list, prelude::*, px,
};
use gpui_base::{Easing, Scrollbar, ScrollbarMode};
use std::{
    cell::RefCell,
    ops::Range,
    rc::Rc,
    time::{Duration, Instant},
};

/// Closer to an edge than this counts as being there.
const EDGE: Pixels = px(8.);
/// What a row that was never drawn counts for in the scroll bar.
const GUESS: Pixels = px(80.);
const RISE: Duration = Duration::from_millis(350);

/// Where a chat opens.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OpenAt {
    Start,
    #[default]
    End,
    /// At the last turn, unless it is so short that the end shows all of it.
    LastTurn,
}

#[derive(Clone, Copy, Default)]
struct Row {
    /// It starts a turn.
    turn: bool,
    /// Without the space around it. None until it was drawn.
    height: Option<Pixels>,
    born: Option<Instant>,
}

#[derive(Clone, Copy, PartialEq)]
enum Settle {
    Open(OpenAt),
    Turn(usize),
    /// Moved to a turn, and now a bit back to show what came before it.
    Peek,
}

/// Knows the rows and the position. The messages themselves stay with the app, which tells
/// it about every change.
pub struct MessageScrollerState {
    list: ListState,
    rows: Rc<RefCell<Vec<Row>>>,
    follow: bool,
    peek: Pixels,
    padding: Pixels,
    gap: Pixels,
    /// The turn that has room kept free below it.
    turn: Option<usize>,
    settle: Option<(Settle, u8)>,
    guess: bool,
    height: Pixels,
    glide: Option<Task<()>>,
    /// Kept from the last layout, as the list forgets places when it changes.
    seen: Seen,
}
#[derive(Clone, Default, PartialEq)]
struct Seen {
    hidden: (bool, bool),
    visible: Range<usize>,
    turn: Option<usize>,
}

impl MessageScrollerState {
    /// One entry per row: whether it starts a turn. That is usually what the person wrote.
    pub fn new(rows: impl IntoIterator<Item = bool>, cx: &mut Context<Self>) -> Self {
        let rows: Vec<Row> = rows.into_iter().map(row).collect();
        let list = ListState::new(rows.len(), ListAlignment::Top, px(400.));
        let this = cx.weak_entity();
        // Only the reader's own scrolling arrives here.
        list.set_scroll_handler(move |_, _, cx| {
            let this = this.clone();
            cx.defer(move |cx| {
                let _ = this.update(cx, |this, cx| {
                    this.glide = None;
                    this.settle = None;
                    cx.notify()
                });
            })
        });
        let mut this = Self {
            list,
            rows: Rc::new(RefCell::new(rows)),
            follow: true,
            peek: px(64.),
            padding: px(0.),
            gap: px(0.),
            turn: None,
            settle: None,
            guess: true,
            height: px(0.),
            glide: None,
            seen: Seen::default(),
        };
        this.open(OpenAt::End);
        this
    }
    /// Whether it stays at the end while text comes in. On by default.
    pub fn follow(mut self, follow: bool) -> Self {
        self.follow = follow;
        self.open(OpenAt::End);
        self
    }
    /// How much of the message before a new turn stays visible. 64 by default.
    pub fn peek(mut self, peek: Pixels) -> Self {
        self.peek = peek;
        self
    }
    pub fn set_peek(&mut self, peek: Pixels) {
        self.peek = peek;
    }
    pub fn open_at(mut self, at: OpenAt) -> Self {
        self.open(at);
        self
    }

    fn open(&mut self, at: OpenAt) {
        self.turn = None;
        self.guess = true;
        self.settle = Some((Settle::Open(at), 0));
        // Also when it opens further up, so that reaching the end starts to follow.
        self.list.set_follow_mode(if self.follow {
            FollowMode::Tail
        } else {
            FollowMode::Normal
        });
        match at {
            OpenAt::Start => self.list.scroll_to(ListOffset::default()),
            OpenAt::End => self.to_end(),
            OpenAt::LastTurn => match self.rows.borrow().iter().rposition(|row| row.turn) {
                Some(n) => self.list.scroll_to(at_row(n)),
                None => self.to_end(),
            },
        }
    }
    fn to_end(&self) {
        if self.follow {
            self.list.set_follow_mode(FollowMode::Tail);
        }
        self.list.scroll_to_end();
    }

    pub fn len(&self) -> usize {
        self.rows.borrow().len()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Show another chat.
    pub fn reset(
        &mut self,
        rows: impl IntoIterator<Item = bool>,
        at: OpenAt,
        cx: &mut Context<Self>,
    ) {
        let rows: Vec<Row> = rows.into_iter().map(row).collect();
        self.list.reset(rows.len());
        *self.rows.borrow_mut() = rows;
        self.glide = None;
        self.open(at);
        cx.notify()
    }

    /// Rows came in at the end. One that starts a turn moves near the top.
    pub fn append(&mut self, rows: impl IntoIterator<Item = bool>, cx: &mut Context<Self>) {
        let old = self.len();
        let now = cx.background_executor().now();
        let new: Vec<Row> = rows
            .into_iter()
            .map(|turn| Row {
                turn,
                height: None,
                born: Some(now),
            })
            .collect();
        if new.is_empty() {
            return;
        }
        let turns: Vec<usize> = (0..new.len()).filter(|n| new[*n].turn).collect();
        self.list.splice(old..old, new.len());
        self.rows.borrow_mut().extend(new);
        if old == 0 {
            self.list.scroll_to_end();
        } else {
            // It is no longer last, so the space below it changes.
            self.list.remeasure_items(old - 1..old);
        }
        // Several turns at once are a chat that catches up, which stays at its end.
        if let Some(first) = turns.first()
            && !(turns.len() > 1 && self.list.is_following_tail())
        {
            self.glide = None;
            self.turn = Some(old + first);
            self.settle = Some((Settle::Turn(old + first), 0));
            self.to_end();
        }
        cx.notify()
    }

    /// Older rows came in at the start. What is visible stays where it is.
    pub fn prepend(&mut self, rows: impl IntoIterator<Item = bool>, cx: &mut Context<Self>) {
        let new: Vec<Row> = rows.into_iter().map(row).collect();
        let count = new.len();
        if count == 0 {
            return;
        }
        let top = self.list.logical_scroll_top();
        let held = !self.list.is_following_tail();
        self.list.splice(0..0, count);
        self.rows.borrow_mut().splice(0..0, new);
        self.list.remeasure_items(count..count + 1);
        self.turn = self.turn.map(|n| n + count);
        if held && self.len() > count {
            // The row that was first now has the gap above it instead of the padding.
            let more = if top.item_ix == 0 {
                self.gap - self.padding
            } else {
                px(0.)
            };
            self.list.scroll_to(ListOffset {
                item_ix: top.item_ix + count,
                offset_in_item: (top.offset_in_item + more).max(px(0.)),
            });
        }
        cx.notify()
    }

    /// Call it when a message changed, such as one that is still being written.
    pub fn changed(&mut self, rows: Range<usize>, cx: &mut Context<Self>) {
        self.list.remeasure_items(rows);
        cx.notify()
    }

    pub fn remove(&mut self, rows: Range<usize>, cx: &mut Context<Self>) {
        self.list.splice(rows.clone(), 0);
        self.rows.borrow_mut().drain(rows.clone());
        self.turn = self.turn.and_then(|n| match n {
            n if n < rows.start => Some(n),
            n if n >= rows.end => Some(n - rows.len()),
            _ => None,
        });
        if let Some(last) = self.len().checked_sub(1) {
            self.list.remeasure_items(last..last + 1);
            self.list.remeasure_items(0..1);
        }
        cx.notify()
    }

    /// Whether messages are hidden above and below.
    pub fn hidden(&self) -> (bool, bool) {
        self.seen.hidden
    }
    /// Whether it moves along with new text right now.
    pub fn is_following(&self) -> bool {
        self.list.is_following_tail()
    }
    /// The rows that can be read, without one that only peeks in above a turn.
    pub fn visible(&self) -> Range<usize> {
        self.seen.visible.clone()
    }
    /// The turn that is being read, even when its start is further up. For a list of
    /// contents that marks it.
    pub fn current_turn(&self) -> Option<usize> {
        self.seen.turn
    }

    /// Only right after a layout.
    fn look(&self) -> Seen {
        let rows = self.rows.borrow();
        let view = self.list.viewport_bounds();
        let Some(last) = rows.len().checked_sub(1) else {
            return Seen::default();
        };
        let top = self.list.logical_scroll_top();
        let above = top.item_ix > 0 || top.offset_in_item > EDGE;
        let start = |n| Some(self.list.bounds_for_item(n)?.top() + self.above(n));
        let below = match (start(last), rows[last].height) {
            _ if self.list.is_following_tail() => false,
            // Without the free room below a turn.
            (Some(start), Some(height)) => start + height + self.padding > view.bottom() + EDGE,
            _ => top.item_ix < last,
        };
        let line = view.top() + self.padding + self.peek;
        let read_from = if above { line } else { view.top() };
        let shown = |n: &usize| {
            let bounds = self.list.bounds_for_item(*n);
            bounds.is_some_and(|b| b.bottom() > read_from)
                && start(*n).is_some_and(|start| start < view.bottom())
        };
        let first = (top.item_ix..=last).find(shown).unwrap_or(top.item_ix);
        let count = (first..=last).take_while(shown).count();
        let passed =
            |n: &usize| *n < top.item_ix || start(*n).is_some_and(|start| start <= line + px(0.5));
        Seen {
            hidden: (above, below),
            visible: first..first + count,
            turn: (0..=last).rev().filter(|n| rows[*n].turn).find(passed),
        }
    }
    /// The space above a row, which is a part of it.
    fn above(&self, n: usize) -> Pixels {
        if n == 0 { self.padding } else { self.gap }
    }

    /// Bring the start of a row to the top, such as a search result.
    pub fn scroll_to(&mut self, n: usize, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if n >= self.len() {
            return false;
        }
        let offset_in_item = (self.above(n) - self.padding).max(px(0.));
        let to = ListOffset {
            item_ix: n,
            offset_in_item,
        };
        self.glide(Some(to), window, cx);
        true
    }
    pub fn scroll_to_start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.glide(Some(ListOffset::default()), window, cx)
    }
    /// Also follows new text again.
    pub fn scroll_to_end(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.glide(None, window, cx)
    }

    fn at(&self) -> Pixels {
        -self.list.scroll_px_offset_for_scrollbar().y
    }
    /// Move smoothly to a place, or to the end. A far one is reached with a jump first.
    fn glide(&mut self, to: Option<ListOffset>, window: &mut Window, cx: &mut Context<Self>) {
        self.settle = None;
        let arrive = move |this: &Self| match to {
            Some(to) => this.list.scroll_to(to),
            None => this.to_end(),
        };
        self.list.pause_following_tail();
        let goal = move |this: &Self| match to {
            Some(to) => {
                let now = this.list.logical_scroll_top();
                this.list.scroll_to(to);
                let at = this.at();
                this.list.scroll_to(now);
                at.min(this.list.max_offset_for_scrollbar().y)
            }
            None => this.list.max_offset_for_scrollbar().y,
        };
        if still(cx) {
            arrive(self);
            return cx.notify();
        }
        let (now, end, far) = (self.at(), goal(self), self.height * 1.5);
        if (end - now).abs() > far {
            self.list
                .scroll_by((end - now).signum() * ((end - now).abs() - far));
        }
        let from = self.at();
        let curve = Easing::cubic_bezier(0.23, 1., 0.32, 1.).unwrap();
        self.glide = Some(cx.spawn_in(window, async move |this, cx| {
            let timer = cx.background_executor().clone();
            let start = timer.now();
            loop {
                timer.timer(Duration::from_millis(8)).await;
                let time = (timer.now() - start).as_secs_f32() / 0.4;
                let moved = this.update(cx, |this, cx| {
                    if time >= 1. {
                        arrive(this);
                    } else {
                        let at = from + (goal(this) - from) * curve.sample(time);
                        this.list.scroll_by(at - this.at());
                    }
                    cx.notify()
                });
                if time >= 1. || moved.is_err() {
                    return;
                }
            }
        }));
        cx.notify()
    }

    /// How high the last row has to be, so that the turn can be near the top.
    fn room(&self) -> Pixels {
        let rows = self.rows.borrow();
        let Some(turn) = self.turn.filter(|n| *n < rows.len()) else {
            return px(0.);
        };
        let taken = |row: &Row| row.height.unwrap_or(GUESS) + self.gap;
        let before: Pixels = rows[turn..rows.len() - 1]
            .iter()
            .map(taken)
            .fold(px(0.), |a, b| a + b);
        (self.height - self.padding * 2. - self.peek - before).max(px(0.))
    }

    /// What can only be decided once new rows have a height. True while it goes on.
    fn settle(&mut self) -> bool {
        let Some((what, frames)) = self.settle else {
            return false;
        };
        let rows = self.rows.borrow();
        if self.height <= px(0.) || frames == 0 {
            self.settle = Some((what, 1));
            return !rows.is_empty();
        }
        self.settle = None;
        match what {
            Settle::Open(OpenAt::LastTurn) => {
                let turn = rows.iter().rposition(|row| row.turn);
                let top = self.list.logical_scroll_top();
                if turn.is_some_and(|n| n > 0 && top == at_row(n)) {
                    // It didn't fit, or the list would have stopped further up.
                    let more = self.gap - self.padding - self.peek;
                    self.list.scroll_by(more);
                    self.settle = Some((Settle::Peek, 0));
                } else if turn.is_some() {
                    drop(rows);
                    self.to_end();
                    return true;
                }
            }
            Settle::Turn(turn) => {
                let height = |row: &Row| row.height.unwrap_or(px(0.)) + self.gap;
                let whole = rows[turn..].iter().map(height).fold(px(0.), |a, b| a + b) - self.gap;
                if whole > self.height - self.padding * 2. - self.peek {
                    // Longer than the room. Show its start instead of its end.
                    self.list.scroll_to(at_row(turn));
                    self.list.scroll_by(self.gap - self.padding - self.peek);
                } else if !self.follow {
                    // Stay here when the answer outgrows the room.
                    self.list.scroll_to(self.list.logical_scroll_top());
                }
            }
            _ => {}
        }
        self.settle.is_some()
    }
}
fn row(turn: bool) -> Row {
    Row {
        turn,
        ..Default::default()
    }
}
fn at_row(n: usize) -> ListOffset {
    ListOffset {
        item_ix: n,
        offset_in_item: px(0.),
    }
}

type Draw = Rc<dyn Fn(usize, &mut Window, &mut App) -> AnyElement>;

/// Fills its parent, which needs a height.
#[derive(IntoElement)]
pub struct MessageScroller {
    state: Entity<MessageScrollerState>,
    draw: Draw,
    gap: Option<Pixels>,
    padding: Pixels,
    fade: Option<Hsla>,
    to_start: bool,
    to_end: bool,
    rise: bool,
    busy: bool,
}

/// `draw` makes the row with a number, such as a message or marker.
pub fn message_scroller(
    state: &Entity<MessageScrollerState>,
    draw: impl Fn(usize, &mut Window, &mut App) -> AnyElement + 'static,
) -> MessageScroller {
    MessageScroller {
        state: state.clone(),
        draw: Rc::new(draw),
        gap: None,
        padding: px(0.),
        fade: None,
        to_start: false,
        to_end: true,
        rise: false,
        busy: false,
    }
}

impl MessageScroller {
    /// Between messages.
    pub fn gap(mut self, gap: impl Into<Pixels>) -> Self {
        self.gap = Some(gap.into());
        self
    }
    /// Around all messages.
    pub fn padding(mut self, padding: impl Into<Pixels>) -> Self {
        self.padding = padding.into();
        self
    }
    /// The color behind it, into which the lower end fades. By default the window's.
    pub fn fade(mut self, color: Hsla) -> Self {
        self.fade = Some(color);
        self
    }
    /// Also a button to the start.
    pub fn start_button(mut self) -> Self {
        self.to_start = true;
        self
    }
    pub fn no_end_button(mut self) -> Self {
        self.to_end = false;
        self
    }
    /// New rows rise into their place.
    pub fn rise(mut self) -> Self {
        self.rise = true;
        self
    }
    /// An answer is still being written, so screen readers wait for the end of it.
    pub fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }
}

impl RenderOnce for MessageScroller {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme().clone();
        let gap = self.gap.unwrap_or(t.pick(px(20.), px(32.)));
        let padding = self.padding;
        let id = ElementId::from(("message-scroller", self.state.entity_id()));
        let again = self.state.update(cx, |state, _| {
            if (state.gap, state.padding) != (gap, padding) {
                (state.gap, state.padding) = (gap, padding);
                state.list.remeasure();
            }
            if state.guess && state.height > px(0.) {
                // The list forgets guesses when it learns its width.
                state.guess = false;
                let _ = state.list.clone().with_uniform_item_height(GUESS);
            }
            state.settle()
        });
        if again {
            window.request_animation_frame();
        }
        let state = self.state.read(cx);
        let (above, below) = state.hidden();
        let (rows, list_state) = (state.rows.clone(), state.list.clone());
        let hiding = matches!(state.settle, Some((Settle::Open(_) | Settle::Peek, _)));
        let (room, height) = (state.room(), state.height);
        let left = if state.is_following() {
            px(0.)
        } else {
            (list_state.max_offset_for_scrollbar().y - state.at()).max(px(0.))
        };
        let focus = own_focus(child(&id, "view"), window, cx);
        let lit = focus.is_focused(window) && window.last_input_was_keyboard();

        // A last row that shrinks or grows changes the room, one frame later.
        let (draw, rise, quiet) = (self.draw, self.rise, still(cx));
        let whole = self.state.clone();
        let body = list(list_state.clone(), move |n, window, cx| {
            let count = rows.borrow().len();
            let last = n + 1 == count;
            let born = rows.borrow().get(n).and_then(|row| row.born);
            let now = cx.background_executor().now();
            let age = born.map_or(1., |born| (now - born).as_secs_f32() / RISE.as_secs_f32());
            let share = if rise && !quiet && age < 1. {
                window.request_animation_frame();
                let curve = Easing::cubic_bezier(0.23, 1., 0.32, 1.).unwrap();
                curve.sample(age.max(0.))
            } else {
                1.
            };
            let measure = {
                let (rows, whole) = (rows.clone(), whole.downgrade());
                canvas(
                    move |bounds, window, _| {
                        let mut rows = rows.borrow_mut();
                        let Some(row) = rows.get_mut(n) else { return };
                        if row.height != Some(bounds.size.height) {
                            row.height = Some(bounds.size.height);
                            let whole = whole.clone();
                            window.on_next_frame(move |_, cx| {
                                let _ = whole.update(cx, |state, cx| {
                                    if state.turn.is_some() {
                                        let last = state.len().saturating_sub(1);
                                        // Its height depends on the rows before it.
                                        if n < last {
                                            state.list.remeasure_items(last..last + 1);
                                        }
                                        cx.notify()
                                    }
                                });
                            });
                        }
                    },
                    |_, _, _, _| (),
                )
                .absolute()
                .inset_0()
            };
            let content = div()
                .relative()
                .top(px(28.) * (1. - share))
                .opacity(share)
                .child(measure)
                .child(draw(n, window, cx));
            div()
                .w_full()
                .px(padding)
                .pt(if n == 0 { padding } else { gap })
                .when(last, |el| el.pb(padding))
                .child(div().when(last, |el| el.min_h(room)).child(content))
                .into_any_element()
        });
        let bounds = {
            let state = self.state.clone();
            canvas(
                move |bounds, window, cx| {
                    if bounds.size.height != height {
                        state.update(cx, |state, _| {
                            state.height = bounds.size.height;
                            let last = state.len().saturating_sub(1);
                            if state.turn.is_some() {
                                state.list.remeasure_items(last..last + 1);
                            }
                        });
                        let state = state.downgrade();
                        window.on_next_frame(move |_, cx| {
                            let _ = state.update(cx, |_, cx| cx.notify());
                        });
                    }
                    let seen = state.read(cx).look();
                    if seen != state.read(cx).seen {
                        state.update(cx, |state, _| state.seen = seen);
                        let state = state.downgrade();
                        window.on_next_frame(move |_, cx| {
                            let _ = state.update(cx, |_, cx| cx.notify());
                        });
                    }
                },
                |_, _, _, _| (),
            )
            .absolute()
            .inset_0()
        };
        let keys = {
            let state = self.state.clone();
            let focus = focus.clone();
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                let key = &event.keystroke;
                let page = height * 0.875;
                let by = match key.key.as_str() {
                    "up" => px(-40.),
                    "down" => px(40.),
                    "pageup" => -page,
                    "pagedown" => page,
                    "space" if key.modifiers.shift => -page,
                    "space" => page,
                    "home" | "end" => px(0.),
                    _ => return,
                };
                cx.stop_propagation();
                // A button that had the keyboard may go away.
                focus.focus(window, cx);
                state.update(cx, |state, cx| match key.key.as_str() {
                    "home" => state.scroll_to_start(window, cx),
                    "end" => state.scroll_to_end(window, cx),
                    _ => {
                        state.glide = None;
                        state.settle = None;
                        let end = state.list.max_offset_for_scrollbar().y;
                        if state.at() + by >= end {
                            state.to_end()
                        } else {
                            state.list.scroll_by(by)
                        }
                        cx.notify()
                    }
                })
            }
        };
        let behind = self.fade.unwrap_or(t.color.background);
        // As far as there is something below, up to 40.
        let fade = (height * 0.12).min(px(40.)) * (left / px(96.)).clamp(0., 1.);
        let fade = (fade > px(0.5)).then(|| {
            div()
                .absolute()
                .bottom_0()
                .left_0()
                .right_0()
                .h(fade)
                .bg(linear_gradient(
                    0.,
                    linear_color_stop(behind, 0.),
                    linear_color_stop(behind.opacity(0.), 1.),
                ))
        });
        let amount = toward(
            id.clone(),
            "ring",
            f32::from(lit as u8),
            t.quick(),
            window,
            cx,
        );
        let (ring_color, ring_width) = ring(&t, false, amount);
        let thumb = t.pick(t.color.foreground.opacity(0.35), t.color.border);
        div()
            .id(id.clone())
            .relative()
            .size_full()
            .min_h_0()
            .overflow_hidden()
            .role(gpui::Role::Log)
            .aria_label(if self.busy {
                "Messages, an answer is coming"
            } else {
                "Messages"
            })
            .track_focus(&focus)
            .on_key_down(keys)
            .child(
                div()
                    .size_full()
                    .when(hiding, |el| el.opacity(0.))
                    .child(body.size_full()),
            )
            .child(bounds)
            .children(fade)
            .when(amount > 0., |el| {
                let inside = div().absolute().inset(ring_width);
                el.child(inside.child(plate(t.radius.md).ring(ring_color, ring_width)))
            })
            .child(
                div().absolute().inset_0().child(
                    Scrollbar::vertical(&list_state)
                        .id(child(&id, "bar"))
                        .mode(ScrollbarMode::Scrolling)
                        .styles(|s| {
                            s.thumb(|s| s.bg(thumb).width(px(6.)).radius(px(3.)))
                                .thumb_hover(|s| s.bg(t.color.foreground.opacity(0.5)))
                                .thumb_active(|s| s.bg(t.color.foreground.opacity(0.5)))
                        }),
                ),
            )
            .when(self.to_start, |el| {
                el.child(Jump {
                    state: self.state.clone(),
                    up: true,
                    shown: above,
                })
            })
            .when(self.to_end, |el| {
                el.child(Jump {
                    state: self.state.clone(),
                    up: false,
                    shown: below,
                })
            })
    }
}
fn child(id: &ElementId, name: &'static str) -> ElementId {
    super::calendar::child_id(id, name)
}

/// The round button to either end, while there is something to see there.
#[derive(IntoElement)]
struct Jump {
    state: Entity<MessageScrollerState>,
    up: bool,
    shown: bool,
}
impl RenderOnce for Jump {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme().clone();
        let name = if self.up {
            "Scroll to start"
        } else {
            "Scroll to end"
        };
        let id = ElementId::from((name, self.state.entity_id()));
        let focus = own_focus(id.clone(), window, cx).tab_stop(self.shown);
        let (feel_state, now) = feel(id.clone(), Some(&focus), window, cx);
        let curve = |a, b, c, d| Easing::cubic_bezier(a, b, c, d).unwrap();
        let timing = if self.shown {
            over(200, curve(0.23, 1., 0.32, 1.))
        } else {
            over(400, curve(0.7, 0., 0.84, 0.))
        };
        let goal = f32::from(self.shown as u8);
        let share = toward(id.clone(), "shown", goal, timing, window, cx);
        let size = t.pick(px(28.), px(32.));
        let c = &t.color;
        let solid = t.pick(c.background.blend(c.secondary), c.background);
        let hover = t.pick(c.control, c.muted);
        let back = if now.down && t.swift() {
            solid.blend(c.pressed)
        } else if now.over {
            solid.blend(hover)
        } else {
            solid
        };
        let back = toward(id.clone(), "bg", back, t.quick(), window, cx);
        let amount = f32::from(now.ring as u8);
        let amount = toward(id.clone(), "ring", amount, t.quick(), window, cx);
        let (ring_color, ring_width) = ring(&t, false, amount);
        let (state, up, shown) = (self.state, self.up, self.shown);
        let icon = if up { Icon::ArrowUp } else { Icon::ArrowDown };
        let away = px(16.) - size * (1. - share);
        div()
            .absolute()
            .left_0()
            .right_0()
            .when(up, |el| el.top(away))
            .when(!up, |el| el.bottom(away))
            .flex()
            .justify_center()
            .when(share > 0., |el| {
                el.child(
                    div()
                        .id(id)
                        .relative()
                        .flex()
                        .size(size)
                        .items_center()
                        .justify_center()
                        .opacity(share)
                        .role(gpui::Role::Button)
                        .aria_label(name)
                        .child(
                            plate(size / 2.)
                                .bg(back)
                                .border(mix(c.ring, c.border, amount))
                                .shadow(t.pick(Shadow::Sm, Shadow::None))
                                .ring(ring_color, ring_width)
                                .scale(0.95 + 0.05 * share),
                        )
                        .child(icon.draw(t.pick(px(14.), px(16.)), c.foreground).relative())
                        .when(shown, |el| {
                            el.occlude().track_focus(&focus).feel(&feel_state).on_click(
                                move |_, window, cx| {
                                    state.update(cx, |state, cx| {
                                        if up {
                                            state.scroll_to_start(window, cx)
                                        } else {
                                            state.scroll_to_end(window, cx)
                                        }
                                    })
                                },
                            )
                        }),
                )
            })
    }
}

//! shadcn's Command: a search field over a list of groups. The focus stays in the field
//! while the arrow keys move through the list. Also the same inside a dialog, and the list
//! that Combobox shares.
use super::dropdown_menu::{Run, spaced};
use super::popover::OnOpen;
use super::*;
use gpui::{
    AnyElement, App, ElementId, Entity, FontWeight, IntoElement, MouseButton, Pixels, RenderOnce,
    Role, ScrollHandle, SharedString, Transformation, Window, anchored, deferred, div, percentage,
    point, prelude::*, px,
};
use gpui_base::{FocusTrapElement, POPUP_PRIORITY, layer_priority};
use std::{collections::HashMap, rc::Rc, time::Duration};

type Draw = Box<dyn FnOnce(bool, &mut Window, &mut App) -> AnyElement>;

pub struct CommandItem {
    label: SharedString,
    keywords: Vec<SharedString>,
    icon: Option<Icon>,
    shortcut: Option<SharedString>,
    pub(super) disabled: bool,
    always: bool,
    draw: Option<Draw>,
    pub(super) checked: bool,
    run: Option<Run>,
}

/// An entry of a [`command`]. The search looks at its label.
pub fn command_item(label: impl Into<SharedString>) -> CommandItem {
    CommandItem {
        label: label.into(),
        keywords: vec![],
        icon: None,
        shortcut: None,
        disabled: false,
        always: false,
        draw: None,
        checked: false,
        run: None,
    }
}
impl CommandItem {
    /// Other words that find it.
    pub fn keywords<S: Into<SharedString>>(mut self, words: impl IntoIterator<Item = S>) -> Self {
        self.keywords.extend(words.into_iter().map(Into::into));
        self
    }
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }
    pub fn shortcut(mut self, keys: impl Into<SharedString>) -> Self {
        self.shortcut = Some(keys.into());
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    /// Stays in the list whatever the search is.
    pub fn always(mut self) -> Self {
        self.always = true;
        self
    }
    /// Draws the row instead of icon and label. It is told whether the row is highlighted.
    pub fn content<E: IntoElement>(
        mut self,
        draw: impl FnOnce(bool, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.draw = Some(Box::new(move |on, window, cx| {
            draw(on, window, cx).into_any_element()
        }));
        self
    }
    pub fn on_select(mut self, run: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.run = Some(Rc::new(run));
        self
    }
}

#[derive(Default)]
pub(super) struct Group {
    pub heading: Option<SharedString>,
    pub items: Vec<CommandItem>,
    /// A line above it.
    pub line: bool,
}

/// How a list is narrowed down by what was typed.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Filter {
    /// The best matches first. The letters may be apart.
    Best,
    /// Keeps the order, and wants the text in one piece.
    Contains,
    Off,
}

/// How well `query` fits `text`, from 0 for not at all to 1. Letters count most when they
/// follow each other, less at the start of a word and least in the middle of one.
pub(super) fn score(text: &str, query: &str) -> f32 {
    fn go(
        text: &[char],
        query: &[char],
        at: usize,
        next: usize,
        known: &mut HashMap<(usize, usize), f32>,
    ) -> f32 {
        if next == query.len() {
            return if at == text.len() { 1. } else { 0.99 };
        }
        if let Some(score) = known.get(&(at, next)) {
            return *score;
        }
        let mut best: f32 = 0.;
        for ix in at..text.len() {
            if text[ix] != query[next] {
                continue;
            }
            let far = 0.999f32.powi((ix - at) as i32);
            let weight = match ix.checked_sub(1).map(|before| text[before]) {
                _ if ix == at => 1.,
                Some(c) if c.is_whitespace() || c == '-' => 0.9 * far,
                Some(c) if !c.is_alphanumeric() => 0.8 * far,
                _ => 0.17 * far,
            };
            if weight > best {
                best = best.max(weight * go(text, query, ix + 1, next + 1, known));
            }
        }
        known.insert((at, next), best);
        best
    }
    let chars = |s: &str| s.to_lowercase().chars().collect::<Vec<_>>();
    let query: Vec<_> = (chars(query).into_iter())
        .filter(|c| !c.is_whitespace())
        .collect();
    go(&chars(text), &query, 0, 0, &mut HashMap::new())
}

enum Row {
    Heading(SharedString),
    /// The item and its number in the whole list.
    Item(usize, CommandItem),
    Line,
    Space,
}

/// Where the highlight can go, in the order on the screen.
#[derive(Clone)]
pub(super) struct Stop {
    pub ix: usize,
    pub run: Option<Run>,
    disabled: bool,
    /// The row, and the first one that should show with it, such as its heading.
    row: usize,
    from: usize,
}

pub(super) struct Found {
    rows: Vec<Row>,
    pub stops: Rc<Vec<Stop>>,
}

/// The rows that are left after the search.
pub(super) fn find(groups: Vec<Group>, query: &str, filter: Filter) -> Found {
    let query = query.trim();
    let searching = !query.is_empty() && filter != Filter::Off;
    let low = query.to_lowercase();
    let mut count = 0;
    let mut left = vec![];
    for group in groups {
        let mut items = vec![];
        for item in group.items {
            let ix = count;
            count += 1;
            let words = || {
                let mut all = item.label.to_string();
                for word in &item.keywords {
                    all.push(' ');
                    all.push_str(word);
                }
                all
            };
            let fit = match filter {
                _ if !searching || item.always => 1.,
                Filter::Contains => f32::from(words().to_lowercase().contains(&low) as u8),
                _ => score(&words(), query),
            };
            if fit > 0. {
                items.push((fit, ix, item));
            }
        }
        if searching && filter == Filter::Best {
            items.sort_by(|a, b| b.0.total_cmp(&a.0));
        }
        if !items.is_empty() {
            left.push((group.heading, group.line && !searching, items));
        }
    }
    if searching && filter == Filter::Best {
        left.sort_by(|a, b| b.2[0].0.total_cmp(&a.2[0].0));
    }
    let (mut rows, mut stops) = (vec![], vec![]);
    for (heading, line, items) in left {
        if !rows.is_empty() {
            rows.push(Row::Space);
            if line {
                rows.push(Row::Line);
                rows.push(Row::Space);
            }
        }
        let mut from = rows.len();
        rows.extend(heading.map(Row::Heading));
        for (_, ix, item) in items {
            let row = rows.len();
            stops.push(Stop {
                ix,
                run: item.run.clone(),
                disabled: item.disabled,
                row,
                from,
            });
            rows.push(Row::Item(ix, item));
            from = row + 1;
        }
    }
    Found {
        rows,
        stops: Rc::new(stops),
    }
}

/// The highlight and the place of a list.
pub(super) struct Picks {
    pub input: Entity<InputState>,
    pub active: Option<usize>,
    query: String,
    scroll: ScrollHandle,
    /// Set while the highlighted row still has to be scrolled to.
    lost: bool,
}
#[derive(Clone, Copy)]
pub(super) enum Go {
    Next,
    Before,
    First,
    Last,
    /// This many further.
    Far(isize),
}

impl Picks {
    pub fn new(window: &mut Window, cx: &mut gpui::Context<Self>) -> Self {
        Self {
            input: cx.new(|cx| InputState::new(window, cx)),
            active: None,
            query: String::new(),
            scroll: ScrollHandle::new(),
            lost: false,
        }
    }
    /// Starts over when the search changed, and keeps the highlight on a row that exists.
    pub fn follow(&mut self, query: &str, stops: &[Stop], first: bool) {
        if self.query != query {
            self.query = query.into();
            self.active = None;
            self.scroll.set_offset(point(px(0.), px(0.)));
        }
        let there = |ix| stops.iter().any(|s| s.ix == ix && !s.disabled);
        if !self.active.is_some_and(there) {
            self.active = stops.iter().find(|s| first && !s.disabled).map(|s| s.ix);
        }
    }
    /// Highlights an item that may not be drawn yet, and scrolls to it once it is.
    pub fn start(&mut self, ix: Option<usize>) {
        self.query.clear();
        self.active = ix;
        self.lost = ix.is_some();
        self.scroll.set_offset(point(px(0.), px(0.)));
    }
    pub fn go(&mut self, to: Go, stops: &[Stop], around: bool) {
        let can: Vec<_> = stops.iter().filter(|s| !s.disabled).collect();
        let Some(last) = can.len().checked_sub(1) else {
            return;
        };
        let now = can.iter().position(|s| Some(s.ix) == self.active);
        let at = match (to, now) {
            (Go::First, _) | (Go::Next | Go::Far(1..), None) => 0,
            (Go::Last, _) | (Go::Before | Go::Far(_), None) => last,
            (Go::Next, Some(at)) if at == last => last * !around as usize,
            (Go::Next, Some(at)) => at + 1,
            (Go::Before, Some(0)) => last * around as usize,
            (Go::Before, Some(at)) => at - 1,
            (Go::Far(by), Some(at)) => at.saturating_add_signed(by).min(last),
        };
        self.active = Some(can[at].ix);
        self.reveal(can[at]);
    }
    /// Scrolls as little as it takes to show a row, with its heading if it is the first.
    fn reveal(&self, stop: &Stop) {
        let view = self.scroll.bounds();
        let bounds = |row: usize| self.scroll.bounds_for_item(row);
        let (Some(top), Some(bottom)) = (bounds(stop.from), bounds(stop.row)) else {
            return;
        };
        let pad = px(4.);
        let offset = self.scroll.offset();
        let over = view.top() + pad - top.top() - offset.y;
        let under = bottom.bottom() + offset.y + pad - view.bottom();
        let by = if over > px(0.) {
            over
        } else {
            -under.max(px(0.))
        };
        let y = (offset.y + by).clamp(-self.scroll.max_offset().y, px(0.));
        self.scroll.set_offset(point(offset.x, y));
    }
}

pub(super) fn stop(stops: &[Stop], ix: Option<usize>) -> Option<&Stop> {
    stops.iter().find(|s| Some(s.ix) == ix && !s.disabled)
}

/// What differs between the lists of Command and Combobox.
#[derive(Clone)]
pub(super) struct ListStyle {
    /// Higher rows, for a dialog.
    pub large: bool,
    /// Keeps room for a check at the end of each row.
    pub checks: bool,
    pub most: Pixels,
}

/// What a press on a row does, after the item's own action.
pub(super) fn pick_list(
    picks: &Entity<Picks>,
    found: Found,
    style: ListStyle,
    after: Run,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let t = cx.theme().clone();
    let (swift, c) = (t.swift(), t.color.clone());
    let active = picks.read(cx).active;
    let scroll = picks.read(cx).scroll.clone();
    if picks.read(cx).lost {
        let (picks, stops) = (picks.clone(), found.stops.clone());
        // Rows have a place only after they were drawn.
        window.on_next_frame(move |_, cx| {
            picks.update(cx, |picks, cx| {
                if let Some(stop) = stop(&stops, picks.active) {
                    picks.reveal(stop);
                }
                picks.lost = false;
                cx.notify()
            })
        });
        window.request_animation_frame();
    }
    let side = t.pick(px(9.), px(8.));
    let mut rows = vec![];
    for row in found.rows {
        rows.push(match row {
            Row::Space => div().flex_none().h(px(4.)).into_any_element(),
            Row::Line => div()
                .flex_none()
                .h(px(1.))
                .mx(t.pick(side, px(-4.)))
                .bg(c.border)
                .into_any_element(),
            Row::Heading(text) => div()
                .flex_none()
                .px(side)
                .pt(t.pick(px(4.), px(6.)))
                .pb(t.pick(px(3.), px(6.)))
                .text_size(t.text.xs.size)
                .line_height(t.text.xs.line)
                .font_weight(match (swift, style.checks) {
                    (true, _) => FontWeight::SEMIBOLD,
                    (_, true) => FontWeight::NORMAL,
                    _ => MEDIUM,
                })
                .text_color(c.muted_foreground)
                .child(text)
                .into_any_element(),
            Row::Item(ix, item) => {
                let on = active == Some(ix);
                let (back, text) = if on {
                    (c.menu, c.menu_foreground)
                } else {
                    (clear(), c.popover_foreground)
                };
                let quiet = if swift && on {
                    text
                } else {
                    c.muted_foreground
                };
                let glyph = match (swift, style.large) {
                    (true, large) => px(if large { 16. } else { 14. }),
                    (_, large) => px(if large { 20. } else { 16. }),
                };
                let high = match (swift, style.large, style.checks) {
                    (true, true, _) => 32.,
                    (true, _, true) => 24.,
                    (true, ..) => 28.,
                    (_, true, _) => 44.,
                    _ => 32.,
                };
                let keys = item.shortcut.map(|keys| {
                    let el = if swift {
                        div().flex_none().child(keys)
                    } else {
                        spaced(&keys, px(1.2))
                            .text_size(t.text.xs.size)
                            .line_height(t.text.xs.line)
                    };
                    el.ml_auto().pl(px(8.)).text_color(quiet)
                });
                let check = item.checked.then(|| {
                    div()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .right(side)
                        .flex()
                        .items_center()
                        .child(Icon::Check.draw(t.pick(px(13.), px(16.)), text))
                });
                let pad = t.pick(px(3.), px(6.));
                let (moving, run, after) = (picks.clone(), item.run.clone(), after.clone());
                let inner = match item.draw {
                    Some(draw) => draw(on, window, cx),
                    None => div()
                        .min_w_0()
                        .truncate()
                        .child(item.label.clone())
                        .into_any_element(),
                };
                div()
                    .id(("item", ix))
                    .relative()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(t.pick(px(7.), px(8.)))
                    .min_h(px(high))
                    .py(pad)
                    .pl(side)
                    .pr(if style.checks {
                        t.pick(px(28.), px(32.))
                    } else {
                        side
                    })
                    .text_color(text)
                    .role(Role::ListBoxOption)
                    .aria_label(item.label)
                    .aria_selected(if style.checks { item.checked } else { on })
                    .when(item.disabled, |el| el.opacity(0.5))
                    .child(plate(t.pick(px(5.), t.radius.sm)).bg(back))
                    .children(item.icon.map(|icon| {
                        // Filled rows on macOS have one color for everything.
                        let color = if style.checks { text } else { quiet };
                        div().relative().child(icon.draw(glyph, color))
                    }))
                    .child(div().relative().flex_1().min_w_0().child(inner))
                    .children(keys)
                    .children(check)
                    .when(!item.disabled, |el| {
                        el.on_mouse_move(move |_, _, cx| {
                            moving.update(cx, |picks, cx| {
                                if picks.active != Some(ix) {
                                    picks.active = Some(ix);
                                    cx.notify()
                                }
                            })
                        })
                        .on_click(move |_, window, cx| {
                            if let Some(run) = &run {
                                run(window, cx)
                            }
                            after(window, cx)
                        })
                    })
                    .into_any_element()
            }
        });
    }
    div()
        .id("list")
        .track_scroll(&scroll)
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .min_h_0()
        .max_h(style.most)
        .p(px(4.))
        .role(Role::ListBox)
        // The field keeps the focus.
        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
        .children(rows)
        .into_any_element()
}

/// The text that stands in for an empty list.
pub(super) fn notice(
    text: SharedString,
    space: Pixels,
    busy: bool,
    t: &Theme,
    color: gpui::Hsla,
) -> AnyElement {
    let spinner = busy.then(|| {
        let icon = gpui::svg()
            .path(Icon::LoaderCircle.path())
            .size(t.pick(px(14.), px(16.)))
            .text_color(t.color.muted_foreground);
        let turn = gpui::Animation::new(Duration::from_secs(1)).repeat();
        gpui::AnimationExt::with_animation(icon, "turn", turn, |icon, at| {
            icon.with_transformation(Transformation::rotate(percentage(at)))
        })
    });
    div()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .py(space)
        .px(px(8.))
        .text_color(color)
        .children(spinner)
        .child(text)
        .into_any_element()
}

#[derive(IntoElement)]
pub struct Command {
    id: ElementId,
    state: Option<Entity<InputState>>,
    placeholder: SharedString,
    groups: Vec<Group>,
    line: bool,
    empty: SharedString,
    loading: Option<SharedString>,
    filter: bool,
    around: bool,
    framed: bool,
    large: bool,
    /// Keeps the cross of a dialog clear of the text.
    close: Option<AnyElement>,
    width: Option<Pixels>,
    most: Pixels,
    change: Option<OnText>,
    after: Option<Run>,
}

/// A search field and the list below it, as wide as its parent.
pub fn command(id: impl Into<ElementId>) -> Command {
    Command {
        id: id.into(),
        state: None,
        placeholder: "Search".into(),
        groups: vec![],
        line: false,
        empty: "No results found.".into(),
        loading: None,
        filter: true,
        around: false,
        framed: false,
        large: false,
        close: None,
        width: None,
        most: px(300.),
        change: None,
        after: None,
    }
}

impl Command {
    /// The text field's state, if other code has to read, set or focus it.
    pub fn state(mut self, state: &Entity<InputState>) -> Self {
        self.state = Some(state.clone());
        self
    }
    pub fn placeholder(mut self, text: impl Into<SharedString>) -> Self {
        self.placeholder = text.into();
        self
    }
    pub fn group(
        mut self,
        heading: impl Into<SharedString>,
        items: impl IntoIterator<Item = CommandItem>,
    ) -> Self {
        self.groups.push(Group {
            heading: Some(heading.into()),
            items: items.into_iter().collect(),
            line: std::mem::take(&mut self.line),
        });
        self
    }
    /// Items without a heading.
    pub fn items(mut self, items: impl IntoIterator<Item = CommandItem>) -> Self {
        self.groups.push(Group {
            heading: None,
            items: items.into_iter().collect(),
            line: std::mem::take(&mut self.line),
        });
        self
    }
    /// A line before the next group. It is gone during a search.
    pub fn separator(mut self) -> Self {
        self.line = true;
        self
    }
    /// What to say when nothing matches.
    pub fn empty(mut self, text: impl Into<SharedString>) -> Self {
        self.empty = text.into();
        self
    }
    /// Shown over the list while more is on its way.
    pub fn loading(mut self, text: Option<impl Into<SharedString>>) -> Self {
        self.loading = text.map(Into::into);
        self
    }
    /// False for an owner that searches itself and changes the items in `on_search`.
    pub fn filter(mut self, filter: bool) -> Self {
        self.filter = filter;
        self
    }
    /// Goes from the last item to the first, and back.
    pub fn looping(mut self, looping: bool) -> Self {
        self.around = looping;
        self
    }
    /// With a border and a shadow, for one that is not in a popup.
    pub fn framed(mut self) -> Self {
        self.framed = true;
        self
    }
    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }
    /// How high the list gets before it scrolls.
    pub fn max_height(mut self, height: Pixels) -> Self {
        self.most = height;
        self
    }
    pub fn on_search(mut self, run: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.change = Some(Rc::new(run));
        self
    }
    /// After any item was chosen, such as to close what it is in.
    pub fn on_choose(mut self, run: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.after = Some(Rc::new(run));
        self
    }
}

impl RenderOnce for Command {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme().clone();
        let (swift, c, large) = (t.swift(), &t.color, self.large);
        let key = ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "picks".into());
        let picks = window.use_keyed_state(key, cx, Picks::new);
        let state = self.state.unwrap_or_else(|| picks.read(cx).input.clone());
        let query = state.read(cx).value().to_string();
        let filter = if self.filter {
            Filter::Best
        } else {
            Filter::Off
        };
        let found = find(self.groups, &query, filter);
        picks.update(cx, |picks, _| picks.follow(&query, &found.stops, true));

        let after = self.after.unwrap_or_else(|| Rc::new(|_, _| ()));
        let (keys, stops, done) = (picks.clone(), found.stops.clone(), after.clone());
        let around = self.around;
        let redraw = picks.clone();
        let change = self.change;
        let glyph = match (swift, large) {
            (true, large) => px(if large { 18. } else { 14. }),
            (_, large) => px(if large { 20. } else { 16. }),
        };
        let high = match (swift, large) {
            (_, true) => 48.,
            (true, _) => 34.,
            _ => 36.,
        };
        let field = input("search")
            .bare()
            .state(&state)
            .height(px(high - 1.))
            .padding(px(0.), px(0.))
            .placeholder(self.placeholder)
            .role(Role::SearchInput)
            .on_change(move |text, window, cx| {
                redraw.update(cx, |_, cx| cx.notify());
                if let Some(run) = &change {
                    run(text, window, cx)
                }
            })
            .on_key(move |key, window, cx| {
                let go = match key {
                    InputKey::Down => Go::Next,
                    InputKey::Up => Go::Before,
                    InputKey::PageDown => Go::Far(8),
                    InputKey::PageUp => Go::Far(-8),
                    InputKey::Top => Go::First,
                    InputKey::Bottom => Go::Last,
                    InputKey::Enter { .. } => {
                        if let Some(stop) = stop(&stops, keys.read(cx).active) {
                            if let Some(run) = &stop.run {
                                run(window, cx)
                            }
                            done(window, cx)
                        }
                        return true;
                    }
                    _ => return false,
                };
                keys.update(cx, |picks, cx| {
                    picks.go(go, &stops, around);
                    cx.notify()
                });
                true
            });
        // Spotlight's field has larger text too.
        let field = if swift && large {
            field.text_size(px(17.))
        } else {
            field
        };
        let side = px(12.);
        let clicked = state.clone();
        let head = div()
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .h(px(high))
            .px(side)
            .when(self.close.is_some(), |el| el.pr(px(40.)))
            .gap(px(8.))
            .border_b_1()
            .border_color(c.border)
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                clicked.update(cx, |s, cx| s.focus(window, cx))
            })
            .child(Icon::Search.draw(glyph, c.popover_foreground.opacity(0.5)))
            .child(div().flex_1().min_w_0().child(field))
            .children(self.close);
        let none = found.stops.is_empty() && self.loading.is_none();
        let style = ListStyle {
            large,
            checks: false,
            most: self.most,
        };
        let text = c.popover_foreground;
        let waiting =
            (self.loading).map(|text_| notice(text_, px(16.), true, &t, c.muted_foreground));
        let list =
            (!found.stops.is_empty()).then(|| pick_list(&picks, found, style, after, window, cx));
        div()
            .id(self.id)
            .relative()
            .flex()
            .flex_col()
            .min_h_0()
            .map(|el| match self.width {
                Some(width) => el.w(width),
                None => el.w_full(),
            })
            .text_size(t.text.sm.size)
            .line_height(t.text.sm.line)
            .text_color(text)
            .when(self.framed, |el| {
                let back = plate(t.radius.lg).bg(c.popover).border(c.border);
                el.child(back.shadow(Shadow::Md))
            })
            .child(head)
            .children(waiting)
            .children(none.then(|| notice(self.empty, px(24.), false, &t, text)))
            .children(list)
    }
}

/// A [`command`] in the middle of the window, over a shade.
#[derive(IntoElement)]
pub struct CommandDialog {
    id: ElementId,
    trigger: Option<Box<dyn FnOnce(Trigger) -> AnyElement>>,
    open: Option<bool>,
    change: Option<OnOpen>,
    title: SharedString,
    close_button: bool,
    width: Pixels,
    content: Option<Box<dyn FnOnce(Command, Opening, &mut Window, &mut App) -> Command>>,
}

pub fn command_dialog(id: impl Into<ElementId>) -> CommandDialog {
    CommandDialog {
        id: id.into(),
        trigger: None,
        open: None,
        change: None,
        title: "Command Palette".into(),
        close_button: true,
        width: px(512.),
        content: None,
    }
}

impl CommandDialog {
    /// A [`Button`], or a closure that gets a [`Trigger`] and draws anything.
    pub fn trigger(mut self, trigger: impl Opener + 'static) -> Self {
        self.trigger = Some(Box::new(|t| trigger.opener(t)));
        self
    }
    /// For an owner that decides itself, such as for a shortcut.
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }
    pub fn on_open_change(mut self, run: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.change = Some(Rc::new(run));
        self
    }
    /// What screen readers call it.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }
    /// The cross in the corner.
    pub fn close_button(mut self, shown: bool) -> Self {
        self.close_button = shown;
        self
    }
    pub fn width(mut self, width: Pixels) -> Self {
        self.width = width;
        self
    }
    /// Fills the command. It starts empty each time, and choosing an item closes it.
    pub fn content(
        mut self,
        build: impl FnOnce(Command, Opening, &mut Window, &mut App) -> Command + 'static,
    ) -> Self {
        self.content = Some(Box::new(build));
        self
    }
}

impl RenderOnce for CommandDialog {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let key = |name: &'static str| {
            ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), name.into())
        };
        let door = opening(&self.id, self.open, self.change, window, cx);
        let open = door.open;
        let hold = window.use_keyed_state(key("focus"), cx, |_, cx| PopupFocus::new(cx));
        PopupFocus::follow(&hold, open, true, true, window, cx);
        let t = cx.theme().clone();
        let shown = presence(key("shown"), open, t.dialog(), window, cx);
        let pressed = door.clone();
        let trigger = self.trigger.map(|draw| {
            draw(Trigger::new(open, move |_, window, cx| {
                pressed.set(!open, window, cx)
            }))
        });
        let root = div().id(self.id).relative().flex_none().children(trigger);
        let Some(build) = self.content.filter(|_| shown.should_render()) else {
            return root;
        };
        let p = shown.progress;
        let c = &t.color;
        let (swift, view) = (t.swift(), window.viewport_size());
        let inner = command("command");
        let mut inner = build(inner, door.clone(), window, cx);
        inner.large = true;
        let (own_done, closing) = (inner.after.take(), door.clone());
        inner.after = Some(Rc::new(move |window, cx| {
            closing.close(window, cx);
            if let Some(run) = &own_done {
                run(window, cx)
            }
        }));
        if self.close_button {
            let closing = door.clone();
            let cross = button("close")
                .variant(ButtonVariant::Ghost)
                .size(ButtonSize::IconXs)
                .fit(t.text.sm, px(0.), t.pick(px(13.), px(16.)))
                .quiet()
                .icon(Icon::X)
                .name("Close")
                .on_click(move |_, window, cx| closing.close(window, cx));
            inner.close = Some(
                div()
                    .absolute()
                    .right(px(10.))
                    .top(px(11.))
                    .child(cross)
                    .into_any_element(),
            );
        }
        let (outside, escape) = (door.clone(), door);
        let shade = div()
            .id("shade")
            .absolute()
            .inset_0()
            .bg(c.overlay.opacity(p))
            .when(open, |el| {
                el.occlude().on_any_mouse_down(move |_, window, cx| {
                    window.prevent_default();
                    cx.stop_propagation();
                    outside.close(window, cx)
                })
            });
        let back = plate(t.pick(px(12.), t.radius.lg))
            .bg(c.popover)
            .border(c.border)
            .shadow(Shadow::Lg)
            // From 95% in shadcn. The rows can't shrink along, and would stick out.
            .scale(0.98 + 0.02 * p);
        let panel = div()
            .id("panel")
            .relative()
            .flex()
            .flex_col()
            .w(self.width.min(view.width - px(32.)))
            .max_h(view.height - px(32.))
            .role(Role::Dialog)
            .aria_label(self.title)
            .when(open, |el| el.occlude())
            .on_key_down(move |event, window, cx| {
                if open && event.keystroke.key == "escape" {
                    cx.stop_propagation();
                    escape.close(window, cx)
                }
            })
            .child(
                // Solid sooner than its text, so what lies behind doesn't mix with it.
                div()
                    .absolute()
                    .inset_0()
                    .opacity((p * 1.6).min(1.))
                    .child(back),
            )
            .child(div().flex().flex_col().min_h_0().opacity(p).child(inner))
            .focus_trap("trap", &hold.read(cx).focus);
        let all = div()
            .relative()
            .w(view.width)
            .h(view.height)
            .font_family(t.font.clone())
            .flex()
            .flex_col()
            .items_center()
            // Spotlight stays where it is while its list changes.
            .map(|el| {
                if swift {
                    el.pt((view.height * 0.18).max(px(16.)))
                } else {
                    el.justify_center()
                }
            })
            .child(shade)
            .child(panel);
        let layer = anchored()
            .position(point(px(0.), px(0.)))
            .position_mode(gpui::AnchoredPositionMode::Window)
            .child(all);
        root.child(deferred(layer).with_priority(layer_priority(POPUP_PRIORITY)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn better_matches_score_higher() {
        assert_eq!(score("Settings", "xyz"), 0.);
        assert_eq!(score("Mail", "mail"), 1.);
        assert!(score("Search Emoji", "se") > score("Search Emoji", "em"));
        assert!(score("Search Emoji", "em") > score("Search Emoji", "ar"));
        assert!(score("Calendar", "cal") > score("Critical", "cal"));
    }

    #[test]
    fn filters_sorts_and_moves() {
        let groups = || {
            let group = |heading: &'static str, items: &[&'static str], line| Group {
                heading: Some(heading.into()),
                items: items.iter().map(|i| command_item(*i)).collect(),
                line,
            };
            vec![
                group("One", &["Calendar", "Critical"], false),
                group("Two", &["Call", "Other"], true),
            ]
        };
        let ids = |f: &Found| f.stops.iter().map(|s| s.ix).collect::<Vec<_>>();
        let all = find(groups(), "", Filter::Best);
        assert_eq!(ids(&all), [0, 1, 2, 3]);
        assert!(all.rows.iter().any(|r| matches!(r, Row::Line)));
        let best = find(groups(), "call", Filter::Best);
        assert_eq!(ids(&best), [2]);
        assert!(!best.rows.iter().any(|r| matches!(r, Row::Line)));
        assert_eq!(ids(&find(groups(), "CAL", Filter::Contains)), [0, 1, 2]);
        assert!(find(groups(), "zz", Filter::Contains).stops.is_empty());
        assert_eq!(ids(&find(groups(), "zz", Filter::Off)), [0, 1, 2, 3]);
    }
}

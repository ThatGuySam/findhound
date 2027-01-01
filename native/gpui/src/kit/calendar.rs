//! shadcn's Calendar, and macOS's graphical date picker.
use super::*;
use gpui::{
    Anchor, AnyElement, App, Corners, ElementId, Entity, FocusHandle, IntoElement, KeyDownEvent,
    ParentElement, Pixels, RenderOnce, ScrollHandle, SharedString, Styled, Window, div, prelude::*,
    px,
};
use gpui_base::Popup;
pub use jiff::civil::{Date, Weekday, date};
use jiff::{ToSpan, ZonedDateTime};
use std::rc::Rc;

pub fn today() -> Date {
    ZonedDateTime::now().date()
}

/// What is chosen. Its kind also decides what a click does.
#[derive(Clone, Debug, PartialEq)]
pub enum Picked {
    One(Option<Date>),
    Many(Vec<Date>),
    /// From and to, both included. While only the first end is chosen there is no second.
    Range(Option<(Date, Option<Date>)>),
}
impl Picked {
    pub fn first(&self) -> Option<Date> {
        match self {
            Picked::One(day) => *day,
            Picked::Many(days) => days.iter().min().copied(),
            Picked::Range(range) => range.map(|r| r.0),
        }
    }
    fn has(&self, day: Date) -> bool {
        match self {
            Picked::One(one) => *one == Some(day),
            Picked::Many(days) => days.contains(&day),
            Picked::Range(None) => false,
            Picked::Range(Some((from, to))) => (*from..=to.unwrap_or(*from)).contains(&day),
        }
    }

    /// What a click on `day` leads to, with the rules of react-day-picker: a second click
    /// takes a day back unless one is `required`, and a click outside a range widens it.
    /// `least` and `most` limit how many days, or nights of a range, there can be.
    pub fn click(&self, day: Date, required: bool, least: usize, most: Option<usize>) -> Picked {
        match self {
            Picked::One(old) => Picked::One((required || *old != Some(day)).then_some(day)),
            Picked::Many(days) => {
                let mut days = days.clone();
                if let Some(at) = days.iter().position(|d| *d == day) {
                    if days.len() > least.max(required as usize) {
                        days.remove(at);
                    }
                } else if most == Some(days.len()) {
                    days = vec![day];
                } else {
                    days.push(day);
                }
                Picked::Many(days)
            }
            Picked::Range(range) => {
                let fresh = Some((day, (least == 0).then_some(day)));
                let next = match *range {
                    None => fresh,
                    Some((from, None)) if day == from => {
                        if least == 0 {
                            Some((from, Some(day)))
                        } else {
                            required.then_some((from, None))
                        }
                    }
                    Some((from, None)) => Some((from.min(day), Some(from.max(day)))),
                    Some((from, Some(to))) if from == day && to == day => {
                        required.then_some((from, Some(to)))
                    }
                    Some((from, Some(to))) if from == day || to == day => fresh,
                    Some((from, Some(to))) => {
                        Some((from.min(day), Some(if day > from { day } else { to })))
                    }
                };
                Picked::Range(next.map(|(from, to)| {
                    let nights = to.map_or(0, |to| nights(from, to));
                    let long = most.is_some_and(|most| nights > most);
                    if to.is_some() && (long || least > 1 && nights < least) {
                        (day, None)
                    } else {
                        (from, to)
                    }
                }))
            }
        }
    }
}
fn nights(from: Date, to: Date) -> usize {
    from.until(to)
        .map_or(0, |span| span.get_days().max(0) as usize)
}

/// Month and weekday names, for other languages.
#[derive(Clone, Copy, Debug)]
pub struct DateWords {
    pub months: [&'static str; 12],
    pub short_months: [&'static str; 12],
    /// From Sunday.
    pub weekdays: [&'static str; 7],
    /// What stands above the columns.
    pub short_weekdays: [&'static str; 7],
    pub digits: [char; 10],
}
pub const ENGLISH: DateWords = DateWords {
    months: [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ],
    short_months: [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ],
    weekdays: [
        "Sunday",
        "Monday",
        "Tuesday",
        "Wednesday",
        "Thursday",
        "Friday",
        "Saturday",
    ],
    short_weekdays: ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"],
    digits: ['0', '1', '2', '3', '4', '5', '6', '7', '8', '9'],
};
impl DateWords {
    pub fn number(&self, n: impl ToString) -> String {
        let digit = |c: char| c.to_digit(10).map_or(c, |d| self.digits[d as usize]);
        n.to_string().chars().map(digit).collect()
    }
    fn month(&self, month: Date) -> &'static str {
        self.months[month.month() as usize - 1]
    }
    /// For screen readers.
    fn whole(&self, day: Date) -> String {
        let weekday = self.weekdays[day.weekday().to_sunday_zero_offset() as usize];
        let (month, number) = (self.month(day), self.number(day.day()));
        format!("{weekday}, {month} {number}, {}", self.number(day.year()))
    }
}

/// What stands above a month. The dropdowns jump to another month or year.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Caption {
    #[default]
    Label,
    Dropdowns,
    MonthDropdown,
    YearDropdown,
}

type Test = Rc<dyn Fn(Date) -> bool>;
type Note = Rc<dyn Fn(Date) -> Option<SharedString>>;
type Change = Rc<dyn Fn(&Picked, &mut Window, &mut App)>;
type Turn = Rc<dyn Fn(Date, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Calendar {
    id: ElementId,
    picked: Picked,
    required: bool,
    limits: (usize, Option<usize>),
    months: usize,
    month: Option<Date>,
    opens_at: Option<Date>,
    caption: Caption,
    long_months: bool,
    week_numbers: bool,
    outside: bool,
    six_weeks: bool,
    first_day: Weekday,
    min: Option<Date>,
    max: Option<Date>,
    disabled: Option<Test>,
    struck: Option<Test>,
    note: Option<Note>,
    cell: Option<Pixels>,
    padding: Option<Pixels>,
    bordered: bool,
    nav: ButtonVariant,
    words: DateWords,
    today: Option<Date>,
    focus: Option<FocusHandle>,
    change: Option<Change>,
    turn: Option<Turn>,
}

pub fn calendar(id: impl Into<ElementId>) -> Calendar {
    Calendar {
        id: id.into(),
        picked: Picked::One(None),
        required: false,
        limits: (0, None),
        months: 1,
        month: None,
        opens_at: None,
        caption: Caption::Label,
        long_months: false,
        week_numbers: false,
        outside: true,
        six_weeks: false,
        first_day: Weekday::Sunday,
        min: None,
        max: None,
        disabled: None,
        struck: None,
        note: None,
        cell: None,
        padding: None,
        bordered: false,
        nav: ButtonVariant::Ghost,
        words: ENGLISH,
        today: None,
        focus: None,
        change: None,
        turn: None,
    }
}

impl Calendar {
    pub fn picked(mut self, picked: Picked) -> Self {
        self.picked = picked;
        self
    }
    pub fn on_change(mut self, run: impl Fn(&Picked, &mut Window, &mut App) + 'static) -> Self {
        self.change = Some(Rc::new(run));
        self
    }
    /// A second click no longer takes the choice back.
    pub fn required(mut self) -> Self {
        self.required = true;
        self
    }
    /// The fewest and most days of several, or nights of a range.
    pub fn limits(mut self, least: usize, most: Option<usize>) -> Self {
        self.limits = (least, most);
        self
    }
    /// How many months stand side by side.
    pub fn months(mut self, months: usize) -> Self {
        self.months = months.max(1);
        self
    }
    /// Show the month of this day. Without it the calendar keeps its own, and starts at
    /// `opens_at`, the chosen day or today.
    pub fn month(mut self, day: Date) -> Self {
        self.month = Some(day.first_of_month());
        self
    }
    pub fn opens_at(mut self, day: Date) -> Self {
        self.opens_at = Some(day);
        self
    }
    /// Runs with the first day of the month that came into view.
    pub fn on_month(mut self, run: impl Fn(Date, &mut Window, &mut App) + 'static) -> Self {
        self.turn = Some(Rc::new(run));
        self
    }
    pub fn caption(mut self, caption: Caption) -> Self {
        self.caption = caption;
        self
    }
    /// Full month names in the dropdown.
    pub fn long_months(mut self) -> Self {
        self.long_months = true;
        self
    }
    /// The number of each week. Weeks from Monday are counted as in ISO 8601.
    pub fn week_numbers(mut self) -> Self {
        self.week_numbers = true;
        self
    }
    /// Whether days of the months before and after show.
    pub fn outside(mut self, shown: bool) -> Self {
        self.outside = shown;
        self
    }
    /// Always six weeks, so the height never changes.
    pub fn six_weeks(mut self) -> Self {
        self.six_weeks = true;
        self
    }
    pub fn first_day(mut self, day: Weekday) -> Self {
        self.first_day = day;
        self
    }
    pub fn min(mut self, day: Date) -> Self {
        self.min = Some(day);
        self
    }
    pub fn max(mut self, day: Date) -> Self {
        self.max = Some(day);
        self
    }
    pub fn disabled(mut self, test: impl Fn(Date) -> bool + 'static) -> Self {
        self.disabled = Some(Rc::new(test));
        self
    }
    /// Days with a line through them, such as booked ones.
    pub fn struck(mut self, test: impl Fn(Date) -> bool + 'static) -> Self {
        self.struck = Some(Rc::new(test));
        self
    }
    /// A small text below the number, such as a price. Give the cells more room with it.
    pub fn note(mut self, note: impl Fn(Date) -> Option<SharedString> + 'static) -> Self {
        self.note = Some(Rc::new(note));
        self
    }
    pub fn cell(mut self, size: impl Into<Pixels>) -> Self {
        self.cell = Some(size.into());
        self
    }
    pub fn padding(mut self, padding: impl Into<Pixels>) -> Self {
        self.padding = Some(padding.into());
        self
    }
    /// A box around it, for a calendar that stands by itself.
    pub fn bordered(mut self) -> Self {
        self.bordered = true;
        self
    }
    pub fn nav_variant(mut self, variant: ButtonVariant) -> Self {
        self.nav = variant;
        self
    }
    pub fn words(mut self, words: DateWords) -> Self {
        self.words = words;
        self
    }
    /// For tests and pictures. Otherwise the system's date.
    pub fn today(mut self, day: Date) -> Self {
        self.today = Some(day);
        self
    }
    /// The focus of the days, for a popover that opens on them.
    pub fn track_focus(mut self, focus: &FocusHandle) -> Self {
        self.focus = Some(focus.clone());
        self
    }

    fn off(&self, day: Date) -> bool {
        self.min.is_some_and(|min| day < min)
            || self.max.is_some_and(|max| day > max)
            || self.disabled.as_ref().is_some_and(|test| test(day))
    }

    /// The day an arrow key leads to, past any that are disabled.
    fn reach(&self, from: Date, key: &str, shift: bool, rtl: bool) -> Option<Date> {
        let column = self.column(from);
        let (key, step) = match key {
            "left" => ("day", if rtl { 1 } else { -1 }),
            "right" => ("day", if rtl { -1 } else { 1 }),
            "up" => ("week", -1),
            "down" => ("week", 1),
            "pageup" => (if shift { "year" } else { "month" }, -1),
            "pagedown" => (if shift { "year" } else { "month" }, 1),
            "home" => ("edge", -column),
            "end" => ("edge", 6 - column),
            _ => return None,
        };
        let to = match key {
            "day" | "edge" => from.saturating_add(step.days()),
            "week" => from.saturating_add(step.weeks()),
            "month" => from.saturating_add(step.months()),
            _ => from.saturating_add(step.years()),
        };
        // Past the first or last day there is that day.
        let to = self.max.map_or(to, |max| to.min(max));
        let to = self.min.map_or(to, |min| to.max(min));
        let on = if to < from { -1 } else { 1 };
        (0..366)
            .map(|n| to.saturating_add((n * on).days()))
            .find(|day| !self.off(*day))
    }
    fn column(&self, day: Date) -> i64 {
        day.weekday().since(self.first_day) as i64
    }
    fn first_shown(&self, month: Date) -> Date {
        month.saturating_sub(self.column(month).days())
    }
    fn weeks(&self, month: Date) -> usize {
        let days = self.column(month) as usize + month.days_in_month() as usize;
        if self.six_weeks { 6 } else { days.div_ceil(7) }
    }

    /// Weeks from Monday count as in ISO 8601, others from the week with January 1.
    fn week_number(&self, first: Date) -> i8 {
        if self.first_day == Weekday::Monday {
            return first.iso_week_date().week();
        }
        let last = first.saturating_add(6.days());
        let start = self.first_shown(last.first_of_year());
        (nights(start, first) / 7 + 1) as i8
    }

    /// The years of the dropdown, by default the last hundred.
    fn years(&self, today: Date) -> (i16, i16) {
        let first = self.min.map_or(today.year() - 100, |d| d.year());
        let last = self.max.map_or(today.year(), |d| d.year());
        (first.min(last), last)
    }
}

/// What a calendar remembers between frames.
struct View {
    month: Date,
    /// The day the keyboard is on.
    day: Option<Date>,
    /// The open dropdown, by the index of its month.
    menu: Option<(usize, bool)>,
    lit: usize,
    scroll: ScrollHandle,
}

/// An id below another one.
pub(super) fn child_id(id: &ElementId, name: impl Into<SharedString>) -> ElementId {
    ElementId::NamedChild(std::sync::Arc::new(id.clone()), name.into())
}

/// The sizes that differ between the looks.
struct Sizes {
    cell: Pixels,
    row: Pixels,
    gap: Pixels,
    radius: Pixels,
}

impl RenderOnce for Calendar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme().clone();
        let rtl = rtl(cx);
        let today = self.today.unwrap_or_else(today);
        let first = self.opens_at.or(self.picked.first()).unwrap_or(today);
        let view = window.use_keyed_state(child_id(&self.id, "view"), cx, |_, _| View {
            month: first.first_of_month(),
            day: None,
            menu: None,
            lit: 0,
            scroll: Default::default(),
        });
        let focus = self
            .focus
            .clone()
            .unwrap_or_else(|| own_focus(child_id(&self.id, "days"), window, cx));
        let size = Sizes {
            cell: self.cell.unwrap_or(t.pick(px(28.), px(32.))),
            row: self.cell.unwrap_or(t.pick(px(24.), px(32.))),
            gap: t.pick(px(2.), px(8.)),
            radius: t.pick(t.radius.sm, t.radius.md),
        };
        let month = self.month.unwrap_or(view.read(cx).month);
        let shown: Vec<Date> = (0..self.months)
            .map(|n| month.saturating_add((n as i64).months()))
            .collect();
        let last = shown[shown.len() - 1].last_of_month();

        // The one day Tab leads to.
        let inside = |day: &Date| (month..=last).contains(day) && !self.off(*day);
        let target = (view.read(cx).day.filter(inside))
            .or(self.picked.first().filter(inside))
            .or(Some(today).filter(inside))
            .or(month
                .series(1.day())
                .take_while(|d| *d <= last)
                .find(inside));

        let this = Rc::new(self);
        let go: Turn = {
            let (view, this) = (view.clone(), this.clone());
            Rc::new(move |to, window, cx| {
                let low = this.min.map(|d| d.first_of_month());
                let high = this.max.map(|d| {
                    let back = this.months as i64 - 1;
                    d.first_of_month().saturating_sub(back.months())
                });
                let to = high.map_or(to, |high| to.min(high));
                let to = low.map_or(to, |low| to.max(low)).first_of_month();
                view.update(cx, |view, cx| {
                    view.month = to;
                    cx.notify()
                });
                if let Some(turn) = &this.turn {
                    turn(to, window, cx)
                }
            })
        };
        let pick = {
            let (view, this) = (view.clone(), this.clone());
            Rc::new(move |day: Date, window: &mut Window, cx: &mut App| {
                if this.off(day) {
                    return;
                }
                view.update(cx, |view, cx| {
                    view.day = Some(day);
                    cx.notify()
                });
                if let Some(change) = &this.change {
                    let (least, most) = this.limits;
                    change(
                        &this.picked.click(day, this.required, least, most),
                        window,
                        cx,
                    )
                }
            })
        };
        let keys = {
            let (view, this, go, pick) = (view.clone(), this.clone(), go.clone(), pick.clone());
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                let key = &event.keystroke;
                let held = key.modifiers;
                let Some(from) = target.filter(|_| !held.platform && !held.control && !held.alt)
                else {
                    return;
                };
                if matches!(key.key.as_str(), "enter" | "space") {
                    pick(from, window, cx);
                } else if let Some(to) = this.reach(from, &key.key, held.shift, rtl) {
                    view.update(cx, |view, cx| {
                        view.day = Some(to);
                        cx.notify()
                    });
                    if to < month {
                        go(to, window, cx);
                    } else if to > last {
                        go(
                            to.saturating_sub((this.months as i64 - 1).months()),
                            window,
                            cx,
                        );
                    }
                } else {
                    return;
                }
                cx.stop_propagation();
            }
        };
        let lit = focus.is_focused(window) && window.last_input_was_keyboard();
        let ringed = target.filter(|_| lit);

        let parts = Parts {
            this: this.clone(),
            view,
            t: t.clone(),
            size,
            rtl,
            today,
            month,
            last,
            ringed,
            go,
        };
        let grids: Vec<AnyElement> = shown
            .iter()
            .enumerate()
            .map(|(n, month)| {
                let caption = parts.caption(n, *month, window, cx);
                let grid = parts.grid(n, *month, &pick, window, cx);
                div()
                    .flex()
                    .flex_col()
                    .gap(t.pick(px(6.), px(16.)))
                    .child(caption)
                    .child(grid)
                    .into_any_element()
            })
            .collect();
        let chosen = this.picked.first().map(|day| this.words.whole(day));
        let name = this.words.month(month);
        let name = format!("{name} {}", this.words.number(month.year()));
        div()
            .id(this.id.clone())
            .relative()
            .flex_none()
            .p(this.padding.unwrap_or(t.pick(px(10.), px(12.))))
            .text_color(t.color.foreground)
            .text_size(t.text.sm.size)
            .line_height(t.text.sm.line)
            .when(this.bordered, |el| {
                let background = t.pick(t.color.card, t.color.background);
                el.child(plate(t.radius.lg).bg(background).border(t.color.border))
            })
            .child(
                div()
                    .relative()
                    .flow(rtl)
                    .items_start()
                    .gap(t.pick(px(18.), px(16.)))
                    .id("months")
                    .track_focus(&focus)
                    .role(gpui::Role::Grid)
                    .aria_label(name)
                    .when_some(chosen, |el, chosen| el.aria_value(chosen))
                    .on_key_down(keys)
                    .children(grids)
                    .when(!t.swift(), |el| el.children(parts.ends())),
            )
    }
}

/// Everything the pieces of one drawing share.
struct Parts {
    this: Rc<Calendar>,
    view: Entity<View>,
    t: Theme,
    size: Sizes,
    rtl: bool,
    today: Date,
    month: Date,
    last: Date,
    ringed: Option<Date>,
    go: Turn,
}

impl Parts {
    /// A button to another month. Nothing waits there when `to` is out of reach.
    fn turn(&self, name: &'static str, icon: Icon, to: Date) -> Button {
        let (this, go) = (&self.this, self.go.clone());
        let gone = if to < self.month {
            this.min.is_some_and(|min| min >= self.month)
        } else {
            this.max.is_some_and(|max| max <= self.last)
        };
        button(child_id(&this.id, name))
            .name(name)
            .variant(this.nav)
            .icon(icon.facing(self.rtl))
            .size(self.t.pick(ButtonSize::IconXs, ButtonSize::IconSm))
            .disabled(gone)
            .on_click(move |_, window, cx| go(to, window, cx))
    }
    fn back(&self) -> Button {
        let to = self.month.saturating_sub(1.month());
        self.turn("Previous month", Icon::ChevronLeft, to)
    }
    fn forth(&self) -> Button {
        let to = self.month.saturating_add(1.month());
        self.turn("Next month", Icon::ChevronRight, to)
    }

    /// shadcn's buttons at both ends, above all months.
    fn ends(&self) -> [AnyElement; 2] {
        let hold = |button: Button| {
            // As large as a cell, so the arrow is above the middle of its column.
            let hold = div().absolute().top_0().size(self.size.cell);
            hold.flex().items_center().justify_center().child(button)
        };
        [
            hold(self.back())
                .pin_start(self.rtl, px(0.))
                .into_any_element(),
            hold(self.forth())
                .pin_end(self.rtl, px(0.))
                .into_any_element(),
        ]
    }

    fn caption(&self, n: usize, month: Date, window: &mut Window, cx: &mut App) -> AnyElement {
        let (t, this) = (&self.t, &self.this);
        let swift = t.swift();
        let menus = (
            matches!(this.caption, Caption::Dropdowns | Caption::MonthDropdown),
            matches!(this.caption, Caption::Dropdowns | Caption::YearDropdown),
        );
        let text = |text: String| div().child(text).into_any_element();
        let year = this.words.number(month.year());
        let title = if menus == (false, false) {
            vec![text(format!("{} {year}", this.words.month(month)))]
        } else {
            let name = this.words.month(month).to_string();
            vec![
                if menus.0 {
                    self.menu(n, false, month, window, cx)
                } else {
                    text(name)
                },
                if menus.1 {
                    self.menu(n, true, month, window, cx)
                } else {
                    text(year)
                },
            ]
        };
        let title = div()
            .flow(self.rtl)
            .items_center()
            .gap(t.pick(px(4.), px(6.)))
            .children(title);
        if !swift {
            return title
                .h(self.size.row)
                .w_full()
                .justify_center()
                .font_weight(MEDIUM)
                .into_any_element();
        }
        // macOS has the title at the start, and back, today and forth at the end.
        let (go, today) = (self.go.clone(), self.today);
        let dot = button(child_id(&this.id, "Today"))
            .name("Today")
            .variant(this.nav)
            .size(ButtonSize::IconXs)
            .child(div().size(px(6.)).rounded_full().bg(t.color.foreground))
            .on_click(move |_, window, cx| go(today, window, cx));
        let open = menus != (false, false);
        div()
            .flow(self.rtl)
            .w_full()
            .h(px(20.))
            .items_center()
            .justify_between()
            .child(
                title
                    .font_weight(SEMIBOLD)
                    .pad_start(self.rtl, px(if open { 0. } else { 7. })),
            )
            .when(n + 1 == this.months, |el| {
                let nav = div().flow(self.rtl).items_center();
                el.child(nav.child(self.back()).child(dot).child(self.forth()))
            })
            .into_any_element()
    }

    /// The month or year, with a list of others.
    fn menu(
        &self,
        n: usize,
        years: bool,
        month: Date,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let (t, this, view) = (&self.t, &self.this, &self.view);
        let id = child_id(
            &this.id,
            format!("{}{n}", if years { "year" } else { "month" }),
        );
        let open = view.read(cx).menu == Some((n, years));
        let (first, last) = this.years(self.today);
        let words = this.words;
        let names = if this.long_months {
            words.months
        } else {
            words.short_months
        };
        // Each with the month it leads to, which the limits may rule out.
        let items: Vec<(SharedString, Date, bool)> = if years {
            let to = |y: i16| month.with().year(y).build().unwrap_or(month);
            let year = |y| (words.number(y).into(), to(y), false);
            (first.min(month.year())..=last.max(month.year()))
                .map(year)
                .collect()
        } else {
            let to = |m: i8| month.with().month(m).build().unwrap_or(month);
            let off = |d: Date| {
                this.min.is_some_and(|min| d.last_of_month() < min)
                    || this.max.is_some_and(|max| d > max)
            };
            (1..=12i8)
                .map(|m| (names[m as usize - 1].into(), to(m), off(to(m))))
                .collect()
        };
        let now = items.iter().position(|item| item.1 == month).unwrap_or(0);

        let focus = own_focus(id.clone(), window, cx);
        let list = own_focus(child_id(&id, "list"), window, cx);
        let (state, feel) = feel(id.clone(), Some(&focus), window, cx);
        let show = {
            let (view, list) = (view.clone(), list.clone());
            move |window: &mut Window, cx: &mut App| {
                view.update(cx, |view, cx| {
                    view.menu = Some((n, years));
                    view.lit = now;
                    view.scroll.scroll_to_item(now);
                    cx.notify()
                });
                list.focus(window, cx);
            }
        };
        let close = {
            let (view, focus) = (view.clone(), focus.clone());
            move |window: &mut Window, cx: &mut App| {
                view.update(cx, |view, cx| {
                    view.menu = None;
                    cx.notify()
                });
                focus.focus(window, cx);
            }
        };
        let choose: Rc<dyn Fn(Date, &mut Window, &mut App)> = {
            let (close, go) = (close.clone(), self.go.clone());
            Rc::new(move |to, window, cx| {
                close(window, cx);
                go(to.saturating_sub((n as i64).months()), window, cx)
            })
        };

        let amount = toward(
            id.clone(),
            "ring",
            f32::from((feel.ring || open && !t.swift()) as u8),
            t.quick(),
            window,
            cx,
        );
        let (color, width) = ring(t, false, amount);
        let on = feel.over || open;
        let back = toward(
            id.clone(),
            "bg",
            if t.swift() && on {
                t.color.control
            } else {
                clear()
            },
            t.quick(),
            window,
            cx,
        );
        let height = t.pick(px(20.), self.size.row.min(px(32.)));
        let trigger = div()
            .id(id.clone())
            .relative()
            .flow(self.rtl)
            .items_center()
            .h(height)
            .gap(t.pick(px(3.), px(4.)))
            .pad_start(self.rtl, t.pick(px(7.), px(9.)))
            .pad_end(self.rtl, t.pick(px(4.), px(5.)))
            .role(gpui::Role::ComboBox)
            .aria_label(if years { "Year" } else { "Month" })
            .aria_value(items[now].0.clone())
            .aria_expanded(open)
            .track_focus(&focus)
            .feel(&state)
            .child(
                plate(t.pick(t.radius.sm, t.radius.md))
                    // CSS cuts a shadow out below its box, GPUI doesn't.
                    .bg(if t.swift() || t.dark {
                        back
                    } else {
                        t.color.background
                    })
                    .border(if t.swift() {
                        clear()
                    } else if amount > 0. {
                        mix(t.color.ring, t.color.input, amount)
                    } else {
                        t.color.input
                    })
                    .shadow(t.pick(Shadow::None, Shadow::Xs))
                    .ring(color, width),
            )
            .child(items[now].0.clone())
            .child(
                t.pick(Icon::ChevronsUpDown, Icon::ChevronDown)
                    .draw(t.pick(px(10.), px(14.)), t.color.muted_foreground),
            )
            .on_click({
                let show = show.clone();
                move |_, window, cx| {
                    if !open {
                        show(window, cx)
                    }
                }
            })
            .on_key_down(move |event, window, cx| {
                // Return and Space arrive as a click.
                if matches!(event.keystroke.key.as_str(), "up" | "down") {
                    show(window, cx);
                    cx.stop_propagation();
                }
            });
        let fade = presence(child_id(&id, "pop"), open, t.pop(), window, cx);
        let popup = Popup::new(child_id(&id, "popup"), trigger)
            .offset(px(4.))
            .anchor(Anchor::TopLeft);
        if !fade.should_render() {
            return popup.into_any_element();
        }
        popup
            .content(self.list(id, items, now, list, fade.progress, close, choose, cx))
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn list(
        &self,
        id: ElementId,
        items: Vec<(SharedString, Date, bool)>,
        now: usize,
        focus: FocusHandle,
        shown: f32,
        close: impl Fn(&mut Window, &mut App) + Clone + 'static,
        choose: Rc<dyn Fn(Date, &mut Window, &mut App)>,
        cx: &mut App,
    ) -> AnyElement {
        let (t, view, rtl) = (&self.t, &self.view, self.rtl);
        let (lit, scroll) = (view.read(cx).lit, view.read(cx).scroll.clone());
        let keys = {
            let (view, items, scroll) = (view.clone(), items.clone(), scroll.clone());
            let (close, choose) = (close.clone(), choose.clone());
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                let end = items.len() - 1;
                let open = |n: &usize| !items[*n].2;
                let to = match event.keystroke.key.as_str() {
                    "up" => (0..lit).rev().find(open),
                    "down" => (lit + 1..=end).find(open),
                    "pageup" => (0..=lit.saturating_sub(8)).rev().find(open),
                    "pagedown" => ((lit + 8).min(end)..=end).find(open),
                    "home" => (0..=end).find(open),
                    "end" => (0..=end).rev().find(open),
                    "enter" | "space" => return choose(items[lit].1, window, cx),
                    "escape" | "tab" => {
                        cx.stop_propagation();
                        return close(window, cx);
                    }
                    // The next one that starts with the letter.
                    key => (1..=items.len())
                        .map(|n| (lit + n) % items.len())
                        .filter(open)
                        .find(|n| items[*n].0.to_lowercase().starts_with(key)),
                };
                cx.stop_propagation();
                if let Some(to) = to {
                    scroll.scroll_to_item(to);
                    view.update(cx, |view, cx| {
                        view.lit = to;
                        cx.notify()
                    })
                }
            }
        };
        let rows = items.into_iter().enumerate().map(|(n, (name, to, off))| {
            let on = n == lit;
            let text = if on {
                t.color.menu_foreground
            } else {
                t.color.popover_foreground
            };
            let (view, choose) = (view.clone(), choose.clone());
            let check = (n == now).then(|| {
                Icon::Check.draw(
                    t.pick(px(12.), px(16.)),
                    if t.swift() {
                        text
                    } else {
                        t.color.muted_foreground
                    },
                )
            });
            div()
                .id(n)
                .relative()
                .flow(rtl)
                .flex_none()
                .items_center()
                .h(t.pick(px(24.), px(32.)))
                .pad_start(rtl, t.pick(px(22.), px(8.)))
                .pad_end(rtl, t.pick(px(14.), px(32.)))
                .text_color(text)
                .whitespace_nowrap()
                .when(on, |el| el.child(plate(t.radius.sm).bg(t.color.menu)))
                .when(off, |el| el.opacity(0.5))
                .role(gpui::Role::ListBoxOption)
                .aria_label(name.clone())
                .aria_selected(n == now)
                .child(name)
                .children(check.map(|check| {
                    let hold = div().absolute().top_0().bottom_0().flex().items_center();
                    let hold = if t.swift() {
                        hold.pin_start(rtl, px(6.))
                    } else {
                        hold.pin_end(rtl, px(8.))
                    };
                    hold.child(check)
                }))
                .when(!off, |el| {
                    el.on_mouse_move(move |_, _, cx| {
                        view.update(cx, |view, cx| {
                            if view.lit != n {
                                view.lit = n;
                                cx.notify()
                            }
                        })
                    })
                    .on_click(move |_, window, cx| choose(to, window, cx))
                })
        });
        div()
            .relative()
            // Outside of what scrolls, so that it stays at both ends.
            .py(px(5.))
            .opacity(shown)
            .font_weight(gpui::FontWeight::NORMAL)
            .text_size(t.text.sm.size)
            .line_height(t.text.sm.line)
            .font_family(t.font.clone())
            .child(
                plate(t.pick(px(8.), t.radius.md))
                    .bg(t.color.popover)
                    .border(t.color.border)
                    .shadow(Shadow::Md)
                    .scale(0.95 + 0.05 * shown),
            )
            .child(
                div()
                    .id(child_id(&id, "items"))
                    .relative()
                    .track_focus(&focus)
                    .track_scroll(&scroll)
                    .role(gpui::Role::ListBox)
                    .flex()
                    .flex_col()
                    // All months fit.
                    .max_h(px(t.pick(288., 384.)))
                    .overflow_y_scroll()
                    .px(px(5.))
                    .on_key_down(keys)
                    .on_mouse_down_out(move |_, window, cx| close(window, cx))
                    .children(rows),
            )
            .into_any_element()
    }

    fn grid(
        &self,
        n: usize,
        month: Date,
        pick: &Rc<impl Fn(Date, &mut Window, &mut App) + 'static>,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let (t, this, size, rtl) = (&self.t, &self.this, &self.size, self.rtl);
        let start = this.first_shown(month);
        let weeks = this.weeks(month);
        let blank = || div().w(size.cell).flex_none();
        let small = t.pick(px(11.), px(12.8));
        let line = t.pick(px(14.), px(19.2));
        let names = (0..7).map(|n| {
            let weekday = start.saturating_add(n.days()).weekday();
            let at = weekday.to_sunday_zero_offset() as usize;
            blank()
                .text_center()
                .id(("weekday", at))
                .role(gpui::Role::ColumnHeader)
                .aria_label(this.words.weekdays[at])
                .child(this.words.short_weekdays[at])
        });
        let head = div()
            .flow(rtl)
            .when(t.swift(), |el| {
                let line = div().absolute().left(px(7.)).right(px(7.)).bottom_0();
                el.relative()
                    .pb(px(3.))
                    .child(line.h(px(1.)).bg(t.color.border))
            })
            .text_size(small)
            .line_height(line)
            .text_color(t.color.muted_foreground)
            .when(t.swift(), |el| el.font_weight(MEDIUM))
            .when(this.week_numbers, |el| el.child(blank()))
            .children(names);
        let mut ringed = None;
        let rows: Vec<_> = (0..weeks)
            .map(|week| {
                let first = start.saturating_add((week as i64).weeks());
                let days: Vec<_> = (0..7)
                    .map(|column| {
                        let day = first.saturating_add((column as i64).days());
                        let outside = day.first_of_month() != month;
                        if outside && !this.outside {
                            return blank().h(size.row).into_any_element();
                        }
                        if self.ringed == Some(day) && !outside {
                            ringed = Some((week, column));
                        }
                        self.day(n, day, column, outside, pick, window, cx)
                    })
                    .collect();
                div()
                    .flow(rtl)
                    .id(week)
                    .role(gpui::Role::Row)
                    .mt(size.gap)
                    .when(this.week_numbers, |el| {
                        el.child(
                            blank()
                                .h(size.row)
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(small)
                                .text_color(t.color.muted_foreground)
                                .child(this.words.number(this.week_number(first))),
                        )
                    })
                    .children(days)
            })
            .collect();
        // The ring comes last, so that no neighbor covers it.
        let ring_at = ringed.map(|(week, column)| {
            let column = column + this.week_numbers as usize;
            let (color, width) = ring(t, false, 1.);
            div()
                .absolute()
                .top(size.gap + (size.row + size.gap) * week as f32)
                .pin_start(rtl, size.cell * column as f32)
                .w(size.cell)
                .h(size.row)
                .child(plate(size.radius).border(t.color.ring).ring(color, width))
        });
        div()
            .flex()
            .flex_col()
            .child(head)
            .child(
                div()
                    .relative()
                    .id(("weeks", n))
                    .when(t.swift(), |el| el.mt(px(2.)))
                    .children(rows)
                    .children(ring_at),
            )
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn day(
        &self,
        n: usize,
        day: Date,
        column: usize,
        outside: bool,
        pick: &Rc<impl Fn(Date, &mut Window, &mut App) + 'static>,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let (t, this, size) = (&self.t, &self.this, &self.size);
        let id = child_id(&this.id, format!("{n} {day}"));
        let (state, now) = feel(id.clone(), None, window, cx);
        let off = this.off(day);
        let chosen = this.picked.has(day);
        let range = match this.picked {
            Picked::Range(Some((from, to))) => Some((from, to.unwrap_or(from))),
            _ => None,
        };
        let middle = chosen && range.is_some_and(|(from, to)| day != from && day != to);
        let full = chosen && !middle;
        let today = day == self.today;
        let c = &t.color;

        let radius = size.radius;
        let side = |start: bool, end: bool| {
            let (left, right) = if self.rtl { (end, start) } else { (start, end) };
            let corner = |round: bool| if round { radius } else { px(0.) };
            Corners {
                top_left: corner(left),
                bottom_left: corner(left),
                top_right: corner(right),
                bottom_right: corner(right),
            }
        };
        let band = t.pick(c.primary.opacity(t.mode(0.16, 0.3)), c.accent);
        // Behind each end of a range, so its color meets the middle.
        let under = range
            .filter(|(from, to)| full && from != to)
            .map(|(from, _)| {
                let first = day == from;
                plate(side(first || column == 0, !first || column == 6)).bg(band)
            });
        let hover = t.pick(c.hover, c.accent.opacity(t.mode(1., 0.5)));
        let lit = now.over && !off && !chosen;
        let mut back = toward(
            id.clone(),
            "bg",
            if lit { hover } else { hover.opacity(0.) },
            t.quick(),
            window,
            cx,
        );
        let mut corners = Corners::all(radius);
        let mut text = c.foreground;
        if full {
            back = c.primary;
            text = c.primary_foreground;
        } else if middle {
            back = band;
            corners = side(column == 0, column == 6);
            text = t.pick(c.foreground, c.accent_foreground);
        } else if outside || off {
            text = c.muted_foreground;
            if t.swift() {
                text = text.opacity(0.6);
            }
        } else if today && t.swift() {
            text = c.primary;
        }
        if full && now.down && t.swift() {
            back = mix(gpui::black(), back, 0.12);
        }
        let marked = today && !chosen && !t.swift();
        let note = this
            .note
            .as_ref()
            .filter(|_| !outside)
            .and_then(|note| note(day));
        let struck = this.struck.as_ref().is_some_and(|test| test(day));
        let number = div()
            .line_height(t.pick(t.text.sm.line, t.text.sm.size))
            .when(today && t.swift(), |el| el.font_weight(SEMIBOLD))
            .when(struck, |el| el.line_through())
            .child(this.words.number(day.day()));
        let pick = pick.clone();
        let mut name = this.words.whole(day);
        if today {
            name = format!("Today, {name}");
        }
        div()
            .id(id)
            .relative()
            .flex_none()
            .w(size.cell)
            .h(size.row)
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(4.))
            .text_color(text)
            .role(gpui::Role::GridCell)
            .aria_label(name)
            .aria_selected(chosen)
            .when(off && !struck, |el| el.opacity(t.pick(0.6, 0.5)))
            .when(marked, |el| el.child(plate(radius).bg(c.accent)))
            .children(under)
            .child(plate(corners).bg(back))
            .child(number)
            .children(note.map(|note| {
                div()
                    .text_size(t.pick(px(10.), t.text.xs.size))
                    .line_height(t.pick(px(10.), t.text.xs.size))
                    .opacity(0.7)
                    .child(note)
            }))
            .when(!off, |el| {
                el.feel(&state)
                    .on_click(move |_, window, cx| pick(day, window, cx))
            })
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(day: i8) -> Date {
        date(2026, 12, day)
    }
    #[test]
    fn range_clicks() {
        let click = |from: &Picked, day| from.click(d(day), false, 0, None);
        let none = Picked::Range(None);
        let one = click(&none, 10);
        assert_eq!(one, Picked::Range(Some((d(10), Some(d(10))))));
        let wide = click(&one, 14);
        assert_eq!(wide, Picked::Range(Some((d(10), Some(d(14))))));
        assert_eq!(click(&wide, 5), Picked::Range(Some((d(5), Some(d(14))))));
        assert_eq!(click(&wide, 12), Picked::Range(Some((d(10), Some(d(12))))));
        assert_eq!(click(&wide, 14), Picked::Range(Some((d(14), Some(d(14))))));
        assert_eq!(click(&one, 10), none);
        // Too long, so it starts again at the last click.
        let most = one.click(d(20), false, 0, Some(5));
        assert_eq!(most, Picked::Range(Some((d(20), None))));
    }
    #[test]
    fn several_clicks() {
        let two = Picked::Many(vec![d(1), d(2)]);
        assert_eq!(two.click(d(1), false, 0, None), Picked::Many(vec![d(2)]));
        assert_eq!(two.click(d(1), false, 2, None), two);
        assert_eq!(two.click(d(3), false, 0, Some(2)), Picked::Many(vec![d(3)]));
    }
    #[test]
    fn week_numbers() {
        let sunday = calendar("a");
        assert_eq!(sunday.week_number(date(2026, 12, 27)), 1);
        assert_eq!(sunday.week_number(date(2026, 1, 4)), 2);
        let monday = calendar("a").first_day(Weekday::Monday);
        assert_eq!(monday.week_number(date(2026, 12, 28)), 53);
    }
    #[test]
    fn keys_skip_disabled_days() {
        let c = calendar("a").disabled(|day| day == d(11)).max(d(20));
        assert_eq!(c.reach(d(10), "right", false, false), Some(d(12)));
        assert_eq!(c.reach(d(10), "right", false, true), Some(d(9)));
        assert_eq!(c.reach(d(10), "pagedown", false, false), Some(d(20)));
        assert_eq!(c.reach(d(10), "home", false, false), Some(d(6)));
        assert_eq!(c.reach(d(31), "pagedown", false, false), Some(d(20)));
    }
}

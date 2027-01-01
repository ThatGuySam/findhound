//! shadcn's DatePicker: a button that opens a calendar, a field that understands typed
//! dates, and a field for the time of day.
use super::{
    calendar::child_id,
    input::{Shell, shell},
    *,
};
use gpui::{
    App, ElementId, Entity, Focusable, IntoElement, Pixels, RenderOnce, SharedString, Styled,
    Subscription, Window, div, prelude::*, px,
};
use gpui_base::{Decrement, Increment, TimeField as BaseTime, TimeFieldEvent, TimeFieldState};
pub use gpui_base::{HourCycle, TimePrecision};
use jiff::ToSpan;
pub use jiff::civil::Time;
use std::rc::Rc;

/// How a picked date is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DateStyle {
    /// January 1st, 2027
    Ordinal,
    /// January 1, 2027
    Long,
    /// January 01, 2027
    Padded,
    /// Jan 1, 2027
    Short,
    /// Jan 01, 2027
    ShortPadded,
}
impl DateStyle {
    pub fn write(self, day: Date, words: &DateWords) -> String {
        let n = day.month() as usize - 1;
        let (year, number) = (words.number(day.year()), words.number(day.day()));
        let month = match self {
            Self::Short | Self::ShortPadded => words.short_months[n],
            _ => words.months[n],
        };
        // Only English puts the day after the month with a comma.
        if words.months[0] != ENGLISH.months[0] {
            return format!("{number} {month} {year}");
        }
        let number = match self {
            Self::Ordinal => format!("{number}{}", ending(day.day())),
            Self::Padded | Self::ShortPadded => format!("{:02}", day.day()),
            _ => number,
        };
        format!("{month} {number}, {year}")
    }
}
fn ending(day: i8) -> &'static str {
    match day {
        11..=13 => "th",
        _ => match day % 10 {
            1 => "st",
            2 => "nd",
            3 => "rd",
            _ => "th",
        },
    }
}

type Change = Rc<dyn Fn(&Picked, &mut Window, &mut App)>;
type Write = Rc<dyn Fn(Date) -> String>;
type Shape = Box<dyn FnOnce(Calendar) -> Calendar>;
type OnOpen = Rc<dyn Fn(bool, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct DatePicker {
    id: ElementId,
    picked: Picked,
    change: Option<Change>,
    placeholder: SharedString,
    name: Option<SharedString>,
    style: Option<DateStyle>,
    write: Option<Write>,
    words: DateWords,
    width: Option<Pixels>,
    chevron: bool,
    disabled: bool,
    invalid: bool,
    stays: Option<bool>,
    open: Option<bool>,
    on_open: Option<OnOpen>,
    presets: Vec<(SharedString, Picked)>,
    calendar: Option<Shape>,
}

/// What can be picked follows from [`DatePicker::picked`]: one day, several, or a range.
pub fn date_picker(id: impl Into<ElementId>) -> DatePicker {
    DatePicker {
        id: id.into(),
        picked: Picked::One(None),
        change: None,
        placeholder: "Pick a date".into(),
        name: None,
        style: None,
        write: None,
        words: ENGLISH,
        width: None,
        chevron: false,
        disabled: false,
        invalid: false,
        stays: None,
        open: None,
        on_open: None,
        presets: vec![],
        calendar: None,
    }
}

impl DatePicker {
    pub fn picked(mut self, picked: Picked) -> Self {
        self.picked = picked;
        self
    }
    pub fn on_change(mut self, run: impl Fn(&Picked, &mut Window, &mut App) + 'static) -> Self {
        self.change = Some(Rc::new(run));
        self
    }
    pub fn placeholder(mut self, text: impl Into<SharedString>) -> Self {
        self.placeholder = text.into();
        self
    }
    /// What it is for, such as "Date of birth". Screen readers say it before the date.
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }
    pub fn style(mut self, style: DateStyle) -> Self {
        self.style = Some(style);
        self
    }
    /// Write dates in a way of your own.
    pub fn format(mut self, write: impl Fn(Date) -> String + 'static) -> Self {
        self.write = Some(Rc::new(write));
        self
    }
    pub fn words(mut self, words: DateWords) -> Self {
        self.words = words;
        self
    }
    /// Otherwise it is as wide as its text, or as its parent in a column.
    pub fn width(mut self, width: impl Into<Pixels>) -> Self {
        self.width = Some(width.into());
        self
    }
    /// A chevron at the end instead of the calendar icon at the start.
    pub fn chevron(mut self) -> Self {
        self.chevron = true;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }
    /// Whether it stays open after a click on a day. By default only while there may be
    /// more to pick.
    pub fn stays_open(mut self, stays: bool) -> Self {
        self.stays = Some(stays);
        self
    }
    /// For an owner that decides itself.
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }
    pub fn on_open_change(mut self, run: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_open = Some(Rc::new(run));
        self
    }
    /// A named choice beside the calendar, such as "Tomorrow" or "Last 7 days".
    pub fn preset(mut self, name: impl Into<SharedString>, picked: Picked) -> Self {
        self.presets.push((name.into(), picked));
        self
    }
    /// Change the calendar, such as its limits or how many months it shows.
    pub fn calendar(mut self, shape: impl FnOnce(Calendar) -> Calendar + 'static) -> Self {
        self.calendar = Some(Box::new(shape));
        self
    }

    fn text(&self, t: &Theme) -> Option<String> {
        let range = matches!(self.picked, Picked::Range(_));
        let plain = match range {
            true => t.pick(DateStyle::Short, DateStyle::ShortPadded),
            false => t.pick(DateStyle::Long, DateStyle::Ordinal),
        };
        let write = |day: Date| match &self.write {
            Some(write) => write(day),
            None => self.style.unwrap_or(plain).write(day, &self.words),
        };
        Some(match &self.picked {
            Picked::One(day) => write((*day)?),
            Picked::Range(range) => match (*range)? {
                (from, Some(to)) => {
                    format!("{} {} {}", write(from), t.pick("–", "-"), write(to))
                }
                (from, None) => write(from),
            },
            Picked::Many(days) => match &days[..] {
                [] => return None,
                [day] => write(*day),
                _ => format!("{} dates", self.words.number(days.len())),
            },
        })
    }
}

fn facing(rtl: bool) -> Direction {
    direction(if rtl {
        LayoutDirection::Rtl
    } else {
        LayoutDirection::Ltr
    })
}

/// The days of a calendar get the keyboard when it opens, not its first button.
fn open_on_days(id: &ElementId, window: &mut Window, cx: &mut App) -> gpui::FocusHandle {
    let days = own_focus(child_id(id, "days"), window, cx);
    let fresh = window.use_keyed_state(child_id(id, "fresh"), cx, |_, _| true);
    if fresh.update(cx, |fresh, _| std::mem::replace(fresh, false)) {
        let days = days.clone();
        // After the popover, which also waits for the end of this frame.
        window.defer(cx, move |window, cx| {
            window.defer(cx, move |window, cx| days.focus(window, cx))
        });
    }
    days
}

impl RenderOnce for DatePicker {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme().clone();
        let rtl = rtl(cx);
        let text = self.text(&t);
        let color = match text {
            Some(_) => t.color.foreground,
            None => t.color.muted_foreground,
        };
        let text = text.unwrap_or(self.placeholder.to_string());
        let spoken = match &self.name {
            Some(name) => format!("{name}, {text}"),
            None => text.clone(),
        };
        let shown = div()
            .relative()
            .flex_grow(1.)
            .min_w_0()
            .truncate()
            .read(rtl)
            .font_weight(gpui::FontWeight::NORMAL)
            .text_color(color)
            .child(text);
        let trigger = button("open")
            .variant(ButtonVariant::Outline)
            .disabled(self.disabled)
            .invalid(self.invalid)
            .name(spoken);
        let trigger = match (self.chevron, rtl) {
            (false, false) => trigger.icon(Icon::Calendar).child(shown),
            (false, true) => trigger.trailing(Icon::Calendar).child(shown),
            (true, false) => trigger.trailing(Icon::ChevronDown).child(shown),
            (true, true) => trigger.icon(Icon::ChevronDown).child(shown),
        };
        let stays = self.stays.unwrap_or(!matches!(self.picked, Picked::One(_)));
        let (picked, change, presets) = (self.picked, self.change, self.presets);
        let (words, shape) = (self.words, self.calendar);
        let many = matches!(picked, Picked::Range(_));
        let side = self.id.clone();
        let mut popup = popover(self.id)
            .trigger(trigger)
            .align(if rtl {
                PopupAlign::End
            } else {
                PopupAlign::Start
            })
            .fit()
            .padding(px(0.))
            .name(self.name.unwrap_or("Calendar".into()))
            .content(move |opening, window, cx| {
                let t = cx.theme().clone();
                let days = open_on_days(&child_id(&side, "calendar"), window, cx);
                let pick = {
                    let (change, opening) = (change.clone(), opening.clone());
                    move |picked: &Picked, window: &mut Window, cx: &mut App| {
                        if let Some(run) = &change {
                            run(picked, window, cx)
                        }
                        if !stays {
                            opening.close(window, cx)
                        }
                    }
                };
                let calendar = calendar("calendar")
                    .picked(picked.clone())
                    .words(words)
                    .months(if many { 2 } else { 1 })
                    .track_focus(&days)
                    .on_change(pick);
                let calendar = match shape {
                    Some(shape) => shape(calendar),
                    None => calendar,
                };
                let list = (!presets.is_empty()).then(|| {
                    let rows = presets.into_iter().enumerate().map(|(n, (name, choice))| {
                        let (change, opening) = (change.clone(), opening.clone());
                        let on = choice == picked;
                        button(("preset", n))
                            .variant(if on {
                                ButtonVariant::Secondary
                            } else {
                                ButtonVariant::Ghost
                            })
                            .size(ButtonSize::Sm)
                            .name(name.clone())
                            .child(
                                div()
                                    .relative()
                                    .flex_grow(1.)
                                    .read(rtl)
                                    .font_weight(gpui::FontWeight::NORMAL)
                                    .child(name),
                            )
                            .on_click(move |_, window, cx| {
                                if let Some(run) = &change {
                                    run(&choice, window, cx)
                                }
                                opening.close(window, cx)
                            })
                    });
                    let line = div().absolute().top_0().bottom_0().w(px(1.));
                    div()
                        .relative()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .p(t.pick(px(8.), px(12.)))
                        .min_w(px(128.))
                        .children(rows)
                        .child(line.bg(t.color.border).pin_end(rtl, px(0.)))
                });
                // A popup is drawn after everything else, when the direction is forgotten.
                facing(rtl).flow(rtl).children(list).child(calendar)
            });
        if let Some(open) = self.open {
            popup = popup.open(open);
        }
        if let Some(run) = self.on_open {
            popup = popup.on_open_change(move |open, window, cx| run(open, window, cx));
        }
        div()
            .when_some(self.width, |el, width| el.flex_none().w(width))
            .child(popup)
    }
}

/// Reads a typed date: `June 1, 2027`, `1 Jun`, `2027-06-01` or `6/1/27`. Without a year it
/// is this year's.
pub fn parse_date(text: &str, today: Date, words: &DateWords) -> Option<Date> {
    let digit = |c: char| match words.digits.iter().position(|d| *d == c) {
        Some(n) => char::from(b'0' + n as u8),
        None => c,
    };
    let text: String = text.trim().to_lowercase().chars().map(digit).collect();
    let parts: Vec<&str> = text
        .split(|c: char| c.is_whitespace() || ",./-".contains(c))
        .filter(|part| !part.is_empty())
        .collect();
    let month = |part: &str| {
        let same = |name: &&str| {
            let name = name.to_lowercase();
            // At least three letters of a name are enough.
            name == part || part.chars().count() >= 3 && name.starts_with(part)
        };
        let all = words.months.iter().position(|name| same(&name));
        let short = || words.short_months.iter().position(|name| same(&name));
        all.or_else(short).map(|n| n as i16 + 1)
    };
    let number = |part: &str| {
        let bare = part.trim_end_matches(|c: char| c.is_ascii_alphabetic());
        let end = &part[bare.len()..];
        matches!(end, "" | "st" | "nd" | "rd" | "th").then(|| bare.parse::<i16>().ok())?
    };
    let (year, month, day) = match parts[..] {
        [a, ref rest @ ..] if month(a).is_some() => {
            let (day, year) = match rest {
                [day] => (day, None),
                [day, year] => (day, Some(*year)),
                _ => return None,
            };
            (year, month(a)?, number(day)?)
        }
        [day, b, ref rest @ ..] if month(b).is_some() && rest.len() < 2 => {
            (rest.first().copied(), month(b)?, number(day)?)
        }
        [year, b, c] if year.len() == 4 => (Some(year), number(b)?, number(c)?),
        // The American order, unless only the other one is possible.
        [a, b, ref rest @ ..] if rest.len() < 2 => {
            let (a, b) = (number(a)?, number(b)?);
            let (month, day) = if a > 12 { (b, a) } else { (a, b) };
            (rest.first().copied(), month, day)
        }
        _ => return None,
    };
    let year = match year {
        None => today.year(),
        Some(year) => match (year.len(), year.parse::<i16>().ok()?) {
            (2, short) => 2000 + short,
            (4, year) => year,
            _ => return None,
        },
    };
    Date::new(year, month.try_into().ok()?, day.try_into().ok()?).ok()
}

/// Reads dates as people say them: `tomorrow`, `in 2 days`, `3 weeks ago`, `next month` or
/// `friday`. English only. It also reads all that [`parse_date`] does.
pub fn parse_spoken_date(text: &str, today: Date, words: &DateWords) -> Option<Date> {
    if let Some(day) = parse_date(text, today, words) {
        return Some(day);
    }
    let text = text.trim().to_lowercase();
    let parts: Vec<&str> = text.split_whitespace().collect();
    let count = |part: &str| {
        const SMALL: [&str; 11] = [
            "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
        ];
        let small = || SMALL.iter().position(|name| *name == part);
        let small = || small().map(|n| n as i64);
        match part {
            "a" | "an" => Some(1),
            _ => part.parse().ok().filter(|n| *n < 10_000).or_else(small),
        }
    };
    let span = |n: i64, unit: &str| {
        let span = match unit.trim_end_matches('s') {
            "day" => n.days(),
            "week" => n.weeks(),
            "month" => n.months(),
            "year" => n.years(),
            _ => return None,
        };
        today.checked_add(span).ok()
    };
    let weekday = |name: &str| {
        let fits = |day: &&str| name.len() >= 3 && day.to_lowercase().starts_with(name);
        let n = ENGLISH.weekdays.iter().position(|day| fits(&day))?;
        Weekday::from_sunday_zero_offset(n as i8).ok()
    };
    match parts[..] {
        ["today" | "now"] => Some(today),
        ["tomorrow"] => today.tomorrow().ok(),
        ["yesterday"] => today.yesterday().ok(),
        ["in", n, unit] => span(count(n)?, unit),
        [n, unit, "from", "now"] => span(count(n)?, unit),
        [n, unit, "ago"] => span(-count(n)?, unit),
        ["next", unit @ ("day" | "week" | "month" | "year")] => span(1, unit),
        ["last", unit @ ("day" | "week" | "month" | "year")] => span(-1, unit),
        ["last", day] => today.nth_weekday(-1, weekday(day)?).ok(),
        // The one in the week after this, which starts on Monday.
        ["next", day] => {
            let monday = today.nth_weekday(1, Weekday::Monday).ok()?;
            let ahead = weekday(day)?.to_monday_zero_offset();
            monday.checked_add((ahead as i64).days()).ok()
        }
        [day] | ["this" | "on", day] => today.nth_weekday(1, weekday(day)?).ok(),
        _ => None,
    }
}

type OnDate = Rc<dyn Fn(Option<Date>, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct DateInput {
    id: ElementId,
    value: Option<Date>,
    text: Option<SharedString>,
    change: Option<OnDate>,
    placeholder: Option<SharedString>,
    name: Option<SharedString>,
    spoken: bool,
    style: DateStyle,
    words: DateWords,
    disabled: bool,
    invalid: bool,
    calendar: Option<Shape>,
}

/// A text field for a date, with a button that opens a calendar. The down arrow opens it
/// too.
pub fn date_input(id: impl Into<ElementId>) -> DateInput {
    DateInput {
        id: id.into(),
        value: None,
        text: None,
        change: None,
        placeholder: None,
        name: None,
        spoken: false,
        style: DateStyle::Padded,
        words: ENGLISH,
        disabled: false,
        invalid: false,
        calendar: None,
    }
}
impl DateInput {
    pub fn value(mut self, value: Option<Date>) -> Self {
        self.value = value;
        self
    }
    /// Words to start with that stand for the value, such as "In 2 days".
    pub fn text(mut self, text: impl Into<SharedString>) -> Self {
        self.text = Some(text.into());
        self
    }
    /// After every change that leaves a whole date or nothing.
    pub fn on_change(
        mut self,
        run: impl Fn(Option<Date>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.change = Some(Rc::new(run));
        self
    }
    pub fn placeholder(mut self, text: impl Into<SharedString>) -> Self {
        self.placeholder = Some(text.into());
        self
    }
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }
    /// Also takes words such as "tomorrow". See [`parse_spoken_date`].
    pub fn spoken(mut self) -> Self {
        self.spoken = true;
        self
    }
    pub fn style(mut self, style: DateStyle) -> Self {
        self.style = style;
        self
    }
    pub fn words(mut self, words: DateWords) -> Self {
        self.words = words;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }
    pub fn calendar(mut self, shape: impl FnOnce(Calendar) -> Calendar + 'static) -> Self {
        self.calendar = Some(Box::new(shape));
        self
    }
}

struct Typed {
    text: Entity<InputState>,
    /// The value that the text stands for.
    value: Option<Date>,
    open: bool,
}

impl RenderOnce for DateInput {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme().clone();
        let rtl = rtl(cx);
        let (style, words, spoken) = (self.style, self.words, self.spoken);
        let write = move |day: Option<Date>| day.map_or(String::new(), |d| style.write(d, &words));
        let read = move |text: &str| match spoken {
            true => parse_spoken_date(text, today(), &words),
            false => parse_date(text, today(), &words),
        };
        let value = self.value;
        let start = self.text.unwrap_or_else(|| write(value).into());
        let own = window.use_keyed_state(child_id(&self.id, "typed"), cx, |window, cx| Typed {
            text: cx.new(|cx| InputState::new(window, cx).default_value(start)),
            value,
            open: false,
        });
        let (text, known, open) = {
            let own = own.read(cx);
            (own.text.clone(), own.value, own.open)
        };
        if known != value {
            // The owner set another date.
            own.update(cx, |own, _| own.value = value);
            text.update(cx, |text, cx| text.set_value(write(value), window, cx));
        }
        let now = text.read(cx).value();
        let editing = text.read(cx).focus_handle(cx).is_focused(window);
        // Half a date is fine while it is being typed.
        let wrong = !editing && !now.trim().is_empty() && read(&now).is_none();
        let change = self.change;
        let typed = {
            let (own, change) = (own.clone(), change.clone());
            move |text: &str, window: &mut Window, cx: &mut App| {
                let day = read(text);
                if day.is_none() && !text.trim().is_empty() {
                    return;
                }
                if own.update(cx, |own, _| std::mem::replace(&mut own.value, day)) != day
                    && let Some(run) = &change
                {
                    run(day, window, cx)
                }
            }
        };
        let set_open = {
            let own = own.clone();
            move |open: bool, cx: &mut App| {
                own.update(cx, |own, cx| {
                    own.open = open;
                    cx.notify()
                })
            }
        };
        let keys = {
            let (set_open, off) = (set_open.clone(), self.disabled);
            move |key, _: &mut Window, cx: &mut App| {
                let down = key == InputKey::Down && !off;
                if down {
                    set_open(true, cx)
                }
                down
            }
        };
        let hint = write(Date::new(today().year(), 6, 1).ok());
        let mut field = input("text")
            .state(&text)
            .placeholder(self.placeholder.unwrap_or(hint.into()))
            .disabled(self.disabled)
            .invalid(self.invalid || wrong)
            .on_change(typed)
            .align(if rtl {
                gpui::TextAlign::Right
            } else {
                gpui::TextAlign::Left
            })
            .on_key(keys);
        if let Some(name) = &self.name {
            field = field.name(name.clone());
        }
        let trigger = input_group_button("open", ButtonSize::IconXs, cx)
            .icon(Icon::Calendar)
            .name("Select date")
            .disabled(self.disabled);
        let (shape, toggle) = (self.calendar, set_open.clone());
        let picker = popover("picker")
            .trigger(trigger)
            .align(if rtl {
                PopupAlign::Start
            } else {
                PopupAlign::End
            })
            .fit()
            .padding(px(0.))
            .name(self.name.unwrap_or("Calendar".into()))
            .open(open)
            .on_open_change(move |open, _, cx| toggle(open, cx))
            // Lines up with the field instead of the small button.
            .shift(t.pick(px(-4.), px(-6.)))
            .gap(t.pick(px(12.), px(10.)))
            .content(move |opening, window, cx| {
                let days = open_on_days(&"date-input".into(), window, cx);
                let calendar = calendar("calendar")
                    .picked(Picked::One(value))
                    .words(words)
                    .track_focus(&days)
                    .on_change(move |picked, window, cx| {
                        let day = picked.first();
                        own.update(cx, |own, _| own.value = day);
                        text.update(cx, |text, cx| text.set_value(write(day), window, cx));
                        if let Some(run) = &change {
                            run(day, window, cx)
                        }
                        opening.close(window, cx)
                    });
                facing(rtl).child(match shape {
                    Some(shape) => shape(calendar),
                    None => calendar,
                })
            });
        let (group, button) = (input_group(self.id).input(field), addon().snug(picker));
        if rtl {
            group.start(button)
        } else {
            group.end(button)
        }
    }
}

type OnTime = Rc<dyn Fn(Time, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct TimeInput {
    id: ElementId,
    time: Time,
    change: Option<OnTime>,
    precision: TimePrecision,
    cycle: HourCycle,
    name: SharedString,
    width: Option<Pixels>,
    disabled: bool,
    invalid: bool,
}

/// A time of day. Arrow keys and digits change the part that is lit.
pub fn time_input(id: impl Into<ElementId>) -> TimeInput {
    TimeInput {
        id: id.into(),
        time: Time::midnight(),
        change: None,
        precision: TimePrecision::Minute,
        cycle: HourCycle::H23,
        name: "Time".into(),
        width: None,
        disabled: false,
        invalid: false,
    }
}
impl TimeInput {
    pub fn time(mut self, time: Time) -> Self {
        self.time = time;
        self
    }
    pub fn on_change(mut self, run: impl Fn(Time, &mut Window, &mut App) + 'static) -> Self {
        self.change = Some(Rc::new(run));
        self
    }
    pub fn seconds(mut self) -> Self {
        self.precision = TimePrecision::Second;
        self
    }
    /// With AM and PM.
    pub fn twelve_hours(mut self) -> Self {
        self.cycle = HourCycle::H12;
        self
    }
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = name.into();
        self
    }
    pub fn width(mut self, width: impl Into<Pixels>) -> Self {
        self.width = Some(width.into());
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }
}

struct Clock {
    state: Entity<TimeFieldState>,
    change: Option<OnTime>,
    _events: Subscription,
}

impl RenderOnce for TimeInput {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme().clone();
        let own = window.use_keyed_state(child_id(&self.id, "clock"), cx, |window, cx| {
            let state = cx.new(|cx| TimeFieldState::new(window, cx));
            let _events =
                cx.subscribe_in(&state, window, |own: &mut Clock, _, event, window, cx| {
                    let TimeFieldEvent::Change(time) = *event;
                    if let Some(run) = own.change.clone() {
                        window.defer(cx, move |window, cx| run(time, window, cx));
                    }
                });
            Clock {
                state,
                change: None,
                _events,
            }
        });
        let state = own.update(cx, |own, _| {
            own.change = self.change;
            own.state.clone()
        });
        state.update(cx, |state, cx| {
            state.set_precision(self.precision, window, cx);
            state.set_hour_cycle(self.cycle, window, cx);
            state.set_time(self.time, window, cx);
        });
        let focus = state.focus_handle(cx);
        let look = Shell {
            focused: focus.is_focused(window),
            invalid: self.invalid,
            disabled: self.disabled,
            ..Default::default()
        };
        let back = shell(&self.id, look, window, cx);
        let (lit, lit_text) = (t.color.selection, t.color.selection_foreground);
        let quiet = t.color.muted_foreground;
        let round = t.pick(px(3.), px(2.));
        let field = BaseTime::new("parts", &state)
            .disabled(self.disabled)
            .render_segment(move |part, now, _, _| {
                part.px(px(1.))
                    .rounded(round)
                    .when(now.is_selected(), |el| el.bg(lit).text_color(lit_text))
                    .into_any_element()
            })
            .flex()
            .flex_grow(1.)
            .h_full()
            .items_center();
        // macOS has a stepper beside its time field.
        let step = |up: bool| {
            let (focus, name) = (focus.clone(), if up { "Later" } else { "Earlier" });
            let icon = if up {
                Icon::ChevronUp
            } else {
                Icon::ChevronDown
            };
            div()
                .id(name)
                .flex()
                .w(px(14.))
                .h(px(10.))
                .items_center()
                .justify_center()
                .role(gpui::Role::Button)
                .aria_label(name)
                .hover(|el| el.bg(t.color.control))
                .active(|el| el.bg(t.color.pressed))
                .child(icon.draw(px(9.), quiet))
                .on_click(move |_, window, cx| {
                    focus.focus(window, cx);
                    let action: Box<dyn gpui::Action> = if up {
                        Box::new(Increment)
                    } else {
                        Box::new(Decrement)
                    };
                    window.defer(cx, move |window, cx| window.dispatch_action(action, cx))
                })
        };
        let steps = (t.swift() && !self.disabled).then(|| {
            div()
                .relative()
                .flex()
                .flex_col()
                .rounded(px(4.))
                .overflow_hidden()
                .child(step(true))
                .child(step(false))
        });
        div()
            .id(self.id)
            .relative()
            .flex()
            .items_center()
            .h(t.height.md)
            .map(|el| match self.width {
                Some(width) => el.flex_none().w(width),
                None => el.w_full(),
            })
            .pl(t.pick(px(7.), px(12.)))
            .pr(t.pick(px(4.), px(12.)))
            .text_size(t.text.sm.size)
            .line_height(t.text.sm.line)
            .role(gpui::Role::Group)
            .aria_label(self.name)
            .child(back)
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_grow(1.)
                    .h_full()
                    .when(self.disabled, |el| el.opacity(0.5))
                    .child(field),
            )
            .children(steps)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: Date = date(2027, 1, 1); // A Friday.

    #[test]
    fn reads_typed_dates() {
        let read = |text| parse_date(text, NOW, &ENGLISH);
        let june = Some(date(2025, 6, 1));
        for text in [
            "June 01, 2025",
            "jun 1st 2025",
            "1 June 2025",
            "2025-06-01",
            "6/1/2025",
            "6/1/25",
        ] {
            assert_eq!(read(text), june, "{text}");
        }
        assert_eq!(read("25.12.2026"), Some(date(2026, 12, 25)));
        assert_eq!(read("march 3"), Some(date(2027, 3, 3)));
        for text in ["", "June", "June 31", "ju 1", "6/1/202", "1 2 3 4", "hello"] {
            assert_eq!(read(text), None, "{text}");
        }
    }
    #[test]
    fn reads_spoken_dates() {
        let read = |text| parse_spoken_date(text, NOW, &ENGLISH);
        assert_eq!(read("Tomorrow"), Some(date(2027, 1, 2)));
        assert_eq!(read("In 2 days"), Some(date(2027, 1, 3)));
        assert_eq!(read("two weeks ago"), Some(date(2026, 12, 18)));
        assert_eq!(read("next month"), Some(date(2027, 2, 1)));
        assert_eq!(read("friday"), Some(date(2027, 1, 8)));
        assert_eq!(read("next wed"), Some(date(2027, 1, 6)));
        assert_eq!(read("last friday"), Some(date(2026, 12, 25)));
        assert_eq!(read("in many days"), None);
    }
    #[test]
    fn writes_dates() {
        let day = date(2027, 1, 22);
        assert_eq!(
            DateStyle::Ordinal.write(day, &ENGLISH),
            "January 22nd, 2027"
        );
        assert_eq!(
            DateStyle::Ordinal.write(date(2027, 1, 11), &ENGLISH),
            "January 11th, 2027"
        );
        assert_eq!(DateStyle::ShortPadded.write(NOW, &ENGLISH), "Jan 01, 2027");
    }
}

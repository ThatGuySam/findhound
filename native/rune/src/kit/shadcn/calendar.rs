use super::button::{Size, Variant, button};
use super::*;
use rune::{ScrollSpec, Tx, col, el, row, text};
use rune_headless as head;
pub use rune_headless::{DateRange, DateValue, Weekday};
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    rc::Rc,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Single,
    Range,
    Multiple,
}
/// A calendar's choice and the month it shows. Keep one per calendar.
#[derive(Clone, Debug)]
pub struct State {
    picker: head::DatePickerState,
    mode: Mode,
    dates: Vec<DateValue>,
    /// The open caption menu: which month on screen, and whether it is the year.
    menu: Option<(usize, bool)>,
    open: bool,
}
impl State {
    fn new(picker: head::DatePickerState, mode: Mode, dates: Vec<DateValue>) -> Self {
        Self { picker, mode, dates, menu: None, open: false }
    }
    /// One date, or none yet with `month` in view.
    pub fn single(date: Option<DateValue>, month: DateValue) -> Self {
        let mut p = head::DatePickerState::for_month(month.year(), month.month());
        if date.is_some() {
            p = head::DatePickerState::new(date);
        }
        Self::new(p, Mode::Single, date.into_iter().collect())
    }
    pub fn range(range: Option<DateRange>, month: DateValue) -> Self {
        let mut p = head::DatePickerState::for_month_range(month.year(), month.month());
        if range.is_some() {
            p = head::DatePickerState::new_range(range);
        }
        p.set_view_month(month.year(), month.month());
        Self::new(p, Mode::Range, vec![])
    }
    pub fn multiple(dates: impl IntoIterator<Item = DateValue>, month: DateValue) -> Self {
        let p = head::DatePickerState::for_month(month.year(), month.month());
        Self::new(p, Mode::Multiple, dates.into_iter().collect())
    }
    pub fn selected(&self) -> Option<DateValue> {
        self.dates.first().copied().filter(|_| self.mode == Mode::Single)
    }
    pub fn selected_range(&self) -> Option<DateRange> {
        self.picker.selected_range()
    }
    /// The chosen dates in order, for [`State::multiple`].
    pub fn dates(&self) -> &[DateValue] {
        &self.dates
    }
    /// Chooses a date and shows its month.
    pub fn select(&mut self, d: DateValue) {
        self.dates = vec![d];
        self.picker.set_selected(Some(d));
        self.picker.set_view_month(d.year(), d.month());
    }
    /// The first month in view.
    pub fn show(&mut self, month: DateValue) {
        self.picker.set_view_month(month.year(), month.month());
    }
    fn press(&mut self, d: DateValue) {
        match self.mode {
            Mode::Range => {}
            // A second press on the same day clears it.
            Mode::Single if self.dates == [d] => {
                self.dates.clear();
                self.picker.set_selected(None);
            }
            Mode::Single => self.dates = vec![d],
            Mode::Multiple => {
                match self.dates.iter().position(|&x| x == d) {
                    Some(i) => drop(self.dates.remove(i)),
                    None => self.dates.push(d),
                }
                self.dates.sort_by_key(|&d| key_of(d));
            }
        }
    }
}
fn key_of(d: DateValue) -> (i32, u8, u8) {
    (d.year(), d.month(), d.day())
}
/// Weeks start on Sunday and week 1 holds January 1.
fn week_number(first: DateValue) -> i64 {
    let Some(last) = first.add_days(6) else { return 1 };
    let Some(jan) = DateValue::new(last.year(), 1, 1) else { return 1 };
    let mut start = jan;
    while start.weekday() != first.weekday() {
        match start.add_days(-1) {
            Some(d) => start = d,
            None => return 1,
        }
    }
    start.days_until(first) / 7 + 1
}

type Of<S> = Rc<dyn Fn(&mut S) -> &mut State>;
pub struct Calendar<S> {
    key: String,
    state: State,
    of: Of<S>,
    months: usize,
    dropdown: Option<(i32, i32)>,
    numbers: bool,
    hide_outside: bool,
    cell: f32,
    first: Weekday,
    today: Option<DateValue>,
    limits: (Option<DateValue>, Option<DateValue>),
    off: Option<Rc<dyn Fn(DateValue) -> bool>>,
    detail: Option<Rc<dyn Fn(DateValue) -> Option<String>>>,
    change: Option<Rc<dyn Fn(&mut S, &mut Tx)>>,
    bare: bool,
}
/// A month of days. `of` finds the [`State`] in the app, which also says whether one date, a
/// range or several dates can be chosen.
pub fn calendar<S: 'static>(
    key: impl Into<String>, state: &State, of: impl Fn(&mut S) -> &mut State + 'static,
) -> Calendar<S> {
    Calendar {
        key: key.into(),
        state: state.clone(),
        of: Rc::new(of),
        months: 1,
        dropdown: None,
        numbers: false,
        hide_outside: false,
        cell: 32.,
        first: Weekday::Sunday,
        today: None,
        limits: (None, None),
        off: None,
        detail: None,
        change: None,
        bare: false,
    }
}
impl<S: 'static> Calendar<S> {
    /// How many months to show side by side.
    pub fn months(mut self, n: usize) -> Self {
        self.months = n.max(1);
        self
    }
    /// Month and year menus in the caption, for these years.
    pub fn dropdowns(mut self, from: i32, to: i32) -> Self {
        self.dropdown = Some((from, to));
        self
    }
    pub fn week_numbers(mut self, on: bool) -> Self {
        self.numbers = on;
        self
    }
    /// Whether the last days of the month before and the first of the next show. They do unless
    /// you turn them off.
    pub fn outside_days(mut self, on: bool) -> Self {
        self.hide_outside = !on;
        self
    }
    /// The size of a day, 32 unless set.
    pub fn cell(mut self, size: f32) -> Self {
        self.cell = size;
        self
    }
    pub fn first_day(mut self, d: Weekday) -> Self {
        self.first = d;
        self
    }
    pub fn today(mut self, d: DateValue) -> Self {
        self.today = Some(d);
        self
    }
    pub fn between(mut self, min: Option<DateValue>, max: Option<DateValue>) -> Self {
        self.limits = (min, max);
        self
    }
    /// Days that can't be chosen.
    pub fn disabled(mut self, f: impl Fn(DateValue) -> bool + 'static) -> Self {
        self.off = Some(Rc::new(f));
        self
    }
    /// A second, smaller line under a day, such as a price.
    pub fn detail(mut self, f: impl Fn(DateValue) -> Option<String> + 'static) -> Self {
        self.detail = Some(Rc::new(f));
        self
    }
    /// Runs after a choice changes.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.change = Some(Rc::new(f));
        self
    }
    fn caption(&self, pane: usize, month: DateValue, layer: &mut Vec<El>, t: &Theme) -> El {
        let style = text_sm(weight::MEDIUM);
        let line = row().h(self.cell).center().gap(6.);
        let line = if self.months == 1 { line.grow(1.) } else { line };
        let Some((from, to)) = self.dropdown else {
            let name = format!("{} {}", DateValue::month_name(month.month()), month.year());
            return line.child(text(name).font(style).color(t.foreground));
        };
        let menu = |year: bool, layer: &mut Vec<El>| {
            let (now, options): (_, Vec<_>) = if year {
                let all = (from..=to).map(|y| head::SelectOption::new(y.to_string(), y.to_string()));
                (month.year().to_string(), all.collect())
            } else {
                let all = (1..=12).map(|m| head::SelectOption::new(m.to_string(), DateValue::month_short_name(m)));
                (month.month().to_string(), all.collect())
            };
            let shown = if year { now.clone() } else { DateValue::month_short_name(month.month()).into() };
            let trigger = row().h(self.cell).pl(8.).pr(4.).gap(4.).center_y().radius(radius::MD).border(1., t.input)
                .child(text(shown).font(style).color(t.foreground))
                .child(glyph(&lucide::CHEVRON_DOWN, 14., t.muted_foreground));
            let trigger = eased(focus_ring(shadow_xs(trigger).shadow_outside(), t));
            let (on, off, pick) = (self.of.clone(), self.of.clone(), self.of.clone());
            let me = Some((pane, year));
            let t2 = *t;
            let surface = col().w(if year { 92. } else { 88. }).radius(radius::MD).fill(t.popover).border(1., t.border);
            head::Select::new(format!("{}-{pane}-{}", self.key, if year { "year" } else { "month" }))
                .options(&options)
                .current(Some(now.as_str()))
                .match_current_by_id(true)
                .open(self.state.menu == me)
                .label(if year { "Choose the year" } else { "Choose the month" })
                .gap(4.)
                .trigger(trigger)
                .surface(shadow_md(surface))
                .wrap_rows(|rows| col().w_full().max_h(260.).padding(4.).child(rows.w_full()).scroll(ScrollSpec { stick_bottom: false }))
                .render_option(move |o| {
                    let mut e = row().w_full().h(32.).pl(8.).pr(28.).center_y().radius(radius::SM)
                        .hover_fill(t2.accent).focus_fill(t2.accent)
                        .child(text(o.label).font(text_sm(weight::REGULAR)).color(t2.popover_foreground));
                    if o.selected {
                        e = e.child(
                            glyph(&lucide::CHECK, 16., t2.popover_foreground).pin(None, Some(8.), Some(8.), None),
                        );
                    }
                    e
                })
                .wrap_anchored(|e| popped(e, Side::Bottom, 0.15))
                .on_toggle(move |s: &mut S| {
                    let st = on(s);
                    st.menu = if st.menu == me { None } else { me };
                })
                .on_close(move |s: &mut S| off(s).menu = None)
                .on_choose(move |s: &mut S, id, _| {
                    let st = pick(s);
                    let n: i32 = id.parse().unwrap_or(1);
                    let (y, m) = if year { (n, month.month()) } else { (month.year(), n as u8) };
                    // The first month in view is `pane` months earlier.
                    if let Some(d) = DateValue::new(y, m, 1).and_then(|d| d.add_months(-(pane as i32))) {
                        st.show(d);
                    }
                    st.menu = None;
                })
                .build(layer)
        };
        let (m, y) = (menu(false, layer), menu(true, layer));
        line.child(m).child(y)
    }
    pub fn build(self, layer: &mut Vec<El>, t: &Theme) -> El {
        let (t, cell, mode) = (*t, self.cell, self.state.mode);
        let small = font(12.8, 19.2, weight::REGULAR);
        let view = self.state.picker.view_month();
        let first = DateValue::new(view.year, view.month, 1);
        let shown: Vec<DateValue> =
            (0..self.months).filter_map(|i| first.and_then(|d| d.add_months(i as i32))).collect();
        // The six weeks that the grid always has, and which of them this month needs.
        let weeks: Rc<Vec<(DateValue, bool)>> = Rc::new(shown.iter().flat_map(|&m| {
            let mut start = m;
            while start.weekday() != self.first {
                start = start.add_days(-1).unwrap_or(m);
            }
            (0..6).filter_map(move |w| {
                let a = start.add_days(w * 7)?;
                let b = a.add_days(6)?;
                Some((a, a.month() == m.month() || b.month() == m.month()))
            })
        }).collect());
        let single = self.months == 1;
        let heads: VecDeque<El> = shown.iter().enumerate().map(|(i, &m)| self.caption(i, m, layer, &t)).collect();
        let heads = RefCell::new(heads);
        // With several months, days of other months are only drawn.
        let strays: RefCell<VecDeque<DateValue>> = RefCell::new(
            weeks.chunks(6).zip(&shown).flat_map(|(all, &m)| {
                all.iter().flat_map(move |&(a, _)| (0..7).filter_map(move |i| a.add_days(i)))
                    .filter(move |d| d.month() != m.month())
            }).collect(),
        );
        let (numbers, hide) = (self.numbers, self.hide_outside);
        let week_at = Cell::new(0usize);
        let all = weeks.clone();
        let dates = self.state.dates.clone();
        let anchor = self.state.picker.range_anchor();
        let detail = self.detail.clone();
        let high = if detail.is_some() { cell.max(40.) } else { cell };
        let of = self.of.clone();
        let mut p = head::DatePicker::new(&self.state.picker)
            .key(self.key.clone())
            .first_day_of_week(self.first)
            .months(self.months)
            .year_navigation(false)
            .on_edit({
                let of = self.of.clone();
                move |s: &mut S| &mut of(s).picker
            });
        let changed = self.change.clone();
        p = p.on_select_tx(move |s: &mut S, d, tx| {
            of(s).press(d);
            if let Some(f) = &changed {
                f(s, tx);
            }
        });
        if let Some(f) = self.change.clone() {
            p = p.on_select_range_tx(move |s: &mut S, _, tx| f(s, tx));
        }
        if let Some(d) = self.today {
            p = p.today(d);
        }
        if let Some(d) = self.limits.0 {
            p = p.min(d);
        }
        if let Some(d) = self.limits.1 {
            p = p.max(d);
        }
        if let Some(f) = self.off.clone() {
            p = p.is_disabled(move |d| f(d));
        }
        let header = row().justify_between().center_y();
        let header = if single { header.w_full() } else { header.pin(Some(12.), Some(12.), Some(12.), None) };
        let months = self.months as f32;
        let days = if numbers { 8. } else { 7. };
        let wide = months * days * cell + (months - 1.) * 16. + 24.;
        let root = col().w(wide).padding(12.).gap(16.).items_start();
        let root = if self.bare { root } else { root.fill(t.background) };
        p.root_container(root)
            .header_container(header)
            .months_container(row().gap(16.).items_start())
            .render_month_container(|_, _| col().gap(16.))
            .render_heading(move |_| heads.borrow_mut().pop_front().unwrap_or_else(row))
            .render_grid_container(|_| col())
            .render_weekdays_row(move |_| if numbers { row().child(el().w(cell)) } else { row() })
            .render_weekday(move |w| {
                let name: String = w.weekday.short_name().chars().take(2).collect();
                row().w(cell).justify_center().child(text(name).font(small).color(t.muted_foreground)).a11y_hidden()
            })
            .render_week_row(move |_| {
                let i = week_at.replace(week_at.get() + 1);
                let Some(&(start, used)) = all.get(i) else { return row().hidden(true) };
                let mut e = row().mt(8.).hidden(!used);
                if numbers {
                    let n = text(week_number(start).to_string()).font(small).color(t.muted_foreground);
                    e = e.child(row().w(cell).h(high).center().child(n).a11y_hidden());
                }
                e
            })
            .render_nav(move |n| {
                let (i, over) = match n.action {
                    head::CalendarNavAction::PrevMonth => (&lucide::CHEVRON_LEFT, t.accent),
                    _ => (&lucide::CHEVRON_RIGHT, t.accent),
                };
                let over = if t.dark { over.alpha(0.5) } else { over };
                let e = row().w(cell).h(cell).center().radius(radius::MD).hover_fill(over)
                    .child(glyph(i, 16., t.foreground).mirror_in_rtl());
                let e = eased(focus_ring(e, &t));
                if n.active { e } else { e.opacity(0.5) }
            })
            .render_empty_cell(move || {
                let d = strays.borrow_mut().pop_front();
                let e = row().w(cell).h(high).center();
                match d.filter(|_| !hide) {
                    Some(d) => e.child(
                        text(d.day().to_string()).font(text_sm(weight::REGULAR)).color(t.muted_foreground),
                    ),
                    None => e,
                }
            })
            .render_day(move |d| {
                use head::RangeRole as Role;
                let date = d.day.date;
                let outside = !d.day.in_month;
                let cell_el = row().w(cell).h(high);
                if outside && hide {
                    return cell_el;
                }
                let role = match mode {
                    Mode::Range if d.range_preview && anchor == Some(date) => Role::Single,
                    Mode::Range if d.range_preview => Role::None,
                    Mode::Range => d.range_role,
                    _ if dates.contains(&date) => Role::Single,
                    _ => Role::None,
                };
                let strong = matches!(role, Role::Single | Role::Start | Role::End);
                let (first, last) = (d.column_index == 1, d.column_index == 7);
                let r = radius::MD;
                // Accent runs behind a range and rounds off at the ends of it and of each week.
                let (round_l, round_r) = match role {
                    Role::Start => (true, last),
                    Role::End => (first, true),
                    Role::Middle => (first, last),
                    _ => (true, true),
                };
                let (l, rr) = (if round_l { r } else { 0. }, if round_r { r } else { 0. });
                let band = matches!(role, Role::Start | Role::End | Role::Middle);
                let lit = d.today && role == Role::None;
                let mut cell_el = cell_el.corners([l, rr, rr, l]);
                if band || lit {
                    cell_el = cell_el.fill(t.accent);
                }
                let ink = match role {
                    _ if strong => t.primary_foreground,
                    Role::Middle => t.accent_foreground,
                    _ if outside || (d.day_disabled && !lit) => t.muted_foreground,
                    _ if d.today => t.accent_foreground,
                    _ => t.foreground,
                };
                let mut inner = col().w_full().h_full().center().gap(2.).radius(r)
                    .child(text(date.day().to_string()).font(font(14., 14., weight::REGULAR)).color(ink));
                if let Some(s) = detail.as_ref().and_then(|f| f(date)).filter(|_| !outside) {
                    inner = inner.child(text(s).font(font(12., 12., weight::REGULAR)).color(ink.alpha(0.7)));
                }
                if strong {
                    inner = inner.fill(t.primary);
                } else if !d.day_disabled {
                    let over = if t.dark { t.accent.alpha(0.5) } else { t.accent };
                    inner = inner.fill(t.accent.alpha(0.)).group_fill(over).group_motion(EASE, EASE);
                }
                if d.day_disabled {
                    inner = inner.opacity(0.5);
                }
                cell_el.hover_group_pointer().child(focus_ring(inner.border(1., t.ring.alpha(0.)), &t))
            })
            .build()
    }
}

/// "January 1st, 2027".
pub fn long_date(d: DateValue) -> String {
    let n = d.day();
    let end = match (n % 10, n / 10) {
        (_, 1) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{} {n}{end}, {}", DateValue::month_name(d.month()), d.year())
}
/// "Jan 01, 2027".
pub fn short_date(d: DateValue) -> String {
    format!("{} {:02}, {}", DateValue::month_short_name(d.month()), d.day(), d.year())
}
pub struct DatePicker<S> {
    calendar: Calendar<S>,
    placeholder: String,
    width: f32,
    disabled: bool,
}
/// A button that opens `calendar` below it and shows the choice.
pub fn date_picker<S: 'static>(calendar: Calendar<S>) -> DatePicker<S> {
    let width = if calendar.state.mode == Mode::Range { 260. } else { 212. };
    DatePicker { calendar, placeholder: "Pick a date".into(), width, disabled: false }
}
impl<S: 'static> DatePicker<S> {
    pub fn placeholder(mut self, s: impl Into<String>) -> Self {
        self.placeholder = s.into();
        self
    }
    pub fn width(mut self, w: f32) -> Self {
        self.width = w;
        self
    }
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }
    pub fn build(self, layer: &mut Vec<El>, t: &Theme) -> El {
        let mut cal = self.calendar;
        let (key, st, of) = (format!("{}-popover", cal.key), cal.state.clone(), cal.of.clone());
        let ranged = st.mode == Mode::Range;
        let shown = match st.mode {
            Mode::Single => st.selected().map(long_date),
            Mode::Range => st.selected_range().map(|r| format!("{} - {}", short_date(r.start), short_date(r.end))),
            Mode::Multiple if st.dates.is_empty() => None,
            Mode::Multiple => Some(format!("{} dates", st.dates.len())),
        };
        let ink = if shown.is_some() || ranged { t.foreground } else { t.muted_foreground };
        let words = text(shown.unwrap_or(self.placeholder)).font(text_sm(weight::REGULAR)).color(ink).truncate();
        let mark = |i| glyph(i, 16., ink);
        let face = button(format!("{}-date", cal.key), "").variant(Variant::Outline).size(Size::Default).build(t);
        let face = face.w(self.width).gap(8.).px(if ranged { 10. } else { 12. });
        let face = if ranged {
            face.justify_start().child(mark(&lucide::CALENDAR)).child(words.shrink())
        } else {
            face.justify_between().child(words.shrink()).child(mark(&lucide::CHEVRON_DOWN))
        };
        let toggle = of.clone();
        let face = if self.disabled { face.opacity(0.5) } else { face };
        let trigger = head::Button::new(face).label("Choose a date").disabled(self.disabled)
            .on_press(move |s: &mut S, _: &mut Tx| toggle(s).open ^= true).build();
        let mut inside = vec![];
        cal.bare = true;
        if st.mode == Mode::Single {
            // One date is the whole choice, so it closes.
            let (then, close) = (cal.change.take(), of.clone());
            cal.change = Some(Rc::new(move |s: &mut S, tx: &mut Tx| {
                close(s).open = false;
                if let Some(f) = &then {
                    f(s, tx);
                }
            }));
        }
        let open = st.open && !self.disabled;
        let body = if open { cal.build(&mut inside, t) } else { col() };
        let surface = shadow_md(col().radius(radius::MD).fill(t.popover).border(1., t.border)).child(body);
        let trigger = head::Popover::new(key)
            .trigger(trigger)
            .content(surface)
            .open(open)
            .gap(4.)
            .placement(head::Placement::BottomStart)
            .label("Calendar")
            .wrap_anchored(|e| popped(e, Side::Bottom, 0.15))
            .on_close_tx(move |s: &mut S, _| of(s).open = false)
            .build(layer);
        layer.extend(inside);
        trigger.self_start()
    }
}

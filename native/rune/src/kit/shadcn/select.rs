//! A button that shows one choice and opens the others.
use super::dropdown_menu::setter;
use super::menu::{PAD, grown, landing, panel, plain_scroll, separator_line};
use super::*;
use rune::{Align, BoolHandler, Key, KeyHandler, StateAccess, Tx, TxHandler, col, row, text};
use rune_headless as head;
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Size {
    Sm,
    #[default]
    Default,
}
pub struct Choice {
    id: String,
    label: String,
    lead: Option<El>,
    disabled: bool,
}
/// One choice of a select.
pub fn choice(id: impl Into<String>, label: impl Into<String>) -> Choice {
    Choice { id: id.into(), label: label.into(), lead: None, disabled: false }
}
impl Choice {
    /// Before the label, here and in the closed select. For an app icon or a [`glyph`].
    pub fn lead(mut self, e: El) -> Self {
        self.lead = Some(e);
        self
    }
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }
}
/// What stands above the choices that follow it.
#[derive(Clone, Default)]
struct Group {
    label: Option<String>,
    line: bool,
}
pub struct Select {
    key: String,
    name: String,
    placeholder: String,
    value: Option<String>,
    choices: Vec<(Choice, usize)>,
    groups: Vec<Group>,
    size: Size,
    width: Option<f32>,
    popper: bool,
    side: Side,
    align: Align,
    max_h: f32,
    open: bool,
    disabled: bool,
    invalid: bool,
    changed: Option<BoolHandler>,
    pick: Option<head::StrHandler>,
}
/// `key` must be unique in the window, `name` is what screen readers say.
pub fn select(key: impl Into<String>, name: impl Into<String>) -> Select {
    Select {
        key: key.into(),
        name: name.into(),
        placeholder: String::new(),
        value: None,
        choices: vec![],
        groups: vec![Group::default()],
        size: Size::Default,
        width: None,
        popper: false,
        side: Side::Bottom,
        align: Align::Start,
        max_h: f32::INFINITY,
        open: false,
        disabled: false,
        invalid: false,
        changed: None,
        pick: None,
    }
}
impl Select {
    pub fn placeholder(mut self, text: impl Into<String>) -> Self {
        self.placeholder = text.into();
        self
    }
    /// The id of the current choice.
    pub fn value(mut self, id: Option<&str>) -> Self {
        self.value = id.map(str::to_owned);
        self
    }
    pub fn choice(mut self, c: Choice) -> Self {
        self.choices.push((c, self.groups.len() - 1));
        self
    }
    pub fn choices(mut self, all: impl IntoIterator<Item = Choice>) -> Self {
        for c in all {
            self = self.choice(c);
        }
        self
    }
    /// A heading for the choices that follow.
    pub fn group(mut self, label: impl Into<String>) -> Self {
        let last = self.groups.len() - 1;
        let line = self.groups[last].line && self.choices.last().is_none_or(|c| c.1 != last);
        self.groups.push(Group { label: Some(label.into()), line });
        self
    }
    /// A line above the next group or choice.
    pub fn separator(mut self) -> Self {
        self.groups.push(Group { label: None, line: true });
        self
    }
    pub fn size(mut self, s: Size) -> Self {
        self.size = s;
        self
    }
    /// Fits its text unless this sets a width.
    pub fn width(mut self, w: f32) -> Self {
        self.width = Some(w);
        self
    }
    /// Opens below the button instead of over it.
    pub fn popper(mut self, side: Side, align: Align) -> Self {
        (self.popper, self.side, self.align) = (true, side, align);
        self
    }
    /// Scrolls past this height. It never grows past the window.
    pub fn max_height(mut self, h: f32) -> Self {
        self.max_h = h;
        self
    }
    pub fn open(mut self, on: bool) -> Self {
        self.open = on;
        self
    }
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }
    pub fn invalid(mut self, on: bool) -> Self {
        self.invalid = on;
        self
    }
    pub fn on_open_change<S: 'static>(mut self, f: impl Fn(&mut S, bool, &mut Tx) + 'static) -> Self {
        self.changed = Some(BoolHandler::from_erased(move |s, on, tx| f(s.downcast::<S>(), on, tx)));
        self
    }
    /// Gets the id of the choice. The select closes by itself.
    pub fn on_change<S: 'static>(mut self, f: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self {
        self.pick = Some(Rc::new(move |s: StateAccess<'_>, id: &str, tx: &mut Tx| f(s.downcast::<S>(), id, tx)));
        self
    }
    /// The button. The open list goes on `layer`.
    pub fn build(self, t: &Theme, layer: &mut Vec<El>) -> El {
        let t = *t;
        let set = setter(None, self.changed);
        let open = self.open && !self.disabled;
        let trigger_key = head::trigger_key(&self.key);
        let from = rune::memo::window_layout(&trigger_key);
        let h = if self.size == Size::Sm { 32. } else { 36. };

        let now = self.choices.iter().find(|c| Some(&c.0.id) == self.value.as_ref());
        let shown = row().center_y().gap(8.).shrink().children(now.and_then(|c| c.0.lead.clone()));
        let words = match now {
            Some(c) => text(c.0.label.clone()).color(t.foreground),
            None => text(self.placeholder.clone()).color(t.muted_foreground),
        };
        let shown = shown.child(words.font(text_sm(weight::REGULAR)).truncate().shrink()).a11y_hidden();
        let arrow = glyph(&lucide::CHEVRON_DOWN, 16., t.muted_foreground).opacity(0.5);
        let mut trigger = row().center_y().justify_between().gap(8.).h(h).pl(13.).pr(13.).radius(radius::MD);
        trigger = match self.width {
            Some(w) => trigger.w(w),
            None => trigger.w_fit(),
        };
        trigger = shadow_xs(trigger.border(1., t.input)).child(shown).child(arrow);
        // Light is see-through in CSS, where a shadow never shows inside its box.
        trigger = match t.dark {
            true => trigger.fill(t.input.alpha(0.045)).hover_fill(t.input.alpha(0.075)),
            false => trigger.fill(t.background),
        };
        trigger = focus_ring(trigger, &t);
        if self.invalid {
            trigger = invalid_ring(trigger, &t);
        }
        if self.disabled {
            trigger = trigger.opacity(0.5);
        }

        // Where the choices are, as if nothing scrolled.
        let mut tall = PAD;
        let mut middle = None;
        let mut group = 0;
        for (c, g) in &self.choices {
            if *g != group {
                group = *g;
                let head = &self.groups[group];
                tall += if head.line { 9. } else { 0. } + if head.label.is_some() { 28. } else { 0. };
            }
            let here = self.value.as_ref() == Some(&c.id);
            if here || (middle.is_none() && !c.disabled && now.is_none()) {
                middle = Some(tall + 16.);
            }
            tall += 32.;
        }
        tall += PAD;
        let (window, y) = (rune::memo::window_size().map_or(f32::INFINITY, |s| s.1), from.map_or(0., |r| r[1]));
        let side = if self.popper { landing(self.side, from, tall, 4.) } else { Side::Bottom };
        let (place, gap, room, start) = if self.popper {
            let room = if side == Side::Top { y - 14. } else { window - y - h - 14. };
            (head::Placement::from_parts(self.side, self.align), 4., room, 0.)
        } else {
            // The current choice lies exactly over the button's text. Rows that don't fit in
            // the window above and below it scroll. Five always fit.
            let (button, choice) = (y + h / 2., middle.unwrap_or(PAD + 16.));
            let above = (button - 10.).max(0.);
            let start = (choice - above).max(0.);
            let high = (choice - start + window - 10. - button).min(tall - start).max(tall.min(170.));
            let top = (button - choice + start).min(window - 10. - high).max(10.);
            // The button that scrolls up covers the first 24 points.
            (head::Placement::BottomStart, top - y - h, high, if start > 0. { start + 24. } else { 0. })
        };
        let max_h = self.max_h.min(room.max(96.));
        let wide = self.width.or(from.map(|r| r[2])).unwrap_or(0.).max(128.);

        let mut floating = head::FloatingPlacement::new(place).gap(gap).margin(10.);
        if !self.popper {
            floating = floating.flip(false).flip_align(false).fit(false);
        }
        let leads: HashMap<String, El> =
            self.choices.iter().filter_map(|c| Some((c.0.id.clone(), c.0.lead.clone()?))).collect();
        let groups = self.groups;
        let list_key = head::content_key(&self.key);
        let (toggle, closer, keys, picked) = (set.clone(), set.clone(), set.clone(), set);
        let pick = self.pick;
        let (popper, align) = (self.popper, self.align);
        let scrolls = tall > max_h;
        let options = self.choices.iter().map(|(c, g)| {
            let o = head::SelectOption::new(&c.id, &c.label).disabled(c.disabled);
            // Every group needs a name to get its header drawn, even one that is only a line.
            if *g == 0 { o } else { o.group(g.to_string()) }
        });
        let mut made = head::Select::new(&self.key)
            .label(self.name)
            .placeholder(self.placeholder)
            .options(options)
            .current(self.value.as_deref())
            .disabled(self.disabled)
            .open(open)
            .press_on_return(true)
            .floating(floating)
            .trigger(trigger)
            .surface(shadow_md(panel(&t)).min_w(wide).max_h(max_h))
            .rows_container(col().items_stretch().padding(PAD))
            .on_toggle_handler(TxHandler::from_erased(move |s, tx| toggle.call(s, !open, tx)))
            .on_close_handler(TxHandler::from_erased(move |s, tx| closer.call(s, false, tx)))
            .on_choose_handler(Rc::new(move |mut s, id, tx| {
                if let Some(f) = &pick {
                    f(s.reborrow(), id, tx);
                }
                picked.call(s, false, tx);
            }))
            .render_group(move |_, g| {
                let g = g.parse::<usize>().ok().and_then(|g| groups.get(g).cloned()).unwrap_or_default();
                let line = g.line.then(|| separator_line(&t));
                let label = g.label.map(|l| {
                    let l = text(l).font(text_xs(weight::REGULAR)).color(t.muted_foreground);
                    row().px(8.).py(6.).child(l)
                });
                col().items_stretch().children(line).children(label)
            })
            .render_option(move |o| {
                choice_row(leads.get(o.id).cloned(), o.label, o.selected, o.disabled, true, &t)
            })
            .wrap_anchored(move |e| {
                if popper {
                    return grown(e, side, align, 0.15);
                }
                let mut open = Transition::scale_anchor(0.95, Vec2::new(0.5, 0.5));
                open.insertion.offset = Vec2::ZERO;
                e.transition(open).transition_motion(pop_curve(0.15), pop_curve(0.15))
            });
        if scrolls {
            made = made.wrap_rows(move |rows| scroller(&list_key, rows, start, &t));
        } else {
            made = made.wrap_rows(|rows| rows);
        }
        made.build(layer).press_on_down().chain_on_key_handler(KeyHandler::from_erased(move |s, ev, tx| {
            let arrow = matches!(ev.key, Key::Up | Key::Down) && ev.mods == rune::Mods::default();
            if arrow && !open {
                keys.call(s, true, tx);
            }
            arrow
        }))
    }
}
/// `gap-2 rounded-sm py-1.5 pr-8 pl-2 text-sm`, with the check at the end.
pub(super) fn choice_row(
    lead: Option<El>, label: &str, on: bool, disabled: bool, focuses: bool, t: &Theme,
) -> El {
    let words = text(label.to_owned()).font(text_sm(weight::REGULAR)).color(t.popover_foreground);
    let mut e = row()
        .center_y()
        .gap(8.)
        .radius(radius::SM)
        .pl(8.)
        .pr(32.)
        .py(6.)
        .hover_group()
        .children(lead.map(|l| l.a11y_hidden()))
        .child(words.group_color(t.accent_foreground).truncate().shrink().a11y_hidden());
    if focuses {
        e = e.focus_highlight(t.accent);
    }
    if on {
        let check = glyph(&lucide::CHECK, 16., t.muted_foreground);
        e = e.child(row().size(14., 14.).center().child(check).pin(None, Some(9.), Some(8.), None));
    }
    if disabled { e.opacity(0.5) } else { e }
}

/// How many points of each long list are hidden above and below.
#[derive(Default)]
struct Hidden(HashMap<String, [f32; 2]>);
/// Rows that scroll, with a button at each end that has more. `start` is where they begin.
fn scroller(key: &str, rows: El, start: f32, t: &Theme) -> El {
    let hidden = rune::runtime_slot(Hidden::default, None);
    let [above, below] = hidden.borrow().0.get(key).copied().unwrap_or([start, 1.]).map(|far| far > 0.5);
    let view = format!("{key}-rows");
    let name = key.to_owned();
    let (gone, far) = ((hidden.clone(), key.to_owned()), hidden.clone());
    let list = col()
        .key(view.clone())
        .w_full()
        .shrink()
        .min_h(0.)
        .scroll(plain_scroll())
        .scroll_margin(PAD)
        .child(rows)
        .on_mount_any({
            let view = view.clone();
            move |tx| {
                if start > 0. {
                    tx.scroll_to_instant(view.clone(), 0., start);
                }
            }
        })
        .on_scroll_offset_handler(move |_, p, tx| {
            let now = [p.offset[1], p.max[1] - p.offset[1]];
            let was = hidden.borrow_mut().0.insert(name.clone(), now);
            if was.is_some_and(|was| was.map(|far| far > 0.5) == now.map(|far| far > 0.5)) {
                tx.live_only();
            }
        })
        .on_unmount_any(move |_| {
            gone.0.borrow_mut().0.remove(&gone.1);
        });
    let end = |id: &str, icon, up: bool| {
        let (far, list, view) = (far.clone(), key.to_owned(), view.clone());
        row()
            .key(format!("{key}-{id}"))
            .w_full()
            .center()
            .py(4.)
            .child(glyph(icon, 16., t.muted_foreground))
            .a11y_hidden()
            .preserve_focus_on_press(true)
            .on_hover_change_any(move |inside, tx| {
                tx.live_only();
                if !inside {
                    return tx.stop_scroll(view.clone());
                }
                // Radix moves one row every 50 ms.
                let [above, below] = far.borrow().0.get(&list).copied().unwrap_or_default();
                let (to, left) = if up { (0., above) } else { (above + below, below) };
                let glide = Curve::linear(left / 640.);
                tx.scroll_to_glide(view.clone(), 0., to, rune::ScrollGlide::new().curve(glide).pre_jump(false));
            })
    };
    let up = above.then(|| end("up", &lucide::CHEVRON_UP, true));
    let down = below.then(|| end("down", &lucide::CHEVRON_DOWN, false));
    col().w_full().shrink().min_h(0.).items_stretch().children(up).child(list).children(down)
}

#[cfg(test)]
mod tests {
    use super::super::menu::bench::*;
    use super::*;

    #[derive(Default)]
    struct App {
        open: bool,
        value: Option<String>,
    }
    fn view(a: &App, _: &mut rune::Cx<App>) -> El {
        let mut layer = vec![];
        let e = select("s", "Number")
            .size(Size::Sm)
            .value(a.value.as_deref())
            .choices((1..=40).map(|n| choice(n.to_string(), n.to_string()).disabled(n == 2)))
            .open(a.open)
            .on_open_change(|a: &mut App, on, _| a.open = on)
            .on_change(|a: &mut App, id, _| a.value = Some(id.into()))
            .build(&Theme::new(false), &mut layer);
        head::root(col().pt(284.).pl(20.).items_start().size(800., 600.).child(e), layer)
    }
    #[test]
    fn picks_with_keys_and_shows_the_choice_over_the_button() {
        let mut w = window(App::default(), view);
        press(&mut w, &[Key::Tab, Key::Enter]);
        assert_eq!(focused(&w), "s-option-1");
        press(&mut w, &[Key::Down, Key::Enter]);
        assert_eq!((w.state.value.as_deref(), w.state.open), (Some("3"), false));
        assert_eq!(focused(&w), "s-trigger");
        press(&mut w, &[Key::Down]);
        assert_eq!(focused(&w), "s-option-3");
        assert_eq!(middle(&w, "s-option-3")[1], middle(&w, "s-trigger")[1]);
        // A long list keeps inside the window, and its buttons show what is hidden.
        assert!(place(&w, "s-content-down").is_some() && place(&w, "s-content-up").is_none());
        press(&mut w, &[Key::End]);
        assert!(place(&w, "s-content-down").is_none() && place(&w, "s-content-up").is_some());
        press(&mut w, &[Key::Enter, Key::Down]);
        assert_eq!(w.state.value.as_deref(), Some("40"));
        assert_eq!(middle(&w, "s-option-40")[1], middle(&w, "s-trigger")[1]);
        press(&mut w, &[Key::Escape]);
        assert_eq!((w.state.value.as_deref(), w.state.open), (Some("40"), false));
        assert_eq!(focused(&w), "s-trigger");
    }
}

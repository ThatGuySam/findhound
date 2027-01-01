//! shadcn's Combobox: a field that filters a list while typing. One value or many, shown as
//! chips, or a button that opens the list with a search field on top.
use super::command::{Filter, Go, Group, ListStyle, Picks, find, notice, pick_list, stop};
use super::input::{Shell, shell};
use super::*;
use gpui::{
    AnyElement, App, ElementId, Entity, Focusable, IntoElement, MouseButton, Pixels, RenderOnce,
    Role, SharedString, Window, div, prelude::*, px,
};
use gpui_base::input as base;
use std::rc::Rc;

/// One value of a [`combobox`], with everything a [`CommandItem`] can show.
pub struct ComboboxItem<T> {
    value: T,
    label: SharedString,
    item: CommandItem,
}
pub fn combobox_item<T>(value: T, label: impl Into<SharedString>) -> ComboboxItem<T> {
    let label = label.into();
    ComboboxItem {
        value,
        item: command_item(label.clone()),
        label,
    }
}
impl<T> ComboboxItem<T> {
    /// Other words that find it.
    pub fn keywords<S: Into<SharedString>>(mut self, words: impl IntoIterator<Item = S>) -> Self {
        self.item = self.item.keywords(words);
        self
    }
    pub fn icon(mut self, icon: Icon) -> Self {
        self.item = self.item.icon(icon);
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.item = self.item.disabled(disabled);
        self
    }
    /// Draws the row instead of the label. It is told whether the row is highlighted.
    pub fn content<E: IntoElement>(
        mut self,
        draw: impl FnOnce(bool, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.item = self.item.content(draw);
        self
    }
}

type Change<T> = Rc<dyn Fn(&[T], &mut Window, &mut App)>;

#[derive(Clone, Copy, PartialEq)]
enum Form {
    Field,
    Chips,
    Button,
}

#[derive(IntoElement)]
pub struct Combobox<T: Clone + PartialEq + 'static> {
    id: ElementId,
    form: Form,
    values: Vec<T>,
    groups: Vec<(Option<SharedString>, Vec<ComboboxItem<T>>, bool)>,
    line: bool,
    placeholder: SharedString,
    search: SharedString,
    empty: SharedString,
    name: Option<SharedString>,
    width: Option<Pixels>,
    clear: bool,
    eager: bool,
    disabled: bool,
    invalid: bool,
    start: Option<Addon>,
    change: Option<Change<T>>,
}

/// As wide as its parent, or as [`Combobox::width`].
pub fn combobox<T: Clone + PartialEq + 'static>(id: impl Into<ElementId>) -> Combobox<T> {
    Combobox {
        id: id.into(),
        form: Form::Field,
        values: vec![],
        groups: vec![],
        line: false,
        placeholder: SharedString::default(),
        search: "Search".into(),
        empty: "No items found.".into(),
        name: None,
        width: None,
        clear: false,
        eager: false,
        disabled: false,
        invalid: false,
        start: None,
        change: None,
    }
}

impl<T: Clone + PartialEq + 'static> Combobox<T> {
    pub fn value(mut self, value: Option<T>) -> Self {
        self.values = value.into_iter().collect();
        self
    }
    /// After a choice, or with None when the text was cleared.
    pub fn on_change(mut self, run: impl Fn(Option<&T>, &mut Window, &mut App) + 'static) -> Self {
        self.change = Some(Rc::new(move |values, window, cx| {
            run(values.first(), window, cx)
        }));
        self
    }
    /// Takes any number of values, and shows them as chips in the field.
    pub fn many(
        mut self,
        values: impl IntoIterator<Item = T>,
        run: impl Fn(&[T], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.form = Form::Chips;
        self.values = values.into_iter().collect();
        self.change = Some(Rc::new(run));
        self
    }
    /// A button instead of a field. The field is then in the popup.
    pub fn button(mut self) -> Self {
        self.form = Form::Button;
        self
    }
    /// Items without a heading.
    pub fn items(mut self, items: impl IntoIterator<Item = ComboboxItem<T>>) -> Self {
        let line = std::mem::take(&mut self.line);
        self.groups.push((None, items.into_iter().collect(), line));
        self
    }
    pub fn group(
        mut self,
        heading: impl Into<SharedString>,
        items: impl IntoIterator<Item = ComboboxItem<T>>,
    ) -> Self {
        let line = std::mem::take(&mut self.line);
        let items = items.into_iter().collect();
        self.groups.push((Some(heading.into()), items, line));
        self
    }
    /// A line before the next group. It is gone during a search.
    pub fn separator(mut self) -> Self {
        self.line = true;
        self
    }
    pub fn placeholder(mut self, text: impl Into<SharedString>) -> Self {
        self.placeholder = text.into();
        self
    }
    /// The placeholder of the field in the popup of a [`Combobox::button`].
    pub fn search_placeholder(mut self, text: impl Into<SharedString>) -> Self {
        self.search = text.into();
        self
    }
    /// What to say when nothing matches.
    pub fn empty(mut self, text: impl Into<SharedString>) -> Self {
        self.empty = text.into();
        self
    }
    /// What screen readers call it.
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }
    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }
    /// A cross that empties it, instead of the arrow once something is chosen.
    pub fn clearable(mut self) -> Self {
        self.clear = true;
        self
    }
    /// Highlights the first match at once, so that Return takes it.
    pub fn auto_highlight(mut self) -> Self {
        self.eager = true;
        self
    }
    /// In front of the text, such as an icon.
    pub fn start(mut self, addon: Addon) -> Self {
        self.start = Some(addon);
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

#[derive(Default)]
struct Combo {
    open: bool,
    /// The text is a search now, and not the name of the chosen value.
    edited: bool,
    /// What was last put into the field, and whether that has to happen again.
    written: SharedString,
    stale: bool,
    /// What the list was last narrowed down to, which it keeps while it fades out.
    query: String,
    /// The chip that the arrow keys are on.
    chip: Option<usize>,
}

impl<T: Clone + PartialEq + 'static> RenderOnce for Combobox<T> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme().clone();
        let (swift, c) = (t.swift(), t.color.clone());
        let id = self.id.clone();
        let key =
            |name: String| ElementId::NamedChild(std::sync::Arc::new(id.clone()), name.into());
        let combo = window.use_keyed_state(key("combo".into()), cx, |_, _| Combo::default());
        let picks = window.use_keyed_state(key("picks".into()), cx, Picks::new);
        let text = picks.read(cx).input.clone();
        let form = self.form;
        let change = self.change.unwrap_or_else(|| Rc::new(|_, _, _| ()));
        let values = Rc::new(self.values);

        // Every item tells its value to `choose`, which the keys and the pointer share.
        let mut chosen: Vec<(T, SharedString)> = vec![];
        let mut chosen_ix = None;
        let mut names = vec![];
        let (mut count, mut first) = (0, None);
        let groups: Vec<_> = (self.groups.into_iter())
            .map(|(heading, items, line)| {
                let items = items.into_iter().map(|entry| {
                    let on = values.contains(&entry.value);
                    names.push((entry.value.clone(), entry.label.clone()));
                    if on && chosen_ix.is_none() {
                        chosen_ix = Some(count);
                    }
                    count += 1;
                    let (combo, text) = (combo.clone(), text.clone());
                    let (change, values, value) = (change.clone(), values.clone(), entry.value);
                    let mut item = entry.item.on_select(move |window, cx| {
                        let stays = form == Form::Chips;
                        combo.update(cx, |combo, cx| {
                            combo.open = stays;
                            combo.edited = false;
                            combo.stale = true;
                            cx.notify()
                        });
                        if stays {
                            let mut all = (*values).clone();
                            match all.iter().position(|v| *v == value) {
                                Some(at) => drop(all.remove(at)),
                                None => all.push(value.clone()),
                            }
                            text.update(cx, |text, cx| text.set_value("", window, cx));
                            change(&all, window, cx)
                        } else if !on {
                            change(std::slice::from_ref(&value), window, cx)
                        }
                    });
                    item.checked = on;
                    if first.is_none() && !item.disabled {
                        first = Some(count - 1);
                    }
                    item
                });
                Group {
                    heading,
                    items: items.collect(),
                    line,
                }
            })
            .collect();
        // In the order they were chosen.
        for value in values.iter() {
            if let Some(name) = names.iter().find(|(v, _)| v == value) {
                chosen.push(name.clone())
            }
        }
        let label = chosen.first().map(|(_, label)| label.clone());

        let focused = text.focus_handle(cx).is_focused(window);
        let (mut open, edited, chip) = {
            let now = combo.read(cx);
            (now.open, now.edited, now.chip)
        };
        if open && form != Form::Button && !focused && window.is_window_active() {
            // Tab and clicks elsewhere leave the field, and the list goes with it.
            open = false;
            combo.update(cx, |combo, _| {
                combo.open = false;
                combo.edited = false;
                combo.stale = true;
            });
        }
        let own_text = match form {
            Form::Field => label.clone().unwrap_or_default(),
            _ => SharedString::default(),
        };
        // Only when something changed. A letter that was just typed is not a mistake.
        let (stale, written) = {
            let now = combo.read(cx);
            (now.stale, now.written.clone())
        };
        if !combo.read(cx).edited && (stale || written != own_text) {
            combo.update(cx, |combo, _| {
                combo.stale = false;
                combo.written = own_text.clone();
            });
            if text.read(cx).value() != own_text {
                let new = own_text.clone();
                text.update(cx, |text, cx| text.set_value(new, window, cx));
            }
        }
        let query = match form {
            _ if !open => combo.read(cx).query.clone(),
            Form::Field if !edited => String::new(),
            _ => text.read(cx).value().to_string(),
        };
        combo.update(cx, |combo, _| combo.query = query.clone());
        let found = find(groups, &query, Filter::Contains);
        let eager = self.eager || form == Form::Button;
        picks.update(cx, |picks, _| {
            picks.follow(&query, &found.stops, eager && open)
        });

        let show: Rc<dyn Fn(bool, &mut Window, &mut App)> = {
            let (combo, picks) = (combo.clone(), picks.clone());
            Rc::new(move |to, _, cx| {
                if combo.read(cx).open == to {
                    return;
                }
                if to {
                    picks.update(cx, |picks, _| picks.start(chosen_ix));
                }
                combo.update(cx, |combo, cx| {
                    combo.open = to;
                    combo.edited &= to;
                    combo.stale |= !to;
                    combo.chip = None;
                    cx.notify()
                })
            })
        };

        let remove: Rc<dyn Fn(usize, &mut Window, &mut App)> = {
            let (values, change) = (values.clone(), change.clone());
            Rc::new(move |ix, window, cx| {
                let mut all = (*values).clone();
                if ix < all.len() {
                    all.remove(ix);
                    change(&all, window, cx)
                }
            })
        };

        let typed = {
            let (combo, show, change) = (combo.clone(), show.clone(), change.clone());
            let (own, had) = (own_text.clone(), !values.is_empty());
            move |new: &str, window: &mut Window, cx: &mut App| {
                // The text also changes when a value is chosen.
                if form == Form::Field && new == &*own && !combo.read(cx).edited {
                    return;
                }
                if form == Form::Chips && new.is_empty() && !combo.read(cx).edited {
                    return combo.update(cx, |_, cx| cx.notify());
                }
                show(true, window, cx);
                combo.update(cx, |combo, cx| {
                    combo.edited = true;
                    combo.chip = None;
                    cx.notify()
                });
                if form == Form::Field && new.is_empty() && had {
                    change(&[], window, cx)
                }
            }
        };
        let keys = {
            let (combo, show, picks) = (combo.clone(), show.clone(), picks.clone());
            let (stops, remove) = (found.stops.clone(), remove.clone());
            let chips = chosen.len();
            move |key: InputKey, window: &mut Window, cx: &mut App| {
                let open = combo.read(cx).open;
                let go = match key {
                    InputKey::Down => Go::Next,
                    InputKey::Up => Go::Before,
                    InputKey::PageDown if open => Go::Far(8),
                    InputKey::PageUp if open => Go::Far(-8),
                    InputKey::Top if open => Go::First,
                    InputKey::Bottom if open => Go::Last,
                    InputKey::Enter { .. } if open => {
                        let run = stop(&stops, picks.read(cx).active).and_then(|s| s.run.clone());
                        match run {
                            Some(run) => run(window, cx),
                            None => show(false, window, cx),
                        }
                        return true;
                    }
                    InputKey::Escape if open => {
                        show(false, window, cx);
                        return true;
                    }
                    InputKey::Backspace if form == Form::Chips && chips > 0 => {
                        let at = combo.read(cx).chip.unwrap_or(chips - 1).min(chips - 1);
                        remove(at, window, cx);
                        combo.update(cx, |combo, cx| {
                            combo.chip = combo.chip.and_then(|_| at.checked_sub(1));
                            cx.notify()
                        });
                        return true;
                    }
                    _ => return false,
                };
                if !open {
                    show(true, window, cx);
                    picks.update(cx, |picks, _| picks.start(chosen_ix.or(first)));
                    return true;
                }
                picks.update(cx, |picks, cx| {
                    picks.go(go, &stops, true);
                    cx.notify()
                });
                true
            }
        };
        let field = input("text")
            .state(&text)
            .role(Role::EditableComboBox)
            .disabled(self.disabled)
            .invalid(self.invalid)
            .on_change(typed)
            .on_key(keys);
        let field = match &self.name {
            Some(name) => field.name(name.clone()),
            None => field,
        };

        let toggle = {
            let (show, combo, text) = (show.clone(), combo.clone(), text.clone());
            move |window: &mut Window, cx: &mut App| {
                let to = !combo.read(cx).open;
                text.update(cx, |text, cx| text.focus(window, cx));
                show(to, window, cx)
            }
        };
        let clear_it = {
            let (combo, text, change) = (combo.clone(), text.clone(), change.clone());
            move |window: &mut Window, cx: &mut App| {
                combo.update(cx, |combo, _| combo.edited = false);
                text.update(cx, |text, cx| {
                    text.set_value("", window, cx);
                    text.focus(window, cx)
                });
                change(&[], window, cx)
            }
        };
        let cross = self.clear && !chosen.is_empty();
        let disabled = self.disabled;
        // The arrow or the cross at the end.
        let end = if cross {
            let cross = input_group_button("clear", ButtonSize::IconXs, cx)
                .icon(Icon::X)
                .name("Clear")
                .disabled(disabled)
                .on_click(move |_, window, cx| clear_it(window, cx));
            div()
                // A press on it is not one on the field, which would open the list.
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(cross)
        } else {
            let arrow = if swift {
                let side = px(18.);
                div()
                    .relative()
                    .flex()
                    .size(side)
                    .items_center()
                    .justify_center()
                    .child(plate(px(4.5)).bg(c.primary))
                    .child(Icon::ChevronDown.draw(px(13.), c.primary_foreground))
                    .into_any_element()
            } else {
                input_group_button("arrow", ButtonSize::IconXs, cx)
                    .icon(Icon::ChevronDown)
                    .name("Show list")
                    .disabled(disabled)
                    .into_any_element()
            };
            div()
                .when(!disabled, |el| {
                    el.capture_any_mouse_down(move |_, window, cx| {
                        window.prevent_default();
                        cx.stop_propagation();
                        toggle(window, cx)
                    })
                })
                .child(arrow)
        };

        let mut field = Some(field);
        let trigger = match form {
            Form::Field => {
                let field = field.take().unwrap().placeholder(self.placeholder);
                let group = input_group("group").input(field).end(addon().snug(end));
                match self.start {
                    Some(start) => group.start(start),
                    None => group,
                }
                .into_any_element()
            }
            Form::Chips => {
                let look = Shell {
                    focused,
                    invalid: self.invalid,
                    disabled,
                    ..Default::default()
                };
                let back = shell(&key("box".into()), look, window, cx);
                let (high, gap) = t.pick((px(20.), px(4.)), (px(22.), px(6.)));
                let field = field.take().unwrap().bare().height(high);
                let field = if chosen.is_empty() {
                    field.placeholder(self.placeholder)
                } else {
                    field.placeholder("")
                };
                let count = chosen.len();
                let chips = chosen.iter().enumerate().map(|(ix, (_, label))| {
                    let (remove, text) = (remove.clone(), text.clone());
                    let on = chip == Some(ix) && focused;
                    let fill = t.pick(c.primary.opacity(t.mode(0.15, 0.3)), c.muted);
                    let shape = plate(t.pick(px(5.), t.radius.sm)).bg(fill);
                    let shape = if on {
                        let (color, width) = ring(&t, false, 1.);
                        shape.ring(color, width.min(px(2.)))
                    } else {
                        shape
                    };
                    let hover = c.foreground;
                    div()
                        .id(("chip", ix))
                        .relative()
                        .flex()
                        .flex_none()
                        .items_center()
                        .h(high)
                        .pl(px(6.))
                        .text_size(t.text.xs.size)
                        .line_height(t.text.xs.line)
                        .font_weight(MEDIUM)
                        .whitespace_nowrap()
                        .role(Role::ListItem)
                        .aria_label(label.clone())
                        .child(shape)
                        .child(div().relative().child(label.clone()))
                        .child(
                            div()
                                .id("remove")
                                .relative()
                                .flex()
                                .items_center()
                                .justify_center()
                                .h(high)
                                .w(px(20.))
                                .opacity(0.5)
                                .hover(|el| el.opacity(1.))
                                .role(Role::Button)
                                .aria_label(format!("Remove {label}"))
                                .when(!disabled, |el| {
                                    el.on_mouse_down(MouseButton::Left, |_, window, cx| {
                                        window.prevent_default();
                                        cx.stop_propagation()
                                    })
                                    .on_click(
                                        move |_, window, cx| {
                                            remove(ix, window, cx);
                                            text.update(cx, |text, cx| text.focus(window, cx))
                                        },
                                    )
                                })
                                .child(Icon::X.draw(px(12.), hover)),
                        )
                });
                let chips: Vec<_> = chips.collect();
                let side = match (swift, count > 0) {
                    (true, true) => 4.,
                    (true, _) => 8.,
                    (_, true) => 7.,
                    _ => 11.,
                };
                let move_chip = |by: isize| {
                    let (combo, text) = (combo.clone(), text.clone());
                    move |cx: &mut App| {
                        let now = combo.read(cx).chip;
                        if count == 0 || text.read(cx).text().len() > 0 {
                            return;
                        }
                        let to = match (now, by) {
                            (None, ..0) => Some(count - 1),
                            (Some(at), ..0) => Some(at.saturating_sub(1)),
                            (Some(at), _) => Some(at + 1).filter(|at| *at < count),
                            _ => None,
                        };
                        combo.update(cx, |combo, cx| {
                            combo.chip = to;
                            cx.notify()
                        })
                    }
                };
                let (left, right) = (move_chip(-1), move_chip(1));
                div()
                    .id("box")
                    .relative()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .w_full()
                    .min_h(t.height.md)
                    .gap(gap)
                    .px(px(side))
                    .py(t.pick(px(4.), px(7.)))
                    .when(!disabled, |el| el.cursor_text())
                    .capture_action(move |_: &base::MoveLeft, _, cx| left(cx))
                    .capture_action(move |_: &base::MoveRight, _, cx| right(cx))
                    .child(back)
                    .children(chips)
                    .child(div().relative().flex_1().min_w(px(64.)).child(field))
                    .into_any_element()
            }
            Form::Button => {
                let focus = own_focus(key("button".into()), window, cx);
                let (touch, now) = feel(key("button".into()), Some(&focus), window, cx);
                let quick = t.quick();
                let lit = f32::from((now.ring || self.invalid && !swift) as u8);
                let amount = toward(key("button".into()), "ring", lit, quick.clone(), window, cx);
                let (ring_color, ring_width) = ring(&t, self.invalid, amount);
                let over = (now.over || open) && !disabled;
                let back = match (swift, t.dark) {
                    (true, _) if now.down => c.pressed,
                    (true, _) => c.secondary,
                    (_, true) => c.input.opacity(if over { 0.5 } else { 0.3 }),
                    _ if over => c.accent,
                    _ => c.field,
                };
                let back = toward(key("button".into()), "bg", back, quick, window, cx);
                let border = match (self.invalid, now.ring) {
                    (true, _) => c.destructive,
                    (_, true) => c.ring,
                    _ => t.pick(c.border, c.input),
                };
                let mut shape = plate(t.radius.md)
                    .bg(back)
                    .border(border)
                    .shadow(Shadow::Xs);
                if amount > 0. {
                    shape = shape.ring(ring_color, ring_width);
                }
                let (by_key, by_press) = (show.clone(), show.clone());
                let shown = label.clone().unwrap_or(self.placeholder);
                let color = if label.is_some() || swift {
                    c.foreground
                } else {
                    c.muted_foreground
                };
                div()
                    .id("button")
                    .relative()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .h(t.height.md)
                    .pl(t.pick(px(10.), px(16.)))
                    .pr(t.pick(px(6.), px(12.)))
                    .text_color(color)
                    .role(Role::ComboBox)
                    .aria_expanded(open)
                    .aria_value(shown.clone())
                    .when_some(self.name, |el, name| el.aria_label(name))
                    .when(disabled, |el| el.opacity(0.5))
                    .when(!disabled, |el| {
                        el.track_focus(&focus)
                            .feel(&touch)
                            .on_click(move |_, window, cx| by_press(!open, window, cx))
                            .on_key_down(move |event, window, cx| {
                                if matches!(&*event.keystroke.key, "up" | "down") {
                                    cx.stop_propagation();
                                    by_key(true, window, cx)
                                }
                            })
                    })
                    .child(shape)
                    .child(div().relative().flex_1().min_w_0().truncate().child(shown))
                    .child(div().relative().child(if swift {
                        Icon::ChevronsUpDown.draw(px(13.), c.foreground)
                    } else {
                        Icon::ChevronDown.draw(px(16.), c.muted_foreground)
                    }))
                    .into_any_element()
            }
        };

        let none = found.stops.is_empty();
        let (empty, search) = (self.empty, self.search);
        let wider = if swift || form == Form::Chips {
            0.
        } else {
            28.
        };
        let (list_picks, dismiss) = (picks, show.clone());
        let popup = floating("popup")
            .open(open)
            .align(PopupAlign::Start)
            .gap(t.pick(px(4.), px(6.)))
            .timing(over(t.pick(120, 100), ease()))
            .colors(
                c.popover,
                t.pick(c.border, c.foreground.opacity(0.1)),
                c.popover_foreground,
            )
            .on_dismiss(move |_, window, cx| dismiss(false, window, cx));
        let popup = if form == Form::Button {
            popup.focus_inside()
        } else {
            popup.without_focus()
        };
        let popup = popup.content(move |room, window, cx| {
            let t = cx.theme().clone();
            let c = &t.color;
            let high = t.pick(px(26.), px(32.));
            let search = field.map(|field| {
                let faint = c.input.opacity(0.3);
                let field = field.bare().placeholder(search).height(high);
                div()
                    .relative()
                    .flex_none()
                    .m(px(5.))
                    .mb(px(1.))
                    .child(plate(t.radius.md).bg(faint).border(faint))
                    .child(field.padding(t.pick(px(8.), px(12.)), px(8.)))
            });
            let style = ListStyle {
                large: false,
                checks: true,
                most: px(348.).min(room.most.height - if search.is_some() { high } else { px(0.) }),
            };
            let list = (!none)
                .then(|| pick_list(&list_picks, found, style, Rc::new(|_, _| ()), window, cx));
            let muted = c.muted_foreground;
            div()
                .flex()
                .flex_col()
                .min_h_0()
                .w(room.trigger.size.width + px(wider))
                .children(search)
                .children(none.then(|| notice(empty, px(8.), false, &t, muted)))
                .children(list)
        });

        let press = show;
        div()
            .id(self.id)
            .relative()
            .flex_none()
            .map(|el| match self.width {
                Some(width) => el.w(width),
                None => el.w_full(),
            })
            .text_size(t.text.sm.size)
            .line_height(t.text.sm.line)
            .child(
                div()
                    .when(form != Form::Button && !disabled, |el| {
                        el.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                            text.update(cx, |text, cx| text.focus(window, cx));
                            window.prevent_default();
                            press(true, window, cx)
                        })
                    })
                    .child(trigger),
            )
            .child(popup)
    }
}

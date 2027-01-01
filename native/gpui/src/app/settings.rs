//! The settings page. The rows come from native/settings.py, so this only draws them.
use super::*;
use gpui::SharedString;
use search::Setting;

impl Findhound {
    pub(super) fn open_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.data.open_settings();
        self.page.set_offset(Default::default());
        self.focus.focus(window, cx);
        self.look(window, cx);
        cx.notify()
    }
    pub(super) fn close_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.data.close_settings();
        self.field.update(cx, |field, cx| field.focus(window, cx));
        cx.notify()
    }
    /// Use the look that the settings name, at once.
    fn look(&mut self, window: &Window, cx: &mut Context<Self>) {
        let rows = self.data.settings.as_deref().unwrap_or_default();
        if let Some(row) = rows.iter().find(|row| row.id == "kit") {
            crate::show(&row.value, window, cx)
        }
    }
    fn change(&mut self, i: usize, value: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.data.keys = false;
        self.data.set(i, value);
        self.look(window, cx);
        cx.notify()
    }

    pub(super) fn settings_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let t = cx.theme().clone();
        let rows = self.data.settings.clone().unwrap_or_default();
        let done = button("done")
            .label("Done")
            .size(t.pick(ButtonSize::Default, ButtonSize::Sm))
            .variant(t.pick(ButtonVariant::Default, ButtonVariant::Outline))
            .on_click(cx.listener(|this, _, window, cx| this.close_settings(window, cx)));
        let title = div()
            .flex_1()
            .text_size(t.text.base.size)
            .line_height(t.text.base.line)
            .font_weight(SEMIBOLD)
            .child("Settings");
        let header = bar(cx).pr(px(12.)).child(title).child(done);

        let mut parts: Vec<(Option<Setting>, Vec<(usize, Setting)>)> = vec![];
        for (i, row) in rows.iter().enumerate() {
            if matches!(row.kind.as_str(), "section" | "error") {
                parts.push((Some(row.clone()), vec![]));
            } else if let Some(part) = parts.last_mut() {
                part.1.push((i, row.clone()));
            } else {
                parts.push((None, vec![(i, row.clone())]));
            }
        }
        let parts: Vec<_> = (parts.into_iter())
            .map(|(head, rows)| self.section(head, rows, cx))
            .collect();
        let page = div()
            .flex()
            .flex_col()
            .w_full()
            .max_w(px(580.))
            .mx_auto()
            .gap(px(t.pick(18., 20.)))
            .px(px(20.))
            .py(px(20.));
        let content = if rows.is_empty() {
            empty()
                .child(
                    empty_header()
                        .child(empty_icon(Icon::Settings))
                        .child(empty_title("Settings aren’t available"))
                        .child(empty_description("Your choices are unchanged.")),
                )
                .child(
                    empty_content().child(
                        button("retry")
                            .label("Try Again")
                            .variant(ButtonVariant::Outline)
                            .on_click(
                                cx.listener(|this, _, window, cx| this.open_settings(window, cx)),
                            ),
                    ),
                )
                .into_any_element()
        } else {
            scroll_area("settings-page")
                .track_scroll(&self.page)
                .focusable(false)
                .flex_1()
                .min_h_0()
                .child(page.children(parts))
                .into_any_element()
        };
        let _ = window;
        div()
            .id("settings")
            .size_full()
            .flex()
            .flex_col()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
                let key = e.keystroke.key.as_str();
                if key == "escape" {
                    return this.close_settings(window, cx);
                }
                // A control with the focus has its own keys.
                if this.focus.is_focused(window) && !e.keystroke.modifiers.modified() {
                    this.data.settings_key(key);
                    this.look(window, cx);
                    cx.notify()
                }
            }))
            .child(header)
            .child(separator())
            .child(content)
    }

    fn section(
        &self,
        head: Option<Setting>,
        rows: Vec<(usize, Setting)>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = cx.theme().clone();
        let head = head.unwrap_or(Setting {
            kind: "section".into(),
            ..Default::default()
        });
        let error = head.kind == "error";
        let count = rows.len();
        let mut list = div().flex().flex_col();
        for (n, (i, row)) in rows.into_iter().enumerate() {
            list = list.child(self.setting(i, &row, cx));
            if n + 1 < count {
                let side = px(t.pick(12., 0.));
                list = list.child(div().px(side).child(separator()));
            }
        }
        let detail = (!head.detail.is_empty()).then(|| SharedString::from(head.detail.clone()));
        if t.swift() {
            // A grouped macOS form: the name above its box, the explanation below it.
            let title = div()
                .px(px(12.))
                .font_weight(SEMIBOLD)
                .child(head.label.clone());
            let below = detail.map(|text| {
                div()
                    .px(px(12.))
                    .text_size(px(11.5))
                    .line_height(px(16.))
                    .text_color(if error {
                        t.color.destructive
                    } else {
                        t.color.muted_foreground
                    })
                    .child(text)
            });
            return div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .when(!head.label.is_empty(), |el| el.child(title))
                .when(count > 0, |el| {
                    el.child(
                        card()
                            .spacing(px(0.))
                            .flush_top()
                            .flush_bottom()
                            .bleed(list),
                    )
                })
                .children(below)
                .into_any_element();
        }
        if error {
            let text = match detail {
                Some(detail) => format!("{} {detail}", head.label),
                None => head.label,
            };
            return field_error([text]).into_any_element();
        }
        let title = div()
            .text_size(px(14.))
            .line_height(px(20.))
            .child(head.label);
        let header = card_header().title(title);
        let header = match detail {
            Some(text) => header.description(text),
            None => header,
        };
        let card = card().small().header(header);
        let card = if count > 0 { card.content(list) } else { card };
        card.into_any_element()
    }

    fn setting(&self, i: usize, row: &Setting, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let name = row.label.clone();
        let this = cx.entity();
        let set = move |value: &str, window: &mut Window, cx: &mut App| {
            this.update(cx, |this, cx| this.change(i, value, window, cx))
        };
        let size = t.pick(ButtonSize::Sm, ButtonSize::Sm);
        let control = match row.kind.as_str() {
            "choice" if row.id == "kit" => {
                let group = toggle_group(("choice", i))
                    .name(name.clone())
                    .value(row.value.clone())
                    .required()
                    .size(ToggleSize::Sm)
                    .outline();
                let options = row.options.iter();
                options
                    .fold(group, |group, option| {
                        group.item(toggle_item(option.clone()).label(option.clone()))
                    })
                    .on_change(move |values, window, cx| {
                        if let Some(value) = values.first() {
                            set(value, window, cx)
                        }
                    })
                    .into_any_element()
            }
            "choice" => {
                // More… and Other app… ask for something else, so they never stay chosen.
                let (asks, real): (Vec<_>, Vec<_>) =
                    (row.options.iter().enumerate()).partition(|(_, o)| o.ends_with('…'));
                let option = |(j, name): (usize, &String)| {
                    let option = select_option(name.clone(), name.clone());
                    match self.picture(row.icon(j)) {
                        Some(path) => option.picture(move || app_icon(path.clone(), 20., 16.)),
                        None => option,
                    }
                };
                let menu = select(("choice", i))
                    .name(name.clone())
                    .size(SelectSize::Sm)
                    .value(row.value.clone())
                    .options(real.into_iter().map(option));
                let menu = match asks.is_empty() {
                    true => menu,
                    false => menu.separator().options(asks.into_iter().map(option)),
                };
                menu.on_change(move |value: &String, window, cx| set(value, window, cx))
                    .into_any_element()
            }
            "switch" => switch(("switch", i))
                .name(name.clone())
                .checked(row.on())
                .on_change(move |on, window, cx| set(if on { "on" } else { "off" }, window, cx))
                .into_any_element(),
            _ => match row.options.first() {
                Some(label) => button(("press", i))
                    .label(label.clone())
                    .variant(ButtonVariant::Outline)
                    .size(size)
                    .on_click(move |_, window, cx| set("", window, cx))
                    .into_any_element(),
                None => div().into_any_element(),
            },
        };
        let icon = (row.kind == "switch").then(|| self.picture(row.icon(0)));
        let marked = self.data.keys && i == self.data.setting;
        let back = plate(t.radius.sm).bg(t.color.hover);
        let words = div()
            .relative()
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(px(8.))
            .children(icon.flatten().map(|path| app_icon(path, 20., 20.)))
            .child(div().min_w_0().truncate().child(name));
        div()
            .id(("setting", i))
            .relative()
            .flex()
            .items_center()
            .gap(px(12.))
            .min_h(px(t.pick(38., 48.)))
            .when(t.swift(), |el| el.px(px(12.)))
            .when(marked, |el| {
                let out = px(t.pick(4., -8.));
                let back = div().absolute().top(px(3.)).bottom(px(3.)).child(back);
                el.child(back.left(out).right(out))
            })
            .font_weight(t.pick(gpui::FontWeight::NORMAL, MEDIUM))
            .child(words)
            .child(div().relative().flex_none().child(control))
            .into_any_element()
    }
}

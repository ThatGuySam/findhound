//! The settings page. The rows come from native/settings.py, so this only draws them.
use super::{results::nothing, *};
use rune::ScrollSpec;
use search::Setting;
use shadcn::{button, card, field, select, text_sm, toggle, toggle_group, weight};

const PAGE: &str = "settings";

impl Model {
    pub(super) fn open_settings(&mut self) {
        self.close_menu();
        self.edit.focused = false;
        self.search.open_settings();
        self.settings_changed();
    }
    fn close_settings(&mut self, tx: &mut Tx) {
        self.picker = None;
        self.search.close_settings();
        self.edit.focused = true;
        tx.focus_when_shown(FIELD, false);
    }
    /// Settings can name another look, and draw icons for apps they list for the first time.
    pub(super) fn settings_changed(&mut self) {
        self.icons.extend(icons("apps.txt", "apps.rgba"));
        let rows = self.search.settings.as_deref().unwrap_or_default();
        if let Some(row) = rows.iter().find(|row| row.id == "kit") {
            self.look = Look::named(&row.value);
        }
    }
    fn change(&mut self, i: usize, value: &str) {
        self.picker = None;
        self.search.keys = false;
        self.search.set(i, value);
        self.settings_changed();
    }
    pub(super) fn settings_key(&mut self, e: &KeyEvent, tx: &mut Tx) -> bool {
        if e.is_command(',') || e.key == Key::Escape {
            self.close_settings(tx);
            return true;
        }
        if e.mods != Default::default() {
            return false;
        }
        let key = match &e.key {
            Key::Up => "up",
            Key::Down => "down",
            Key::Left => "left",
            Key::Right => "right",
            Key::Enter => "enter",
            Key::Text(c) if c == " " => "space",
            _ => return false,
        };
        self.search.settings_key(key);
        self.settings_changed();
        tx.scroll_into_view(format!("setting{}", self.search.setting));
        true
    }

    pub(super) fn settings_page(&self, t: &Skin, layer: &mut Vec<El>) -> El {
        let close = |s: &mut Model, tx: &mut Tx| s.close_settings(tx);
        let (style, done) = match t {
            Swift(t) => {
                let b = swift::button::button("done", "Done").style(swift::button::Style::Prominent);
                (font(15., 20., 600.), b.on_press(close).build(t))
            }
            Shadcn(t) => {
                let b = button::button("done", "Done").variant(button::Variant::Outline).size(button::Size::Sm);
                (shadcn::text_base(weight::SEMIBOLD), b.on_press(close).build(t))
            }
        };
        let title = text("Settings").font(style).color(t.ink()).role("heading").grow(1.);
        let head = bar().pr(12.).child(title).child(done);
        let page = col().w_full().h_full().child(head).child(t.line());

        let rows = self.search.settings.as_deref().unwrap_or_default();
        if rows.is_empty() {
            let why = "Your choices are unchanged.";
            let again = |s: &mut Model, _: &mut Tx| s.open_settings();
            return page.child(nothing(&lucide::SETTINGS, "Settings aren’t available", why, t).again(again));
        }
        let mut parts: Vec<(Option<&Setting>, Vec<El>)> = vec![];
        for (i, row) in rows.iter().enumerate() {
            if matches!(row.kind.as_str(), "section" | "error") {
                parts.push((Some(row), vec![]));
                continue;
            }
            if parts.is_empty() {
                parts.push((None, vec![]));
            }
            let e = self.setting(i, row, t, layer);
            parts.last_mut().unwrap().1.push(e);
        }
        let list = col().w_full().max_w(580.).children(parts.into_iter().map(|(head, rows)| part(head, rows, t)));
        let list = match t {
            Swift(_) => list.padding(20.).gap(20.),
            Shadcn(_) => list.padding(20.).gap(16.),
        };
        let scroll = col().key(PAGE).w_full().grow(1.).min_h(0.).items_center();
        page.child(scroll.scroll(ScrollSpec { stick_bottom: false }).child(list))
    }

    fn setting(&self, i: usize, r: &Setting, t: &Skin, layer: &mut Vec<El>) -> El {
        let control = self.control(i, r, t, layer);
        let icon = (r.kind == "switch").then(|| self.app_icon(r.icon(0), 20.)).flatten();
        let marked = self.search.keys && i == self.search.setting;
        let e = match t {
            Swift(t) => {
                let mut line = swift::form::field(r.label.clone());
                if let Some(icon) = icon {
                    line = line.icon(icon);
                }
                let line = if let Some(c) = control { line.trailing(c) } else { line };
                let line = line.build(t);
                if marked { swift::soft(line.fill(t.picked), 8.) } else { line }
            }
            Shadcn(t) => {
                let name = text(r.label.clone()).font(text_sm(weight::MEDIUM)).color(t.foreground);
                let line = row().w_full().min_h(48.).px(16.).py(6.).gap(12.).center_y().children(icon);
                let line = line.child(name.wrap().grow(1.).min_w(0.)).children(control);
                if marked { line.fill(t.accent) } else { line }
            }
        };
        e.key(format!("setting{i}"))
    }

    fn control(&self, i: usize, r: &Setting, t: &Skin, layer: &mut Vec<El>) -> Option<El> {
        let name = r.label.clone();
        let key = format!("control{i}");
        // More… and Other app… ask for something else, so they never stay chosen.
        let options = || r.options.iter().enumerate();
        let asks = |o: &str| o.ends_with('…');
        let opened = move |s: &mut Model, on: bool, _: &mut Tx| s.picker = on.then_some(i);
        let chosen = move |s: &mut Model, id: &str, _: &mut Tx| s.change(i, id);
        let flip = if r.on() { "off" } else { "on" };
        Some(match (r.kind.as_str(), t) {
            ("choice", Shadcn(t)) if r.id == "kit" => {
                let items = options().map(|(_, o)| toggle_group::item(o.clone(), o.clone()));
                toggle_group::toggle_group(key, name, items)
                    .selected(Some(&r.value))
                    .required()
                    .variant(toggle::Variant::Outline)
                    .size(toggle::Size::Sm)
                    .on_change(move |s: &mut Model, id, on, _| {
                        if on {
                            s.change(i, id)
                        }
                    })
                    .build(t)
            }
            ("choice", Swift(t)) => {
                let mut p = swift::picker::picker(key, name, r.value.clone());
                let mut real = true;
                for (j, o) in options() {
                    if asks(o) && std::mem::replace(&mut real, false) && j > 0 {
                        p = p.divider();
                    }
                    p = match self.icons.get(r.icon(j)) {
                        Some(icon) => {
                            let image = icon.app.clone();
                            let face = move || el().size(16., 16.).pixels(&image).a11y_hidden();
                            p.option_icon(o.clone(), o.clone(), face)
                        }
                        None => p.option(o.clone(), o.clone()),
                    };
                }
                p.open(self.picker == Some(i)).on_open(opened).on_choose(chosen).build(t, layer)
            }
            ("choice", Shadcn(t)) => {
                let choice = |(j, o): (usize, &String)| {
                    let c = select::choice(o.clone(), o.clone());
                    if let Some(e) = self.app_icon(r.icon(j), 16.) { c.picture(e) } else { c }
                };
                let real = options().filter(|o| !asks(o.1)).map(choice);
                let more: Vec<_> = options().filter(|o| asks(o.1)).map(choice).collect();
                let s = select::select(key, name).value(Some(&r.value)).size(select::Size::Sm).choices(real);
                let s = if more.is_empty() { s } else { s.separator().choices(more) };
                s.open(self.picker == Some(i)).on_open_change(opened).on_change(chosen).build(t, layer)
            }
            ("switch", Swift(t)) => swift::toggle::switch(key, name, r.on())
                .hide_label(true)
                .on_toggle(move |s: &mut Model, _| s.change(i, flip))
                .build(t),
            ("switch", Shadcn(t)) => shadcn::switch::switch(key, r.on())
                .label(name)
                .on_toggle(move |s: &mut Model| s.change(i, flip))
                .build(t),
            (_, t) => {
                let label = r.options.first()?;
                let press = move |s: &mut Model, _: &mut Tx| s.change(i, "");
                match t {
                    Swift(t) => swift::button::button(key, label.clone()).on_press(press).build(t),
                    Shadcn(t) => button::button(key, label.clone())
                        .variant(button::Variant::Outline)
                        .size(button::Size::Sm)
                        .on_press(press)
                        .build(t),
                }
            }
        })
    }
}

/// A heading with its rows in one box, and what it explains.
fn part(head: Option<&Setting>, rows: Vec<El>, t: &Skin) -> El {
    let none = Setting::default();
    let head = head.unwrap_or(&none);
    let error = head.kind == "error";
    match t {
        Swift(t) => {
            let mut s = swift::form::section();
            if !head.label.is_empty() && !error {
                s = s.header(head.label.clone());
            }
            if error {
                s = s.error(format!("{} {}", head.label, head.detail).trim().to_string());
            } else if !head.detail.is_empty() {
                s = s.footer(head.detail.clone());
            }
            s.rows(rows).build(t)
        }
        Shadcn(t) if error => {
            let words = format!("{} {}", head.label, head.detail).trim().to_string();
            field::error_list(&[words], t).unwrap_or_else(el)
        }
        Shadcn(t) => {
            let mut c = card::card().spacing(16.).title_font(font(14., 20., weight::SEMIBOLD));
            if !head.label.is_empty() {
                c = c.title(head.label.clone());
            }
            if !head.detail.is_empty() {
                c = c.description(head.detail.clone());
            }
            if !rows.is_empty() {
                let mut list = col();
                for (i, e) in rows.into_iter().enumerate() {
                    if i > 0 {
                        list = list.child(row().w_full().px(16.).child(card::divider(t).grow(1.)));
                    }
                    list = list.child(e);
                }
                // The rows have room of their own above and below.
                c = c.flush(list.my(-8.));
            }
            c.build(t)
        }
    }
}

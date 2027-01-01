#[path = "../../search.rs"]
mod search;
mod gallery;
mod kit;
use rune::{
    AppSpec, Cx, El, Key, KeyEvent, TextEdit, Tx, col, row, text, text_input,
    tok::{self, type_},
};
struct Model {
    edit: TextEdit,
    search: std::cell::RefCell<search::Search>,
    icons: Icons,
    look: kit::Look,
    /// The page with every component, instead of the app.
    showcase: bool,
    gallery: gallery::State,
}
// Icons are 24 by 20 points at 3x, stacked in one RGBA sheet by icons.swift.
fn icons(index: &str, sheet: &str) -> Icons {
    let dir = search::icon_dir();
    let names = std::fs::read_to_string(dir.join(index)).unwrap_or_default();
    let sheet = std::fs::read(dir.join(sheet)).unwrap_or_default();
    names
        .lines()
        .zip(sheet.chunks_exact(72 * 60 * 4))
        .map(|(name, rgba)| (name.into(), rune::Pixels::from_rgba(72, 60, rgba.to_vec())))
        .collect()
}
/// Opening settings, or adding a browser there, can draw icons for new apps.
fn app_icons(s: &mut Model) {
    s.icons.extend(icons("apps.txt", "apps.rgba"));
}
fn open_settings(s: &mut Model) {
    s.search.get_mut().open_settings();
    app_icons(s);
}
fn create() -> Model {
    let search = search::Search::load();
    let mut edit = TextEdit::new(&search.query);
    edit.focused = true;
    let mut s = Model {
        edit,
        search: search.into(),
        icons: icons("index.txt", "sheet.rgba"),
        look: kit::Look::named(&std::env::var("FINDHOUND_KIT").unwrap_or_default()),
        showcase: std::env::var("FINDHOUND_VIEW").as_deref() == Ok("kit"),
        gallery: Default::default(),
    };
    app_icons(&mut s);
    s
}
/// The one colour that means on or chosen.
fn accent() -> rune::Color {
    rune::hex("#2f6bd6").unwrap()
}
type Icons = std::collections::HashMap<String, rune::Pixels>;
fn chip(label: &str, on: bool, icon: Option<&rune::Pixels>) -> El {
    let t = tok::theme(true);
    let mut chip = row();
    if let Some(icon) = icon {
        chip = chip.child(row().w(24.).h(20.).pixels(icon));
    }
    chip.gap(4.)
        .px(8.)
        .h(26.)
        .center_y()
        .radius(6.)
        .continuous_corners()
        .fill(if on { accent() } else { t.bg })
        .child(text(label.to_string()).font(type_::LABEL).color(t.text))
}
fn setting(i: usize, r: &search::Setting, current: bool, icons: &Icons) -> El {
    let t = tok::theme(true);
    let label = text(r.label.clone()).font(type_::BODY).color(t.text);
    let mut line = row()
        .key(format!("setting{i}"))
        .w_full()
        .min_h(40.)
        .px(12.)
        .py(6.)
        .gap(12.)
        .center_y()
        .radius(9.)
        .continuous_corners();
    if r.kind == "switch" {
        if let Some(icon) = icons.get(r.icon(0)) {
            line = line.child(row().w(24.).h(20.).pixels(icon));
        }
    }
    line = line.child(label);
    if current {
        line = line.fill(rune::hex("#3a3a42").unwrap());
    }
    match r.kind.as_str() {
        "choice" => {
            // Take the rest of the row, so long lists wrap instead of running off the edge.
            let mut choices = row()
                .grow(1.)
                .flex_basis(0.)
                .min_w(0.)
                .gap(4.)
                .flex_wrap()
                .justify_end();
            for (j, option) in r.options.iter().enumerate() {
                let value = option.clone();
                choices = choices.child(
                    chip(option, *option == r.value, icons.get(r.icon(j)))
                        .key(option.clone())
                        .checked(*option == r.value)
                        .on_press(move |s: &mut Model| {
                            let data = s.search.get_mut();
                            data.keys = false;
                            data.set(i, &value);
                            app_icons(s)
                        }),
                );
            }
            line.child(choices)
        }
        "switch" => {
            let knob = row()
                .w(16.)
                .h(16.)
                .radius(8.)
                .fill(rune::hex("#ffffff").unwrap());
            let mut track = row()
                .w(34.)
                .h(20.)
                .padding(2.)
                .radius(10.)
                .fill(if r.on() {
                    accent()
                } else {
                    rune::hex("#52525b").unwrap()
                })
                .child(knob);
            if r.on() {
                track = track.justify_end();
            }
            line.child(row().grow(1.))
                .child(track)
                .label(r.label.clone())
                .checked(r.on())
                .on_press(move |s: &mut Model| {
                    let data = s.search.get_mut();
                    data.keys = false;
                    data.press(i)
                })
        }
        _ => {
            match r.options.first() {
                Some(label) => line.child(row().grow(1.)).child(
                    chip(label, false, None)
                        .key("press")
                        .on_press(move |s: &mut Model| {
                            let data = s.search.get_mut();
                            data.keys = false;
                            data.press(i)
                        }),
                ),
                None => line,
            }
        }
    }
}
fn settings_page(data: &search::Search, rows: &[search::Setting], icons: &Icons) -> El {
    let t = tok::theme(true);
    let page = col()
        .w_full()
        .h_full()
        .padding(18.)
        .fill(t.bg)
        .child(row().h(18.))
        .child(
            row()
                .w_full()
                .h(48.)
                .px(12.)
                .center_y()
                .child(
                    text("Settings")
                        .font(rune::TextStyle::new(17.0, 500.0))
                        .color(t.text),
                )
                .child(row().grow(1.))
                .child(
                    text("Done")
                        .font(type_::LABEL)
                        .color(t.text)
                        .key("done")
                        .on_press(|s: &mut Model| s.search.get_mut().close_settings()),
                ),
        );
    let mut list = col()
        .key("settings")
        .w_full()
        .grow(1.)
        .min_h(0.)
        .scroll(rune::ScrollSpec {
            stick_bottom: false,
        });
    if rows.is_empty() {
        list = list.child(
            row().px(12.).child(
                text("Settings could not be read. Your choices are unchanged.")
                    .font(type_::BODY)
                    .color(t.text),
            ),
        );
    }
    let mut group: Option<El> = None;
    for (i, r) in rows.iter().enumerate() {
        if matches!(r.kind.as_str(), "section" | "error") {
            if let Some(done) = group.take() {
                list = list.child(done);
            }
            let color = if r.kind == "error" {
                rune::hex("#ff9a8f").unwrap()
            } else {
                t.text_secondary
            };
            let mut head = col()
                .px(12.)
                .gap(2.)
                .child(row().h(if r.kind == "error" { 8. } else { 14. }))
                .child(text(r.label.clone()).font(type_::LABEL).color(color));
            if !r.detail.is_empty() {
                head = head.child(text(r.detail.clone()).font(type_::LABEL).color(color));
            }
            list = list.child(head.child(row().h(6.)));
            continue;
        }
        let card = group.take().unwrap_or_else(|| {
            col()
                .w_full()
                .radius(9.)
                .continuous_corners()
                .fill(t.control_off)
        });
        group = Some(card.child(setting(i, r, data.keys && i == data.setting, icons)));
    }
    if let Some(done) = group {
        list = list.child(done);
    }
    page.child(list)
}
/// The keys of the results list, in the search box and when a button has focus.
fn browse(s: &mut Model, e: &KeyEvent, tx: &mut Tx) -> bool {
    match e.key {
        Key::Tab if e.mods == Default::default() && s.edit.focused && s.search.get_mut().can_complete() => {
            open(s, |data| data.enter(0))
        }
        Key::Up => s.search.get_mut().shift(-1),
        Key::Down => s.search.get_mut().shift(1),
        Key::Escape => tx.close_window(),
        // Return alone is the search box's submit, or a press of the focused button.
        Key::Enter if e.mods.alt => open(s, |data| data.enter(1)),
        _ => return false,
    }
    true
}
fn on_key(s: &mut Model, e: &KeyEvent, tx: &mut Tx) -> bool {
    let data = s.search.get_mut();
    let comma = e.is_command(',');
    if data.settings.is_none() {
        if comma {
            open_settings(s);
        }
        return comma || browse(s, e, tx);
    }
    let key = match &e.key {
        _ if comma => "escape",
        Key::Escape => "escape",
        Key::Up => "up",
        Key::Down => "down",
        Key::Left => "left",
        Key::Right => "right",
        Key::Enter => "enter",
        Key::Text(c) if c == " " => "space",
        _ => return false,
    };
    data.settings_key(key);
    if data.settings.is_some() {
        tx.scroll_into_view(format!("setting{}", data.setting));
    }
    app_icons(s);
    true
}
fn pressing(s: &mut Model, down: bool, _: &mut Tx) {
    s.search.get_mut().press_changed(down)
}
fn open(s: &mut Model, act: impl FnOnce(&mut search::Search)) {
    let data = s.search.get_mut();
    act(data);
    // Show all and Search this device only replace the search, so the box follows it.
    if data.query != s.edit.text.as_str() {
        s.edit = TextEdit::new(&data.query);
        s.edit.focused = true;
    }
}
/// Rows that stand in for results while records load, in the same places as the results.
fn placeholders(data: &search::Search, loading: search::Loading) -> Vec<El> {
    let t = tok::theme(true);
    let bar = |w: f32, h: f32| {
        let glow = 0.10 + 0.08 * data.pulse();
        let fill = rune::hex("#ffffff").unwrap().alpha(glow);
        row().w(w).h(h).radius(4.).fill(fill)
    };
    let slot = |key: String| row().key(key).w_full().h(50.).px(12.).center_y().radius(9.);
    let mut rows: Vec<_> = (0..search::PLACEHOLDERS)
        .map(|i| {
            let width = 190. + (i * 67 % 130) as f32;
            let lines = col().gap(7.).child(bar(width, 11.)).child(bar(120., 8.));
            slot(format!("wait{i}")).fill(t.control_off).child(lines)
        })
        .collect();
    if loading.others {
        let button = row()
            .px(12.)
            .h(32.)
            .center_y()
            .radius(7.)
            .fill(rune::hex("#3a3a42").unwrap())
            .child(
                text("Search this device only")
                    .font(type_::LABEL)
                    .color(t.text),
            )
            .on_pressing_change(pressing)
            .on_press(|s: &mut Model| open(s, |data| data.click_this_device()));
        rows.push(slot("this-device".into()).justify_center().child(button));
    }
    rows
}
/// A colour from the client code that Rune and GPUI share.
fn shade(rgb: u32) -> rune::Color {
    rune::hex(&format!("#{rgb:06x}")).unwrap()
}
/// The system's appearance, or the one FINDHOUND_LOOK asks for.
fn is_dark(cx: &Cx<Model>) -> bool {
    match std::env::var("FINDHOUND_LOOK").as_deref() {
        Ok("light") => false,
        Ok("dark") => true,
        _ => cx.system_dark(),
    }
}
fn view(s: &Model, cx: &mut Cx<Model>) -> El {
    if s.showcase {
        let mut layer = vec![];
        let page = gallery::page(&s.gallery, s.look, is_dark(cx), cx, &mut layer);
        return rune_headless::root(page, layer);
    }
    let t = tok::theme(true);
    // The buttons are icons, so their labels show quickly, and when Tab reaches them.
    cx.help_look(
        rune::HelpLook::system(true)
            .delay(0.15)
            .skip_delay(0.3)
            .on_focus(true),
    );
    let mut data = s.search.borrow_mut();
    if let Some(rows) = &data.settings {
        return settings_page(&data, rows, &s.icons);
    }
    if data.query != s.edit.text.as_str() {
        data.filter(&s.edit.text)
    }
    data.retry();
    if data.loading.is_some() {
        cx.wake_at_wall_time(rune::time::SystemTime::now() + search::RETRY);
    }
    let input = text_input(&s.edit, rune::TextStyle::new(17.0, 500.0))
        .key("query")
        .label("Search")
        .single_line()
        .grow(1.)
        .h(18.)
        .color(t.text)
        .placeholder("Search threads and files", t.text_secondary)
        .on_edit(|s: &mut Model| &mut s.edit)
        .on_input_key(browse)
        .on_submit(|s: &mut Model, _: &mut Tx| open(s, |data| data.enter(0)));
    let mut page =
        col()
            .w_full()
            .h_full()
            .padding(18.)
            .gap(5.)
            .fill(t.bg)
            .on_wheel(|s: &mut Model, e: rune::WheelEvent, _| {
                let data = s.search.get_mut();
                if e.dy < 0. && data.pos + 1 < data.hits.len() {
                    data.shift(1)
                }
                if e.dy > 0. && data.pos > 0 {
                    data.shift(-1)
                }
                true
            })
            .child(row().h(13.))
            .child(
                row()
                    .w_full()
                    .h(48.)
                    .px(12.)
                    .center_y()
                    .radius(9.)
                    .fill(t.control_off)
                    .gap(12.)
                    .child(input)
                    .child(text("Recent").font(type_::LABEL).color(t.text).on_press(
                        |s: &mut Model| {
                            let data = s.search.get_mut();
                            data.recent();
                            s.edit = TextEdit::new(&data.query);
                            s.edit.focused = true;
                        },
                    ))
                    .child(
                        text("Settings")
                            .font(type_::LABEL)
                            .color(t.text)
                            .on_press(open_settings),
                    ),
            );
    for i in data.visible() {
        let r = data.row(i);
        let (bg, over) = if i == data.pos {
            (shade(search::PICKED), shade(search::PICKED_HOVER))
        } else {
            (t.control_off, shade(search::ROW_HOVER))
        };
        let ink = if i == data.pos {
            t.text
        } else {
            t.text_secondary
        };
        let mut detail = row().w_full().gap(12.).child(
            text(r.source.clone())
                .font(type_::LABEL)
                .color(ink)
                .truncate()
                .grow(1.)
                .min_w(0.),
        );
        if i == data.pos {
            detail = detail.child(text(r.keys()).font(type_::LABEL).color(ink));
        }
        let mut label = col()
            .grow(1.)
            .min_w(0.)
            .gap(2.)
            .child(
                text(r.title.clone())
                    .font(type_::BODY)
                    .color(if r.missing.is_empty() {
                        t.text
                    } else {
                        t.text_secondary
                    })
                    .truncate()
                    .text_highlights(r.marks.iter().map(|m| {
                        rune::TextHighlight::new(m.clone(), shade(search::MARK)).radius(3.)
                    })),
            )
            .child(detail)
            .on_pressing_change(pressing)
            .on_press(move |s: &mut Model| open(s, |data| data.click(i, None)));
        if !r.missing.is_empty() {
            label = label.help(r.missing.clone());
        }
        let mut line = row()
            .key(format!("hit{i}"))
            .w_full()
            .h(50.)
            .px(12.)
            .gap(6.)
            .center_y()
            .radius(9.)
            .fill(bg)
            .hover_fill(over)
            .child(label);
        for (j, action) in r.actions.iter().enumerate() {
            let face = match s.icons.get(&r.icons[j]) {
                Some(icon) => row().w(24.).h(20.).pixels(icon),
                None => text(action.clone()).font(type_::LABEL).color(t.text),
            };
            line = line.child(
                row()
                    .px(5.)
                    .h(28.)
                    .center_y()
                    .radius(6.)
                    .fill(t.bg)
                    .hover_fill(rune::hex("#52525b").unwrap())
                    .child(face)
                    .focusable(true)
                    .label(r.names[j].clone())
                    .help(r.hint(j).to_string())
                    .on_pressing_change(pressing)
                    .on_press(move |s: &mut Model| open(s, |data| data.click(i, Some(j)))),
            );
        }
        page = page.child(line);
    }
    if let Some(loading) = data.loading {
        for row in placeholders(&data, loading) {
            page = page.child(row);
        }
    } else if data.hits.is_empty() {
        page = page.child(
            text(if data.failed {
                "Search unavailable"
            } else {
                "No matches"
            })
            .color(t.text_secondary),
        );
    }
    page
}
fn main() {
    if search::Search::probe() {
        return;
    }
    rune::run(AppSpec {
        on_key: Some(on_key),
        ..AppSpec::new(option_env!("FINDHOUND_NAME").unwrap_or("Findhound · Rune"), (720., 558.), create, view)
    })
}
/// Real presses in a real layout. Run with FINDHOUND_DEMO=1 FINDHOUND_SLOW=400.
#[test]
fn placeholders_turn_into_results_in_place() {
    if std::env::var_os("FINDHOUND_SLOW").is_none() {
        return;
    }
    let env = rune::Env::new(true, 1.0);
    // Loading fonts can take longer than the sample data does, so draw once first.
    rune::Runtime::new(create(), view, (720., 558.), rune::Env::new(true, 1.0)).frame(0.05);
    let mut rt = rune::Runtime::new(create(), view, (720., 558.), env);
    let place = |rt: &rune::Runtime<Model>, key: &str| {
        let all = rt.elements();
        let found = all.iter().find(|e| e.key.as_deref() == Some(key));
        found.map(|e| e.rect)
    };
    let wait = |rt: &mut rune::Runtime<Model>, ms: u64| {
        std::thread::sleep(std::time::Duration::from_millis(ms));
        rt.state.search.get_mut().retry();
        rt.frame(0.05);
    };
    rt.state.edit = TextEdit::new("conference");
    rt.frame(0.05);
    let (row, button) = (place(&rt, "wait2"), place(&rt, "this-device").unwrap());
    let at = (button[0] + button[2] / 2., button[1] + button[3] / 2.);
    // Long enough on screen to be what the press is aimed at.
    wait(&mut rt, 250);
    // The results arrive while the button is held, and wait for it to come up.
    rt.pointer_down(at.0, at.1);
    rt.frame(0.05);
    wait(&mut rt, 1000);
    assert!(rt.state.search.get_mut().loading.is_some());
    rt.pointer_up(at.0, at.1);
    rt.frame(0.05);
    wait(&mut rt, 60);
    assert_eq!(rt.state.edit.text.as_str(), "conference device:this");
    assert!(rt.state.search.get_mut().loading.is_none());
    assert_eq!(place(&rt, "hit2"), row);
}

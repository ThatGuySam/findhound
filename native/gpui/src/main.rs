mod gallery;
mod kit;
#[path = "../../search.rs"]
mod search;
#[cfg(feature = "snap")]
mod snap;
use gpui::{
    App, Bounds, Context, FocusHandle, KeyDownEvent, TitlebarOptions, Window, WindowBounds,
    WindowOptions, div, img, prelude::*, px, rgb, size,
};
struct Model {
    data: search::Search,
    focus: FocusHandle,
    icons: std::path::PathBuf,
    scroll: gpui::ScrollHandle,
}
const ACCENT: u32 = 0x2f6bd6;
const MUTED: u32 = 0xbcbcc5;
const CONTROL: u32 = 0x303035;
const HOVER: u32 = 0x52525b;

impl Model {
    /// An app icon, or nothing when none was drawn for it.
    fn icon(&self, name: &str) -> Option<gpui::Img> {
        let path = self.icons.join(format!("{name}.png"));
        (!name.is_empty() && path.is_file()).then(|| img(path).flex_none().w(px(24.)).h(px(20.)))
    }
    fn button(
        id: impl Into<gpui::ElementId>,
        label: &str,
        on: bool,
        icon: Option<gpui::Img>,
    ) -> gpui::Stateful<gpui::Div> {
        let hover = if on { ACCENT } else { HOVER };
        div()
            .id(id)
            .flex()
            .items_center()
            .gap(px(4.))
            .cursor_pointer()
            .text_xs()
            .px_2()
            .py_1()
            .rounded_md()
            .bg(rgb(if on { ACCENT } else { CONTROL }))
            .hover(move |el| el.bg(rgb(hover)))
            .children(icon)
            .child(label.to_string())
    }
    fn settings_row(
        &self,
        i: usize,
        r: &search::Setting,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let mut row = div()
            .id(("setting", i))
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .min_h(px(40.))
            .py(px(6.))
            .px_3()
            .rounded_lg()
            .when(self.data.keys && i == self.data.setting, |el| {
                el.bg(rgb(0x2b2b31))
            })
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap_2()
                    .text_sm()
                    .when(r.kind == "switch", |el| el.children(self.icon(r.icon(0))))
                    .child(r.label.clone()),
            );
        match r.kind.as_str() {
            "choice" => {
                let mut choices = div().flex().flex_wrap().justify_end().gap_1();
                for (j, option) in r.options.iter().enumerate() {
                    let value = option.clone();
                    choices = choices.child(
                        Self::button(
                            ("choice", 256 * i + j),
                            option,
                            *option == r.value,
                            self.icon(r.icon(j)),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.data.keys = false;
                            this.data.set(i, &value);
                            cx.notify()
                        })),
                    );
                }
                row = row.child(choices);
            }
            "switch" => {
                let track = div()
                    .flex()
                    .flex_none()
                    .w(px(34.))
                    .h(px(20.))
                    .p(px(2.))
                    .rounded_full()
                    .bg(rgb(if r.on() { ACCENT } else { HOVER }))
                    .when(r.on(), |el| el.justify_end())
                    .child(div().size(px(16.)).rounded_full().bg(rgb(0xffffff)));
                row = row
                    .cursor_pointer()
                    .hover(|el| el.bg(rgb(0x2b2b31)))
                    .child(track)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.data.keys = false;
                        this.data.press(i);
                        cx.notify()
                    }));
            }
            _ => {
                if let Some(label) = r.options.first() {
                    row = row.child(Self::button(("press", i), label, false, None).on_click(
                        cx.listener(move |this, _, _, cx| {
                            this.data.keys = false;
                            this.data.press(i);
                            cx.notify()
                        }),
                    ));
                }
            }
        }
        row.into_any_element()
    }
    fn settings_page(&self, rows: &[search::Setting], cx: &mut Context<Self>) -> impl IntoElement {
        let mut page = div()
            .id("settings-page")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .bg(rgb(0x101012))
            .text_color(rgb(0xf3f6ff))
            .flex()
            .flex_col()
            .p_4()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, _, cx| {
                let k = &e.keystroke;
                match k.key.as_str() {
                    "q" if k.modifiers.platform => cx.quit(),
                    "," if k.modifiers.platform => this.data.close_settings(),
                    key => this.data.settings_key(key),
                }
                // The page holds a title, then a heading and a group per section.
                if let Some(rows) = &this.data.settings {
                    let heads = rows.iter().take(this.data.setting);
                    let n = heads.filter(|r| matches!(r.kind.as_str(), "section" | "error"));
                    this.scroll.scroll_to_item(2 * n.count());
                }
                cx.notify()
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_xl().p_3().child("Settings"))
                    .child(
                        div()
                            .id("done")
                            .cursor_pointer()
                            .text_sm()
                            .p_3()
                            .child("Done")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.data.close_settings();
                                cx.notify()
                            })),
                    ),
            );
        if rows.is_empty() {
            page = page.child(
                div()
                    .px_3()
                    .text_sm()
                    .child("Settings could not be read. Your choices are unchanged."),
            );
        }
        let mut group = div();
        let mut open = false;
        for (i, r) in rows.iter().enumerate() {
            if matches!(r.kind.as_str(), "section" | "error") {
                if open {
                    page = page.child(std::mem::replace(&mut group, div()));
                    open = false;
                }
                let error = r.kind == "error";
                page = page.child(
                    div()
                        .px_3()
                        .pt(px(if error { 8. } else { 16. }))
                        .pb(px(8.))
                        .text_xs()
                        .text_color(rgb(if error { 0xff9a8f } else { MUTED }))
                        .child(div().child(r.label.clone()))
                        .when(!r.detail.is_empty(), |el| el.child(r.detail.clone())),
                );
                continue;
            }
            if !open {
                group = div().flex().flex_col().rounded_lg().bg(rgb(0x1c1c20));
                open = true;
            }
            group = group.child(self.settings_row(i, r, cx));
        }
        if open {
            page = page.child(group);
        }
        page
    }
}
impl Render for Model {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.data.retry();
        if self.data.loading.is_some() {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(search::RETRY).await;
                let _ = this.update(cx, |_, cx| cx.notify());
            })
            .detach();
        }
        let s = &self.data;
        if let Some(rows) = &s.settings {
            return self.settings_page(rows, cx).into_any_element();
        }
        let mut page = div()
            .size_full()
            .bg(rgb(0x101012))
            .text_color(rgb(0xf3f6ff))
            .flex()
            .flex_col()
            .p_4()
            .gap_1()
            .track_focus(&self.focus)
            .capture_any_mouse_down(cx.listener(|this, _, _, _| this.data.press_changed(true)))
            .capture_any_mouse_up(cx.listener(|this, _, _, _| this.data.press_changed(false)))
            .on_scroll(cx.listener(|this, e: &gpui::ScrollEvent, _, cx| {
                let dy = e.delta.pixel_delta(px(20.)).y;
                let s = &mut this.data;
                if dy < px(0.) && s.pos + 1 < s.hits.len() {
                    s.shift(1)
                }
                if dy > px(0.) && s.pos > 0 {
                    s.shift(-1)
                }
                cx.notify()
            }))
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, _, cx| {
                let k = &e.keystroke;
                let s = &mut this.data;
                let mut q = s.query.clone();
                match k.key.as_str() {
                    "q" if k.modifiers.platform => cx.quit(),
                    "," if k.modifiers.platform => s.open_settings(),
                    "up" => s.shift(-1),
                    "down" => s.shift(1),
                    "tab" if k.modifiers == Default::default() && s.can_complete() => {
                        s.enter(0);
                        q = s.query.clone();
                        cx.stop_propagation();
                    }
                    "enter" => {
                        s.enter(k.modifiers.alt as usize);
                        // Show all replaces the search.
                        q = s.query.clone();
                    }
                    "escape" => {
                        if q.is_empty() {
                            cx.quit()
                        } else {
                            q.clear()
                        }
                    }
                    "backspace" => {
                        if k.modifiers.platform {
                            q.clear()
                        } else {
                            q.pop();
                        }
                    }
                    "space" => q.push(' '),
                    _ => {
                        if !k.modifiers.platform && !k.modifiers.control {
                            if let Some(ch) = &k.key_char {
                                q.push_str(ch)
                            } else if k.key.chars().count() == 1 {
                                q.push_str(&k.key)
                            }
                        }
                    }
                }
                if q != s.query {
                    s.filter(&q)
                }
                cx.notify()
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .flex_1()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_xl()
                            .p_3()
                            .child(if s.query.is_empty() {
                                "Search threads and files…".to_string()
                            } else {
                                format!("{}│", s.query)
                            }),
                    )
                    .child(
                        div()
                            .id("recent")
                            .cursor_pointer()
                            .text_sm()
                            .child("Recent")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.data.recent();
                                cx.notify()
                            })),
                    )
                    .child(
                        div()
                            .id("settings")
                            .cursor_pointer()
                            .text_sm()
                            .child("Settings")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.data.open_settings();
                                cx.notify()
                            })),
                    ),
            );
        for i in s.visible() {
            let r = s.row(i);
            let title = div()
                .id(("result", i))
                .flex_1()
                .min_w_0()
                .cursor_pointer()
                .overflow_hidden()
                .whitespace_nowrap()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.data.click(i, None);
                    cx.notify()
                }))
                .when(!r.missing.is_empty(), |el| {
                    let why = r.missing.clone();
                    el.text_color(rgb(MUTED))
                        .tooltip(move |_, cx| cx.new(|_| Hint(why.clone())).into())
                })
                .child(div().truncate().child(
                    gpui::StyledText::new(r.title.clone()).with_highlights(r.marks.iter().map(
                        |m| {
                            let color = gpui::HighlightStyle {
                                background_color: Some(rgb(search::MARK).into()),
                                ..Default::default()
                            };
                            (m.clone(), color)
                        },
                    )),
                ))
                .child(
                    div()
                        .flex()
                        .gap_3()
                        .text_xs()
                        .text_color(rgb(MUTED))
                        .child(div().flex_1().min_w_0().truncate().child(r.source.clone()))
                        .when(i == s.pos, |el| el.child(div().flex_none().child(r.keys()))),
                );
            let mut buttons = div().flex().gap_1();
            for (j, label) in r.actions.iter().enumerate() {
                let hint = r.hint(j).to_string();
                let icon = self.icon(&r.icons[j]);
                buttons = buttons.child(
                    div()
                        .flex()
                        .items_center()
                        .h(px(28.))
                        .px(px(5.))
                        .id(("action", 4 * i + j))
                        .role(gpui::Role::Button)
                        .aria_label(r.names[j].clone())
                        .cursor_pointer()
                        .text_xs()
                        .rounded_md()
                        .bg(rgb(0x111114))
                        .hover(|el| el.bg(rgb(0x52525b)))
                        .tooltip(move |_, cx| cx.new(|_| Hint(hint.clone())).into())
                        .tooltip_show_delay(std::time::Duration::from_millis(150))
                        .child(match icon {
                            Some(icon) => icon.into_any_element(),
                            None => label.clone().into_any_element(),
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.data.click(i, Some(j));
                            cx.notify()
                        })),
                );
            }
            let picked = i == s.pos;
            page = page.child(
                div()
                    .id(("row", i))
                    .flex()
                    .items_center()
                    .gap_2()
                    .h(px(53.))
                    .px_3()
                    .rounded_lg()
                    .bg(rgb(if i == s.pos { search::PICKED } else { 0x1c1c20 }))
                    .hover(move |el| {
                        el.bg(rgb(if picked {
                            search::PICKED_HOVER
                        } else {
                            search::ROW_HOVER
                        }))
                    })
                    .child(title)
                    .child(buttons),
            );
        }
        if let Some(loading) = s.loading {
            let glow = 0.10 + 0.08 * s.pulse();
            let bar = |w: f32, h: f32| {
                let color = gpui::rgba(0xffffff00 | (glow * 255.) as u32);
                div().w(px(w)).h(px(h)).rounded_sm().bg(color)
            };
            // The same places as the results, so that nothing moves when they arrive.
            let slot = || div().flex().items_center().h(px(53.)).px_3().rounded_lg();
            for i in 0..search::PLACEHOLDERS {
                let width = 190. + (i * 67 % 130) as f32;
                let lines = div().flex().flex_col().gap(px(7.));
                let lines = lines.child(bar(width, 11.)).child(bar(120., 8.));
                page = page.child(slot().bg(rgb(0x1c1c20)).child(lines));
            }
            if loading.others {
                let button = Self::button("this-device", "Search this device only", false, None)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.data.click_this_device();
                        cx.notify()
                    }));
                page = page.child(slot().justify_center().child(button));
            }
        } else if s.hits.is_empty() {
            page = page.child(if s.failed {
                "Search unavailable"
            } else {
                "No matches"
            })
        }
        page.into_any_element()
    }
}
struct Hint(String);
impl Render for Hint {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // GPUI puts this at the pointer, or above it near the bottom of the window. The
        // clear space on both sides keeps the label off the button.
        div().py(px(26.)).child(
            div()
                .max_w(px(360.))
                .text_sm()
                .bg(rgb(0x303035))
                .text_color(rgb(0xffffff))
                .p_2()
                .rounded_md()
                .child(self.0.clone()),
        )
    }
}
fn main() {
    if search::Search::probe() {
        return;
    }
    #[cfg(feature = "snap")]
    if let Ok(path) = std::env::var("RECALL_SNAP") {
        assert_eq!(std::env::var("RECALL_DEMO").unwrap(), "1");
        let kit = std::env::var("RECALL_KIT").unwrap_or_default();
        let dark = std::env::var("RECALL_LOOK").as_deref() != Ok("light");
        let init = move |cx: &mut App| {
            gpui_base::init(cx);
            kit::set(kit::Kit::named(&kit), dark, cx);
        };
        if std::env::var("RECALL_VIEW").as_deref() == Ok("kit") {
            snap::run(path, init, |window, cx| {
                let view = cx.new(|cx| gallery::Gallery::new(window, cx));
                cx.new(|cx| gpui_base::Root::new(view, window, cx))
            });
        } else {
            snap::run(path, init, |_, cx| {
                cx.new(|cx| Model {
                    focus: cx.focus_handle(),
                    data: search::Search::load(),
                    icons: search::icon_dir(),
                    scroll: Default::default(),
                })
            });
        }
        return;
    }
    // Without its window the app shows nothing, and a click in the Dock would not help.
    let app = gpui_platform::application().with_quit_mode(gpui::QuitMode::LastWindowClosed);
    app.run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(720.), px(550.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("Findhound · GPUI".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            |win, cx| {
                cx.new(|cx| {
                    let focus = cx.focus_handle();
                    focus.focus(win, cx);
                    Model {
                        focus,
                        data: search::Search::load(),
                        icons: search::icon_dir(),
                        scroll: Default::default(),
                    }
                })
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}

//! The passage a search found, beside the list, and where it can be opened. The shared
//! rules are in native/preview.rs, and native/swift has the same pane in Preview.swift.
use super::{words::Words, *};
use gpui::{ElementId, FontStyle, HighlightStyle, Role, StrikethroughStyle, UnderlineStyle};
use gpui_base::TextSelectionHandle;
use search::preview::{FOLLOW, Message, PATIENCE, Preview, Prose, when};
use std::{cell::Cell, ops::Range, rc::Rc, time::Duration};

/// How wide the list stays beside a preview.
pub(super) fn list_width(window: f32) -> f32 {
    (window * 0.38).clamp(240., 380.)
}

/// What the open preview keeps between frames.
pub(super) struct Pane {
    pub data: Preview,
    scroll: ScrollHandle,
    /// The messages once they are there, each with its part in the selection.
    texts: Vec<(Prose, TextSelectionHandle, Subscription)>,
    held: Rc<Cell<Option<usize>>>,
    /// Whether the messages are where they should start, so they can be seen.
    placed: bool,
    moving: Option<Task<()>>,
    /// Reading has taken long enough to say so.
    late: bool,
    _late: Task<()>,
    _read: Task<()>,
}
#[cfg(test)]
impl Pane {
    /// A place in the last line of the current match.
    pub fn last_line(&self) -> At {
        let message = self.scroll.bounds_for_item(self.data.at + 1).unwrap();
        message.bottom_left() + point(px(50.), self.scroll.offset().y - px(16.))
    }
}

impl Findhound {
    /// Show what a result is about, next to the list.
    pub(super) fn show(
        &mut self,
        number: usize,
        row: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.following = None;
        let (wake, woken) = signal();
        let Some(data) = self.data.preview(number, row, wake) else {
            return self.close_preview(cx);
        };
        let _read = cx.spawn(async move |this, cx| {
            woken.await;
            let _ = this.update(cx, |_, cx| cx.notify());
        });
        let _late = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(PATIENCE).await;
            let _ = this.update(cx, |this, cx| {
                if let Some(pane) = &mut this.pane {
                    pane.late = true;
                    cx.notify()
                }
            });
        });
        gpui_base::TextSelection::clear(window, cx);
        self.pane = Some(Pane {
            data,
            scroll: ScrollHandle::new(),
            texts: vec![],
            held: Default::default(),
            placed: false,
            moving: None,
            late: false,
            _late,
            _read,
        });
        cx.notify()
    }
    pub(super) fn close_preview(&mut self, cx: &mut Context<Self>) {
        self.following = None;
        self.pane = None;
        cx.notify()
    }
}

impl Findhound {
    /// Keep the preview on the picked result, once the picking pauses.
    pub(super) fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.following = None;
        if self.pane.is_none() {
            return;
        }
        self.following = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(FOLLOW).await;
            let _ = this.update_in(cx, |this, window, cx| {
                let now = (this.data.number(), this.data.pos);
                let shown = this.pane.as_ref().map(|p| (p.data.number, p.data.row));
                if shown.is_some_and(|shown| shown != now) && this.current().is_some() {
                    this.show(now.0, now.1, window, cx)
                }
            });
        }));
    }
    pub(super) fn show_picked(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.current().is_some_and(|item| item.readable()) {
            self.show(self.data.number(), self.data.pos, window, cx)
        }
    }
    /// Go to another message that has the words.
    pub(super) fn step(&mut self, by: isize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(pane) = &mut self.pane {
            pane.data.step(by);
            self.reveal(window, cx)
        }
    }

    /// Scroll the current match to the middle. The first time it is simply there.
    fn reveal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let still = still(cx);
        let Some(pane) = &mut self.pane else { return };
        // The first child is the space above.
        let Some(at) = pane.scroll.bounds_for_item(pane.data.at + 1) else {
            return;
        };
        let (view, now) = (pane.scroll.bounds(), pane.scroll.offset().y);
        let most = pane.scroll.max_offset().y.abs();
        let to = (at.center().y - view.center().y).clamp(px(0.), most);
        let first = !std::mem::replace(&mut pane.placed, true);
        if first || still {
            pane.scroll.set_offset(point(px(0.), -to));
            return cx.notify();
        }
        let start = cx.background_executor().now();
        pane.moving = Some(cx.spawn_in(window, async move |this, cx| {
            loop {
                let wait = Duration::from_millis(8);
                cx.background_executor().timer(wait).await;
                let past = cx.background_executor().now() - start;
                let share = (past.as_secs_f32() / 0.16).min(1.);
                let eased = 1. - (1. - share).powi(3);
                let going = this.update(cx, |this, cx| {
                    let pane = this.pane.as_mut()?;
                    let y = now + (-to - now) * eased;
                    pane.scroll.set_offset(point(px(0.), y));
                    cx.notify();
                    (share < 1.).then_some(())
                });
                if !matches!(going, Ok(Some(()))) {
                    return;
                }
            }
        }));
    }

    pub(super) fn preview_pane(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let pane = self.pane.as_mut()?;
        if pane.data.poll() {
            let messages = pane.data.passage.iter().flat_map(|p| &p.messages);
            pane.texts = messages
                .map(|message| {
                    let text = Prose::new(&message.text, &pane.data.terms, &pane.data.quote);
                    let part = TextSelectionHandle::new(&*text.text, cx);
                    let changed = part.refresh_window_on_change(window, cx);
                    (text, part, changed)
                })
                .collect();
        }
        if !pane.texts.is_empty() && !pane.placed {
            // Where the messages are is only known once they have been laid out.
            let this = cx.entity().downgrade();
            window.on_next_frame(move |window, cx| {
                let _ = this.update(cx, |this, cx| {
                    if this.pane.as_ref().is_some_and(|pane| !pane.placed) {
                        this.reveal(window, cx)
                    }
                });
            });
            cx.notify()
        }
        let header = self.pane_header(cx)?;
        let pane = self.pane.as_ref()?;
        let t = cx.theme().clone();
        let small = small(&t);
        let content = match &pane.data.passage {
            None => div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .id("reading")
                .role(Role::Group)
                .aria_label("Loading")
                .children(pane.late.then(spinner))
                .into_any_element(),
            Some(passage) if passage.messages.is_empty() => {
                let why = match passage.note.as_str() {
                    "" => "Open it to read it.",
                    note => note,
                };
                let say = results::nothing(Icon::FileText, "Nothing to show", why.into());
                div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .child(say)
                    .into_any_element()
            }
            Some(passage) => {
                let bar = pane.data.bar().map(|text| self.matches(pane, text, cx));
                let texts = (passage.messages.iter().enumerate())
                    .map(|(n, message)| self.message(pane, n, message, &t));
                let space = || div().h(px(8.)).into_any_element();
                let area = scroll_area("passage")
                    .track_scroll(&pane.scroll)
                    .focusable(true)
                    .flex_1()
                    .min_h_0()
                    .child(space())
                    .children(texts)
                    .child(space());
                div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .children(bar)
                    .child(area.when(!pane.placed, |el| el.opacity(0.)))
                    .into_any_element()
            }
        };
        let footnote = pane.data.footnote();
        let footnote = (!footnote.is_empty()).then(|| {
            div()
                .flex_none()
                .border_t_1()
                .border_color(t.color.border)
                .px(px(16.))
                .py(px(8.))
                .text_size(small.size)
                .line_height(small.line)
                .text_color(t.color.quiet)
                .child(footnote)
        });
        let pane = div()
            .id("preview")
            .role(Role::Group)
            .aria_label(format!("Preview of {}", pane.data.item.title))
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .child(header)
            .child(separator())
            .child(div().flex_1().min_h_0().child(content))
            .children(footnote);
        Some(pane.into_any_element())
    }

    fn pane_header(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let t = cx.theme().clone();
        let small = small(&t);
        let pane = self.pane.as_ref()?;
        let item = &pane.data.item;
        let places = pane.data.actions.iter().enumerate().map(|(n, action)| {
            let (name, place) = pane.data.names(action);
            let open = cx.listener(move |this, _, _, cx| {
                if let Some(pane) = &this.pane {
                    this.data.open_preview(&pane.data, n);
                    cx.notify()
                }
            });
            let button = button(("place", n)).name(name.clone()).on_click(open);
            let button = match t.swift() {
                // A filled button without the plain one's border.
                true => button.variant(ButtonVariant::Secondary).fit(
                    Type {
                        size: px(12.),
                        line: px(16.),
                    },
                    px(6.),
                    px(14.),
                ),
                false => button.variant(ButtonVariant::Outline).size(ButtonSize::Sm),
            };
            let button = match (action_icon(&action.icon), self.picture(&action.icon)) {
                (Some(icon), _) => button.icon(icon),
                (_, Some(path)) => button.child(app_icon(path, 24., 20.)),
                _ => button,
            };
            tooltip(("place-tip", n), name).child(button.child(place))
        });
        let places: Vec<_> = places.map(IntoElement::into_any_element).collect();
        let close = match t.swift() {
            true => tooltip("close-tip", "Close the preview  esc"),
            false => tooltip("close-tip", "Close the preview").extra(kbd("Esc").in_tooltip(true)),
        };
        let close = close.child(
            icon_button("close-preview", "Close the preview", Icon::X, &t)
                .on_click(cx.listener(|this, _, _, cx| this.close_preview(cx))),
        );
        let title = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap(px(3.))
            .child(
                div()
                    .text_size(px(14.))
                    .line_height(px(t.pick(18., 20.)))
                    .font_weight(SEMIBOLD)
                    .line_clamp(2)
                    .child(item.title.clone()),
            )
            .child(
                div()
                    .text_size(small.size)
                    .line_height(small.line)
                    .text_color(t.color.quiet)
                    .truncate()
                    .child(pane.data.facts()),
            );
        let with = pane.data.background();
        let ask = with.and_then(|with| self.ask(ask::Place::Preview, "Ask about it in", with, cx));
        let header = div()
            .flex()
            .flex_none()
            .flex_col()
            .gap(px(10.))
            .pl(px(16.))
            .pr(px(10.))
            .py(px(12.))
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(8.))
                    .child(title)
                    .child(close),
            )
            .child(div().flex().flex_wrap().gap(px(6.)).children(places))
            .children(ask);
        Some(header.into_any_element())
    }

    /// Which match is in the middle, and the way to the others.
    fn matches(&self, pane: &Pane, text: String, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let small = small(&t);
        let more = pane.data.places().len() > 1;
        let step = |id: &'static str, name: &'static str, keys: [&'static str; 3], icon, by| {
            let button = icon_button(id, name, icon, &t)
                .on_click(cx.listener(move |this, _, window, cx| this.step(by, window, cx)));
            let keys = keys.into_iter().filter(|key| !key.is_empty());
            let tip: ElementId = (id, 1usize).into();
            let tip = match t.swift() {
                true => tooltip(tip, format!("{name}  {}", keys.collect::<String>())),
                false => tooltip(tip, name)
                    .extra(kbd_group().children(keys.map(|k| kbd(k).in_tooltip(true)))),
            };
            tip.child(button)
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(2.))
            .min_h(px(32.))
            .pl(px(16.))
            .pr(px(10.))
            .text_size(small.size)
            .line_height(small.line)
            .text_color(t.color.quiet)
            .child(div().flex_1().min_w_0().child(text))
            .when(more, |el| {
                let up = step(
                    "previous",
                    "Previous match",
                    ["⇧", "⌘", "G"],
                    Icon::ChevronUp,
                    -1,
                );
                let down = step("next", "Next match", ["", "⌘", "G"], Icon::ChevronDown, 1);
                el.child(up).child(down)
            })
            .into_any_element()
    }

    fn message(&self, pane: &Pane, n: usize, message: &Message, t: &Theme) -> AnyElement {
        let c = &t.color;
        if message.skipped > 0 {
            let line = || div().flex_1().h(px(1.)).bg(c.border);
            return div()
                .flex()
                .items_center()
                .gap(px(8.))
                .px(px(16.))
                .py(px(8.))
                .text_size(px(11.))
                .line_height(px(14.))
                .text_color(c.quiet)
                .child(line())
                .child(pane.data.gap(message.skipped))
                .child(line())
                .into_any_element();
        }
        let speaker = pane.data.speaker(n).map(|speaker| {
            let label = t.pick((11., 14.), (12., 16.));
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .text_size(px(label.0))
                .line_height(px(label.1))
                .child(
                    div()
                        .font_weight(t.pick(SEMIBOLD, MEDIUM))
                        .child(speaker.to_string()),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(c.quiet)
                        .child(when(message.when)),
                )
        });
        let current = pane.data.current(n);
        let (text, part, _) = &pane.texts[n];
        let words = dressed(text, t, part.clone(), n as u64, pane.held.clone());
        div()
            .relative()
            .flex()
            .flex_col()
            .gap(px(3.))
            .pl(px(16.))
            .pr(px(14.))
            .py(px(7.))
            // Typing goes on in the search, also after a click here.
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .when(current, |el| {
                el.bg(c.hover).child(
                    div()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .left_0()
                        .w(px(3.))
                        .bg(c.primary),
                )
            })
            .children(speaker)
            .child(
                div()
                    .text_size(px(t.pick(13., 14.)))
                    .line_height(px(t.pick(18.5, 20.)))
                    .text_color(if message.hit { c.foreground } else { c.quiet })
                    .child(words.draw(t)),
            )
            .into_any_element()
    }
}

/// Details in both looks.
fn small(t: &Theme) -> Type {
    Type {
        size: t.pick(px(11.5), px(12.)),
        line: px(16.),
    }
}

/// A message in the colors of the look.
fn dressed(
    prose: &Prose,
    t: &Theme,
    handle: TextSelectionHandle,
    order: u64,
    held: Rc<Cell<Option<usize>>>,
) -> Words {
    let link = |(range, style): &(Range<usize>, search::preview::Style)| {
        Some((range.clone(), style.link.clone()?))
    };
    let looks = prose.styles.iter().map(|(range, style)| {
        let color = match (&style.link, style.faint) {
            (Some(_), _) => Some(t.color.primary),
            // Opaque, because GPUI lays this color over the text's own.
            (_, true) => Some(mix(t.color.foreground, t.color.background, 0.35)),
            _ => None,
        };
        let look = HighlightStyle {
            color,
            font_weight: (style.bold || style.heading).then_some(SEMIBOLD),
            font_style: style.italic.then_some(FontStyle::Italic),
            underline: style.link.is_some().then(|| UnderlineStyle {
                thickness: px(1.),
                ..Default::default()
            }),
            strikethrough: style.strike.then(|| StrikethroughStyle {
                thickness: px(1.),
                ..Default::default()
            }),
            ..Default::default()
        };
        (range.clone(), look)
    });
    let mark = HighlightStyle {
        background_color: Some(t.color.mark),
        ..Default::default()
    };
    let marks = prose.marks.iter().map(|range| (range.clone(), mark));
    let code = prose.styles.iter().filter(|(_, style)| style.code);
    Words {
        text: prose.text.clone().into(),
        styles: gpui::combine_highlights(looks, marks).collect(),
        fonts: code
            .map(|(range, _)| (range.clone(), t.mono.clone()))
            .collect(),
        links: prose.styles.iter().filter_map(link).collect(),
        handle,
        order,
        held,
    }
}

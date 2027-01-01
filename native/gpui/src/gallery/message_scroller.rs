use super::*;
use gpui::{Entity, SharedString, Task};
use std::time::Duration;

const ASK: [&str; 4] = [
    "Why does the chat stay where I left it?",
    "And when I send something new?",
    "Can I read older messages in the meantime?",
    "What happens at the very end?",
];
const ANSWER: [&str; 4] = [
    "Because nobody likes to lose their place. Text that comes in below you never moves \
     what you read, and older messages open up above it without a jump.",
    "Your message moves near the top, with a bit of the one before it. The answer then has \
     free room to grow into, so the page holds still while you read along.\n\nOnce the \
     answer is longer than that room, the chat follows it line by line.",
    "Yes. Scroll up at any time and the chat stops following at once. A round button brings \
     you back to the newest message when you want it.",
    "The chat follows every new line for as long as you stay there. Scroll away by a hair \
     and it lets go. Come back and it picks up again.",
];

#[derive(Clone)]
struct Line {
    me: bool,
    text: SharedString,
}
struct Page {
    lines: Vec<Line>,
    scroll: Entity<MessageScrollerState>,
    older: usize,
    sent: usize,
    writing: Option<Task<()>>,
    short: Vec<Line>,
    last_turn: Entity<MessageScrollerState>,
}

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|cx| {
        let lines: Vec<Line> = (0..3).flat_map(turn).collect();
        let short: Vec<Line> = (0..4).flat_map(turn).collect();
        let start = |lines: &[Line]| lines.iter().map(|l| l.me).collect::<Vec<_>>();
        let scroll = cx.new(|cx| MessageScrollerState::new(start(&lines), cx));
        cx.observe(&scroll, |_, _, cx| cx.notify()).detach();
        let last_turn = cx.new(|cx| {
            MessageScrollerState::new(start(&short), cx)
                .follow(false)
                .peek(px(24.))
                .open_at(OpenAt::LastTurn)
        });
        Page {
            lines,
            scroll,
            older: 0,
            sent: 0,
            writing: None,
            short,
            last_turn,
        }
    })
    .into()
}
fn turn(n: usize) -> [Line; 2] {
    let line = |me, text: &'static str| Line {
        me,
        text: text.into(),
    };
    [line(true, ASK[n % 4]), line(false, ANSWER[n % 4])]
}

impl Page {
    fn send(&mut self, cx: &mut Context<Self>) {
        let text = ANSWER[(self.sent + 3) % 4];
        let ask = Line {
            me: true,
            text: ASK[(self.sent + 3) % 4].into(),
        };
        self.sent += 1;
        self.lines.push(ask);
        self.lines.push(Line {
            me: false,
            text: "".into(),
        });
        self.scroll
            .update(cx, |scroll, cx| scroll.append([true, false], cx));
        self.writing = Some(cx.spawn(async move |this, cx| {
            let long = [text; 5].join("\n\n");
            let words: Vec<&str> = long.split_inclusive(' ').collect();
            cx.background_executor()
                .timer(Duration::from_millis(600))
                .await;
            for n in 1..=words.len() {
                let text: SharedString = words[..n].concat().into();
                let going = this.update(cx, |this, cx| {
                    let last = this.lines.len() - 1;
                    this.lines[last].text = text;
                    this.scroll
                        .update(cx, |scroll, cx| scroll.changed(last..last + 1, cx));
                    cx.notify()
                });
                if going.is_err() {
                    return;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(40))
                    .await;
            }
            let _ = this.update(cx, |this, cx| {
                this.writing = None;
                cx.notify()
            });
        }));
        cx.notify()
    }
    fn load(&mut self, cx: &mut Context<Self>) {
        let more: Vec<Line> = (self.older..self.older + 3).flat_map(turn).collect();
        self.older += 3;
        self.scroll.update(cx, |scroll, cx| {
            scroll.prepend(more.iter().map(|l| l.me), cx)
        });
        self.lines.splice(0..0, more);
        cx.notify()
    }
    fn open(&mut self, at: OpenAt, cx: &mut Context<Self>) {
        self.writing = None;
        let rows: Vec<bool> = self.lines.iter().map(|l| l.me).collect();
        self.scroll
            .update(cx, |scroll, cx| scroll.reset(rows, at, cx));
        cx.notify()
    }
}

fn line(n: usize, line: &Line) -> AnyElement {
    if line.me {
        return message(n)
            .end()
            .child(bubble(("me", n)).end().text(line.text.clone()))
            .into_any_element();
    }
    if line.text.is_empty() {
        return marker(("wait", n))
            .status()
            .shimmer()
            .text("Thinking…")
            .into_any_element();
    }
    message(n)
        .child(
            bubble(("them", n))
                .variant(BubbleVariant::Ghost)
                .text(line.text.clone()),
        )
        .into_any_element()
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let frame = |height: f32| div().relative().w(px(400.)).h(px(height));
        // On top, because the lower end fades over the corners.
        let edge = || plate(t.radius.xl).border(t.color.border);
        let act = |name: &'static str| {
            button(name)
                .label(name)
                .size(ButtonSize::Sm)
                .variant(ButtonVariant::Outline)
        };
        let lines = self.lines.clone();
        let chat = message_scroller(&self.scroll, move |n, _, _| line(n, &lines[n]))
            .padding(px(20.))
            .start_button()
            .rise()
            .busy(self.writing.is_some());
        let scroll = self.scroll.clone();
        let jump = move |n: Option<usize>| {
            let scroll = scroll.clone();
            move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
                scroll.update(cx, |scroll, cx| match n {
                    Some(n) => drop(scroll.scroll_to(n, window, cx)),
                    None => scroll.scroll_to_end(window, cx),
                })
            }
        };
        let state = self.scroll.read(cx);
        let (above, below) = state.hidden();
        let seen = state.visible();
        let info = [
            format!("Messages {} to {}", seen.start + 1, seen.end),
            match state.current_turn() {
                Some(n) => format!("Reading turn {}", n + 1),
                None => "Reading no turn".into(),
            },
            format!("More above: {}", if above { "yes" } else { "no" }),
            format!("More below: {}", if below { "yes" } else { "no" }),
            format!(
                "Follows: {}",
                if state.is_following() { "yes" } else { "no" }
            ),
        ];
        let info = div()
            .w(px(150.))
            .flex()
            .flex_col()
            .items_start()
            .gap(px(8.))
            .child(act("Send").on_click(cx.listener(|this, _, _, cx| this.send(cx))))
            .child(act("Load older").on_click(cx.listener(|this, _, _, cx| this.load(cx))))
            .child(act("To message 3").on_click(jump(Some(2))))
            .child(act("To the end").on_click(jump(None)))
            .child(
                act("Open at start")
                    .on_click(cx.listener(|this, _, _, cx| this.open(OpenAt::Start, cx))),
            )
            .child(
                act("Open at last turn")
                    .on_click(cx.listener(|this, _, _, cx| this.open(OpenAt::LastTurn, cx))),
            )
            .children(info.map(|text| {
                div()
                    .text_size(t.text.xs.size)
                    .text_color(t.color.muted_foreground)
                    .child(text)
            }));
        let short = self.short.clone();
        let second = message_scroller(&self.last_turn, move |n, _, _| line(n, &short[n]))
            .padding(px(20.))
            .gap(px(24.));
        div()
            .child(
                part("Follows, keeps its place, and gives new turns room", cx).child(
                    div()
                        .flex()
                        .items_start()
                        .gap(px(16.))
                        .child(frame(420.).child(chat).child(edge()))
                        .child(info),
                ),
            )
            .child(
                part("Opens at the last turn", cx).child(frame(220.).child(second).child(edge())),
            )
    }
}

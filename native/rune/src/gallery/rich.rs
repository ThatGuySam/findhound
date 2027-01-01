use super::*;
use kit::lucide;
use kit::shadcn::{
    Theme, attachment as att,
    bubble::{self as bub, bubble, bubble_group, bubble_with, reaction, reaction_button},
    button::{self as btn, button},
    calendar::{self as cal, DateRange, DateValue, calendar, date_picker},
    carousel::{self as slides, carousel},
    chart::{self as ch, Curves, Indicator, Kind, Stack, chart, pie, radar, radial, series, slice},
    code_block::{Mark, code_block, code_block_lines, code_line, code_note, copy_button},
    direction::{Direction, direction},
    marker::{self as mark, marker},
    message::{self as msg, message, message_group, note},
    message_scroller::{self as scroller, message_scroller},
    questionnaire::{self as quiz, choice, question, questionnaire},
    radius, text_sm, text_xs,
    trace::{Status, trace, trace_line},
    weight,
};
use rune::Tx;

const CHARTS: usize = 16;
pub struct Demo {
    one: cal::State,
    menus: cal::State,
    range: cal::State,
    two: cal::State,
    many: cal::State,
    weeks: cal::State,
    prices: cal::State,
    rtl: cal::State,
    pick: cal::State,
    pick_range: cal::State,
    decks: [slides::State; 4],
    charts: [ch::State; CHARTS],
    liked: bool,
    opened: usize,
    copied: [bool; 2],
    chat: scroller::State,
    said: Vec<(bool, String)>,
    steps: [bool; 3],
    quiz: quiz::State,
    sent: bool,
}
fn day(y: i32, m: u8, d: u8) -> DateValue {
    DateValue::new(y, m, d).expect("a real date")
}
impl Default for Demo {
    fn default() -> Self {
        let now = day(2027, 1, 14);
        let span = |a, b| Some(DateRange::new(a, b));
        let chat = [
            (true, "Can you find the note about the spring launch?"),
            (false, "Yes. It is in Planning, last edited on Tuesday."),
            (true, "What does it say about dates?"),
            (false, "The launch moves to the first week of April. Two reviews come before it, on March 9 and March 23."),
            (true, "Who owns the reviews?"),
            (false, "The note does not say. A message in the design channel offers to run the first one."),
        ];
        Self {
            one: cal::State::single(Some(now), now),
            menus: cal::State::single(Some(day(2027, 1, 20)), now),
            range: cal::State::range(span(day(2027, 1, 12), day(2027, 1, 23)), now),
            two: cal::State::range(span(day(2027, 1, 20), day(2027, 2, 9)), now),
            many: cal::State::multiple([5, 13, 14, 22].map(|d| day(2027, 1, d)), now),
            weeks: cal::State::single(None, now),
            prices: cal::State::range(span(day(2027, 1, 7), day(2027, 1, 15)), now),
            rtl: cal::State::range(span(day(2027, 1, 12), day(2027, 1, 20)), now),
            pick: cal::State::single(None, now),
            pick_range: cal::State::range(span(day(2027, 1, 20), day(2027, 2, 9)), now),
            decks: Default::default(),
            charts: Default::default(),
            liked: false,
            opened: 0,
            copied: [false; 2],
            chat: scroller::State::default(),
            said: chat.map(|(me, s)| (me, s.to_string())).into(),
            steps: [true, false, false],
            quiz: quiz::State::new(3),
            sent: false,
        }
    }
}
fn say(s: &str, style: rune::TextStyle, c: rune::Color) -> El {
    text(s).font(style).color(c)
}
fn face(letters: &str, t: &Theme) -> El {
    row().w(32.).h(32.).center().child(say(letters, text_xs(weight::MEDIUM), t.muted_foreground))
}
fn picture(hue: f32) -> El {
    row().w_full().h_full().linear_gradient(2.4, [(0., rune::oklch(0.8, 0.1, hue)), (1., rune::oklch(0.5, 0.14, hue + 50.))])
}
macro_rules! at {
    ($($f:tt)+) => { |m: &mut Model| &mut m.gallery.rich.$($f)+ };
}

pub fn stories(d: &Demo, t: &Theme, cx: &mut Cx<Model>, layer: &mut Vec<El>) -> Vec<Story> {
    let line = || row().w_full().flex_wrap().gap(16.).items_start();
    let small = text_sm(weight::REGULAR);
    let quiet = t.muted_foreground;
    let card = |e: El| e.radius(radius::LG).border(1., t.border);
    let today = day(2027, 1, 14);

    let days = line()
        .child(card(calendar("cal-one", &d.one, at!(one)).today(today).build(layer, t)))
        .child(card(calendar("cal-menus", &d.menus, at!(menus)).today(today).dropdowns(1927, 2030).build(layer, t)))
        .child(card(calendar("cal-range", &d.range, at!(range)).today(today).build(layer, t)))
        .child(card(calendar("cal-many", &d.many, at!(many)).today(today).build(layer, t)))
        .child(card(
            calendar("cal-weeks", &d.weeks, at!(weeks)).today(today).week_numbers(true)
                .disabled(|d| (18..=22).contains(&d.day())).build(layer, t),
        ))
        .child(card(
            calendar("cal-prices", &d.prices, at!(prices)).today(today).cell(44.).outside_days(false)
                .detail(|d| {
                    let weekend = matches!(d.weekday(), cal::Weekday::Saturday | cal::Weekday::Sunday);
                    Some(if weekend { "$120" } else { "$100" }.into())
                }).build(layer, t),
        ));
    let two = card(calendar("cal-two", &d.two, at!(two)).today(today).months(2).build(layer, t));
    let pickers = line()
        .child(date_picker(calendar("pick-one", &d.pick, at!(pick)).today(today)).build(layer, t))
        .child(date_picker(calendar("pick-range", &d.pick_range, at!(pick_range)).today(today).months(2)).build(layer, t))
        .child(date_picker(calendar("pick-off", &d.pick, at!(pick))).disabled(true).build(layer, t));

    let plate = |n: usize, h: Option<f32>, size: f32| {
        let e = col().w_full().center().radius(radius::XL).fill(t.card).border(1., t.border);
        let e = if let Some(h) = h { e.h(h) } else { e.aspect_ratio(1.) };
        e.child(say(&n.to_string(), kit::font(size, size * 1.1, weight::SEMIBOLD), t.card_foreground))
    };
    let place = |i: usize| say(&format!("Slide {} of 5", d.decks[i].selected() + 1), small, quiet);
    let carousels = row().w_full().gap(112.).px(48.).items_start()
        .child(
            col().w(200.).gap(8.).items_center()
                .child(carousel("deck-one", &d.decks[0], (1..=5).map(|n| plate(n, None, 36.))).build(at!(decks[0]), t))
                .child(place(0)),
        )
        .child(col().w(270.).child(
            carousel("deck-three", &d.decks[1], (1..=5).map(|n| plate(n, None, 24.))).basis(1. / 3.).build(at!(decks[1]), t),
        ));
    let carousels2 = row().w_full().gap(112.).px(48.).pt(48.).pb(48.).items_start()
        .child(col().w(200.).child(
            carousel("deck-down", &d.decks[2], (1..=5).map(|n| plate(n, Some(92.), 24.)))
                .basis(0.5).vertical(200.).build(at!(decks[2]), t),
        ))
        .child(col().w(270.).child(
            carousel("deck-rtl", &d.decks[3], (1..=5).map(|n| plate(n, None, 24.))).basis(0.5).rtl(true).build(at!(decks[3]), t),
        ));

    let months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun"];
    let c = t.chart;
    let desktop = || series("Desktop", c[0], [186., 305., 237., 73., 209., 214.]);
    let mobile = || series("Mobile", c[1], [80., 200., 120., 190., 130., 140.]);
    let both = || [desktop(), mobile()];
    let bare = |k: &str, kind: Kind, s: Vec<ch::Series>| chart(k.to_string(), kind, months, s).size(300., 180.);
    macro_rules! draw {
        ($i:expr, $c:expr) => {{
            $c.build(&d.charts[$i], at!(charts[$i]), cx, t)
        }};
    }
    let replay = button("replay", "Replay").variant(btn::Variant::Outline).size(btn::Size::Sm).icon(&lucide::ROTATE_CCW)
        .on_press(|m: &mut Model, _: &mut Tx| m.gallery.rich.charts.iter_mut().for_each(ch::State::replay)).build(t);
    let bars = line()
        .child(draw!(0, bare("c-bar", Kind::Bar, both().into()).cursor(true).legend(true)))
        .child(draw!(1, bare("c-stack", Kind::Bar, both().into()).stack(Stack::Sum).legend(true)))
        .child(draw!(2, bare("c-label", Kind::Bar, vec![desktop()]).labels(true).indicator(Indicator::Line)))
        .child(draw!(3, bare("c-flat", Kind::Bar, vec![desktop()]).horizontal(true).labels(true).colors(c)))
        .child(draw!(4, bare("c-minus", Kind::Bar, vec![series("Change", c[1], [186., 205., -207., 173., -209., 214.])]).colors([c[0], c[0], c[1], c[0], c[1], c[0]])));
    let lines = line()
        .child(draw!(5, bare("c-line", Kind::Line, both().into()).cursor(true).indicator(Indicator::Line)))
        .child(draw!(6, bare("c-step", Kind::Line, vec![desktop()]).curves(Curves::Step)))
        .child(draw!(7, bare("c-dots", Kind::Line, vec![desktop()]).dots(true).labels(true)))
        .child(draw!(8, bare("c-straight", Kind::Line, both().into()).curves(Curves::Linear).y_axis(true).indicator(Indicator::Dashed)));
    let areas = line()
        .child(draw!(9, bare("c-area", Kind::Area, both().into()).stack(Stack::Sum).gradient(true).cursor(true)))
        .child(draw!(10, bare("c-share", Kind::Area, vec![
            mobile().icon(&lucide::SMARTPHONE), desktop().icon(&lucide::MONITOR),
        ]).stack(Stack::Share).y_axis(true).legend(true)));
    let parts = || {
        let names = ["Chrome", "Safari", "Firefox", "Edge", "Other"];
        names.into_iter().zip([275., 200., 187., 173., 90.]).zip(c).map(|((n, v), c)| slice(n, c, v)).collect::<Vec<_>>()
    };
    let pies = line()
        .child(draw!(11, pie("c-pie", parts()).size(250.).labels(true).legend(true)))
        .child(draw!(12, pie("c-donut", parts()).size(210.).donut(50.).gaps(true).grow_hovered(true).center("925", "Visitors")))
        .child(draw!(13, radar("c-radar", months, both()).size(210.).dots(true).legend(true)))
        .child(draw!(14, radial("c-radial", parts()).size(210.).radii(25., 95.)))
        .child(draw!(15, radial("c-score", [slice("Safari", c[1], 200.)]).size(210.).radii(80., 90.).arc(0., 250.).rounded(true).center("200", "Visitors")));
    let tips = line().children([Indicator::Dot, Indicator::Line, Indicator::Dashed, Indicator::None].map(|m| {
        let e = |l: &str, v: &str, c| ch::Entry { label: l.into(), value: v.into(), color: c, icon: None };
        ch::tooltip(Some("Tuesday".into()), vec![e("Running", "380", c[0]), e("Swimming", "1,420", c[1])], m, t)
    })).children([Indicator::Line, Indicator::Dashed].map(|m| {
        let e = ch::Entry { label: "Desktop".into(), value: "186".into(), color: c[0], icon: None };
        ch::tooltip(Some("January".into()), vec![e], m, t)
    }));

    let kinds = [
        ("Default", bub::Variant::Default),
        ("Secondary", bub::Variant::Secondary),
        ("Muted", bub::Variant::Muted),
        ("Tinted", bub::Variant::Tinted),
        ("Outline", bub::Variant::Outline),
        ("Destructive", bub::Variant::Destructive),
        ("Ghost, for long answers that use the whole width without a box", bub::Variant::Ghost),
    ];
    let open = |m: &mut Model, _: &mut Tx| m.gallery.rich.opened += 1;
    let like = |m: &mut Model, _: &mut Tx| m.gallery.rich.liked ^= true;
    let bubbles = row().w_full().gap(32.).items_start()
        .child(bubble_group(kinds.map(|(n, v)| bubble(n).variant(v).build(t))).grow(1.).w(0.))
        .child(
            col().grow(1.).w(0.).gap(8.)
                .child(bubble("Did the draft reach you?").variant(bub::Variant::Muted).build(t))
                .child(bubble("It did. I left two comments on the second page and fixed a date.").align(bub::Align::End).build(t))
                .child(
                    bubble("Great, thank you!").variant(bub::Variant::Muted)
                        .reactions([reaction("👍", t), reaction("🎉", t)]).build(t),
                )
                .child(row().h(12.))
                .child(
                    bubble("Shall we send it?").variant(bub::Variant::Tinted).align(bub::Align::End)
                        .reactions([reaction_button("like", if d.liked { "👍 2" } else { "👍 1" }, like, t)])
                        .reactions_at(false, true).build(t),
                )
                .child(row().h(12.))
                .child(bubble("Press me: a bubble can be a button").variant(bub::Variant::Outline).on_press("bubble-press", open).build(t))
                .child(
                    bubble_with(row().gap(8.).center_y()
                        .child(kit::glyph(&lucide::FILE_TEXT, 16., bub::Variant::Secondary.ink(t)))
                        .child(say("Your own content", small, bub::Variant::Secondary.ink(t))))
                        .variant(bub::Variant::Secondary).build(t),
                ),
        );
    let messages = col().w(520.).gap(24.)
        .child(
            message([bubble("The notes are ready. I grouped them by week.").variant(bub::Variant::Muted).build(t)])
                .avatar(face("AK", t)).header("Avery").footer(note("Yesterday", t)).build(t),
        )
        .child(
            message([
                bubble("Perfect.").align(bub::Align::End).build(t),
                bubble("Can you also add the open questions?").align(bub::Align::End).build(t),
            ]).align(msg::Align::End).avatar(face("ME", t)).footer(note("Read", t)).build(t),
        )
        .child(message_group([
            message([bubble("One person").variant(bub::Variant::Muted).build(t)]).avatar(row().w(32.).fill(t.background)).build(t),
            message([bubble("Two messages, one avatar").variant(bub::Variant::Muted).build(t)]).avatar(face("BN", t)).build(t),
        ]))
        .child({
            let b = |k: &str, i, n: &str| btn::icon_button(k, i, n).variant(btn::Variant::Ghost).size(btn::Size::IconXs).on_press(open).build(t);
            message([bubble("A ghost message reads like a page. Its buttons sit in the footer.").variant(bub::Variant::Ghost).build(t)])
                .ghost(true).footer(row().gap(4.).child(b("m-copy", &lucide::COPY, "Copy")).child(b("m-up", &lucide::THUMBS_UP, "Good")).child(b("m-down", &lucide::THUMBS_DOWN, "Bad"))).build(t)
        });
    let markers = col().w(420.).gap(20.)
        .child(marker("Explored 4 files").icon(&lucide::SEARCH).build(t))
        .child(marker("Compacting conversation").spinner(true).build(t))
        .child(marker("Thinking about the question").running(true).build(t))
        .child(marker("Open the pull request").icon(&lucide::GIT_BRANCH).on_press("marker-link", open).build(t))
        .child(marker("Today").variant(mark::Variant::Separator).build(t))
        .child(marker("Worked for 42 seconds").variant(mark::Variant::Border).build(t));

    let act = |k: &str| att::action(format!("{k}-x"), &lucide::X, "Remove", open, t);
    let file = |k: &str, n: &str| att::attachment(k, n).icon(&lucide::FILE_TEXT);
    let states = line()
        .child(file("a-idle", "brief.pdf").state(att::State::Idle).description("PDF · 1.2 MB").actions([act("a-idle")]).build(t))
        .child(file("a-up", "photos.zip").state(att::State::Uploading).description("Uploading · 64%").actions([act("a-up")]).build(t))
        .child(file("a-work", "budget.xlsx").state(att::State::Processing).description("Reading").actions([act("a-work")]).build(t))
        .child(file("a-bad", "movie.mov").state(att::State::Error).description("Too large").actions([act("a-bad")]).build(t))
        .child(file("a-done", "a very long name for a report.pdf").description("PDF · 820 KB").on_press(open).actions([act("a-done")]).build(t).w(240.))
        .child(file("a-sm", "notes.md").size(att::Size::Sm).description("Small").build(t))
        .child(file("a-xs", "todo.txt").size(att::Size::Xs).build(t));
    let tall = line()
        .child(att::attachment("v-img", "sunrise.png").vertical(true).image(picture(40.)).description("PNG · 2 MB").actions([act("v-img")]).build(t))
        .child(att::attachment("v-up", "harbor.png").vertical(true).state(att::State::Uploading).image(picture(220.)).description("42%").build(t))
        .child(file("v-doc", "plan.pdf").vertical(true).description("PDF").on_press(open).build(t))
        .child(att::attachment("v-bare", "").vertical(true).image(picture(140.)).on_press(open).build(t));
    let strip = col().w(440.).child(att::attachment_group("a-group", (1..=6).map(|n| {
        file(&format!("g-{n}"), &format!("chapter-{n}.pdf")).description("PDF · 300 KB").on_press(open).build(t)
    })));

    let rows = d.said.iter().enumerate().map(|(i, (me, s))| {
        let side = if *me { bub::Align::End } else { bub::Align::Start };
        let v = if *me { bub::Variant::Default } else { bub::Variant::Muted };
        message([bubble(s.clone()).variant(v).align(side).build(t)]).align(side).build(t).key(format!("said-{i}"))
    });
    let more = |m: &mut Model, _: &mut Tx| {
        let n = m.gallery.rich.said.len();
        m.gallery.rich.said.push((n % 2 == 0, format!("Message {}. The list follows it if you were at the bottom.", n + 1)));
    };
    let chat = col().w(440.).gap(12.)
        .child(card(col().h(280.).px(16.).child(
            message_scroller("chat", &d.chat, rows).pad(16.).start_button(true).build(at!(chat), t),
        )))
        .child(button("more", "Add a message").variant(btn::Variant::Outline).size(btn::Size::Sm).on_press(more).build(t).self_start());

    let step = |i: usize| move |m: &mut Model, on: bool, _: &mut Tx| m.gallery.rich.steps[i] = on;
    let tools = trace([
        trace_line("Searched the notes").icon(&lucide::SEARCH).description("12 results").build(t),
        trace_line("Ran the tests").icon(&lucide::TERMINAL).status(Status::Error).description("2 failed").build(t),
        trace_line("Opened the page").icon(&lucide::GLOBE).on_press("trace-link", open).build(t),
    ]);
    let traces = col().w(440.).gap(16.)
        .child(trace_line("Worked for 1m 12s").collapsible("trace-a", d.steps[0], tools, step(0), t))
        .child(trace_line("Thought about the plan").icon(&lucide::BRAIN).description("8s").collapsible(
            "trace-b", d.steps[1],
            text("The dates come from two places. The note is newer, so it wins.").font(kit::font(14., 22.75, 400.)).color(quiet).wrap(),
            step(1), t,
        ))
        .child(trace_line("Could not read the file").icon(&lucide::CIRCLE_ALERT).status(Status::Error).collapsible(
            "trace-c", d.steps[2], say("Permission denied", small, quiet), step(2), t,
        ))
        .child(trace([
            trace_line("Editing the summary").spinner(true).status(Status::Running).build(t),
            trace_line("Check the links").icon(&lucide::CIRCLE).status(Status::Pending).build(t),
        ]));

    let src = "export function greet(name: string) {\n  return `Hello, ${name}!`\n}";
    let copied = |i: usize| move |m: &mut Model, on: bool, _: &mut Tx| m.gallery.rich.copied[i] = on;
    let copy = |k: &str, i: usize| copy_button(k, src, d.copied[i], copied(i), t);
    let diff = code_block_lines("code-diff", [
        code_line("{"),
        code_line("  \"name\": \"notes\","),
        code_line("  \"version\": \"1.4.0\",").mark(Mark::Removed),
        code_line("  \"version\": \"1.5.0\",").mark(Mark::Added),
        code_line("  \"private\": true").mark(Mark::Highlighted).ink(13..17, rune::oklch(0.6, 0.15, 250.)),
        code_line("}"),
    ]);
    let blocks = row().w_full().gap(16.).items_start()
        .child(col().grow(1.).w(0.).gap(16.)
            .child(code_block("code-plain", src).actions([copy("copy-0", 0)]).build(t))
            .child(code_block("code-title", src).title_icon(&lucide::FILE_TEXT, "greet.ts").actions([copy("copy-1", 1)]).line_numbers(1).build(t))
            .child(code_block("code-bad", "Error: cannot find module './notes'\n    at load (main.js:14:9)").title("Build failed").destructive(true).small(true).build(t)))
        .child(col().grow(1.).w(0.).gap(16.)
            .child(diff.line_numbers(9).footer(code_note("1 added, 1 removed", t)).build(t))
            .child(code_block("code-long", "curl https://example.com/a/very/long/address --header 'Accept: application/json' --output result.json").small(true).build(t))
            .child(code_block("code-wrap", "curl https://example.com/a/very/long/address --header 'Accept: application/json' --output result.json").small(true).wrap(true).build(t))
            .child(code_block("code-tall", &(1..=12).map(|n| format!("step {n}")).collect::<Vec<_>>().join("\n")).small(true).max_h(90.).build(t)));

    let ask = [
        question("What are you working on?", [
            choice("site", "A website").description("Pages, a blog or a shop"),
            choice("app", "An app").description("For a phone or a computer"),
            choice("other", "Something else"),
        ]).description("This sets up the first project."),
        question("Which tools do you use?", [
            choice("editor", "A code editor"), choice("design", "A design tool"), choice("sheet", "A spreadsheet"),
            choice("none", "Nothing yet").disabled(true),
        ]).multiple().freeform("Another tool"),
        question("Anything else we should know?", []).optional().freeform("Write a short note"),
    ];
    let form = col().w(440.).gap(12.)
        .child(
            questionnaire("quiz", &d.quiz, ask, at!(quiz)).shortcuts(quiz::Shortcuts::Letters)
                .on_submit(|m: &mut Model, _| m.gallery.rich.sent = true).build(t),
        )
        .children(d.sent.then(|| say("Sent. Thank you.", small, quiet)));
    let rtl = direction(Direction::Rtl, row().w_full().gap(24.).items_start()
        .child(card(calendar("cal-rtl", &d.rtl, at!(rtl)).today(today).build(layer, t)))
        .child(col().grow(1.).w(0.).gap(16.)
            .child(message([bubble("مرحبا! كيف يمكنني المساعدة؟").variant(bub::Variant::Muted).build(t)]).avatar(face("س", t)).build(t))
            .child(message([bubble("ابحث عن ملاحظاتي").align(bub::Align::End).build(t)]).align(msg::Align::End).build(t))
            .child(trace_line("بحث في الملاحظات").icon(&lucide::SEARCH).collapsible("trace-rtl", d.steps[1], say("١٢ نتيجة", small, quiet), step(1), t))
            .child(marker("اليوم").variant(mark::Variant::Separator).build(t))));
    vec![
        story("Calendar", days),
        story("Calendar, two months", two),
        story("Date picker", pickers),
        story("Carousel", carousels),
        story("Carousel, vertical and right to left", carousels2),
        story("Chart, bars", col().w_full().gap(16.).items_start().child(replay).child(bars)),
        story("Chart, lines", lines),
        story("Chart, areas", areas),
        story("Chart, pie, radar and radial", pies),
        story("Chart tooltip", tips),
        story("Bubble", bubbles),
        story("Message", messages),
        story("Marker", markers),
        story("Attachment", states),
        story("Attachment, vertical", tall),
        story("Attachment group", strip),
        story("Message scroller", chat),
        story("Trace", traces),
        story("Code block", blocks),
        story("Questionnaire", form),
        story("Direction", rtl),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Key, KeyEvent, Mods, Runtime};

    /// One of each part with its own state, so every test drives a real layout.
    struct App {
        cal: cal::State,
        pick: cal::State,
        deck: slides::State,
        chart: ch::State,
        quiz: quiz::State,
        sent: usize,
        copied: bool,
        open: bool,
    }
    fn view(a: &App, cx: &mut Cx<App>) -> El {
        let t = &Theme::new(false);
        let mut layer = vec![];
        let ask = [
            question("One", [choice("a", "A"), choice("b", "B")]),
            question("Many", [choice("c", "C"), choice("d", "D").disabled(true), choice("e", "E")]).multiple(),
            question("Free", []).optional().freeform("Write"),
        ];
        let plates = (0..4).map(|_| row().w_full().h(60.));
        let page = col().w_full().gap(20.)
            .child(calendar("cal", &a.cal, |a: &mut App| &mut a.cal).dropdowns(2020, 2030)
                .disabled(|d| d.day() == 20).build(&mut layer, t))
            .child(date_picker(calendar("pick", &a.pick, |a: &mut App| &mut a.pick)).build(&mut layer, t))
            .child(row().w(200.).child(carousel("deck", &a.deck, plates).basis(0.5).build(|a: &mut App| &mut a.deck, t)))
            .child(chart("chart", Kind::Bar, ["a", "b", "c"], [series("n", t.chart[0], [1., 2., 3.])]).size(300., 120.)
                .build(&a.chart, |a: &mut App| &mut a.chart, cx, t))
            .child(questionnaire("quiz", &a.quiz, ask, |a: &mut App| &mut a.quiz).shortcuts(quiz::Shortcuts::Letters)
                .on_submit(|a: &mut App, _| a.sent += 1).build(t))
            .child(copy_button("copy", "x", a.copied, |a: &mut App, on, _| a.copied = on, t))
            .child(trace_line("Worked").collapsible("trace", a.open, text("Inside").key("inside"), |a: &mut App, on, _| a.open = on, t));
        row().w_full().h_full().items_start().px(100.).py(20.).child(page).children(layer)
    }
    type Rig = Runtime<App>;
    fn rig() -> Rig {
        let now = day(2027, 1, 14);
        let mut rt = Runtime::new(
            App {
                cal: cal::State::single(Some(now), now),
                pick: cal::State::single(None, now),
                deck: Default::default(),
                chart: Default::default(),
                quiz: quiz::State::new(3),
                sent: 0,
                copied: false,
                open: false,
            },
            view, (800., 1400.), Env::new(true, 1.0),
        );
        wait(&mut rt, 0.5);
        rt
    }
    fn wait(rt: &mut Rig, secs: f32) {
        (0..(secs * 30.) as usize).for_each(|_| { rt.frame(1. / 30.); });
    }
    fn find(rt: &Rig, key: &str) -> Option<[f32; 4]> {
        rt.elements().iter().find(|e| e.key.as_deref() == Some(key) && !e.exiting).map(|e| e.rect.into())
    }
    fn tap(rt: &mut Rig, key: &str) {
        let r = find(rt, key).unwrap_or_else(|| panic!("no {key}"));
        let (x, y) = (r[0] + r[2] / 2., r[1] + r[3] / 2.);
        rt.pointer_down(x, y);
        rt.frame(1. / 30.);
        rt.pointer_up(x, y);
        wait(rt, 0.6);
    }
    fn focused(rt: &Rig) -> String {
        rt.elements().iter().find(|e| e.focused).and_then(|e| e.key.clone()).unwrap_or_default()
    }
    fn event(rt: &mut Rig, key: Key, mods: Mods) {
        rt.key(KeyEvent { key, mods });
        wait(rt, 0.5);
    }
    fn press(rt: &mut Rig, key: Key) {
        event(rt, key, Mods::default());
    }
    fn focus(rt: &mut Rig, key: &str) {
        for _ in 0..40 {
            if focused(rt) == key {
                return;
            }
            press(rt, Key::Tab);
        }
        panic!("Tab never reached {key}");
    }

    #[test]
    fn calendar_moves_by_keyboard_and_skips_disabled_days() {
        let mut rt = rig();
        focus(&mut rt, "cal-day-2027-01-14");
        press(&mut rt, Key::Right);
        press(&mut rt, Key::Enter);
        assert_eq!(rt.state.cal.selected(), Some(day(2027, 1, 15)));
        // The same day again clears it.
        press(&mut rt, Key::Enter);
        assert_eq!(rt.state.cal.selected(), None);
        tap(&mut rt, "cal-day-2027-01-20");
        assert_eq!(rt.state.cal.selected(), None);
        tap(&mut rt, "cal-next-month");
        assert!(find(&rt, "cal-day-2027-02-28").is_some());
    }
    #[test]
    fn calendar_modes() {
        let mut rt = rig();
        rt.state.cal = cal::State::multiple([day(2027, 1, 5)], day(2027, 1, 1));
        wait(&mut rt, 0.1);
        tap(&mut rt, "cal-day-2027-01-07");
        tap(&mut rt, "cal-day-2027-01-05");
        assert_eq!(rt.state.cal.dates(), [day(2027, 1, 7)]);
        rt.state.cal = cal::State::range(None, day(2027, 1, 1));
        wait(&mut rt, 0.1);
        tap(&mut rt, "cal-day-2027-01-12");
        tap(&mut rt, "cal-day-2027-01-08");
        assert_eq!(rt.state.cal.selected_range(), Some(DateRange::new(day(2027, 1, 8), day(2027, 1, 12))));
    }
    #[test]
    fn date_picker_closes_on_a_date_and_on_escape() {
        let mut rt = rig();
        tap(&mut rt, "pick-popover-trigger");
        tap(&mut rt, "pick-day-2027-01-06");
        assert_eq!(rt.state.pick.selected(), Some(day(2027, 1, 6)));
        assert!(find(&rt, "pick-day-2027-01-06").is_none());
        tap(&mut rt, "pick-popover-trigger");
        assert!(find(&rt, "pick-day-2027-01-06").is_some());
        press(&mut rt, Key::Escape);
        assert!(find(&rt, "pick-day-2027-01-06").is_none());
    }
    #[test]
    fn carousel_stops_at_both_ends() {
        let mut rt = rig();
        assert!(!rt.state.deck.can_go_back() && rt.state.deck.can_go_forward());
        tap(&mut rt, "deck-next");
        assert_eq!(rt.state.deck.selected(), 1);
        press(&mut rt, Key::Right);
        assert!(rt.state.deck.can_go_back() && !rt.state.deck.can_go_forward());
        press(&mut rt, Key::Right);
        assert_eq!(rt.state.deck.selected(), 2);
        press(&mut rt, Key::Left);
        assert_eq!(rt.state.deck.selected(), 1);
    }
    #[test]
    fn chart_tooltip_follows_the_arrow_keys() {
        let mut rt = rig();
        focus(&mut rt, "chart-plot");
        press(&mut rt, Key::Right);
        press(&mut rt, Key::Right);
        assert_eq!(rt.state.chart.hovered(), Some(1));
        press(&mut rt, Key::Escape);
        assert_eq!(rt.state.chart.hovered(), None);
    }
    #[test]
    fn questionnaire_asks_validates_and_submits() {
        let mut rt = rig();
        tap(&mut rt, "quiz-next");
        assert!(find(&rt, "quiz-error").is_some());
        assert_eq!(rt.state.quiz.current(), 0);
        tap(&mut rt, "quiz-0-b");
        assert!(find(&rt, "quiz-error").is_none());
        tap(&mut rt, "quiz-next");
        for c in ["a", "b", "c"] {
            press(&mut rt, Key::Text(c.into()));
        }
        // B is disabled, so only the first and last are picked.
        assert_eq!(rt.state.quiz.answers()[1].picked(), ["c", "e"]);
        tap(&mut rt, "quiz-next");
        tap(&mut rt, "quiz-skip");
        assert!(rt.state.quiz.answers()[2].skipped());
        assert_eq!(rt.state.sent, 1);
        tap(&mut rt, "quiz-previous");
        assert_eq!(rt.state.quiz.answers()[1].picked(), ["c", "e"]);
    }
    #[test]
    fn copy_button_turns_back_and_trace_toggles() {
        let mut rt = rig();
        tap(&mut rt, "copy");
        assert!(rt.state.copied);
        wait(&mut rt, 2.);
        assert!(!rt.state.copied);
        tap(&mut rt, "trace-trigger");
        assert!(rt.state.open);
        press(&mut rt, Key::Enter);
        assert!(!rt.state.open);
    }
}

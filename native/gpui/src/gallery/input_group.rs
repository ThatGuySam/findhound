use super::*;

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    still_page(draw, cx)
}

fn draw(window: &mut Window, cx: &mut App) -> AnyElement {
    use ButtonSize as S;
    let words = window.use_keyed_state("words", cx, |_, _| 0usize);
    let count = *words.read(cx);
    let t = cx.theme().clone();
    let small = |id: &'static str, size| input_group_button(id, size, cx);
    let hint = |text: &'static str| input(text).placeholder(text);
    let all = |title, groups: Vec<InputGroup>| {
        let list = div().w(px(384.)).flex().flex_col().gap(px(12.));
        part(title, cx).child(list.children(groups))
    };
    let key = |keys: &'static str| {
        div()
            .flex()
            .items_center()
            .h(px(20.))
            .px(px(5.))
            .rounded(px(5.))
            .bg(t.color.muted)
            .text_size(t.text.xs.size)
            .child(keys)
    };
    let icons = vec![
        input_group("search")
            .input(hint("Search..."))
            .start(addon().icon(Icon::Search))
            .end(addon().text("12 results")),
        input_group("mail")
            .input(hint("Enter your email").invalid(true))
            .start(addon().icon(Icon::Mail)),
        input_group("card")
            .input(hint("Card number"))
            .start(addon().icon(Icon::CreditCard))
            .end(addon().icon(Icon::Check)),
        input_group("stars")
            .input(hint("Disabled").disabled(true))
            .end(addon().icon(Icon::Star).icon(Icon::Info)),
    ];
    let words_ = vec![
        input_group("money")
            .input(hint("0.00"))
            .start(addon().text("$"))
            .end(addon().text("USD")),
        input_group("site")
            .input(hint("example.com"))
            .start(addon().text("https://"))
            .end(addon().text(".com")),
    ];
    let buttons = vec![
        input_group("copy")
            .input(input("link").value("https://x.com/shadcn").readonly(true))
            .end(addon().snug(small("do-copy", S::IconXs).icon(Icon::Copy).name("Copy"))),
        input_group("go").input(hint("Type to search...")).end(
            addon().snug(
                small("do-search", S::Xs)
                    .variant(ButtonVariant::Secondary)
                    .label("Search"),
            ),
        ),
        input_group("keys")
            .input(hint("Search by key"))
            .start(addon().icon(Icon::Search))
            .end(addon().snug(key("⌘K"))),
    ];
    let more = words.clone();
    let rows = vec![
        input_group("name")
            .input(hint("Enter your name"))
            .above(addon().text("Full Name")),
        input_group("amount")
            .input(hint("Enter amount"))
            .below(addon().text("USD")),
        input_group("comment")
            .textarea(
                textarea("comment")
                    .placeholder("Write a comment...")
                    .on_change(move |text, _, cx| {
                        let count = text.chars().count();
                        more.update(cx, |words, cx| {
                            *words = count;
                            cx.notify()
                        })
                    }),
            )
            .below(
                addon().text(format!("{count}/280")).space().child(
                    small("post", S::Sm)
                        .variant(ButtonVariant::Default)
                        .label("Post"),
                ),
            ),
        input_group("code")
            .textarea(
                textarea("code")
                    .mono()
                    .min_height(px(100.))
                    .value("console.log('Hello, world!');"),
            )
            .above(
                addon()
                    .line()
                    .icon(Icon::FileCode)
                    .text("script.js")
                    .space()
                    .child(small("again", S::IconXs).icon(Icon::RefreshCw).name("Run"))
                    .child(small("copy2", S::IconXs).icon(Icon::Copy).name("Copy")),
            )
            .below(
                addon().line().text("Line 1, Column 1").space().child(
                    small("run", S::Sm)
                        .variant(ButtonVariant::Default)
                        .label("Run")
                        .trailing(Icon::CornerDownLeft),
                ),
            ),
    ];
    div()
        .child(all("Icons", icons))
        .child(all("Text", words_))
        .child(all("Buttons and keys", buttons))
        .child(all("Rows above and below", rows))
        .into_any_element()
}

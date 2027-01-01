use super::*;
use kit::lucide;
use kit::shadcn::{
    Theme,
    accordion::{self, accordion},
    breadcrumb::breadcrumb,
    button::{self, button, icon_button},
    card::{self, card},
    collapsible::collapsible,
    item::{self, item},
    pagination::pagination,
    radius,
    resizable::{Split, panel, resizable},
    scroll_area::{Axes, Scroller, Show, scroll_area},
    sidebar::{self, menu_item, sidebar, sub_item},
    table::{self, cell, column, line, table},
    tabs::{self, tab, tabs},
    text_sm, text_xs, weight,
};
use rune::{TextEdit, Tx, el};

pub struct Demo {
    faq: Vec<String>,
    many: Vec<String>,
    starred: bool,
    tab: [usize; 5],
    rows: Vec<usize>,
    page: usize,
    scroll: [Scroller; 3],
    split: [Split; 3],
    bar: bool,
    bars: [bool; 3],
    nav: &'static str,
    nav_open: bool,
    help_open: bool,
    sheet: bool,
    find: TextEdit,
}
impl Default for Demo {
    fn default() -> Self {
        Self {
            faq: vec!["ship".into()],
            many: vec!["a".into(), "b".into()],
            starred: false,
            tab: [0; 5],
            rows: vec![1],
            page: 5,
            scroll: Default::default(),
            split: [Split::new(&[0.5, 0.5]), Split::new(&[0.25, 0.75]), Split::new(&[0.3, 0.4, 0.3])],
            bar: true,
            bars: [true, true, false],
            nav: "models",
            nav_open: true,
            help_open: true,
            sheet: false,
            find: TextEdit::new(""),
        }
    }
}
fn ours(m: &mut Model) -> &mut Demo {
    &mut m.gallery.layout
}
fn nothing(_: &mut Model, _: &mut Tx) {}

pub fn stories(d: &Demo, t: &Theme, cx: &mut Cx<Model>, layer: &mut Vec<El>) -> Vec<Story> {
    // Tooltips of a narrow sidebar look like shadcn's.
    let style = text_xs(weight::REGULAR);
    cx.help_look(
        rune::HelpLook::system(t.dark)
            .fill(t.foreground)
            .ink(t.background)
            .ring(0., t.border)
            .shadows([])
            .fade(0.15, 0.15, 0.95)
            .radius(radius::MD)
            .padding(12., 6.)
            .font(style)
            .on_focus(true),
    );
    vec![
        story("Card", cards(t)),
        story("Card, lines and spacing", more_cards(t)),
        story("Item", items(t)),
        story("Item, sizes", item_sizes(t)),
        story("Item, group", item_group(t)),
        story("Accordion", faq(d, t)),
        story("Accordion, multiple", faq_many(d, t)),
        story("Collapsible", starred(d, t)),
        story("Tabs", all_tabs(d, t)),
        story("Tabs, line", line_tabs(d, t)),
        story("Tabs, vertical", vertical_tabs(d, t)),
        story("Table", invoices(t)),
        story("Table, selection", tasks(d, t)),
        story("Table, empty", no_rows(t)),
        story("Breadcrumb", crumbs(t)),
        story("Pagination", paging(d, t)),
        story("Scroll area", scrolls(d, t)),
        story("Resizable", splits(d, t)),
        story("Sidebar, icon", framed(big_sidebar(d, t, layer), 600., t)),
        story("Sidebar, floating", framed(small_sidebar(d, 0, t, layer), 260., t)),
        story("Sidebar, inset", framed(small_sidebar(d, 1, t, layer), 260., t)),
        story("Sidebar, right, offcanvas", framed(small_sidebar(d, 2, t, layer), 260., t)),
        story("Sidebar, not collapsible", framed(fixed_sidebar(t, layer), 300., t)),
        story("Sidebar, sheet", sheet(d, t, layer)),
    ]
}
fn say(s: &str, t: &Theme) -> El {
    text(s).font(text_sm(weight::REGULAR)).color(t.foreground).wrap()
}
fn quiet(s: &str, t: &Theme) -> El {
    text(s).font(text_sm(weight::REGULAR)).color(t.muted_foreground)
}
fn small(key: &str, label: &str, t: &Theme) -> El {
    button(key, label).size(button::Size::Sm).variant(button::Variant::Outline).on_press(nothing).build(t)
}
fn cards(t: &Theme) -> El {
    let plan = card()
        .title("Team plan")
        .description("Everyone in the workspace can edit.")
        .action(small("change", "Change", t))
        .content(say("8 of 10 seats are in use. Seats you add now are billed from today.", t))
        .footer(
            row()
                .gap(8.)
                .child(button("add", "Add seats").on_press(nothing).build(t))
                .child(button("no", "Cancel").variant(button::Variant::Ghost).on_press(nothing).build(t)),
        );
    let plain = card().content(say("A card with content only.", t));
    col().w_full().max_w(420.).gap(16.).child(plan.build(t)).child(plain.build(t))
}
fn more_cards(t: &Theme) -> El {
    let setting = |title: &str, about: &str, key: &str| {
        let words = col().grow(1.).min_w(0.).gap(2.).child(say(title, t)).child(quiet(about, t).wrap());
        row().w_full().px(24.).py(12.).gap(16.).center_y().child(words).child(small(key, "Edit", t))
    };
    let rows = col()
        .child(setting("Language", "Used in menus and dates", "lang"))
        .child(card::divider(t))
        .child(setting("Backups", "Every night at 2:00", "backup"))
        .child(card::divider(t))
        .child(setting("Storage", "42 GB of 100 GB", "storage"));
    let lines = card()
        .title("General")
        .title_font(text_sm(weight::SEMIBOLD))
        .description("Applies to this computer.")
        .header_line()
        .flush(rows)
        .footer(quiet("Saved a minute ago", t))
        .footer_line();
    let tight = card().spacing(16.).title("Small").description("16 inside and between.");
    let tight = tight.content(say("For narrow places.", t));
    col().w_full().max_w(420.).gap(16.).child(lines.build(t)).child(tight.build(t))
}
fn items(t: &Theme) -> El {
    let one = |key: &str, title: &str, v| {
        let i = item(key, title).variant(v).description("A title with a line of description.");
        i.action(small("open", "Open", t)).build(t)
    };
    let update = item("update", "Update available")
        .variant(item::Variant::Outline)
        .icon(&lucide::DOWNLOAD)
        .description("Version 2.4 is ready. It makes search quicker and fixes how long descriptions wrap onto a second line.")
        .action(button("install", "Install").size(button::Size::Sm).on_press(nothing).build(t));
    let link = item("link", "Your address is verified")
        .variant(item::Variant::Outline)
        .size(item::Size::Sm)
        .media(kit::glyph(&lucide::BADGE_CHECK, 20., t.foreground))
        .action(kit::glyph(&lucide::CHEVRON_RIGHT, 16., t.foreground))
        .on_press(nothing);
    col()
        .w_full()
        .max_w(448.)
        .gap(16.)
        .child(one("default", "Default", item::Variant::Default))
        .child(one("outline", "Outline", item::Variant::Outline))
        .child(one("muted", "Muted", item::Variant::Muted))
        .child(update.build(t))
        .child(link.build(t))
}
fn item_sizes(t: &Theme) -> El {
    let picture = || el().linear_gradient(0.8, [(0., kit::rgb(0x38bdf8)), (1., kit::rgb(0x6366f1))]);
    let sizes = [("Default", item::Size::Default), ("Small", item::Size::Sm), ("Extra small", item::Size::Xs)];
    let sizes = sizes.map(|(n, s)| {
        let i = item(n, n).size(s).variant(item::Variant::Outline).image(picture());
        i.description("Press the row").on_press(nothing).build(t)
    });
    let full = item("full", "Header and footer")
        .variant(item::Variant::Outline)
        .header(picture().h(96.).radius(radius::SM))
        .description("Each takes a full line.")
        .footer(row().justify_between().child(quiet("3 files", t)).child(quiet("Today", t)));
    let off = item("off", "Disabled").variant(item::Variant::Muted).disabled(true).on_press(nothing);
    col().w_full().max_w(448.).gap(16.).children(sizes).child(full.build(t)).child(off.build(t))
}
fn item_group(t: &Theme) -> El {
    let people = ["Design", "Research", "Support"];
    let mut list = vec![];
    for (i, n) in people.into_iter().enumerate() {
        if i > 0 {
            list.push(item::separator(t));
        }
        let add = icon_button("add", &lucide::PLUS, format!("Join {n}"));
        let add = add.variant(button::Variant::Ghost).on_press(nothing).build(t).radius(radius::FULL);
        let about = ["12 members", "4 members", "9 members"][i];
        list.push(item(n, n).icon(&lucide::USERS).description(about).action(add).build(t));
    }
    el().w_full().max_w(448.).child(item::group(list))
}
fn faq(d: &Demo, t: &Theme) -> El {
    let a = accordion("faq", &d.faq)
        .panel(accordion::panel("ship", "When does it arrive?", say("Orders leave within a day and take two to four days. You get a link to follow yours as soon as it is on its way.", t)))
        .panel(accordion::panel("back", "Can I send it back, and what does that cost when I changed my mind about the color or the size?", say("Yes, for 30 days, and it is free.", t)))
        .panel(accordion::panel("gift", "Do you wrap gifts?", say("Not yet.", t)).disabled(true))
        .panel(accordion::panel("pay", "How can I pay?", say("By card or by invoice.", t)))
        .on_change(|m, open, _| ours(m).faq = open);
    el().w_full().max_w(448.).child(a.build(t))
}
fn faq_many(d: &Demo, t: &Theme) -> El {
    let a = accordion("many", &d.many)
        .multiple()
        .panel(accordion::panel("a", "Notifications", say("Mail and desktop.", t)))
        .panel(accordion::panel("b", "Privacy", say("Nothing is shared.", t)))
        .panel(accordion::panel("c", "Billing", say("Every month.", t)))
        .on_change(|m, open, _| ours(m).many = open);
    el().w_full().max_w(448.).child(a.build(t))
}
fn starred(d: &Demo, t: &Theme) -> El {
    let file = |s: &str| {
        let s = text(s).font(text_sm(weight::REGULAR)).color(t.foreground);
        row().w_full().px(16.).py(8.).radius(radius::MD).border(1., t.border).child(s)
    };
    let more = col().w_full().gap(8.).child(file("notes/spring.md")).child(file("notes/summer.md"));
    let toggle = icon_button("x", &lucide::CHEVRONS_UP_DOWN, "Toggle").variant(button::Variant::Ghost);
    let toggle = toggle.build(t).size(32., 32.);
    let c = collapsible("starred", d.starred, toggle, el().w_full().pt(8.).child(more));
    let c = c.label("Toggle").on_toggle(|m, _| ours(m).starred = !ours(m).starred);
    let (toggle, more) = c.build_parts();
    let title = text("3 starred files").font(text_sm(weight::SEMIBOLD)).color(t.foreground);
    let head = row().w_full().px(16.).center_y().justify_between().child(title).child(toggle);
    col().w(350.).child(head).child(el().h(8.)).child(file("notes/winter.md")).child(more)
}
fn all_tabs(d: &Demo, t: &Theme) -> El {
    let pick = |n: usize| move |m: &mut Model, i: usize, _: &mut Tx| ours(m).tab[n] = i;
    let words = ["Change your name here.", "Change your password here."][d.tab[0]];
    let page = card().title(["Account", "Password"][d.tab[0]]).description(words).build(t);
    let plain = tabs("plain", d.tab[0], [tab("Account"), tab("Password")]).panel(page).on_select(pick(0));
    let icons = [
        tab("Preview").icon(&lucide::EYE),
        tab("Code").icon(&lucide::CODE),
        tab("Locked").icon(&lucide::LOCK).disabled(true),
    ];
    let icons = tabs("icons", d.tab[1], icons).label("View").wide().on_select(pick(1));
    col().w_full().max_w(400.).gap(24.).child(plain.build(t)).child(icons.build(t))
}
fn line_tabs(d: &Demo, t: &Theme) -> El {
    let names = ["Overview", "Analytics", "Reports"];
    let page = quiet(names[d.tab[2]], t).pt(8.);
    let e = tabs("line", d.tab[2], names.map(tab)).variant(tabs::Variant::Line).panel(page);
    e.on_select(|m, i, _| ours(m).tab[2] = i).build(t)
}
fn vertical_tabs(d: &Demo, t: &Theme) -> El {
    let names = ["Account", "Password", "Notifications"];
    let one = |key: &str, n: usize, v| {
        let page = quiet(names[d.tab[n]], t).pt(8.);
        let e = tabs(key, d.tab[n], names.map(tab)).vertical().variant(v).panel(page);
        el().w(260.).child(e.on_select(move |m, i, _| ours(m).tab[n] = i).build(t))
    };
    row().gap(24.).child(one("up", 3, tabs::Variant::Default)).child(one("upline", 4, tabs::Variant::Line))
}
const BILLS: [(&str, &str, &str, &str); 4] = [
    ("INV001", "Paid", "Card", "$250.00"),
    ("INV002", "Pending", "Invoice", "$150.00"),
    ("INV003", "Unpaid", "Bank transfer", "$350.00"),
    ("INV004", "Paid", "Card", "$450.00"),
];
fn invoices(t: &Theme) -> El {
    let rows = BILLS.map(|(id, state, how, sum)| {
        line(id, [cell(id).medium(), cell(state), cell(how), cell(sum)])
    });
    table("bills", [column("Invoice").width(100.), column("Status"), column("Method"), column("Amount").end()])
        .rows(rows)
        .footer(line("total", [cell("Total").span(3), cell("$1,200.00")]))
        .caption("A list of your recent invoices.")
        .build(t)
}
fn check(key: String, on: bool, t: &Theme, f: impl Fn(&mut Model, &mut Tx) + 'static) -> El {
    let e = el().size(16., 16.).center().radius(4.);
    let e = if on {
        e.fill(t.primary).child(kit::glyph(&lucide::CHECK, 14., t.primary_foreground))
    } else {
        e.border(1., t.input)
    };
    rune_headless::Checkbox::new(on, e).label("Select").on_toggle_tx(f).build().key(key)
}
fn tasks(d: &Demo, t: &Theme) -> El {
    let all = d.rows.len() == BILLS.len();
    let every = check("every".into(), all, t, move |m, _| {
        ours(m).rows = if all { vec![] } else { (0..BILLS.len()).collect() }
    });
    let rows = BILLS.iter().enumerate().map(|(i, b)| {
        let on = d.rows.contains(&i);
        let flip = move |m: &mut Model, _: &mut Tx| {
            let rows = &mut ours(m).rows;
            if on { rows.retain(|r| *r != i) } else { rows.push(i) }
        };
        let more = icon_button("more", &lucide::ELLIPSIS, "More").variant(button::Variant::Ghost);
        let more = more.size(button::Size::IconSm).on_press(nothing).build(t);
        let cells = [check(format!("pick{i}"), on, t, flip).into(), cell(b.1), cell(b.2).quiet(), cell(b.3), more.into()];
        line(b.0, cells).selected(on)
    });
    let columns = [
        table::check_column(every),
        column("Status"),
        column("Method").share(2.),
        column("Amount").end(),
        column("").width(48.),
    ];
    let e = table("tasks", columns).label("Payments").rows(rows).build(t);
    el().w_full().radius(radius::MD).clip_rounded(radius::MD).border(1., t.border).child(e)
}
fn no_rows(t: &Theme) -> El {
    let e = table("none", [column("Name"), column("Size").end()]).empty("No results.").build(t);
    el().w_full().radius(radius::MD).border(1., t.border).child(e)
}
fn crumbs(t: &Theme) -> El {
    let full = breadcrumb("path").link("Home", nothing).ellipsis(t).link("Components", nothing);
    let words = text("Files").font(text_sm(weight::REGULAR)).color(t.muted_foreground);
    let menu = row().gap(4.).center_y().child(words).child(kit::glyph(&lucide::CHEVRON_DOWN, 14., t.muted_foreground));
    let slash = breadcrumb("slash").separator_text("/").link("Home", nothing).el(menu).page("Notes");
    col().gap(12.).child(full.page("Breadcrumb").build(t)).child(slash.build(t))
}
fn paging(d: &Demo, t: &Theme) -> El {
    let go = |m: &mut Model, p: usize, _: &mut Tx| ours(m).page = p;
    let full = pagination("pages", d.page, 10).on_select(go).build(t);
    let short = pagination("short", d.page, 10).no_numbers().icons_only().on_select(go).build(t);
    col().w_full().gap(12.).child(full).child(short)
}
fn scrolls(d: &Demo, t: &Theme) -> El {
    let mut list = col().w_full().px(16.).py(16.).child(text("Versions").font(text_sm(weight::MEDIUM)).color(t.foreground));
    list = list.child(el().h(8.));
    for i in 0..30 {
        list = list.child(say(&format!("v1.2.0-beta.{}", 50 - i), t)).child(card::divider(t).my(8.));
    }
    let frame = |e: El| e.radius(radius::MD).border(1., t.border).border_layout();
    let versions = scroll_area("versions", &d.scroll[0], list).radius(radius::MD).label("Versions");
    let tile = |i: usize| {
        let hue = [0x38bdf8, 0xa78bfa, 0xfb7185, 0xfbbf24, 0x34d399][i % 5];
        el().size(90., 120.).radius(radius::MD).fill(kit::rgb(hue))
    };
    let wall = row().px(16.).py(16.).gap(16.).children((0..8).map(tile));
    let wall = scroll_area("wall", &d.scroll[1], wall).axes(Axes::Horizontal).show(Show::Always);
    let grid = col().px(16.).py(16.).gap(16.).children((0..5).map(|r| row().gap(16.).children((0..6).map(move |i| tile(r + i)))));
    let grid = scroll_area("grid", &d.scroll[2], grid).axes(Axes::Both).show(Show::Always).radius(radius::MD);
    row()
        .gap(16.)
        .items_start()
        .child(frame(el().size(192., 220.).child(versions.build(t))))
        .child(frame(el().size(200., 152.).child(wall.radius(radius::MD).build(t))))
        .child(frame(el().size(200., 220.).child(grid.build(t))))
}
fn splits(d: &Demo, t: &Theme) -> El {
    let say = |s: &str| {
        let s = text(s).font(text_sm(weight::SEMIBOLD)).color(t.foreground);
        el().center().child(s)
    };
    let inner = resizable("inner", &d.split[1], |m| &mut ours(m).split[1]).vertical();
    let inner = inner.panel(panel(say("Two")).min(0.15)).panel(panel(say("Three")).min(0.15)).build(t);
    let outer = resizable("outer", &d.split[0], |m| &mut ours(m).split[0]);
    let outer = outer.panel(panel(say("One")).min(0.15)).panel(panel(inner).min(0.15)).build(t);
    let three = resizable("three", &d.split[2], |m| &mut ours(m).split[2]).grip();
    let three = ["List", "Page", "Details"].into_iter().fold(three, |e, s| e.panel(panel(say(s)).min(0.15)));
    let stack = resizable("stack", &d.split[1], |m| &mut ours(m).split[1]).vertical().grip();
    let stack = stack.panel(panel(say("Head")).min(0.15)).panel(panel(say("Body")).min(0.15)).build(t);
    let frame = |w: f32, e: El| {
        el().w(w).h(200.).radius(radius::LG).clip_rounded(radius::LG).border(1., t.border).child(e)
    };
    let top = row().gap(16.).child(frame(400., outer)).child(frame(200., stack));
    col().gap(16.).child(top).child(frame(616., three.build(t)).h(120.))
}
fn framed(e: El, h: f32, t: &Theme) -> El {
    el().w_full().h(h).radius(radius::LG).clip_rounded(radius::LG).border(1., t.border).child(e)
}
fn page(key: &str, title: &str, t: &Theme, f: impl Fn(&mut Model, &mut Tx) + 'static) -> El {
    let head = row()
        .h(48.)
        .px(16.)
        .gap(8.)
        .center_y()
        .child(sidebar::trigger(format!("{key}-trigger"), t, f).ml(-4.))
        .child(el().w(1.).h(16.).mr(8.).fill(t.border))
        .child(breadcrumb(format!("{key}-path")).link("Workspace", nothing).page(title).build(t));
    let tile = || el().grow(1.).h(72.).radius(radius::XL).fill(t.muted.alpha(0.5));
    let tiles = row().w_full().gap(16.).child(tile()).child(tile());
    let body = col().w_full().grow(1.).px(16.).pb(16.).gap(16.).child(tiles);
    col().h_full().child(head).child(body.child(el().w_full().grow(1.).radius(radius::XL).fill(t.muted.alpha(0.5))))
}
fn mark(i: &'static rune::Icon, t: &Theme) -> El {
    let e = el().size(32., 32.).center().radius(radius::LG).fill(t.sidebar_primary);
    e.child(kit::glyph(i, 16., t.sidebar_primary_foreground))
}
fn big_sidebar(d: &Demo, t: &Theme, layer: &mut Vec<El>) -> El {
    let go = |key: &'static str| move |m: &mut Model, _: &mut Tx| ours(m).nav = key;
    let nav = |key: &'static str, label: &str| menu_item(key, label).active(d.nav == key).on_press(go(key));
    let sub = |key: &'static str, label: &str| sub_item(key, label).active(d.nav == key).on_press(go(key));
    let team = menu_item("team", "Northwind")
        .second_line("Team plan")
        .lead(mark(&lucide::LAYERS, t))
        .size(sidebar::Size::Lg)
        .trailing(&lucide::CHEVRONS_UP_DOWN)
        .on_press(nothing);
    let user = menu_item("user", "Sample account")
        .second_line("hello@example.com")
        .lead(mark(&lucide::USER, t))
        .size(sidebar::Size::Lg)
        .trailing(&lucide::CHEVRONS_UP_DOWN)
        .on_press(nothing);
    let flip = |m: &mut Model, _: &mut Tx| ours(m).nav_open = !ours(m).nav_open;
    let platform = sidebar::group([
        menu_item("play", "Playground").icon(&lucide::TERMINAL).on_press(flip).folds(
            d.nav_open,
            [sub("history", "History"), sub("starred-nav", "Starred"), sub("options", "Options").small()],
        ),
        nav("models", "Models").icon(&lucide::BOT),
        nav("inbox", "Inbox").icon(&lucide::INBOX).badge("24"),
        nav("off-nav", "Not available").icon(&lucide::LOCK).disabled(true),
    ]);
    let projects = sidebar::group([
        nav("frame", "Design work").icon(&lucide::FRAME).action(&lucide::ELLIPSIS, "More", nothing).action_on_hover(false),
        nav("map", "Travel and a long name that is cut").icon(&lucide::MAP_PIN).action(&lucide::ELLIPSIS, "More", nothing),
        nav("more-nav", "More").icon(&lucide::ELLIPSIS).quiet(),
    ]);
    let toggle = |m: &mut Model, _: &mut Tx| ours(m).bar = !ours(m).bar;
    sidebar("big", d.bar)
        .collapsible(sidebar::Collapsible::Icon)
        .header_menu([team])
        .group(platform.label("Platform"))
        .separator()
        .group(projects.label("Projects").action(&lucide::PLUS, "Add project", nothing).hide_when_narrow())
        .footer_menu([user])
        .rail()
        .on_toggle(toggle)
        .build(page("big", "Models", t, toggle), t, layer)
}
fn small_sidebar(d: &Demo, n: usize, t: &Theme, layer: &mut Vec<El>) -> El {
    let key = ["float", "inset", "right"][n];
    let rows = [("home", "Home", &lucide::HOUSE), ("mail", "Mail", &lucide::MAIL), ("files", "Files", &lucide::FOLDER)];
    let rows = rows.map(|(k, l, i)| menu_item(format!("{key}-{k}"), l).icon(i).active(k == "home").on_press(nothing));
    let toggle = move |m: &mut Model, _: &mut Tx| ours(m).bars[n] = !ours(m).bars[n];
    let bar = sidebar(key, d.bars[n]).group(sidebar::group(rows).label("Application")).rail().on_toggle(toggle);
    let bar = match n {
        0 => bar.variant(sidebar::Variant::Floating).collapsible(sidebar::Collapsible::Icon),
        1 => bar.variant(sidebar::Variant::Inset),
        _ => bar.right(),
    };
    bar.build(page(key, "Home", t, toggle), t, layer)
}
fn fixed_sidebar(t: &Theme, layer: &mut Vec<El>) -> El {
    let look = |key: &str, label: &str, size| {
        menu_item(key, label).icon(&lucide::CALENDAR).look(sidebar::Look::Outline).size(size).on_press(nothing)
    };
    let rows = [look("o1", "Outline", sidebar::Size::Default), look("o2", "Outline, small", sidebar::Size::Sm)];
    let loading = [0.7, 0.55, 0.85].map(|w| sidebar::skeleton(true, w, t));
    let loading = col().w_full().gap(4.).children(loading);
    sidebar("fixed", true)
        .collapsible(sidebar::Collapsible::None)
        .group(sidebar::group(rows).label("Looks"))
        .group(sidebar::group([]).label("Loading").el(loading))
        .build(el().w_full().h_full(), t, layer)
}
fn sheet(d: &Demo, t: &Theme, layer: &mut Vec<El>) -> El {
    let toggle = |m: &mut Model, _: &mut Tx| ours(m).sheet = !ours(m).sheet;
    let open = d.help_open;
    let docs = [menu_item("docs", "Guides").on_press(nothing), menu_item("faq-nav", "Questions").on_press(nothing)];
    let field = sidebar::input("find", &d.find, "Search the docs…", t, |m: &mut Model| &mut ours(m).find);
    let open_it = button("sheet-open", "Open").variant(button::Variant::Outline).on_press(toggle).build(t);
    let bar = sidebar("phone", d.sheet)
        .sheet(true)
        .header_el(field)
        .group(sidebar::group(docs).label("Help").folds(open, |m, _| ours(m).help_open = !ours(m).help_open))
        .on_toggle(toggle);
    bar.build(el().px(1.).py(1.).child(open_it), t, layer).h(40.)
}

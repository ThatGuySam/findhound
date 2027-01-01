use super::*;
use head::SortDir;
use kit::lucide;
use kit::swift::{alert::Kind, list, menu, *};
use rune::{Color, Cursor, PointerPress, Side, Tx};
use rune_headless as head;

pub struct Demo {
    actions: menu::State,
    above: menu::State,
    context: menu::State,
    view: &'static str,
    wrap: bool,
    last: String,
    pop: Option<Side>,
    alert: Option<u8>,
    sheet: bool,
    shown: [bool; 2],
    tab: usize,
    picked: usize,
    folder: String,
    note: String,
    sort: (String, SortDir),
    sync: bool,
}
impl Default for Demo {
    fn default() -> Self {
        Self {
            actions: Default::default(),
            above: Default::default(),
            context: Default::default(),
            view: "list",
            wrap: true,
            last: "Nothing chosen yet".into(),
            pop: None,
            alert: None,
            sheet: false,
            shown: [true, false],
            tab: 0,
            picked: 0,
            folder: "recipes".into(),
            note: "soup".into(),
            sort: ("name".into(), SortDir::Ascending),
            sync: true,
        }
    }
}
fn demo(m: &mut Model) -> &mut Demo {
    &mut m.gallery.swift_containers
}
fn button(key: &str, label: &str, t: &Theme, f: impl Fn(&mut Demo, &mut Tx) + 'static) -> El {
    alert::push(key, label, Kind::Plain, t, move |m: &mut Model, tx| f(demo(m), tx))
}
fn say(s: &'static str) -> impl Fn(&mut Model, &mut Tx) {
    move |m, _| demo(m).last = s.into()
}
fn small(s: impl Into<String>, t: &Theme) -> El {
    text(s.into()).font(menu::BODY).color(t.secondary).wrap()
}
/// A window to show a part of one in.
fn window(t: &Theme) -> El {
    soft(col().w_full(), 10.).fill(t.window).border(0.5, t.line).clip_rounded(10.)
}

const ACTIONS: [(&str, &str, &rune::Icon); 4] = [
    ("open", "Open in Editor", &lucide::EXTERNAL_LINK),
    ("show", "Show in Folder", &lucide::FOLDER),
    ("copy", "Copy Link", &lucide::LINK),
    ("name", "Copy Name", &lucide::COPY),
];
fn actions(m: menu::Menu<Model>) -> menu::Menu<Model> {
    m.items(ACTIONS.iter().enumerate().map(|(i, a)| {
        menu::item(a.0, a.1).keys(format!("⌘{}", i + 1)).on_press(say(a.1))
    }))
}
fn full(m: menu::Menu<Model>, d: &Demo, t: &Theme) -> menu::Menu<Model> {
    let view = |id: &'static str, label: &str| {
        menu::item(id, label).checked(d.view == id).on_press(move |m: &mut Model, _: &mut Tx| demo(m).view = id)
    };
    let icon = |i| kit::glyph(i, 14., t.secondary);
    let more = menu::entries()
        .item(menu::item("mail", "Mail").icon(icon(&lucide::MAIL)).on_press(say("Mail")))
        .item(menu::item("message", "Messages").icon(icon(&lucide::MESSAGE_CIRCLE)).on_press(say("Messages")))
        .separator()
        .item(menu::item("more", "More").submenu(
            menu::entries().item(menu::item("print", "Print…").on_press(say("Print"))),
        ));
    m.header("View as")
        .item(view("list", "List").keys("⌥⌘1"))
        .item(view("grid", "Grid").keys("⌥⌘2"))
        .item(view("columns", "Columns").keys("⌥⌘3"))
        .separator()
        .item(menu::item("wrap", "Wrap long names").checked(d.wrap).on_press(|m: &mut Model, _| {
            let d = demo(m);
            d.wrap = !d.wrap;
        }))
        .item(menu::item("share", "Share").submenu(more))
        .item(menu::item("paste", "Paste").keys("⌘V").disabled(true))
        .separator()
        .item(menu::item("trash", "Move to Trash").keys("⌘⌫").on_press(say("Move to Trash")))
}

const FILES: [(&str, &str, u32, &str); 6] = [
    ("Garden plan", "Document", 182, "Today"),
    ("Lemon cake", "Recipe", 24, "Yesterday"),
    ("Packing list", "Note", 6, "3 days ago"),
    ("Tomato soup", "Recipe", 31, "5 days ago"),
    ("Train times", "Table", 58, "Last week"),
    ("Winter photos", "Folder", 9400, "Last month"),
];

pub fn stories(d: &Demo, t: &Theme, cx: &mut Cx<Model>, layer: &mut Vec<El>) -> Vec<Story> {
    cx.help_look(popover::tooltip(t));
    vec![
        story("Search row, results and bottom bar", results(d, t)),
        story("Menu", menus(d, t, layer)),
        story("Popover and tooltip", popovers(d, t, cx, layer)),
        story("Alert and sheet", dialogs(d, t, layer)),
        story("Form", window(t).w(500.).child(settings(d, t))),
        story("Unavailable", nothing(t)),
        story("Selection list, disclosure and group box", groups(d, t)),
        story("Tab view", tabs(d, t)),
        story("Table", files(d, t)),
    ]
}
fn menus(d: &Demo, t: &Theme, layer: &mut Vec<El>) -> El {
    actions(menu::menu("actions", &d.actions, |m: &mut Model| &mut demo(m).actions).label("Actions").leading())
        .build(t, layer);
    actions(menu::menu("above", &d.above, |m: &mut Model| &mut demo(m).above).label("Actions")).build(t, layer);
    let context = menu::menu("context", &d.context, |m: &mut Model| &mut demo(m).context).label("File");
    full(context, d, t).build(t, layer);
    let area = soft(row().key("area").w(300.).h(96.).center(), radius::ROW)
        .fill(if d.context.is_open() { t.picked } else { t.hover })
        .child(small("Right click here", t))
        .on_secondary_press(|m: &mut Model, p: PointerPress, _| demo(m).context.at(p));
    let buttons = row().gap(8.).center_y();
    let buttons = buttons
        .child(button("below", "Menu below", t, |d, _| d.actions.below("below")))
        .child(button("over", "Menu above", t, |d, _| d.above.above("over")));
    row().gap(20.).center_y().child(area).child(
        col().gap(10.).child(buttons).child(small(format!("{}, as {}", d.last, d.view), t)),
    )
}
fn popovers(d: &Demo, t: &Theme, cx: &mut Cx<Model>, layer: &mut Vec<El>) -> El {
    let mut e = row().gap(8.).center_y();
    for (key, side) in
        [("Bottom", Side::Bottom), ("Top", Side::Top), ("Left", Side::Left), ("Right", Side::Right)]
    {
        let inside = col()
            .gap(4.)
            .child(text("Kept for 30 days").font(kit::font(13., 16., 600.)).color(t.primary))
            .child(small("Older items go away by themselves.", t));
        let trigger = button(key, key, t, move |d, _| d.pop = Some(side));
        e = e.child(
            popover::popover(format!("pop-{key}"), d.pop == Some(side))
                .side(side)
                .width(220.)
                .label("About this list")
                .trigger(trigger)
                .content(inside)
                .on_close(|m: &mut Model, _| demo(m).pop = None)
                .build(t, cx, layer),
        );
    }
    let icons: [(&str, &str, &'static rune::Icon); 3] = [
        ("tip-history", "Recent searches (⌘Y)", &lucide::HISTORY),
        ("tip-settings", "Settings (⌘,)", &lucide::SETTINGS),
        ("tip-long", "Searches everything again. This can take a minute when a lot has changed.", &lucide::REFRESH_CW),
    ];
    let mut tips = row().gap(2.).ml(20.);
    for (key, name, i) in icons {
        tips = tips.child(icon_button(key, kit::glyph(i, 15., t.secondary), name, t, |_: &mut Model, _| {}));
    }
    e.child(tips)
}
fn dialogs(d: &Demo, t: &Theme, layer: &mut Vec<El>) -> El {
    let close = |m: &mut Model, _: &mut Tx| demo(m).alert = None;
    let icon = |color: Color, i| soft(row().w(56.).h(56.).center(), 13.).fill(color).child(kit::glyph(i, 30., Color::WHITE));
    alert::alert("plain", d.alert == Some(0), "Save changes to “Garden plan”?")
        .icon(icon(t.accent, &lucide::FILE_TEXT))
        .message("Your changes are lost if you don’t save them.")
        .button("Save", Kind::Default, say("Save"))
        .button("Cancel", Kind::Cancel, |_, _| {})
        .on_close(close)
        .build(t, layer);
    alert::alert("destroy", d.alert == Some(1), "Delete 3 items?")
        .icon(icon(t.red, &lucide::TRASH_2))
        .message("You can’t undo this.")
        .button("Delete", Kind::Destructive, say("Delete"))
        .button("Cancel", Kind::Cancel, |_, _| {})
        .on_close(close)
        .build(t, layer);
    alert::alert("three", d.alert == Some(2), "Save before you close?")
        .icon(icon(t.accent, &lucide::FILE_TEXT))
        .message("“Packing list” has changes that aren’t saved.")
        .button("Save", Kind::Default, say("Save"))
        .button("Don’t Save", Kind::Destructive, say("Don’t Save"))
        .button("Cancel", Kind::Cancel, |_, _| {})
        .on_close(close)
        .build(t, layer);
    let inside = || {
        let done = |key: &str, label: &str, kind| {
            alert::push(key, label, kind, t, |m: &mut Model, _| demo(m).sheet = false)
        };
        let foot = row().w_full().gap(8.).justify_end().px(20.).pb(20.);
        col()
            .w_full()
            .child(form::form([form::section()
                .header("New folder")
                .row(form::field("Name").value("Spring", t).build(t))
                .row(form::field("Where").value("Documents", t).build(t))
                .footer("Everyone you share Documents with can see it.")
                .build(t)]))
            .child(foot.child(done("sheet-no", "Cancel", Kind::Cancel)).child(done("sheet-yes", "Create", Kind::Default)))
    };
    sheet::sheet("sheet", d.sheet, "New folder", 400., inside, t, layer, |m: &mut Model, _| demo(m).sheet = false);
    row()
        .gap(8.)
        .child(button("alert-0", "Alert", t, |d, _| d.alert = Some(0)))
        .child(button("alert-1", "Destructive alert", t, |d, _| d.alert = Some(1)))
        .child(button("alert-2", "Three buttons", t, |d, _| d.alert = Some(2)))
        .child(button("sheet-open", "Sheet", t, |d, _| d.sheet = true))
}
fn results(d: &Demo, t: &Theme) -> El {
    let title = |s: &str| text(s).font(TITLE).color(t.primary).truncate();
    let quiet = |s: &str| text(s).font(DETAIL).color(t.quiet).truncate();
    let tool = |key: &str, i, name: &str| icon_button(key, kit::glyph(i, 15., t.secondary), name, t, |_: &mut Model, _| {});
    let top = bar::header(
        [
            kit::glyph(&lucide::SEARCH, 17., t.secondary),
            text("recipes").font(SEARCH).color(t.primary).grow(1.),
            row().gap(2.).child(tool("top-recent", &lucide::HISTORY, "Recent searches")).child(tool(
                "top-settings",
                &lucide::SETTINGS,
                "Settings",
            )),
        ],
        t,
    );
    let mut rows = col().w_full().padding(8.).child(list::heading("Today", t));
    for (i, f) in FILES.iter().take(4).enumerate() {
        if i == 2 {
            rows = rows.child(list::heading("Past week", t));
        }
        let on = d.picked == i;
        let tile = soft(row().w(28.).h(28.).center(), radius::TILE).fill(t.control);
        let tile = tile.child(kit::glyph(&lucide::FILE_TEXT, 14., t.secondary));
        let end = if on {
            let key = |k: &str| format!("{k}-{i}");
            row()
                .gap(2.)
                .child(tool(&key("copy"), &lucide::COPY, "Copy link"))
                .child(tool(&key("show"), &lucide::FOLDER, "Show in folder"))
                .child(tool(&key("more"), &lucide::ELLIPSIS, "Actions"))
        } else {
            quiet(f.3)
        };
        let line = list::result(title(f.0))
            .icon(tile)
            .details(quiet(f.1))
            .trailing(end)
            .picked(on)
            .build(t)
            .key(format!("result-{i}"))
            .cursor(Cursor::Default)
            .on_press(move |m: &mut Model| demo(m).picked = i);
        rows = rows.child(line);
    }
    let hint = |s: &str| text(s).font(FOOTER).color(t.quiet);
    let bottom = bar::footer(
        [text("4 results").font(kit::font(12., 15., 400.)).color(t.quiet), row().grow(1.), hint("Open"), divider::vertical(t).h(14.), hint("Actions")],
        t,
    );
    window(t).child(top).child(rows).child(bottom)
}
fn settings(d: &Demo, t: &Theme) -> El {
    let icon = |i| kit::glyph(i, 16., t.accent);
    let sync = button("sync", if d.sync { "On" } else { "Off" }, t, |d, _| d.sync = !d.sync);
    form::form([
        form::section()
            .header("General")
            .row(form::field("Open files with").value("Editor", t).build(t))
            .row(form::field("Keep in sync").icon(icon(&lucide::CLOUD)).trailing(sync).build(t))
            .row(
                form::field("Check for new files")
                    .detail("Looks every few minutes while the app is open.")
                    .trailing(button("check", "Check Now", t, |_, _| {}))
                    .build(t),
            )
            .row(form::field("Keep old versions").value("Not available", t).disabled(true).build(t))
            .footer("Changes apply at once. Files that are already open stay as they are until you open them again.")
            .build(t),
        form::section()
            .header("Backup")
            .row(form::field("Last backup").value("Yesterday", t).build(t))
            .error("The last backup didn’t finish. Connect the drive and try again.")
            .build(t),
    ])
}
fn nothing(t: &Theme) -> El {
    let box_ = |e| window(t).w(310.).h(210.).child(e);
    row()
        .gap(16.)
        .child(box_(
            unavailable::unavailable("No results for “lemom”")
                .symbol(&lucide::SEARCH)
                .text("Check the spelling or try fewer words.")
                .build(t),
        ))
        .child(box_(
            unavailable::unavailable("Settings aren’t available")
                .symbol(&lucide::SETTINGS)
                .action(button("again", "Try Again", t, |_, _| {}))
                .build(t),
        ))
}
fn groups(d: &Demo, t: &Theme) -> El {
    let folders = [
        list::choice("recipes", "Recipes").icon(&lucide::FOLDER),
        list::choice("travel", "Travel").icon(&lucide::FOLDER),
        list::choice("photos", "Photos").icon(&lucide::IMAGE),
        list::choice("shared", "Shared").icon(&lucide::USERS),
    ];
    let pick = |m: &mut Model, id: &str, _: &mut Tx| demo(m).folder = id.into();
    let folders = window(t).w(200.).child(list::selection("folders", "Folders", folders, Some(&d.folder), t, pick));
    let fold = |i: usize, label: &str, s: &str| {
        let toggle = move |m: &mut Model, _: &mut Tx| demo(m).shown[i] = !demo(m).shown[i];
        disclosure::disclosure(format!("fold-{i}"), label, d.shown[i], small(s, t), t, toggle)
    };
    let inside = col()
        .w_full()
        .child(fold(0, "Details", "Made in May, changed 12 times since."))
        .child(divider::divider(t).my(4.))
        .child(fold(1, "Advanced", "Uses 24 KB. Nothing else links to it."));
    let right = col().grow(1.).min_w(0.).child(group_box::group_box(Some("Lemon cake"), inside, t));
    row().w_full().gap(20.).items_start().child(folders).child(right)
}
fn tabs(d: &Demo, t: &Theme) -> El {
    let says = ["Your name and picture.", "How many lines a list shows.", "Who can open your files."];
    let pick = |m: &mut Model, i: usize, _: &mut Tx| demo(m).tab = i;
    let inside = small(says[d.tab], t);
    col().w(420.).child(tab_view::tab_view("tabs", &["General", "Lists", "Sharing"], d.tab, inside, t, pick))
}
fn files(d: &Demo, t: &Theme) -> El {
    let mut files = FILES.to_vec();
    files.sort_by(|a, b| {
        d.sort.1.apply(match &*d.sort.0 {
            "kind" => a.1.cmp(b.1),
            "size" => a.2.cmp(&b.2),
            _ => a.0.cmp(b.0),
        })
    });
    let mut e = table::table("files", "Files")
        .column(table::column("name", "Name").sorts())
        .column(table::column("kind", "Kind").width(120.).sorts())
        .column(table::column("size", "Size").width(90.).trailing().sorts())
        .column(table::column("date", "Changed").width(120.))
        .sort(d.sort.0.clone(), d.sort.1)
        .selected(Some(&d.note))
        .on_sort(|m: &mut Model, id, dir, _| demo(m).sort = (id.into(), dir))
        .on_select(|m: &mut Model, id, _| demo(m).note = id.into());
    for f in files {
        let id = if f.0 == "Tomato soup" { "soup" } else { f.0 };
        e = e.row(id, [f.0.to_string(), f.1.into(), format!("{} KB", f.2), f.3.into()]);
    }
    e.build(t)
}

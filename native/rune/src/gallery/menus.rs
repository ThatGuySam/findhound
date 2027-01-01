use super::*;
use kit::lucide;
use kit::shadcn::{
    Theme, button::*, combobox::{self, combobox}, command::{self, command}, context_menu::*, dropdown_menu::*,
    menu, menubar::{self, menubar}, navigation_menu::{self, icon_link, nav_link, navigation_menu},
    select::{self, choice, select},
};
use rune::{Side, Tx};
use rune_headless::MenuState;

pub struct Demo {
    account: MenuState,
    plain: bool,
    bars: [bool; 3],
    place: String,
    above: bool,
    context: MenuState,
    at: Option<(f32, f32)>,
    person: String,
    fruit: Option<String>,
    app: String,
    zone: String,
    open: Option<&'static str>,
    bar: menubar::State,
    nav: navigation_menu::State,
    apart: navigation_menu::State,
    command: command::State,
    dialog: command::State,
    picker: command::State,
    framework: Option<String>,
    fields: [combobox::State; 4],
    one: Option<String>,
    zone_name: Option<String>,
    many: Vec<String>,
}
impl Default for Demo {
    fn default() -> Self {
        Self {
            account: MenuState::new(),
            plain: false,
            bars: [true, false, false],
            place: "bottom".into(),
            above: false,
            context: MenuState::new(),
            at: None,
            person: "first".into(),
            fruit: None,
            app: "calendar".into(),
            zone: "utc".into(),
            open: None,
            bar: Default::default(),
            nav: Default::default(),
            apart: Default::default(),
            command: Default::default(),
            dialog: Default::default(),
            picker: Default::default(),
            framework: None,
            fields: Default::default(),
            one: None,
            zone_name: None,
            many: vec!["Next.js".into(), "Astro".into()],
        }
    }
}
fn demo(m: &mut Model) -> &mut Demo {
    &mut m.gallery.menus
}
/// Opens and closes one of the demos that `open` tracks.
fn toggles(id: &'static str) -> impl Fn(&mut Model, bool, &mut Tx) + 'static {
    move |m, on, _| demo(m).open = on.then_some(id)
}

fn account(d: &Demo, t: &Theme, layer: &mut Vec<El>) -> El {
    let share = menu::rows()
        .item(menu::item("email", "Email").icon(&lucide::MAIL))
        .item(menu::item("message", "Message").icon(&lucide::MESSAGE_SQUARE))
        .separator()
        .item(menu::sub(
            "more",
            "More",
            menu::rows()
                .item(menu::item("calendar", "Calendar"))
                .item(menu::item("notes", "Notes"))
                .item(menu::item("board", "Board")),
        ));
    let rows = menu::rows()
        .label("My Account")
        .item(menu::item("profile", "Profile").icon(&lucide::USER).shortcut("⇧⌘P"))
        .item(menu::item("billing", "Billing").icon(&lucide::CREDIT_CARD).shortcut("⌘B"))
        .item(menu::item("settings", "Settings").icon(&lucide::SETTINGS).shortcut("⌘S"))
        .separator()
        .item(menu::item("team", "Team"))
        .item(menu::sub("invite", "Invite users", share))
        .item(menu::item("new", "New Team").shortcut("⌘+T"))
        .separator()
        .item(menu::item("api", "API").disabled(true))
        .item(menu::item("delete", "Delete").icon(&lucide::TRASH_2).destructive());
    dropdown_menu("account")
        .trigger(button("account", "Open").variant(Variant::Outline).build(t))
        .state(&d.account, |m: &mut Model| &mut demo(m).account)
        .width(224.)
        .rows(rows)
        .build(t, layer)
}
fn marks(d: &Demo, t: &Theme, layer: &mut Vec<El>) -> El {
    let mut bars = menu::rows().label("Appearance");
    for (i, name) in ["Status Bar", "Activity Bar", "Panel"].into_iter().enumerate() {
        let row = menu::checkbox(name, name, d.bars[i]).disabled(i == 1);
        bars = bars.item(row.on_select(move |m: &mut Model, _| {
            let on = &mut demo(m).bars[i];
            *on = !*on;
        }));
    }
    let bars = dropdown_menu("bars")
        .trigger(button("bars", "Checkboxes").variant(Variant::Outline).build(t))
        .open(d.open == Some("bars"))
        .on_open_change(toggles("bars"))
        .width(224.)
        .rows(bars.separator().item(menu::item("inset", "Customize...").inset()))
        .build(t, layer);
    let all = [("top", "Top"), ("bottom", "Bottom"), ("right", "Right")];
    let place = dropdown_menu("place")
        .trigger(button("place", "Radio Group").variant(Variant::Outline).build(t))
        .open(d.open == Some("place"))
        .on_open_change(toggles("place"))
        .width(224.)
        .rows(menu::rows().inset_label("Panel Position").separator().radios(
            &d.place,
            &all,
            |m: &mut Model, id| demo(m).place = id.into(),
        ))
        .build(t, layer);
    row().gap(8.).child(bars).child(place)
}
/// The app opens this one itself, beside a box that is not a button.
fn anchored(d: &Demo, t: &Theme, layer: &mut Vec<El>) -> El {
    let spot = row()
        .key("spot")
        .focusable(true)
        .h(36.)
        .px(12.)
        .center_y()
        .radius(8.)
        .border(1., t.border)
        .focus_ring(3., 0., t.ring.alpha(0.5))
        .child(text("Any element").font(kit::font(14., 20., 400.)).color(t.foreground));
    let icons = [&lucide::TERMINAL, &lucide::MONITOR, &lucide::GLOBE, &lucide::FOLDER];
    let names = ["Terminal", "Editor", "Browser", "File manager"];
    let rows = names.into_iter().zip(icons).map(|(name, i)| menu::item(name, name).icon(i));
    dropdown_menu("open-in")
        .anchor("spot")
        .side(if d.above { Side::Top } else { Side::Bottom })
        .open(d.plain)
        .on_open_change(|m: &mut Model, on, _| demo(m).plain = on)
        .number_keys()
        .width(200.)
        .rows(menu::rows().label("Open in").items(rows))
        .build(t, layer);
    let open = |key: &str, label: &str, above: bool| {
        button(key, label).variant(Variant::Outline).size(Size::Sm).on_press(move |m: &mut Model, _| {
            (demo(m).above, demo(m).plain) = (above, true);
        })
    };
    row()
        .gap(8.)
        .center_y()
        .child(spot)
        .child(open("open-below", "Open below", false).build(t))
        .child(open("open-above", "Open above", true).build(t))
}
fn context(d: &Demo, t: &Theme, layer: &mut Vec<El>) -> El {
    let area = row()
        .key("area")
        .focusable(true)
        .size(300., 100.)
        .center()
        .radius(8.)
        .border(1., t.border)
        .border_dash(4., 4.)
        .child(text("Right click here").font(kit::font(14., 20., 400.)).color(t.foreground))
        .on_secondary_press(|m: &mut Model, p, _| demo(m).at = Some((p.x, p.y)));
    let tools = menu::rows()
        .item(menu::item("save", "Save Page..."))
        .item(menu::item("shortcut", "Create Shortcut..."))
        .item(menu::item("name", "Name Window..."))
        .separator()
        .item(menu::item("dev", "Developer Tools"))
        .separator()
        .item(menu::item("delete", "Delete").destructive());
    let rows = menu::rows()
        .item(menu::item("back", "Back").inset().shortcut("⌘["))
        .item(menu::item("forward", "Forward").inset().shortcut("⌘]").disabled(true))
        .item(menu::item("reload", "Reload").inset().shortcut("⌘R"))
        .item(menu::sub("tools", "More Tools", tools).inset())
        .separator()
        .item(menu::checkbox("marks", "Show Bookmarks", d.bars[0]).on_select(|m: &mut Model, _| {
            demo(m).bars[0] = !demo(m).bars[0];
        }))
        .item(menu::checkbox("urls", "Show Full URLs", false))
        .separator()
        .inset_label("People")
        .radios(&d.person, &[("first", "First Person"), ("second", "Second Person")], |m: &mut Model, id| {
            demo(m).person = id.into();
        });
    context_menu("page", d.at)
        .state(&d.context, |m: &mut Model| &mut demo(m).context)
        .on_close(|m: &mut Model, _| demo(m).at = None)
        .focus_return("area")
        .width(208.)
        .rows(rows)
        .build(t, layer);
    area
}
fn selects(d: &Demo, t: &Theme, layer: &mut Vec<El>) -> El {
    let fruits = ["Apple", "Banana", "Blueberry", "Grapes", "Pineapple"];
    let fruit = select("fruit", "Fruit")
        .placeholder("Select a fruit")
        .value(d.fruit.as_deref())
        .width(180.)
        .group("Fruits")
        .choices(fruits.map(|f| choice(f, f).disabled(f == "Grapes")))
        .separator()
        .group("Vegetables")
        .choice(choice("Carrot", "Carrot"))
        .open(d.open == Some("fruit"))
        .on_open_change(toggles("fruit"))
        .on_change(|m: &mut Model, id, _| demo(m).fruit = Some(id.into()))
        .build(t, layer);
    let icon = |i: &'static rune::Icon| kit::glyph(i, 16., t.muted_foreground);
    let small = select("app", "App")
        .size(select::Size::Sm)
        .value(Some(&d.app))
        .choice(choice("calendar", "Calendar").picture(icon(&lucide::CALENDAR)))
        .choice(choice("mail", "Mail").picture(icon(&lucide::MAIL)))
        .choice(choice("terminal", "Terminal").picture(icon(&lucide::TERMINAL)))
        .open(d.open == Some("app"))
        .on_open_change(toggles("app"))
        .on_change(|m: &mut Model, id, _| demo(m).app = id.into())
        .build(t, layer);
    let zones: Vec<String> = (-11..=12).map(|h| format!("UTC{h:+}")).collect();
    let zone = select("zone", "Time zone")
        .placeholder("Time zone")
        .value(Some(&d.zone).filter(|z| *z != "utc").map(String::as_str))
        .width(140.)
        .popper(Side::Bottom, rune::Align::Start)
        .max_height(240.)
        .choices(zones.into_iter().map(|z| choice(z.clone(), z)))
        .open(d.open == Some("zone"))
        .on_open_change(toggles("zone"))
        .on_change(|m: &mut Model, id, _| demo(m).zone = id.into())
        .build(t, layer);
    let off = select("off", "Disabled").placeholder("Disabled").disabled(true).build(t, layer);
    let bad = select("bad", "Invalid").placeholder("Invalid").invalid(true).build(t, layer);
    row().gap(8.).center_y().child(fruit).child(small).child(zone).child(off).child(bad)
}
fn bar(d: &Demo, t: &Theme, layer: &mut Vec<El>) -> El {
    let find = menu::rows()
        .item(menu::item("web", "Search the web"))
        .separator()
        .item(menu::item("find", "Find..."))
        .item(menu::item("next", "Find Next"))
        .item(menu::item("previous", "Find Previous"));
    let share = ["Email link", "Messages", "Notes"].map(|n| menu::item(n, n));
    let file = menu::rows()
        .item(menu::item("tab", "New Tab").shortcut("⌘T"))
        .item(menu::item("window", "New Window").shortcut("⌘N"))
        .item(menu::item("incognito", "New Incognito Window").disabled(true))
        .separator()
        .item(menu::sub("share", "Share", menu::rows().items(share)))
        .separator()
        .item(menu::item("print", "Print...").shortcut("⌘P"));
    let edit = menu::rows()
        .item(menu::item("undo", "Undo").shortcut("⌘Z"))
        .item(menu::item("redo", "Redo").shortcut("⇧⌘Z"))
        .separator()
        .item(menu::sub("find", "Find", find))
        .separator()
        .items(["Cut", "Copy", "Paste"].map(|n| menu::item(n, n)));
    let view = menu::rows()
        .item(menu::checkbox("bookmarks", "Always Show Bookmarks Bar", d.bars[2]).on_select(
            |m: &mut Model, _| demo(m).bars[2] = !demo(m).bars[2],
        ))
        .item(menu::checkbox("urls", "Always Show Full URLs", true))
        .separator()
        .item(menu::item("reload", "Reload").inset().shortcut("⌘R"))
        .item(menu::item("force", "Force Reload").inset().shortcut("⇧⌘R").disabled(true))
        .separator()
        .item(menu::item("full", "Toggle Fullscreen").inset());
    let people = menu::rows()
        .radios(&d.person, &[("first", "First Person"), ("second", "Second Person")], |m: &mut Model, id| {
            demo(m).person = id.into();
        })
        .separator()
        .item(menu::item("add", "Add Profile...").inset());
    menubar("menubar", "Main", &d.bar, |m: &mut Model| &mut demo(m).bar)
        .menu("file", "File", file)
        .menu("edit", "Edit", edit)
        .menu("view", "View", view)
        .menu("profiles", "Profiles", people)
        .build(t, layer)
}
fn nav(d: &Demo, t: &Theme, layer: &mut Vec<El>) -> El {
    let go = |_: &mut Model, _: &mut Tx| {};
    let link = |title: &str, words: &str, on: bool| nav_link(title, title, words, on, t, go);
    let start = col()
        .w(384.)
        .child(link("Introduction", "Re-usable components built with Tailwind CSS.", true))
        .child(link("Installation", "How to install dependencies and structure your app.", false))
        .child(link("Typography", "Styles for headings, paragraphs, lists...etc", false));
    let parts = [
        ("Alert Dialog", "A modal dialog that interrupts the user with important content and expects a response."),
        ("Hover Card", "For sighted users to preview content available behind a link."),
        ("Progress", "Displays an indicator showing the completion progress of a task, typically displayed as a progress bar."),
        ("Scroll-area", "Visually or semantically separates content."),
        ("Tabs", "A set of layered sections of content that are displayed one at a time."),
        ("Tooltip", "A popup that displays information related to an element when the element receives keyboard focus or the mouse hovers over it."),
    ];
    let mut grid = col().w(500.).gap(8.);
    for two in parts.chunks(2) {
        let cells = two.iter().map(|(a, b)| col().w(246.).child(link(a, b, false)));
        grid = grid.child(row().gap(8.).children(cells));
    }
    navigation_menu("nav", "Main", &d.nav, |m: &mut Model| &mut demo(m).nav)
        .panel("Getting started", start)
        .panel("Components", grid)
        .link("Docs", false, go)
        .link("Blog", true, go)
        .link("Soon", false, go)
        .disabled()
        .build(t, layer)
}
fn nav_apart(d: &Demo, t: &Theme, layer: &mut Vec<El>) -> El {
    let go = |_: &mut Model, _: &mut Tx| {};
    let simple = ["Components", "Documentation", "Blocks"];
    let simple = col().w(200.).children(simple.map(|n| nav_link(n, n, "Read more about it.", false, t, go)));
    let icons = [("Backlog", &lucide::CIRCLE_HELP), ("To Do", &lucide::CIRCLE), ("Done", &lucide::CHECK)];
    let icons = col().w(200.).children(icons.map(|(n, i)| icon_link(n, i, n, t, go)));
    navigation_menu("apart", "Second", &d.apart, |m: &mut Model| &mut demo(m).apart)
        .panel("Simple", simple)
        .panel("With Icon", icons)
        .apart()
        .indicator()
        .build(t, layer)
}
fn commands() -> menu::Rows {
    menu::rows()
        .label("Suggestions")
        .item(menu::item("calendar", "Calendar").icon(&lucide::CALENDAR))
        .item(menu::item("emoji", "Search Emoji").icon(&lucide::SMILE))
        .item(menu::item("calculator", "Calculator").icon(&lucide::CALCULATOR).disabled(true))
        .separator()
        .label("Settings")
        .item(menu::item("profile", "Profile").icon(&lucide::USER).shortcut("⌘P"))
        .item(menu::item("billing", "Billing").icon(&lucide::CREDIT_CARD).shortcut("⌘B"))
        .item(menu::item("settings", "Settings").icon(&lucide::SETTINGS).shortcut("⌘S"))
}
const FRAMEWORKS: [&str; 5] = ["Next.js", "SvelteKit", "Nuxt.js", "Remix", "Astro"];
fn palette(d: &Demo, t: &Theme, layer: &mut Vec<El>) -> El {
    let open = button("palette", "Open dialog").variant(Variant::Outline).on_press(|m: &mut Model, _| {
        demo(m).dialog.clear();
        demo(m).open = Some("palette");
    });
    command("palette-list", &d.dialog, |m: &mut Model| &mut demo(m).dialog)
        .rows(commands())
        .dialog(d.open == Some("palette"), |m: &mut Model, _| demo(m).open = None, t, layer);
    let list = command("command", &d.command, |m: &mut Model| &mut demo(m).command).framed().rows(commands());
    row().gap(8.).items_start().child(col().w(384.).child(list.build(t))).child(open.build(t))
}
fn comboboxes(d: &Demo, t: &Theme, layer: &mut Vec<El>) -> El {
    let all = || FRAMEWORKS.map(|f| choice(f, f));
    let one = combobox("one", "Framework", &d.fields[0], |m: &mut Model| &mut demo(m).fields[0])
        .placeholder("Select a framework")
        .choices(all())
        .clearable()
        .value(d.one.as_deref(), |m: &mut Model, id, _| demo(m).one = id.map(Into::into))
        .build(t, layer);
    let zones = combobox("zones", "Timezone", &d.fields[1], |m: &mut Model| &mut demo(m).fields[1])
        .placeholder("Select a timezone")
        .empty("No timezones found.")
        .group("Americas")
        .choices(["(GMT-5) New York", "(GMT-8) Los Angeles", "(GMT-6) Chicago"].map(|z| choice(z, z)))
        .separator()
        .group("Europe")
        .choices(["(GMT+0) London", "(GMT+1) Paris", "(GMT+1) Berlin"].map(|z| choice(z, z)))
        .value(d.zone_name.as_deref(), |m: &mut Model, id, _| demo(m).zone_name = id.map(Into::into))
        .build(t, layer);
    let many = combobox("many", "Frameworks", &d.fields[2], |m: &mut Model| &mut demo(m).fields[2])
        .placeholder("Add framework")
        .choices(all())
        .values(&d.many, |m: &mut Model, id, _| {
            let many = &mut demo(m).many;
            match many.iter().position(|x| x == id) {
                Some(at) => drop(many.remove(at)),
                None => many.push(id.into()),
            }
        })
        .build(t, layer);
    let still = |key: &str, off: bool| {
        combobox(key, key, &d.fields[3], |m: &mut Model| &mut demo(m).fields[3])
            .placeholder("Select a framework")
            .width(180.)
            .choices(all())
            .disabled(off)
            .invalid(!off)
    };
    let shown = d.framework.clone().unwrap_or("Select framework...".into());
    let old = button("framework", shown).variant(Variant::Outline).trailing(&lucide::CHEVRONS_UP_DOWN);
    let old = old.on_press(|m: &mut Model, _| {
        demo(m).picker.clear();
        demo(m).open = Some("framework");
    });
    let rows = FRAMEWORKS.map(|f| {
        menu::checkbox(f, f, d.framework.as_deref() == Some(f)).on_select(move |m: &mut Model, _| {
            let now = &mut demo(m).framework;
            *now = if now.as_deref() == Some(f) { None } else { Some(f.into()) };
        })
    });
    command("framework-list", &d.picker, |m: &mut Model| &mut demo(m).picker)
        .placeholder("Search framework...")
        .empty("No framework found.")
        .rows(menu::rows().items(rows))
        .popover(d.open == Some("framework"), "framework", 200., |m: &mut Model, _| demo(m).open = None, t, layer);
    col()
        .gap(12.)
        .items_start()
        .child(row().gap(8.).items_start().child(one).child(zones))
        .child(row().gap(8.).items_start().child(many).child(old.build(t)))
        .child(row().gap(8.).child(still("Off", true).build(t, &mut vec![])).child(still("Bad", false).build(t, &mut vec![])))
}
pub fn stories(d: &Demo, t: &Theme, _cx: &mut Cx<Model>, layer: &mut Vec<El>) -> Vec<Story> {
    vec![
        story("Dropdown menu", account(d, t, layer)),
        story("Dropdown menu, checkboxes and radio group", marks(d, t, layer)),
        story("Dropdown menu opened by the app", anchored(d, t, layer)),
        story("Context menu", context(d, t, layer)),
        story("Select", selects(d, t, layer)),
        story("Menubar", bar(d, t, layer)),
        story("Navigation menu", nav(d, t, layer)),
        story("Navigation menu, panels apart", nav_apart(d, t, layer)),
        story("Combobox", comboboxes(d, t, layer)),
        story("Command", palette(d, t, layer)),
    ]
}

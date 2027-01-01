use super::*;
use kit::lucide;
use kit::shadcn::{
    Theme, button::*, context_menu::*, dropdown_menu::*, menu,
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
        .choice(choice("calendar", "Calendar").lead(icon(&lucide::CALENDAR)))
        .choice(choice("mail", "Mail").lead(icon(&lucide::MAIL)))
        .choice(choice("terminal", "Terminal").lead(icon(&lucide::TERMINAL)))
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
pub fn stories(d: &Demo, t: &Theme, _cx: &mut Cx<Model>, layer: &mut Vec<El>) -> Vec<Story> {
    vec![
        story("Dropdown menu", account(d, t, layer)),
        story("Dropdown menu, checkboxes and radio group", marks(d, t, layer)),
        story("Dropdown menu opened by the app", anchored(d, t, layer)),
        story("Context menu", context(d, t, layer)),
        story("Select", selects(d, t, layer)),
    ]
}

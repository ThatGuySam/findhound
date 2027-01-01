use super::*;
use kit::lucide;
use kit::shadcn::{
    Theme,
    alert_dialog::{self, alert_dialog},
    button::{Size, Variant, button, icon_button},
    dialog::dialog,
    drawer::{DrawerState, drawer},
    hover_card::{HoverState, hover_card},
    popover::{self, popover},
    sheet::sheet,
    sonner::{self, Kind, Position, Toasts},
    text_sm, text_xs, toast,
    tooltip::{self, Tips, help_look, tooltip},
    weight,
};
use rune::{Align, Side, Tx, el};

const SIDES: [(&str, Side); 4] =
    [("Top", Side::Top), ("Right", Side::Right), ("Bottom", Side::Bottom), ("Left", Side::Left)];

pub struct Demo {
    tips: Tips,
    /// The key of the popover, dialog, alert or sheet that is open.
    open: Option<String>,
    cards: [HoverState; 5],
    drawers: [DrawerState; 5],
    goal: i32,
    toasts: Toasts,
    base: Toasts,
    at: Position,
    rich: bool,
    close: bool,
    expand: bool,
    upload: u64,
    done: usize,
}
impl Default for Demo {
    fn default() -> Self {
        Self {
            tips: Tips::default(),
            open: None,
            cards: Default::default(),
            drawers: Default::default(),
            goal: 350,
            toasts: Toasts::default(),
            base: Toasts::default(),
            at: Position::BottomRight,
            rich: false,
            close: false,
            expand: false,
            upload: 0,
            done: 0,
        }
    }
}
fn demo(m: &mut Model) -> &mut Demo {
    &mut m.gallery.overlays
}
fn shut(m: &mut Model, _: &mut Tx) {
    demo(m).open = None;
}
/// A button that opens `key`, or closes it.
fn opener(key: &str, label: &str, t: &Theme) -> El {
    let to = key.to_string();
    let press = move |m: &mut Model, _: &mut Tx| {
        let d = demo(m);
        d.open = if d.open.as_deref() == Some(&to) { None } else { Some(to.clone()) };
    };
    button(format!("{key}-open"), label).variant(Variant::Outline).on_press(press).build(t)
}
fn line() -> El {
    row().gap(12.).center_y().flex_wrap().w_full()
}
fn quiet(s: impl Into<String>, t: &Theme) -> El {
    text(s.into()).font(text_sm(weight::REGULAR)).color(t.muted_foreground).wrap()
}
fn plain(s: impl Into<String>, t: &Theme) -> El {
    text(s.into()).font(text_sm(weight::REGULAR)).color(t.foreground).wrap()
}
/// A name and its value, as in a form.
fn setting(name: &str, value: &str, t: &Theme) -> El {
    let name = text(name).font(text_sm(weight::MEDIUM)).color(t.foreground).w(80.);
    let value = text(value).font(text_sm(weight::REGULAR)).color(t.foreground);
    let bare = if t.dark { t.input.alpha(0.045) } else { t.background };
    let value = row().h(32.).px(12.).center_y().grow(1.).radius(8.).fill(bare).border(1., t.input).child(value);
    row().gap(16.).center_y().child(name).child(value)
}

pub fn stories(d: &Demo, t: &Theme, cx: &mut Cx<Model>, layer: &mut Vec<El>) -> Vec<Story> {
    cx.help_look(help_look(t));
    let is = |k: &str| d.open.as_deref() == Some(k);
    let mut all = vec![];

    let help = |key: &str, icon, name: &str, tip: &str| {
        icon_button(key, icon, name).variant(Variant::Outline).build(t).help(tip)
    };
    let helps = line()
        .child(help("help-share", &lucide::SHARE, "Share", "Share this note"))
        .child(help("help-bell", &lucide::BELL, "Alerts", "Turn on alerts"))
        .child(help("help-trash", &lucide::TRASH_2, "Delete", "Move to the trash"))
        .child(quiet("Move along them: the second one doesn't wait.", t));
    all.push(story("Tooltip, for any .help()", helps));

    let mut tips = line();
    for (name, side) in SIDES {
        let key = format!("tip-{name}");
        let b = button(name, name).variant(Variant::Outline).build(t);
        let e = tooltip(key, &d.tips, |m| &mut demo(m).tips).trigger(b).side(side).text("Add to library");
        tips = tips.child(e.build(t, cx, layer));
    }
    let b = button("keys", "With a key").variant(Variant::Outline).build(t);
    let e = tooltip("tip-keys", &d.tips, |m| &mut demo(m).tips).trigger(b).text("Save changes");
    tips = tips.child(e.child(tooltip::key("⌘S", t)).build(t, cx, layer));
    let b = button("long", "Start").variant(Variant::Outline).build(t);
    let e = tooltip("tip-long", &d.tips, |m| &mut demo(m).tips).trigger(b).align(Align::Start);
    let e = e.text("Lines up with the start of its button, and the arrow still points at the middle");
    tips = tips.child(e.build(t, cx, layer));
    all.push(story("Tooltip, sides and content", tips));

    let form = popover("pop-form", is("pop-form"))
        .trigger(opener("pop-form", "Open popover", t))
        .name("Dimensions")
        .child(popover::header("Dimensions", "Set the dimensions for the layer.", t))
        .child(
            col()
                .gap(8.)
                .mt(16.)
                .child(setting("Width", "100%", t))
                .child(setting("Max. width", "300px", t))
                .child(setting("Height", "25px", t)),
        )
        .on_close(shut);
    let mut pops = line().child(form.build(t, cx, layer));
    for (name, align) in [("Start", Align::Start), ("Center", Align::Center), ("End", Align::End)] {
        let key = format!("pop-{name}");
        let e = popover(key.clone(), is(&key)).trigger(opener(&key, name, t)).align(align).width(160.);
        let e = e.name(name).child(plain("Lined up with its trigger.", t)).on_close(shut);
        pops = pops.child(e.build(t, cx, layer));
    }
    all.push(story("Popover", pops));
    let mut pops = line();
    for (name, side) in SIDES {
        let key = format!("pop-{name}");
        let e = popover(key.clone(), is(&key)).trigger(opener(&key, name, t)).side(side).width(160.);
        let e = e.name(name).child(plain("It flips when there is no room.", t)).on_close(shut);
        pops = pops.child(e.build(t, cx, layer));
    }
    all.push(story("Popover, sides", pops));

    let about = || {
        let logo = row().center().w(40.).h(40.).radius(999.).fill(t.muted);
        let logo = logo.child(kit::glyph(&lucide::GIT_BRANCH, 20., t.foreground));
        let words = col()
            .gap(4.)
            .grow(1.)
            .min_w(0.)
            .child(text("@fieldnotes").font(text_sm(weight::SEMIBOLD)).color(t.foreground))
            .child(plain("Short notes on birds, maps and weather.", t))
            .child(text("Joined December 2021").font(text_xs(weight::REGULAR)).color(t.muted_foreground));
        row().gap(16.).items_start().child(logo).child(words)
    };
    let mut cards = line();
    let link = button("link", "@fieldnotes").variant(Variant::Link).build(t);
    let e = hover_card("card-link", &d.cards[0], |m| &mut demo(m).cards[0]).trigger(link).width(320.);
    cards = cards.child(e.child(about()).build(t, cx, layer));
    for (i, (name, side)) in SIDES.into_iter().enumerate() {
        let b = button(name, name).variant(Variant::Outline).build(t);
        let e = hover_card(format!("card-{name}"), &d.cards[i + 1], move |m| &mut demo(m).cards[i + 1]);
        let e = e.trigger(b).side(side).delays(0.1, 0.1).child(about());
        cards = cards.child(e.build(t, cx, layer));
    }
    all.push(story("Hover card", cards));

    let dialogs = line()
        .child(opener("dialog-form", "Edit profile", t))
        .child(opener("dialog-long", "Scrollable content", t))
        .child(opener("dialog-plain", "No close button", t));
    all.push(story("Dialog", dialogs));
    let save = button("save", "Save changes").on_press(shut).build(t);
    let cancel = button("cancel", "Cancel").variant(Variant::Outline).on_press(shut).build(t);
    dialog("dialog-form", is("dialog-form"))
        .title("Edit profile")
        .description("Make changes to your profile here. Click save when you're done.")
        .max_width(425.)
        .child(col().gap(12.).child(setting("Name", "Field Notes", t)).child(setting("Handle", "@fieldnotes", t)))
        .footer([cancel, save])
        .focus_return("dialog-form-open")
        .on_close(shut)
        .build(t, cx, layer);
    let words = "Each section says what changed, why, and what to do about it. Read the ones that \
                 name something you use and skip the rest.";
    dialog("dialog-long", is("dialog-long"))
        .title("Release notes")
        .description("The header and the footer stay where they are.")
        .children((1..13).map(|i| plain(format!("{i}. {words}"), t).mb(16.)))
        .scroll(true)
        .footer_close("Close")
        .focus_return("dialog-long-open")
        .on_close(shut)
        .build(t, cx, layer);
    dialog("dialog-plain", is("dialog-plain"))
        .title("No close button")
        .description("This one has no button in the corner. Press Escape or outside of it.")
        .close_button(false)
        .focus_return("dialog-plain-open")
        .on_close(shut)
        .build(t, cx, layer);

    let alerts = line()
        .child(opener("alert-basic", "Default", t))
        .child(opener("alert-media", "With media", t))
        .child(opener("alert-small", "Small", t))
        .child(opener("alert-delete", "Small, destructive", t));
    all.push(story("Alert dialog", alerts));
    let count = |m: &mut Model, _: &mut Tx| demo(m).done += 1;
    alert_dialog("alert-basic", is("alert-basic"))
        .title("Are you absolutely sure?")
        .description("This can't be undone. It permanently deletes the folder and the notes in it.")
        .action("Continue", Variant::Default, count)
        .focus_return("alert-basic-open")
        .on_close(shut)
        .build(t, cx, layer);
    alert_dialog("alert-media", is("alert-media"))
        .title("Share this notebook?")
        .description("Anyone with the link can read it and leave comments.")
        .media(&lucide::USER_PLUS)
        .action("Share", Variant::Default, count)
        .focus_return("alert-media-open")
        .on_close(shut)
        .build(t, cx, layer);
    alert_dialog("alert-small", is("alert-small"))
        .size(alert_dialog::Size::Sm)
        .title("Allow accessory to connect?")
        .description("Do you want to allow the USB accessory to connect to this device?")
        .cancel("Don't allow")
        .action("Allow", Variant::Default, count)
        .focus_return("alert-small-open")
        .on_close(shut)
        .build(t, cx, layer);
    alert_dialog("alert-delete", is("alert-delete"))
        .size(alert_dialog::Size::Sm)
        .title("Delete chat?")
        .description("This will permanently delete this conversation.")
        .media(&lucide::TRASH_2)
        .media_colors(t.destructive.alpha(if t.dark { 0.2 } else { 0.1 }), t.destructive)
        .action("Delete", Variant::Destructive, count)
        .focus_return("alert-delete-open")
        .on_close(shut)
        .build(t, cx, layer);

    let mut sheets = line();
    for (name, side) in SIDES {
        let key = format!("sheet-{name}");
        sheets = sheets.child(opener(&key, name, t));
        let save = button("save", "Save changes").on_press(shut).build(t);
        let stop = button("stop", "Close").variant(Variant::Outline).on_press(shut).build(t);
        let fields = col().px(16.).gap(12.);
        sheet(key.clone(), is(&key))
            .side(side)
            .title("Edit profile")
            .description("Make changes to your profile here. Click save when you're done.")
            .child(fields.child(setting("Name", "Field Notes", t)).child(setting("Handle", "@fieldnotes", t)))
            .footer([save, stop])
            .focus_return(format!("{key}-open"))
            .on_close(shut)
            .build(t, cx, layer);
    }
    all.push(story("Sheet", sheets));

    let mut drawers = line();
    for i in 0..5 {
        let (name, side) = if i == 4 { ("Scrollable", Side::Bottom) } else { SIDES[i] };
        let key = format!("drawer-{name}");
        let press = move |m: &mut Model, _: &mut Tx| demo(m).drawers[i].open();
        let b = button(format!("{key}-open"), name).variant(Variant::Outline).on_press(press);
        drawers = drawers.child(b.build(t));
        let done = move |m: &mut Model, _: &mut Tx| demo(m).drawers[i].close();
        let mut e = drawer(key.clone(), &d.drawers[i], move |m| &mut demo(m).drawers[i])
            .side(side)
            .title("Move goal")
            .description("Set your daily activity goal.")
            .footer([
                button("submit", "Submit").on_press(done).build(t),
                button("cancel", "Cancel").variant(Variant::Outline).on_press(done).build(t),
            ])
            .focus_return(format!("{key}-open"));
        e = if i == 4 {
            e.scroll(true).children((1..13).map(|i| plain(format!("{i}. {words}"), t).px(16.).mb(16.)))
        } else {
            e.child(goal(d.goal, t))
        };
        e.build(t, cx, layer);
    }
    all.push(story("Drawer, drag it out", drawers));

    let pop = |key: &'static str, kind: Kind, title: &'static str| {
        let show = move |m: &mut Model, tx: &mut Tx| {
            demo(m).toasts.show(sonner::toast(title).kind(kind), tx);
        };
        button(key, key).variant(Variant::Outline).on_press(show).build(t)
    };
    let note = |_: &mut Model, _: &mut Tx| {};
    let full = move |m: &mut Model, tx: &mut Tx| {
        let e = sonner::toast("Event has been created").description("Sunday at 9:00 AM");
        demo(m).toasts.show(e.action("Undo", note), tx);
    };
    let ask = move |m: &mut Model, tx: &mut Tx| {
        let e = sonner::toast("Delete 3 notes?").stays().cancel("Keep", note).action("Delete", note);
        demo(m).toasts.show(e, tx);
    };
    let load = |m: &mut Model, tx: &mut Tx| {
        let d = demo(m);
        d.upload = d.toasts.show(sonner::toast("Uploading…").kind(Kind::Loading), tx);
    };
    let done = |m: &mut Model, tx: &mut Tx| {
        let d = demo(m);
        d.toasts.update(d.upload, sonner::toast("Upload finished").kind(Kind::Success), tx);
    };
    let toasts = line()
        .child(pop("Plain", Kind::Default, "Event has been created"))
        .child(pop("Success", Kind::Success, "Event has been created"))
        .child(pop("Info", Kind::Info, "Be at the area 10 minutes before the event time"))
        .child(pop("Warning", Kind::Warning, "Event start time cannot be earlier than 8 AM"))
        .child(pop("Error", Kind::Error, "Event has not been created"))
        .child(button("With action", "With action").variant(Variant::Outline).on_press(full).build(t))
        .child(button("Two buttons", "Two buttons").variant(Variant::Outline).on_press(ask).build(t))
        .child(button("Loading", "Loading").variant(Variant::Outline).on_press(load).build(t))
        .child(button("Finish", "Finish loading").variant(Variant::Outline).on_press(done).build(t));
    all.push(story("Sonner", toasts));

    let places = [
        ("Top left", Position::TopLeft),
        ("Top center", Position::TopCenter),
        ("Top right", Position::TopRight),
        ("Bottom left", Position::BottomLeft),
        ("Bottom center", Position::BottomCenter),
        ("Bottom right", Position::BottomRight),
    ];
    let picked = |on: bool| if on { Variant::Secondary } else { Variant::Ghost };
    let mut options = line().gap(4.);
    for (name, at) in places {
        let press = move |m: &mut Model, tx: &mut Tx| {
            demo(m).at = at;
            demo(m).toasts.show(sonner::toast("Event has been created").description("Sunday at 9:00 AM"), tx);
        };
        options = options.child(button(name, name).size(Size::Sm).variant(picked(d.at == at)).on_press(press).build(t));
    }
    let flag = |name: &'static str, on: bool, f: fn(&mut Demo)| {
        let press = move |m: &mut Model, _: &mut Tx| f(demo(m));
        button(name, name).size(Size::Sm).variant(picked(on)).on_press(press).build(t)
    };
    options = options
        .child(el().w(1.).h(16.).mx(8.).fill(t.border))
        .child(flag("Rich colors", d.rich, |d| d.rich = !d.rich))
        .child(flag("Close button", d.close, |d| d.close = !d.close))
        .child(flag("Expand", d.expand, |d| d.expand = !d.expand));
    all.push(story("Sonner, position and options", options));
    sonner::toaster("sonner", &d.toasts, |m: &mut Model| &mut demo(m).toasts)
        .position(d.at)
        .rich_colors(d.rich)
        .close_button(d.close)
        .expand(d.expand)
        .build(t, cx, layer);

    let mut base = line();
    for (name, kind) in [
        ("Message", Kind::Default),
        ("Saved", Kind::Success),
        ("Notice", Kind::Info),
        ("Careful", Kind::Warning),
        ("Failed", Kind::Error),
        ("Working", Kind::Loading),
    ] {
        let press = move |m: &mut Model, tx: &mut Tx| {
            let e = sonner::toast("Scheduled: catch up").description("Friday, February 10 at 5:57 PM");
            demo(m).base.show(e.kind(kind).action("Undo", note), tx);
        };
        base = base.child(button(name, name).variant(Variant::Outline).on_press(press).build(t));
    }
    all.push(story("Toast, from the Base UI kit", base));
    toast::toaster("toast", &d.base, |m: &mut Model| &mut demo(m).base).build(t, cx, layer);
    all
}
/// The number that shadcn's drawer example sets.
fn goal(n: i32, t: &Theme) -> El {
    let step = |key: &str, icon, name: &str, by: i32| {
        let press = move |m: &mut Model, _: &mut Tx| demo(m).goal = (demo(m).goal + by).clamp(200, 400);
        let off = !(200..=400).contains(&(n + by));
        let b = icon_button(key, icon, name).variant(Variant::Outline).size(Size::IconSm);
        b.disabled(off).on_press(press).build(t)
    };
    let number = text(n.to_string()).font(kit::font(56., 56., weight::SEMIBOLD)).color(t.foreground);
    let unit = text("CALORIES A DAY").font(text_xs(weight::REGULAR)).color(t.muted_foreground);
    row()
        .padding(16.)
        .gap(16.)
        .center()
        .child(step("less", &lucide::MINUS, "Less", -10))
        .child(col().w(140.).items_center().child(number).child(unit))
        .child(step("more", &lucide::PLUS, "More", 10))
}

use super::*;
use kit::lucide;
use kit::shadcn::button::{self as btn, Button, button, icon_button};
use kit::shadcn::{
    Theme, alert, aspect_ratio::aspect_ratio, avatar, badge, button_group::button_group,
    empty::empty, kbd::*, label::label, progress::*, separator::separator, skeleton::*,
    spinner::spinner, text_sm, text_xs, toggle, toggle_group as tg, weight,
};
use rune::{Pixels, Tx, spacer};

pub struct Demo {
    pressed: usize,
    loading: bool,
    bold: bool,
    saved: bool,
    marks: Vec<String>,
    view: Option<String>,
    look: String,
    weight: String,
    done: f32,
    faces: [Pixels; 3],
}
impl Default for Demo {
    fn default() -> Self {
        Self {
            pressed: 0,
            loading: false,
            bold: false,
            saved: true,
            marks: vec!["bold".into()],
            view: Some("all".into()),
            look: "shadcn".into(),
            weight: "Normal".into(),
            done: 0.66,
            faces: [[250, 170, 90], [90, 160, 240], [160, 120, 230]].map(face),
        }
    }
}
/// A made-up portrait: a head and shoulders on a soft background.
fn face([r, g, b]: [u8; 3]) -> Pixels {
    const N: i32 = 80;
    let mut out = vec![];
    for y in 0..N {
        for x in 0..N {
            let (dx, dy) = (x - N / 2, y - 32);
            let head = dx * dx + dy * dy < 15 * 15;
            let body = dx * dx + (y - 82) * (y - 82) < 30 * 30;
            let k = if head || body { 95 } else { 255 - y };
            out.extend([r, g, b].map(|c| (c as i32 * k / 255) as u8));
            out.push(255);
        }
    }
    Pixels::from_rgba(N as u32, N as u32, out)
}
fn say(s: &str, style: rune::TextStyle, c: rune::Color) -> El {
    text(s).font(style).color(c)
}
pub fn stories(d: &Demo, t: &Theme, _cx: &mut Cx<Model>, _layer: &mut Vec<El>) -> Vec<Story> {
    let line = || row().flex_wrap().gap(12.).center_y();
    let press = |m: &mut Model, _: &mut Tx| m.gallery.actions.pressed += 1;
    let quiet = t.muted_foreground;
    let small = text_sm(weight::REGULAR);
    let go = |b: Button| b.on_press(press).build(t);
    let kinds = [
        ("Default", btn::Variant::Default),
        ("Secondary", btn::Variant::Secondary),
        ("Destructive", btn::Variant::Destructive),
        ("Outline", btn::Variant::Outline),
        ("Ghost", btn::Variant::Ghost),
        ("Link", btn::Variant::Link),
    ];
    let outline = |key: &str, name: &str| button(key, name).variant(btn::Variant::Outline);
    let ghost = |key: &str, name: &str| button(key, name).variant(btn::Variant::Ghost);
    let sizes = [
        ("xs", btn::Size::Xs, btn::Size::IconXs),
        ("sm", btn::Size::Sm, btn::Size::IconSm),
        ("default", btn::Size::Default, btn::Size::Icon),
        ("lg", btn::Size::Lg, btn::Size::IconLg),
    ];
    let sized = sizes.iter().flat_map(|&(n, s, i)| {
        let icon = icon_button(format!("{n}-icon"), &lucide::ARROW_UP_RIGHT, "Open");
        let words = go(outline(n, n).size(s));
        let both = go(outline(&format!("{n}-both"), n).size(s).icon(&lucide::MAIL));
        [words, both, go(icon.size(i).variant(btn::Variant::Outline))]
    });
    let load = |m: &mut Model, _: &mut Tx| m.gallery.actions.loading ^= true;
    let states = line()
        .child(button("off", "Disabled").disabled(true).build(t))
        .child(outline("off2", "Disabled").disabled(true).build(t))
        .child(outline("bad", "Invalid").invalid(true).on_press(press).build(t))
        .child(ghost("lit", "Menu open").lit(true).expanded(true).trailing(&lucide::CHEVRON_DOWN).build(t))
        .child(button("wait", "Loading").size(btn::Size::Sm).loading(true).build(t))
        .child(outline("wait2", "Please wait").size(btn::Size::Sm).loading(true).build(t))
        .child(button("load", "Save").icon(&lucide::DOWNLOAD).loading(d.loading).on_press(load).build(t))
        .child(ghost("load2", if d.loading { "Stop" } else { "Start" }).on_press(load).build(t));
    let content = line()
        .child(go(outline("key", "Accept").child(kbd("⏎").build(t).mr(-2.))))
        .child(go(outline("count", "Inbox").icon(&lucide::INBOX).child(badge::counter(d.pressed).variant(badge::Variant::Secondary).build(t))))
        .child(go(button("next", "Continue").trailing(&lucide::ARROW_RIGHT)));
    // How the app uses them on a selected row, where the accent would not show.
    let on_accent = if t.dark { kit::rgb(0xffffff).alpha(0.1) } else { kit::rgb(0x0a0a0a).alpha(0.08) };
    let tool = |key: &str, i, name: &str| {
        let b = icon_button(key, i, name).variant(btn::Variant::Ghost).size(btn::Size::IconSm);
        b.ink(quiet).hover_ink(t.foreground)
    };
    let picked = row().w(420.).h(50.).px(10.).gap(12.).center_y().radius(6.).fill(t.accent);
    let picked = picked
        .child(say("Weekly plan", text_sm(weight::MEDIUM), t.foreground))
        .child(badge::badge("Open").variant(badge::Variant::Outline).compact().dot(kit::rgb(0x22c55e)).build(t))
        .child(spacer())
        .child(
            row()
                .gap(2.)
                .child(go(tool("row-copy", &lucide::COPY, "Copy").hover_fill(on_accent)))
                .child(go(tool("row-folder", &lucide::FOLDER, "Show").hover_fill(on_accent)))
                .child(go(tool("row-open", &lucide::EXTERNAL_LINK, "Open").hover_fill(on_accent))),
        );
    let bar = row().w(420.).gap(4.).center_y();
    let bar = bar
        .child(go(tool("top-x", &lucide::X, "Clear")))
        .child(go(tool("top-history", &lucide::HISTORY, "Recent")))
        .child(go(tool("top-settings", &lucide::SETTINGS, "Settings")))
        .child(spacer())
        .child(go(ghost("bar-open", "Open").size(btn::Size::Xs).ink(quiet).hover_ink(t.foreground).child(kbd("⏎").build(t))))
        .child(go(ghost("bar-act", "Actions").size(btn::Size::Xs).ink(quiet).hover_ink(t.foreground).child(kbd_group(["⌘", "K"]).build(t))));

    let more = |key: &str| icon_button(key, &lucide::ELLIPSIS, "More").variant(btn::Variant::Outline);
    let back = icon_button("g-back", &lucide::ARROW_LEFT, "Back").variant(btn::Variant::Outline);
    let groups = button_group()
        .group(button_group().child(go(back)))
        .group(button_group().child(go(outline("g-archive", "Archive"))).child(go(outline("g-report", "Report"))))
        .group(button_group().child(go(outline("g-snooze", "Snooze"))).child(go(more("g-more"))));
    let split = |v, key: &str| {
        button_group()
            .child(go(button(format!("{key}-a"), "Button").variant(v)))
            .separator()
            .child(go(icon_button(format!("{key}-b"), &lucide::PLUS, "Add").variant(v)))
    };
    let plus = |key: &str, i| go(icon_button(key, i, "Zoom").variant(btn::Variant::Outline));
    let others = row()
        .gap(16.)
        .items_start()
        .child(split(btn::Variant::Secondary, "s1").build(t))
        .child(split(btn::Variant::Default, "s2").build(t))
        .child(button_group().icon_text(&lucide::GLOBE, "https://").child(go(outline("g-copy", "Copy"))).build(t))
        .child(button_group().vertical().child(plus("v1", &lucide::PLUS)).child(plus("v2", &lucide::MINUS)).build(t));

    let tags = [
        ("Default", badge::Variant::Default),
        ("Secondary", badge::Variant::Secondary),
        ("Destructive", badge::Variant::Destructive),
        ("Outline", badge::Variant::Outline),
        ("Ghost", badge::Variant::Ghost),
        ("Link", badge::Variant::Link),
    ];
    let green = kit::rgb(0x22c55e);
    let soft = if t.dark { (0x172554, 0x93c5fd) } else { (0xeff6ff, 0x1d4ed8) };
    let rich = line()
        .child(badge::badge("Open").variant(badge::Variant::Secondary).dot(green).compact().build(t))
        .child(badge::badge("File missing").variant(badge::Variant::Outline).icon(&lucide::TRIANGLE_ALERT).ink(t.destructive).compact().build(t))
        .child(badge::badge("Verified").variant(badge::Variant::Secondary).icon(&lucide::BADGE_CHECK).build(t))
        .child(badge::badge("Blue").fill(kit::rgb(soft.0)).ink(kit::rgb(soft.1)).build(t))
        .child(badge::badge("Deleting").variant(badge::Variant::Destructive).loading(true).build(t))
        .child(badge::badge("Invalid").variant(badge::Variant::Outline).invalid(true).build(t))
        .child(badge::counter(8).build(t))
        .child(badge::counter(99).variant(badge::Variant::Destructive).build(t))
        .child(badge::counter("20+").variant(badge::Variant::Outline).build(t));
    let links = tags.map(|(n, v)| {
        let b = badge::badge(n).variant(v).trailing(&lucide::ARROW_UP_RIGHT);
        b.on_press(format!("badge-{n}"), press).build(t)
    });

    let bold = |m: &mut Model, on, _: &mut Tx| m.gallery.actions.bold = on;
    let save = |m: &mut Model, on, _: &mut Tx| m.gallery.actions.saved = on;
    let mark = kit::rgb(0x3b82f6);
    let toggles = line()
        .child(toggle::icon_toggle("t-bold", &lucide::BOLD, "Bold", d.bold).on_change(bold).build(t))
        .child(toggle::toggle("t-italic", "Italic", d.bold).icon(&lucide::ITALIC).variant(toggle::Variant::Outline).on_change(bold).build(t))
        .child(toggle::toggle("t-save", "Bookmark", d.saved).icon(&lucide::BOOKMARK).icon_on(mark).variant(toggle::Variant::Outline).size(toggle::Size::Sm).on_change(save).build(t))
        .child(toggle::toggle("t-sm", "Small", d.bold).size(toggle::Size::Sm).on_change(bold).build(t))
        .child(toggle::toggle("t-lg", "Large", d.bold).size(toggle::Size::Lg).on_change(bold).build(t))
        .child(toggle::toggle("t-off", "Disabled", false).disabled(true).build(t))
        .child(toggle::toggle("t-bad", "Invalid", false).variant(toggle::Variant::Outline).invalid(true).build(t));
    let marks = || {
        [
            tg::icon_item("bold", &lucide::BOLD, "Bold"),
            tg::icon_item("italic", &lucide::ITALIC, "Italic"),
            tg::icon_item("underline", &lucide::UNDERLINE, "Underline"),
        ]
    };
    let set_mark = |m: &mut Model, id: &str, on: bool, _: &mut Tx| {
        let all = &mut m.gallery.actions.marks;
        all.retain(|x| x != id);
        if on {
            all.push(id.into());
        }
    };
    let set_view = |m: &mut Model, id: &str, on: bool, _: &mut Tx| {
        m.gallery.actions.view = on.then(|| id.into());
    };
    let set_look = |m: &mut Model, id: &str, _: bool, _: &mut Tx| m.gallery.actions.look = id.into();
    let set_weight = |m: &mut Model, id: &str, _: bool, _: &mut Tx| m.gallery.actions.weight = id.into();
    let views = || [tg::item("all", "All"), tg::item("missed", "Missed"), tg::item("spam", "Spam").disabled(true)];
    let looks = [tg::item("Swift", "Swift"), tg::item("shadcn", "shadcn")];
    let tgroups = line()
        .child(tg::toggle_group("tg-marks", "Text style", marks()).multiple(d.marks.clone()).variant(toggle::Variant::Outline).on_change(set_mark).build(t))
        .child(tg::toggle_group("tg-plain", "Text style", marks()).multiple(d.marks.clone()).on_change(set_mark).build(t))
        .child(tg::toggle_group("tg-view", "Calls", views()).selected(d.view.as_deref()).variant(toggle::Variant::Outline).on_change(set_view).build(t))
        .child(tg::toggle_group("tg-look", "Look", looks).selected(Some(&d.look)).required().variant(toggle::Variant::Outline).size(toggle::Size::Sm).on_change(set_look).build(t))
        .child(tg::toggle_group("tg-gap", "Calls", views()).selected(d.view.as_deref()).variant(toggle::Variant::Outline).size(toggle::Size::Sm).spacing(8.).on_change(set_view).build(t))
        .child(tg::toggle_group("tg-off", "Text style", marks()).multiple(["italic"]).disabled(true).variant(toggle::Variant::Outline).build(t));
    let weights = [("Light", 300.), ("Normal", 400.), ("Medium", 500.), ("Bold", 700.)].map(|(n, w)| {
        let sample = say("Aa", kit::font(24., 24., w), t.foreground);
        let e = col().center().h(64.).w(38.).gap(4.).child(sample).child(say(n, text_xs(weight::REGULAR), quiet));
        tg::item(n, "").name(n).child(e)
    });
    let tall = row()
        .gap(16.)
        .items_start()
        .child(tg::toggle_group("tg-v", "Text style", marks()).multiple(d.marks.clone()).vertical().variant(toggle::Variant::Outline).on_change(set_mark).build(t))
        .child(tg::toggle_group("tg-v2", "Text style", marks()).multiple(d.marks.clone()).vertical().spacing(4.).on_change(set_mark).build(t))
        .child(tg::toggle_group("tg-weight", "Font weight", weights).selected(Some(&d.weight)).required().spacing(8.).height(64.).variant(toggle::Variant::Outline).on_change(set_weight).build(t));

    let tip = row().h(32.).px(12.).gap(8.).center_y().radius(8.).fill(t.foreground);
    let keys = line()
        .child(kbd_group(["⌘", "⇧", "⌥", "⌃"]).build(t))
        .child(kbd_group(["Ctrl"]).text("+").key(kbd("B")).build(t))
        .child(kbd_icon(&lucide::CORNER_DOWN_LEFT, "Return").build(t))
        .child(tip.child(say("Save", text_xs(weight::REGULAR), t.background)).child(kbd("S").on_tooltip(true).build(t)));
    let spins = line()
        .child(spinner().size(12.).build(t))
        .child(spinner().build(t))
        .child(spinner().size(24.).build(t))
        .child(spinner().size(32.).color(quiet).build(t));
    let bones = row()
        .gap(48.)
        .items_start()
        .child(row().gap(16.).center_y().child(skeleton_circle(48.).build(t)).child(
            col().gap(8.).child(skeleton(16.).w(250.).build(t)).child(skeleton(16.).w(200.).build(t)),
        ))
        .child(row().gap(12.).h(50.).center_y().child(skeleton(28.).w(28.).build(t)).child(
            col().gap(7.).child(skeleton(12.).w(190.).build(t)).child(skeleton(10.).w(120.).build(t)),
        ));
    let parts = col()
        .w(300.)
        .gap(16.)
        .child(say("Workspace", text_sm(weight::MEDIUM), t.foreground))
        .child(separator().build(t))
        .child(
            row()
                .h(20.)
                .gap(16.)
                .center_y()
                .child(say("Notes", small, t.foreground))
                .child(separator().vertical().build(t))
                .child(say("Files", small, t.foreground))
                .child(separator().vertical().meaningful(true).build(t))
                .child(say("Sites", small, t.foreground)),
        );
    let [a, b, c] = d.faces.clone().map(Some);
    let crowd = || {
        [
            avatar::avatar("AK", "Avery").image(a.clone()),
            avatar::avatar("BN", "Blake").image(b.clone()),
            avatar::avatar("CM", "Casey"),
        ]
    };
    let people = line()
        .child(avatar::avatar("AK", "Avery").image(a.clone()).size(avatar::Size::Sm).badge(None).build(t))
        .child(avatar::avatar("BN", "Blake").image(b.clone()).badge(Some(kit::rgb(0x16a34a))).build(t))
        .child(avatar::avatar("CM", "Casey").image(c).size(avatar::Size::Lg).badge_icon(&lucide::CHECK).build(t))
        .child(avatar::avatar("DW", "Drew").size(avatar::Size::Sm).build(t))
        .child(avatar::avatar("DW", "Drew").build(t))
        .child(avatar::avatar("DW", "Drew").size(avatar::Size::Lg).build(t))
        .child(avatar::avatar_group(crowd()).size(avatar::Size::Sm).count("+3").build(t))
        .child(avatar::avatar_group(crowd()).count("+3").build(t))
        .child(avatar::avatar_group(crowd()).size(avatar::Size::Lg).count_icon(&lucide::PLUS, "Add someone").build(t));

    let step = |by: f32| move |m: &mut Model, _: &mut Tx| {
        let v = &mut m.gallery.actions.done;
        *v = (*v + by).clamp(0., 1.);
    };
    let bars = col()
        .w(384.)
        .gap(20.)
        .child(progress(d.done).name("Upload").build(t))
        .child(progress(d.done).title("Upload progress").show_value().build(t))
        .child(progress_indeterminate().name("Indexing").build(t))
        .child(
            row()
                .gap(8.)
                .child(outline("less", "Less").size(btn::Size::Sm).on_press(step(-0.2)).build(t))
                .child(outline("more", "More").size(btn::Size::Sm).on_press(step(0.2)).build(t)),
        );
    let labels = line()
        .child(label("Bold").target("t-bold").on_press(|m: &mut Model, _| m.gallery.actions.bold ^= true).build(t))
        .child(label("With help").child(glyph_info(quiet)).build(t))
        .child(label("Disabled").disabled(true).build(t))
        .child(label("Invalid").invalid(true).build(t));
    let picture = |p: &Pixels| row().pixels_fit(p, rune::SurfaceFit::Fill);
    let ratios = row()
        .gap(16.)
        .items_start()
        .child(col().w(240.).child(aspect_ratio(16. / 9.).radius(10.).child(picture(&d.faces[1])).build()))
        .child(col().w(135.).child(aspect_ratio(1.).radius(10.).child(picture(&d.faces[0])).build()))
        .child(col().w(76.).child(aspect_ratio(9. / 16.).radius(10.).child(picture(&d.faces[2])).build()));
    let learn = button("e-learn", "Learn more").variant(btn::Variant::Link).size(btn::Size::Sm);
    let voids = row()
        .w_full()
        .gap(16.)
        .items_stretch()
        .child(
            empty("No projects yet")
                .icon(&lucide::FOLDER)
                .description("You haven't created any projects yet. Get started by creating your first project.")
                .action(go(button("e-new", "Create project")))
                .action(go(outline("e-import", "Import")))
                .footer(go(learn.ink(quiet).trailing(&lucide::ARROW_UP_RIGHT)))
                .padding(24.)
                .build(t),
        )
        .child(
            empty("Cloud storage is empty")
                .media(avatar::avatar_group(crowd()).size(avatar::Size::Lg).build(t))
                .description("Upload files to open them anywhere.")
                .action(go(outline("e-up", "Upload files").size(btn::Size::Sm)))
                .outline()
                .padding(24.)
                .build(t),
        );
    let amber = if t.dark { [0x451a03, 0x78350f, 0xfffbeb] } else { [0xfffbeb, 0xfde68a, 0x78350f] };
    let [af, ab, ai] = amber.map(kit::rgb);
    let alerts = col()
        .w(480.)
        .gap(16.)
        .child(
            alert::alert("Changes saved")
                .icon(&lucide::CIRCLE_CHECK)
                .description("Your settings are stored on this device and apply the next time you search.")
                .build(t),
        )
        .child(
            alert::alert("Unable to open the file")
                .variant(alert::Variant::Destructive)
                .icon(&lucide::CIRCLE_ALERT)
                .description("Check these and try again:")
                .child(say("•  The disk is connected", small, t.destructive.alpha(0.9)))
                .child(say("•  The file has not moved", small, t.destructive.alpha(0.9)))
                .build(t),
        )
        .child(
            alert::alert("Dark mode is available")
                .description("Turn it on in settings.")
                .action(go(button("a-on", "Enable").size(btn::Size::Xs)))
                .build(t),
        )
        .child(alert::alert("This index is a week old").icon(&lucide::TRIANGLE_ALERT).description("Refresh it to see newer files.").colors(af, ab, ai).build(t))
        .child(alert::alert("").description("Only a description.").build(t));
    vec![
        story("Button", line().children(kinds.map(|(n, v)| go(button(n, n).variant(v))))),
        story("Button, sizes", line().children(sized)),
        story("Button, states", states),
        story("Button, content", content),
        story("In the app", col().gap(8.).child(bar).child(picked)),
        story("Button group", groups.build(t)),
        story("Button group, separator, text and vertical", others),
        story("Badge", line().children(tags.map(|(n, v)| badge::badge(n).variant(v).build(t)))),
        story("Badge, content", rich),
        story("Badge, links", line().children(links)),
        story("Toggle", toggles),
        story("Toggle group", tgroups),
        story("Toggle group, vertical and custom", tall),
        story("Kbd", keys),
        story("Spinner", spins),
        story("Skeleton", bones),
        story("Separator", parts),
        story("Avatar", people),
        story("Progress", bars),
        story("Label", labels),
        story("Aspect ratio", ratios),
        story("Empty", voids),
        story("Alert", alerts),
    ]
}
fn glyph_info(c: rune::Color) -> El {
    kit::glyph(&lucide::INFO, 14., c)
}

use super::*;
use kit::swift::{
    Theme, badge::*, button::*, key_cap::*, marked::*, picker::*, placeholder::*, progress, slider::*,
    stepper::*, text_field::*, tile::*, toggle::*,
};
use kit::{glyph, lucide};
use rune::{TextEdit, Tx, el};
use rune_headless::number_field::NumberFieldState;

pub struct Demo {
    presses: usize,
    on: bool,
    checks: [bool; 2],
    sort: String,
    app: String,
    open: Option<&'static str>,
    view: usize,
    align: usize,
    radio: usize,
    volume: f32,
    speed: f32,
    count: f64,
    copies: NumberFieldState,
    name: TextEdit,
    search: TextEdit,
    secret: TextEdit,
}
impl Default for Demo {
    fn default() -> Self {
        Self {
            presses: 0,
            on: true,
            checks: [true, false],
            sort: "date".into(),
            app: "browser".into(),
            open: None,
            view: 1,
            align: 0,
            radio: 0,
            volume: 0.6,
            speed: 3.,
            count: 4.,
            copies: NumberFieldState::new(Some(2.)),
            name: TextEdit::new(""),
            search: TextEdit::new("budget"),
            secret: TextEdit::new("not a password"),
        }
    }
}
fn my(m: &mut Model) -> &mut Demo {
    &mut m.gallery.swift_controls
}
pub fn stories(d: &Demo, t: &Theme, _cx: &mut Cx<Model>, layer: &mut Vec<El>) -> Vec<Story> {
    let line = || row().gap(12.).center_y();
    let press = |m: &mut Model, _: &mut Tx| my(m).presses += 1;
    let words = |s: String| text(s).font(BODY).color(t.secondary);

    let bar = line()
        .gap(14.)
        .child(bar_button("open", "Open in Editor", &["↩"], t, press))
        .child(bar_button("reveal", "Show in Folder", &["⌥", "↩"], t, press))
        .child(bar_button("actions", "Actions", &["⌘", "K"], t, press));
    let caps = line().gap(4.).children(["⌘", "⇧", "K", "↩", "esc", "space"].map(|k| key_cap(k, t)));
    let badges = line()
        .gap(6.)
        .child(badge("Open in Editor", None, t.green, t))
        .child(badge("File missing", Some(&WARNING), t.orange, t))
        .child(badge("Failed", Some(&lucide::OCTAGON_X), t.red, t));
    // A drawn picture stands in for an app icon.
    let art: Vec<u8> = (0..56 * 56)
        .flat_map(|i| [60 + (i / 56 * 3) as u8, 110, 250 - (i % 56 * 2) as u8, 255])
        .collect();
    let art = rune::Pixels::from_rgba(56, 56, art);
    let tiles = line()
        .children([&lucide::LAYERS, &lucide::GLOBE, &lucide::MONITOR, &lucide::FILE_TEXT].map(|i| tile(i, t)))
        .child(image_tile(&art))
        .child(missing(image_tile(&art)));
    let title = "Plan the budget review for the garden project";
    let marks = col()
        .gap(6.)
        .items_start()
        .child(marked(title, &[9..15, 31..37], kit::swift::TITLE, t.primary, t))
        .child(marked("Notes  ·  budget.md", &[11..17], kit::swift::DETAIL, t.quiet, t));
    let waits = col().w(460.).children((0..3).map(|i| placeholder(i, t)));

    let flip = |m: &mut Model, _: &mut Tx| my(m).on = !my(m).on;
    let switches = line()
        .child(switch("switch", "Regular", d.on).on_toggle(flip).build(t))
        .child(switch("switch-off", "Off", !d.on).on_toggle(flip).build(t))
        .child(switch("switch-small", "Small", d.on).size(Size::Small).on_toggle(flip).build(t))
        .child(switch("switch-mini", "Mini", d.on).size(Size::Mini).on_toggle(flip).build(t))
        .child(switch("switch-no", "Disabled", true).disabled(true).build(t));
    let all = match d.checks {
        [true, true] => Check::On,
        [false, false] => Check::Off,
        _ => Check::Mixed,
    };
    let part = |i: usize, name: &str| {
        checkbox(format!("check{i}"), name, d.checks[i])
            .on_toggle(move |m: &mut Model, _: &mut Tx| my(m).checks[i] ^= true)
            .build(t)
    };
    let every = checkbox("check-all", "All sources", all).on_toggle(|m: &mut Model, _: &mut Tx| {
        let on = my(m).checks != [true, true];
        my(m).checks = [on, on];
    });
    let checks = line()
        .gap(18.)
        .child(every.build(t))
        .child(part(0, "Files"))
        .child(part(1, "Browser history"))
        .child(checkbox("check-no", "Disabled", true).disabled(true).build(t));

    let opens = |key: &'static str| {
        move |m: &mut Model, open: bool, _: &mut Tx| my(m).open = open.then_some(key)
    };
    let sort = picker("sort", "Sort by", d.sort.clone())
        .option("name", "Name")
        .option("date", "Date modified")
        .option("size", "Size")
        .divider()
        .option("custom", "Custom order")
        .option_disabled(true)
        .open(d.open == Some("sort"))
        .on_open(opens("sort"))
        .on_choose(|m: &mut Model, id: &str, _: &mut Tx| my(m).sort = id.into());
    let small = |i| {
        let ink = t.primary;
        move || glyph(i, 14., ink)
    };
    let app = |key: &'static str| {
        picker(key, "Open links in", d.app.clone())
            .option_icon("browser", "Browser", small(&lucide::GLOBE))
            .option_icon("terminal", "Terminal", small(&lucide::TERMINAL))
            .option_icon("mail", "Mail", small(&lucide::MAIL))
            .divider()
            .option("other", "Other app…")
            .open(d.open == Some(key))
            .on_open(opens(key))
            .on_choose(|m: &mut Model, id: &str, _: &mut Tx| my(m).app = id.into())
    };
    let pickers = line()
        .child(sort.build(t, layer))
        .child(app("app").build(t, layer))
        .child(app("app-quiet").quiet(true).build(t, layer))
        .child(picker("no", "None", "a").option("a", "Disabled").disabled(true).build(t, layer));

    let views = segmented("view", "View", d.view)
        .item("Day")
        .item("Week")
        .item("Month")
        .item("Year")
        .on_choose(|m: &mut Model, i, _: &mut Tx| my(m).view = i);
    let align = segmented("align", "Align", d.align)
        .item_icon("Left", &lucide::TEXT_ALIGN_START)
        .item_icon("Center", &lucide::TEXT_ALIGN_CENTER)
        .item_icon("Right", &lucide::TEXT_ALIGN_END)
        .on_choose(|m: &mut Model, i, _: &mut Tx| my(m).align = i);
    let segments = line()
        .child(views.build(t))
        .child(align.build(t))
        .child(segmented("seg-no", "Disabled", 0).item("On").item("Off").disabled(true).build(t));
    let radio = |key: &str, across: bool| {
        radio_group(key, "Appearance", d.radio)
            .item("Automatic")
            .item("Light")
            .item("Dark")
            .horizontal(across)
            .on_choose(|m: &mut Model, i, _: &mut Tx| my(m).radio = i)
            .build(t)
    };
    let radios = line().gap(40.).child(radio("radio", false)).child(radio("radio-across", true));

    let kinds = [
        ("Bordered", Style::Bordered),
        ("Prominent", Style::Prominent),
        ("Borderless", Style::Borderless),
        ("Link", Style::Link),
    ];
    let styles = line()
        .children(kinds.map(|(n, s)| button(n, n).style(s).on_press(press).build(t)))
        .child(button("delete", "Delete").destructive(true).on_press(press).build(t))
        .child(button("erase", "Erase").destructive(true).style(Style::Prominent).on_press(press).build(t))
        .child(button("off", "Disabled").disabled(true).build(t))
        .child(button("off2", "Disabled").style(Style::Prominent).disabled(true).build(t));
    let sizes = [("Mini", Size::Mini), ("Small", Size::Small), ("Regular", Size::Regular), ("Large", Size::Large)];
    let sizes = line()
        .children(sizes.map(|(n, s)| button(n, n).size(s).on_press(press).build(t)))
        .child(button("icon", "Share").icon(glyph(&lucide::SHARE, 13., t.primary)).on_press(press).build(t))
        .child(words(format!("{} presses", d.presses)));

    let volume = slider("volume", "Volume", d.volume)
        .on_change(|m: &mut Model, v, _, _: &mut Tx| my(m).volume = v)
        .build(t);
    let speed = slider("speed", "Speed", d.speed)
        .range(0. ..=5.)
        .step(1.)
        .ticks(true)
        .on_change(|m: &mut Model, v, _, _: &mut Tx| my(m).speed = v)
        .build(t);
    let still = slider("still", "Disabled", 0.3).width(100.).disabled(true).build(t);
    let sliders = line().gap(24.).items_start().child(volume).child(speed).child(still);
    let steps = stepper("steps", "Guests", d.count)
        .range(0. ..=10.)
        .on_change(|m: &mut Model, v, _: &mut Tx| my(m).count = v);
    let copies = number_field("copies", "Copies", &d.copies)
        .range(1. ..=99.)
        .on_edit(|m: &mut Model| &mut my(m).copies);
    let steppers = line()
        .child(words(format!("Guests: {}", d.count)))
        .child(steps.build(t))
        .child(copies.build(t))
        .child(stepper("steps-no", "Disabled", 1.).disabled(true).build(t));

    let name = text_field("name", "Name", &d.name).placeholder("Name").width(150.);
    let search = search_field("search", "Search", &d.search).width(170.);
    let secret = secure_field("secret", "Password", &d.secret).width(130.);
    let fields = line()
        .child(name.on_edit(|m: &mut Model| &mut my(m).name).build(t))
        .child(search.on_edit(|m: &mut Model| &mut my(m).search).build(t))
        .child(secret.on_edit(|m: &mut Model| &mut my(m).secret).build(t))
        .child(text_field("field-no", "Disabled", &d.name).placeholder("Disabled").width(90.).disabled(true).build(t));

    let bars = line()
        .gap(24.)
        .child(el().w(200.).child(progress::bar("Reading files", Some(d.volume), t)))
        .child(el().w(200.).child(progress::bar("Reading files", None, t)));
    let rings = line()
        .gap(20.)
        .children([Size::Mini, Size::Small, Size::Regular].map(|s| progress::spinner(s, t)))
        .children([Size::Small, Size::Regular].map(|s| progress::ring("Copying", d.volume, s, t)));
    let percent = format!("{:.0}%", d.volume * 100.);
    let gauges = line()
        .gap(24.)
        .child(el().w(200.).child(
            progress::gauge("Disk", d.volume).ends("0", "1 TB").text(percent.clone()).build(t),
        ))
        .child(progress::gauge("CPU", d.volume).circular(true).text(percent).tint(t.green).build(t));

    vec![
        story("Bottom bar button", bar),
        story("Key cap, badge", line().gap(24.).child(caps).child(badges)),
        story("Tile, marked text", line().gap(24.).child(tiles).child(marks)),
        story("Placeholder", waits),
        story("Switch", switches),
        story("Checkbox", checks),
        story("Pop-up picker", pickers),
        story("Segmented picker", segments),
        story("Radio group", radios),
        story("Button", styles),
        story("Button, sizes", sizes),
        story("Slider", sliders),
        story("Stepper", steppers),
        story("Text field", fields),
        story("Progress", bars),
        story("Spinner, ring", rings),
        story("Gauge", gauges),
    ]
}

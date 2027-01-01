use super::*;
use kit::lucide;
use kit::shadcn::{Theme, button::*};
use kit::shadcn::{checkbox::*, field::*, form::*, input::*, input_group::*, input_otp::*};
use kit::shadcn::{native_select::*, radio_group::*, slider::*, switch, switch::*, textarea::*};
use rune::{TextEdit, Tx, TxHandler, el};

#[derive(Default)]
pub struct Values {
    name: TextEdit,
    email: TextEdit,
}
pub struct Demo {
    on: [bool; 8],
    picks: [bool; 3],
    plan: String,
    density: String,
    fruit: String,
    texts: [TextEdit; 16],
    codes: [TextEdit; 4],
    one: Vec<f32>,
    two: Vec<f32>,
    three: Vec<f32>,
    tall: Vec<f32>,
    values: Values,
    form: Form<Values>,
    sent: bool,
}
impl Default for Demo {
    fn default() -> Self {
        let form = Form::new()
            .rule("name", |v: &Values| {
                (v.name.text.trim().len() < 2).then_some("Name must be at least 2 characters.")
            })
            .rule("email", |v: &Values| {
                (!v.email.text.contains('@')).then_some("Enter a valid email address.")
            });
        let mut texts: [TextEdit; 16] = Default::default();
        texts[1] = TextEdit::new("not an address");
        for i in [2, 10] {
            texts[i] = TextEdit::new("correct horse");
        }
        Self {
            on: [true, false, true, false, true, false, true, false],
            picks: [true, false, false],
            plan: "pro".into(),
            density: "comfortable".into(),
            fruit: "apple".into(),
            texts,
            codes: ["12", "4711", "000", "4711"].map(TextEdit::new),
            one: vec![50.],
            two: vec![25., 75.],
            three: vec![10., 30., 70.],
            tall: vec![40.],
            values: Values::default(),
            form,
            sent: false,
        }
    }
}
fn flip(i: usize) -> TxHandler {
    TxHandler::new(move |m: &mut Model, _: &mut Tx| m.gallery.forms.on[i] ^= true)
}
fn line() -> El {
    row().gap(16.).center_y()
}
fn stack(width: f32) -> El {
    col().w(width).gap(16.)
}

pub fn stories(d: &Demo, t: &Theme, cx: &mut Cx<Model>, _layer: &mut Vec<El>) -> Vec<Story> {
    let toggle = |key: &str, i: usize| switch(key, d.on[i]).on_toggle(flip(i));
    let check = |key: &str, i: usize| checkbox(key, d.on[i]).on_toggle(flip(i));
    let write = |key: &str, i: usize| {
        input(key, &d.texts[i]).on_edit(move |m: &mut Model| &mut m.gallery.forms.texts[i])
    };
    let wide = cx.layout_size("responsive").map_or(0., |s| s[0]);

    let setting = |key: &str, i: usize, label: &str, help: &str| {
        let f = field(key, label).horizontal().on_press(flip(i));
        f.description(help).control(toggle(&format!("{key}-switch"), i).build(t)).build(t)
    };
    let rows = field_group().nested();
    let rows = rows.child(
        field("quiet", "Mute sounds")
            .horizontal()
            .on_press(flip(2))
            .control(toggle("quiet-switch", 2).build(t))
            .build(t),
    );
    let rows = rows
        .child(setting("login", 0, "Open at login", "Start in the background when you sign in."))
        .child(setting("share", 1, "Share usage data", "Anonymous counts that help fix problems."))
        .child(
            field("locked", "Managed by your administrator")
                .horizontal()
                .disabled(true)
                .control(switch("locked-switch", true).disabled(true).build(t))
                .build(t),
        );

    let switches = line()
        .child(toggle("s0", 0).label("On").build(t))
        .child(toggle("s1", 1).label("Off").build(t))
        .child(toggle("s2", 2).size(switch::Size::Sm).label("Small, on").build(t))
        .child(toggle("s3", 3).size(switch::Size::Sm).label("Small, off").build(t))
        .child(switch("s4", true).disabled(true).label("Disabled, on").build(t))
        .child(switch("s5", false).disabled(true).label("Disabled, off").build(t));

    let checks = line()
        .child(check("c0", 4).label("Checked").build(t))
        .child(check("c1", 5).label("Not checked").build(t))
        .child(checkbox("c2", false).indeterminate(true).label("Mixed").build(t))
        .child(checkbox("c3", false).invalid(true).label("Invalid").build(t))
        .child(checkbox("c4", true).disabled(true).label("Disabled, checked").build(t))
        .child(checkbox("c5", false).disabled(true).label("Disabled").build(t));

    let all = d.picks.iter().all(|p| *p);
    let any = d.picks.iter().any(|p| *p);
    let every = TxHandler::new(move |m: &mut Model, _: &mut Tx| m.gallery.forms.picks = [!all; 3]);
    let mut list = field_group().checkboxes().child(
        field("every", "All folders")
            .horizontal()
            .control_first()
            .on_press(every.clone())
            .control(checkbox("every-box", all).indeterminate(any && !all).on_toggle(every).build(t))
            .build(t),
    );
    for (i, name) in ["Documents", "Downloads", "Pictures"].into_iter().enumerate() {
        let f = TxHandler::new(move |m: &mut Model, _: &mut Tx| m.gallery.forms.picks[i] ^= true);
        let c = checkbox(format!("pick{i}-box"), d.picks[i]).on_toggle(f.clone()).build(t);
        let f = field(format!("pick{i}"), name).horizontal().control_first().plain().on_press(f);
        list = list.child(f.control(c).build(t).pl(24.));
    }
    let list = field_set()
        .legend_label("Show these folders")
        .description(description("Pick what the sidebar lists.").build(t))
        .tight()
        .child(list.build())
        .build(t);
    let terms = field("terms", "Accept terms and conditions")
        .horizontal()
        .control_first()
        .description("By checking this box you agree to the terms.")
        .on_press(flip(5))
        .control(check("terms-box", 5).build(t))
        .build(t);

    let plan = |key: &str| {
        radio_group(key, Some(&d.plan)).label("Plan").on_change(
            |m: &mut Model, id, _: &mut Tx| m.gallery.forms.plan = id.to_owned(),
        )
    };
    let cards = plan("plan-cards")
        .cards(true)
        .option("free", "Free")
        .description("For trying things out.")
        .option("pro", "Pro")
        .description("For people who search every day.")
        .build(t);
    let density = |key: &str| {
        let g = radio_group(key, Some(&d.density)).label("Density");
        let g = g.option("default", "Default").option("comfortable", "Comfortable");
        g.option("compact", "Compact").option_disabled(true).on_change(
            |m: &mut Model, id, _: &mut Tx| m.gallery.forms.density = id.to_owned(),
        )
    };

    let mail = write("in1", 1).placeholder("Email").label("Email").invalid(true);
    let inputs = stack(320.)
        .child(write("in0", 0).placeholder("Email").build(t))
        .child(mail.build(t))
        .child(write("in2", 2).secure(true).label("Password").build(t))
        .child(write("in3", 3).placeholder("Disabled").disabled(true).build(t))
        .child(file_input("in-file", None).build(t))
        .child(
            textarea("area", &d.texts[4])
                .on_edit(|m: &mut Model| &mut m.gallery.forms.texts[4])
                .placeholder("Type your message here.")
                .max_lines(6)
                .build(t),
        );

    let grouped =
        |key: &str, i: usize, hint: &str| input_group(write(key, i).placeholder(hint));
    let ghost = |key: &str, label: &str| button(key, label).variant(Variant::Ghost);
    let small = |key: &str, i, name: &str| icon_button(key, i, name).variant(Variant::Ghost);
    let groups = stack(320.)
        .child(
            grouped("g0", 5, "Search...")
                .addon(addon(Place::Start).icon(&lucide::SEARCH))
                .addon(addon(Place::End).text("12 results"))
                .build(t),
        )
        .child(
            grouped("g1", 12, "example.com")
                .addon(addon(Place::Start).text("https://"))
                .addon(addon(Place::End).button(
                    small("g1-info", &lucide::INFO, "About this field"),
                    ButtonSize::IconXs,
                ))
                .build(t),
        )
        .child(
            grouped("g2", 13, "Search...")
                .addon(addon(Place::Start).icon(&lucide::SEARCH))
                .addon(addon(Place::End).kbd("⌘").kbd("K"))
                .build(t),
        )
        .child(
            grouped("g3", 14, "Type to search...")
                .addon(addon(Place::End).button(
                    ghost("g3-go", "Search").variant(Variant::Secondary),
                    ButtonSize::Xs,
                ))
                .build(t),
        )
        .child(
            input_group(write("g4", 6).placeholder("Card number").invalid(true))
                .addon(addon(Place::Start).icon(&lucide::CREDIT_CARD))
                .build(t),
        )
        .child(
            input_group(write("g5", 7).placeholder("Disabled").disabled(true))
                .addon(addon(Place::Start).icon(&lucide::MAIL))
                .build(t),
        );
    let note = textarea("g6", &d.texts[8])
        .on_edit(|m: &mut Model| &mut m.gallery.forms.texts[8])
        .placeholder("Write a note...")
        .min_height(96.);
    let blocks = stack(360.)
        .child(
            input_group(note)
                .addon(
                    addon(Place::Above).icon(&lucide::FILE_TEXT).text("notes.txt").space().line().button(
                        small("g6-copy", &lucide::COPY, "Copy"),
                        ButtonSize::IconXs,
                    ),
                )
                .addon(
                    addon(Place::Below).text("Line 1, column 1").space().line().button(
                        button("g6-run", "Run").trailing(&lucide::CORNER_DOWN_LEFT),
                        ButtonSize::Sm,
                    ),
                )
                .build(t),
        )
        .child(grouped("g7", 15, "Your name").addon(addon(Place::Above).text("Full name")).build(t));

    let code = |key: &str, i: usize, n: usize| {
        input_otp(key, &d.codes[i], n).on_edit(move |m: &mut Model| &mut m.gallery.forms.codes[i])
    };
    let codes = stack(360.)
        .child(code("otp0", 0, 6).groups(&[3, 3]).build(t))
        .child(code("otp1", 1, 4).pattern(Pattern::LettersAndDigits).build(t))
        .child(
            line()
                .child(code("otp2", 2, 4).invalid(true).build(t))
                .child(code("otp3", 3, 4).disabled(true).build(t)),
        );

    macro_rules! slide {
        ($key:literal, $at:ident) => {
            slider($key, &d.$at).label("Level").on_change(
                |m: &mut Model, v: &[f32], _: &mut Tx| m.gallery.forms.$at = v.to_vec(),
            )
        };
    }
    let sliders = row().gap(32.).child(
        col().w(280.).gap(24.).children([
            slide!("slide1", one).build(t),
            slide!("slide2", two).build(t),
            slide!("slide3", three).step(10.).build(t),
            slide!("slide4", one).disabled(true).build(t),
        ]),
    );
    let sliders = sliders
        .child(slide!("slide5", tall).vertical(160.).build(t))
        .child(slide!("slide6", two).vertical(160.).build(t));

    let select = |key: &str| {
        let s = native_select(key, d.fruit.clone()).label("Food").group("Fruit");
        let s = s.option("apple", "Apple").option("pear", "Pear").group("Vegetables");
        let s = s.option("carrot", "Carrot").option("leek", "Leek").option_disabled(true);
        s.on_change(|m: &mut Model, id, _: &mut Tx| m.gallery.forms.fruit = id.to_owned())
    };
    let selects = line()
        .child(select("ns0").build(t))
        .child(select("ns1").size(kit::shadcn::native_select::Size::Sm).build(t))
        .child(select("ns2").invalid(true).build(t))
        .child(select("ns3").disabled(true).build(t));

    let errors = ["Use 8 characters or more.", "Use at least one number."];
    let fields = field_group()
        .child(
            field("f0", "Username")
                .description("Choose a unique name.")
                .focuses("f0-in")
                .control(write("f0-in", 9).label("Username").placeholder("Max").build(t))
                .build(t),
        )
        .child(
            field("f1", "Password")
                .errors(errors)
                .focuses("f1-in")
                .control(write("f1-in", 10).label("Password").secure(true).invalid(true).build(t))
                .build(t),
        )
        .child(field_separator("Or continue with", t.background, t))
        .child(
            field("f2", "Notes")
                .focuses("f2-in")
                .description_el(
                    description("Shown on your profile. Read the guide.")
                        .link("Read the guide", "guide")
                        .on_link(|_: &mut Model, _, _| {})
                        .build(t),
                )
                .description_last(true)
                .control(
                    textarea("f2-in", &d.texts[4])
                        .on_edit(|m: &mut Model| &mut m.gallery.forms.texts[4])
                        .label("Notes")
                        .build(t),
                )
                .build(t),
        );
    let fields = field_set().legend("Profile").description(
        description("This is how others see you.").build(t),
    ).child(fields.build()).build(t);
    let responsive = col().key("responsive").w(520.).child(
        field("f3", "Display name")
            .orientation(Orientation::Responsive(wide))
            .description("Side by side when there is room.")
            .focuses("f3-in")
            .control(el().min_w(220.).child(
                write("f3-in", 11).label("Display name").placeholder("Max").build(t),
            ))
            .build(t),
    );
    let card = field("f4", "Keep a local copy")
        .horizontal()
        .description("Search still works without a network.")
        .card(d.on[6])
        .on_press(flip(6))
        .control(toggle("f4-switch", 6).build(t))
        .build(t);

    let typed = |m: &mut Model, _: &mut Tx| {
        let f = &mut m.gallery.forms;
        f.form.changed(&f.values);
        f.sent = false;
    };
    let submit = |m: &mut Model, tx: &mut Tx| {
        let f = &mut m.gallery.forms;
        f.sent = f.form.submit(&f.values, tx);
    };
    let wrong = |name| d.form.error(name).is_some();
    let name = input("name", &d.values.name).on_edit(|m: &mut Model| &mut m.gallery.forms.values.name);
    let name = name.label("Name").placeholder("Max").invalid(wrong("name"));
    let email = input("email", &d.values.email).on_edit(|m: &mut Model| &mut m.gallery.forms.values.email);
    let email = email.label("Email").placeholder("name@example.com").invalid(wrong("email"));
    let form = col().w(360.).gap(32.).child(d.form.item(
        "name",
        "Name",
        "This is your public display name.",
        name.on_change(typed).on_submit(submit).build(t),
        t,
    ));
    let form = form.child(
        d.form
            .field("email", "Email")
            .control(email.on_change(typed).on_submit(submit).build(t))
            .build(t),
    );
    let sent = text(if d.sent { "Saved" } else { "" }).color(t.muted_foreground);
    let form = form.child(line().child(button("submit", "Submit").on_press(submit).build(t)).child(sent));

    vec![
        story("Switch", switches),
        story("Field, horizontal", col().w(420.).child(rows.build())),
        story("Checkbox", checks),
        story("Checkbox group", col().w(360.).gap(24.).child(list).child(terms)),
        story("Radio group", line().items_start().gap(48.).children([
            density("density").build(t),
            plan("plan").option("free", "Free").option("pro", "Pro").invalid(true).build(t),
        ])),
        story("Radio group, cards", col().w(360.).child(cards)),
        story("Radio group, horizontal", density("density-row").horizontal(true).build(t)),
        story("Slider", sliders),
        story("Input and textarea", inputs),
        story("Input group", groups),
        story("Input group, rows", blocks),
        story("Input OTP", codes),
        story("Native select", selects),
        story("Field", col().w(420.).child(fields)),
        story("Field, responsive", responsive),
        story("Field, choice card", col().w(360.).child(card)),
        story("Form", form),
    ]
}

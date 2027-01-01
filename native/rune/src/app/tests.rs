//! Real presses in a real layout. They need FINDHOUND_DEMO=1, for the sample data, and the
//! one about loading needs FINDHOUND_SLOW=400 too.
use super::*;
use rune::{Env, Mods, Runtime};

const ROOMY: (f32, f32) = (760., 600.);

fn app(look: Look, size: (f32, f32)) -> Runtime<Model> {
    let mut model = Model { look, ..Model::new() };
    setup(&mut model, std::sync::Arc::new(|| {}));
    let mut rt = Runtime::new(model, view, size, Env::new(true, 1.));
    rt.poll = Some(poll);
    rt.on_key = Some(on_key);
    rt.frame(0.05);
    rt
}
/// The app in both looks, or nothing to test without sample data that is there at once.
fn apps(size: (f32, f32)) -> Vec<Runtime<Model>> {
    if std::env::var("FINDHOUND_DEMO").as_deref() != Ok("1")
        || std::env::var_os("FINDHOUND_SLOW").is_some()
    {
        return vec![];
    }
    vec![app(Look::Swift, size), app(Look::Shadcn, size)]
}
fn place(rt: &Runtime<Model>, key: &str) -> Option<[f32; 4]> {
    rt.elements().iter().find(|e| e.key.as_deref() == Some(key)).map(|e| e.rect)
}
fn middle(rt: &Runtime<Model>, key: &str) -> (f32, f32) {
    let [x, y, w, h] = place(rt, key).unwrap_or_else(|| panic!("there is no {key}"));
    (x + w / 2., y + h / 2.)
}
fn tap(rt: &mut Runtime<Model>, key: &str) {
    let (x, y) = middle(rt, key);
    rt.pointer_move(x, y);
    rt.frame(0.02);
    rt.pointer_down(x, y);
    rt.frame(0.02);
    rt.pointer_up(x, y);
    wait(rt, 0.1);
}
fn wait(rt: &mut Runtime<Model>, secs: f32) {
    for _ in 0..(secs / 0.02).ceil() as usize {
        rt.frame(0.02);
    }
}
fn press(rt: &mut Runtime<Model>, key: Key, mods: Mods) {
    rt.key(KeyEvent { key, mods });
    wait(rt, 0.1);
}
fn command(rt: &mut Runtime<Model>, key: char) {
    press(rt, Key::Command(key), Mods { cmd: true, ..Default::default() })
}

#[test]
fn typing_searches_and_escape_clears() {
    for mut rt in apps(ROOMY) {
        let all = rt.state.search.hits.len();
        press(&mut rt, Key::Text("venue".into()), Default::default());
        assert_eq!(rt.state.search.query, "venue");
        assert!(rt.state.search.hits.len() < all);
        assert!(place(&rt, "clear").is_some());
        press(&mut rt, Key::Escape, Default::default());
        assert_eq!((rt.state.edit.text.as_str(), rt.state.search.hits.len()), ("", all));
    }
}
#[test]
fn arrows_keep_the_picked_row_on_screen() {
    for mut rt in apps((560., 320.)) {
        for i in 1..rt.state.search.hits.len() {
            press(&mut rt, Key::Down, Default::default());
            assert_eq!(rt.state.search.pos, i);
            let [_, y, _, h] = place(&rt, &format!("hit{i}")).expect("the row isn't drawn");
            assert!(y >= TOP && y + h <= 320. - FOOTER, "row {i} is at {y}");
        }
    }
}
#[test]
fn menus_open_from_keys_and_close_with_escape() {
    for mut rt in apps(ROOMY) {
        command(&mut rt, 'k');
        assert_eq!(rt.state.menu, Some(Menu::Actions));
        wait(&mut rt, 0.4);
        press(&mut rt, Key::Escape, Default::default());
        wait(&mut rt, 0.4);
        assert_eq!(rt.state.menu, None);
        command(&mut rt, 'y');
        assert_eq!(rt.state.menu, Some(Menu::Recents));
        command(&mut rt, 'y');
        assert_eq!(rt.state.menu, None);
        // The search box has the focus again.
        press(&mut rt, Key::Text("v".into()), Default::default());
        assert_eq!(rt.state.edit.text.as_str(), "v");
    }
}
#[test]
fn settings_switch_the_look_at_once() {
    for mut rt in apps(ROOMY) {
        let old = rt.state.look;
        command(&mut rt, ',');
        let rows = rt.state.search.settings.as_ref().expect("settings are open");
        let i = rows.iter().position(|r| r.id == "kit").unwrap();
        rt.state.search.setting = i;
        rt.state.search.keys = true;
        press(&mut rt, if old == Look::Swift { Key::Right } else { Key::Left }, Default::default());
        assert_ne!(rt.state.look, old);
        let page = if old == Look::Swift { "settings-shadcn" } else { "settings-swift" };
        assert!(place(&rt, page).is_some());
        press(&mut rt, Key::Escape, Default::default());
        assert!(place(&rt, "hit0").is_some() && rt.state.look != old);
    }
}
#[test]
fn buttons_open_and_close_settings() {
    for mut rt in apps(ROOMY) {
        tap(&mut rt, "settings");
        assert!(rt.state.search.settings.is_some());
        tap(&mut rt, "done");
        assert!(rt.state.search.settings.is_none() && rt.state.edit.focused);
    }
}
/// The list after a search, old enough for a click to count for it.
fn found(rt: &mut Runtime<Model>, query: &str) {
    press(rt, Key::Text(query.into()), Default::default());
    std::thread::sleep(Duration::from_millis(220));
    wait(rt, 0.1);
}
fn previewed(rt: &Runtime<Model>) -> Option<usize> {
    rt.state.preview.as_ref().map(|p| p.row)
}
#[test]
fn a_click_previews_and_keys_follow() {
    for mut rt in apps(ROOMY) {
        found(&mut rt, "conference");
        tap(&mut rt, "hit4");
        assert_eq!((previewed(&rt), rt.state.search.pos), (Some(4), 4));
        let (list, pane) = (place(&rt, LIST).unwrap(), place(&rt, "close-preview").unwrap());
        assert!(list[2] < 300. && pane[0] > list[2]);
        // The match is on screen, and the next one is another.
        let at = |rt: &Runtime<Model>| rt.state.preview.as_ref().unwrap().at;
        let first = at(&rt);
        command(&mut rt, 'g');
        wait(&mut rt, 0.8);
        assert_ne!(at(&rt), first);
        let [_, y, _, h] = place(&rt, &format!("message{}", at(&rt))).unwrap();
        assert!(y + h > pane[1] && y < 600. - FOOTER);
        press(&mut rt, Key::Command('g'), Mods { cmd: true, shift: true, ..Default::default() });
        assert_eq!(at(&rt), first);
        // Arrow keys take it along, once they rest.
        press(&mut rt, Key::Up, Default::default());
        press(&mut rt, Key::Up, Default::default());
        wait(&mut rt, 0.2);
        assert_eq!(previewed(&rt), Some(2));
        // Escape closes the preview before it clears the search.
        press(&mut rt, Key::Escape, Default::default());
        assert!(previewed(&rt).is_none() && rt.state.edit.text.as_str() == "conference");
        press(&mut rt, Key::Right, Default::default());
        assert_eq!(previewed(&rt), Some(2));
        command(&mut rt, 'p');
        assert_eq!(previewed(&rt), None);
    }
}
#[test]
fn a_second_click_lands_on_what_was_clicked_first() {
    // It really opens the sample there, in a browser.
    if cfg!(target_os = "macos") {
        return;
    }
    for mut rt in apps(ROOMY) {
        found(&mut rt, "conference");
        let [x, y, w, h] = place(&rt, "hit2").unwrap();
        let (x, y) = (x + w * 0.8, y + h / 2.);
        rt.pointer_move(x, y);
        rt.frame(0.02);
        for first in [true, false] {
            rt.pointer_down(x, y);
            rt.frame(0.02);
            rt.pointer_up(x, y);
            rt.frame(0.02);
            // The first one puts the preview under the pointer.
            assert_eq!((previewed(&rt), rt.state.double.is_some()), (Some(2), first));
        }
        tap(&mut rt, "hit0");
        tap(&mut rt, "close-preview");
        tap(&mut rt, "hit1");
        wait(&mut rt, 1.);
        assert!(rt.state.double.is_none(), "the cover stays");
    }
}
#[test]
fn chats_start_from_the_buttons_and_the_menu() {
    for mut rt in apps(ROOMY) {
        found(&mut rt, "conference");
        assert!(rt.state.apps.len() > search::preview::BUTTONS && rt.state.apps[0].pinned);
        let (x, y) = middle(&rt, "ask1");
        rt.pointer_move(x, y);
        rt.frame(0.02);
        assert_eq!(rt.state.reaching.as_ref().map(|b| b.rows.len()), Some(5));
        tap(&mut rt, "ask1");
        assert!(rt.state.starting.is_none());
        tap(&mut rt, "ask-more");
        wait(&mut rt, 0.3);
        assert_eq!(rt.state.menu, Some(Menu::Chats(ask::Spot::Footer)));
        tap(&mut rt, "menu-menu-item-first");
        wait(&mut rt, 0.5);
        let pin = rt.elements().iter().filter_map(|e| e.key.clone()).find(|k| k.ends_with("pin-chatgpt"));
        tap(&mut rt, &pin.expect("the submenu is open"));
        wait(&mut rt, 0.3);
        assert_eq!(rt.state.menu, None);
        command(&mut rt, 'n');
        tap(&mut rt, "hit4");
        assert!(place(&rt, "about0").is_some());
        assert_eq!(rt.state.preview.as_ref().unwrap().background().unwrap().rows, [4]);
    }
}
#[test]
fn placeholders_turn_into_results_in_place() {
    if std::env::var_os("FINDHOUND_SLOW").is_none() {
        return;
    }
    // Loading fonts can take longer than the sample data does, so draw once first.
    drop(app(Look::Swift, ROOMY));
    let mut rt = app(Look::Swift, ROOMY);
    let pause = |rt: &mut Runtime<Model>, ms: u64| {
        std::thread::sleep(std::time::Duration::from_millis(ms));
        rt.frame(0.05);
    };
    rt.state.edit = TextEdit::new("conference");
    rt.frame(0.05);
    let row = place(&rt, "wait2");
    let (x, y) = middle(&rt, "this-device");
    // Long enough on screen to be what the press is aimed at.
    pause(&mut rt, 250);
    // The results arrive while the button is held, and wait for it to come up.
    rt.pointer_down(x, y);
    rt.frame(0.05);
    pause(&mut rt, 1000);
    assert!(rt.state.search.loading.is_some());
    rt.pointer_up(x, y);
    rt.frame(0.05);
    pause(&mut rt, 60);
    assert_eq!(rt.state.edit.text.as_str(), "conference device:this");
    assert!(rt.state.search.loading.is_none());
    // The result has an excerpt, so it is higher than its placeholder.
    let top = |r: Option<[f32; 4]>| r.map(|[x, y, w, _]| (x, y, w));
    assert!(row.is_some());
    assert_eq!(top(place(&rt, "hit2")), top(row));

    // Reading a passage doesn't hold up the window either.
    pause(&mut rt, 250);
    tap(&mut rt, "hit2");
    let waits = |rt: &Runtime<Model>| rt.state.preview.as_ref().unwrap().passage.is_none();
    assert!(waits(&rt));
    for _ in 0..50 {
        if waits(&rt) {
            pause(&mut rt, 50);
        }
    }
    assert!(!waits(&rt) && !rt.state.prose.is_empty());
}

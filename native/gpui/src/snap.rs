//! Draws a window into a PNG without showing it. FINDHOUND_SNAP names the file.
//!
//! FINDHOUND_DO holds steps to run first, split by `;`: `move 100 40`, `down`, `up`,
//! `click 100 40`, `double 100 40`, `right 100 40`, `scroll 100 40 -200`, `key cmd-k`, `type some words`,
//! `wait 80` (milliseconds of animation) and `shot other.png`. FINDHOUND_SIZE is `760x600`.
use gpui::{
    AnyWindowHandle, App, Entity, HeadlessAppContext, KeyUpEvent, Keystroke, Modifiers,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, PlatformInput, Point,
    Render, ScrollDelta, ScrollEvent, Window, point, px, size,
};
use std::time::Duration;

pub fn run<V: Render>(
    path: String,
    init: impl FnOnce(&mut App),
    build: impl FnOnce(&mut Window, &mut App) -> Entity<V>,
) {
    let mut cx = HeadlessAppContext::with_platform(
        gpui_platform::current_platform(true).text_system(),
        std::sync::Arc::new(crate::kit::Assets),
        gpui_platform::current_headless_renderer,
    );
    cx.update(init);
    let wanted = std::env::var("FINDHOUND_SIZE").unwrap_or_default();
    let (w, h) = wanted
        .split_once('x')
        .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))
        .unwrap_or((760., 600.));
    let win: AnyWindowHandle = cx.open_window(size(px(w), px(h)), build).unwrap().into();
    // Text fields only show their caret and selection in the active window.
    let _ = cx.update_window(win, |_, window, _| window.activate_window());
    cx.run_until_parked();
    let mut at = point(px(0.), px(0.));
    let steps: &'static str = std::env::var("FINDHOUND_DO").unwrap_or_default().leak();
    for step in steps.split(';') {
        let step = step.trim();
        let (verb, rest) = step.split_once(' ').unwrap_or((step, ""));
        let n: Vec<f32> = rest.split(' ').filter_map(|n| n.parse().ok()).collect();
        if let (true, [x, y, ..]) = (
            matches!(verb, "move" | "click" | "double" | "right" | "scroll"),
            &n[..],
        ) {
            at = point(px(*x), px(*y));
            send(&mut cx, win, moved(at, None));
        }
        match verb {
            "" | "move" => {}
            "down" => send(&mut cx, win, press(at, MouseButton::Left, 1)),
            "up" => send(&mut cx, win, release(at, MouseButton::Left, 1)),
            "drag" => {
                at = point(px(n[0]), px(n[1]));
                send(&mut cx, win, moved(at, Some(MouseButton::Left)));
            }
            "click" | "double" | "right" => {
                let button = if verb == "right" {
                    MouseButton::Right
                } else {
                    MouseButton::Left
                };
                for count in 1..=1 + (verb == "double") as usize {
                    send(&mut cx, win, press(at, button, count));
                    send(&mut cx, win, release(at, button, count));
                }
            }
            "scroll" => {
                let event = ScrollEvent {
                    position: at,
                    delta: ScrollDelta::Pixels(point(px(0.), px(n[2]))),
                    ..Default::default()
                };
                send(&mut cx, win, PlatformInput::Scroll(event));
            }
            "key" => key(&mut cx, win, Keystroke::parse(rest).unwrap()),
            "type" => {
                for c in rest.chars() {
                    let name = if c == ' ' {
                        "space".into()
                    } else {
                        c.to_string()
                    };
                    let mut stroke = Keystroke::parse(name.leak()).unwrap();
                    stroke.key_char = Some(c.to_string());
                    key(&mut cx, win, stroke);
                }
            }
            "wait" => {
                // Small steps, so that every animation frame is drawn.
                for _ in 0..(n[0] as u64).div_ceil(8) {
                    cx.advance_clock(Duration::from_millis(8));
                    frame(&mut cx, win);
                }
            }
            "shot" => shot(&mut cx, win, rest),
            _ => panic!("Unknown step in FINDHOUND_DO: {step}"),
        }
        frame(&mut cx, win);
    }
    shot(&mut cx, win, &path);
}

fn shot(cx: &mut HeadlessAppContext, win: AnyWindowHandle, path: &str) {
    cx.capture_screenshot(win).unwrap().save(path).unwrap();
}
fn frame(cx: &mut HeadlessAppContext, win: AnyWindowHandle) {
    cx.run_until_parked();
    let _ = cx.update_window(win, |_, window, cx| window.simulate_next_frame(cx));
    cx.run_until_parked();
}
fn send(cx: &mut HeadlessAppContext, win: AnyWindowHandle, event: PlatformInput) {
    let _ = cx.update_window(win, |_, window, cx| {
        window.dispatch_event(event, cx);
    });
    frame(cx, win);
}
fn key(cx: &mut HeadlessAppContext, win: AnyWindowHandle, stroke: Keystroke) {
    let _ = cx.update_window(win, |_, window, cx| {
        window.dispatch_keystroke(stroke.clone(), cx);
        // Buttons act when the key comes up.
        window.dispatch_event(PlatformInput::KeyUp(KeyUpEvent { keystroke: stroke }), cx);
    });
    frame(cx, win);
}
fn moved(position: Point<Pixels>, pressed_button: Option<MouseButton>) -> PlatformInput {
    PlatformInput::MouseMove(MouseMoveEvent {
        position,
        pressed_button,
        modifiers: Modifiers::default(),
    })
}
fn press(position: Point<Pixels>, button: MouseButton, click_count: usize) -> PlatformInput {
    PlatformInput::MouseDown(MouseDownEvent {
        position,
        button,
        click_count,
        ..Default::default()
    })
}
fn release(position: Point<Pixels>, button: MouseButton, click_count: usize) -> PlatformInput {
    PlatformInput::MouseUp(MouseUpEvent {
        position,
        button,
        click_count,
        ..Default::default()
    })
}

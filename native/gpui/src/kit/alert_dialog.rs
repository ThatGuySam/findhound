//! A question that needs an answer. In the Swift look it is the macOS alert.
use super::dialog::{Changed, Hold, Modal, Overlay, hold, overlay_api, part_id, with_trigger};
use super::*;
use gpui::{
    AnyElement, App, ElementId, IntoElement, ParentElement, RenderOnce, Role, SharedString, Styled,
    Window, div, prelude::*, px,
};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum AlertDialogSize {
    /// Up to 512 wide with the text on the left.
    #[default]
    Default,
    /// 320 wide and centered, with buttons of the same width.
    Sm,
}

type Act = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct AlertDialog {
    overlay: Overlay,
    size: AlertDialogSize,
    media: Option<Icon>,
    destructive: bool,
    action: Option<(SharedString, Act)>,
    cancel: Option<SharedString>,
    on_cancel: Option<Act>,
}

pub fn alert_dialog(id: impl Into<ElementId>) -> AlertDialog {
    AlertDialog {
        overlay: Overlay::new(id.into()),
        size: Default::default(),
        media: None,
        destructive: false,
        action: None,
        cancel: Some("Cancel".into()),
        on_cancel: None,
    }
}
overlay_api!(AlertDialog);
impl AlertDialog {
    pub fn size(mut self, size: AlertDialogSize) -> Self {
        self.size = size;
        self
    }
    /// A large icon on a tile.
    pub fn media(mut self, icon: Icon) -> Self {
        self.media = Some(icon);
        self
    }
    /// The action deletes something, so its button and the media turn red.
    pub fn destructive(mut self, destructive: bool) -> Self {
        self.destructive = destructive;
        self
    }
    /// The button that agrees. It closes the dialog too.
    pub fn action(
        mut self,
        label: impl Into<SharedString>,
        run: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.action = Some((label.into(), Rc::new(run)));
        self
    }
    pub fn cancel(mut self, label: impl Into<SharedString>) -> Self {
        self.cancel = Some(label.into());
        self
    }
    /// For a message that only needs an OK.
    pub fn no_cancel(mut self) -> Self {
        self.cancel = None;
        self
    }
    /// Runs when it closes without the action, by button or Escape.
    pub fn on_cancel(mut self, run: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_cancel = Some(Rc::new(run));
        self
    }
}

impl RenderOnce for AlertDialog {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let mut o = self.overlay;
        let agreed = window.use_keyed_state(part_id(&o.id, "agreed"), cx, |_, _| false);
        if let Some(cancel) = self.on_cancel {
            let (before, agreed) = (o.changed.take(), agreed.clone());
            let changed: Changed = Rc::new(move |open, window, cx| {
                if !open && !*agreed.read(cx) {
                    cancel(window, cx)
                }
                if let Some(before) = &before {
                    before(open, window, cx)
                }
            });
            o.changed = Some(changed);
        }
        let door = o.door(window, cx);
        let open = door.is_open(cx);
        if open && *agreed.read(cx) {
            agreed.update(cx, |agreed, _| *agreed = false)
        }
        let t = cx.theme().clone();
        let mac = t.swift();
        let trigger = o.trigger.map(|build| build(door.clone()));
        // shadcn focuses Cancel, the first button. On a Mac Return means the action.
        let hold: Hold = hold(&o.id, open, !mac, window, cx);
        let shown = presence(part_id(&o.id, "shown"), open, t.dialog(), window, cx);
        if !shown.should_render() {
            return with_trigger(trigger, None);
        }
        let at = shown.progress;
        let act = self.action.map(|(label, run)| {
            let door = door.clone();
            let run: Act = Rc::new(move |window: &mut Window, cx: &mut App| {
                if !door.is_open(cx) {
                    return;
                }
                agreed.update(cx, |agreed, _| *agreed = true);
                run(window, cx);
                door.set(false, window, cx)
            });
            (label, run)
        });
        let enter = act
            .as_ref()
            .filter(|_| mac && !self.destructive)
            .map(|(_, run)| run.clone());
        let view = window.viewport_size();
        let narrow = view.width < px(640.);
        let small = self.size == AlertDialogSize::Sm;
        let centered = mac || small || narrow;
        let even = mac || small;
        let width = if mac {
            px(260.)
        } else if small {
            px(320.)
        } else {
            px(512.)
        };
        let red = t.color.destructive;
        let media = self.media.map(|icon| {
            let (tile, glyph) = t.pick((48., 26.), (64., 32.));
            let (back, color) = if self.destructive {
                (red.opacity(t.mode(0.1, 0.2)), red)
            } else {
                (t.color.muted, t.color.foreground)
            };
            div()
                .relative()
                .flex_none()
                .size(px(tile))
                .flex()
                .items_center()
                .justify_center()
                .when(centered, |el| el.mb(t.pick(px(4.), px(8.))))
                .child(plate(t.pick(t.radius.xl, t.radius.md)).bg(back))
                .child(icon.draw(px(glyph), color))
        });
        let text = div()
            .flex()
            .flex_col()
            .min_w_0()
            .gap(t.pick(px(4.), px(6.)))
            .when(centered, |el| el.items_center().text_center())
            .children(o.title.clone().map(|title| {
                let size = t.pick(t.text.sm, t.text.lg);
                div()
                    .text_size(size.size)
                    .line_height(size.line)
                    .font_weight(t.pick(gpui::FontWeight::BOLD, SEMIBOLD))
                    .child(title)
            }))
            .children(o.description.clone().map(|text| {
                let size = t.pick(t.text.xs, t.text.sm);
                div()
                    .text_size(size.size)
                    .line_height(size.line)
                    .text_color(t.pick(t.color.foreground, t.color.muted_foreground))
                    .child(text)
            }));
        let header = div()
            .flex()
            .map(|el| {
                if centered {
                    el.flex_col().items_center().gap(px(6.))
                } else {
                    el.gap(px(24.))
                }
            })
            .children(media)
            .child(text);
        let content = o.content.map(|build| build(door.clone(), window, cx));
        let cancel = self.cancel.map(|label| {
            button("cancel")
                .label(label)
                .variant(t.pick(ButtonVariant::Secondary, ButtonVariant::Outline))
                .on_click(door.closes())
        });
        let action = act.map(|(label, run)| {
            button("action")
                .label(label)
                .variant(if self.destructive {
                    ButtonVariant::Destructive
                } else {
                    ButtonVariant::Default
                })
                .on_click(move |_, window, cx| run(window, cx))
        });
        let buttons = [cancel, action].into_iter().flatten().map(|button| {
            div()
                .when(even, |el| el.flex_1().min_w_0())
                .child(button)
                .into_any_element()
        });
        let footer = div()
            .flex()
            .gap(px(8.))
            .map(|el| match (even, narrow) {
                (true, _) => el.when(mac, |el| el.pt(px(2.))),
                (_, true) => el.flex_col_reverse(),
                _ => el.justify_end(),
            })
            .children(buttons);
        let panel = div()
            .id("panel")
            .relative()
            .w(width.min(view.width - px(32.)))
            .flex()
            .flex_col()
            .gap(t.pick(px(14.), px(16.)))
            .p(t.pick(px(16.), px(25.)))
            .text_size(t.text.sm.size)
            .line_height(t.text.sm.line)
            .text_color(t.color.foreground)
            .opacity(at)
            .when(open, |el| el.occlude())
            .child(
                plate(t.pick(t.radius.xl, t.radius.lg))
                    .bg(t.color.background)
                    .border(t.color.border)
                    .shadow(Shadow::Lg)
                    .scale(0.95 + 0.05 * at),
            )
            .child(header)
            .children(content)
            .child(footer);
        let place = div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(panel);
        let modal = Modal {
            id: o.id,
            role: Role::AlertDialog,
            label: o.title,
            description: o.description,
            door,
            hold,
            escape: o.dismissible,
            // It needs an answer, so a press outside does nothing.
            outside: false,
            enter,
            shade: at,
        };
        with_trigger(trigger, Some(modal.show(place, cx)))
    }
}

//! Right-to-left layout. shadcn's DirectionProvider, and the helpers a component needs to
//! follow it.
//!
//! GPUI lays everything out left to right and nothing inherits a direction, so components
//! ask `rtl(cx)` while drawing and mirror themselves:
//! - rows, with `flow()`: the first child sits on the right
//! - padding, margins and positions, with `pad_start()`, `pin_start()` and the like
//! - text that fills its box, with `read()`
//! - icons that point sideways, with `Icon::facing()`. Others never turn
//! - the left and right arrow keys
//!
//! Clocks, numbers, media controls and check marks stay as they are. The letters inside a
//! text are ordered by the system's text engine.
use super::*;
use gpui::{
    AnyElement, App, Bounds, DefiniteLength, Div, Element, ElementId, Global, GlobalElementId,
    InspectorElementId, IntoElement, LayoutId, Length, ParentElement, Pixels, StyleRefinement,
    Styled, Window, div, prelude::*,
};
pub use gpui_base::LayoutDirection;
use std::cell::Cell;

/// The direction of the part being drawn. Without one, the whole app's counts, which
/// `LayoutDirection::set_global` changes.
#[derive(Default)]
struct Scope(Cell<Option<LayoutDirection>>);
impl Global for Scope {}

/// Whether the part being drawn reads right to left. Ask while drawing and keep the answer
/// for event handlers, which run outside of any [`direction`].
pub fn rtl(cx: &App) -> bool {
    cx.try_global::<Scope>()
        .and_then(|scope| scope.0.get())
        .unwrap_or_else(|| LayoutDirection::global(cx))
        .is_rtl()
}

/// Lays out everything inside it in one direction, whatever the rest of the app does.
/// Otherwise it is a plain div.
pub fn direction(direction: LayoutDirection) -> Direction {
    Direction {
        direction,
        inner: div(),
    }
}

pub struct Direction {
    direction: LayoutDirection,
    inner: Div,
}
impl ParentElement for Direction {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.inner.extend(elements)
    }
}
impl Styled for Direction {
    fn style(&mut self) -> &mut StyleRefinement {
        self.inner.style()
    }
}
impl IntoElement for Direction {
    type Element = Scoped;
    fn into_element(self) -> Scoped {
        Scoped {
            direction: self.direction,
            inner: self.inner.into_any_element(),
        }
    }
}

pub struct Scoped {
    direction: LayoutDirection,
    inner: AnyElement,
}
impl Scoped {
    // Components draw themselves while the layout is requested, and the rows of a list
    // while it is prepared, so the direction only has to hold during those.
    fn with<R>(&mut self, cx: &mut App, run: impl FnOnce(&mut AnyElement, &mut App) -> R) -> R {
        let old = cx.default_global::<Scope>().0.replace(Some(self.direction));
        let result = run(&mut self.inner, cx);
        cx.global::<Scope>().0.set(old);
        result
    }
}
impl Element for Scoped {
    type RequestLayoutState = ();
    type PrepaintState = ();
    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.with(cx, |el, cx| el.request_layout(window, cx)), ())
    }
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.with(cx, |el, cx| {
            el.prepaint(window, cx);
        })
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.inner.paint(window, cx)
    }
}

/// Start is left, or right when `rtl`. End is the other one.
pub trait Sides: Styled + Sized {
    /// A row that begins at the start.
    fn flow(self, rtl: bool) -> Self {
        if rtl {
            self.flex().flex_row_reverse()
        } else {
            self.flex().flex_row()
        }
    }
    fn pad_start(self, rtl: bool, by: impl Into<DefiniteLength> + Clone) -> Self {
        if rtl { self.pr(by) } else { self.pl(by) }
    }
    fn pad_end(self, rtl: bool, by: impl Into<DefiniteLength> + Clone) -> Self {
        self.pad_start(!rtl, by)
    }
    fn margin_start(self, rtl: bool, by: impl Into<Length> + Clone) -> Self {
        if rtl { self.mr(by) } else { self.ml(by) }
    }
    fn margin_end(self, rtl: bool, by: impl Into<Length> + Clone) -> Self {
        self.margin_start(!rtl, by)
    }
    fn pin_start(self, rtl: bool, by: impl Into<Length> + Clone) -> Self {
        if rtl { self.right(by) } else { self.left(by) }
    }
    fn pin_end(self, rtl: bool, by: impl Into<Length> + Clone) -> Self {
        self.pin_start(!rtl, by)
    }
    /// Text from the start.
    fn read(self, rtl: bool) -> Self {
        if rtl {
            self.text_right()
        } else {
            self.text_left()
        }
    }
}
impl<E: Styled> Sides for E {}

impl Icon {
    /// The same icon, or its mirror image when `rtl` and it points sideways.
    pub fn facing(self, rtl: bool) -> Icon {
        use Icon::*;
        if !rtl {
            return self;
        }
        match self {
            ChevronLeft => ChevronRight,
            ChevronRight => ChevronLeft,
            ChevronsLeft => ChevronsRight,
            ChevronsRight => ChevronsLeft,
            ArrowLeft => ArrowRight,
            ArrowRight => ArrowLeft,
            PanelLeft => PanelRight,
            PanelRight => PanelLeft,
            other => other,
        }
    }
}

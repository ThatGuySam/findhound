# The component kit

All of [shadcn/ui](https://ui.shadcn.com)'s components for GPUI, each in two looks: Swift
and shadcn. [docs/looks.md](../../../../docs/looks.md) holds the exact values and
is shared with the other apps. Behavior such as text editing, sliders and focus traps comes
from [gpui-base](https://github.com/longbridge/gpui-kit), a library of controls without a
look.

`FINDHOUND_VIEW=kit` opens a page for every component. `FINDHOUND_PAGE=button` starts there.

## Rules for a component

- One file per component, named like shadcn's. Its page is in `src/gallery/` under the same name.
- One API and one structure for both looks. Read `cx.theme()` when drawing, so a new look
  applies at once. Use `t.pick(swift, shadcn)` where they differ and `t.mode(light, dark)`
  for light and dark. Don't write colors in a component. Add a token to `theme.rs` instead.
- Draw backgrounds, borders, shadows and focus rings with `plate()`, as the first child of
  a `relative()` element. It gives the Swift look macOS's continuous corners. Its border
  takes no room, so add 1 to the padding where shadcn has a border.
- `feel()` tells whether the pointer is over or pressing an element, and whether the
  keyboard focused it. The focus ring only shows for the keyboard.
- `toward()` moves a value to its target, and `presence()` fades things in and out. Both
  stop when Reduce Motion is on. Use the timings in `feel.rs`.
- Give every control a role, a name and its state for screen readers, a Tab stop and
  the keys that shadcn's version has.

## What GPUI can't do

- Scale a component. A menu or dialog that opens grows only its plate, from 95%, while the
  content fades in at full size.

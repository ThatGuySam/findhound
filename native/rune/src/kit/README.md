# The component kits

Two kits for [Rune](https://github.com/anomalyco/rune). [swift](swift) draws like the Mac
app and macOS's own controls. [shadcn](shadcn) rebuilds all of
[shadcn/ui](https://ui.shadcn.com) in its New York style, with its charts, sidebar and chat
parts. [docs/looks.md](../../../../docs/looks.md) holds the exact values and is shared with
the other apps. The setting Look chooses the one the app draws with.

`FINDHOUND_VIEW=kit` opens a page with every component of the look in use.
`FINDHOUND_GALLERY` picks the group: `actions`, `forms`, `overlays`, `menus`, `layout` or
`rich` for shadcn, and `swift_controls` or `swift_containers` for Swift.

## Rules for a component

- One file per component, named like shadcn's. Most are made with a function of the same
  name, take their options as methods and end with `.build(t)`. Menus, dialogs and other
  things that float also take the `layer` they draw in.
- Colors, type and corners come from `Theme`. Add a token there rather than a color here.
- Behavior such as focus traps, arrow keys and screen reader roles comes from `rune-headless`.
- Rune fades anything that is added or removed. Use `accordion::unfaded` where shadcn or
  macOS change at once.
- `Acts` and `on_press` keep only the last handler.
- Add the component to its page in [gallery](../gallery).

[lucide.rs](lucide.rs) is written by [lucide.py](../../../lucide.py). Add a name there for
another icon. The icons are [Lucide](https://lucide.dev)'s, under the ISC license. shadcn/ui
is under the MIT license.

## What Rune can't do

- See through the window on macOS, as the Mac app does. Menus blur only the app behind them.
- Move a button's name while it fades in.
- Show SF Symbols. Both kits use Lucide.
- Color code, which shadcn leaves to another library too.
